use std::process::Command;

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_clockverilog"));
    cmd.arg("examples/quickstart.cv").env("PATH", "");
    cmd
}

#[test]
fn export_requires_yosys_only_for_netlists() {
    let native = cli().args(["--emit", "manifest"]).output().unwrap();
    assert!(native.status.success());
    assert!(String::from_utf8(native.stdout).unwrap().contains("null"));
    let missing = cli().args(["--emit", "json"]).output().unwrap();
    assert!(!missing.status.success());
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8(missing.stderr)
        .unwrap()
        .contains("requires yosys"));
}

#[test]
fn rejects_conflicting_json_modes_before_export() {
    for args in [
        ["--json", "unused", "--manifest", "unused2"],
        ["--json", "unused", "--emit", "json"],
        ["--manifest", "unused", "--emit", "json"],
    ] {
        let result = cli().args(args).output().unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8(result.stderr)
            .unwrap()
            .contains("choose only one JSON"));
    }
}
