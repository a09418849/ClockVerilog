# Instantiating a Verilog module

**English** · [繁體中文](verilog-ip.zh-TW.md)

ClockVerilog resolves module names from the `.cv` inputs. Place the external signature in the caller or a separate `.cv` file. Pass the original `.v` implementation to the simulator or synthesis tool. [Rust parser](../Rust/src/parser.rs#L120) · [Python parser](../Python/src/clockverilog.py#L338)

## How the compilers check the interface

1. Both compilers look up the child module in the dependency graph. An unresolved name triggers `INSTANCE_MODULE`. [Rust](../Rust/src/compiler.rs#L119) · [Python](../Python/src/clockverilog.py#L1227)
2. The instance must connect each named port with the declared direction, width and clock domain. Here `.ip_clk(clk)` maps `@(posedge ip_clk)` to the parent’s `@(posedge clk)`. If the external data output has no declared domain, specify it in the binding with `.result(wire [7:0] ip_result @(posedge clk))`. [Rust](../Rust/src/compiler.rs#L828) · [Python](../Python/src/clockverilog.py#L1073)
3. The compiler records the signature and emits a named-port instance. Downstream tools link the Verilog implementation. [Rust](../Rust/src/compiler.rs#L1015) · [Python](../Python/src/clockverilog.py#L1227)

For clock and reset outputs, use `outclk` and `outrst` in the signature and receive them with `setclk` and `wirerst` on the instance. [Rust example](../Rust/examples/external_ip.cv) · [Python example](../Python/examples/external_ip.cv)

## Example

The following ports match the original Verilog module. [Signature](verilog-ip/byte_transform.cv) · [Caller](verilog-ip/verilog_bridge.cv) · [Implementation](verilog-ip/byte_transform.v)

```verilog
extern module byte_transform(
    inclk ip_clk;
    input [7:0] operand @(posedge ip_clk);
    output [7:0] result @(posedge ip_clk);
);
```

Run either compiler from the repository root. Both write to separate files under `build/`.

```sh
mkdir -p build

# Rust
cargo build --manifest-path Rust/Cargo.toml --release --locked --offline
Rust/target/release/clockverilog verification/verilog-ip/verilog_bridge.cv \
  verification/verilog-ip/byte_transform.cv -o build/rust-bridge.v

# Python
python3 Python/src/clockverilog.py verification/verilog-ip/verilog_bridge.cv \
  verification/verilog-ip/byte_transform.cv -o build/python-bridge.v
```

Link the generated wrapper with the Verilog implementation and testbench. For Python, substitute `build/python-bridge.v` in the following command.

```sh
iverilog -g2005 -s tb_verilog_bridge -o build/bridge.vvp \
  build/rust-bridge.v verification/verilog-ip/byte_transform.v \
  verification/verilog-ip/tb_verilog_bridge.v
vvp build/bridge.vvp
```

## Observed results

| Test | Result for both compilers |
| --- | --- |
| Valid signature and implementation | 256 samples passed for each of the two ways to specify the output clock. Yosys checked hierarchy and structure. |
| Missing `extern module` | `INSTANCE_MODULE`. Passing the original Verilog file as ClockVerilog source also failed. |
| Missing, unknown or incompatible ports in the caller | `PIN_MISSING`, `PIN_UNKNOWN`, `PIN_DIRECTION`, `PIN_WIDTH` and `PIN_DOMAIN` were detected. |
| An output with no domain drives a register | `UNKNOWN_DOMAIN`. |
| Missing Verilog implementation or renamed output | Icarus failed during elaboration. |
| Verilog output narrowed to four bits | Icarus warned and padded the signal. The testbench detected the incorrect value. |
| Falling-edge implementation with a rising-edge signature | Elaboration succeeded. The testbench detected the incorrect cycle. |

Run with `rust`, `python` or `both`. The runner requires Python, Icarus Verilog and the selected compiler toolchain. Add `--yosys` to check the linked design. [Recorded results](verilog-ip-results.json)

```sh
python3 verification/verify_external_ip.py both --yosys
```
