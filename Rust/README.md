# ClockVerilog for Rust

**English** · [繁體中文](README.zh-TW.md)

The Rust compiler checks ClockVerilog source files and emits Verilog-2001, SDC templates and JSON metadata. This directory contains the complete implementation.

## Quick start

Install Rust 1.75 or later with Cargo. The release build uses the standard library and builds offline. On Windows, use `target/release/clockverilog.exe`. Run the commands from this directory.

```sh
cargo build --release --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
./target/release/clockverilog examples/async_fifo.cv --check
# The following JSON export needs yosys on PATH
./target/release/clockverilog examples/async_fifo.cv --top async_fifo \
  -o build/async_fifo.v --sdc build/async_fifo.sdc \
  --json build/async_fifo.json
./target/release/clockverilog --help
```

## Clock domains and registers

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

Write a register through `.d` and read it through `.q`. The compiler infers domains for combinational signals. Use a synchronizer at the point where a single-bit level crosses domains, as in `a.d = local_enable & remote.q.sync(3);`. A pure synchronization alias triggers `SYNC_ALIAS`. Multi-bit transfers require a protocol. A guarded `if_cdc` records a crossing for review.

## Explicit state encoding

```verilog
fsm state @(posedge clk);
state begin
    statrst rst.sync(3) -> IDLE;
    case IDLE ('b001) begin
        if (start) -> RUN;
    end
    case RUN ('b010) begin
        if (trigger.cnt(5)) -> DONE;
    end
    case DONE ('b100) begin
        if (ack) -> IDLE;
    end
    default : IDLE;
end
```

The state machine uses the specified codes. The default transition returns to `IDLE`. [Complete one-hot example](examples/onehot.cv)

## Command line

Pass one or more `.cv` files. Modules are resolved by dependency. Use `extern module` for an existing Verilog implementation and supply the original `.v` separately during simulation or synthesis.

| Option | Effect |
| --- | --- |
| `-o FILE` | Write the selected output to a file |
| `--check` | Parse and type-check the source |
| `--sync-min N` | Set the minimum number of synchronizer stages, default 3 |
| `--sdc FILE` | Write a timing constraint template |
| `--json FILE` | Use Yosys to write one netlist including clock metadata |
| `--manifest FILE` | Write domain and crossing metadata |
| `--top MODULE` | Select the top module for SDC generation |
| `--emit FORMAT` | Choose `verilog`, `sdc`, `json` or `manifest` |

## Single-file JSON netlist

Use `--json FILE` alongside Verilog and SDC, or `--emit json -o FILE` for JSON alone. The compiler pipes RTL to Yosys for `proc -noopt` and `write_json`. It preserves the native `creator`, `modules`, cells and connections and adds the top-level `clockverilog` object. For example, `clockverilog.syncs` lists synchronizer chains. External declarations become black boxes. Load their implementations separately with `read_verilog`.

The Yosys 0.52 reader rejects booleans and `null`. The extension encodes `opaque` and `cross` as 0 or 1 and absent domains and clock references as empty strings. Keep the original file. Yosys ignores the extension and drops it on re-export. The metadata describes the source design. Check physical pin names after mapping.

Use `--manifest FILE` or `--emit manifest` for legacy metadata alone without Yosys. Select only one JSON output per invocation.

```sh
yosys -p 'read_json build/async_fifo.json; hierarchy -check -top async_fifo; check -assert'
```

## Tests

Run `cargo test --locked --offline` to test the compiler. For RTL simulation and structural checks, install Python 3.9+, Icarus Verilog and Yosys, then run `python3 scripts/verify.py`. Fresh outputs go to `build/rtl/`.

[Language reference](docs/language.en.md) · [Design principles](docs/axioms.md) · [Verification and limitations](docs/verification.md)

## Examples

Each [generated](generated/) design includes a Verilog file, an SDC template and a Yosys JSON netlist with clock metadata.

| Source | Feature | Output |
| --- | --- | --- |
| [quickstart.cv](examples/quickstart.cv) | Enabled counter and implicit hold | [quickstart.v](generated/quickstart.v) |
| [async_fifo.cv](examples/async_fifo.cv) | 8×8 asynchronous FIFO, Gray pointers and reset handshake | [async_fifo.v](generated/async_fifo.v) |
| [apb_master.cv](examples/apb_master.cv) | APB master with a binary FSM | [apb_master.v](generated/apb_master.v) |
| [apb_onehot.cv](examples/apb_onehot.cv) | APB master with one-hot encoding | [apb_onehot.v](generated/apb_onehot.v) |
| [i2c_master.cv](examples/i2c_master.cv) | I2C read, write and clock stretching | [i2c_master.v](generated/i2c_master.v) |
| [onehot.cv](examples/onehot.cv) | State transitions and priority | [onehot.v](generated/onehot.v) |
| [events.cv](examples/events.cv) | Edge detection, counts and pulse widths | [events.v](generated/events.v) |
| [pipeline.cv](examples/pipeline.cv) | Pipeline stage and operand alignment | [pipeline.v](generated/pipeline.v) |
| [sync.cv](examples/sync.cv) | Shared synchronizers and destination domains | [sync.v](generated/sync.v) |
| [reset_modes.cv](examples/reset_modes.cv) | Synchronous and asynchronous reset | [reset_modes.v](generated/reset_modes.v) |
| [reset_logic.cv](examples/reset_logic.cv) | Reset logic with `wirerst` | [reset_logic.v](generated/reset_logic.v) |
| [array_concat.cv](examples/array_concat.cv) | Array addressing, slices and concatenation | [array_concat.v](generated/array_concat.v) |
| [instance.cv](examples/instance.cv) | Clock mapping across modules | [instance.v](generated/instance.v) |
| [external_ip.cv](examples/external_ip.cv) | External Verilog module interface | [external_ip.v](generated/external_ip.v) |
| [clock_gate.cv](examples/clock_gate.cv) | Clock gating and domain crossings | [clock_gate.v](generated/clock_gate.v) |
| [latch.cv](examples/latch.cv) | Explicit latch | [latch.v](generated/latch.v) |
| [fsm_async.cv](examples/fsm_async.cv) | Asynchronous reset and default state | [fsm_async.v](generated/fsm_async.v) |
| [comb.cv](examples/comb.cv) | Combinational logic and widths | [comb.v](generated/comb.v) |
