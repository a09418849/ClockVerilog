# Verification

**English** · [繁體中文](verification.zh-TW.md)

## Checks in 0.7.0

From `Rust/`, run `python3 scripts/verify_intent.py` for cut widths, stalls, prefetch and bit windows. Run `python3 scripts/verify_lsp.py` for the editor protocol over stdio. See [the new checks](analysis.en.md) and [language server](lsp.en.md). The historical 0.2.0 reports and filled timing files below are archived evidence. Generate fresh templates with the current compiler.

### Results for this release

Rust 1.75.0 and stable 1.101.0 each passed 79 tests. The language server was also exercised with Neovim 0.11.5 on Linux. Interactive checks cover file detection, attachment, hover and a width diagnostic before saving. The [new circuit tests](analysis.en.md) use independent expected values.

| Scope | Result |
|---|---|
| [Front end](../results/v0.7.0/parity.json) | 90 cases with explicit expected warning and SDC differences from the frozen reference |
| [Behavior](../results/v0.7.0/behavior.json) and [external Verilog](../results/v0.7.0/external-ip.json) | 22 simulated suites and 20 external IP checks for each implementation |
| [RTL and optional JSON](../results/v0.7.0/rtl.json) | 18 designs read back, 9 behavioral suites repeated |
| [CLI and timing templates](../results/v0.7.0/contracts.json) | 105 rejected inputs, 18 templates, 58 individual missing fields rejected |
| [Optional mapped tests](../results/v0.7.0/mapped.json) | 6 mapped designs, 8 zero-delay and 24 propagation-delay suites. A separate I2C test covers four transfers. OpenSTA resolved selectors for 7 designs. |

The archived numbers describe the tested fixtures and tool versions. No synthesis program, timing engine or cell library is included.

[Design intent, synchronizer loads and Verilog comparisons](intent.en.md)

[Group tests](../tests/distribution.rs) check complete chains, reuse, rejected aliases, grouped resets and first-stage timing exceptions. [SDC tests](../scripts/verify_contracts.py) reject missing, ambiguous and duplicate mapped pins, including different selectors resolving to one name. The [RTL tests](../scripts/verify_showcase.py) inject a delayed first sample into one group and check both consumers. They also compare the FSM adder with and without attributes over 4,096 cycles for each reset policy.

<a id="timing-examples"></a>
## Run the timing examples

Run from `Rust/`. The first two commands only need the Rust toolchain and linker. The remaining commands use Icarus Verilog. The generated design is Verilog-2001. The testbench uses SystemVerilog for `$fatal`.

```sh
cargo run --locked --offline -- tutorial/request_slot.cv --check
cargo build --release --locked --offline
mkdir -p build/guide
./target/release/clockverilog tutorial/request_slot.cv -o build/guide/request_slot.v
iverilog -g2012 -s tb_request_slot -o build/guide/slot build/guide/request_slot.v tests/tb_request_slot.v
vvp build/guide/slot
./target/release/clockverilog examples/reset_modes.cv -o build/guide/reset_modes.v
iverilog -g2012 -s tb_reset_edges -o build/guide/edges build/guide/reset_modes.v tests/tb_reset_edges.v
vvp build/guide/edges
```

- [Request buffer](../tests/tb_request_slot.v) checks all 256 bytes with each value of the last flag, an unavailable link, changing inputs after acceptance, link loss and zero to three stalled response cycles. Require `PASS request_slot accepted=512 retired=512`.
- [Reset timing](../tests/tb_reset_edges.v) checks a pulse with no clock edge, then counts assertion and release edges for the two rising-edge registers in [reset_modes.cv](../examples/reset_modes.cv). Require `PASS reset_edges stopped pulse, assertion and release`. For the direct path see [tb_controls.v](../tests/tb_controls.v).
- In the full regression, [verify_docs.py](../scripts/verify_docs.py) rebuilds both designs and requires success **and** the completion records. Use the [full command sequence](#run-suite) for its other prerequisites.

### Check that the test catches a real mistake

On a scratch copy of [request_slot.cv](../tutorial/request_slot.cv), make just one change per run. Recompile that copy, then rerun the request test. Each of these changes passed compilation without warnings in 0.6.0. Each failed simulation.

| Change | What the test observes |
|---|---|
| Move `link_up` from the `req_ready` expression to the EMPTY transition guard only. | The sender observes ready while the link is unavailable. |
| Move the complete `response.d` write from acceptance to the FULL → EMPTY transition. | The first valid response still has unknown data. |
| Replace `{req_last, req_data}` with `{1'b0, req_data}`. | Items 0–255 pass. Item 256 loses bit 8. |

For a new interface, count actual handshakes at each edge, check every required field while valid using four-state comparisons, and verify stability during stalls. Define whether reset cancels pending items. Bound waits and reject an early exit without the expected count. A simulator can print a nonzero error count and still exit successfully if the test ends with `$finish` alone.

## 0.3.1 CDC tests

[Branch tests](../tests/cdc_branches.rs) exercise 256 combinations of nested annotations and foreign operands, mixed chains, reset paths, FSM actions, diagnostics and SDC guards. Run `cargo test --offline --locked --test cdc_branches`. The optional `python3 scripts/verify_showcase.py` also runs [1,024 input vectors](../tutorial/tb_cdc_branches.v) with standard output and again with `--no-attributes`. This tests selection and hold behavior under stable data, without modeling metastability.

## Compiler regression

The comparison enumerates expected warning differences for transparent masks, implicit stages, dynamic reads and warnings retained during error recovery. Unexpected or missing warnings and mismatched error codes fail the comparison. It checks the replacement of legacy exceptions by individual lane and data reviews.

The Rust-only path is `cargo test --locked --offline`. Tests exercise the demo, native metadata and SDC with an empty executable search path. The [original design pairs](optimization.en.md) have separate RTL and mapped measurements. For RTL regression use Python 3.9+, Icarus Verilog and Tcl, with the commands below. Add `--with-yosys` to `verify.py`, `verify_controls.py` and `verify_docs.py` only when testing the optional netlist export.

The compatibility suite uses a frozen Python reference from Git, allowing `-f 2048` only in the historical comparison. The compiler tests verify warnings and successful output for over-budget designs. The comparison covered 90 front-end cases and 22 simulated suites per compiler. To repeat it, run these commands from the repository root in a clone with history.

```sh
mkdir -p build/reference
git archive 1cac60f1dccaf78372be2ca81e77e549bce61999 Python | tar -x -C build/reference
python3 verification/verify_against_python.py
python3 verification/verify_behavior.py
python3 verification/verify_external_ip.py both
```

## Historical measurements through 0.2.0

| Check | Recorded result |
| --- | --- |
| Native compiler | Offline check, release build and 21 tests passed on stable. All 21 tests also passed on Rust 1.75. [Summary](../results/summary.json) |
| JSON readback | All 18 designs passed Yosys hierarchy and structural checks. All 9 baseline suites matched the RTL scores after re-emission as Verilog. |
| Python frontend baseline | 62 original assertion groups passed and all 18 examples reproduced the archived Python outputs byte for byte. [Log](../results/python-reference.log) |
| Differential frontend | 90/90, comprising 72 actual compiler invocations from the baseline and 18 examples. [Parity](../results/parity.json) |
| RTL generation, elaboration and structure | 18/18. Yosys found one deliberate latch in `latch` and two in `clock_gate`. The other examples had zero inferred latches. [Structure](../results/rtl-structure.json) |
| RTL behavior | 22 suites per implementation, covering all 18 provided examples plus generated fixtures. Python scored both traces against the same expectations. [Behavior](../results/behavior.json) |
| CLI and Tcl contracts | 105 rejected inputs, 18 fail-closed templates and 57 individually tested missing fields. Also exercised FIFO cycle/period validation, same-clock mapping and Tcl variable names. [Contracts](../results/contracts.json) |
| Cell mapping | Six mapped designs, 8 zero-delay suites, 24 cell-delay suites. A separate tri-state I2C mapping passed zero-delay simulation for four transactions. [Mapped](../results/mapped.json) |
| Real STA pin checks | OpenSTA loaded the filled SDC for 7 designs, resolved 19 first-stage D pins and confirmed timing paths for the 64 FIFO launch registers and 8 capture pins. Yosys netlist checks covered 57 synchronizer stages across the 7 designs. [Mapped](../results/mapped.json) |

The [generated files](../generated/) come from the verified Rust executable.
The recorded comparison used the Python 0.1.0 compiler and its original fixtures. The tests compare diagnostic and warning codes,
timing metadata and observable output. The comparator normalizes declaration
order, roles and generated names where the two backends represent the same
logic differently. Rust records event membership and emits binary state constants
in cases where the Python snapshot represents those details differently.

### Coverage for 0.2.0

The Python reference receives the original inputs. The harness adapts only legacy FSM and array declarations and the nested I2C divider expression for Rust. The 90 comparisons cover shared behavior. Native tests and two additional circuits cover new features.

- [controls.cv](../tutorial/controls.cv) checks reductions and extension across 256 inputs, stopped-clock reset behavior and clearing all four words on both direct RTL and JSON readback. Tcl rejects each of the three missing SDC review fields independently.
- [bank32.cv](../tutorial/bank32.cv) clears 32 words of 32 bits each using `rf.d[:][31:0]`. The checks cover 32 writes, the fanout warning and synthesis from JSON. [RTL](../tutorial/bank32.v) · [JSON](../tutorial/bank32.json) · [SDC](../tutorial/bank32.sdc)
- The [documentation check](../scripts/verify_docs.py) matches the examples in both languages to their source files and compares the committed RTL with fresh compiler output.

### JSON readback and reset

All 18 JSON examples passed `synth` and `check -assert` in Yosys 0.52, with the test implementation linked for external IP. The comparison ran 22 simulation suites each on Rust RTL, historical Python RTL and JSON readback. The latch stimulus waits 1 ns between closing the enable and changing the input to avoid a simultaneous transition race.

The pulse fixture uses a three-stage synchronized reset. At samples 1 and 2 the source RTL outputs zero while Yosys outputs X. All three paths agree at samples 3 through 119. Direct Yosys lowering and JSON readback agree on all 120 samples. See `pulse_before_synchronized_reset` in the behavior report. Export uses `proc -noopt` to preserve the FSM state register used for X injection. Later synthesis can change internal names and unknown-state behavior.

## Historical build and runtime cost (0.2.0)

Measured on Linux x86-64 with a two-CPU quota, an 8 GiB memory limit, Rust 1.101.0 and Yosys 0.52. The release executable was 1,603,264 bytes. Wall time includes process startup and is the median for repeated runs. RSS is the largest individual process peak reported by Linux `wait4`. Concurrent processes are counted separately.

| Task | Runs | Wall time | Peak RSS |
| --- | ---: | ---: | ---: |
| Offline release build with empty target directory | 1 | 13.50 s | 261 MiB |
| Unchanged rebuild | 7 | 33.2 ms | 16.4 MiB |
| Rebuild after touching main.rs only | 1 | 1.28 s | 149 MiB |
| Counter to Verilog | 21 | 1.80 ms | 1.9 MiB |
| Asynchronous FIFO to Verilog | 21 | 3.74 ms | 2.2 MiB |
| Asynchronous FIFO to Yosys JSON | 15 | 67.42 ms | 14.4 MiB |
| Historical Python FIFO to Verilog | 11 | 277.96 ms | 18.1 MiB |

The clean build consumed 23.01 CPU seconds. Results depend on hardware, toolchain and design size.

<a id="run-suite"></a>
## Reproduce

Install Rust 1.75+ with Cargo, Python 3.9+, Icarus Verilog (`iverilog` and `vvp`),
and Tcl (`tclsh`). Optional netlist testing uses Yosys. The separate mapped tests use Yosys, ABC and OpenSTA.
This run used Rust/Cargo 1.101.0 and 1.75.0, Python 3.12.14, Icarus 12.0,
Yosys 0.52, Tcl 8.6.16 and OpenSTA 2.0.17.

```sh
python3 scripts/verify.py
python3 scripts/verify_showcase.py
```

Run the SDC and CLI checks after generating the RTL.

```sh
python3 scripts/verify_contracts.py
python3 scripts/verify_controls.py
python3 scripts/verify_docs.py
```

The mapped runner uses a Nangate-compatible Verilog cell model and three
distinct Liberty characterizations. This run used the FreePDK45 library
files pinned below. Supply the model and libraries from a local installation.
Their SHA-256 digests are in the run report. [FreePDK45 revision](https://github.com/mflowgen/freepdk-45nm/tree/d3be42a72ca6eabff54a4f3be50c16613f69f1b6)

```sh
python3 scripts/verify_mapped.py \
  --model /path/to/stdcells.v \
  --liberty-typ /path/to/stdcells.lib \
  --liberty-min /path/to/stdcells-bc.lib \
  --liberty-max /path/to/stdcells-wc.lib
```

The runners write logs, test vectors and traces under `build/`. A recorded
summary is written after the selected checks finish. CI separates Rust-only tests from RTL and SDC checks. The reported runs were
executed locally in the task workspace.

| Behavioral regression | Test content |
| --- | --- |
| FIFO normal / reverse / drift | Three clock ratios, reset epochs and paused clocks, full/drain, randomized traffic, ordered scoreboard |
| APB binary / one-hot | Identical stimulus, setup/access/wait, partial strobes, read/write, error, reset abort, exact private RTL encoding |
| One-hot FSM | Four codes, priority, holding, cancellation and reset |
| Events | 120 sampled cycles, rise/fall, repeating/rearmed count, fixed-width pulse, reset |
| I2C | 7-bit address, one-byte read/write, open-drain, ACK/NACK and clock stretching |
| Pipeline | 100 samples, different latencies, offset alignment |

Each APB DUT trace matched all 2,195 observations, including 265 accepted
requests, 263 completions, 2 reset aborts and 243 wait cycles. The three FIFO
suites scored 121/108, 128/121 and 143/132 completed writes/reads, respectively.
Reset epochs flush the outstanding words. The generated combinational fixture
compared 3,200 seeded input samples against a Python model.

## Timing scope

OpenSTA resolves clock ports and mapped endpoints. The FIFO test identifies launch registers by Q nets and queries paths from their clock pins. It checks all 64 launch and 8 capture pins with review fields filled for reachability testing. It assigns no fixed cycle relationship. Complete generated clocks, I/O and skew constraints for the implementation.

The Icarus SDF checks cover characterized cell propagation at fast, typical
and slow operating conditions. Each corner includes a measured nonzero
inverter delay as an annotation check. The simulation uses ideal clocks and
omits interconnect parasitics and SDF setup/hold checks. I2C uses two mapped
tri-state buffers with testbench pull-ups and is tested at zero delay.

## FIFO reset and physical design contract

The 8-word, 8-bit asynchronous FIFO uses registered binary/Gray pointers,
explicit single-bit synchronizers, full/empty flags, a startup handshake
and a control/storage hierarchy. All state uses sampled synchronous
reset. External reset must remain asserted until **both clocks have
resumed and sampled it sufficiently**; requests must be low during raw
reset. No behavior is promised if reset releases before a stopped
clock samples it. Busy flags block traffic during initialization; obey
the local interface handshake. Reset discards outstanding words; it
does not zero storage.

This is not a formal proof or qualified production FIFO. You must
validate MTBF/placement, Gray-bit skew bounds, data stability,
constraints for actual clock relationships, reset coverage and CDC/RDC.
Multicycle values alone do not establish a safe asynchronous transfer.

I2C is a single-master, one-byte 7-bit subset: no repeated START,
arbitration, bus recovery, timeout or electrical/timing compliance claim.
APB has a deliberate idle bubble and one outstanding command. RTL simulation
checks one-hot state codes. Mapped-state preservation depends on the synthesis
tool. The archive includes sources, tests, generated RTL and verification
reports. Install the timing tools and cell library separately.

## Known limits

- Experimental frontend; no mature standardized HDL, optimizer, full
  Verilog/SystemVerilog parser or mature LSP.
- The .cv extension and extern module signature are provisional choices.
- No positional parameter overrides, signed arithmetic, arbitrary-precision numeric
  constants, generate loops, general RAM inference, or formal CDC proof.
- Logical domain metadata is not physical netlist identity.
- Pure synchronization aliases are prohibited syntactically, but
  algebraic expressions can simplify; not a proof of every possible
  attempt to conceal timing.
- One owner per DFF or static array word, with exclusive array ownership for dynamic writes. different edges
  treated as separate domains; no arbitrary liveness/guard proof.
- Drivers of shared open-drain nets need integrated design review.
