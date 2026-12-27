#!/usr/bin/env python3
"""Regenerate RTL/SDC/metadata from Python and run independent regressions.

Requires Python >= 3.9, Icarus Verilog and (unless explicitly
skipped) Yosys. Missing executable or failed test is a nonzero exit.
"""
import argparse, pathlib, shutil, subprocess, sys, json

ROOT = pathlib.Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
RTL = BUILD / "rtl"
REG = BUILD / "regression"
GENERATED = REG / "generated"
BIN = ROOT / "src" / "clockverilog.py"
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
    p = subprocess.run(command, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if log:
        pathlib.Path(log).write_text(p.stdout)
    if p.returncode:
        print(p.stdout, file=sys.stderr)
        raise SystemExit(f"FAILED ({p.returncode}): {' '.join(command)}")
    return p.stdout

def simulate(name, top, rtl, tb):
    vvp = REG / (name + ".vvp")
    run(["iverilog", "-g2005", "-s", top, "-o", vvp, rtl, tb], log=REG / (name + ".compile.log"))
    log = REG / (name + ".trace")
    result = run(["vvp", vvp], log=log)
    return log,result

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--compile-only", action="store_true", help="Python tests and RTL elaboration only; no behavioral/synthesis claims")
    p.add_argument("--skip-synthesis", action="store_true", help="Run simulations but omit Yosys checks")
    a = p.parse_args()
    required = ["iverilog"]
    if not a.compile_only: required += ["vvp"]
    if not a.compile_only and not a.skip_synthesis: required += ["yosys"]
    missing = [x for x in required if not shutil.which(x)]
    if missing: raise SystemExit("Missing required tools: " + ", ".join(missing))
    for path in [BUILD, RTL, REG, GENERATED]: path.mkdir(parents=True, exist_ok=True)
    # A failed run cannot inherit any prior pass report.
    summary = BUILD / "summary.json"
    if summary.exists(): summary.unlink()
    for test in sorted((ROOT/"tests").glob("test_*.py")):
        run([sys.executable,test],log=BUILD/(test.stem+".log"))
    files = {p.stem: p for p in (ROOT/"examples").glob("*.cv")}
    if files.keys() != TOP.keys():
        raise SystemExit("Example/top manifest mismatch: " + str(files.keys() ^ TOP.keys()))
    for name,src in sorted(files.items()):
        rtl = RTL/(name+".v")
        extra = [ROOT/"tests/external_stub.v"] if name=="external_ip" else []
        run([sys.executable,BIN,src,"--top",TOP[name],"-o",rtl,"--sdc",RTL/(name+".sdc"),"--manifest",RTL/(name+".json")],
            log=RTL/(name+".clockverilog.log"))
        run(["iverilog","-g2005","-s",TOP[name],"-o",REG/(name+".elab.vvp"),rtl,*extra],
            log=REG/(name+".elab.log"))
        if not a.compile_only and not a.skip_synthesis:
            # No accidental latch in ordinary logic; intentional ICG and latch exempt.
            yosys_cmd = "read_verilog " + " ".join(str(x) for x in [rtl,*extra]) + "; hierarchy -check -top " + TOP[name] + "; proc; opt; check -assert"
            if name not in {"latch","clock_gate"}: yosys_cmd += "; select -assert-none t:$dlatch t:$adlatch"
            yosys_cmd += "; stat"
            run(["yosys","-p",yosys_cmd],log=REG/(name+".synth.log"))
    tests=[]
    if not a.compile_only:
        for tag,args in [("normal",[]),("reverse",["--reverse"]),("drift",["--drift"])]:
            name="fifo_"+tag
            tb=GENERATED/(name+".v")
            run([sys.executable,ROOT/"scripts/make_tb.py","--out",tb,*args],cwd=REG)
            log,_=simulate(name,"tb_fifo",RTL/"async_fifo.v",tb)
            run([sys.executable,ROOT/"scripts/score.py",log,tb.with_suffix(".json"),"--out",REG/(name+".json")])
            tests.append(name)
        run([sys.executable,ROOT/"scripts/make_fsm_vectors.py"],cwd=REG)
        for name in ["onehot","apb_master","apb_onehot"]:
            log,_=simulate(name,"tb_"+name,RTL/(name+".v"),GENERATED/("tb_"+name+".v"))
            run([sys.executable,ROOT/"scripts/score_fsm.py",log,GENERATED/(name+"_expected.json")],log=REG/(name+".score.json"))
            tests.append(name)
        run([sys.executable,ROOT/"scripts/make_pulse.py"],cwd=REG)
        log,_=simulate("pulse","tb_pulse",RTL/"events.v",GENERATED/"tb_pulse.v")
        run([sys.executable,ROOT/"scripts/score_pulse.py",log],cwd=REG,log=REG/"pulse.score.json")
        tests.append("pulse")
        for name in ["i2c","pipeline"]:
            rtlname="i2c_master" if name=="i2c" else name
            log,result=simulate(name,"tb_"+name,RTL/(rtlname+".v"),ROOT/"tests"/("tb_"+name+".v"))
            if "PASS " not in result or "FAIL " in result: raise SystemExit("FAILED: "+str(log))
            tests.append(name)
    summary.write_text(json.dumps({"python_tests":"passed","rtl_elaboration":"passed",
        "examples":sorted(files),"behavioral_tests":tests,
        "synthesis":"skipped" if a.skip_synthesis or a.compile_only else "passed",
        "mode":"compile-only" if a.compile_only else "regression"},indent=2)+"\n")
    print(summary.read_text())
if __name__=="__main__": main()
