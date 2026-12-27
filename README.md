# ClockVerilog

**English** · [繁體中文](README.zh-TW.md)

ClockVerilog is an experimental RTL language that checks clock domains and generates Verilog-2001. It tracks signal widths, register ownership and clock edges across module boundaries. You can also export a JSON manifest of clock-domain crossings and an SDC template.

## Choose a compiler

Both directories contain a complete compiler, 18 examples, generated outputs, tests and documentation. You can copy either directory into a separate project.

| Compiler | Requirements | Reference |
| --- | --- | --- |
| [Rust](Rust/README.md) | Rust 1.75+ and Cargo, standard library only | [Language guide](Rust/docs/language.en.md) |
| [Python](Python/README.md) | Python 3.9+, standard library only | [Language guide](Python/docs/language.en.md) |

## A counter with an enable input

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

The counter samples `enable` on the rising edge of `clk`. The register reads through `.q` and updates through `.d`. When neither branch runs, it holds its value. The compiler generates a synchronizer for `rst.sync`. [Generated Verilog](Rust/generated/quickstart.v)

## Compile the example

Run either block from the repository root. Each compiler writes `build/counter.v` inside its own directory.

### Rust

```sh
cd Rust
cargo build --release --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
```

### Python

```sh
cd Python
mkdir -p build
python3 src/clockverilog.py examples/quickstart.cv -o build/counter.v
```

## Use existing Verilog modules

Declare the port and clock-domain contract with `extern module` in a `.cv` file. The compiler emits a named-port instance. Give the original Verilog implementation and the generated RTL to your simulator or synthesis tool together. [Working example and test results](verification/verilog-ip.md)

## Verification

The [Rust tests](Rust/docs/verification.md) and [Python tests](Python/docs/verification.md) run independently. The optional comparison suite exercises both compilers with the same inputs. Run these commands from the repository root with both toolchains, Icarus Verilog and Yosys installed.

```sh
python3 verification/verify_against_python.py
python3 verification/verify_behavior.py
python3 verification/verify_external_ip.py both --yosys
```

The 0.1.0 comparison covered 90 compiler cases and 22 RTL simulation suites per implementation. Generated SDC templates require clock periods and mapped endpoints. Review CDC protocols, generated clocks and physical timing constraints for your design.
