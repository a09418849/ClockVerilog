"""Exercise direct resets, array broadcast, bit operations and FSM lowering."""
import json
import sys
from pathlib import Path
import re
import subprocess

from verify import BIN, ROOT, BUILD, run, simulate
from verify_contracts import MOCK_STA, render_sdc


def main():
    directory = BUILD / "controls"
    directory.mkdir(parents=True, exist_ok=True)
    source = ROOT / "tutorial" / "controls.cv"
    netlist = directory / "controls.json"
    rtl = directory / "controls.v"
    sdc = directory / "controls.sdc"
    mapped = "--with-yosys" in sys.argv
    messages = run([BIN, source, "-f", "64", "-o", rtl, "--json" if mapped else "--manifest", netlist, "--sdc", sdc])
    data = json.loads(netlist.read_text())
    records = (data["clockverilog"] if mapped else data)["reset_connections"]
    if messages.count("warning[W_RESET_FORCE]") != 2 or len(records) != 3:
        raise AssertionError("expected two grouped warnings and three individual endpoint records")
    if {r["destination"]: r["assertion"] for r in records} != {
        "rf": "synchronous", "sampled": "synchronous", "mode_cur": "asynchronous"
    }:
        raise AssertionError(records)
    text = sdc.read_text()
    keys = re.findall(r"^set (CV_FORCE_\d+_REVIEWED) ", text, re.M)
    if len(keys) != 3 or "set_false_path" in text:
        raise AssertionError("unexpected timing exception or missing review")
    for missing in [*keys, None]:
        values = {key: "1" for key in keys if key != missing}
        values["CV_PERIOD_clk"] = "10.0"
        script = directory / "review.tcl"
        script.write_text(MOCK_STA + render_sdc(text, values))
        proc = subprocess.run(["tclsh", script], capture_output=True, text=True, timeout=10)
        if missing:
            if not proc.returncode or missing not in proc.stderr or proc.stdout:
                raise AssertionError(missing)
        elif proc.returncode or proc.stdout.strip() != "CREATE_CLOCK":
            raise AssertionError(proc)
    flow = "read_json controls.json; hierarchy -check -top controls; check -assert; write_verilog -noattr recovered.v; synth -top controls; check -assert"
    if mapped: run(["yosys", "-p", flow], cwd=directory, log=directory/"synth.log")
    for design in ([rtl, directory/"recovered.v"] if mapped else [rtl]):
        _, trace = simulate(design.stem, "tb_controls", design, ROOT/"tests/tb_controls.v", directory=directory)
        if "PASS controls 256 values" not in trace:
            raise AssertionError(design)
    print("PASS controls RTL, reset records and Tcl review guards" + (" with JSON readback and synthesis" if mapped else ""))


if __name__ == "__main__":
    main()
