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
fn one_chain_two_branches() {
    let out = compile(&design("rst.sync(3).group(\"west\")"), &Options::default()).unwrap();
    assert_eq!(out.metadata.syncs.len(), 1);
    assert_eq!(out.verilog.matches("buf cvbuf_").count(), 2);
    assert_eq!(out.verilog.matches(", rst_sync_3)").count(), 2);
    assert!(out.verilog.contains("rst_sync_3_west"));
}
#[test]
fn same_branch_once() {
    let out = compile(&design("rst.sync(3).group(\"east\")"), &Options::default()).unwrap();
    assert_eq!(out.verilog.matches("buf cvbuf_").count(), 1);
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
    assert!(ok && out.is_empty() && err.is_empty());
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
    assert_eq!(err.matches("= help:").count(), 3);
    let (ok, sdc, err) = cli(&[
        args[0], args[1], "-B", "-b", "16", "--top", "top", "-p", "clk=10", "--emit", "sdc",
    ]);
    assert!(ok, "{err}");
    assert!(
        sdc.contains("-period 10 ") && sdc.contains("group gp12: rst_sync_3 -> rst_sync_3_gp12")
    );
    assert!(!sdc.contains("set_max_fanout"));
    assert_eq!(sdc.matches("set_false_path").count(), 1);
    assert_eq!(sdc.matches("estimated RTL loads 16").count(), 8);
    assert!(cli(&["--demo", "--emit", "sdc", "--sdc-fanout"])
        .1
        .contains("set_max_fanout 32 [current_design]"));
    let (ok, data, err) = cli(&[args[0], args[1], "-B", "--emit", "manifest"]);
    assert!(
        ok && data.contains("\"group\":\"gp13\"") && data.contains("\"estimated_loads\":4"),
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
fn data_branches_and_review_warnings() {
    let (ok, rtl, err) = cli(&[
        "showcase/rhs.cv",
        "--buffer-cell",
        "USER_BUF",
        "--no-attributes",
    ]);
    assert!(
        ok && rtl.matches("USER_BUF ").count() == 10 && !rtl.contains("(*"),
        "{err}"
    );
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
    for flags in [
        vec!["tutorial/controls.cv"],
        vec!["tutorial/bank32.cv", "-B"],
    ] {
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
