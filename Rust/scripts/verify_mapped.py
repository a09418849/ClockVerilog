#!/usr/bin/env python3
"""Map fresh Rust RTL and verify logic and pre-layout cell-delay behavior."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess

from verify import ROOT, RTL, TOP, verify_output_digests, prepare_baseline, run, score_baseline, simulate
from verification_io import sha, write_json

BUILD = ROOT/"build"/"mapped"
DESIGNS = ("async_fifo", "apb_master", "apb_onehot", "onehot", "events", "pipeline")
# Icarus 12 cannot annotate conditional IOPATH records. Restrict ABC to
# simple cells with unconditional propagation paths in the Nangate library.
SIMPLE = re.compile(r"(?:INV|BUF|AND[234]|NAND[234]|OR[234]|NOR[234])_X[124]\Z")
NUMBER = r"[-+]?\d+(?:\.\d+)?"
DELAY_PAIR = re.compile(rf"\(({NUMBER})::({NUMBER})\)")


def load_metadata(rtl):
    data = json.loads(rtl.with_suffix(".json").read_text())
    return data.get("clockverilog", data)


def tool_version(argv):
    return subprocess.run(argv, check=True, capture_output=True, text=True, timeout=20).stdout.splitlines()[0]


def yosys_quote(path):
    return json.dumps(str(path))


def synthesize(directory, liberty):
    known = set(re.findall(r"(?m)^\s*cell\s*\(\s*([A-Za-z_]\w*)\s*\)", liberty.read_text()))
    if not {"INV_X1", "NAND2_X1", "DFF_X1"} <= known:
        raise AssertionError("expected Nangate-compatible cell names in the mapping library")
    excluded = " ".join("-dont_use "+cell for cell in sorted(known) if not SIMPLE.match(cell))
    netlists = {}
    for name in DESIGNS:
        rtl = RTL / (name + ".v")
        top = TOP[name]
        out = directory/(name+".v")
        commands = [
            f"read_liberty -lib {yosys_quote(liberty)}",
            f"read_verilog {yosys_quote(rtl)}",
            f"hierarchy -check -top {top}",
            f"synth -flatten -top {top} -noabc",
            f"dfflibmap -liberty {yosys_quote(liberty)}",
            f"abc -liberty {yosys_quote(liberty)} {excluded}",
            "clean",
            "check -assert",
            "select -assert-none t:$dlatch t:$adlatch",
            "rename -enumerate",
            "stat",
            f"write_json {yosys_quote(out.with_suffix('.json'))}",
            f"write_verilog -noattr -noexpr {yosys_quote(out)}",
        ]
        script = directory/(name+".ys")
        script.write_text("\n".join(commands) + "\n")
        run(["yosys", "-Q", "-T", "-s", script], log=directory/(name+".synth.log"))
        net = out.read_text()
        used = re.findall(r"(?m)^\s+([A-Za-z_]\w*)\s+\S+\s*\($", net)
        if not used or any(cell not in known for cell in used) or not any(n.startswith("DFF") for n in used):
            raise AssertionError(f"unmapped or missing sequential cells in {name}: {sorted(set(used))}")
        if any(not SIMPLE.match(cell) and not cell.startswith("DFF") for cell in used):
            raise AssertionError(f"non-unconditional mapping in {name}")
        manifest = load_metadata(rtl)
        links = verify_mapped_synchronizers(top, manifest, out.with_suffix(".json"))
        netlists[name] = (out, {"rust_rtl_sha256": sha(rtl), "netlist_sha256": sha(out),
                                "cells": len(used), "cell_types": sorted(set(used)),
                                "synchronizer_stages_checked": links})
    return netlists


def mapped_registers(module):
    return {tuple(cell["connections"]["Q"]): (name, cell["connections"])
            for name, cell in module["cells"].items() if cell["type"].startswith("DFF")}


def mapped_bits(module, signal):
    nets = module["netnames"]
    if signal in nets:
        return nets[signal]["bits"]
    bit = re.fullmatch(r"(.+)\[(\d+)\]", signal)
    if bit and bit[1] in nets:
        return [nets[bit[1]]["bits"][int(bit[2])]]
    raise AssertionError(f"missing mapped signal {signal}")


def verify_mapped_synchronizers(top, manifest, yosys_json):
    module = json.loads(yosys_json.read_text())["modules"][top]
    dffs = mapped_registers(module)

    def inspect(name, path):
        checked = 0
        for sync in manifest["syncs"]:
            if sync["module"] != name:
                continue
            edge, clock = sync["domain"][2:-1].split(" ", 1)
            if edge != "posedge":
                raise AssertionError(f"unexpected edge in mapped suite: {edge}")
            source = mapped_bits(module, path+sync["source_net"])
            clock_bits = mapped_bits(module, path+clock)
            for index in range(1, sync["stages"] + 1):
                destination = mapped_bits(module, f"{path}{sync['prefix']}_{index}")
                for src_bit, dst_bit in zip(source, destination):
                    _, pins = dffs[(dst_bit,)]
                    if pins["D"] != [src_bit] or pins["CK"] != clock_bits:
                        raise AssertionError(f"bad mapped D or CK on {path}{sync['prefix']}_{index}")
                    checked += 1
                if len(source) != len(destination) or len(destination) != sync["width"]:
                    raise AssertionError("synchronizer width changed during mapping")
                source = destination
        for inst in manifest["instances"]:
            if inst["module"] == name:
                checked += inspect(inst["child"], path+inst["instance"]+".")
        return checked

    return inspect(top, "")


def simulate_mapped_i2c(directory, liberty, model, suite, vectors):
    name, design, top, _, tb = suite
    rtl = RTL / (design + ".v")
    net = directory/(design+".v")
    net_json = net.with_suffix(".json")
    tri_state_map = directory/"i2c_tri_state_map.v"
    # Nangate TBUF_X1 has an active-low enable. Preserve high impedance on
    # both bus lines so the same pull-up and external slave model are used.
    tri_state_map.write_text(
        "module \\$_TBUF_ (input A, input E, output Y);\n"
        "  wire disabled;\n"
        "  INV_X1 inverter (.A(E), .ZN(disabled));\n"
        "  TBUF_X1 _TECHMAP_REPLACE_ (.A(A), .EN(disabled), .Z(Y));\n"
        "endmodule\n"
    )
    script = directory/(design+".ys")
    script.write_text("\n".join([
        f"read_liberty -lib {yosys_quote(liberty)}",
        f"read_verilog {yosys_quote(rtl)}",
        f"hierarchy -check -top {TOP[design]}",
        "proc", "tribuf", "select -assert-count 2 t:$tribuf",
        f"synth -top {TOP[design]} -noabc", "select -assert-count 2 t:$_TBUF_",
        f"techmap -map {yosys_quote(tri_state_map)}",
        f"dfflibmap -liberty {yosys_quote(liberty)}",
        f"abc -liberty {yosys_quote(liberty)}",
        "clean", "check -assert", "select -assert-count 2 t:TBUF_X1", "rename -enumerate", "stat",
        f"write_json {yosys_quote(net_json)}",
        f"write_verilog -noattr -noexpr {yosys_quote(net)}",
    ]) + "\n")
    run(["yosys", "-Q", "-T", "-s", script], log=directory/(design+".synth.log"))
    manifest = load_metadata(rtl)
    links = verify_mapped_synchronizers(TOP[design], manifest, net_json)
    trace, _ = simulate(name, top, net, tb, directory=directory, models=[model])
    return {"rust_rtl_sha256": sha(rtl), "netlist_sha256": sha(net), "tri_state_cells": 2,
            "synchronizer_stages_checked": links,
            "score": score_baseline(name, trace, vectors, directory/(name+".score.json")),
            "scope": "Zero-delay functional test using the tri-state cell, a simulated pull-up and slave."}


def tcl_path(path):
    if any(char in str(path) for char in "{}\n\r"):
        raise ValueError(f"unsupported Tcl path: {path}")
    return "{" + str(path) + "}"


def test_clocks(name):
    if name == "async_fifo":
        return (("wr_clk", 20), ("rd_clk", 30))
    return (("pclk" if name.startswith("apb_") else "clk", 10),)


def verify_sdc_selectors(directory, design, netlist, liberty):
    """Apply the compiler's filled-in template to actual mapped STA pins."""
    top = TOP[design]
    generated = RTL / design
    template = generated.with_suffix(".sdc").read_text()
    module = json.loads(netlist.with_suffix(".json").read_text())["modules"][top]
    registers = mapped_registers(module)
    periods = test_clocks(design)
    values = {"CV_PERIOD_"+clock: str(period) for clock, period in periods}
    selectors = {}

    def register_pin(signal, pin, clock=None):
        name, pins = registers[tuple(mapped_bits(module, signal))]
        if clock and pins["CK"] != mapped_bits(module, clock):
            raise AssertionError(f"incorrect mapped clock for {signal}")
        return name+"/"+pin

    for stage, key in re.findall(r"; logical first-stage register: (\S+) \(\d+ stages\)\n"
                                 r"set (CV_SYNC_\d+_FIRST_D) \{\}", template):
        selectors[key] = [register_pin(stage.replace("/", "."), "D")]
    bundles = re.findall(r"(?m)^# (?:if_cdc|else_cdc) (\S+) -> (\S+); guards: [^\n]+\n(?:# REVIEW [^\n]+\n)?set (CV_CDC_\d+)_FROM", template)
    path_checks = []
    if bundles:
        ((source, destination, key),) = bundles
        manifest = load_metadata(generated)
        (crossing,) = manifest["if_cdc"]
        if design != "async_fifo" or (source, destination) != ("u_storage/buffer", "u_storage/rd_data"):
            raise AssertionError(f"unexpected bundled-data crossing in {design}")
        if crossing["from"] != "@(posedge wr_clk)" or crossing["to"] != "@(posedge rd_clk)":
            raise AssertionError("FIFO CDC manifest clocks changed")
        # The Q bit identifies the launch register in the netlist. OpenSTA
        # uses the register clock pin as the multicycle path startpoint.
        for endpoint, pin, tag, clock, count in (("source", "CK", "FROM", "wr_clk", 64),
                                                 ("destination", "D", "TO", "rd_clk", 8)):
            pins = [register_pin("u_storage."+signal, pin, clock)
                    for signal in crossing[endpoint+"_nets"]]
            if len(pins) != count or len(set(pins)) != count:
                raise AssertionError(f"incorrect FIFO {endpoint} endpoint coverage")
            selectors[key+"_"+tag] = pins
        values.update({key+"_SETUP": "2", key+"_HOLD": "1"})
        path_checks = [
            f"set bundle_from [get_pins ${key}_FROM]",
            f"set bundle_to [get_pins ${key}_TO]",
            "foreach pin $bundle_from {",
            "  if {![llength [find_timing_paths -from $pin -to $bundle_to]]} {error {Unreachable FIFO source}}",
            "}",
            "foreach pin $bundle_to {",
            "  if {![llength [find_timing_paths -from $bundle_from -to $pin]]} {error {Unreachable FIFO destination}}",
            "}",
        ]
    values.update({key: " ".join(pins) for key, pins in selectors.items()})
    blanks = r"(?m)^set (CV_\w+) \{\}$"
    if set(re.findall(blanks, template)) != values.keys():
        raise AssertionError(f"unresolved SDC fields in {design}")
    filled = directory/(design+".filled.sdc")
    filled.write_text(re.sub(blanks, lambda match: f"set {match[1]} {tcl_path(values[match[1]])}", template))
    queries = []
    for key, pins in selectors.items():
        queries.extend([
            "set names {}",
            f"foreach pin [get_pins ${key}] {{",
            f"  if {{[get_property $pin direction] ne \"input\"}} {{error {{Incorrect {key} direction}}}}",
            "  lappend names [get_full_name $pin]",
            "}",
            f"if {{[lsort $names] ne [lsort {tcl_path(' '.join(pins))}]}} {{error {{Incorrect {key} pins}}}}",
        ])
    script = directory/(design+".sdc.tcl")
    script.write_text("\n".join([
        f"read_liberty {tcl_path(liberty)}", f"read_verilog {tcl_path(netlist)}", f"link_design {top}",
        f"source {tcl_path(filled)}",
        *[f"if {{[llength [get_ports {tcl_path(clock)}]] != 1 || [llength [get_clocks {tcl_path(clock)}]] != 1}} "
          f"{{error {tcl_path('Missing clock '+clock)}}}"
          for clock, _ in periods],
        *queries, *path_checks, f"puts {{PASS SDC selectors {design}}}", "exit",
    ]) + "\n")
    log_path = directory/(design+".sdc.log")
    log = run(["sta", "-no_init", "-exit", script], log=log_path)
    if f"PASS SDC selectors {design}" not in log.splitlines() or re.search(r"(?m)^(?:Warning|Error):", log):
        raise AssertionError(f"mapped SDC rejected for {design}; see {log_path}")
    return {"clock_ports": len(periods), "pins": selectors, "fifo_test_multicycle": [2, 1] if bundles else None,
            "data_endpoint_paths_checked": sum(len(pins) for key, pins in selectors.items()
                                               if key.startswith("CV_CDC_")),
            "filled_sdc_sha256": sha(filled)}


def generate_sdf(directory, top, netlist, liberty, clocks):
    raw = directory/(top+".raw.sdf")
    script = directory/(top+".tcl")
    commands = [
        f"read_liberty {tcl_path(liberty)}",
        f"read_verilog {tcl_path(netlist)}",
        f"link_design {top}",
        *[f"create_clock -name {clk} -period {period} [get_ports {{{clk}}}]" for clk, period in clocks],
        "set_input_transition 0.05 [all_inputs]",
        "set_load 1 [all_outputs]",
        f"write_sdf -no_timestamp -no_version -digits 5 {tcl_path(raw)}",
        "exit",
    ]
    script.write_text("\n".join(commands) + "\n")
    raw.unlink(missing_ok=True)
    log = run(["sta", "-no_init", "-exit", script], log=directory/(top+".sta.log"))
    if not raw.exists() or re.search(r"(?m)^Error:", log):
        raise AssertionError(f"STA failed to produce SDF for {top}")
    original = raw.read_text()
    if "(COND " in original:
        raise AssertionError(f"{top}: SDF contains unsupported conditional arcs")

    # Only characterized cell propagation enters the simulation. There is no
    # routed parasitic model, and Icarus does not enforce SDF timing checks.
    text, interconnect = re.subn(r"(?m)^[ \t]*\(INTERCONNECT [^\n]+\)\n", "", original)
    text, timing = re.subn(r"(?ms)^  \(TIMINGCHECK\n.*?^  \)\n", "", text)
    text = re.sub(r'(?ms)^ \(CELL\n  \(CELLTYPE "[^"\n]+"\)\n  \(INSTANCE\)\n.*?^ \)\n', "", text)

    def explicit_typ(match):
        low, high = match.groups()
        typical = (float(low) + float(high)) / 2
        return f"({low}:{typical:.6f}:{high})"

    text = DELAY_PAIR.sub(explicit_typ, text)
    annotated = directory/(top+".sdf")
    annotated.write_text(text)
    arcs = text.count("(IOPATH ")
    if not arcs or "(INTERCONNECT" in text or "(TIMINGCHECK" in text:
        raise AssertionError(f"{top}: no usable cell-only SDF paths")
    return annotated, {"cell_iopaths": arcs, "omitted_interconnect_arcs": interconnect,
                       "omitted_timingcheck_blocks": timing, "raw_sdf_sha256": sha(raw),
                       "annotated_sdf_sha256": sha(annotated)}


def with_sdf(tb, output, top, dut, sdf):
    marker = "module " + top + ";"
    text = tb.read_text()
    if text.count(marker) != 1:
        raise AssertionError(f"cannot locate single {marker} in {tb}")
    output.write_text(text.replace(marker, marker+f"\n  initial $sdf_annotate({json.dumps(str(sdf))}, {dut});"))
    return output


def timed_sim(name, top, net, model, tb, directory, corner):
    trace, log = simulate(name, top, net, tb, directory=directory,
                          models=[model], flags=["-gspecify", "-T"+corner], runtime=["-sdf-verbose"])
    if "SDF INFO: TIMESCALE" not in log or re.search(r"SDF\s+(?:WARNING|ERROR)", log):
        raise AssertionError(f"SDF annotation failed for {name} at {corner}: {trace}")
    return trace


def calibrate(directory, model, liberty, corner):
    """Measure a characterized inverter edge to confirm IOPATH is applied."""
    net = directory/"probe.v"
    net.write_text("module cell_probe(input a, output z); INV_X1 u_inv(.A(a), .ZN(z)); endmodule\n")
    sdf, info = generate_sdf(directory, "cell_probe", net, liberty, [])
    row = re.search(rf"\(IOPATH A ZN \(({NUMBER}):({NUMBER}):({NUMBER})\)"
                    rf" \(({NUMBER}):({NUMBER}):({NUMBER})\)\)", sdf.read_text())
    if not row:
        raise AssertionError("calibration inverter has no annotated rise and fall path")
    index = {"min": 0, "typ": 1, "max": 2}[corner]
    want = [float(row.group(index+1)), float(row.group(index+4))]
    tb = directory/"probe_tb.v"
    tb.write_text(
        "\u0060timescale 1ns/1ps\nmodule tb_probe;\n"
        "reg a;\nwire z;\nrealtime start;\n"
        "cell_probe dut(.a(a), .z(z));\n"
        f"initial $sdf_annotate({json.dumps(str(sdf))}, dut);\n"
        "initial begin\n  a=1; #4; start=$realtime; a=0;\n"
        "  @(posedge z); $display(\"MEASURE %0.6f\", $realtime-start);\n"
        "  #4; start=$realtime; a=1;\n"
        "  @(negedge z); $display(\"MEASURE %0.6f\", $realtime-start); $finish;\n"
        "end\ninitial #100 $finish;\nendmodule\n"
    )
    trace = timed_sim("probe", "tb_probe", net, model, tb, directory, corner)
    actual = [float(v) for v in re.findall(r"(?m)^MEASURE (\d+\.\d+)$", trace.read_text())]
    if len(actual) != len(want) or any(a <= 0 or abs(a-w) > 0.0011 for a, w in zip(actual, want)):
        raise AssertionError(f"annotated inverter delay not observed at {corner}: {actual} expected {want}")
    return {**info, "expected_delay_ns": want, "measured_delay_ns": actual}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, required=True, help="Nangate Verilog cell simulation model")
    parser.add_argument("--liberty-typ", type=Path, required=True)
    parser.add_argument("--liberty-min", type=Path, required=True, help="Nangate fast-corner Liberty")
    parser.add_argument("--liberty-max", type=Path, required=True, help="Nangate slow-corner Liberty")
    args = parser.parse_args()
    BUILD.mkdir(parents=True, exist_ok=True)
    summary = BUILD/"summary.json"
    summary.unlink(missing_ok=True)
    for tool in ("yosys", "iverilog", "vvp", "sta"):
        if not shutil.which(tool):
            raise SystemExit(f"missing tool: {tool}")
    verify_output_digests()

    liberty = {"min": args.liberty_min.resolve(strict=True), "typ": args.liberty_typ.resolve(strict=True),
               "max": args.liberty_max.resolve(strict=True)}
    model_file = args.model.resolve(strict=True)
    model = BUILD/"model_timescale.v"
    model.write_text("\u0060timescale 1ns/1ps\n\u0060include " + json.dumps(str(model_file)) + "\n")
    if len({sha(path) for path in liberty.values()}) != 3:
        raise AssertionError("min/typ/max must use three distinct characterized libraries")
    mapped = BUILD/"netlists"
    mapped.mkdir(exist_ok=True)
    nets = synthesize(mapped, liberty["typ"])
    vectors = BUILD/"vectors"
    baseline = prepare_baseline(vectors)
    suites = [suite for suite in baseline if suite[1] in nets]
    zero = BUILD/"zero"
    zero.mkdir(exist_ok=True)
    untimed = {}
    for name, design, top, _, tb in suites:
        trace, _ = simulate(name, top, nets[design][0], tb, directory=zero, models=[model])
        untimed[name] = score_baseline(name, trace, vectors, zero/(name+".score.json"))
    i2c_directory = BUILD/"i2c"
    i2c_directory.mkdir(exist_ok=True)
    i2c = simulate_mapped_i2c(i2c_directory, liberty["typ"], model,
                             next(suite for suite in baseline if suite[0] == "i2c"), vectors)
    sdc_directory = BUILD/"sdc"
    sdc_directory.mkdir(exist_ok=True)
    sdc_netlists = {name: netlist for name, (netlist, _) in nets.items()}
    sdc_netlists["i2c_master"] = i2c_directory/"i2c_master.v"
    sdc = {name: verify_sdc_selectors(sdc_directory, name, netlist, liberty["typ"])
           for name, netlist in sdc_netlists.items()}
    corners = {}
    for corner, lib in liberty.items():
        directory = BUILD/corner
        directory.mkdir(exist_ok=True)
        proof = calibrate(directory, model, lib, corner)
        designs = {}
        for name, (netlist, _) in nets.items():
            designs[name] = generate_sdf(directory, TOP[name], netlist, lib, test_clocks(name))
        reports = {}
        for name, design, top, dut, tb in suites:
            sdf, _ = designs[design]
            annotated_tb = with_sdf(tb, directory/(name+".tb.v"), top, dut, sdf)
            trace = timed_sim(name, top, nets[design][0], model, annotated_tb, directory, corner)
            reports[name] = score_baseline(name, trace, vectors, directory/(name+".score.json"))
        corners[corner] = {"suites": reports, "calibration": proof,
                           "sdf": {name: result for name, (_, result) in designs.items()}}
    write_json(summary, {
        "passed": True, "tools": {
            "yosys": tool_version(["yosys", "-V"]), "iverilog": tool_version(["iverilog", "-V"]),
            "sta": tool_version(["sta", "-version"]),
        },
        "liberty_sha256": {corner: sha(path) for corner, path in liberty.items()},
        "model_sha256": sha(model_file), "netlists": {n: v for n, (_, v) in nets.items()},
        "zero_delay": untimed, "cell_delay_corners": corners,
        "scope": "generic mapped cells, pre-layout, propagation-only SDF. No timing checks or extracted parasitics.",
        "i2c_mapping": i2c,
        "opensta_sdc": sdc,
    })
    print(f"PASS {len(nets)} mapped designs, {len(untimed)} zero-delay suites, {sum(len(c['suites']) for c in corners.values())} cell-delay suites")
    print("PASS mapped I2C zero-delay, two tri-state cells and four transactions")
    print(f"PASS mapped SDC selectors on {len(sdc)} designs")


if __name__ == "__main__":
    main()
