#!/usr/bin/env python3
"""Check fail-closed SDCs, diagnostics, and output handling on the Rust CLI."""
import json
from pathlib import Path
import random
import re
import shutil

from verify import BIN, ROOT, RTL, TOP, verify_output_digests
from verification_io import Fixture, run_logged, sha, write_json

BUILD = ROOT / "build" / "contracts"
FIELDS = re.compile(r"^set (\{([^{}]+)\}|([^\s]+)) \{\}$", re.M)
MOCK_STA = """
proc get_ports {s} {return $s}
proc get_pins {s} {return $s}
proc create_clock {args} {puts CREATE_CLOCK}
proc set_false_path {args} {puts FALSE_PATH}
proc set_multicycle_path {args} {puts MULTICYCLE}
"""

SAME_ACTUAL = """
module child(inclk src; inclk dst; input level @(posedge src); output out;);
wire out @(posedge dst) = level.sync(3) | 1'b0;
endmodule
module parent(inclk clk; input level @(posedge clk); output out;);
child inst(.src(clk), .dst(clk), .level(level), .out(wire out));
endmodule
"""
OPAQUE_IP = """extern module block(output status;);
module parent(inclk clk; output y;);
block u(.status(wire raw));
wire y = raw ^ 1'b0;
endmodule
"""
PAD_READ = """module top(inclk clk; inout pin @(posedge clk); output y;);
wire y = pin.i ^ 1'b0;
endmodule
"""
ASYNC_PARTIAL = """module top(inclk clk; inrst rst; output y.q;);
reg [7:0] y @(posedge clk or posedge rst);
if (rst.sync(3)) y.d[3:0] = 4'd0;
else y.d = 8'd0;
endmodule
"""
SYNC_CASE = """module top(inclk ca; inclk cb; input b @(posedge ca); output y;);
wire y @(posedge cb) = INSERT;
endmodule
"""


def render_sdc(text, values):
    def replace(match):
        name = match.group(2) or match.group(3)
        return f"set {match.group(1)} {{{values.get(name, '')}}}"
    return FIELDS.sub(replace, text)


def check_tcl(text, label, error_key=None):
    script = BUILD/(label+".tcl")
    script.write_text(MOCK_STA + "\n" + text)
    result = run_logged(["tclsh", script], BUILD/label)
    if error_key is not None:
        if not result.returncode or not any(prefix + error_key in result.stderr for prefix in ("Fill ", "Review ")) or result.stdout:
            raise AssertionError(f"{label}: missing fail-closed diagnostic for {error_key}: {result.stderr}")
    elif result.returncode:
        raise AssertionError(f"{label}: unexpected Tcl error: {result.stderr}")
    return result.stdout.splitlines()


def run_sdc_examples():
    checks = []
    for name in sorted(TOP):
        sdc = RTL / (name + ".sdc")
        text = sdc.read_text()
        keys = [m.group(2) or m.group(3) for m in FIELDS.finditer(text)]
        if not keys or not keys[0].startswith("CV_PERIOD_"):
            raise AssertionError(f"{name}: missing clock period placeholder")
        check_tcl(text, name+"-blank", keys[0])
        filled = {k: ("12.5" if k.startswith("CV_PERIOD_") else "1" if k.endswith("_REVIEWED") else "mapped_pin_"+k)
                  for k in keys}
        commands = check_tcl(render_sdc(text, filled), name+"-filled")
        counts = {command: commands.count(command) for command in set(commands)}
        if counts.get("FALSE_PATH", 0) != sum(key.startswith("CV_SYNC_") for key in keys):
            raise AssertionError(f"{name}: false paths must select only the first stage")
        for index, key in enumerate(keys):
            check_tcl(render_sdc(text, {**filled, key: ""}), f"{name}-missing-{index}", key)
        checks.append({"example": name, "sdc_sha256": sha(sdc), "blank_template_rejected": True,
                       "isolated_missing_fields": len(keys), "mock_commands": counts})
        if name == "async_fifo":
            if "MULTICYCLE" in commands or "set_false_path -to [get_pins $CV_LANE" in text:
                raise AssertionError("unexpected data or lane exception")
            setup = next(k for k in keys if k.startswith("CV_BUS_"))
            hold = next(k for k in keys if k.startswith("CV_CDC_") and k.endswith("_REVIEWED"))
            period = keys[0]
            for i, (k, value) in enumerate(((period, "0"), (period, "-1"), (period, "Inf"),
                                            (period, "text"), (setup, "0"), (setup, "1.5"),
                                            (hold, "-1"), (hold, "0.5"))):
                check_tcl(render_sdc(text, {**filled, k: value}), f"fifo-invalid-{i}", k)
            first = next(k for k in keys if k.endswith("_FIRST_D"))
            check_tcl(render_sdc(text, {**filled, first:"p1 p2"}), "fifo-extra-pin", first)
            for suffix in ("_FROM","_TO","_FIRST_D"):
                key = next(k for k in keys if k.endswith(suffix))
                # A nonempty selector can still resolve to zero physical pins.
                missing = render_sdc(text, filled).replace("get_pins $"+key, "get_pins {}")
                check_tcl(missing, "fifo-empty"+suffix, key)
            checks[-1]["invalid_values_rejected"] = 12
    return checks


def compile_sdc(source, name):
    file = BUILD/(name+".cv")
    file.write_text(source)
    result = run_logged([BIN, file, "--emit", "sdc"], BUILD/(name+"-compile"))
    if result.returncode:
        raise AssertionError(result.stderr)
    return result.stdout


def extra_sdc_checks():
    text = compile_sdc((ROOT/"showcase/groups.cv").read_text(), "independent-groups")
    first, second = "CV_SYNC_1_FIRST_D", "CV_SYNC_2_FIRST_D"
    values = {"CV_PERIOD_clk":"10", "CV_PERIOD_src":"12", first:"east/D", second:"west/D"}
    if check_tcl(render_sdc(text,values), "groups-ok").count("FALSE_PATH") != 2:
        raise AssertionError("expected a separate first-stage D selector per group")
    for bad, suffix in [("", "missing"), ("west/D west/Q", "wide"), ("east/D", "duplicate")]:
        check_tcl(render_sdc(text, {**values, second:bad}), "groups-"+suffix, second)
    # Distinct strings can resolve to the same underlying object.
    alias = "proc get_object_name {pins} {return merged/D}\n" + text
    check_tcl(render_sdc(alias, values), "groups-merged", second)

    text = compile_sdc(SAME_ACTUAL, "same-actual-clock")
    if "same actual domain; no false path" not in text or "set_false_path" in text:
        raise AssertionError("mapped clocks sharing identity must not receive an async false path")
    text = compile_sdc("module m(inclk clk$source;); endmodule", "tcl-clock-id")
    check_tcl(text, "tcl-clock-id-blank", "CV_PERIOD_clk$source")
    commands = check_tcl(render_sdc(text, {"CV_PERIOD_clk$source": "10"}), "tcl-clock-id-filled")
    if commands != ["CREATE_CLOCK"]:
        raise AssertionError("dollar sign in a clock identifier must not trigger Tcl substitution")


def negative_cases():
    cases = [
        Fixture("opaque-alias", OPAQUE_IP, expected_error="UNKNOWN_DOMAIN"),
        Fixture("raw-pad-alias", PAD_READ, expected_error="PAD_READ"),
        Fixture("partial-async-reset", ASYNC_PARTIAL, expected_error="RESET_VALUE"),
        Fixture("slice-sync-alias", SYNC_CASE.replace("INSERT", "(b.sync(3))[0]"), expected_error="SYNC_ALIAS"),
        Fixture("chained-sync-alias", SYNC_CASE.replace("INSERT", "(b.sync(3))[0].sync(3) | 1'b0"),
                expected_error="SYNC_SOURCE"),
        Fixture("wrong-sync-min", SYNC_CASE.replace("INSERT", "b.sync(3) | 1'b0"), minimum=4,
                expected_error="SYNC_MIN"),
        Fixture("invalid-decimal-unknown", SYNC_CASE.replace("INSERT", "8'd1x"),
                expected_error="LITERAL"),
        Fixture("unterminated-comment", "/* left open", expected_error="LEX"),
        Fixture("corrupt-utf8-token", "module 驗證(inclk clk;); endmodule", expected_error="LEX"),
    ]
    rng = random.Random(60491)
    invalid_chars = ["]", "::", "else", "->", "@", "/*", "1'b2", "?", "驚"]
    for i in range(96):
        # The grammar requires an expression after '='. A deliberately unbalanced
        # closing bracket exercises nested parsing, and varied tokens stress lexing.
        garbage = " ".join(rng.choices(invalid_chars, k=rng.randrange(1, 28)))
        cases.append(Fixture(f"malformed-{i:02d}", SYNC_CASE.replace("INSERT", "] "+garbage)))
    for fixture in cases:
        file = BUILD/(fixture.name+".cv")
        file.write_text(fixture.source)
        dest = BUILD/(fixture.name+".v")
        manifest = BUILD/(fixture.name+".json")
        sdc = BUILD/(fixture.name+".sdc")
        for path in (dest, manifest, sdc):
            path.unlink(missing_ok=True)
        p = run_logged([BIN, file, "--sync-min", fixture.minimum, "-o", dest,
                        "--manifest", manifest, "--sdc", sdc], BUILD/fixture.name)
        expected = ("error[" + fixture.expected_error + "]") if fixture.expected_error else "error["
        if (p.returncode != 1 or expected not in p.stderr or str(file) not in p.stderr
                or "^" not in p.stderr or "panicked" in p.stderr.lower()
                or p.stdout or any(path.exists() for path in (dest, manifest, sdc))):
            raise AssertionError(f"{fixture.name}: invalid-input CLI contract failed: {p.stderr}")
    return len(cases)


def cli_checks():
    file = BUILD/"cli.cv"
    original = (ROOT/"examples"/"quickstart.cv").read_text()
    file.write_text(original)
    output = BUILD/"cli.v"
    output.unlink(missing_ok=True)
    check = run_logged([BIN, file, "--check", "-o", output], BUILD/"cli-check")
    if check.returncode or check.stdout or output.exists():
        raise AssertionError("check-only must not write primary RTL")
    for alias in (file, file.parent/".."/file.parent.name/file.name):
        result = run_logged([BIN, file, "-o", output, "--manifest", alias], BUILD/"cli-input-alias")
        if not result.returncode or file.read_text() != original or output.exists():
            raise AssertionError("unsafe output path accepted or partial artifacts left")
    dup = run_logged([BIN, file, "-o", output, "--manifest", output], BUILD/"cli-duplicate-path")
    if not dup.returncode or output.exists():
        raise AssertionError("duplicate destinations must fail before writes")
    for mode, marker in (("verilog", "module counter"), ("sdc", "CV_PERIOD_clk"), ("manifest", '"ports"')):
        result = run_logged([BIN, file, "--emit", mode], BUILD/("cli-"+mode))
        if result.returncode or marker not in result.stdout:
            raise AssertionError(f"invalid {mode} CLI result")
    first, second = BUILD/"child.cv", BUILD/"parent.cv"
    cut = SAME_ACTUAL.index("module parent")
    first.write_text(SAME_ACTUAL[:cut])
    second.write_text(SAME_ACTUAL[cut:])
    result = run_logged([BIN, second, first], BUILD/"cli-multifile")
    if result.returncode or "module child" not in result.stdout or "module parent" not in result.stdout:
        raise AssertionError("two-file build and instance dependency ordering failed")


def main():
    if not shutil.which("tclsh"):
        raise SystemExit("tclsh is required for the SDC contract checks")
    BUILD.mkdir(parents=True, exist_ok=True)
    summary = BUILD/"summary.json"
    summary.unlink(missing_ok=True)
    verify_output_digests()
    sdc_checks = run_sdc_examples()
    extra_sdc_checks()
    cli_checks()
    invalid = negative_cases()
    write_json(summary, {"passed": True, "sdc_examples": sdc_checks, "negative_cases": invalid,
                         "seed": 60491, "cli_modes_and_output_paths": "passed",
                         "same_clock_sdc": "passed", "special_tcl_clock_name": "passed"})
    print(f"PASS {len(sdc_checks)} fail-closed SDC templates and {invalid} rejected CLI inputs")


if __name__ == "__main__":
    main()
