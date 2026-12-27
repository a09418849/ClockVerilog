# ClockVerilog language reference — English

**English** · [繁體中文](language.zh-TW.md)

Version 0.1.0. The short snippets explain lowering rules. For full outputs
captured from the Rust compiler, see the [counter RTL](../generated/quickstart.v)
and the asynchronous FIFO [RTL](../generated/async_fifo.v), [CDC manifest](../generated/async_fifo.json),
and [SDC template](../generated/async_fifo.sdc). Regenerate the
[complete set](../generated/) with `python3 scripts/verify.py --compile-only`.

## 1. Modules, wire types and source order

A non-external module declares all ports in one header using semicolons.
Normal data inputs and pads declare a clock edge. Output names refer to
definitions that appear in the body; width and clock domain are inferred
from the definition. `output r.q;` exports a DFF's Q. Clock/reset ports
use `inclk/inrst/outclk/outrst`. Definitions are visible from their
declaration onward; no separate net declaration and assignment.

| ClockVerilog | Verilog-2001 meaning |
| --- | --- |
| `inclk clk;` | `input wire clk` |
| `inrst rst;` | `input wire rst` |
| `input [7:0] a @(posedge clk);` | `input wire [7:0] a` |
| `output sum;` | `output wire ... sum` |
| `output q.q;` | `output reg ... q` |
| `wire [15:0] sum = a + b;` | `wire [15:0] sum; assign sum = a + b;` |
| `wire eq = a == b;` | `wire eq; assign eq = a == b;` |

See [comb.cv](../examples/comb.cv). Scalar wires are one bit.
Use the explicit range for buses; no untyped implicit assignment. Unsigned
arithmetic uses normal Verilog expression sizing and zero extension;
the type checker estimates result widths from operands, warns on known
truncation, requires exact width for instance pins and array writes.
For a carry bit, widen the output explicitly. Slices and declarations
are static, descending, zero-based in declarations. Unsized decimal
literals lower to unsigned 32-bit literals.

```verilog
wire [23:0] packed_data = {a, b};
wire [3:0] nibble = b[3:0];
wire [16:0] sum = sel ? a + b : b;
```
```verilog
wire [23:0] packed_data;
wire [3:0] nibble;
wire [16:0] sum;
assign packed_data = {a,b};
assign nibble = b[3:0];
assign sum = sel ? (a+b) : b;
```

## 2. DFFs and decisions, not procedural always blocks

```verilog
reg [7:0] q @(posedge clk);
if (enable)
    q.d = data;
else if (clear)
    q.d = 8'd0;
```
```verilog
reg [7:0] q;
always @(posedge clk) begin
    if (enable) q <= data;
    else if (clear) q <= 8'd0;
end
```

There is no implied latch. A DFF holds when no branch writes it. The same
DFF may appear in different mutually exclusive branches of one ownership
root, but assigning it twice along any executable path, or in multiple
roots, is an error. Conditions and assignments are checked against each
destination register individually. A block can target two distinct clocks
only when its guard/data are legal in both domains.

Read a DFF through `q.q` and write through `q.d`. A Q read is a wire
value, not a procedural read of a software variable. Bare register names,
writing inputs, reading D, writing Q, assigning wires after declaration,
and reading a pad without synchronization are errors.

## 3. Clock domain and CDC

Types carry clock **identity and edge**. Constants are neutral. A wire
inherits its sole non-neutral domain automatically. Different edges of
one clock are deliberately treated as distinct domains in this subset.

```verilog
wire c = a.q & b;
wire joined @(posedge clk) = a.q.sync(3) & b.q.sync(3);
```

The second annotation is required if all domain-bearing sources are
sync expressions, with no unique destination. A DFF's D and FSM guards
already have a destination; no additional annotation is needed.

```verilog
reg q @(posedge clk);
q.d = local_en & remote.q.sync(3);
```
```verilog
(* ASYNC_REG = "TRUE" *) reg remote_q_sync_1;
(* ASYNC_REG = "TRUE" *) reg remote_q_sync_2;
(* ASYNC_REG = "TRUE" *) reg remote_q_sync_3;
always @(posedge clk) begin
    remote_q_sync_1 <= remote;
    remote_q_sync_2 <= remote_q_sync_1;
    remote_q_sync_3 <= remote_q_sync_2;
end
always @(posedge clk) q <= local_en & remote_q_sync_3;
```

`.sync` equals the project minimum (default 3, `--sync-min 2..64`).
Explicit CDC requests below that minimum fail. Same-domain delays use
the explicit count, with no CDC false path; ordinary CDC sync is single-bit.
Registered Gray pointer bits may be synchronized individually; the designer
must constrain bus skew, and must not mistake independent synchronized bits
for a safe generic multi-bit bus. Sync chains share prefixes by
(source expression, destination domain); different counts tap distinct
stages. If destinations differ, the name contains the destination.

Forbidden: `wire hidden = remote.q.sync(3);`, `q.d = remote.q.sync(3);`,
`remote.q.sync(3).sync(2)`. The stage count must remain at the point where
the synchronized signal actually participates in logic. Pin inputs allow
inline `.sync` because a callee's data input is a consuming interface.

```text
error[SYNC_MIN]: 1 stages below project minimum 3
 --> demo.cv:8:22
  |
8 |     q.d = en & remote.q.sync(1);
  |                ^^^^^^^^^^^^^^^^
```

Diagnostics include file, line, column, span and selected corrective help.

## 4. Resets

`inrst` and `wirerst` are independent asynchronous (dummy) domains, even
if an optional input annotation exists. They must be synchronized locally
for use as levels. `wirerst` declares and defines reset logic, or binds a
typed output pin. Its result remains asynchronous. The user chooses a
minimum reset synchronizer depth by project policy.

```verilog
wirerst combined_rst = rst_a | rst_b;
reg q @(posedge clk);
if (combined_rst.sync(3)) q.d = 1'b0;
else if (en) q.d = data;
```
```verilog
wire combined_rst = rst_a | rst_b;
// combined_rst_sync_1 ... combined_rst_sync_3: serial clocked DFFs
always @(posedge clk)
    if (combined_rst_sync_3) q <= 1'b0;
    else if (en) q <= data;
```

A DFF with an explicit reset edge declares that it needs an asynchronous
reset pin. A matching top-level reset test, polarity and whole-register
constant assignment are mandatory; otherwise compilation fails rather
than silently changing cell type.

```verilog
reg q @(posedge clk or negedge rst_n);
if (!rst_n.sync(3)) q.d = 1'b0;
else q.d = data;
```
```verilog
// rst_n_sync_3 is the output of a serial three-stage synchronizer.
always @(posedge clk or negedge rst_n_sync_3)
    if (!rst_n_sync_3) q <= 1'b0;
    else q <= data;
```

Important: this is **not raw asynchronous assertion with synchronized
release**; the reset itself is sampled. It cannot assert while the
destination clock is stopped. Hold external reset until all involved clocks
have sampled it sufficiently; use the documented reset contract of each
block. Neither several DFFs nor a longer reset duration alone proves RDC
safety. A reset synchronized in one clock domain must not be reused as a
synchronized reset in a different clock domain.

## 5. FSM: state transitions first

```verilog
fsm ctrl @(posedge clk);
reg valid @(posedge clk);
ctrl begin
    wire busy = ctrl.cur == RUN;
    statrst rst.sync(3) -> IDLE begin
        valid.d = 1'b0;
    end
    case IDLE ('b001) begin
        if (start) -> RUN;
    end
    case RUN ('b010) begin
        if (cancel) -> IDLE;
        else if (complete) -> DONE begin
            valid.d = 1'b1;
        end
    end
    case DONE ('b100) begin
        if (consume) -> IDLE begin
            valid.d = 1'b0;
        end
    end
    default : IDLE;
end
```

Representative lowering (abbreviated):
```verilog
localparam [2:0] IDLE=3'b001, RUN=3'b010, DONE=3'b100;
(* fsm_encoding = "none" *) reg [2:0] ctrl_cur;
assign busy = (ctrl_cur == RUN);
always @(posedge clk) begin
    if (rst_sync_3) ctrl_cur <= IDLE;
    else case (ctrl_cur)
      IDLE: if (start) ctrl_cur <= RUN;
      RUN: if (cancel) ctrl_cur <= IDLE;
           else if (complete) ctrl_cur <= DONE;
      DONE: if (consume) ctrl_cur <= IDLE;
      default: ctrl_cur <= IDLE;
    endcase
end
always @(posedge clk) begin
    if (rst_sync_3) valid <= 1'b0;
    else case (ctrl_cur)
      RUN: if (!cancel && complete) valid <= 1'b1;
      DONE: if (consume) valid <= 1'b0;
      default: begin end
    endcase
end
```

The actual compiler projects a conditional tree into a separate process
for each assigned DFF, preserving branch priority. State labels are
module-level localparams with globally unique names; direct `ctrl.cur`
access outside the block is forbidden. Derived Moore/Mealy output wires
may be defined inside the block and exposed via the module header.
Unmatched transitions hold state; unmatched assignments hold DFFs. State
codes must have identical explicit width and unique values (1..128 bits).
One-hot is just a choice of explicit state codes; the backend attribute
requests no automatic re-encoding, but tool behavior must be verified.

`statrst rst.sync(n) -> IDLE;` uses synchronous reset logic unless the
FSM event declares the matching asynchronous reset edge. State actions
must write registers in the FSM's domain. The top-level FSM section also
accepts wire definitions and independent DFF assignments.

Mandatory default choices:
- `default : IDLE;` — explicit recovery in invalid states.
- `default : 'x;` — don't care, emits `ctrl_cur <= 3'bx;`. This is not
  guaranteed recovery and synthesis may optimize illegal encodings away.
- `default begin if (healthy) -> IDLE; else -> RECOVER; end` — custom
  recovery logic. Missing branches hold state, so progress is not proven.

None of these creates a latch: state updates remain edge-triggered.

## 6. Temporal conditions

Only as a **whole if/else-if condition inside a named FSM case**:
```verilog
if (trigger.rise.pulse(3)) -> START;
else if (trigger.fall) -> WAIT;
else if (trigger.cnt(5)) -> RESET;
else if (trigger.cnt_rst(5).pulse(2)) -> DONE;
```

- `rise/fall`: detects a sampled transition.
- `cnt(N)`: N consecutive sampled high clocks, repeat while high.
- `cnt_rst(N)`: one event, then rearm on a sampled low.
- `.pulse(W)`: high for W destination cycles, default 1.
- A low during incomplete counting resets the count.
- During a pulse the operator does not extend or retrigger that pulse.
  After the pulse a low-cycle separator prevents contiguous pulses.
  Any edge/low-high occurring while busy may be missed by design.
- Operators run continuously across states; events can be missed while
  the FSM is in another state. Within one FSM, identical operations are
  shared, warning if used in multiple states. Duplicate conditions in
  one else-if chain are rejected. Operators require an explicit statrst.

Lowering sketch for a sampled edge (pulse width 1):
```verilog
reg trigger_prev, trigger_valid;
// Clocked history and valid flag reset by the FSM reset.
wire trigger_rise_hit = trigger_valid && trigger && !trigger_prev;
// The bounded pulse generator combines hit, remaining, gap, and pending.
```
The full generator is emitted for every distinct operator, including
`src_repeat_cnt_3_pulse_3`. The generated names are readable and
deterministic; a collision with user declarations is an error.
See [events.cv](../examples/events.cv).

## 7. Explicit pipelines

```verilog
y1.d = pip((a*d) + (c*d) + offset, 1);
y2.d = pip(((a*d) + (c*d)) + offset, 2);
```

Each explicit operand group in the pip argument inserts a DFF cut.
The depth is the longest internal path; the declared argument must
match that number. Faster bypasses are delayed to align operands.
The final destination DFF is **not** included in the pip count.

```verilog
// y1: multiplication stage, offset delayed in parallel
always @(posedge clk) begin
    ad_1 <= a*d; cd_1 <= c*d; off_1 <= offset;
    y1 <= ad_1 + cd_1 + off_1;
end
// y2: extra registered sum, offset delayed twice
always @(posedge clk) begin
    ad_1 <= a*d; cd_1 <= c*d; off_1 <= offset;
    sum_2 <= ad_1+cd_1; off_2 <= off_1;
    y2 <= sum_2+off_2;
end
```
These are equivalence sketches, not exact helper names. Generated
pip registers run continuously and have no implicit reset/enable.
Delay valid and other sideband signals consistently; the frontend
does not infer transaction validity. Cross-domain synchronization
inside a pip expression is rejected rather than guessed.

## 8. Latch and clock gate

```verilog
y.latch.d = sel ? data : y;
a.d = y.latch.q;
```
```verilog
reg [7:0] y_latch_q;
always @* if (sel) y_latch_q = data;
always @(posedge clk) a <= y_latch_q;
```
An intentional latch is declared by this single shape. It is not a DFF
and is not a general storage or CDC primitive.

```verilog
reg a @(posedge clk.gt(enable));
reg b @(posedge clk.gt(remote_enable.sync));
```
```verilog
reg clk_gt_enable_enable_latched;
always @* if (!clk) clk_gt_enable_enable_latched = enable;
wire clk_gt_enable;
assign clk_gt_enable = clk & clk_gt_enable_enable_latched;
```
Synchronize a remote gate enable using the **ungated** clock. This generic
glitch-avoidance latch/AND implementation is not a mapped ICG cell;
physical mapping, clock-gating checks, generated clocks, scan/test enable
and reset while gated are implementation responsibilities. `setclk` cannot
accept arbitrary data expressions.

## 9. Register arrays, concatenation, explicit data CDC

```verilog
reg [7:0] buffer [0:7] @(posedge wr_clk);
if (wr_take) buffer.d[waddr][7:0] = din;
else if (clear) buffer.d[waddr][7:0] = 8'd0;
```
```verilog
reg [7:0] buffer_q_word_0; // ... through word 7
always @(posedge wr_clk) begin
    if (wr_take) begin
        if (waddr == 3'd0) buffer_q_word_0 <= din;
        // ... other word selects
    end else if (clear) begin
        // ... selected word clear
    end
end
```
Requires complete word and bit selection for reads and writes. Arrays
are written as DFFs, not an invented memory keyword. This subset flattens
power-of-two depths to individual registers and a read mux; does not
promise block-RAM inference. Dynamic word addresses require exact width.

```verilog
if (rd_rst_busy) rd_data.d = 8'd0;
else if_cdc (rd_take)
    rd_data.d = buffer.q[raddr][7:0];
```
```verilog
always @(posedge rd_clk) begin
    if (rd_rst_busy) rd_data <= 8'd0;
    else if (rd_take)
        rd_data <= (raddr == 3'd0 ? buffer_q_word_0 : /* ... */ 8'd0);
end
```
`if_cdc` checks the ordinary guard, destination domain and explicit
registered source, and records the marked crossing. It does **not**
prove data stability, ordering, Gray-code behavior, handshakes or MTBF.
Only the marked true branch may cross; other conditions and branches
continue to be checked normally. For the full hierarchy see
[async_fifo.cv](../examples/async_fifo.cv).

## 10. Inout and external IP

```verilog
inout sda @(posedge clk);
sda.o = drive_low.q ? 1'b0 : 1'bz;
wire idle = local_en & sda.i.sync;
```
```verilog
inout wire sda;
assign sda = drive_low ? 1'b0 : 1'bz;
// sda is the asynchronous input of a synchronizer in clk.
assign idle = local_en & sda_i_sync_3;
```

Use ordinary named-port syntax. Inputs are expressions; output pins
declare their receiving wire at the instance, never later.
```verilog
alu u_alu (
    .clk(clk_b),
    .a(data + remote.q.sync(3)),
    .b(16'd1),
    .result(wire [15:0] result)
);
```
```verilog
wire [15:0] result;
alu u_alu(.clk(clk_b), .a(data + remote_q_sync_3),
          .b(16'd1), .result(result));
```

The compiler checks port width/direction and substitutes formal clocks
with actual clocks. A Verilog-only module must supply an explicit
`extern module` signature; its implementation is compiled separately.
Annotate an external output's receiving wire with its clock domain before
using it as a logic operand. Read an incoming pad value through `.i.sync`.

```verilog
extern module ip(
    inclk src;
    inrst rst;
    outclk out_clk;
    outrst out_rst;
    output status;
);
ip u_ip(
    .src(clk), .rst(rst),
    .out_clk(setclk derived),
    .out_rst(wirerst reset),
    .status(wire status @(posedge derived))
);
```

The backend emits an ordinary instance and wires named `derived`,
`reset` and `status`. The signature does not emit another module.
`setclk` is legal only as the receiver of a clock output pin.

## 11. Timing and development boundaries

`--manifest` exports symbol roles, widths and domains, synchronizer chains,
hierarchical pin mappings, declared CDC endpoint candidates and guards,
events and clock gates. Pin mappings record the formal, mapped and actual
domains. Endpoint candidates identify logical RTL bits.

`--sdc` exports a fail-closed Tcl template. Clock periods, mapped first
stage D selectors and marked CDC setup/hold multicycle endpoints/values
must be filled before STA. False paths target only the first synchronizer
stage, never the subsequent stages. Do not apply an asynchronous
clock-wide multicycle exception automatically; validate the protocol,
direction, pulse/reset coverage and actual timing model. Generated
clocks, Gray skew, I/O delays and technology-specific constraints need
manual completion. Static metadata does not prove CDC safety.

Supported subset: no implicit net creation; unsigned expressions,
static ranges, constant elaboration (including `$clog2`), default-fixed
`parameter` values emitted as localparams, one owner per DFF or array, no
arbitrary procedural loop, no generate, no general RAM inference, no
signed or SystemVerilog type system. No arbitrary Verilog parser.
See [verification.md](verification.md).
