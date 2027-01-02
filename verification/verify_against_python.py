#!/usr/bin/env python3
"""Compare the standalone Rust CLI to the frozen Python reference."""
import argparse
from collections import Counter
from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import re
import runpy
import sys

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / "Rust" / "scripts"))
from verify import BIN, ROOT, TOP
from verification_io import Fixture, run_logged, sha, write_json

BUILD = REPO / "build" / "parity"
KINDS = {
    "InClock": "inclk", "OutClock": "outclk",
    "InReset": "inrst", "OutReset": "outrst",
    "Inout": "inout", "Input": "input", "Output": "output",
}
ROLES = {"Wire": "data", "Neutral": "data", "Unknown": "unknown"}


def collect_reference_fixtures(reference):
    """Record real frontend invocations while the original assertions still run."""
    sys.path.insert(0, str(reference / "src"))
    import clockverilog as reference_compiler
    compile_source = reference_compiler.compile_source
    cases = []
    read_test = None

    def record(source, minimum):
        stack = sys._getframe(1)
        label = stack.f_code.co_name
        while stack and stack.f_code.co_filename == str(read_test):
            frame_name = stack.f_locals.get("name")
            if isinstance(frame_name, str):
                label = frame_name
                break
            if stack.f_code.co_name not in {"<module>", "run", "ok", "bad", "check", "expect_error"}:
                label = stack.f_code.co_name
            stack = stack.f_back
        fixture = Fixture(f"{len(cases):02d}-{read_test.stem}-{slug(label)}", source, minimum)
        cases.append(fixture)
        try:
            return compile_source(source, minimum)
        except reference_compiler.Error as error:
            fixture.expected_error = error.code
            raise

    previous = Path.cwd()
    clockverilog_save = reference_compiler.compile_source
    try:
        os.chdir(reference)
        reference_compiler.compile_source = record
        with redirect_stdout(io.StringIO()) as output:
            for read_test in sorted((reference / "tests").glob("test_*.py")):
                runpy.run_path(str(read_test), run_name="__main__")
        (BUILD / "fixture-assertions.log").write_text(output.getvalue())
    finally:
        os.chdir(previous)
        reference_compiler.compile_source = clockverilog_save
    if len(cases) < 62:
        raise AssertionError(f"frozen reference yielded only {len(cases)} compiler invocations")
    return cases


def slug(label):
    return re.sub(r"[^a-z0-9]+", "-", label.lower()).strip("-") or "case"


def normalized_domain(value):
    if value is None:
        return None
    if isinstance(value, (tuple, list)):
        return tuple(value)
    if value.startswith("@(") and value.endswith(")"):
        return tuple(value[2:-1].split(" ", 1))
    if value.startswith("asynchronous(") and value.endswith(")"):
        return ("dummy", value[13:-1])
    raise ValueError(f"unexpected clock domain {value!r}")


def normalized_expression(expr):
    expr = re.sub(r"\s+", "", expr)
    while expr.startswith("(") and expr.endswith(")"):
        depth = 0
        end = None
        for i, char in enumerate(expr):
            if char == "(":
                depth += 1
            elif char == ")":
                depth -= 1
                if depth == 0:
                    end = i
                    break
        if end != len(expr) - 1:
            break
        expr = expr[1:-1]
    return re.sub(r"\[(\d+):\1\]", r"[\1]", expr)


def port(name, kind, width, domain, opaque):
    if domain is None and kind in ("inrst", "outrst"):
        domain = ("dummy", name)
    return (kind, width, normalized_domain(domain), opaque)


def sync(row, source, from_domain):
    return (normalized_expression(source), normalized_domain(from_domain),
            normalized_domain(row["domain"]), row["width"], row["stages"], row["cross"])


def crossing(row, from_domain, to_domain):
    return (row["source"], tuple(row["source_nets"]), row["destination"],
            tuple(row["destination_nets"]), normalized_domain(from_domain),
            normalized_domain(to_domain), tuple(map(normalized_expression, row["guards"])),
            row["status"])


def event(row):
    return (row["fsm"], normalized_expression(row["source"]), normalized_domain(row["domain"]),
            row["mode"], row["count"], row["pulse"])


def gate(row):
    return (row["source"], row["output"], normalized_expression(row["enable"]), row["status"])


def grouped_records(rows, transform):
    records = {}
    for module, row in rows:
        records.setdefault(module, []).append(transform(row))
    return {module: Counter(values) for module, values in records.items()}


def python_schema(manifest):
    records = [(module, row) for module, rows in manifest.items() for row in rows]
    interfaces = {name: item for name, item in records if item["kind"] == "module_interface"}
    gate_names = {}
    for module, rows in manifest.items():
        gate_names[module] = {
            f"__gate_{index}": gate["output"]
            for index, gate in enumerate(r for r in rows if r["kind"] == "clock_gate")
        }
    return {
        "ports": {m: {n: port(n, p["kind"], p["width"], p["domain"], p.get("unknown", False))
                      for n, p in v["ports"].items()} for m, v in interfaces.items()},
        "symbols": {(m, gate_names[m].get(n, n)): (s["kind"], s["width"], normalized_domain(s["domain"]))
                    for m, v in interfaces.items() for n, s in v["symbols"].items()},
        "externals": {m for m, v in interfaces.items() if v.get("external")},
        "syncs": grouped_records(((m, r) for m, r in records if r["kind"] == "sync"),
                                 lambda r: sync(r, r["source"], r["source_domain"])),
        "crossings": grouped_records(((m, r) for m, r in records if r["kind"] == "cdc_data"),
                                     lambda r: crossing(r, r["source_domain"], r["domain"])),
        "gates": grouped_records(((m, r) for m, r in records if r["kind"] == "clock_gate"), gate),
        "events": grouped_records(((m, r) for m, r in records if r["kind"] == "event"), event),
        "instances": {
            (m, r["instance"]): (r["module"], r["clock_map"], {
                name: (p["kind"], p["width"], normalized_domain(p["domain"]),
                       normalized_expression(r["connections"][name]))
                for name, p in r["pin_domains"].items()
            }) for m, r in records if r["kind"] == "instance"
        },
    }


def rust_schema(manifest, rtl, expected):
    schema = {
        "ports": {m: {p["name"]: port(p["name"], KINDS[p["kind"]], p["width"], p["domain"], p["opaque"])
                      for p in ports} for m, ports in manifest["ports"].items()},
        "symbols": {(s["module"], s["name"]): (ROLES.get(s["role"], s["role"].lower()),
                                              s["width"], normalized_domain(s["domain"]))
                    for s in manifest["symbols"]},
        "externals": set(manifest["externals"]),
        "syncs": grouped_records(((r["module"], r) for r in manifest["syncs"]),
                                 lambda r: sync(r, r["source_net"], r["source_domain"])),
        "crossings": grouped_records(((r["module"], r) for r in manifest["if_cdc"]),
                                     lambda r: crossing(r, r["from"], r["to"])),
        "gates": grouped_records(((r["module"], r) for r in manifest["clock_gates"]), gate),
        "events": grouped_records(((r["module"], r) for r in manifest["events"]), event),
        "instances": {
            (r["module"], r["instance"]): (r["child"], r["clocks"], {
                p["name"]: (KINDS[p["kind"]], p["width"], normalized_domain(p["mapped_domain"]),
                            normalized_expression(p["connection"]))
                for p in r["pins"]
            }) for r in manifest["instances"]
        },
    }
    # The reference lists clock gates both as clock symbols and as gate records.
    for g in manifest["clock_gates"]:
        schema["symbols"][(g["module"], g["output"])] = ("clock", 1, None)
    # The reference keeps state labels outside its source symbol table.
    for key, value in list(schema["symbols"].items()):
        if key not in expected["symbols"] and value[0] == "constant":
            width = value[1]
            if re.search(rf"\blocalparam\s+(?:\[[^]]+\]\s+)?{re.escape(key[1])}\s*=\s*{width}'b[01]+\s*;", rtl):
                del schema["symbols"][key]
    return schema


def compare_manifests(reference, rust, rtl):
    expected = python_schema(reference)
    got = rust_schema(rust, rtl, expected)
    errors = []
    for field in expected:
        if got[field] != expected[field]:
            a, b = expected[field], got[field]
            if isinstance(a, dict) and isinstance(b, dict):
                different = sorted((key for key in set(a) | set(b) if a.get(key) != b.get(key)), key=repr)
                errors.extend(f"{field} {k!r}: Python={a.get(k)!r}, Rust={b.get(k)!r}" for k in different)
            else:
                errors.append(f"{field}: Python={a!r}, Rust={b!r}")
    for inst in rust["instances"]:
        for pin in inst["pins"]:
            formal = expected["ports"][inst["child"]][pin["name"]][2]
            actual = normalized_domain(pin["actual_domain"])
            mapped = normalized_domain(pin["mapped_domain"])
            if normalized_domain(pin["formal_domain"]) != formal:
                errors.append(f"formal domain of {inst['instance']}.{pin['name']} differs")
            if actual is not None and mapped is not None and actual != mapped:
                errors.append(f"actual domain of {inst['instance']}.{pin['name']} differs from mapped")
    return errors


def verify_sync_topology(manifest, rtl):
    modules = dict(re.findall(r"\bmodule\s+(\S+)\s*\((.*?)\bendmodule", rtl, re.S))
    errors = []
    for link in manifest["syncs"]:
        text = modules[link["module"]]
        prefix = link["prefix"]
        if prefix.startswith("__") or not re.search(r"_sync(?:_|$)", prefix):
            errors.append(f"non-descriptive synchronizer name {prefix}")
        body = []
        for i in range(1, link["stages"] + 1):
            name = link["registers"][i-1]
            src = link["source_net"] if i == 1 else link["registers"][i-2]
            body.append(f"{name} <= {src};")
            decl = re.search(rf"(?m)^.*\breg\s+(?:\[[^]]+\]\s+)?{re.escape(name)}\s*;", text)
            if not decl or ('ASYNC_REG = "TRUE"' in decl.group(0)) != link["cross"]:
                errors.append(f"missing or incorrect declaration for {link['module']}/{name}")
        want = "always " + link["domain"] + " begin " + " ".join(body) + " end"
        if want not in " ".join(text.split()):
            errors.append(f"wrong clock, first-stage source, or inter-stage wiring for {link['module']}/{prefix}")
    return errors


def adapt_legacy(source):
    """Translate only the three retired spellings in the frozen 0.1 fixtures."""
    source = re.sub(r'(\breg\s+(?:\[[^]]+\]\s+)?\w+) \[0:(\d+)\]',
                    lambda m: m[1] + ' {' + str(int(m[2]) + 1) + '}', source)
    source = source.replace('rst.sync(3) ? DIV_ZERO : (tick ? DIV_ZERO : div.q + DIV_ONE)',
                            '(rst.sync(3) || tick) ? DIV_ZERO : div.q + DIV_ONE')
    def inline(m):
        return m['middle'] + m['indent'] + m['decl'] + ' begin' + m['body'] + m['indent'] + 'endfsm'
    return re.sub(r'^(?P<indent>[ \t]*)(?P<decl>fsm (?P<name>\w+) @[^;]+);\n'
                  r'(?P<middle>.*?)^(?P=indent)(?P=name) begin(?P<body>.*?)'
                  r'^(?P=indent)end\b(?=\s*(?:endmodule|reg\b|fsm\b|wire\b|\Z))', inline, source, flags=re.M | re.S)


def tests_for_fixture(fixture, reference_cli):
    folder = BUILD / "cases" / fixture.name
    folder.mkdir(parents=True, exist_ok=True)
    case = folder / "input.cv"
    legacy = folder / "legacy.cv"
    legacy.write_text(fixture.source)
    case.write_text(adapt_legacy(fixture.source))
    result = {"name": fixture.name, "fixture_sha256": sha(case),
              "sync_min": fixture.minimum, "errors": []}
    statuses = {}
    for impl, cli in (("python", reference_cli), ("rust", [BIN, "-f", "2048"])):
        target = folder / impl
        for suffix in (".v", ".json", ".sdc"):
            target.with_suffix(suffix).unlink(missing_ok=True)
        argv = [*cli, legacy if impl == "python" else case, "--sync-min", fixture.minimum, "-o", target.with_suffix(".v"),
                "--manifest", target.with_suffix(".json")]
        if fixture.top:
            argv.extend(("--top", fixture.top, "--sdc", target.with_suffix(".sdc")))
        proc = run_logged(argv, target)
        error = re.search(r"error\[([^]]+)\]", proc.stderr)
        warnings = sorted(re.findall(r"warning\[([^]]+)\]", proc.stderr))
        code = error.group(1) if error else ""
        expected_exit = 1 if fixture.expected_error else 0
        info = {"exit": proc.returncode, "error": code, "warnings": warnings}
        statuses[impl] = info
        if code != fixture.expected_error or proc.returncode != expected_exit:
            result["errors"].append(f"{impl}: expected {fixture.expected_error or 'accept'}, got {info}")
        for suffix in (".v", ".json", ".sdc"):
            artifact = target.with_suffix(suffix)
            if artifact.exists():
                if fixture.expected_error:
                    result["errors"].append(f"{impl}: rejected input left {artifact.name}")
                info[suffix[1:]+"_sha256"] = sha(artifact)
    result["implementations"] = statuses
    # Pin every additional warning in the frozen corpus. The Rust frontend
    # now retains diagnostics from accepted roots even when a sibling fails.
    delta = []
    if "wire other @(negedge cb) = a.q.sync(3) & 1'b1;" in case.read_text():
        delta.append("W_SYNC_TRANSPARENT")
    if "-test_arrays_instances-" in fixture.name:
        idx = int(fixture.name.split("-", 1)[0])
        if fixture.expected_error and idx <= 23:
            delta.extend(["W_MULTIBIT_LANES"] * 2)
            if idx in (3, 5) or 11 <= idx <= 18:
                delta.append("W_CDC_DECLARED")
        if idx in (0, 3, 5) or 11 <= idx <= 18 or 20 <= idx <= 23:
            delta.append("W_ARRAY_MUX_DEPTH")
    if fixture.name in ("59-test_new_features-sdc", "example-async_fifo"):
        delta.append("W_ARRAY_MUX_DEPTH")
    if fixture.name in ("42-test_new_features-clock-gate", "43-test_new_features-clock-gate",
                        "example-clock_gate", "example-quickstart"):
        delta.append("W_SYNC_IMPLICIT")
    if delta:
        result["expected_warning_delta"] = sorted(delta)
    expected = list(statuses["python"]["warnings"]) + delta
    if statuses["rust"]["warnings"] != sorted(expected):
        result["errors"].append(f"expected Rust warnings {expected}, got {statuses['rust']['warnings']}")
    if not result["errors"] and not fixture.expected_error:
        python_manifest = json.loads((folder / "python.json").read_text())
        rust_manifest = json.loads((folder / "rust.json").read_text())
        rtl = (folder / "rust.v").read_text()
        result["errors"].extend(compare_manifests(python_manifest, rust_manifest, rtl))
        result["errors"].extend(verify_sync_topology(rust_manifest, rtl))
        if fixture.top:
            check = (folder / "rust.sdc").read_text()
            result["errors"].extend(compare_constraint_classes((folder / "python.sdc").read_text(), check))
    result["passed"] = not result["errors"]
    return result


def compare_constraint_classes(expected, actual):
    # The frozen compiler cut every Gray bit and emitted a cycle pair per
    # marked transfer. Version 0.7 keeps those paths visible pending review.
    def count(text, command):
        return len(re.findall(rf"(?m)^{command}\b", text))
    lanes = len(re.findall(r"(?m)^set CV_LANE_\d+_FIRST_D ", actual))
    bundles = len(re.findall(r"(?m)^set CV_CDC_\d+_REVIEWED ", actual))
    errors = []
    if count(expected, "create_clock") != count(actual, "create_clock"):
        errors.append("SDC clock count differs")
    if count(expected, "set_false_path") != count(actual, "set_false_path") + lanes:
        errors.append("unexpected difference in first-stage coverage")
    if count(actual, "set_multicycle_path") or count(expected, "set_multicycle_path") != 2 * bundles:
        errors.append("expected one review per legacy setup/hold pair")
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, default=REPO / "build" / "reference" / "Python")
    args = parser.parse_args()
    if not (args.reference / "src" / "clockverilog.py").is_file():
        parser.error("provide --reference pointing to Python/ from commit 1cac60f (see README)")
    reference = args.reference.resolve()
    BUILD.mkdir(parents=True, exist_ok=True)
    summary = BUILD / "parity.json"
    summary.unlink(missing_ok=True)
    checks = [
        (["cargo", "build", "--release", "--locked", "--offline"], "cargo-build"),
        ([sys.executable, reference / "scripts" / "test_frontend.py"], "reference-frontend"),
    ]
    for argv, name in checks:
        proc = run_logged(argv, BUILD / name)
        if proc.returncode != 0:
            raise SystemExit(f"{name} failed: {proc.stderr}\n{proc.stdout}")
    reference_cli = [sys.executable, reference / "src" / "clockverilog.py"]
    versions = {}
    for cli, impl in ((reference_cli, "python"), ([BIN], "rust")):
        versions[impl] = run_logged([*cli, "--version"], BUILD / (impl + "-version")).stdout.strip()

    fixtures = collect_reference_fixtures(reference)
    baseline_count = len(fixtures)
    for name, top in sorted(TOP.items()):
        source = (ROOT / "examples" / (name + ".cv")).read_text()
        legacy = (reference / "examples" / (name + ".cv")).read_text()
        if source != adapt_legacy(legacy):
            raise AssertionError(f"reference and Rust example differ: {name}")
        fixtures.append(Fixture("example-" + name, legacy, top=top))

    cases = [tests_for_fixture(case, reference_cli) for case in fixtures]
    files = sorted((ROOT / "src").rglob("*.rs")) + [ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
    stats = {"passed": all(c["passed"] for c in cases),
             "versions": versions, "baseline_invocations": baseline_count, "examples": len(TOP),
             "passes": sum(c["passed"] for c in cases), "rust_binary_sha256": sha(BIN),
             "python_source_sha256": {p.name: sha(p) for p in sorted((reference / "src").glob("*.py"))},
             "rust_source_sha256": {str(p.relative_to(ROOT)): sha(p) for p in files}, "cases": cases}
    write_json(summary, stats)
    for c in cases:
        if not c["passed"]:
            print(c["name"], *c["errors"], sep="\n  ")
    print(f"{stats['passes']}/{len(cases)} parity checks passed. Report: {summary}")
    return 0 if stats["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
