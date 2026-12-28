#!/usr/bin/env python3
"""Regenerate RTL/SDC/metadata from Rust and run independent regressions.

Requires Rust >= 1.75, Python >= 3.9, Icarus Verilog and (only with
--with-yosys) Yosys. Missing executable or failed test is a nonzero exit.
"""
import argparse, pathlib, shutil, subprocess, sys, json

from verification_io import sha
from score_interfaces import score_i2c, score_pipeline

ROOT = pathlib.Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
RTL = BUILD / "rtl"
REG = BUILD / "regression"
BIN = ROOT / "target" / "release" / ("clockverilog.exe" if sys.platform == "win32" else "clockverilog")
TOP = {
    "quickstart": "counter", "async_fifo": "async_fifo", "apb_master": "apb_master",
    "apb_onehot": "apb_onehot", "onehot": "onehot_controller", "i2c_master": "i2c_master",
    "events": "pulse_test", "comb": "comb", "reset_modes": "reset_modes", "pipeline": "pipeline",
    "latch": "deliberate_latch", "clock_gate": "clock_gate", "sync": "sync_demo",
    "array_concat": "array_concat", "instance": "instance_example", "external_ip": "external_ip",
    "reset_logic": "reset_logic", "fsm_async": "fsm_async",
}
def run(args, *, cwd=ROOT, log=None):
    command = [str(a) for a in args]
    print("+", " ".join(command), flush=True)
    p = subprocess.run(command, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=120)
    if log:
        pathlib.Path(log).write_text(p.stdout)
    if p.returncode:
        print(p.stdout, file=sys.stderr)
        raise SystemExit(f"FAILED ({p.returncode}): {' '.join(command)}")
    return p.stdout

def simulate(name, top, rtl, tb, *, directory=REG, models=(), flags=(), runtime=()):
    vvp = directory / (name + ".vvp")
    run(["iverilog", "-g2005", *flags, "-s", top, "-o", vvp, rtl, *models, tb],
        log=directory / (name + ".compile.log"))
    log = directory / (name + ".trace")
    result = run(["vvp", vvp, *runtime], log=log)
    return log, result


def prepare_baseline(directory):
    generated = directory / "generated"
    generated.mkdir(parents=True, exist_ok=True)
    suites = []
    for tag, args in (
        ("normal", ["--seed", "817"]),
        ("reverse", ["--reverse", "--seed", "2701"]),
        ("drift", ["--drift", "--seed", "4019"]),
    ):
        name = "fifo_" + tag
        tb = generated / (name + ".v")
        run([sys.executable, ROOT/"scripts/make_tb.py", "--out", tb, *args], cwd=directory)
        suites.append((name, "async_fifo", "tb_fifo", "u_dut", tb))
    run([sys.executable, ROOT/"scripts/make_fsm_vectors.py"], cwd=directory)
    suites.extend((n, n, "tb_"+n, "u_dut", generated/("tb_"+n+".v"))
                  for n in ("onehot", "apb_master", "apb_onehot"))
    run([sys.executable, ROOT/"scripts/make_pulse.py"], cwd=directory)
    suites.append(("pulse", "events", "tb_pulse", "u_dut", generated/"tb_pulse.v"))
    suites.extend((n, "i2c_master" if n == "i2c" else n, "tb_"+n, "dut", ROOT/"tests"/("tb_"+n+".v"))
                  for n in ("i2c", "pipeline"))
    return suites


def score_baseline(name, trace, vectors, report):
    generated = vectors / "generated"
    if name.startswith("fifo_"):
        run([sys.executable, ROOT/"scripts/score.py", trace, generated/(name+".json"), "--out", report])
    elif name in ("onehot", "apb_master", "apb_onehot"):
        run([sys.executable, ROOT/"scripts/score_fsm.py", trace,
             generated/(name+"_expected.json")], log=report)
    elif name == "pulse":
        run([sys.executable, ROOT/"scripts/score_pulse.py", trace], cwd=vectors, log=report)
    else:
        log = trace.read_text()
        marker = ("PASS I2C write/read/stretch/address-NACK/data-NACK" if name == "i2c"
                  else "PASS pipeline latency and operand alignment")
        if log.splitlines().count(marker) != 1 or any(line.startswith("FAIL") for line in log.splitlines()):
            raise SystemExit("FAILED: " + str(trace))
        score = score_i2c(log.splitlines()) if name == "i2c" else score_pipeline(log.splitlines())
        report.write_text(json.dumps(score, indent=2) + "\n")
    return json.loads(report.read_text())


def run_baseline(suites, rtl_paths, directory, vectors):
    directory.mkdir(parents=True, exist_ok=True)
    reports = {}
    for name, design, top, _, tb in suites:
        log, _ = simulate(name, top, rtl_paths[design], tb, directory=directory)
        reports[name] = score_baseline(name, log, vectors, directory/(name+".score.json"))
    return reports


def output_digests():
    paths = [BIN, *(ROOT / "examples").glob("*.cv")]
    paths.extend(RTL / (name + ext) for name in TOP for ext in (".v", ".sdc", ".json"))
    return {str(path.relative_to(ROOT)): sha(path) for path in paths}


def verify_output_digests():
    summary = BUILD / "summary.json"
    error = "Run python3 scripts/verify.py for the current Rust build and examples first"
    if not summary.is_file():
        raise SystemExit(error)
    report = json.loads(summary.read_text())
    if report.get("sha256") != output_digests():
        raise SystemExit(error)


def yosys_values(value):
    if isinstance(value, dict):
        return {k: yosys_values(v) for k, v in value.items()}
    if isinstance(value, list):
        return [yosys_values(v) for v in value]
    if isinstance(value, bool):
        return int(value)
    return "" if value is None else value


def budget(name):
    return ["-f", "256"] if name in ("apb_master", "apb_onehot", "i2c_master") else []


def check_json(name, src, directory):
    path = RTL / (name + ".json")
    data = json.loads(path.read_text())
    native = subprocess.check_output([BIN, src, *budget(name), "--emit", "manifest"], text=True, timeout=30)
    if data["clockverilog"] != yosys_values(json.loads(native)):
        raise AssertionError(f"{name}: metadata changed during export")
    if set(data["modules"]) != set(data["clockverilog"]["ports"]):
        raise AssertionError(f"{name}: incomplete module set")
    top = TOP[name]
    dest = directory / (name + ".v")
    flow = f"read_json {json.dumps(str(path))}; hierarchy -check -top {top}; check -assert"
    if name == "external_ip":
        if "blackbox" not in data["modules"]["clock_source"]["attributes"]:
            raise AssertionError("external declaration missing blackbox attribute")
        flow += f'; read_verilog {json.dumps(str(ROOT / "tests/external_stub.v"))}; hierarchy -check -top {top}; check -assert'
    flow += f"; write_verilog -noattr {json.dumps(str(dest))}"
    run(["yosys", "-p", flow], log=directory / (name + ".log"))
    return dest


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--compile-only", action="store_true", help="Rust tests and RTL elaboration only; no behavioral/synthesis claims")
    p.add_argument("--skip-synthesis", action="store_true", help="Run simulations but omit Yosys checks")
    p.add_argument("--with-yosys", action="store_true", help="Also export and test optional Yosys netlists")
    a = p.parse_args()
    a.skip_synthesis = a.skip_synthesis or not a.with_yosys
    summary = BUILD / "summary.json"
    summary.unlink(missing_ok=True)
    required = ["cargo", "iverilog"]
    if not a.compile_only: required += ["vvp"]
    if not a.compile_only and not a.skip_synthesis: required += ["yosys"]
    missing = [x for x in required if not shutil.which(x)]
    if missing: raise SystemExit("Missing required tools: " + ", ".join(missing))
    for path in [BUILD, RTL, REG]: path.mkdir(parents=True, exist_ok=True)
    run(["cargo", "check", "--locked", "--offline"], log=BUILD/"cargo-check.log")
    run(["cargo", "test", "--locked", "--offline"],log=BUILD/"cargo-test.log")
    run(["cargo", "build", "--release", "--locked", "--offline"],log=BUILD/"cargo-build.log")
    files = {p.stem: p for p in (ROOT/"examples").glob("*.cv")}
    if files.keys() != TOP.keys():
        raise SystemExit("Example/top manifest mismatch: " + str(files.keys() ^ TOP.keys()))
    with_yosys = not (a.compile_only or a.skip_synthesis)
    readback = BUILD / "readback"
    readback.mkdir(parents=True, exist_ok=True)
    recovered = {}
    latch_counts = {"latch": 1, "clock_gate": 2}
    for name,src in sorted(files.items()):
        rtl = RTL/(name+".v")
        extra = [ROOT/"tests/external_stub.v"] if name=="external_ip" else []
        run([BIN,src,*budget(name),"--top",TOP[name],"-o",rtl,"--sdc",RTL/(name+".sdc"),"--json" if with_yosys else "--manifest",RTL/(name+".json")],
            log=RTL/(name+".clockverilog.log"))
        run(["iverilog","-g2005","-s",TOP[name],"-o",REG/(name+".elab.vvp"),rtl,*extra],
            log=REG/(name+".elab.log"))
        if with_yosys:
            recovered[name] = check_json(name, src, readback)
            sources = " ".join(json.dumps(str(path)) for path in [rtl, *extra])
            yosys_cmd = f"read_verilog {sources}; hierarchy -check -top {TOP[name]}; proc; opt; check -assert"
            yosys_cmd += "; select -assert-none t:$adlatch"
            if name in latch_counts:
                yosys_cmd += f"; select -assert-count {latch_counts[name]} t:$dlatch"
            else:
                yosys_cmd += "; select -assert-none t:$dlatch"
            yosys_cmd += "; stat"
            run(["yosys","-p",yosys_cmd],log=REG/(name+".synth.log"))
    tests = []
    if not a.compile_only:
        suites = prepare_baseline(REG)
        rtl_paths = {name: RTL/(name+".v") for name in files}
        scores = run_baseline(suites, rtl_paths, REG, REG)
        tests = list(scores)
        if with_yosys and scores != run_baseline(suites, recovered, readback, REG):
            raise AssertionError("Yosys JSON readback scoreboards differ from source RTL")
    summary.write_text(json.dumps({"json_readback": sorted(recovered),
        "json_behavioral_tests": tests if with_yosys else [], "rust_tests":"passed","rtl_elaboration":"passed",
        "sha256":output_digests(),
        "examples":sorted(files),"behavioral_tests":tests,
        "synthesis":"skipped" if a.skip_synthesis or a.compile_only else "passed",
        "expected_intentional_latches":latch_counts,
        "mode":"compile-only" if a.compile_only else "regression"},indent=2)+"\n")
    print(summary.read_text())
if __name__=="__main__": main()
