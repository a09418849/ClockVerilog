use clockverilog::{compile, compile_files, render_files, Options};
use std::{fs, process::Command};

const LOADS: &str = "module top(inclk a; inclk b; input en @(posedge a););
    reg [23:0] low @(posedge b);
    reg [15:0] high @(posedge b);
    if (en.sync(3)) low.d = 24'd0;
    if (en.sync(3)) high.d = 16'd0;
endmodule";

#[test]
fn fanout_groups_all_uses_and_allows_output() {
    let out = compile_files(&[("ctrl.cv", LOADS)], &Options::default()).unwrap();
    let text = out.warnings.join("\n");
    assert_eq!(text.matches("warning[W_FANOUT]").count(), 1);
    for s in [
        "top.en_sync_3",
        "40 estimated",
        "threshold 32",
        "ctrl.cv:4:",
        "ctrl.cv:5:",
        "low=24",
        "high=16",
        ".group(",
    ] {
        assert!(text.contains(s), "{text}");
    }
    let split = LOADS
        .replace("sync(3)) low", "sync(3).group(\"left\")) low")
        .replace("sync(3)) high", "sync(3).group(\"right\")) high");
    let branched = compile(&split, &Options::default()).unwrap();
    assert_eq!(branched.metadata.syncs.len(), 2);
    assert!(!branched.warnings.iter().any(|w| w.contains("W_FANOUT")));
    let narrow = compile(
        &split,
        &Options {
            fanout: 16,
            ..Default::default()
        },
    )
    .unwrap();
    let overload = narrow
        .warnings
        .iter()
        .find(|w| w.contains("W_FANOUT"))
        .unwrap();
    assert!(
        overload.contains("en_sync_3_left")
            && overload.contains("group left")
            && overload.contains("24 estimated")
            && !overload.contains("right")
    );
    assert_eq!(narrow.verilog, branched.verilog);
    let exact = compile(
        LOADS,
        &Options {
            fanout: 40,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(exact.warnings.is_empty());
    assert_eq!(out.verilog, exact.verilog);
}

#[test]
fn bad_write_rolls_back_and_later_errors_keep_their_own_locations() {
    let src = "module t(inclk a; inclk b; input en @(posedge a); input [7:0] src @(posedge a););
    localparam [2:0] bad = 4'd10;
    reg [7:0] dst @(posedge b);
    if (en.sync(3)) dst.d = src;
    if (en.sync(3)) dst.d = 8'd0;
    wire q = missing;
    wire m @(posedge b) = {en.sync(3)};
    wire q2 = missing2;
endmodule";
    let e = compile(
        src,
        &Options {
            fanout: 4,
            ..Default::default()
        },
    )
    .unwrap_err();
    let text = e.render("test.cv", src);
    for code in [
        "CONST_WIDTH",
        "CDC",
        "FORWARD_REF",
        "SYNC_ALIAS",
        "W_FANOUT",
        "test.cv:4:",
        "test.cv:5:",
        "test.cv:8:",
        "8 estimated RTL loads",
        "use .sync(n)",
    ] {
        assert!(text.contains(code), "{text}");
    }
    assert_eq!(text.matches("error[").count(), 5);
    assert!(!text.contains("MULTIDRIVER"));
}

#[test]
fn recover_across_statements_modules_and_files() {
    let files=[
        ("a.cv","module m(inclk c;); wire x=; wire y = a1; wire z=; endmodule\nmodule n(inclk c;); wire w=a2; endmodule"),
        ("bad.cv","/* unclosed"),
        ("b.cv","module p(inclk c;);\nwire y = a3; endmodule")
    ];
    let e = compile_files(&files, &Options::default()).unwrap_err();
    let text = render_files(&files, &e);
    for label in [
        "a.cv:1:",
        "a.cv:2:",
        "bad.cv:1:1",
        "b.cv:2:",
        "a1 is not",
        "a2 is not",
        "a3 is not",
    ] {
        assert!(text.contains(label), "{text}");
    }
    assert_eq!(text.matches("error[EXPR]").count(), 2);
}

#[test]
fn failed_hierarchy_does_not_hide_sibling_checks() {
    let src = "module child(inclk c;); parameter W=1; endmodule
        module top(inclk c;);
        child #(.Z(2)) u(.c(c));
        child #(.X(2)) v(.c(c));
        wire q = absent;
        endmodule";
    let text = compile(src, &Options::default())
        .unwrap_err()
        .render("test.cv", src);
    assert_eq!(text.matches("error[PARAMETER]").count(), 2, "{text}");
    assert!(text.contains("absent is not"));
    let plain = "module parent(inclk c;); leaf u(.c(c)); wire a = unknown_parent; endmodule
        module leaf(inclk c;); wire b = unknown_leaf; endmodule";
    let text = compile(plain, &Options::default())
        .unwrap_err()
        .render("test.cv", plain);
    assert!(text.contains("unknown_parent is not") && text.contains("unknown_leaf is not"));
    assert!(!text.contains("INSTANCE_MODULE"));
}

#[test]
fn cli_warning_writes_files_but_errors_leave_them_untouched() {
    let dir = std::env::temp_dir().join(format!("clockverilog-diag-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("input.cv");
    fs::write(&src, LOADS).unwrap();
    let cli = || {
        Command::new(env!("CARGO_BIN_EXE_clockverilog"))
            .current_dir(&dir)
            .args([
                "input.cv",
                "-o",
                "top.v",
                "--manifest",
                "top.json",
                "--sdc",
                "top.sdc",
            ])
            .output()
            .unwrap()
    };
    let ok = cli();
    assert!(ok.status.success());
    assert!(String::from_utf8_lossy(&ok.stderr).contains("warning[W_FANOUT]"));
    for name in ["top.v", "top.json", "top.sdc"] {
        assert!(fs::metadata(dir.join(name)).unwrap().len() > 0);
        fs::write(dir.join(name), "existing").unwrap()
    }
    fs::write(
        &src,
        LOADS.replace(
            "endmodule",
            "wire err = bogus; wire err2 = bogus2; endmodule",
        ),
    )
    .unwrap();
    let bad = cli();
    assert!(!bad.status.success());
    let text = String::from_utf8(bad.stderr).unwrap();
    assert_eq!(text.matches("error[FORWARD_REF]").count(), 2);
    assert!(text.contains("warning[W_FANOUT]"));
    for name in ["top.v", "top.json", "top.sdc"] {
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), "existing")
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn skipped_syntax_does_not_imply_an_undriven_register() {
    let src = "module t(inclk a;);
        reg [7:0] dst @(posedge a);
        if (1'b1) dst.d = ;
    endmodule
    module u(inclk b;); reg other @(posedge b); endmodule";
    let text = compile(src, &Options::default())
        .unwrap_err()
        .render("test.cv", src);
    assert!(text.contains("error[EXPR]"));
    assert!(!text.contains("dst never assigned"), "{text}");
    assert!(text.contains("other never assigned"), "{text}");
}
