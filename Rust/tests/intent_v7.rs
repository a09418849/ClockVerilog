use clockverilog::{compile, compile_files, metadata, Options, Output};
fn ok(s: &str) -> Output {
    compile(s, &Options::default()).unwrap_or_else(|e| panic!("{}", e.render("test.cv", s)))
}
fn bad(s: &str, code: &str) {
    let e = compile(s, &Options::default()).unwrap_err();
    assert_eq!(e.code, code, "{}", e.render("test.cv", s));
}
fn warnings(o: &Output, code: &str) -> usize {
    o.warnings
        .iter()
        .filter(|s| s.contains(&format!("[{code}]")))
        .count()
}
const PIPE: &str = include_str!("../tutorial/pip_width.cv");
const FIFO: &str = include_str!("../examples/async_fifo.cv");
#[test]
fn ambiguous_cut_and_bypass() {
    for expr in [
        "pip((a+b)+c,1)",
        "pip((a*b)+c,1)",
        "pip((a<<1)+c,1)",
        "pip((~a)+c,1)",
        "pip(a*b+(c),1)",
        "pip((a+b),1)+c",
        "pip((a+b)==c,1)",
        "pip((a+b)+b,1)",
    ] {
        bad(&PIPE.replace("pip((low) + c, 1)", expr), "PIP_WIDTH");
    }
    for expr in [
        "pip((a+b)==b,1)",
        "pip({(a+b)},1)",
        "pip((a)==b,1)",
        "pip((low)+c,1)",
        "pip((c) << a,1)",
        "pip(({1'b0,a}*b)+c,1)",
    ] {
        ok(&PIPE.replace("pip((low) + c, 1)", expr));
    }
    let out = ok(PIPE);
    assert_eq!(warnings(&out, "W_PIP_ENABLE"), 1);
    assert!(out.notes.iter().any(|(_, s)| s.contains("cut 1: 9 bits")));
}
#[test]
fn compare_uses_actual_taps_including_masked_full_test() {
    for ptr in ["wgray", "rgray"] {
        let lane = format!("{ptr}.q[0].sync(3)");
        for suffix in ["7)", "7).group(\"edge\")"] {
            let s = FIFO.replace(&lane, &format!("{ptr}.q[0].sync({suffix}"));
            let err = compile(&s, &Options::default()).unwrap_err();
            assert_eq!(err.code, "CDC_VECTOR_STAGE");
            assert_eq!(err.sites.len(), 4);
        }
    }
    let o = ok(FIFO);
    assert_eq!(warnings(&o, "W_MULTIBIT_LANES"), 2);
    assert_eq!(warnings(&o, "W_GUARDED_STEP"), 0);
    let timing = metadata::sdc(&o.metadata, "async_fifo").unwrap();
    assert_eq!(timing.matches("set CV_LANE_").count(), 8);
    assert_eq!(timing.matches("set CV_BUS_").count(), 2);
    assert_eq!(timing.matches("set_false_path").count(), 4);
    assert!(!timing.contains("set_multicycle_path"));
}
#[test]
fn flags_can_be_sampled_independently() {
    let s = "module m(inclk a; inclk b; input [2:0] x @(posedge a); output y;);
        wire [1:0] y @(posedge b) = {x[0].sync(3), x[1].sync(4)}; endmodule";
    assert_eq!(warnings(&ok(s), "W_CDC_VECTOR_STAGE"), 1);
    let single = ok(&s.replace("x[1]", "x[0]"));
    assert_eq!(warnings(&single, "W_CDC_VECTOR_STAGE"), 0);
    assert_eq!(single.metadata.syncs.len(), 1);
    assert_eq!(single.metadata.syncs[0].stages, 4);
}
#[test]
fn aggregate_branch_use_and_preserve_scope() {
    let s = "module m(inclk a; inclk b; input go @(posedge b); output y.q; output ack.q;);
        reg held @(posedge a); reg ack @(posedge b); reg y @(posedge b);
        held.d = 1'b0;
        if_cdc (go) begin ack.d = !ack.q; y.d = held.q; end endmodule";
    let o = ok(s);
    assert_eq!(warnings(&o, "W_CDC_DECLARED"), 1);
    assert_eq!(warnings(&o, "W_CDC_UNUSED"), 0);
    let nested = s.replace("y.d = held.q", "if (go) y.d = held.q");
    bad(&nested, "CDC");
    let nested = ok(&nested.replace("if (go)", "if_cdc (1'b1)"));
    assert_eq!(warnings(&nested, "W_CDC_UNUSED"), 1);
    assert_eq!(warnings(&nested, "W_CDC_CONSTANT"), 1);
}
#[test]
fn intent_preserves_four_state_and_default_sync_depth() {
    let s = "module m(inclk a; inclk b; input x @(posedge a); input en @(posedge b); output y;);
        wire y = (!en || en) && x.sync; endmodule";
    let o = compile(
        s,
        &Options {
            sync_min: 5,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(warnings(&o, "W_SYNC_IMPLICIT"), 1);
    assert_eq!(warnings(&o, "W_SYNC_TRANSPARENT"), 1);
    assert!(o.verilog.contains("|| en") && o.verilog.contains("x_sync_5"));
    assert_eq!(
        warnings(
            &ok(&s.replace("!en || en", "en || en")),
            "W_SYNC_TRANSPARENT"
        ),
        0
    );
}
#[test]
fn source_notes_and_structural_warnings() {
    let s = include_str!("../tutorial/bit_window.cv");
    let out = compile_files(
        &[("ignored.cv", "// hi"), ("bank.cv", s)],
        &Options {
            source_comments: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(warnings(&out, "W_ARRAY_MUX_DEPTH"), 5);
    assert!(out.verilog.contains("// cv input 2 line "));
    assert!(!out.verilog.contains("cv-byte"));
    assert!(out.verilog.lines().all(|l| l.len() < 161));
    let o = ok(include_str!("../examples/reset_modes.cv"));
    assert_eq!(o.metadata.sampled_resets.len(), 3);
    let j = metadata::json(&o.metadata);
    assert!(j.contains("active low") && j.contains("asynchronous pin"));
}
#[test]
fn no_increment_advice_on_an_unguarded_use() {
    let s = "module counter(inclk a; input take @(posedge a); output q.q;);
      reg [3:0] q @(posedge a);
      wire [3:0] next = q.q + (take ? 4'd1 : 4'd0);
      if (take) q.d = next; endmodule";
    assert_eq!(warnings(&ok(s), "W_GUARDED_STEP"), 1);
    assert_eq!(
        warnings(&ok(&s.replace("if (take) ", "")), "W_GUARDED_STEP"),
        0
    );
}

#[test]
fn state_entry_and_capture_are_separate_decisions() {
    let src = "module stream(inclk clk; inrst rst;
    input valid @(posedge clk); input run @(posedge clk);
    input [7:0] data @(posedge clk); output out;);
    reg [7:0] head @(posedge clk);
    fsm st @(posedge clk) begin
        wire show = st.cur == DISPLAY;
        wire take = run && valid;
        statrst rst.sync(3) -> WAITING;
        case WAITING ('b0) begin
            if (valid) -> DISPLAY;
        end
        case DISPLAY ('b1) begin -> WAITING; end
        default : WAITING;
    endfsm
    if (take) head.d = data;
    wire [7:0] out = show ? head.q : 8'd0;
    endmodule";
    let flagged = ok(src);
    assert_eq!(warnings(&flagged, "W_FSM_CAPTURE"), 1);
    let aligned = ok(&src.replace("if (valid)", "if (take)"));
    assert_eq!(warnings(&aligned, "W_FSM_CAPTURE"), 0);
    assert_ne!(flagged.verilog, aligned.verilog);
}

#[test]
fn same_domain_delay_and_opposite_edges_do_not_create_false_paths() {
    let src = "module phase(inclk clk; input x @(posedge clk); output p; output n;);
      wire p @(posedge clk) = !x.sync(1);
      wire n @(negedge clk) = !x.sync(3);
    endmodule";
    let o = ok(src);
    let sdc = metadata::sdc(&o.metadata, "phase").unwrap();
    assert!(!sdc.contains("set_false_path"));
    assert!(sdc.contains("opposite edges"));
}
