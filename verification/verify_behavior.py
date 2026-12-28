#!/usr/bin/env python3
"""Run deterministic Python scoreboards against both compilers' actual RTL."""
import argparse
import json
from pathlib import Path
import random
import re
import subprocess
import sys

from verify_against_python import BUILD as PARITY, REPO
from verify import BIN, TOP, prepare_baseline, run_baseline, simulate
from verification_io import sha, write_json

BUILD = REPO / "build" / "behavior"


class Bench:
    """Emit stimuli and observation points. Expected results stay in Python."""

    def __init__(self, top, inputs, outputs):
        self.top = top
        self.inputs = inputs
        self.outputs = outputs
        self.commands = []
        self.expected = []

    def pause(self, ns=1):
        self.commands.append(f"#{ns};")

    def drive(self, **values):
        for key, value in values.items():
            self.commands.append(f"{key} = {self.inputs[key]}'d{value};")
        self.pause()

    def tick(self, clk="clk", cycles=1):
        for _ in range(cycles):
            self.drive(**{clk: 1})
            self.drive(**{clk: 0})

    def sample(self, signal, expected, label=""):
        index = len(self.expected)
        self.expected.append({"label": label or signal, "value": expected})
        self.commands.append(f'$display("OBS {index} %h", {signal});')

    def render(self, extra=""):
        def decl(kind, ports):
            return [f"    {kind} {f'[{w-1}:0] ' if w > 1 else ''}{name};"
                    for name, w in ports.items()]

        ports = ", ".join(f".{n}({n})" for n in (*self.inputs, *self.outputs))
        return "\n".join([
            "\u0060timescale 1ns/1ps",
            "module tb_observe;",
            *decl("reg", self.inputs), *decl("wire", self.outputs),
            f"    {self.top} dut({ports});",
            "    initial begin",
            *["        " + cmd for cmd in self.commands],
            '        $display("OBS_DONE");',
            "        $finish;",
            "    end",
            "endmodule",
            extra,
        ])


def counter():
    t = Bench("counter", dict(clk=1, rst=1, enable=1), dict(count=8))
    t.drive(clk=0, rst=1, enable=0)
    t.tick(cycles=5)
    t.sample("count", 0, "sampled reset")
    t.drive(rst=0)
    t.tick(cycles=4)
    t.drive(enable=1)
    for i in range(1, 261):
        t.tick()
        t.sample("count", i % 256, "increment and 8-bit wrap")
    t.drive(enable=0)
    t.tick(cycles=4)
    t.sample("count", 4, "disabled DFF holds")
    t.drive(rst=1)
    t.pause(20)
    t.sample("count", 4, "raw reset during stopped clock does not clear")
    for i in range(4):
        t.tick()
        t.sample("count", 4 if i < 3 else 0, "three-stage synchronizer then DFF reset")
    return t


def comb():
    t = Bench("comb", dict(clk=1, a=8, b=16, sel=1),
              dict(sum=17, packed_data=24, nibble=4, eq=1))
    rng = random.Random(108)
    cases = [(255, 65535, 1), (0, 0, 1), (128, 128, 0), (255, 256, 1)]
    cases.extend((rng.randrange(256), rng.randrange(65536), rng.randrange(2)) for _ in range(120))
    t.drive(clk=0)
    for a, b, sel in cases:
        t.drive(a=a, b=b, sel=sel)
        t.sample("sum", a+b if sel else b, "17-bit sum and select")
        t.sample("packed_data", (a << 16) | b)
        t.sample("nibble", b & 15)
        t.sample("eq", int(a == b), "unsigned mixed-width equality")
    return t


def reset_modes():
    t = Bench("reset_modes", dict(clk=1, rst=1, rst_n=1, en=1, din=1),
              dict(synchronous=1, asynchronous=1, falling=1))
    t.drive(clk=0, rst=1, rst_n=0, en=0, din=0)
    t.tick(cycles=5)
    for signal in t.outputs:
        t.sample(signal, 0, "initial reset")
    t.drive(rst=0, rst_n=1, en=1, din=1)
    t.tick(cycles=5)
    for signal in t.outputs:
        t.sample(signal, 1, "both active levels released")
    t.drive(rst=1, rst_n=0, en=0)
    t.pause(20)
    for signal in t.outputs:
        t.sample(signal, 1, "no raw async assertion with clock stopped")
    for i in range(4):
        t.drive(clk=1)
        t.sample("asynchronous", 1 if i < 2 else 0, "positive async pin asserts on third sync sample")
        t.sample("synchronous", 1 if i < 3 else 0, "sync DFF resets at next edge")
        t.drive(clk=0)
        t.sample("falling", 1 if i < 2 else 0, "active-low pin uses negative-edge synchronizer")
    return t


def reset_logic():
    t = Bench("reset_logic", dict(clk=1, reset_a=1, reset_b=1, en=1), dict(count=8))
    t.drive(clk=0, reset_a=0, reset_b=1, en=1)
    t.tick(cycles=5)
    t.sample("count", 0, "B alone asserts combined reset")
    t.drive(reset_b=0)
    for i in range(1, 11):
        t.tick()
        t.sample("count", max(0, i - 3), "release latency and increment")
    t.drive(reset_a=1)
    t.pause(20)
    t.sample("count", 7, "hold while clock is stopped")
    t.tick(cycles=4)
    t.sample("count", 0, "A alone asserts combined reset")
    t.drive(reset_a=0, reset_b=1)
    t.tick(cycles=5)
    t.sample("count", 0, "assertion remains active when reset sources switch")
    return t


def fsm_async():
    t = Bench("fsm_async", dict(clk=1, rst=1, go=1, done=1), dict(busy=1))
    t.drive(clk=0, rst=1, go=0, done=0)
    t.tick(cycles=5)
    t.sample("busy", 0, "statrst selects IDLE")
    t.drive(rst=0)
    t.tick(cycles=4)
    for go, done, want in [(0, 1, 0), (1, 0, 1), (0, 0, 1), (0, 1, 0), (1, 0, 1)]:
        t.drive(go=go, done=done)
        t.tick()
        t.sample("busy", want, "transition or implicit hold")
    t.drive(rst=1, go=0)
    t.pause(20)
    t.sample("busy", 1, "raw reset cannot change stopped clock")
    t.tick(cycles=3)
    t.sample("busy", 0, "asynchronous pin uses third sampled reset stage")
    t.drive(rst=0)
    t.tick(cycles=4)
    # The only illegal code of this single-bit FSM is an unknown value.
    t.commands.append("force dut.state_cur = 1'bx;")
    t.tick()
    t.commands.append("release dut.state_cur;")
    t.tick()
    t.sample("busy", "x", "explicit X default is not a recovering default")
    t.drive(rst=1)
    t.tick(cycles=3)
    t.sample("busy", 0, "reset recovers the X state")
    return t


def sync():
    t = Bench("sync_demo", dict(src_clk=1, clk_a=1, clk_b=1, level=1, data=8, flag=1),
              dict(a=8, b=1, combined=1))
    t.drive(src_clk=0, clk_a=0, clk_b=0, level=0, data=255, flag=1)
    t.tick("src_clk")
    t.tick("clk_a", 5)
    t.tick("clk_b", 6)
    t.sample("a", 255)
    t.sample("b", 0)
    t.sample("combined", 0)
    t.drive(level=1)
    t.tick("clk_a", 4)
    t.sample("combined", 0, "level is not visible without source DFF edge")
    t.tick("src_clk")
    for i in range(1, 5):
        t.tick("clk_a")
        t.sample("a", 255 if i < 4 else 0, "A consumes 3rd tap one cycle later")
        t.sample("combined", int(i >= 3), "combinational output sees the 3rd tap")
        t.sample("b", 0, "B is unaffected until its own clock runs")
    for i in range(1, 6):
        t.tick("clk_b")
        t.sample("b", int(i == 5), "B consumes independent 4th tap")
    return t


def array_concat():
    t = Bench("array_concat", dict(clk=1, en=1, address=2, data=8), dict(result=16))
    t.drive(clk=0, en=1, address=0, data=0)
    stored = {}
    for i in (2, 0, 3, 1):
        data = 211 + i
        t.drive(address=i, data=data)
        t.tick()
        stored[i] = data
    t.drive(en=0)
    for i in (0, 3, 1, 2, 3):
        t.drive(address=i, data=0)
        t.tick()
        t.sample("result", stored[i], "bank read and write disabled")
    t.drive(en=1, address=2, data=255)
    t.tick()
    t.sample("result", stored[2], "read-before-write follows NBA ordering")
    t.tick()
    t.sample("result", 255, "new word is visible on next read")
    t.drive(address=1, en=0)
    t.tick()
    t.sample("result", stored[1], "other words intact")
    return t


def instance():
    t = Bench("instance_example", dict(clka=1, clkb=1, flag=1, data=16), dict(result=16))
    t.drive(clka=0, clkb=0, flag=0, data=65534)
    t.tick("clkb", 5)
    t.sample("result", 65535, "child adds constant in mapped domain")
    t.drive(flag=1)
    t.tick("clka")
    for i in range(1, 5):
        t.tick("clkb")
        t.sample("result", 65535 if i < 4 else 0, "inline pin sync and 16-bit wrap")
    return t


def external_ip():
    t = Bench("external_ip", dict(clk=1, rst=1), dict(ready=1))
    t.drive(clk=0, rst=1)
    t.tick(cycles=5)
    t.sample("ready", 0, "external reset pin mapped")
    t.drive(rst=0)
    for i in range(1, 5):
        t.drive(clk=1)
        t.sample("ready", 0, "child generated clock does not rise at parent posedge")
        t.drive(clk=0)
        t.sample("ready", int(i == 4), "child output accepted in generated clock domain")
    return t


def latch():
    t = Bench("deliberate_latch", dict(clk=1, sel=1, data=8), dict(a=8))
    t.drive(clk=0, sel=1, data=44)
    t.tick()
    t.sample("a", 44)
    t.drive(data=191)
    t.sample("a", 44, "latch transparent, output DFF still holds")
    t.tick()
    t.sample("a", 191)
    # Give the latch enable a full time step to close before changing data.
    t.drive(sel=0)
    t.drive(data=5)
    t.tick(cycles=3)
    t.sample("a", 191, "closed latch holds data")
    t.drive(sel=1, data=5)
    t.tick()
    t.sample("a", 5)
    return t


def clock_gate():
    t = Bench("clock_gate", dict(clk=1, remote_clk=1, enable=1, remote_enable=1), dict(a=1, b=1))
    local = "dut.clk_gt_enable"
    remote = "dut.clk_gt_remote_enable_sync"
    t.drive(clk=0, remote_clk=0, enable=0, remote_enable=0)
    t.tick(cycles=5)
    t.drive(clk=1)
    t.sample(local, 0, "gated off")
    t.drive(enable=1)
    t.sample(local, 0, "enable while high cannot begin a runt pulse")
    t.drive(clk=0)
    t.drive(clk=1)
    t.sample(local, 1, "latch opens during low half")
    t.drive(enable=0)
    t.sample(local, 1, "disable while high cannot shorten pulse")
    t.drive(clk=0)
    t.drive(remote_enable=1)
    t.tick("remote_clk")
    for i in range(1, 5):
        t.drive(clk=1)
        t.sample(local, 0, "unrelated local gate remains closed")
        t.sample(remote, int(i == 4), "remote enable uses ungated clock")
        t.drive(clk=0)
        t.sample(remote, 0, "gated clock remains low with raw clock")
    return t


EXTERNAL_MODEL = """
module clock_source(input source, input rst,
    output generated_clk, output reset_out, output status);
    assign generated_clk = !source;
    assign reset_out = rst;
    assign status = !rst;
endmodule
"""


def check_observations(name, log, expected):
    expected_ids = set(range(len(expected)))
    observed = {}
    for line in log.read_text().splitlines():
        if line.startswith("OBS "):
            _, ident, observed_value = line.split()
            ident = int(ident)
            if ident in observed:
                raise AssertionError(f"{name}: duplicate observation {ident}")
            observed[ident] = observed_value
    if "OBS_DONE" not in log.read_text() or set(observed) != expected_ids:
        raise AssertionError(f"{name}: missing or unexpected observations")
    errors = []
    for i, want in enumerate(expected):
        value = observed[i]
        target = want["value"]
        actual = value if re.search(r"[xz]", value) else int(value, 16)
        if actual != target:
            errors.append((i, want["label"], target, actual))
    if errors:
        raise AssertionError(f"{name}: {len(errors)} failed observations: {errors[:10]}")
    return {"passed": True, "observations": len(expected)}


def run_short(name, bench, paths, *, extra=""):
    vectors = BUILD / "vectors"
    vectors.mkdir(parents=True, exist_ok=True)
    tb = vectors / (name + ".v")
    tb.write_text(bench.render(extra))
    write_json(tb.with_suffix(".json"), bench.expected)
    by_impl = {}
    for impl, rtl in paths.items():
        directory = BUILD / impl
        directory.mkdir(parents=True, exist_ok=True)
        trace, _ = simulate(name, "tb_observe", rtl, tb, directory=directory)
        by_impl[impl] = check_observations(name, trace, bench.expected)
    return by_impl


def random_combinational():
    rng = random.Random(202712)
    names = ("a", "b", "c")
    def build(depth):
        if depth == 0:
            leaf = rng.choice(names)
            return leaf, lambda v: v[leaf]
        left, left_fn = build(depth - 1)
        right, right_fn = build(depth - 1)
        op, evaluate = rng.choice((
            ("+", lambda a, b: a + b), ("-", lambda a, b: a - b),
            ("^", lambda a, b: a ^ b), ("&", lambda a, b: a & b),
            ("|", lambda a, b: a | b), ("*", lambda a, b: a * b),
        ))
        return f"({left} {op} {right})", lambda v: evaluate(left_fn(v), right_fn(v)) & 255

    expressions = {f"r{i}": build(rng.randrange(1, 4)) for i in range(32)}
    ports = (" ".join(f"input [7:0] {n} @(posedge clk);" for n in names) + " "
             + " ".join(f"output {n};" for n in expressions))
    declarations = "\n".join(f"wire [7:0] {n} = {e};" for n, (e, _) in expressions.items())
    source = f"module random_comb(inclk clk; {ports});\n{declarations}\nendmodule\n"
    t = Bench("random_comb", dict(clk=1, a=8, b=8, c=8), dict.fromkeys(expressions, 8))
    t.drive(clk=0)
    for i in range(100):
        values = dict(zip(names, (rng.randrange(256) for _ in names)))
        t.drive(**values)
        for n, (_, evaluate) in expressions.items():
            t.sample(n, evaluate(values), f"fixed-seed vector {i}: {n}")
    return source, t


def shared_sync():
    source = """module shared_sync(inclk ca; inclk cb; input level @(posedge ca);
output tap3; output tap4; output falling;);
reg state @(posedge ca); state.d = level;
wire tap3 @(posedge cb) = state.q.sync(3) & 1'b1;
wire tap4 @(posedge cb) = state.q.sync(4) & 1'b1;
wire falling @(negedge cb) = state.q.sync(3) & 1'b1;
endmodule
"""
    t = Bench("shared_sync", dict(ca=1, cb=1, level=1), dict(tap3=1, tap4=1, falling=1))
    t.drive(ca=0, cb=0, level=0)
    t.tick("ca")
    t.tick("cb", 5)
    t.drive(level=1)
    t.tick("ca")
    for i in range(1, 5):
        t.drive(cb=1)
        t.sample("tap3", int(i >= 3))
        t.sample("tap4", int(i >= 4))
        t.sample("falling", int(i > 3), "opposite edge uses independent chain")
        t.drive(cb=0)
        t.sample("falling", int(i >= 3))
    return source, t


def json_readback(name, source):
    """Stream the exported JSON directly into the independent Yosys reader."""
    dest = BUILD / "yosys" / (name + ".v")
    dest.parent.mkdir(parents=True, exist_ok=True)
    netlist = subprocess.check_output([BIN, source, "-f", "2048", "--emit", "json"], timeout=30)
    with dest.open("wb") as stream:
        subprocess.run(["yosys", "-q", "-f", "json", "-p", "check -assert; write_verilog -noattr", "-"],
                       input=netlist, stdout=stream, timeout=30, check=True)
    return dest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, default=REPO / "build" / "reference" / "Python")
    parser.add_argument("--yosys", action="store_true", help="score the Rust JSON netlists after Yosys readback")
    args = parser.parse_args()
    if not (args.reference / "src" / "clockverilog.py").is_file():
        parser.error("provide --reference pointing to Python/ from commit 1cac60f (see README)")
    reference = args.reference.resolve()
    BUILD.mkdir(parents=True, exist_ok=True)
    summary = BUILD/"summary.json"
    summary.unlink(missing_ok=True)
    compile_report = PARITY/"parity.json"
    parity = json.loads(compile_report.read_text())
    if not parity["passed"] or sha(BIN) != parity["rust_binary_sha256"]:
        raise SystemExit("First run verification/verify_against_python.py for this Rust binary")
    rtl = {impl: {name: PARITY/"cases"/("example-"+name)/(impl+".v") for name in TOP}
           for impl in ("rust", "python")}
    if args.yosys:
        rtl["yosys"] = {name: json_readback(name, PARITY/"cases"/("example-"+name)/"input.cv") for name in TOP}
    vectors = BUILD/"baseline_vectors"
    suites = prepare_baseline(vectors)
    baseline = {impl: run_baseline(suites, paths, BUILD/impl/"baseline", vectors)
                for impl, paths in rtl.items()}
    if any(scores != baseline["python"] for scores in baseline.values()):
        raise AssertionError("baseline scoreboards disagree")
    startup = {}
    for name, *_ in suites:
        def observations(impl):
            path = BUILD/impl/"baseline"/(name+".trace")
            return [line for line in path.read_text().splitlines()
                    if line.startswith(("PRE ", "POST ", "STATE ", "P ", "RESET ", "RESET_PROBE ", "I2C_", "PIPE "))]
        expected = observations("python")
        for impl in rtl:
            actual = observations(impl)
            if name == "pulse":
                # rst.sync(3) takes three clocks. The pulse model starts at sample 3.
                # Preserve all startup samples and compare both source RTLs even here.
                startup[impl] = actual[:3]
                if impl == "yosys":
                    # Compare all samples, including X propagation, with direct
                    # Yosys lowering of the RTL without a JSON round trip.
                    direct = BUILD / "direct"
                    direct.mkdir(exist_ok=True)
                    lowered = direct / "events.v"
                    with lowered.open("wb") as stream:
                        subprocess.run(["yosys", "-q", "-f", "verilog", "-p",
                                        "proc -noopt; write_verilog -noattr", "-"],
                                       input=rtl["rust"]["events"].read_bytes(),
                                       stdout=stream, check=True, timeout=30)
                    _, trace = simulate("pulse", "tb_pulse", lowered,
                                        vectors/"generated"/"tb_pulse.v", directory=direct)
                    native = [line for line in trace.splitlines() if line.startswith("P ")]
                    startup["direct_yosys"] = native[:3]
                    if actual != native:
                        raise AssertionError("pulse: JSON readback differs from direct Yosys lowering")
                    if actual[3:] != expected[3:]:
                        raise AssertionError("pulse: JSON readback differs after reset synchronization")
                    continue
            if actual != expected:
                raise AssertionError(f"{name}: {impl} and Python RTL traces differ")

    short = {}
    for scenario in (counter, comb, reset_modes, reset_logic, fsm_async,
                     sync, array_concat, instance, external_ip, latch, clock_gate):
        name = "quickstart" if scenario == counter else scenario.__name__
        short[name] = run_short(name, scenario(), {impl: paths[name] for impl, paths in rtl.items()},
                                extra=EXTERNAL_MODEL if scenario == external_ip else "")
    for name, generate in (("random_comb", random_combinational), ("shared_sync", shared_sync)):
        source, bench = generate()
        path = BUILD/(name+".cv")
        path.write_text(source)
        paths = {}
        for impl, cli in (("rust", [BIN, "-f", "2048"]), ("python", [sys.executable, reference/"src"/"clockverilog.py"])):
            dest = BUILD/impl/(name+".v")
            subprocess.run([*cli, path, "-o", dest, "--manifest", dest.with_suffix(".json")],
                           check=True, timeout=30)
            paths[impl] = dest
        if name == "shared_sync":
            chains = json.loads(paths["rust"].with_suffix(".json").read_text())["syncs"]
            if sorted(link["stages"] for link in chains) != [3, 4]:
                raise AssertionError("same-source/destination taps must share the longest chain")
        if args.yosys:
            paths["yosys"] = json_readback(name, path)
        short[name] = run_short(name, bench, paths)
    write_json(summary, {"passed": True, "pulse_before_synchronized_reset": startup, "baseline_suites": baseline, "short_suites": short,
                         "seed": 202712, "parity_report_sha256": sha(compile_report)})
    print(f"PASS {list(rtl)}: {len(suites)} baseline + {len(short)} short/model suites each")


if __name__ == "__main__":
    main()
