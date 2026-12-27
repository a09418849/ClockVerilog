#!/usr/bin/env python3
"""Exercise a ClockVerilog-to-Verilog module boundary using the real compiler CLIs."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "verification" / "verilog-ip"
WRAPPER = FIXTURES / "verilog_bridge.cv"
INTERFACE = FIXTURES / "byte_transform.cv"
IP = FIXTURES / "byte_transform.v"
BENCH = FIXTURES / "tb_verilog_bridge.v"


def execute(directory, records, name, argv, *, succeeds=True, pattern=None):
    command = [str(arg) for arg in argv]
    process = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=180)
    log = directory / (name + ".log")
    output = process.stdout + process.stderr
    log.write_text(output, encoding="utf-8")
    matched = re.search(pattern, output) if pattern else None
    if (process.returncode == 0) != succeeds or (pattern and not matched):
        raise AssertionError(f"{name} exited {process.returncode}. See {log}")
    records[name] = {"argv": command, "exit": process.returncode,
                     "expected": "accept" if succeeds else "reject",
                     "matched_output": matched[0] if matched else None}
    return output


def verify_backend(compiler, directory, use_yosys):
    directory.mkdir(parents=True, exist_ok=True)
    records = {}
    wrapper = WRAPPER.read_text(encoding="utf-8")
    interface = INTERFACE.read_text(encoding="utf-8")
    ip = IP.read_text(encoding="utf-8")

    def write(name, contents):
        path = directory / name
        path.write_text(contents, encoding="utf-8")
        return path

    def compile_bridge(name, source, signature):
        emitted = directory / (name + ".v")
        execute(directory, records, name + "-compile", [*compiler, source, signature, "-o", emitted])
        verilog = emitted.read_text(encoding="utf-8")
        if re.search(r"\bmodule\s+byte_transform\b", verilog):
            raise AssertionError("The extern interface unexpectedly emitted a module definition")
        if "byte_transform u_ip (.ip_clk(clk), .operand(source_data), .result(ip_result));" not in verilog:
            raise AssertionError("The generated module did not preserve the named connections")
        return emitted

    def elaborate(name, rtl, implementation, **expectation):
        simulation = directory / (name + ".vvp")
        execute(directory, records, name + "-elaborate",
                ["iverilog", "-g2005", "-s", "tb_verilog_bridge", "-o", simulation,
                 rtl, *implementation, BENCH], **expectation)
        return simulation

    def simulate(name, simulation, *, succeeds=True):
        execute(directory, records, name + "-simulate", ["vvp", simulation], succeeds=succeeds,
                pattern=r"PASS 256 Verilog IP samples" if succeeds else r"FAIL sample \d+ expected [0-9a-f]+ got [0-9a-fx]+")

    rtl = compile_bridge("formal-clock", WRAPPER, INTERFACE)
    simulate("formal-clock", elaborate("formal-clock", rtl, [IP]))

    opaque = write("opaque.cv", interface.replace("result @(posedge ip_clk)", "result"))
    binding = write("binding-clock.cv", wrapper.replace("wire [7:0] ip_result", "wire [7:0] ip_result @(posedge clk)"))
    bound_rtl = compile_bridge("binding-clock", binding, opaque)
    simulate("binding-clock", elaborate("binding-clock", bound_rtl, [IP]))

    invalid = {
        "absent-interface": ([WRAPPER], "INSTANCE_MODULE"),
        "verilog-supplied-as-clockverilog": ([WRAPPER, INTERFACE, IP], "IDENTIFIER|INPUT_DOMAIN"),
        "unknown-output-domain": ([WRAPPER, opaque], "UNKNOWN_DOMAIN"),
    }
    for name, valid, altered, code in (
        ("missing-pin", "        .operand(source_data),\n", "", "PIN_MISSING"),
        ("unknown-pin", ".operand(", ".invalid_operand(", "PIN_UNKNOWN"),
        ("wrong-direction", "wire [7:0] ip_result", "8'd0", "PIN_DIRECTION"),
        ("wrong-width", ".operand(source_data)", ".operand(source_data[3:0])", "PIN_WIDTH"),
        ("wrong-domain", ".operand(source_data)", ".operand(other_data)", "PIN_DOMAIN"),
    ):
        source = write(name + ".cv", wrapper.replace(valid, altered))
        invalid[name] = ([source, INTERFACE], code)
    for name, (inputs, code) in invalid.items():
        output = directory / (name + ".v")
        output.unlink(missing_ok=True)
        execute(directory, records, name, [*compiler, *inputs, "-o", output], succeeds=False,
                pattern=rf"error\[(?:{code})\]")
        if output.exists():
            raise AssertionError(f"Unexpected RTL produced for {name}")

    elaborate("absent-implementation", rtl, [], succeeds=False, pattern=r"Unknown module type: byte_transform")
    renamed = write("renamed-verilog-pin.v", re.sub(r"\bresult\b", "result_renamed", ip))
    elaborate("renamed-verilog-pin", rtl, [renamed], succeeds=False, pattern=r"not a port of")

    narrowed = write("narrow-verilog-output.v", ip.replace("output reg [7:0] result", "output reg [3:0] result"))
    simulate("narrow-verilog-output", elaborate("narrow-verilog-output", rtl, [narrowed],
            pattern=r"expects 4 bits?(?:\(s\))?, (?:got|given) 8"), succeeds=False)

    wrong_edge = write("wrong-verilog-edge.v", ip.replace("posedge ip_clk", "negedge ip_clk"))
    simulate("wrong-verilog-edge", elaborate("wrong-verilog-edge", rtl, [wrong_edge]), succeeds=False)

    if use_yosys:
        generated, implementation = (json.dumps(str(path)) for path in (rtl, IP))
        flow = f"read_verilog {generated} {implementation}; hierarchy -check -top verilog_bridge; proc; opt; check -assert"
        execute(directory, records, "linked-yosys", ["yosys", "-Q", "-T", "-p", flow])

    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backend", choices=("rust", "python", "both"), nargs="?", default="rust")
    parser.add_argument("--reference", type=Path, default=ROOT / "build" / "reference" / "Python")
    parser.add_argument("--yosys", action="store_true", help="also check the linked design in Yosys")
    args = parser.parse_args()
    if getattr(args, "backend", "both") != "rust" and not (args.reference / "src" / "clockverilog.py").is_file():
        parser.error("provide --reference pointing to Python/ from commit 1cac60f (see README)")
    build = ROOT / "build" / "verilog-ip"
    build.mkdir(parents=True, exist_ok=True)
    summary = build / f"{args.backend}.json"
    summary.unlink(missing_ok=True)
    backends = ("rust", "python") if args.backend == "both" else (args.backend,)
    tools = ["iverilog", "vvp"] + (["yosys"] if args.yosys else []) + (["cargo"] if "rust" in backends else [])
    for tool in tools:
        if not shutil.which(tool):
            raise SystemExit(f"Missing required tool: {tool}")

    results = {}
    for backend in backends:
        if backend == "rust":
            target = build / "rust-target"
            subprocess.run(["cargo", "build", "--manifest-path", ROOT / "Rust" / "Cargo.toml",
                            "--release", "--locked", "--offline", "--target-dir", target], check=True, timeout=180)
            executable = "clockverilog.exe" if sys.platform == "win32" else "clockverilog"
            compiler = [target / "release" / executable]
        else:
            compiler = [sys.executable, "-B", args.reference.resolve() / "src" / "clockverilog.py"]
        version = subprocess.check_output([*compiler, "--version"], text=True, timeout=10).strip()
        cases = verify_backend(compiler, build / backend, args.yosys)
        results[backend] = {"version": version, "passed_checks": len(cases), "checks": cases}
        print(f"PASS {backend} {len(cases)} checks")

    version_commands = {"iverilog": ["iverilog", "-V"], "python": [sys.executable, "--version"]}
    if args.yosys:
        version_commands["yosys"] = ["yosys", "-V"]
    versions = {}
    for tool, command in version_commands.items():
        version = subprocess.run(command, check=True, capture_output=True, text=True, timeout=10)
        versions[tool] = version.stdout.splitlines()[0]
    report = {"passed": True, "tools": versions, "implementations": results,
              "fixture_sha256": {path.name: hashlib.sha256(path.read_bytes()).hexdigest()
                                 for path in (WRAPPER, INTERFACE, IP, BENCH)}}
    summary.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
