# ClockVerilog

**English** · [繁體中文](README.zh-TW.md)

ClockVerilog is an experimental hardware description language. It checks signal widths, register ownership and clock domains across modules and emits Verilog-2001, SDC templates and Yosys netlists.

The compiler is written in Rust. Build offline with Rust 1.75+, Cargo and a system linker. It has no third-party crates. RTL, SDC and legacy metadata generation work without Python or Yosys.

[CLI and 18 examples](Rust/README.md) · [Language reference](Rust/docs/language.en.md) · [Verification and limitations](Rust/docs/verification.md)

## What changed in 0.2.0

This release requires source changes. Define each FSM inline and close it with `endfsm`. Put the array word count in braces after the name. Nested conditional expressions now fail compilation. See the [migration guide](Rust/README.md#v020) and [simulated example](Rust/tutorial/controls.cv).

## Build from source

```sh
cd Rust
cargo build --locked --offline --release
cargo test --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
```

## Export a single Yosys JSON file

Install `yosys` on PATH. Run these commands in `Rust/` to export and check one netlist.

```sh
./target/release/clockverilog examples/quickstart.cv --emit json -o build/counter.json
yosys -p 'read_json build/counter.json; hierarchy -check -top counter; check -assert'
```

The [example netlist](Rust/generated/quickstart.json) stores native Yosys data in `modules` and domain information, synchronizers, crossing declarations and instance mappings in `clockverilog`. Preserve the original file because Yosys drops the extension on re-export. See [output options](Rust/README.md) to emit RTL, SDC and one JSON file together.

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

## Use existing Verilog modules

Declare the port and clock-domain contract with `extern module` in a `.cv` file. The compiler emits a named-port instance. Give the original Verilog implementation and the generated RTL to your simulator or synthesis tool together. [Working example and test results](verification/verilog-ip.md)

## Verification and compatibility

Python is used for testing only. Install Python 3.9+, Icarus Verilog, Tcl and Yosys. Run from the repository root.

```sh
python3 Rust/scripts/verify.py
python3 Rust/scripts/verify_contracts.py
python3 Rust/scripts/verify_controls.py
python3 Rust/scripts/verify_docs.py
python3 verification/verify_external_ip.py rust --yosys
```

To repeat the differential tests, use a Git clone containing the historical commit. These commands extract the frozen Python compiler into the ignored test directory.

```sh
mkdir -p build/reference
git archive 1cac60f1dccaf78372be2ca81e77e549bce61999 Python | tar -x -C build/reference
python3 verification/verify_against_python.py
python3 verification/verify_behavior.py --yosys
python3 verification/verify_external_ip.py both --yosys
```

The test harness translates legacy FSM and array declarations for Rust and adapts the I2C divider expression. The comparison covered 90 compiler cases and 22 RTL simulation suites per implementation. Generated SDC templates require clock periods and mapped endpoints. Review CDC protocols, generated clocks and physical timing constraints for your design.
