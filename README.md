# ClockVerilog

**English** · [繁體中文](README.zh-TW.md)

ClockVerilog is an experimental hardware description language that checks clock domains, register ownership, widths and estimated loads before emitting Verilog-2001.

## Try the compiler first

Install Rust 1.75+ with Cargo and a system linker. The compiler uses only the Rust standard library. Run from the repository root. The first command after `cd` prints a compiled counter. A successful `--check` exits with status zero without writing files.

```sh
cd Rust
cargo run --locked --offline -- --demo
cargo run --locked --offline -- examples/quickstart.cv --check
cargo run --locked --offline -- showcase/lanes_after.cv -o lanes.v
cargo test --locked --offline
```

No Python, synthesis tool or timing analyzer is needed for these commands. Edit [quickstart.cv](Rust/examples/quickstart.cv) and run the check again. Feed the generated RTL to your preferred simulator or synthesizer.

[CLI and examples](Rust/README.md) · [Language](Rust/docs/language.en.md) · [Test coverage](Rust/docs/verification.md) · [Verilog IP](verification/verilog-ip.md)

## Five design choices measured after synthesis

[Before and after code, trade-offs and reproduction](Rust/docs/optimization.en.md) · [Runnable examples](Rust/showcase/)

| Circuit | DFFs | Mapped cell area (µm²) | Area change |
|---|---:|---:|---:|
| Sticky fault flag | 16 → 1 | 104.538 → 13.034 | -87.53% |
| Retriggerable 16-cycle pulse | 16 → 5 | 97.622 → 45.486 | -53.41% |
| Four 8-bit accumulators | 32 → 32 | 393.946 → 302.442 | -23.23% |
| Four-word register file | 32 → 36 | 287.546 → 270.788 | -5.83% |
| Three-byte circular window | 32 → 32 | 327.180 → 331.968 | +1.46% |

Both sides are original ClockVerilog designs. Each passed 4,096 cycles against a behavioral model at RTL and after external mapping with Nangate45 typical cells. These are algorithm changes measured in one flow. The compiler does not promise automatic area savings. The circular window grew, so the simpler indexed version is preferable here.

## CDC branch scope in 0.3.1

Only `if_cdc`, `else if_cdc` and `else_cdc` permit a reviewed cross-domain register read in their own branch. Nested conditions start a new scope. Plain `if`, `else if` and `else` reject unsynchronized foreign data even inside a marked branch. [Example](Rust/tutorial/cdc_branches.cv) · [Branch rules](Rust/docs/language.en.md#cdc-branches)

## New in 0.3.0

- Exceeding 32 estimated RTL loads per source or branch stops compilation. Fan-in and depth produce warnings. Diagnostics show affected files, lines and groups. Review the [limits and migration notes](Rust/README.md#limits).
- `rst.sync(3).group("gp12")` creates a named buffer branch after a shared synchronizer. `-B` can split simple controls. In the two-leaf test, synthesis removed portable `buf` primitives and peak fanout stayed at 128. A user-supplied buffer cell reduced it to 16 at a cost of 7.980 µm².
- `--no-attributes` omits vendor hints. `--manifest` writes native metadata. SDC templates require endpoint review. Only explicit `--json` or `--emit json` requests use a locally installed Yosys for netlist export. No synthesis tools, STA programs or cell libraries are shipped.

## Read and write a register

```verilog
module counter(
    inclk clk;
    inrst rst;
    input enable @(posedge clk);
    output count.q;
);
    reg [7:0] count @(posedge clk);
    if (rst.sync)
        count.d = 8'd0;
    else if (enable)
        count.d = count.q + 8'd1;
endmodule
```

Read through `.q` and write through `.d`. Both reset and enable are in one priority chain. Separate update roots for `count` trigger `MULTIDRIVER`. [Generated Verilog](Rust/generated/quickstart.v)
