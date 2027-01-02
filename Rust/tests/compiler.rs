use clockverilog::{compile, metadata, Options};

fn ok(s: &str) -> clockverilog::Output {
    compile(s, &Options::default()).unwrap_or_else(|e| panic!("{}", e.render("test.cv", s)))
}
fn bad(s: &str, code: &str) {
    let e = compile(s, &Options::default()).expect_err("must reject unsafe input");
    assert_eq!(e.code, code, "{}", e.render("test.cv", s));
}
#[test]
fn all_examples() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    for entry in std::fs::read_dir(p).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("cv") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let output = match path.file_stem().unwrap().to_str().unwrap() {
            "apb_master" | "apb_onehot" | "i2c_master" => {
                assert!(ok(&source).warnings.iter().any(|w| w.contains("W_FANOUT")));
                compile(
                    &source,
                    &Options {
                        fanout: 256,
                        ..Options::default()
                    },
                )
                .unwrap()
            }
            _ => ok(&source),
        };
        assert!(output.verilog.contains("endmodule"), "{}", path.display());
        assert!(output.verilog.contains("`default_nettype none"));
        assert!(!metadata::json(&output.metadata).is_empty());
    }
}
#[test]
fn sync_depth_alias_and_clock() {
    let src = "module m(inclk c; inclk b; input x @(posedge c); input y @(posedge b); output z.q;);
    reg z @(posedge b); z.d = x.sync(3) & y; endmodule";
    let o = ok(src);
    assert!(o.verilog.contains("x_sync_3"));
    assert_eq!(o.metadata.syncs.len(), 1);
    assert_eq!(o.metadata.syncs[0].stages, 3);
    bad(&src.replace("x.sync(3)", "x"), "CDC");
    bad(&src.replace("sync(3)", "sync(1)"), "SYNC_MIN");
    bad(&src.replace("x.sync(3) & y", "x.sync(3)"), "SYNC_ALIAS");
    bad(
        &src.replace("x.sync(3)", "x.sync(3).sync(3)"),
        "SYNC_SOURCE",
    );
    let src2 = src.replace("reg z", "wire tmp @(posedge b) = x.sync(3); reg z");
    bad(&src2, "SYNC_ALIAS");
    let src3 = src.replace("x.sync(3)", "x.sync");
    let o = compile(
        &src3,
        &Options {
            sync_min: 5,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(o.metadata.syncs[0].stages, 5);
}
#[test]
fn shared_sync_and_constraints() {
    let o = ok(include_str!("../examples/async_fifo.cv"));
    assert!(!o.metadata.crossings.is_empty());
    assert!(o.verilog.contains("buffer_q_word_7"));
    let s = metadata::sdc(&o.metadata, "async_fifo").unwrap();
    assert!(s.contains("set_false_path -to [get_pins"));
    assert!(!s.contains("set_multicycle_path"));
    assert!(s.contains("CV_BUS_"));
    assert!(!s.contains("set_false_path -to [get_pins $CV_LANE"));
    assert!(s.contains("set CV_PERIOD_wr_clk {}"));
    assert!(s.contains("set CV_CDC_"));
}
#[test]
fn conditional_domain_and_ownership() {
    let prefix = "module m(inclk a; inclk b; input en @(posedge a); output x.q; output y.q;);
    reg x @(posedge a); reg y @(posedge b);";
    bad(
        &format!("{prefix} if (en) begin x.d=1'b0; y.d=1'b0; end endmodule"),
        "CDC",
    );
    bad(
        "module m(inclk c; input en @(posedge c); output x.q;);
    reg x @(posedge c); if(en) begin x.d=1'b0; x.d=1'b1; end endmodule",
        "MULTIDRIVER",
    );
    bad(
        "module m(inclk c; input en @(posedge c); output x.q;);
    reg x @(posedge c); if(en) x.d=1'b0; else if(en) x.d=1'b1; endmodule",
        "UNREACHABLE_CONDITION",
    );
    let o = ok("module m(inclk c; input en @(posedge c); output x.q;);
    reg x @(posedge c); if(en) x.d=1'b1; endmodule");
    assert!(o.verilog.contains("always @(posedge c)"));
    assert!(!o.verilog.contains("always @*"));
}
#[test]
fn explicit_wire_and_reset() {
    bad(
        "module m(inclk c; input en @(posedge c); output x;);
    wire x = later; wire later = en; endmodule",
        "FORWARD_REF",
    );
    bad(
        "module m(inclk c; inrst rst; output x.q;);
    reg x @(posedge c); if(rst) x.d=1'b0; endmodule",
        "RAW_RESET",
    );
    bad(
        "module m(inclk c; inrst rst; output x.q;);
    reg x @(posedge c or posedge rst); x.d=1'b0; endmodule",
        "ASYNC_RESET_UNUSED",
    );
    let o = ok(include_str!("../examples/reset_modes.cv"));
    assert!(o.verilog.contains("or posedge rst_sync_"));
    assert!(o.verilog.contains("or negedge rst_n_sync_"));
}
#[test]
fn fsm_encoding_privacy_and_default() {
    let source = include_str!("../examples/onehot.cv");
    let o = ok(source);
    assert!(o.verilog.contains("4'b0001"));
    assert!(o.verilog.contains("fsm_encoding = \"none\""));
    let p = "module m(inclk c; input en @(posedge c); output x;);
    fsm s @(posedge c) begin
    case A ('b0) begin if(en) -> B; end
    case B ('b1) begin -> A; end
    default : A; endfsm wire x = s.cur == A; endmodule";
    bad(p, "FSM_SCOPE");
    bad(&p.replace("default : A;", ""), "FSM_DEFAULT");
    bad(&p.replace("case B ('b1)", "case B ('b0)"), "STATE_DUP");
    let o = ok(include_str!("../examples/fsm_async.cv"));
    assert!(o.verilog.contains("1'bx"));
}
#[test]
fn pin_domain_and_gate() {
    let s = include_str!("../examples/instance.cv");
    bad(&s.replace("flag.sync(3)", "flag"), "PIN_DOMAIN");
    assert!(ok(s).verilog.contains("u_alu"));
    let o = ok(include_str!("../examples/clock_gate.cv"));
    assert!(o.verilog.contains("enable_latched"));
    assert!(o.verilog.contains("always @*"));
}
#[test]
fn explicit_latch_and_array() {
    assert!(ok(include_str!("../examples/latch.cv"))
        .verilog
        .contains("always @*"));
    bad(
        &include_str!("../examples/array_concat.cv")
            .replace("buffer.d[address][15:0]", "buffer.d[address]"),
        "ARRAY_COMPLETE",
    );
    let o = ok(include_str!("../examples/array_concat.cv"));
    assert!(o.verilog.contains("buffer_q_word_3"));
}
#[test]
fn pipeline_depth() {
    let s = include_str!("../examples/pipeline.cv");
    assert!(ok(s).verilog.contains("pip_"));
    bad(&s.replace("offset, 2)", "offset, 1)"), "PIP_DEPTH");
}

#[test]
fn opaque_output_cannot_be_used_as_clockless_logic() {
    let source = "
        extern module ip(output status;);
        module m(inclk clk; output result;);
            ip u_ip(.status(wire raw));
            wire result = raw | 1'b0;
        endmodule";
    bad(source, "UNKNOWN_DOMAIN");
    ok(&source.replace("wire raw)", "wire raw @(posedge clk))"));
}

#[test]
fn raw_pad_read_cannot_be_hidden_in_combinational_logic() {
    let source = "
        module m(inclk clk; inout pad @(posedge clk); output result;);
            wire result = !pad.i;
        endmodule";
    bad(source, "PAD_READ");
    ok(&source.replace("result = !pad.i", "result @(posedge clk) = !pad.i.sync(3)"));
}

#[test]
fn declared_cdc_records_each_physical_candidate_bit() {
    let output = ok(include_str!("../examples/async_fifo.cv"));
    let crossover = output
        .metadata
        .crossings
        .iter()
        .find(|c| c.source == "buffer")
        .unwrap();
    assert_eq!(crossover.source_nets.len(), 64);
    assert!(crossover
        .source_nets
        .contains(&"buffer_q_word_7[7]".to_owned()));
    assert_eq!(crossover.destination_nets.len(), 8);
    assert_eq!(
        output
            .warnings
            .iter()
            .filter(|w| w.contains("W_MULTIBIT_LANES"))
            .count(),
        2
    );
}

#[test]
fn instance_pins_keep_formal_and_actual_clock_domains() {
    let output = ok(include_str!("../examples/instance.cv"));
    let instance = &output.metadata.instances[0];
    let input = instance.pins.iter().find(|pin| pin.name == "a").unwrap();
    assert_eq!(
        input.formal_domain.as_ref().unwrap().to_string(),
        "@(posedge clk)"
    );
    assert_eq!(
        input.mapped_domain.as_ref().unwrap().to_string(),
        "@(posedge clkb)"
    );
    assert_eq!(input.actual_domain, input.mapped_domain);
    assert!(input.connection.contains("flag_sync_3"));
}
