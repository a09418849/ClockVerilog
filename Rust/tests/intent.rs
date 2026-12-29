use clockverilog::{compile, metadata, Options};

fn mask(width: usize, expression: &str) -> String {
    format!(
        "module m(inclk src; inclk dst; input en @(posedge src);
    input [{}:0] d @(posedge dst); output y;);
    wire [{}:0] y @(posedge dst) = {expression}; endmodule",
        width - 1,
        width - 1
    )
}
#[test]
fn sync_masks_and_ternaries_charge_the_same_tap() {
    for n in [32, 33, 64] {
        for e in [
            format!("{{{n}{{en.sync(3)}}}} & d"),
            format!("en.sync(3) ? d : {n}'d0"),
        ] {
            let source = mask(n, &e);
            let result = compile(&source, &Options::default());
            if n > 32 {
                let msg = result.unwrap().warnings.join("\n");
                assert!(
                    msg.contains("W_FANOUT")
                        && msg.contains("sync-Q")
                        && msg.contains("en_sync_3")
                        && msg.contains(".group(")
                );
            } else {
                assert!(!result
                    .unwrap()
                    .warnings
                    .iter()
                    .any(|w| w.contains("W_FANOUT")));
            }
            let o = compile(
                &source,
                &Options {
                    fanout: 64,
                    ..Options::default()
                },
            )
            .unwrap();
            let tap = o
                .metadata
                .loads
                .iter()
                .find(|x| x.driver == "en_sync_3")
                .unwrap();
            assert_eq!(tap.count, n);
            assert_eq!(o.metadata.syncs.len(), 1);
            assert!(metadata::json(&o.metadata).contains("rtl_loads"));
        }
    }
}
#[test]
fn slicing_a_repeated_alias_only_counts_used_bits() {
    let src = mask(64, "d").replace(
        "wire [63:0] y @(posedge dst) = d;",
        "wire [63:0] mask @(posedge dst) = {64{en.sync(3)}};
         wire [63:0] copy = ~mask;
         wire [7:0] y = copy[11:4] & d[7:0];",
    );
    let out = compile(
        &src,
        &Options {
            fanout: 8,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(out
        .metadata
        .loads
        .iter()
        .any(|x| x.driver == "en_sync_3" && x.count == 8));
    assert!(compile(
        &src,
        &Options {
            fanout: 7,
            ..Options::default()
        }
    )
    .unwrap()
    .warnings
    .iter()
    .any(|w| w.contains("W_FANOUT")));
    compile(
        &mask(64, "{d[31:0], d[63:32]}"),
        &Options {
            fanout: 1,
            ..Options::default()
        },
    )
    .unwrap();
}
#[test]
fn repeated_slice_across_instance() {
    let child = "module child(inclk c; input [1:0] a @(posedge c); output b;);
    wire [19:0] b = {20{a[1]}}; endmodule";
    let src = format!(
        "{child}
    module m(inclk c; input x @(posedge c); input z @(posedge c););
    child u(.c(c), .a({{x,z}}), .b(wire [19:0] o));
    child v(.c(c), .a({{x,z}}), .b(wire [19:0] p)); endmodule"
    );
    let err = compile(&src, &Options::default())
        .unwrap()
        .warnings
        .join("\n");
    assert!(err.contains("W_FANOUT"));
    assert!(err.contains("m.x") && err.contains("40 estimated"));
}
#[test]
fn port_constants_and_forwarding() {
    let src = "module test(inclk c; outclk p = c; input [W-1:0] a @(posedge p); output b;);
    parameter int W = N + 1; localparam int N = 7; wire [W-1:0] b = a; endmodule";
    let out = compile(src, &Options::default()).unwrap();
    assert!(out.verilog.contains("input wire [7:0] a") && out.verilog.contains("assign p = c;"));
    assert!(metadata::sdc(&out.metadata, "test")
        .unwrap()
        .contains("Forwarded clock p inherits c"));
    assert_eq!(
        compile(&src.replace("p = c", "p = a"), &Options::default())
            .unwrap_err()
            .code,
        "CLOCK_FORWARD"
    );
    assert_eq!(
        compile(&src.replace("N = 7", "N = W"), &Options::default())
            .unwrap_err()
            .code,
        "CONST"
    );
}
#[test]
fn fsm_guard_keeps_state_and_full_width_arithmetic() {
    let src = include_str!("../tutorial/guard.cv");
    let e = compile(src, &Options::default())
        .unwrap()
        .warnings
        .join("\n");
    assert!(e.contains("W_FANOUT"));
    assert!(e.contains("sum=64") && e.contains("phase_cur=1"));
    let out = compile(
        src,
        &Options {
            auto_buffer: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(out.metadata.branches.len(), 10);
    assert_eq!(out.verilog.matches("a + b").count(), 1);
    assert_eq!(out.verilog.matches("case (phase_cur)").count(), 1);
    assert!(out.metadata.branches.iter().all(|b| b.loads <= 16));
}
#[test]
fn one_reset_warning_keeps_all_reviews() {
    let src = include_str!("../benchmarks/amba/apb.cv");
    let o = compile(
        src,
        &Options {
            fanout: 91,
            auto_buffer: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(
        o.warnings
            .iter()
            .filter(|w| w.contains("W_RESET_FORCE"))
            .count(),
        1
    );
    assert_eq!(o.metadata.reset_connections.len(), 8);
    assert_eq!(
        metadata::sdc(&o.metadata, "amba_apb_a16_d32_master")
            .unwrap()
            .matches("set CV_FORCE_")
            .count(),
        8
    );
}

#[test]
fn identical_mux_arms_remove_select_cost() {
    let s = mask(64, "en.sync(3) ? d : d");
    let o = compile(&s, &Options::default()).unwrap();
    assert!(!o.metadata.loads.iter().any(|v| v.driver == "en_sync_3"));
}

#[test]
fn pipeline_data_masks_obey_the_same_budget() {
    for e in ["pip({64{en}} & d, 0)", "pip(en ? d : 64'd0, 0)"] {
        let s = mask(64, e).replace("en @(posedge src)", "en @(posedge dst)");
        let err = compile(&s, &Options::default())
            .unwrap()
            .warnings
            .join("\n");
        assert!(err.contains("W_FANOUT"));
        assert!(err.contains("64 estimated"));
    }
}

#[test]
fn forwarded_clock_preserves_parent_domain() {
    let s = "module child(inclk clk; outclk copy = clk;); endmodule
    module top(inclk c; input level @(posedge c); output val.q;);
    child u(.clk(c), .copy(setclk fwd));
    reg val @(posedge fwd); val.d = level; endmodule";
    let o = compile(s, &Options::default()).unwrap();
    assert!(o.verilog.contains("assign copy = clk;"));
    assert_eq!(o.metadata.syncs.len(), 0);
    assert_eq!(
        metadata::sdc(&o.metadata, "top")
            .unwrap()
            .matches("create_clock")
            .count(),
        1
    );
}

#[test]
fn wide_select_and_mask_share_one_sync_and_keep_tail_bits() {
    let src = include_str!("../tutorial/sync_load.cv");
    let o = compile(
        src,
        &Options {
            auto_buffer: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(o.metadata.syncs.len(), 1);
    assert_eq!(o.metadata.syncs[0].stages, 3);
    assert_eq!(o.metadata.branches.len(), 10);
    assert_eq!(
        o.metadata.branches.iter().map(|b| b.loads).sum::<usize>(),
        130
    );
    assert_eq!(
        o.metadata.branches.iter().filter(|b| b.loads == 1).count(),
        2
    );
    assert!(o
        .metadata
        .loads
        .iter()
        .any(|x| x.driver == "en_sync_3" && x.count == 10));
    assert_eq!(
        metadata::sdc(&o.metadata, "sync_load")
            .unwrap()
            .matches("set_false_path")
            .count(),
        1
    );
}
