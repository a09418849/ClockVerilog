use clockverilog::{compile, Options};
fn design(s: &str) -> String {
    format!(
        "module m(inclk clk; inrst rst; input on @(posedge clk); output a.q; output b.q;);
             reg a @(posedge clk); reg b @(posedge clk);
             if (rst.sync(3).group(\"east\")) a.d = on;
             if ({s}) b.d = on;
             endmodule"
    )
}
#[test]
fn complete_sampler_per_group() {
    let src = include_str!("../showcase/groups.cv");
    let o = compile(src, &Options::default()).unwrap();
    assert_eq!(o.metadata.syncs.len(), 2);
    assert_eq!(o.verilog, include_str!("../showcase/groups.v"));
    assert_eq!(
        clockverilog::metadata::sdc(&o.metadata, "groups").unwrap(),
        include_str!("../showcase/groups.sdc")
    );
    assert!(o.warnings.iter().any(|w| w.contains("W_SYNC_GROUP_CDC")));
    assert!(!o.verilog.contains("buf "));
    assert_eq!(o.verilog.matches("ASYNC_REG").count(), 6);
    for (label, target) in [("east", "x"), ("west", "y")] {
        let chain = o
            .metadata
            .syncs
            .iter()
            .find(|c| c.label() == label)
            .unwrap();
        let mut prev = "en".to_string();
        for i in 1..=3 {
            let name = format!("en_sync_{i}_{label}");
            assert_eq!(chain.register(i), name);
            assert!(o.verilog.contains(&format!("{name} <= {prev};")));
            prev = name;
        }
        assert!(o
            .verilog
            .contains(&format!("if ({prev}) begin\n            {target} <=")));
    }
    let sdc = clockverilog::metadata::sdc(&o.metadata, "groups").unwrap();
    assert_eq!(sdc.matches("set_false_path").count(), 2);
    assert!(sdc.contains("en_sync_1_east") && sdc.contains("en_sync_1_west"));
    assert!(!sdc.contains("set_max_fanout"));
    assert!(o
        .metadata
        .loads
        .iter()
        .any(|l| l.driver == "en" && l.count == 2));
}
#[test]
fn reuse_only_within_group_and_domain() {
    let out = compile(&design("rst.sync(3).group(\"east\")"), &Options::default()).unwrap();
    assert_eq!(out.metadata.syncs.len(), 1);
    assert_eq!(out.verilog.matches("reg rst_sync_").count(), 3);
    assert!(out.warnings.is_empty());
    let mixed = compile(&design("rst.sync(4)"), &Options::default()).unwrap();
    assert_eq!(mixed.metadata.syncs.len(), 2);
    assert!(mixed.verilog.contains("rst_sync_4 <= rst_sync_3;"));
    assert!(mixed.verilog.contains("rst_sync_1_east <= rst;"));
    let two = design("rst.sync(3).group(\"east\")")
        .replace("inclk clk;", "inclk clk; inclk bclk;")
        .replace("reg b @(posedge clk)", "reg b @(posedge bclk)")
        .replace("b.d = on;", "b.d = 1'b0;");
    let out = compile(&two, &Options::default()).unwrap();
    assert_eq!(out.metadata.syncs.len(), 2);
    assert_ne!(
        out.metadata.syncs[0].register(1),
        out.metadata.syncs[1].register(1)
    );
    let same = design("on.sync(3).group(\"west\")").replace("rst.sync", "on.sync");
    let o = compile(&same, &Options::default()).unwrap();
    assert!(!clockverilog::metadata::sdc(&o.metadata, "m")
        .unwrap()
        .contains("set_false_path"));
    assert!(!o.warnings.iter().any(|w| w.contains("W_SYNC_GROUP_CDC")));
}
#[test]
fn grouped_reset_in_fsm_and_asynchronous_event() {
    let fsm = include_str!("../examples/fsm_async.cv")
        .replace("rst.sync(3)", "rst.sync(3).group(\"zone\")");
    let rtl = compile(&fsm, &Options::default()).unwrap().verilog;
    assert!(rtl.contains("or posedge rst_sync_3_zone"));
    assert!(rtl.contains("if (rst_sync_3_zone)"));
    assert_eq!(rtl.matches("rst_sync_1_zone <= rst;").count(), 1);
}
#[test]
fn reject_non_sync_groups_and_aliases() {
    for base in [
        "on",
        "a.q",
        "a.d",
        "on[0]",
        "a.q[0:0]",
        "rst",
        "clk",
        "rst.force",
        "(on && on)",
        "rst.sync",
        "rst.sync()",
        "rst.sync(3)[0]",
        "rst.sync(3).group(\"a\")",
    ] {
        let code = design(&format!("{base}.group(\"g\")"));
        assert_eq!(
            compile(&code, &Options::default()).unwrap_err().code,
            "GROUP_SOURCE",
            "{code}"
        );
    }
    let src =
        include_str!("../showcase/rhs.cv").replace("if (accepted)", "if (accepted.group(\"x\"))");
    assert_eq!(
        compile(&src, &Options::default()).unwrap_err().code,
        "GROUP_SOURCE"
    );
    for expr in ["rst.sync(3).group(\"g\")", "{rst.sync(3).group(\"g\")}"] {
        let src = design("on").replace("if (on) b.d = on;", &format!("b.d = {expr};"));
        assert_eq!(
            compile(&src, &Options::default()).unwrap_err().code,
            "SYNC_ALIAS"
        );
    }
}
#[test]
fn cannot_bypass_stages() {
    let err = compile(&design("rst.sync(2).group(\"foo\")"), &Options::default()).unwrap_err();
    assert_eq!(err.code, "SYNC_MIN");
}
#[test]
fn malformed_or_chained_group() {
    for (arg, code) in [
        ("on.group(\"2a\")", "GROUP_NAME"),
        ("on.group(\"default\")", "GROUP_NAME"),
        ("on.group(\"a\").group(\"b\")", "GROUP_SOURCE"),
    ] {
        assert_eq!(
            compile(&design(arg), &Options::default()).unwrap_err().code,
            code
        );
    }
}
#[test]
fn ownership_points_to_first_write() {
    let err = compile(
        &design("on").replace("endmodule", "if (on) a.d = on; endmodule"),
        &Options::default(),
    )
    .unwrap_err();
    assert_eq!(err.code, "MULTIDRIVER");
    assert!(err.related.is_some());
}

fn cli(args: &[&str]) -> (bool, String, String) {
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_clockverilog"))
        .env("PATH", "")
        .args(args)
        .output()
        .unwrap();
    (
        o.status.success(),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

#[test]
fn standalone_with_empty_path() {
    for mode in ["verilog", "manifest", "sdc"] {
        let (ok, out, err) = cli(&["--demo", "--emit", mode]);
        assert!(ok && !out.is_empty(), "{err}");
    }
    let (ok, out, err) = cli(&["--demo", "--check", "--json", "not-created.json"]);
    assert!(ok && out.is_empty() && err.contains("W_SYNC_IMPLICIT"));
    assert!(!std::path::Path::new("not-created.json").exists());
    for src in ["examples/onehot.cv", "examples/async_fifo.cv"] {
        let (ok, rtl, err) = cli(&[src, "--no-attributes"]);
        assert!(ok && !rtl.contains("(*"), "{err}");
        assert!(cli(&[src]).1.contains("(*"));
    }
}

#[test]
fn hierarchy_and_sdc() {
    let args = ["showcase/leaf.cv", "showcase/top.cv"];
    let (ok, out, err) = cli(&args);
    assert!(ok && out.contains("module top"));
    for needle in [
        "group gp12",
        "group gp13",
        "leaf.cv:8",
        "top.cv:11",
        "top.cv:17",
    ] {
        assert!(err.contains(needle), "{err}");
    }
    assert_eq!(err.matches("warning[W_FANOUT]").count(), 3);
    let (ok, sdc, err) = cli(&[
        args[0], args[1], "--top", "top", "-p", "clk=10", "--emit", "sdc",
    ]);
    assert!(ok, "{err}");
    assert!(
        sdc.contains("-period 10 ")
            && sdc.contains("group gp12: rst_sync_1_gp12 through rst_sync_3_gp12")
    );
    assert!(!sdc.contains("set_max_fanout"));
    assert_eq!(sdc.matches("set_false_path").count(), 2);
    assert_eq!(sdc.matches("64 estimated RTL loads").count(), 2);
    let (ok, data, err) = cli(&[args[0], args[1], "--emit", "manifest"]);
    assert!(
        ok && data.contains("\"group\":\"gp13\"") && data.contains("\"estimated_loads\":64"),
        "{err}"
    );
}

#[test]
fn limits_reject_unsafe_values() {
    for pair in [
        ["-f", "0"],
        ["-s", "1"],
        ["-b", "1"],
        ["-p", "clk=NaN"],
        ["-p", "bad=10"],
        ["--buffer-cell", "bad;"],
    ] {
        assert!(!cli(&["--demo", "--emit", "sdc", pair[0], pair[1]]).0);
    }
    assert!(!cli(&["--demo", "-B", "-f", "1"]).0);
    assert!(!cli(&["--demo", "--check", "-p", "clk=1"]).0);
    assert!(!cli(&["--demo", "-p", "clk=1", "-p", "clk=2", "--emit", "sdc"]).0);
}

#[test]
fn no_gate_cell_controls_and_review_warnings() {
    for option in [
        "--buffer-cell",
        "-B",
        "--auto-buffer",
        "-b",
        "--branch",
        "--sdc-fanout",
    ] {
        let (ok, _, err) = cli(&["--demo", option]);
        assert!(!ok && err.contains("removed"), "{err}");
    }
    let (ok, rtl, err) = cli(&["showcase/rhs.cv", "--no-attributes"]);
    assert!(ok && !rtl.contains("buf ") && !rtl.contains("(*"), "{err}");
    let (ok, _, err) = cli(&["showcase/alarm_after.cv", "-i", "16", "--check"]);
    assert!(ok && err.contains("W_FANIN"), "{err}");
    let code = "module m(inclk clk; input sel @(posedge clk); input x @(posedge clk); output c;);
       wire a = sel ? x : 1'b0;
       wire b = x ? a : sel;
       wire c = sel ? b : x;
       endmodule";
    let out = compile(
        code,
        &Options {
            logic_depth: 3,
            ..Options::default()
        },
    )
    .unwrap();
    for kind in ["W_MUX_DEPTH", "W_LOGIC_DEPTH"] {
        assert!(out.warnings.iter().any(|w| w.contains(kind)));
    }
    for flags in [vec!["tutorial/controls.cv"], vec!["tutorial/bank32.cv"]] {
        let (ok, _, err) = cli(&flags);
        assert!(ok && err.contains("W_FANOUT"), "{err}");
    }
}

#[test]
fn verify_every_showcase_source() {
    for entry in std::fs::read_dir("showcase").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("cv")
            || matches!(path.file_stem().unwrap().to_str(), Some("top" | "leaf"))
        {
            continue;
        }
        let src = std::fs::read_to_string(path).unwrap();
        let rtl = compile(&src, &Options::default()).unwrap().verilog;
        assert!(rtl.contains("endmodule"));
    }
}

#[test]
fn fsm_conflict_is_a_diagnostic() {
    let code = include_str!("../examples/onehot.cv").replace(
        "if (cancel) -> DRAIN;",
        "if (start) -> DRAIN; if (cancel) -> DRAIN;",
    );
    let err = compile(&code, &Options::default()).unwrap_err();
    assert_eq!(err.code, "MULTIDRIVER");
    assert!(err.related.is_some());
}

#[test]
fn repeated_operator_input_counts_as_a_load() {
    let mut src =
        String::from("module m(inclk clk; input x @(posedge clk); input y @(posedge clk););");
    for i in 0..33 {
        src.push_str(&format!("\nwire result_{i} = x ^ y;"));
    }
    src.push_str("\nendmodule");
    let warnings = compile(&src, &Options::default()).unwrap().warnings;
    assert_eq!(warnings.len(), 2);
    for w in warnings {
        assert!(w.contains("W_FANOUT") && w.contains("33 estimated RTL loads"));
        assert_eq!(w.matches(" --> ").count(), 33);
    }
    assert!(compile(
        &src,
        &Options {
            fanout: 33,
            ..Options::default()
        }
    )
    .is_ok());
}

#[test]
fn keep_opposite_edges_timed_in_sdc() {
    let src = "module m(inclk c; input p @(posedge c); output r.q;);
    reg r @(negedge c);
    if (p.sync(3).group(\"neg\")) r.d = 1'b1;
    endmodule";
    let o = compile(src, &Options::default()).unwrap();
    let sdc = clockverilog::metadata::sdc(&o.metadata, "m").unwrap();
    assert!(sdc.contains("opposite edges of one clock"));
    assert!(!sdc.contains("set_false_path"));
    assert!(o.verilog.contains("always @(negedge c)"));
}

#[test]
fn plain_loads_have_no_group_advice() {
    let o = compile(
        include_str!("../showcase/rhs.cv"),
        &Options {
            fanout: 4,
            ..Default::default()
        },
    )
    .unwrap();
    let diagnostics = o.warnings.join("\n");
    assert!(diagnostics.contains("W_FANOUT"));
    assert!(!diagnostics.contains(".group(") && !diagnostics.contains("(group "));
    assert!(o.metadata.syncs.is_empty());
}

#[test]
fn groups_do_not_relax_domain_or_bus_checks() {
    let src = include_str!("../showcase/groups.cv");
    for (code, input) in [
        ("CDC_BUS", src.replace("input en", "input [1:0] en")),
        ("CDC", src.replace("d[0];", "en;")),
        ("SYNC_MIN", src.replace("sync(3)", "sync(2)")),
        (
            "SYNC_ALIAS",
            src.replace(
                "    reg x",
                "    wire bad @(posedge clk) = en.sync(3).group(\"east\");\n    reg x",
            ),
        ),
    ] {
        assert_eq!(compile(&input, &Options::default()).unwrap_err().code, code);
    }
}
