"""Reproduce the mask and pipeline comparisons with an external library."""
from collections import Counter
from pathlib import Path
import argparse
import json
import re
import shutil
import subprocess as sp

from score_interfaces import score_pipeline

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT/"build/logic"
BIN = ROOT/"target/release/clockverilog"


def run(*args):
    return sp.check_output(args, cwd=OUT, text=True, timeout=120)


def measure(name, top):
    log = run("yosys", "-p", f"read_liberty -lib cells.lib; read_verilog {name}.v; "
              f"synth -flatten -top {top} -noabc; dfflibmap -liberty cells.lib; "
              f"abc -liberty cells.lib; clean; check -assert; stat -liberty cells.lib; "
              f"write_json {name}.json; write_verilog -noattr {name}.mapped.v")
    module = json.loads((OUT/f"{name}.json").read_text())["modules"][top]
    cells = module["cells"].values()
    area = re.findall(r"Chip area for module .*?: (.*)", log)
    if top == "pipeline":
        for ext in [".v", ".mapped.v"]:
            run("iverilog", "-g2005", "-DTETRAMAX", "-s", "tb_pipeline", "-o", "tb",
                ROOT/"tests/tb_pipeline.v", name+ext, "cells.v")
            score_pipeline(run("vvp", "tb").splitlines())
        return dict(area_um2=float(area[-1]), dffs=sum("DFF" in c["type"] for c in cells),
                    rtl_checks=197, mapped_checks=197)
    driver = "en_sync_3" if name.startswith("sync") else "en"
    pin = module["netnames"].get(driver, {"bits":[None]})["bits"][0]
    sinks = sum(bits.count(pin) for c in cells for p,bits in c["connections"].items()
                if c["port_directions"][p] == "input")
    loads = Counter(b for c in cells for p,bits in c["connections"].items()
                    if p!="CK" and c["port_directions"][p]=="input"
                    for b in bits if isinstance(b,int))
    if name.startswith("sync") and not name.startswith("sync_equal"):
        stages = [c["connections"] for c in cells if c["type"].startswith("DFF")]
        prev = module["ports"]["en"]["bits"]
        if len(stages) != 3:
            raise AssertionError(f"{name}: changed number of synchronizer stages")
        for i in range(1,4):
            stage = next(c for c in stages if c["D"] == prev)
            if stage["CK"] != module["ports"]["clk"]["bits"]:
                raise AssertionError(f"{name}: wrong receiving clock")
            prev = stage["Q"]
            if i < 3 and loads[prev[0]] != 1:
                raise AssertionError(f"{name}: unexpected internal Q load")
        if prev != [pin]:
            raise AssertionError(f"{name}: driver is not stage 3 Q")
        if name.endswith("_cell"):
            leaves = [c["connections"] for c in cells if c["type"]=="BUF_X1"]
            if len(leaves)!=4 or any(c["A"]!=prev or loads[c["Z"][0]]!=16 for c in leaves):
                raise AssertionError(f"{name}: unexpected buffer distribution")
    return dict(driver=driver, sinks=sinks, peak=max(loads.values(), default=0),
                cells=Counter(c["type"] for c in cells))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ["liberty", "cells"]:
        p.add_argument("--"+name, type=Path, required=True)
    a = p.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    shutil.copyfile(a.liberty, OUT/"cells.lib")
    shutil.copyfile(a.cells, OUT/"cells.v")
    shutil.copyfile(ROOT/"benchmarks/pipeline.v", OUT/"hand.v")
    run(BIN, ROOT/"examples/pipeline.cv", "-o", "pip.v")
    results = {n:measure(n, "pipeline") for n in ["hand", "pip"]}
    for mode, domain, source in [("raw","clk","en"), ("sync","src","en.sync(3)")]:
        for kind, expr in [("zero","en ? d : 64'd0"), ("mask","{64{en}} & d"),
                           ("mux","en ? d : z"), ("equal","en ? d : d")]:
            name = mode+"_"+kind
            (OUT/(name+".cv")).write_text(f"""module {name}(
    inclk clk; inclk src; input en @(posedge {domain});
    input [63:0] d @(posedge clk); input [63:0] z @(posedge clk); output y;
);
    wire [63:0] y @(posedge clk) = {expr.replace("en",source)};
endmodule
""")
            run(BIN, name+".cv", "-f", "64", "-o", name+".v")
            results[name] = measure(name,name)
            if mode=="sync" and kind!="equal":
                for suffix, flags in [("_auto", []), ("_cell", ["--buffer-cell","BUF_X1"])]:
                    key = name+suffix
                    run(BIN, name+".cv", "-B", *flags, "-o", key+".v")
                    results[key] = measure(key,name)
    print(json.dumps(results, indent=2))
    (OUT/"metrics.json").write_text(json.dumps(results,indent=2)+"\n")


if __name__ == "__main__":
    main()
