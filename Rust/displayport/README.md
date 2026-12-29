# ClockVerilog two-lane DisplayPort experiment

**English** · [繁體中文](README.zh-TW.md)

This directory contains a digital source, sink and synthesizable four-clock self-test in 21 ClockVerilog modules. The default self-test transmits two RGB888 pixels per video beat across two RBR-rate lanes. The scoreboards observe the two ends of the link. They compare individual pixels, frame boundaries and selected stream attributes.

The reference for comparison is [Parretto DisplayPort v2.0.1](https://github.com/Parretto/DisplayPort/tree/67d47165b0200e2ceb52d229b47c6618e1002b79). This experiment uses an independent architecture and the ClockVerilog project's own Gray-pointer FIFO design. No upstream source, firmware, license keys, synthesis tools or technology libraries ship here. The tested scope is a subset. There is no claim of DisplayPort compliance or full equivalence to the upstream design.

## Compile first

Run from the Rust directory in a POSIX shell with Rust 1.75+ and a system linker. The checked-in lookup tables are sufficient for compilation.

```sh
cargo build --release --locked --offline
./target/release/clockverilog -B displayport/*.cv --check --top dp_demo
mkdir -p build/displayport
./target/release/clockverilog -B displayport/*.cv --top dp_demo \
  -o build/displayport/displayport.v --manifest build/displayport/design.json \
  --sdc build/displayport/dp_demo.sdc -p pclk=20 -p tx_clk=26.936064 \
  -p link=6.172848 -p rx_clk=26
```

The load limit stays at 32. Portable buffers may disappear during optimization. There are 17 review warnings across the complete set of modules. Nine concern table depth, two flag long selection chains, two flag wide comparisons, two cover Gray pointer lanes and two mark explicit data crossings. Each FIFO instance has two guarded payload banks. The top-level SDC enumerates all four paths. Supply mapped endpoints, Gray skew and data stability constraints before timing analysis. Check the actual mapped loads and the timing of the lookup tables.

## Reproduce the tests

The first command needs Python 3.9+ and Icarus Verilog. Additional commands use separately installed tools. The final command needs a local checkout of the linked reference revision and permission to use it. The runner never downloads tools or code.

```sh
python3 displayport/verify.py
python3 displayport/verify.py --hd
python3 displayport/verify.py --synth
python3 displayport/verify.py --upstream /path/to/DisplayPort
```

The HD run uses Verilator 5 with timing support, Make and C++20. The synthesis option invokes Yosys on generic logic. The runner writes RTL, metadata, per-top SDC templates and logs to `build/displayport/`. The optional upstream comparison uses the original encoder module and decoder function. It reads the original LFSR and Reed–Solomon functions into temporary simulation includes and removes them when the test ends. See the [test runner](verify.py) for the exact files. No reference RTL enters the generated design.

| Test | Observed result |
| --- | --- |
| [Codec](tb_codec.sv) | 1,024 encoder inputs and 2,048 decoder cases. All 536 legal symbol/disparity pairs agree with the reference encoder and decoder function. Invalid and wrong-disparity flags use separate checks. |
| [Whitening](tb_whiten.sv) and [parity](tb_sdp.sv) | 32,768 byte intervals against a serial LFSR and the upstream step. 8,192 SDP header/data words against the reference parity step, with injected errors. |
| [Optional alignment](tb_align.sv) and [AXI Stream](tb_axis.sv) | All ten bit offsets plus timeout. 4,096 pairs with stalls, stable payloads and malformed SOF detection. |
| [AUX policy](tb_policy.sv) | ACK, NACK, DEFER, timeout, retry exhaustion, insufficient rate, CR/EQ failure and HPD restart. |
| [Compact transport](tb_link.sv) | Three clock/phase combinations, each with 32 frames of 16 × 4, 2,048 pixels, 128 lines and 32 MSAs. Additional tests cover invalid codes, a stopped reader, overflow, common reset and retraining. |
| [HD self-test](tb_hd.sv) | Two 1280 × 720 frames, 1,843,200 checked pixels, 1,440 lines, two MSAs and zero source stalls. One 32,768-symbol window measured 15,018 pixel ticks. The rounded nominal Mvid is 15,019. The counter advances by two. |

## Integration contract

- [dp_demo](demo.cv) connects a moving test pattern, source, sink and transaction-level AUX responder. Hold reset high with all four clocks running for at least 18 cycles of the slowest clock. Assert synchronized HPD after reset and keep take high for continuous output. Reset both endpoints around disconnect or after a fault. Reset discards pending data.
- [dp_source](tx.cv) stripes even and odd pixels across two lanes. It transmits R, G and B on successive link clocks. The compact mode waits for eight pairs. The HD specialization starts after two pairs and relies on continuous active video for the remainder. A line contains 80 transfer units of 35 symbol times each. Each carries 24 data symbols per lane and 11 fill positions including FS and FE. An empty read raises tx_error. The physical link has no ready signal.
- [dp_sink](rx.cv) checks training patterns, disparity, code validity, lane agreement on controls, MSA framing and fill length. It reconstructs SOF/EOL from the received width and the MSA boundary. A successful take returns valid data one cycle later. Long stalls can overflow the FIFO. [axis.cv](axis.cv) provides separately tested 48-bit stream adapters, with TUSER for SOF and TLAST for EOL.
- [fifo.cv](fifo.cv) stores 16 pairs in two 26-bit banks per instance. Only registered Gray pointer bits cross synchronizers. The payload crosses under explicit read guards. The HD clocks are approximately 50 MHz, 37.125 MHz, 162 MHz and 38.46 MHz. With two pixels per beat, the nominal pixel rate is 74.25 MHz. Mvid/Nvid is fixed for this profile, without dynamic clock recovery.

## Boundaries

The lab framing uses a fixed two-lane MSA layout, shortened blanking/training rules and a byte transaction model of selected DPCD registers. The original policy firmware, native electrical AUX, full HPD timing, PHY, lane deskew, board ports, driver API, other link rates and lane counts, 10-bit color, audio packet scheduling and clock recovery remain outside this implementation. Alignment and SDP parity are standalone blocks. The main loop receives aligned code groups. An upstream device has not been used as a complete source or sink. The simulations do not establish interoperability, post-route timing or CDC safety.

## Why the buffer implementation matters

With `-B`, the compiler estimated at most 13 loads on any final synchronization stage across these modules. Flattening and optimization change the circuit. Yosys 0.52 merged several matching reset chains and removed portable buffers. The following counts are input pin connections per distinct output net in the flattened dp_demo design.

| Maximum load | Portable buf | Retained BUF_X1 |
| --- | ---: | ---: |
| Final synchronizer Q | 54 | 31 |
| Other DFF Q | 402 | 32 |
| Explicit buffer output | None left | 26 |

Two of 33 identifiable final synchronizer nets exceeded 32 in the first run. None exceeded 32 in the second. The busiest ordinary Q in the first run was the low read-address bit of the receive FIFO. The second run uses a separately supplied Nangate45 typical Liberty file to retain BUF_X1 boundaries. Other logic stays generic. This experiment measures connectivity only. A target flow must still check timing, capacitance and physical placement.

```sh
python3 displayport/pin_counts.py /path/to/NangateOpenCellLibrary_typical.lib
```
