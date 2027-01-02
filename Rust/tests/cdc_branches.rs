use clockverilog::{compile, metadata, Options};
const EXAMPLE: &str = include_str!("../tutorial/cdc_branches.cv");

fn module(body: &str) -> String {
    format!(
        "module m(inclk src; inclk dst; inrst rst;
    input raw @(posedge src); input take @(posedge dst); input sel @(posedge dst);
    output y.q;);
    reg x @(posedge src); reg y @(posedge dst);
    x.d = raw;
    {body}
    endmodule"
    )
}
fn reject(src: &str, code: &str) {
    let e = compile(src, &Options::default()).expect_err(src);
    assert_eq!(e.code, code, "{}", e.render("case.cv", src));
}

#[test]
fn four_independent_arms() {
    // Each of the four arms has two independent choices: mark it, and use foreign data.
    for markers in 0..16 {
        for foreign in 0..16 {
            let mark = |bit| {
                if markers & (1 << bit) != 0 {
                    "_cdc"
                } else {
                    ""
                }
            };
            let rhs = |bit| {
                if foreign & (1 << bit) != 0 {
                    "x.q"
                } else {
                    "sel"
                }
            };
            let src = module(&format!(
                "if_cdc (take) begin
              if{} (sel) y.d = {}; else{} y.d = {};
            end else_cdc begin
              if{} (sel) y.d = {}; else{} y.d = {};
            end",
                mark(0),
                rhs(0),
                mark(1),
                rhs(1),
                mark(2),
                rhs(2),
                mark(3),
                rhs(3)
            ));
            let result = compile(&src, &Options::default());
            if foreign & !markers != 0 {
                assert_eq!(result.unwrap_err().code, "CDC", "{src}");
            } else {
                let out = result.unwrap();
                assert_eq!(
                    out.metadata.crossings.len(),
                    (foreign as u32).count_ones() as usize
                );
                for crossing in out.metadata.crossings {
                    assert_eq!(crossing.guards.len(), 2);
                    assert_eq!(
                        crossing.branch.keyword(),
                        if crossing.guards[1] == "sel" {
                            "if_cdc"
                        } else {
                            "else_cdc"
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn mixed_chain_and_sibling_writes() {
    for attributes in [false, true] {
        let o = compile(
            EXAMPLE,
            &Options {
                attributes,
                ..Options::default()
            },
        )
        .unwrap();
        let c = &o.metadata.crossings;
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].guards, ["take"]);
        assert_eq!(c[1].guards, ["!(take)", "!(clear)"]);
        assert_eq!(c[1].source, "backup");
        assert_eq!(c[1].destination, "a");
        assert!(!o.warnings.iter().any(|w| w.contains("W_CDC_UNUSED")));
        assert!(!o.verilog.contains("else_cdc"));
        let sdc = metadata::sdc(&o.metadata, "cdc_branches").unwrap();
        assert!(sdc.contains("# else_cdc backup -> a; guards: !(take) && !(clear)"));
        assert_eq!(sdc.matches("_REVIEWED {}").count(), 2);
        assert!(!sdc.contains("set_multicycle_path"));
        for key in ["if_cdc", "else_cdc"] {
            assert!(metadata::json(&o.metadata).contains(&format!("\"branch\":\"{key}\"")));
        }
    }
    for (a, b) in [
        ("else_cdc begin", "else begin"),
        ("b.d = 8'd0", "b.d = held.q + 8'd1"),
        ("b.d = local_data", "b.d = backup.q"),
        ("a.d = 8'd0", "a.d = held.q"),
        ("else if (clear)", "else if (held.q[0])"),
    ] {
        reject(&EXAMPLE.replace(a, b), "CDC");
    }
}

#[test]
fn inner_marks_and_else_if_are_independent() {
    let src = module(
        "if (take) begin
        if_cdc (sel) y.d = x.q;
        else_cdc y.d = x.q;
    end else if_cdc (sel) y.d = x.q;
    else y.d = take;",
    );
    let out = compile(&src, &Options::default()).unwrap();
    assert_eq!(out.metadata.crossings.len(), 3);
    assert_eq!(out.metadata.crossings[2].guards, ["!(take)", "sel"]);
    reject(&src.replace("else y.d = take", "else y.d = x.q"), "CDC");
    reject(&src.replace("else if_cdc", "else if"), "CDC");
    reject(&module("if_cdc (take) y.d = x.q; else y.d = x.q;"), "CDC");
    reject(
        &module("if (take) y.d = sel; else_cdc if (sel) y.d = x.q;"),
        "CDC",
    );
}

#[test]
fn reset_paths_do_not_drop_the_else_marker() {
    for (pin, guard) in [
        ("", "rst.force"),
        (" or posedge rst", "rst.force"),
        (" or posedge rst", "rst.sync(3)"),
    ] {
        let s = module(&format!("if ({guard}) y.d = 1'b0; else_cdc y.d = x.q;")).replace(
            "reg y @(posedge dst);",
            &format!("reg y @(posedge dst{pin});"),
        );
        let o = compile(&s, &Options::default()).unwrap();
        let c = &o.metadata.crossings[0];
        assert_eq!(c.branch.keyword(), "else_cdc");
        assert!(c.guards[0].starts_with("!("));
        reject(&s.replace("else_cdc", "else"), "CDC");
    }
}

#[test]
fn markers_cannot_waive_other_checks() {
    for (body, code) in [
        ("if_cdc (x.q) y.d = x.q;", "CDC"),
        ("if (take) y.d = sel; else_cdc y.d = raw;", "CDC_SOURCE"),
        (
            "if (take) y.d = sel; else_cdc y.d = {x.q,x.q};",
            "CDC_WIDTH",
        ),
        ("else_cdc y.d = x.q;", "CDC_SYNTAX"),
        (
            "if (take) y.d = sel; else_cdc (sel) y.d = x.q;",
            "CDC_SYNTAX",
        ),
        (
            "if (take) y.d = sel; else_cdc y.d = x.q; else_cdc y.d = x.q;",
            "CDC_SYNTAX",
        ),
    ] {
        reject(&module(body), code);
    }
    let o = compile(
        &module("if (take) y.d = sel; else_cdc y.d = take;"),
        &Options::default(),
    )
    .unwrap();
    assert!(o
        .warnings
        .iter()
        .any(|w| w.contains("W_CDC_UNUSED") && w.contains("else_cdc")));
    assert!(o.metadata.crossings.is_empty());
}

#[test]
fn fsm_transition_actions_follow_their_own_conditions() {
    let src = module(
        "fsm mode @(posedge dst) begin
      statrst rst.sync(3) -> IDLE begin y.d = 1'b0; end
      case IDLE ('b0) begin
        if (take) -> RUN;
        else_cdc -> IDLE begin y.d = x.q; end
      end
      case RUN ('b1) begin -> IDLE; end
      default : IDLE;
      endfsm",
    );
    let o = compile(&src, &Options::default()).unwrap();
    assert_eq!(o.metadata.crossings[0].branch.keyword(), "else_cdc");
    reject(&src.replace("else_cdc", "else"), "CDC");
    reject(&src.replace("y.d = x.q;", "if (sel) y.d = x.q;"), "CDC");
}
