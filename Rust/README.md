# ClockVerilog for Rust

**English** · [繁體中文](README.zh-TW.md)

The Rust compiler checks ClockVerilog source files and emits Verilog-2001, SDC templates and JSON metadata. This directory contains the complete implementation.

**Version 0.7.0** adds a standalone Rust language server. The compiler rejects ambiguous pipeline cuts and comparisons that rebuild one complete vector from mixed synchronizer taps. Regenerate SDC files on upgrade. Review pointer lanes and cross-domain data paths separately.

[New checks, FIFO and bit window](docs/analysis.en.md) · [Editor setup](docs/lsp.en.md) · [Tests and limitations](docs/verification.md)

## Quick start

Install Rust 1.75 or later with Cargo. The release build uses the standard library and builds offline. On Windows, use `target/release/clockverilog.exe`. Run the commands from this directory.

```sh
cargo run --locked --offline -- --demo
cargo build --release --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
./target/release/clockverilog examples/async_fifo.cv --check
./target/release/clockverilog examples/async_fifo.cv --top async_fifo \
  -o build/async_fifo.v --sdc build/async_fifo.sdc \
  --manifest build/async_fifo.json
./target/release/clockverilog --help
```

## Read the timing in the generated RTL

Run `cargo run --offline --locked -- tutorial/request_slot.cv`. Locate the combinational expression for `req_ready` and the single write to `response`. An input annotation such as `@(posedge clk)` declares a domain. Capturing the request takes an explicit register update. See the [handshake trace](docs/language.en.md#acceptance), [executable tests](docs/verification.md#timing-examples) and [nine review cases](docs/intent.en.md#review).

A successful `--check` means the source passed the compiler's checks. Read the warnings, then verify data validity, the crossing protocol and [reset with a stopped clock](docs/language.en.md#reset-choice). Changing `-s` can change the length of an implicit synchronizer. Changing `-f` only adjusts a warning threshold.

## Independent synchronizers

Only an explicit `.sync(n)` accepts `.group("name")`. Each group samples the original source through its own complete chain. Within one module, matching source, width, destination clock, edge and group share a chain. Different depths select different stages. The [two-group example](showcase/groups.cv) emits six synchronization registers. Check the [generated RTL](showcase/groups.v) and the [SDC template](showcase/groups.sdc).

**Use separate groups only when consumers can observe the change on different cycles.** For consumers that must agree on the same edge, use the same stage of one chain. The compiler warns about independent crossings. Synthesis may merge equivalent registers. Review the [rules and migration notes](docs/language.en.md#distribution).

`-f N` warns above N estimated RTL loads per source (default 32). `W_FANOUT` lists use sites, loads and the group for a synchronizer. Only synchronizer warnings suggest grouping. Changing the threshold leaves RTL and timing constraints unchanged. Warnings allow output. `--check` never writes files.

The compiler resumes at recognizable declarations, control blocks, modules or file boundaries. Errors return a nonzero exit status and preserve existing output files. A conditional block or FSM can report just its first problem. Missing delimiters may force the parser to skip a region. Recheck after fixing errors.

## Compiler checks and video example

A single-element concatenation cannot alias a synchronizer. [Packing nine bits](tutorial/packing.cv) is legal. Dynamic array addresses contribute to fanout, disjoint static words can have separate owners, and the compiler supports constant tables and named instance parameters. See the [language guide](docs/language.en.md).

The [two-lane DisplayPort experiment](displayport/README.md) checks two 720p frames across four clocks, covering 1,843,200 pixels. Upstream comparisons cover the codec, scrambler and SDP parity. Full link interoperability, PHY and board testing remain open. Check all modules from the Rust directory.

```sh
cargo run --locked --offline -- displayport/*.cv --check --top dp_demo
```

## Review the design

Specify observable timing before choosing reset, latency and crossing policies. In `pip()`, parentheses place stage boundaries and the second argument checks the maximum internal depth. Bypass operands are aligned automatically. [Design intent, synchronizer loads and Verilog comparisons](docs/intent.en.md)

```sh
cargo run --locked --offline -- examples/pipeline.cv
cargo run --locked --offline -- tutorial/guard.cv --check
```

The [wide selection example](tutorial/sync_load.cv) has two 65-bit uses of one synchronized control. Its Q drives 130 estimated RTL loads.

## CDC branch scope

Only `if_cdc`, `else if_cdc` and `else_cdc` permit a reviewed cross-domain register read in their own branch. Nested conditions start a new scope. Plain `if`, `else if` and `else` reject unsynchronized foreign data even inside a marked branch. [Example](tutorial/cdc_branches.cv) · [Branch rules](docs/language.en.md#cdc-branches)

```sh
cargo run --locked --offline -- tutorial/cdc_branches.cv --check
```

<a id="limits"></a>
## RTL limits and grouping

[Five original before/after designs and measured results](docs/optimization.en.md) · [Grouping semantics and portability](docs/language.en.md#distribution)

Each leaf has a 64-bit guard. Both reset groups exceed 32 estimated loads. Inspect both first-stage D selectors before using the template.

```sh
./target/release/clockverilog showcase/leaf.cv showcase/top.cv --check
./target/release/clockverilog showcase/leaf.cv showcase/top.cv --top top -p clk=10 -o build/top.v --sdc build/top.sdc --manifest build/top.json
```

| Option | Behavior |
|---|---|
| `--demo` | Compile the built-in counter without an input file |
| `-f N` | Warn above N estimated loads and list usage sites, default 32 |
| `-i N` | Warn at N operand bits in reductions and comparisons, default 32 |
| `-d N` / `-l N` | Warn at N serial wire selections or array read levels / dependent expression operations, defaults 3 / 32 |
| `-s N` | Minimum synchronizer stages, 2–64, default 3 |
| `--source-comments` | Mark RTL blocks with input number, line and byte column |
| `--no-attributes` | Omit FSM and synchronizer hints in emitted RTL |
| `-p CLOCK=PERIOD` | Fill a positive top-level clock period in SDC, repeat for multiple clocks |

Legacy test budgets are `-f 256` for `apb_master`, `apb_onehot` and `i2c_master`, `-f 64` for `tutorial/controls.cv` and `-f 1024` for `tutorial/bank32.cv`. These examples trigger warnings at the default threshold. A higher limit does not repair a circuit. Review actual loads before changing it.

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

Write a register through `.d` and read it through `.q`. The compiler infers domains for combinational signals. Use a synchronizer at the point where a single-bit level crosses domains, as in `a.d = data + remote.q.sync(3);`. A pure synchronization alias triggers `SYNC_ALIAS`. Multi-bit transfers require a protocol. Explicit crossings are recorded for review.

## Explicit state encoding

```verilog
module onehot_controller(
    inclk clk;
    inrst rst;
    input start @(posedge clk);
    input finish @(posedge clk);
    input cancel @(posedge clk);
    input consume @(posedge clk);
    input [7:0] data @(posedge clk);
    output ready;
    output busy;
    output valid;
    output result.q;
);
    reg [7:0] result @(posedge clk);
    fsm ctrl @(posedge clk) begin
        wire ready = (ctrl.cur == IDLE) && !rst.sync(3);
        wire busy = (ctrl.cur == WAITING) && !rst.sync(3);
        wire valid = (ctrl.cur == REPORT) && !rst.sync(3);

        statrst rst.sync(3) -> IDLE begin
            result.d = 8'd0;
        end
        case IDLE ('b0001) begin
            if (start) -> WAITING begin
                result.d = data;
            end
        end
        case WAITING ('b0010) begin
            if (cancel) -> DRAIN;
            else if (finish) -> REPORT begin
                result.d = result.q + data;
            end
        end
        case REPORT ('b0100) begin
            if (consume) -> DRAIN;
        end
        case DRAIN ('b1000) begin
            -> IDLE;
        end
        default : IDLE;
    endfsm
endmodule
```

The state machine uses the specified codes. The default transition returns to `IDLE`. [Complete one-hot example](examples/onehot.cv)

<a id="v020"></a>

## Migrating to 0.2.0

- Combine the former FSM declaration and body. Put `begin` directly after the event and close with `endfsm`. Define dependencies first. Labels are private to the FSM. Targets with the same event share one `case`, and a transition and its data actions share the same branch guard.
- Write `{4}` after an array name for four words indexed from 0 through 3. Only one dimension is supported. The depth must be a power of two from 2 to 1024. Assigning an eight-bit constant to `rf.d[:][7:0]` updates every word. Reads select one address.
- Keep `?:` to one level. Express priority with clocked branches or decode mutually exclusive controls. Extend data with concatenation and replication. Reduction operands follow the usual clock-domain rules.
- `rst.sync` needs clock edges. The example uses `!rst_n.force` for a direct active-low reset. One `W_RESET_FORCE` warning covers matching endpoints of a reset clause. With the clock stopped, only `mode` resets immediately because its event includes the reset edge. Both `sampled` and `rf` wait for a rising clock edge. Check reset release timing.

For a 32-word, 32-bit bank, see [bank32.cv](tutorial/bank32.cv) and its [generated RTL](tutorial/bank32.v).

[Source](tutorial/controls.cv) · [Verilog](tutorial/controls.v) · [JSON](tutorial/controls.json) · [SDC](tutorial/controls.sdc) · [Testbench](tests/tb_controls.v)

```verilog
module controls(
    inclk clk;
    inrst rst_n;
    input we @(posedge clk);
    input [1:0] addr @(posedge clk);
    input [7:0] data @(posedge clk);
    output value;
    output flags;
    output extended;
    output active;
    output sampled.q;
);
    reg [7:0] rf {4} @(posedge clk);
    reg sampled @(posedge clk);
    if (!rst_n.force) begin
        rf.d[:][7:0] = 8'd0;
        sampled.d = 1'b0;
    end else begin
        if (we) rf.d[addr][7:0] = data;
        sampled.d = 1'b1;
    end

    wire [7:0] value = rf.q[addr][7:0];
    wire [5:0] flags = {|value, &value, ^value, ~|value, ~&value, ~^value};
    wire [15:0] extended = {{8{value[7]}}, value};

    fsm mode @(posedge clk or negedge rst_n) begin
        wire active = mode.cur == RUN;
        statrst !rst_n.force -> IDLE;
        case IDLE ('b0) begin
            if (we) -> RUN;
        end
        case RUN ('b1) begin
            if (!we) -> IDLE;
        end
        default : IDLE;
    endfsm
endmodule
```

```sh
./target/release/clockverilog tutorial/controls.cv -f 64 -o build/controls.v \
  --manifest build/controls.json --sdc build/controls.sdc
python3 scripts/verify_controls.py
```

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

Use `--manifest FILE` or `--emit manifest` for native metadata alone without Yosys. Select only one JSON output per invocation.

```sh
./target/release/clockverilog examples/async_fifo.cv --json build/netlist.json -o build/async_fifo.v
yosys -p 'read_json build/netlist.json; hierarchy -check -top async_fifo; check -assert'
```

## Tests

Run `cargo test --locked --offline` for Rust tests. RTL simulation with `python3 scripts/verify.py` uses Python 3.9+ and Icarus Verilog. Use `python3 scripts/verify_showcase.py` for the design pairs. Only add `--with-yosys` to `verify.py` for the optional external netlist checks.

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
