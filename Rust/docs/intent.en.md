# How to design and review ClockVerilog circuits

**English** · [繁體中文](intent.zh-TW.md) · [Syntax](language.en.md) · [CLI](../README.md)

## Start from observable behavior

Write down the clock and sampling edge, the cycle a transfer is accepted, which outputs are valid, how long they must stay stable during stalls, and reset behavior with the clock stopped. Decide whether latency, throughput and behavior outside valid cycles are observable. A passing test with different contracts does not establish equivalence.

For example, [APB with full reset](../benchmarks/amba/apb.cv) resets every field. [Control-only APB](../benchmarks/amba/apb_payload.cv) captures commands on `cmd_ready && cmd_valid` and responses on `PENABLE && PREADY`. The FSM owns transaction order. Data registers have a single writer and hold between transfers. This removes reset loads by changing the contract for invalid cycles. Do not make this change when reset must wipe data or force safe external values. The compiler preserves explicit resets.

## Decisions for authors and code generators

1. Declare domains and define each wire once. Read `.q`, update `.d` from one ownership tree. A missing write holds the register. Resolve simultaneous writes at the addressed word when both writes are legal. Do not hide a second driver behind another condition.
2. Express protocol phases in one inline FSM. Put common capture at one entry point. In the [bridge](../benchmarks/amba/ahb_to_apb.cv), `ERR` drives the first error cycle. `second.q` overlaps the second cycle with `IDLE`. Moving command acceptance into a stalled APB access would change the AHB contract.
3. Use one flat conditional expression for a selection. For priority, write ordered clocked branches. For parallel arithmetic, mark stage boundaries with parentheses in [pip](../examples/pipeline.cv). Validate the longest depth and align valid, tags and surrounding control separately. Pipeline registers advance on every edge. The compiler does not invent backpressure.
4. Keep foreign Verilog implementation details behind a checked interface. A signature checks connectivity, widths and declared domains only. Rework algorithms whose timing or ownership is ambiguous. Prefer a small runnable counterexample to a new syntax exception.
5. Record estimated loads and their consumers before changing a threshold. Fewer warnings alone cannot establish safety.

## What a load means

A logical selection can become many physical gates, one shared expression or no circuitry. The following 64-bit cases use independent data inputs. With the synchronized variant, substitute `en.sync(3)` sampled on the receiving clock. See the [measurements](../benchmarks/logic.json).

| Expression | Direct input pins | Sinks driven by third-stage Q | Cell types after mapping |
|---|---:|---:|---|
| `en ? d : 64'd0` | 64 | 64 | 64 AND2 |
| `{64{en}} & d` | 64 | 64 | 64 AND2 |
| `en ? d : z` | 64 | 64 | 64 MUX2 |
| `en ? d : d` | 0 | 0 | selection removed |

The two load columns count sink pins in separate runs. The first three synchronized runs retained three DFFs each. The first and second stages each drive the next D input. The last Q drives the selection. A constant zero allows the mux to simplify to AND. The physical driver of an input port is outside the module. A specific cell, transition, delay or timing violation cannot be inferred from width.

### RTL intent and independent sampling

Describe when each consumer samples data and whether consumers must agree on the same cycle. The compiler enforces clock-domain rules and emits RTL. It leaves technology mapping, cell selection, buffering and drive strength to the implementation flow. `-f` only changes diagnostics.

In [sync_load.cv](../tutorial/sync_load.cv), one synchronized level controls two 65-bit operations. Its third Q has 130 estimated RTL loads. Keep this shared chain if both consumers must agree. Changing the threshold, assigning an alias or adding a neutral expression cannot improve the circuit.

When sampling independently is intentional, use [explicit groups](language.en.md#distribution). Each group starts at the original signal. The source drives one first stage per chain, and each stage drives its own consumers. Check `syncs[].registers` and `rtl_loads` in the manifest. After synthesis, verify each path from first D to last Q, actual loads and reconvergence. Check timing, capacitance and routing in the target flow.

In [guard.cv](../tutorial/guard.cv), the enable controls a 64-bit sum and a state bit. The synchronized reset holds the payload while resetting state. Both estimates reach 65. Try these commands from Rust. The first succeeds with two W_FANOUT warnings.

```sh
cargo run --locked --offline -- tutorial/guard.cv --check
cargo run --locked --offline -- tutorial/guard.cv --manifest guard.json -o guard.v
```

## Timing boundaries

- `.sync(n)` samples a level and needs receiving edges. A short pulse may disappear. Use a handshake, counter or FIFO as appropriate. Never synchronize bus data as unrelated levels and assume coherency.
- `.force` bypasses synchronization. Only an asynchronous event can assert while stopped. Read each endpoint in `reset_connections`, including those grouped into a single warning. Check recovery/removal or setup/hold and restart sequencing.
- Each `if_cdc`, `else if_cdc` or `else_cdc` marks its own arm. Inner conditions establish new scope. Document source stability, destination capture and reset order. Review [the FIFO](../examples/async_fifo.cv) for registered Gray bits and payload capture. Verify skew and maximum delay separately. A blanket false path may override these constraints.
- SDC is a template. Fill real periods and mapped pins. Check resolved collections and unconstrained paths. Confirm that the first-stage exception covers only its D input. A cycle count alone cannot prove a transfer between unrelated clocks. Replace the template with protocol-specific constraints where needed. Clock forwarding preserves identity, without creating another clock.

## Reproduce the comparisons

All AMBA implementations here were written for the interfaces of the supplied **amba-offline-rebuilt-linux-x86_64.tar.gz** archive, SHA-256 `698a26bbbeebace76849bcf38388b04afbd8b2e3d0c5439b95d5f2ec6415a648`. The reference RTL and test platform remain external. The [handwritten pipeline](../benchmarks/pipeline.v) and its testbench are included. Start in Rust.

```sh
cargo build --release --locked --offline
./target/release/clockverilog benchmarks/amba/apb_payload.cv --check
./target/release/clockverilog benchmarks/amba/ahb_to_apb.cv -f 512 --check
python3 scripts/measure_logic.py --liberty "$LIB" --cells "$CELLS"
python3 scripts/measure_amba.py --examples "$EXAMPLES" --liberty "$LIB" --cells "$CELLS"
```

Only the last two commands use Python 3, Icarus 12, Yosys 0.52 and ABC. Point LIB and CELLS to the Nangate45 typical Liberty and matching Verilog model. EXAMPLES is the extracted examples directory. Scripts write to build/logic and build/amba. Both sides use flattened synthesis, DFF mapping and the same ABC library. Areas are sums of cell areas in µm². Peak counts direct cell input pins per net excluding CK and including reset. No layout or timing signoff is claimed.

[Raw AMBA results](../benchmarks/amba.json) cover both APB reset policies. The payload variant uses the default warning threshold. Full-reset APB and the other wide designs use `-f 512`. Both stages of simulation check three successful IJTAG reads and the deliberately stale final comparison against the actual new value. The AHB test also rejects all seven unsupported burst codes locally. The bridge test checks nine requests and five two-cycle errors. The AXI example latches settings and holds one pending data beat. It can stall during refill. It does not implement a new slave or certify exclusive or unaligned access. These tests cover selected transactions, not every legal trace.
