# ClockVerilog

**English** · [繁體中文](README.zh-TW.md)

ClockVerilog is an experimental hardware description language that checks clock domains, register ownership, widths and estimated loads before emitting Verilog-2001.

**Version 0.7.0** adds a standalone Rust language server. The compiler rejects ambiguous pipeline cuts and comparisons that rebuild one complete vector from mixed synchronizer taps. Regenerate SDC files on upgrade. Review pointer lanes and cross-domain data paths separately.

[New checks, FIFO and bit window](Rust/docs/analysis.en.md) · [Editor setup](Rust/docs/lsp.en.md) · [Tests and limitations](Rust/docs/verification.md)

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

## When does a request count?

Try the [one-entry request buffer](Rust/tutorial/request_slot.cv). On a rising edge with `req_valid && req_ready` high, the receiver captures the byte and its end-of-line flag together in `response.d`. The sender can change its inputs on the next cycle. During a stall, `response.q` still holds the accepted item.

[Nine review cases](Rust/docs/intent.en.md#review) · [Cycle-by-cycle handshake](Rust/docs/language.en.md#acceptance) · [Reset with a stopped clock](Rust/docs/language.en.md#reset-choice) · [Run 512 transfers](Rust/docs/verification.md#timing-examples)

## Independent synchronizers

Only an explicit `.sync(n)` accepts `.group("name")`. Each group samples the original source through its own complete chain. Within one module, matching source, width, destination clock, edge and group share a chain. Different depths select different stages. The [two-group example](Rust/showcase/groups.cv) emits six synchronization registers. Check the [generated RTL](Rust/showcase/groups.v) and the [SDC template](Rust/showcase/groups.sdc).

**Use separate groups only when consumers can observe the change on different cycles.** For consumers that must agree on the same edge, use the same stage of one chain. The compiler warns about independent crossings. Synthesis may merge equivalent registers. Review the [rules and migration notes](Rust/docs/language.en.md#distribution).

`-f N` warns above N estimated RTL loads per source (default 32). `W_FANOUT` lists use sites, loads and the group for a synchronizer. Only synchronizer warnings suggest grouping. Changing the threshold leaves RTL and timing constraints unchanged. Warnings allow output. `--check` never writes files.

The compiler resumes at recognizable declarations, control blocks, modules or file boundaries. Errors return a nonzero exit status and preserve existing output files. A conditional block or FSM can report just its first problem. Missing delimiters may force the parser to skip a region. Recheck after fixing errors.

## Compiler checks and video example

A single-element concatenation cannot alias a synchronizer. [Packing nine bits](Rust/tutorial/packing.cv) is legal. Dynamic array addresses contribute to fanout, disjoint static words can have separate owners, and the compiler supports constant tables and named instance parameters. See the [language guide](Rust/docs/language.en.md).

The [two-lane DisplayPort experiment](Rust/displayport/README.md) checks two 720p frames across four clocks, covering 1,843,200 pixels. Upstream comparisons cover the codec, scrambler and SDP parity. Full link interoperability, PHY and board testing remain open. Check all modules from the Rust directory.

```sh
cargo run --locked --offline -- displayport/*.cv --check --top dp_demo
```

## Align operands with `pip()`

Two products and an offset must come from the same input cycle. These two assignments from the [runnable example](Rust/examples/pipeline.cv) specify one and two internal pipeline stages.

```verilog
y1.d = pip((a*d) + (c*d) + offset, 1);
y2.d = pip(((a*d) + (c*d)) + offset, 2);
```

Parentheses place register boundaries. The last argument checks the longest internal path. The compiler delays `offset` automatically. The destination register is separate. For inputs sampled on rising edge k, the results appear at k+1 and k+2. A depth mismatch raises `PIP_DEPTH`. Use `pip()` within a single clock domain. Align valid, tags and line boundaries separately. Internal stages keep running during a stall.

```sh
cargo run --locked --offline -- examples/pipeline.cv
```

## Measured against original Verilog

The [handwritten pipeline](Rust/benchmarks/pipeline.v) uses seven clocked assignments. ClockVerilog uses the two above. Both mapped to 224 DFFs and passed 197 output checks each at RTL and again after mapping. For AMBA, both versions ran the same IJTAG transactions. The last column identifies design changes that affect the comparison.

| Circuit | Original Verilog area µm² | ClockVerilog area µm² | Change | What changed |
|---|---:|---:|---:|---|
| Pipeline | 8,128.428 | 8,107.414 | -0.26% | Automatic bypass alignment |
| APB4 | 672.182 | 667.660 | -0.67% | Full payload reset retained |
| APB4 / control reset | 672.182 | 596.638 | -11.24% | Reset pins 93 → 2, peak 93 → 57 |
| AHB-Lite | 1,503.698 | 1,486.408 | -1.15% | SINGLE only. Other modes return a local error |
| AHB → APB | 766.080 | 770.336 | +0.56% | One capture point, two-cycle ERROR retained |
| AXI4 | 815.024 | 1,456.350 | +78.69% | Latched configuration and one write slot with refill bubbles |

External Yosys 0.52, ABC and Nangate45 typical cells. These are single-flow measurements of specific implementations. The control-only APB version requires invalid payloads to be ignored and is unsuitable for mandatory data wiping. The extra AXI4 storage has a substantial cost. Physical timing and full protocol certification are outside this experiment.

[Design intent and reproduction](Rust/docs/intent.en.md) · [AMBA sources](Rust/benchmarks/amba/) · [Language and limits](Rust/docs/language.en.md)

## RTL checks

- The [wide selection example](Rust/tutorial/sync_load.cv) has two 65-bit uses of one synchronized control. Its Q drives 130 estimated RTL loads.
- Related reset warnings are grouped while SDC retains each endpoint. Module constants can size inputs. Use `outclk PCLK = HCLK;` to forward an input clock in the same domain.

## CDC branch scope

Only `if_cdc`, `else if_cdc` and `else_cdc` permit a reviewed cross-domain register read in their own branch. Nested conditions start a new scope. Plain `if`, `else if` and `else` reject unsynchronized foreign data even inside a marked branch. [Example](Rust/tutorial/cdc_branches.cv) · [Branch rules](Rust/docs/language.en.md#cdc-branches)

## Output formats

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
