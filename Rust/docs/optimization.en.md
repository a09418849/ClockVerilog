# ClockVerilog design comparisons

**English** · [繁體中文](optimization.zh-TW.md)

These five original examples compare two ClockVerilog descriptions of each interface. The area changes come from the design choices shown below. The compiler checks ownership, clock domains and widths and generates balanced dynamic reads. It does not automatically choose a different algorithm.

Each pair ran for 4,096 cycles against a separate behavioral model at RTL and after mapping. The [testbench](../showcase/tb_pairs.v) checks the outputs after each rising edge, including repeated starts, clear with write, overflow and wraparound. Results are sampled tests, without formal equivalence, placement, routing or timing sign-off. A smaller cell sum need not improve timing or FPGA resource use.

| Circuit | DFFs | Mapped cell area (µm²) | Area change |
|---|---:|---:|---:|
| Sticky fault flag | 16 → 1 | 104.538 → 13.034 | -87.53% |
| Retriggerable 16-cycle pulse | 16 → 5 | 97.622 → 45.486 | -53.41% |
| Four 8-bit accumulators | 32 → 32 | 393.946 → 302.442 | -23.23% |
| Four-word register file | 32 → 36 | 287.546 → 270.788 | -5.83% |
| Three-byte circular window | 32 → 32 | 327.180 → 331.968 | +1.46% |

The register-file and circular-window questions arose while studying [CV32E40P](https://github.com/openhwgroup/cv32e40p/tree/b353438ff469c030c89f6804f3b24a2852880e8b) and [core_jpeg_decoder](https://github.com/ultraembedded/core_jpeg_decoder/tree/6c81abeba4596b038a27f8258620d3cd91dfbff6). The examples use original small interfaces and testbenches without importing upstream RTL. The table measures these examples only. Do not extrapolate the savings to a complete CPU or JPEG decoder.

## Sticky fault flag

Only the presence of a fault is observable. Reduce the inputs before the register and keep a single sticky bit. Preserve the vector if software needs per-source history.

Mapped area 104.538 → 13.034 µm² (-87.53%) · DFFs 16 → 1

**Before** · [alarm_before.cv](../showcase/alarm_before.cv)

```verilog
    input [15:0] faults @(posedge clk);
    output alarm;
);
    reg [15:0] seen @(posedge clk);
    if (clear) seen.d = 16'd0;
    else seen.d = seen.q | faults;
    wire alarm = |seen.q;
```

**After** · [alarm_after.cv](../showcase/alarm_after.cv)

```verilog
    input [15:0] faults @(posedge clk);
    output alarm;
);
    reg sticky @(posedge clk);
    if (clear) sticky.d = 1'b0;
    else sticky.d = sticky.q | (|faults);
    wire alarm = sticky.q;
```

## Retriggerable 16-cycle pulse

The original delay line exposes one bit. Separate the active flag and remaining time. On a new start the output stays high for the current edge and 15 more. A synchronous clear wins over start. A counter adds a carry path.

Mapped area 97.622 → 45.486 µm² (-53.41%) · DFFs 16 → 5

**Before** · [pulse_before.cv](../showcase/pulse_before.cv)

```verilog
    input start @(posedge clk);
    output busy;
);
    reg [15:0] delay @(posedge clk);
    if (clear) delay.d = 16'd0;
    else if (start) delay.d = 16'hffff;
    else delay.d = {1'b0, delay.q[15:1]};
    wire busy = delay.q[0];
```

**After** · [pulse_after.cv](../showcase/pulse_after.cv)

```verilog
    input start @(posedge clk);
    output busy;
);
    reg [3:0] left @(posedge clk);
    reg active @(posedge clk);
    if (clear) begin
        active.d = 1'b0;
        left.d = 4'd0;
    end else if (start) begin
        active.d = 1'b1;
        left.d = 4'd15;
    end else if (active.q) begin
        active.d = left.q != 4'd0;
        left.d = left.q - 4'd1;
    end
    wire busy = active.q;
```

## Four 8-bit accumulators

One address changes on each edge. The indexed read selects the old value before addition. The indexed write updates only that word. This shares an adder at the cost of a mux before it. The compiler lowers dynamic reads to a balanced address tree.

Mapped area 393.946 → 302.442 µm² (-23.23%) · DFFs 32 → 32

**Before** · [lanes_before.cv](../showcase/lanes_before.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] delta @(posedge clk);
    output value;
);
    reg [7:0] sums {4} @(posedge clk);
    if (clear) sums.d[:][7:0] = 8'd0;
    else begin
        if (addr == 2'd0) sums.d[0][7:0] = sums.q[0][7:0] + delta;
        if (addr == 2'd1) sums.d[1][7:0] = sums.q[1][7:0] + delta;
        if (addr == 2'd2) sums.d[2][7:0] = sums.q[2][7:0] + delta;
        if (addr == 2'd3) sums.d[3][7:0] = sums.q[3][7:0] + delta;
    end
    wire [7:0] value = sums.q[addr][7:0];
```

**After** · [lanes_after.cv](../showcase/lanes_after.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] delta @(posedge clk);
    output value;
);
    reg [7:0] sums {4} @(posedge clk);
    wire [7:0] value = sums.q[addr][7:0];
    if (clear) sums.d[:][7:0] = 8'd0;
    else sums.d[addr][7:0] = value + delta;
```

## Four-word register file

Clear four valid bits instead of 32 payload bits. Reading an invalid word returns zero. Even a write during clear remains hidden. This requires four extra flip-flops and a read mask. **Old data remains in storage.** Do not use this when erasure is required.

Mapped area 287.546 → 270.788 µm² (-5.83%) · DFFs 32 → 36

**Before** · [bank_before.cv](../showcase/bank_before.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input wr @(posedge clk);
    input [7:0] data @(posedge clk);
    output value;
);
    reg [7:0] words {4} @(posedge clk);
    if (clear) words.d[:][7:0] = 8'd0;
    else if (wr) words.d[addr][7:0] = data;
    wire [7:0] value = words.q[addr][7:0];
```

**After** · [bank_after.cv](../showcase/bank_after.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input wr @(posedge clk);
    input [7:0] data @(posedge clk);
    output value;
);
    reg [7:0] words {4} @(posedge clk);
    reg live {4} @(posedge clk);
    if (clear) live.d[:][0] = 1'b0;
    else if (wr) live.d[addr][0] = 1'b1;
    if (wr) words.d[addr][7:0] = data;
    wire [7:0] value = live.q[addr][0] ? words.q[addr][7:0] : 8'd0;
```

## Three-byte circular window

The input word at the selected address is replaced on each non-clear edge. Read that byte and the next two with wraparound. A doubled packed word and a shift remove two address additions. On this small design the extra selection logic costs area. Keep the indexed version for this target.

Mapped area 327.180 → 331.968 µm² (+1.46%) · DFFs 32 → 32

**Before** · [ring_before.cv](../showcase/ring_before.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] data @(posedge clk);
    output window;
);
    reg [7:0] samples {4} @(posedge clk);
    if (clear) samples.d[:][7:0] = 8'd0;
    else samples.d[addr][7:0] = data;
    wire [1:0] next_addr = addr + 2'd1;
    wire [1:0] last_addr = addr + 2'd2;
    wire [23:0] window = {samples.q[last_addr][7:0], samples.q[next_addr][7:0], samples.q[addr][7:0]};
```

**After** · [ring_after.cv](../showcase/ring_after.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] data @(posedge clk);
    output window;
);
    reg [7:0] samples {4} @(posedge clk);
    if (clear) samples.d[:][7:0] = 8'd0;
    else samples.d[addr][7:0] = data;
    wire [31:0] packed_data = {samples.q[3][7:0], samples.q[2][7:0], samples.q[1][7:0], samples.q[0][7:0]};
    wire [63:0] rotated = {packed_data, packed_data} >> {addr, 3'd0};
    wire [23:0] window = rotated[23:0];
```

## Independent synchronization and synthesis

The [two-group example](../showcase/groups.cv) has two independent consumers. Each requests three sampling edges. [Generated RTL](../showcase/groups.v) contains six synchronization registers. In the [testbench](../showcase/tb_independent.v), delaying only the first west sample by one cycle leaves the east consumer on schedule. This checks RTL connectivity. It does not model analog metastability.

| Yosys 0.52 step | Distinct synchronizer Q nets | Consumer registers |
|---|---:|---:|
| `proc -noopt` | 6 | 2 |
| `synth -top groups` | 3 | 2 |

The synthesizer merged corresponding stages even with `ASYNC_REG`. Both names survived as aliases of the same signal. Count distinct connections and inspect the driving registers. A reduced RTL load per group gives no guarantee about the implementation. Check the first-stage pins before using the [SDC template](../showcase/groups.sdc). If the mapped design has merged chains, review the implementation and timing constraints before applying exceptions.

Run this optional experiment from the Rust directory. Compare the bit IDs of the six names starting with `en_sync_` in the two netlists.

```sh
mkdir -p build
yosys -p 'read_verilog showcase/groups.v; proc -noopt; write_json build/pre.json; synth -top groups; write_json build/post.json'
```

## Reproduce the comparison

From the Rust directory, run `cargo test --locked --offline` for the compiler tests. Run `python3 scripts/verify_showcase.py` with Icarus Verilog for RTL simulations, including independent sampling and 512 cycles on the two reset groups.

The area table is a separate laboratory measurement with Yosys 0.52 (fee39a328), its external ABC flow and Nangate Open Cell Library typical. Use any synthesis tool with the generated Verilog. To repeat this particular measurement supply your own executables, absolute Liberty path in `LIB` and matching Verilog cell model path in `CELLS`. Use simple paths without spaces in this shell example. The library SHA-256 was `8d540a4d4cf6d09d27c87ad067857a9c0c2eeb023ab7a56e058cd3113db4e9b1`.

```sh
cargo build --offline --locked
mkdir -p build/pairs
for src in showcase/*_*.cv; do
    m=$(basename "$src" .cv)
    ./target/debug/clockverilog "$src" -o "build/pairs/$m.v"
    yosys -p "read_verilog build/pairs/$m.v; synth -flatten -top $m -noabc; dfflibmap -liberty $LIB; abc -liberty $LIB; clean; stat -liberty $LIB; write_verilog -noattr build/pairs/$m.map" > "build/pairs/$m.log"
done
grep 'Chip area for module' build/pairs/*.log
iverilog -g2005 -s tb_pairs -o build/pairs/sim showcase/tb_pairs.v build/pairs/*.map "$CELLS"
vvp build/pairs/sim
```
