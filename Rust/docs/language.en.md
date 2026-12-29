# ClockVerilog language reference — English

**English** · [繁體中文](language.zh-TW.md)

Version 0.6.0. Each code excerpt links to a compiled source file or its generated RTL. For full outputs
captured from the Rust compiler, see the [counter RTL](../generated/quickstart.v)
and the asynchronous FIFO [RTL](../generated/async_fifo.v), [Yosys JSON](../generated/async_fifo.json),
and [SDC template](../generated/async_fifo.sdc). Regenerate the
[complete set](../generated/) with `python3 scripts/verify.py --with-yosys`.

## Synchronizer visibility and elaboration in 0.5.0

- `{en.sync(3)}` and `{1{en.sync(3)}}` still expose only one synchronizer tap. Assigning these wrappers as aliases triggers `SYNC_ALIAS`. A real concatenation is legal. The [packing example](../tutorial/packing.cv) declares nine bits for `{8'b0,en.sync(3)}`. A scalar destination truncates the eight high bits and emits `W_TRUNCATE`. Simple one-bit identities with zero or one retain their source load and can emit `W_SYNC_TRANSPARENT`. The compiler preserves the original four-state operation.
- Use explicit wire and reg declarations. The language excludes enum and struct types. [Constant tables](../displayport/sdp.cv) use a localparam with an explicit packed width of 1 to 128 bits, a power-of-two depth from 2 to 1024 and an exact number of known, equally sized literals. The rightmost entry has index zero. Read with `coeff[index]`. The address carries the clock domain. The backend emits a combinational Verilog function with an unknown default. Each address counts as one lookup port. Check mapped fanout separately.
- [Named specialization](../displayport/video.cv) evaluates the override in the parent scope, recomputes the child constants and checks widths, domains and loads using the resulting ports. Repeated parameter sets share RTL. Unknown or duplicate overrides, recursive modules, run-time values and overrides of localparam or extern declarations fail. Any design that uses overrides should select its top by name. Generated specialization suffixes are internal.
- Dynamic bank reads count each address bit at its own mux level. Reading 16 eight-bit words gives 64, 32, 16 and 8 select loads from LSB to MSB. A dynamic write charges address comparisons and data distribution across the bank. The estimate recognizes identical aligned concatenation fields and reports one longest named mux path per module.

## Designing with 0.5.0

[Design intent, synchronizer loads and Verilog comparisons](intent.en.md)

Module-level `parameter` and `localparam` definitions are evaluated in dependency order before port widths. Cyclic or unknown expressions fail. Values are frozen as localparams in RTL. Named instance overrides are resolved before checking each specialization. Ordinary signals still require definition before use. See [guard.cv](../tutorial/guard.cv).

In the header, `outclk PCLK = HCLK;` forwards a local `inclk` only. Data, inversion and gating expressions are rejected. Reset forwarding uses `outrst PRESETn;` with `wirerst PRESETn = HRESETn;`. See the [bridge](../benchmarks/amba/ahb_to_apb.cv).

<a id="distribution"></a>
## Distribution and tool portability

See [limits and short options](../README.md#limits) and [measured trade-offs](optimization.en.md). All thresholds are compiler arguments. The illustrative defaults are independent of any cell library.

### Independent chains

[groups.cv](../showcase/groups.cv#L11-L12)

~~~verilog
if (en.sync(3).group("east")) x.d = d[0];
if (en.sync(3).group("west")) y.d = d[1];
~~~

- Only an explicit `.sync(n)` accepts one group immediately after it. Use a quoted identifier. The label `default` is reserved for an omitted group. Bare `.sync` and `.sync()` still use the project minimum without grouping. All existing source, width, domain and depth checks apply.
- In a module the source, receiving clock and edge, width and group identify a chain. Repeated uses share it. Different requested depths in the same group tap different stages of the longest chain. Different groups, including the default, sample the original source independently from stage one. See [all six registers](../showcase/groups.v). Grouping adds no cycles to the requested depth.
- A synchronizer remains visible at the consumer. Both `wire alias = en.sync(3).group("east");` and `x.d = en.sync(3).group("east");` trigger `SYNC_ALIAS`. Single-element wrappers cannot hide it. Use the tap directly in a condition, a real data expression or a checked input connection. See [two leaf instances](../showcase/top.cv).
- Remove groups from ordinary inputs, wires, register reads, slices and array words. For example, write `if (flag.q) x.d = d;`. Do not insert a delay merely to restore the old spelling. `rst.force` cannot take a group. A second group or a group after a slice also fails with `GROUP_SOURCE`.
- `W_SYNC_GROUP_CDC` identifies distinct chains sampling the same crossing into one destination in a module. A transition near an edge can reach them on different cycles. Combining their outputs can create an impossible state. Use one shared chain for coherent enable or reset release. A handshake is appropriate when each transfer must be acknowledged. A warning cannot find all reconvergence through hierarchy.
- The [SDC template](../showcase/groups.sdc) requests a separate mapped first-stage D selector for each actual crossing. Paths on the same clock (including opposite edges) and interstage paths remain timed. Check each selector and the complete mapped topology. Missing, empty, multiple or repeated first-stage pins fail the Tcl guards before exceptions are applied. For opaque collections, verify identity in your STA tool. A merged chain requires implementation review and a revised constraint set.
- The manifest records `syncs[].group` and `syncs[].registers` in stage order. Use this array instead of reconstructing names from the prefix. `rtl_loads` identifies individual Q drivers. The former buffer `branches` list is retired.
- Version 0.6 removes `-B`, `-b`, `--auto-buffer`, `--branch`, `--buffer-cell` and `--sdc-fanout`. The compiler emits behavioral RTL. Technology mapping, drive strength, routing, buffer insertion and physical fanout limits belong to the implementation flow. The compiler never duplicates a synchronizer to satisfy `-f`.

- The budget counts RTL sinks per named source or expression. A control guarding a vector update counts its written bits across both arms once per destination. A broadcast counts all bits, a dynamic store estimates one enable per word, and direct vector data connections count per source bit. Child input costs propagate across known instances. Black boxes, aliases, overlapping slices, generated decode logic, optimization and cell capacitance limit accuracy. Passing the check does not bound mapped fanout. Logic and mux depth are structural warnings on wire expressions, without path delays.

### Verilog attributes

Verilog-2001 attributes are optional tool hints. Crossing stages use `ASYNC_REG="TRUE"` and state registers use `fsm_encoding="none"`. Tools may ignore them. Use `--no-attributes` when needed and check the mapped design.

The grouped two-leaf example passed Icarus Verilog-2001 parsing and Yosys 0.52 synthesis for XC7 and iCE40 with and without attributes. These tests do not establish physical chain preservation or timing closure.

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
| `wire [16:0] sum = sel ? a + b : b;` | `wire [16:0] sum; assign sum = sel ? a + b : b;` |
| `wire eq = a == b;` | `wire eq; assign eq = a == b;` |

See [comb.cv](../examples/comb.cv). Scalar wires are one bit.
Use the explicit range for buses; no untyped implicit assignment. Unsigned
arithmetic uses normal Verilog expression sizing and zero extension;
the type checker estimates result widths from operands, warns on known
truncation, requires exact width for instance pins and array writes.
For a carry bit, widen the output explicitly. Slices and declarations
are static, descending, zero-based in declarations. Unsized decimal
literals lower to unsigned 32-bit literals.

[comb.cv](../examples/comb.cv#L11-L14)

~~~verilog
wire [16:0] sum = sel ? a + b : b;
wire [23:0] packed_data = {a, b};
wire [3:0] nibble = b[3:0];
wire eq = a == b;
~~~

[comb.v](../generated/comb.v#L12-L15)

~~~verilog
assign sum = (sel ? (a + b) : b);
assign packed_data = {a, b};
assign nibble = b[3:0];
assign eq = (a == b);
~~~

### Expressions and extension

Reductions `&`, `|`, `^`, `~&`, `~|`, `~^` and `^~` produce one bit. Operands must be legal right-hand values in compatible domains. The [tested example](../tutorial/controls.cv#L23-L25) replicates the high bit with `{{8{value[7]}}, value}`. Concatenate a sized zero constant to zero-extend. Replication needs a positive constant count and may produce up to 1024 bits. There are no `.sext` or `.zext` methods.

A `?:` expression cannot contain another selection in the condition or either branch, even inside parentheses. Independent selections can appear side by side. A chain of three or more selections through wires triggers `W_MUX_DEPTH`. Consider decoding mutually exclusive controls or expressing priority as clocked branches.

## 2. DFFs and decisions, not procedural always blocks

[quickstart.cv](../examples/quickstart.cv#L7-L11)

~~~verilog
reg [7:0] count @(posedge clk);
if (rst.sync)
    count.d = 8'd0;
else if (enable)
    count.d = count.q + 8'd1;
~~~

[quickstart.v](../generated/quickstart.v#L11-L19)

~~~verilog
always @(posedge clk) begin
    if (rst_sync_3) begin
        count <= 8'd0;
    end else begin
        if (enable) begin
            count <= (count + 8'd1);
        end
    end
end
~~~

There is no implied latch. A DFF holds when no branch writes it. The same
DFF may appear in different mutually exclusive branches of one ownership
root, but writing overlapping bits along one executable path, or in multiple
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

[sync.cv](../examples/sync.cv#L16-L18)

~~~verilog
a.d = data + remote.q.sync(3);
b.d = flag & remote.q.sync(4);
wire combined @(posedge clk_a) = remote.q.sync(3) & flag.sync(3);
~~~

The explicit destination annotation on `combined` is required if all domain-bearing sources are
sync expressions, with no unique destination. A DFF's D and FSM guards
already have a destination; no additional annotation is needed.

[sync.cv](../examples/sync.cv#L12-L18)

~~~verilog
reg remote @(posedge src_clk);
remote.d = level;
reg [7:0] a @(posedge clk_a);
reg b @(posedge clk_b);
a.d = data + remote.q.sync(3);
b.d = flag & remote.q.sync(4);
wire combined @(posedge clk_a) = remote.q.sync(3) & flag.sync(3);
~~~

[sync.v](../generated/sync.v#L24-L49)

~~~verilog
assign combined = (remote_q_sync_posedge_clk_a_3 & flag_sync_3);
always @(posedge src_clk) begin
    remote <= level;
end
always @(posedge clk_a) begin
    a <= (data + remote_q_sync_posedge_clk_a_3);
end
always @(posedge clk_b) begin
    b <= (flag & remote_q_sync_posedge_clk_b_4);
end
always @(posedge clk_a) begin
    flag_sync_1 <= flag;
    flag_sync_2 <= flag_sync_1;
    flag_sync_3 <= flag_sync_2;
end
always @(posedge clk_a) begin
    remote_q_sync_posedge_clk_a_1 <= remote;
    remote_q_sync_posedge_clk_a_2 <= remote_q_sync_posedge_clk_a_1;
    remote_q_sync_posedge_clk_a_3 <= remote_q_sync_posedge_clk_a_2;
end
always @(posedge clk_b) begin
    remote_q_sync_posedge_clk_b_1 <= remote;
    remote_q_sync_posedge_clk_b_2 <= remote_q_sync_posedge_clk_b_1;
    remote_q_sync_posedge_clk_b_3 <= remote_q_sync_posedge_clk_b_2;
    remote_q_sync_posedge_clk_b_4 <= remote_q_sync_posedge_clk_b_3;
end
~~~

`.sync` equals the project minimum (default 3, `--sync-min 2..64`).
Explicit CDC requests below that minimum fail. Same-domain delays use
the explicit count, with no CDC false path; ordinary CDC sync is single-bit.
Registered Gray pointer bits may be synchronized individually; the designer
must constrain bus skew, and must not mistake independent synchronized bits
for a safe generic multi-bit bus. Sync chains share prefixes by
(source expression, destination domain, group). Different counts tap distinct
stages. If destinations differ, the name contains the destination.

Forbidden: `wire hidden = remote.q.sync(3);`, `q.d = remote.q.sync(3);`,
`remote.q.sync(3).sync(2)`. The stage count must remain at the point where
the synchronized signal actually participates in logic. Pin inputs allow
inline `.sync` because a callee's data input is a consuming interface.

~~~text
error[SYNC_MIN]: 1 stages below project minimum 3
 --> build/bad-sync.cv:16:18
  |
16 |     a.d = data + remote.q.sync(1);
  |                  ^^^^^^^^^^^^^^^^
~~~

Changing the first `remote.q.sync(3)` in `sync.cv` to a single stage produces this diagnostic.

## 4. Resets

`inrst` and `wirerst` are independent asynchronous (dummy) domains, even
if an optional input annotation exists. They must be synchronized locally
for use as levels. `wirerst` declares and defines reset logic, or binds a
typed output pin. Its result remains asynchronous. The user chooses a
minimum reset synchronizer depth by project policy.

[reset_logic.cv](../examples/reset_logic.cv#L8-L13)

~~~verilog
wirerst rst = reset_a | reset_b;
reg [7:0] count @(posedge clk);
if (rst.sync(3))
    count.d = 8'd0;
else if (en)
    count.d = count.q + 8'd1;
~~~

[reset_logic.v](../generated/reset_logic.v#L13-L27)

~~~verilog
assign rst = (reset_a | reset_b);
always @(posedge clk) begin
    if (rst_sync_3) begin
        count <= 8'd0;
    end else begin
        if (en) begin
            count <= (count + 8'd1);
        end
    end
end
always @(posedge clk) begin
    rst_sync_1 <= rst;
    rst_sync_2 <= rst_sync_1;
    rst_sync_3 <= rst_sync_2;
end
~~~

A DFF with an explicit reset edge declares that it needs an asynchronous
reset pin. A matching top-level reset test, polarity and whole-register
constant assignment are mandatory; otherwise compilation fails rather
than silently changing cell type.

[reset_modes.cv](../examples/reset_modes.cv#L11-L24)

~~~verilog
reg synchronous @(posedge clk);
reg asynchronous @(posedge clk or posedge rst);
reg falling @(negedge clk or negedge rst_n);
if (rst.sync(3)) begin
    synchronous.d = 1'b0;
    asynchronous.d = 1'b0;
end else if (en) begin
    synchronous.d = 1'b1;
    asynchronous.d = 1'b1;
end
if (!rst_n.sync(3))
    falling.d = 1'b0;
else
    falling.d = din;
~~~

[reset_modes.v](../generated/reset_modes.v#L18-L52)

~~~verilog
always @(posedge clk or posedge rst_sync_3) begin
    if (rst_sync_3) begin
        asynchronous <= 1'b0;
    end else begin
        if (en) begin
            asynchronous <= 1'b1;
        end
    end
end
always @(posedge clk) begin
    if (rst_sync_3) begin
        synchronous <= 1'b0;
    end else begin
        if (en) begin
            synchronous <= 1'b1;
        end
    end
end
always @(negedge clk or negedge rst_n_sync_3) begin
    if (!rst_n_sync_3) begin
        falling <= 1'b0;
    end else begin
        falling <= din;
    end
end
always @(negedge clk) begin
    rst_n_sync_1 <= rst_n;
    rst_n_sync_2 <= rst_n_sync_1;
    rst_n_sync_3 <= rst_n_sync_2;
end
always @(posedge clk) begin
    rst_sync_1 <= rst;
    rst_sync_2 <= rst_sync_1;
    rst_sync_3 <= rst_sync_2;
end
~~~

With `.sync` the reset itself is sampled. It cannot assert while the
destination clock is stopped. Hold external reset until all involved clocks
have sampled it sufficiently; use the documented reset contract of each
block. Neither several DFFs nor a longer reset duration alone proves RDC
safety. A reset synchronized in one clock domain must not be reused as a
synchronized reset in a different clock domain.

### Direct resets

The [stopped-clock test](../tests/tb_controls.v) exercises [direct reset connections](../tutorial/controls.cv). Use `.force` only as a complete outer reset condition or in `statrst`. Use `!` for active low. The source must be a reset. A matching asynchronous edge allows assertion with the clock stopped. A clock-only event still waits for the sampling edge.

Matching endpoints of one reset clause share a `W_RESET_FORCE` warning. Each target appears in `clockverilog.reset_connections`. The [SDC template](../tutorial/controls.sdc) keeps setup and hold checks for synchronous paths and recovery and removal checks for asynchronous paths. Set each `CV_FORCE_*_REVIEWED` field to 1 only after verifying source timing, polarity and release. Acknowledgment creates no timing exception.

## 5. FSM: state transitions first

[onehot.cv](../examples/onehot.cv#L14-L41)

~~~verilog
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
~~~

Generated state and data updates share a control tree.
[onehot.v](../generated/onehot.v#L15-L61)

~~~verilog
localparam [3:0] __cv_state_4_ctrl_IDLE = 4'b0001;
localparam [3:0] __cv_state_4_ctrl_WAITING = 4'b0010;
localparam [3:0] __cv_state_4_ctrl_REPORT = 4'b0100;
localparam [3:0] __cv_state_4_ctrl_DRAIN = 4'b1000;
(* fsm_encoding = "none" *) reg [3:0] ctrl_cur;
(* ASYNC_REG = "TRUE" *) reg rst_sync_1;
(* ASYNC_REG = "TRUE" *) reg rst_sync_2;
(* ASYNC_REG = "TRUE" *) reg rst_sync_3;
assign ready = (((ctrl_cur == __cv_state_4_ctrl_IDLE)) && (!rst_sync_3));
assign busy = (((ctrl_cur == __cv_state_4_ctrl_WAITING)) && (!rst_sync_3));
assign valid = (((ctrl_cur == __cv_state_4_ctrl_REPORT)) && (!rst_sync_3));
always @(posedge clk) begin
    if (rst_sync_3) begin
        ctrl_cur <= __cv_state_4_ctrl_IDLE;
        result <= 8'd0;
    end else begin
        case (ctrl_cur)
            __cv_state_4_ctrl_IDLE: begin
                if (start) begin
                    ctrl_cur <= __cv_state_4_ctrl_WAITING;
                    result <= data;
                end
            end
            __cv_state_4_ctrl_WAITING: begin
                if (cancel) begin
                    ctrl_cur <= __cv_state_4_ctrl_DRAIN;
                end else begin
                    if (finish) begin
                        ctrl_cur <= __cv_state_4_ctrl_REPORT;
                        result <= (result + data);
                    end
                end
            end
            __cv_state_4_ctrl_REPORT: begin
                if (consume) begin
                    ctrl_cur <= __cv_state_4_ctrl_DRAIN;
                end
            end
            __cv_state_4_ctrl_DRAIN: begin
                ctrl_cur <= __cv_state_4_ctrl_IDLE;
            end
            default: begin
                ctrl_cur <= __cv_state_4_ctrl_IDLE;
            end
        endcase
    end
end
~~~

Define the FSM and its event in one block ending in `endfsm`. Each distinct sensitivity list gets one process. State transitions and associated data writes share the same branch, preserving priority and holds. State labels are private to their FSM and lower to qualified localparams. Direct `ctrl.cur`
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
- `default : 'x;` — don't care, emits an unknown value at the declared state width. This is not
  guaranteed recovery and synthesis may optimize illegal encodings away.
- `default begin if (healthy) -> IDLE; else -> RECOVER; end` — custom
  recovery logic. Missing branches hold state, so progress is not proven.

None of these creates a latch: state updates remain edge-triggered.

## 6. Temporal conditions

Only as a **whole if/else-if condition inside a named FSM case**:
[events.cv](../examples/events.cv#L17-L30)

~~~verilog
reg out_rise @(posedge clk);
fsm state_rise @(posedge clk) begin
    statrst rst.sync(3) -> RUN_rise begin
        out_rise.d = 1'b0;
    end
    case RUN_rise ('b0) begin
        if (src_rise.rise.pulse(3)) -> RUN_rise begin
            out_rise.d = 1'b1;
        end else -> RUN_rise begin
            out_rise.d = 1'b0;
        end
    end
    default : RUN_rise;
endfsm
~~~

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

The rising edge detector below produces a three-cycle pulse.
[events.v](../generated/events.v#L92-L94)

~~~verilog
assign src_rise_rise_pulse_3_hit = !(rst_sync_3) && (src_rise_rise_pulse_3_remaining == 2'd0) && !src_rise_rise_pulse_3_pending && (src_rise_rise_pulse_3_valid && (src_rise & ~src_rise_rise_pulse_3_prev));
assign src_rise_rise_pulse_3_fire = !(rst_sync_3) && (src_rise_rise_pulse_3_remaining == 2'd0) && !src_rise_rise_pulse_3_gap && (src_rise_rise_pulse_3_pending || src_rise_rise_pulse_3_hit);
assign src_rise_rise_pulse_3 = !(rst_sync_3) && ((src_rise_rise_pulse_3_remaining != 2'd0) || src_rise_rise_pulse_3_fire);
~~~

The full generator is emitted for every distinct operator, including
`src_repeat_cnt_3_pulse_3`. The generated names are readable and
deterministic; a collision with user declarations is an error.
See [events.cv](../examples/events.cv).

## 7. Explicit pipelines

[pipeline.cv](../examples/pipeline.cv#L10-L13)

~~~verilog
reg [31:0] y1 @(posedge clk);
reg [31:0] y2 @(posedge clk);
y1.d = pip((a*d) + (c*d) + offset, 1);
y2.d = pip(((a*d) + (c*d)) + offset, 2);
~~~

Each explicit operand group in the pip argument inserts a DFF cut.
The depth is the longest internal path; the declared argument must
match that number. Faster bypasses are delayed to align operands.
The final destination DFF is **not** included in the pip count.

[pipeline.v](../generated/pipeline.v#L19-L48)

~~~verilog
always @(posedge clk) begin
    pip_a_d_stage_1_0 <= (a * d);
end
always @(posedge clk) begin
    pip_c_d_stage_1_1 <= (c * d);
end
always @(posedge clk) begin
    pip_offset_stage_1_2 <= offset;
end
always @(posedge clk) begin
    y1 <= ((pip_a_d_stage_1_0 + pip_c_d_stage_1_1) + pip_offset_stage_1_2);
end
always @(posedge clk) begin
    pip_a_d_stage_1_3 <= (a * d);
end
always @(posedge clk) begin
    pip_c_d_stage_1_4 <= (c * d);
end
always @(posedge clk) begin
    pip_pip_a_d_stage_1_3_pip_c_d_stage_1_4_stage_2_5 <= (pip_a_d_stage_1_3 + pip_c_d_stage_1_4);
end
always @(posedge clk) begin
    pip_offset_stage_1_6 <= offset;
end
always @(posedge clk) begin
    pip_pip_offset_stage_1_6_stage_2_7 <= pip_offset_stage_1_6;
end
always @(posedge clk) begin
    y2 <= (pip_pip_a_d_stage_1_3_pip_c_d_stage_1_4_stage_2_5 + pip_pip_offset_stage_1_6_stage_2_7);
end
~~~

Generated
pip registers run continuously and have no implicit reset/enable.
Delay valid and other sideband signals consistently; the frontend
does not infer transaction validity. Cross-domain synchronization
inside a pip expression is rejected rather than guessed.

## 8. Latch and clock gate

[latch.cv](../examples/latch.cv#L7-L9)

~~~verilog
y.latch.d = sel ? data : y;
reg [7:0] a @(posedge clk);
a.d = y.latch.q;
~~~

[latch.v](../generated/latch.v#L8-L14)

~~~verilog
reg [7:0] y_latch_q;
always @* begin
    if (sel) y_latch_q = data;
end
always @(posedge clk) begin
    a <= y_latch_q;
end
~~~

An intentional latch is declared by this single shape. It is not a DFF
and is not a general storage or CDC primitive.

[clock_gate.cv](../examples/clock_gate.cv#L9-L12)

~~~verilog
reg a @(posedge clk.gt(enable));
reg b @(posedge clk.gt(remote_enable.sync));
a.d = !a.q;
b.d = !b.q;
~~~

[clock_gate.v](../generated/clock_gate.v#L10-L30)

~~~verilog
wire clk_gt_enable;
reg clk_gt_enable_enable_latched;
wire clk_gt_remote_enable_sync;
reg clk_gt_remote_enable_sync_enable_latched;
(* ASYNC_REG = "TRUE" *) reg remote_enable_sync_1;
(* ASYNC_REG = "TRUE" *) reg remote_enable_sync_2;
(* ASYNC_REG = "TRUE" *) reg remote_enable_sync_3;
assign clk_gt_enable = clk & clk_gt_enable_enable_latched;
assign clk_gt_remote_enable_sync = clk & clk_gt_remote_enable_sync_enable_latched;
always @* begin
    if (!clk) clk_gt_enable_enable_latched = enable;
end
always @* begin
    if (!clk) clk_gt_remote_enable_sync_enable_latched = remote_enable_sync_3;
end
always @(posedge clk_gt_enable) begin
    a <= (!a);
end
always @(posedge clk_gt_remote_enable_sync) begin
    b <= (!b);
end
~~~

Synchronize a remote gate enable using the **ungated** clock. This generic
glitch-avoidance latch/AND implementation is not a mapped ICG cell;
physical mapping, clock-gating checks, generated clocks, scan/test enable
and reset while gated are implementation responsibilities. `setclk` cannot
accept arbitrary data expressions.

## 9. Register arrays, concatenation, explicit data CDC

[async_fifo.cv](../examples/async_fifo.cv#L100-L105)

~~~verilog
reg [7:0] buffer {8} @(posedge wr_clk);
reg [7:0] rd_data @(posedge rd_clk);

if (wr_take) begin
    buffer.d[waddr][7:0] = din;
end
~~~

[async_fifo.v](../generated/async_fifo.v#L260-L279)

~~~verilog
reg [7:0] buffer_q_word_0;
reg [7:0] buffer_q_word_1;
reg [7:0] buffer_q_word_2;
reg [7:0] buffer_q_word_3;
reg [7:0] buffer_q_word_4;
reg [7:0] buffer_q_word_5;
reg [7:0] buffer_q_word_6;
reg [7:0] buffer_q_word_7;
always @(posedge wr_clk) begin
    if (wr_take) begin
        if (waddr == 3'd0) buffer_q_word_0[7:0] <= din;
        if (waddr == 3'd1) buffer_q_word_1[7:0] <= din;
        if (waddr == 3'd2) buffer_q_word_2[7:0] <= din;
        if (waddr == 3'd3) buffer_q_word_3[7:0] <= din;
        if (waddr == 3'd4) buffer_q_word_4[7:0] <= din;
        if (waddr == 3'd5) buffer_q_word_5[7:0] <= din;
        if (waddr == 3'd6) buffer_q_word_6[7:0] <= din;
        if (waddr == 3'd7) buffer_q_word_7[7:0] <= din;
    end
end
~~~

Requires complete word and bit selection for reads and writes. Arrays
are written as DFFs, not an invented memory keyword. This subset flattens
power-of-two depths to individual registers and a read mux; does not
promise block-RAM inference. Dynamic word addresses require exact width.

[async_fifo.cv](../examples/async_fifo.cv#L107-L110)

~~~verilog
if (rd_rst_busy)
    rd_data.d = 8'd0;
else if_cdc (rd_take) begin
    rd_data.d = buffer.q[raddr][7:0];
~~~

[async_fifo.v](../generated/async_fifo.v#L280-L288)

~~~verilog
always @(posedge rd_clk) begin
    if (rd_rst_busy) begin
        rd_data <= 8'd0;
    end else begin
        if (rd_take) begin
            rd_data <= (((raddr & 3'd4) != 3'd0) ? (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ? buffer_q_word_7[7:0] : buffer_q_word_6[7:0]) : (((raddr & 3'd1) != 3'd0) ? buffer_q_word_5[7:0] : buffer_q_word_4[7:0])) : (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ? buffer_q_word_3[7:0] : buffer_q_word_2[7:0]) : (((raddr & 3'd1) != 3'd0) ? buffer_q_word_1[7:0] : buffer_q_word_0[7:0])));
        end
    end
end
~~~

<a id="cdc-branches"></a>
### CDC branch scope in 0.3.1

Only `if_cdc`, `else if_cdc` and `else_cdc` permit a reviewed cross-domain register read in their own branch. Nested conditions start a new scope. Plain `if`, `else if` and `else` reject unsynchronized foreign data even inside a marked branch.

The condition must always be valid in the destination domain. `else_cdc` has no condition. Use `else if_cdc (condition)` for another conditional transfer. The same rule applies after reset conditions and inside FSM transition actions. A marked branch still requires an explicit registered `.q` source, a DFF destination and matching widths.

[cdc_branches.cv](../tutorial/cdc_branches.cv#L20-L28)

~~~verilog
if_cdc (take) begin
    a.d = held.q + 8'd1;
    if (clear) b.d = 8'd0;
    else b.d = local_data;
end else if (clear) begin
    a.d = 8'd0;
end else_cdc begin
    a.d = backup.q;
end
~~~

The first assignment to `a` may use `held.q`. Replacing `local_data` with `held.q` in the nested `else` gives `error[CDC]`. The last assignment to `a` is permitted under `!(take) && !(clear)`. A previous design relying on inherited permission must mark the actual transfer or synchronize the data using a suitable protocol.

The JSON array retains its `if_cdc` key. Each entry now includes `branch` (`if_cdc` or `else_cdc`) and the complete guard path. The SDC template labels the branch and requests mapped endpoints and cycles. These markers add no synchronizer and do not establish protocol safety, stability, ordering or MTBF. See the [FIFO example](../examples/async_fifo.cv).

### Broadcast writes and diagnostics

The word count `{N}` is one-dimensional and must be a power of two from 2 through 1024. Use `[:]` only for writes of a full word with an exact-width constant outside marked CDC branches. A broadcast to 256 or more bits triggers `W_ARRAY_FANOUT`. One control root may write disjoint words or bits. A dynamic address potentially overlaps every word. Independent roots may own disjoint constant word indices. Dynamic or broadcast writes reserve the entire array.

Replace `[:]` with `[*]` in [controls.cv](../tutorial/controls.cv) to reproduce this diagnostic. The compiler gives up to three suggestions per error in priority order.

~~~text
error[ARRAY_SELECTOR]: invalid index or bit selector
 --> build/bad-selector.cv:16:14
  |
16 |         rf.d[*][7:0] = 8'd0;
  |              ^
  = help: use [address][hi:lo] for one array element
  = help: use .d[:][hi:lo] for all elements on write
  = help: use [hi:lo] for a packed bit range
~~~

## 10. Inout and external IP

[i2c_master.cv](../examples/i2c_master.cv#L42-L43)

~~~verilog
scl.o = scl_low.q ? 1'b0 : 1'bz;
sda.o = sda_low.q ? 1'b0 : 1'bz;
~~~

[i2c_master.v](../generated/i2c_master.v#L61-L62)

~~~verilog
assign scl = (scl_low ? 1'b0 : 1'bz);
assign sda = (sda_low ? 1'b0 : 1'bz);
~~~

Use ordinary named-port syntax. Inputs are expressions; output pins
declare their receiving wire at the instance, never later.
[instance.cv](../examples/instance.cv#L18-L23)

~~~verilog
child u_alu (
    .clk(clkb),
    .a(data + flag.sync(3)),
    .b(16'd1),
    .result(wire [15:0] result)
);
~~~

[instance.v](../generated/instance.v#L20-L28)

~~~verilog
(* ASYNC_REG = "TRUE" *) reg flag_sync_1;
(* ASYNC_REG = "TRUE" *) reg flag_sync_2;
(* ASYNC_REG = "TRUE" *) reg flag_sync_3;
child u_alu (.clk(clkb), .a((data + flag_sync_3)), .b(16'd1), .result(result));
always @(posedge clkb) begin
    flag_sync_1 <= flag;
    flag_sync_2 <= flag_sync_1;
    flag_sync_3 <= flag_sync_2;
end
~~~

The compiler checks port width/direction and substitutes formal clocks
with actual clocks. A Verilog-only module must supply an explicit
`extern module` signature; its implementation is compiled separately.
Annotate an external output's receiving wire with its clock domain before
using it as a logic operand. Read an incoming pad value through `.i.sync`.

[external_ip.cv](../examples/external_ip.cv#L1-L27)

~~~verilog
// Only an interface contract: the Verilog implementation is supplied separately.
extern module clock_source(
    inclk source;
    inrst rst;
    outclk generated_clk;
    outrst reset_out;
    output status;
);

module external_ip(
    inclk clk;
    inrst rst;
    output ready.q;
);
    clock_source u_source (
        .source(clk),
        .rst(rst),
        .generated_clk(setclk slow),
        .reset_out(wirerst child_rst),
        .status(wire status @(posedge slow))
    );
    reg ready @(posedge slow);
    if (child_rst.sync(3))
        ready.d = 1'b0;
    else
        ready.d = status;
endmodule
~~~

The backend emits an ordinary instance and wires named `slow`,
`child_rst` and `status`. The signature does not emit another module.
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
static ranges, constant elaboration (including `$clog2`), specialized
`parameter` values emitted as localparams, one owner per DFF or array word, no
arbitrary procedural loop, no generate, no general RAM inference, no
signed or SystemVerilog type system. No arbitrary Verilog parser.
See [verification.md](verification.md).
