# Reviewing a ClockVerilog design in 0.7.0

**English** · [繁體中文](analysis.zh-TW.md) · [Language](language.en.md) · [Editor](lsp.en.md)

Start with the transfer event. Which clock samples the input, when may the producer replace it, and when must the receiver keep its current value? Put the answer in a register event, an enable or a handshake. The compiler checks visible structure. It leaves latency, storage capacity, reset strategy and acceptance conditions under the author's control.

Run from `Rust/`. The first three commands require only Rust, Cargo and a linker. The last command also needs Python 3.9+ and Icarus Verilog.

```sh
cargo build --locked --offline
cargo test --locked --offline --test intent_v7
./target/debug/clockverilog tutorial/pip_width.cv --check
python3 scripts/verify_intent.py
```

A warning permits output. An error stops emission. A previous successful output may still exist on disk. Require exit status zero before reading it. The parser recovers at recognizable boundaries, and lowering replays accepted statements after a rejected one. A missing module or damaged scope can limit later checks.

<a id="pipeline"></a>
## A cut can change the arithmetic

Take eight-bit unsigned `a` and `b`, nine-bit `c` and a nine-bit destination. With 255, 1 and 0 as inputs, the sum is 256. Eight bits can hold only 0 through 255. In `pip((a+b)+c,1)`, a register at the first parentheses could capture 0 before the final addition. Version 0.7 rejects that ambiguous cut with `PIP_WIDTH`. Decide whether to retain the carry or perform addition modulo 256.

[Compiled source](../tutorial/pip_width.cv)

```verilog
    wire [7:0] low = a + b;
    reference.d = (a + b) + c;
    wide.d = pip(({1'b0,a} + {1'b0,b}) + c, 1);
    wrapped.d = pip((low) + c, 1);
    if (take) held.d = pip(({1'b0,a} + {1'b0,b}) + c, 1);
```

| Edge | Reference | Wide and wrapped | Held |
|---|---|---|---|
| k | Captures the current sum | Internal registers sample the two operands of the final addition | Internal registers advance even if take is low |
| k + 1 | Captures the next sum | Outputs the result for input k | Captures the result for input k only if take is high at k + 1 |

The cut check includes automatically aligned bypass expressions. It considers destination width, neighboring operands and the operation. Comparisons size their operands together and yield one bit. Shift counts, concatenation elements and logical conditions have their own widths. A delayed narrow input may safely be zero-extended later. A narrow operation that already discarded bits needs explicit intent. This is a conservative check for unsigned expressions. It cannot prove the reachable numeric range. Use explicit widths even when a particular input sequence happens to fit.

`PIP_DEPTH` still checks the number of internal cuts. `W_PIP_ENABLE` calls attention to a guarded register write containing a pipeline. Holding the destination does not freeze earlier stages. Align valid, tags and framing separately. If every sample matters under backpressure, provide storage or an explicit staged enable protocol. No hold, reset or cut is inserted by this check.

## Follow a pointer across two clocks

In the [eight-word FIFO](../examples/async_fifo.cv), each domain owns a binary counter and a registered Gray representation. The low three bits select a slot. One more bit distinguishes two visits to the same address. A pointer advances on the accepted transaction. The local next pointer also computes flags on idle cycles, so removing the enable from the calculation changes behavior.

The receiving side samples individual Gray bits. To reproduce a failure, change only `wgray.q[0].sync(3)` to `wgray.q[0].sync(7)` in a scratch copy. A newly arrived upper bit can combine with an older low bit. The resulting pointer may claim another word exists after the final read. [The regression](../tests/intent_v7.rs) injects this defect on both sides, including the XOR mask in the full test.

| Diagnostic | Evidence and response |
|---|---|
| `CDC_VECTOR_STAGE` | Equality or inequality consumes a complete reconstructed source vector with different taps. Check each listed bit, group and destination edge. Match the taps and verify the protocol. |
| `W_CDC_VECTOR_STAGE` | A recognizable set of distinct bits mixes stages without a proven full comparison. Separate independent decisions or review the reconstruction. |
| `W_MULTIBIT_LANES` | Independent bit crossings still need an encoding, skew and reset review even when every tap matches. |
| `W_SYNC_GROUP_CDC` | Independent chains may disagree for a cycle. Consumers making one decision should read the same tap of the same chain. |
| `W_SYNC_TRANSPARENT` | An identity such as `(!en \|\| en) && rst.sync(3)` can obscure a tap. An unknown en can propagate X. The generated expression retains its four-state behavior. |
| `W_SYNC_IMPLICIT` | Bare `.sync` and `.sync()` select the current `-s` value. Before changing the minimum, write the intended count explicitly. |

The checker recognizes local wiring, concatenation, aliases and constant XOR masks. It follows the actual tap even when one chain also supplies a later stage. A single bit sampled twice for edge detection is a different pattern. Arbitrary encoding transformations and module boundaries can obscure provenance. A clean report cannot guarantee data coherency or metastability performance.

Only `.sync(n).group("east")` creates a named independent sampler. Neither an ordinary wire nor a register output can be grouped directly. Each distinct group emits a complete RTL chain. Review the mapped circuit for merged registers. One-element wrappers remain illegal aliases. Genuine packing such as `{8'b0,en.sync(3)}` is legal in a nine-bit expression.

## Choose storage and acceptance together

The [prefetch FIFO](../tutorial/prefetch_fifo.cv) accepts a byte on `offer && space` and delivers one on `valid.q && ready`. Filling a vacant head is a separate event. It can happen before the consumer asks for a word. A simultaneous delivery and refill preserves throughput.

[Compiled source](../tutorial/prefetch_fifo.cv)

```verilog
    if (flush.sync(3)) head.d = 8'd0;
    else if_cdc (fetch) head.d = slots.q[free.q[3:0]][7:0];
```

| Contract | Eight-word example | Prefetch example |
|---|---|---|
| Storage and outstanding capacity | Eight slots, eight pending transactions | Sixteen slots and one output register, up to seventeen pending |
| Address release | Accepted read | Copy into the head register |
| First visible word | After a successful read edge | After pointer visibility and a fetch edge |
| Stalls | Acknowledge each accepted request | Keep valid and head stable until delivery |
| Reset | Wait for both startup handshakes | Hold flush through sampling and pointer initialization in both domains. Quiesce both interfaces through release and synchronization |

For the prefetch test, both clocks run for 500 ns with flush asserted, followed by another 500 ns without offers or reads. These durations belong to the tested clock ratios. The example has no startup busy handshake. Flush cancels pending words and leaves old bytes in storage. If the system needs secure erasure, design and test an explicit clearing sequence. A full flag may remain asserted until the released pointer propagates back. Derive any early stop margin from upstream reaction time.

The storage read requires explicit permission and a stable written slot until capture. `if_cdc`, `else if_cdc` and `else_cdc` authorize only direct registered data reads in that arm. Nested arms establish their own permission. Guard expressions and addresses stay checked. The compiler combines local and foreign assignments in one arm when deciding `W_CDC_UNUSED`. Each actual crossing retains its own `W_CDC_DECLARED`. A constant marked guard triggers `W_CDC_CONSTANT` with its surrounding path. Put the permission on the true acceptance event where appropriate.

## Use a narrow address to express wraparound

The [bit window](../tutorial/bit_window.cv) stores eight bytes. A 32-bit result can start seven bits into a byte, so five bytes cover the worst case. A three-bit addition wraps from seven to zero. The remaining low three cursor bits select the bit alignment.

[Compiled source](../tutorial/bit_window.cv)

```verilog
    wire [2:0] b0 = cursor.q[5:3];
    wire [2:0] b1 = b0 + 3'd1;
    wire [2:0] b2 = b0 + 3'd2;
    wire [2:0] b3 = b0 + 3'd3;
    wire [2:0] b4 = b0 + 3'd4;
    wire [39:0] span = {
        bytes.q[b0][7:0], bytes.q[b1][7:0], bytes.q[b2][7:0],
        bytes.q[b3][7:0], bytes.q[b4][7:0]
    };
    wire [39:0] aligned = span << cursor.q[2:0];
    wire [31:0] window = aligned[39:8];
```

The producer marks the last accepted byte, then sends nothing until restart. Consume at most 32 bits and never more than the available valid bits. During the final partial window, only the high remaining bits carry data. The consumer must know the frame length. This exercise models the window operation used by a decoder. It does not implement a complete JPEG interface.

## Read structural warnings as review questions

- `-d` reports serial wire selections and separately reports a dynamic array read as `W_ARRAY_MUX_DEPTH`. A balanced 16-word read has four generated selection levels. A constant index directly selects a word.
- `-l` estimates dependent source operations, including register right-hand sides and segments separated by pipeline parentheses. `-i` reviews wide reductions and comparisons. `-f` estimates direct RTL loads. Never add parent and child estimates as distinct physical loads. Physical fanout, cell count, path delay and routing require the chosen implementation tools.
- `W_GUARDED_STEP` asks whether a conditional increment could be computed ahead of time. The conservative local pattern requires every visible use to remain under the same positive enable. Review idle-cycle flags before changing anything.
- `W_FSM_CAPTURE` looks for a transition on a single condition and a separately gated payload consumed by a state-dependent selection. Try pausing the additional enable before the transition. If the state must consume fresh data, drive both operations from the acceptance event. The check can miss other patterns and can flag intentional buffering.

Use `--source-comments` for RTL block origins. Input number, line and byte column are one-based. A block can list additional array read sites. Absolute paths are omitted. Long expressions wrap at whitespace without introducing a temporary wire or changing width.

<a id="sdc"></a>
## Regenerate the timing template

```sh
mkdir -p build
./target/debug/clockverilog examples/async_fifo.cv --top async_fifo --source-comments -o build/fifo.v --manifest build/fifo.json --sdc build/fifo.sdc
```

| Template field | Review before use |
|---|---|
| `CV_PERIOD_*` | Specify actual periods in the tool's time units. Verify derived clocks, forwarded clocks and I/O separately. |
| `CV_SYNC_*_FIRST_D` | Select the mapped first D pin of each scalar asynchronous chain. The template cuts only that pin. Later stages remain timed. Check independent groups resolve to distinct pins. |
| `CV_LANE_*_FIRST_D`, `CV_BUS_*_REVIEWED` | Identify the corresponding launch Q or input port. Bound maximum delay and bit skew according to the source transition interval. Indexed paths receive no automatic false path. |
| `CV_CDC_*_FROM`, `_TO`, `_REVIEWED` | Verify actual endpoints, source stability, acceptance window and reset order. The old setup/hold cycle pair has been removed. No multicycle path is inferred. |
| `CV_FORCE_*_REVIEWED` | Check setup and hold for a direct synchronous reset, or recovery, removal and release for an asynchronous pin. |

Blank fields stop the template. Set a review field to 1 only after reviewing the corresponding paths and supplying the required implementation constraints. This acknowledges human review. It cannot validate external timing commands. Check exception precedence, unconstrained paths and actual pin coverage in the target tool.

Read `sampled_resets` for recognized top-level reset guards and FSM resets. Read `reset_connections` for direct paths. The raw source of `rst.sync(3)` needs receiving clock edges even if its final tap drives an asynchronous reset pin. Only a direct `rst.force` paired with a matching asynchronous event can assert while stopped. Verify polarity, minimum pulse duration, release and both clocks after restart.

## Reproduction and scope

| Test | Observations required |
|---|---|
| [Arithmetic](../tests/pip_width.sv) | 65,536 input pairs, 32,640 differences between the two intended carry policies, 13,107 held cycles, zero mismatches against each policy |
| [Streaming FIFO](../tests/prefetch_fifo.sv) | Write/read periods 7/27, 27/7 and 7/11 ns, 512 bytes in order for each ratio, 17 outstanding while stalled, stable data and no excess read |
| [Bit queue](../tests/bit_window.sv) | 20,000 cycles, all 64 offsets and all 33 consume counts. The recorded run checked 7,843 valid windows including 66 partial windows. |

The [runner](../scripts/verify_intent.py) checks compilation, simulation status, timeout and completion records. The examples are original teaching designs inspired by [verilog-axis](https://github.com/alexforencich/verilog-axis) and [core_jpeg_decoder](https://github.com/ultraembedded/core_jpeg_decoder). They cover the contracts above. See [verification](verification.md) for independent regressions, mapping and timing limits.
