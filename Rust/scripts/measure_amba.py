"""Optional paired experiment. The original AMBA examples and tools stay external."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import shutil
import subprocess as sp

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/clockverilog"
OUT = ROOT / "build/amba"


def run(*cmd):
    return sp.check_output(cmd, cwd=OUT, text=True, timeout=90)


def measure(key, source, top, tb, other):
    commands = (
        f'read_liberty -lib cells.lib; read_verilog {source}; '
        f'synth -flatten -top {top} -noabc; dfflibmap -liberty cells.lib; '
        f'abc -liberty cells.lib; clean; check -assert; stat -liberty cells.lib; '
        f'write_json {key}.json; write_verilog -noattr {key}.mapped.v'
    )
    log = run("yosys", "-p", commands)
    area = float(re.findall(r"Chip area for module .*?: (.*)", log)[-1])
    module = json.loads((OUT / f"{key}.json").read_text())["modules"][top]
    cells = module["cells"].values()
    loads = Counter(b for c in cells for p, bits in c["connections"].items()
                    if p != "CK" and c["port_directions"][p] == "input"
                    for b in bits if isinstance(b, int))
    reset = next(sig["bits"][0] for pin, sig in module["ports"].items() if pin.endswith("RESETn"))
    # The attachment deliberately checks stale data on its last read.
    value = "98bc8b31db4625d3" if "d64" in top else "9361e0a5"
    for name, files in [("rtl", [source, "cells.v"]), ("mapped", [key+".mapped.v", "cells.v"])]:
        run("iverilog", "-g2012", "-DTETRAMAX", "-s", tb.stem, "-o", "sim", tb, *other, *files)
        trace = run("vvp", "sim")
        (OUT / f"{key}.{name}.log").write_text(trace)
        if (trace.count("PASS_READ") != 3 or trace.count("Mismatch FAIL") != 1
                or not re.search("Mismatch FAIL[^\\n]*actual=0x"+value, trace)
                or "AMBA_TB_END" not in trace):
            raise RuntimeError(trace)
    return dict(area_um2=area, peak=max(loads.values()), reset=loads[reset],
                buffers=sum(c["type"] == "BUF_X1" for c in cells), ijtag="PASS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ["examples", "liberty", "cells"]:
        parser.add_argument("--"+key, type=Path, required=True)
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(args.liberty, OUT/"cells.lib")
    shutil.copyfile(args.cells, OUT/"cells.v")
    results = {}
    for design in ["apb", "ahb", "ahb_to_apb", "axi4"]:
        folder = args.examples.resolve() / design
        ref = next(folder.glob("*converter.v" if design == "ahb_to_apb" else "*master.v"))
        tb = next(folder.glob("*tb.v"))
        other = sorted(set(folder.glob("*.v")) - {ref, tb})
        pairs = [("original", None, []), ("cv", design, ["-f", "512"])]
        if design == "apb":
            pairs += [("payload", "apb_payload", ["-B"]),
                      ("cell", "apb_payload", ["-B", "--buffer-cell", "BUF_X1"])]
        for mode, cv, flags in pairs:
            key = design+"_"+mode
            rtl = key+".v"
            if cv is None:
                shutil.copyfile(ref, OUT/rtl)
            else:
                run(BIN, ROOT/"benchmarks/amba"/(cv+".cv"), *flags, "-o", rtl)
            results[key] = measure(key, rtl, ref.stem, tb, other)
            if cv in ("ahb", "ahb_to_apb"):
                extra = ROOT/"benchmarks"/("ahb.v" if cv=="ahb" else "bridge.v")
                run("iverilog", "-g2012", "-s", "tb", "-o", "edge", extra, rtl,
                    next(folder.glob("*slave.v")))
                print(run("vvp", "edge"))
            print(key, results[key], flush=True)
    (OUT/"metrics.json").write_text(json.dumps(results, indent=2)+"\n")


if __name__ == "__main__":
    main()
