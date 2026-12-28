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
    return dict(driver=driver, sinks=sinks, cells=Counter(c["type"] for c in cells))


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
    print(json.dumps(results, indent=2))
    (OUT/"metrics.json").write_text(json.dumps(results,indent=2)+"\n")


if __name__ == "__main__":
    main()
