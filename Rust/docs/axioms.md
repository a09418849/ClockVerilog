# ClockVerilog design principles

**English** · [繁體中文](axioms.zh-TW.md)

## Review a design

Specify observable timing before choosing reset, latency and crossing policies. In `pip()`, parentheses place stage boundaries and the second argument checks the maximum internal depth. Bypass operands are aligned automatically. [Design intent, synchronizer loads and Verilog comparisons](intent.en.md)

These rules describe how ClockVerilog represents hardware and checks timing intent.

1. **Explicit hardware roles** — `inclk clk;` / `reg a @(posedge clk);`
2. **Definition before use** — `wire b = a.q;` requires prior declaration of `a`.
3. **Combinational declaration is definition** — `wire [7:0] y = a + b;`
4. **Single driver** — one owner per DFF, one definition per wire.
5. **DFF read/write separation** — `a.d = b & c;` followed by `wire x = a.q;`
6. **Conditional implicit hold** — `if (en) a.d = data;`
7. **Timing information must not be hidden** — `a.d = remote.q.sync(3) & en;`. Use the synchronization result directly in the expression.
8. **Automatic clock-domain inheritance** — `wire c = a.q & b;`
9. **Never guess conflicting domains** — `wire c @(posedge clk) = a.sync(3) & b.sync(3);`
10. **Explicit temporal stage count** — `pip(((a*b)+c)+d, 2)`
11. **Latch only by explicit request** — `y.latch.d = sel ? data : y;` (and the explicit clock-gate construct).
12. **Typed clocks, resets and pads** — `rst.sync`, `sda.i.sync`, `sda.o`.
13. **FSM state does not leak** — `state.cur` only within `fsm state @(posedge clk) begin ... endfsm`.
14. **Transition-first FSM** — `if (ready) -> NEXT;`
15. **Explicit illegal-state policy** — `default : IDLE;` or `default : 'x;`.
16. **Reviewable crossings** — `if_cdc (take) rd.d = bank.q[addr][7:0];`.
17. **Separate word count and bit range**. In [bank32.cv](../tutorial/bank32.cv), `{32}` counts words, `[31:0]` selects bits and `[:]` selects all words for a write.
18. **Select reset behavior explicitly**. Sampling with `.sync` needs clock edges. Direct `.force` requires timing review. Only a matching asynchronous event can assert reset while the clock is stopped.
19. **Keep ternary expressions flat**. Use clocked branches to express priority.
20. **Share transition guards**. State and data updates with the same event share a control branch. Distinct events use separate processes.
21. **Preserve operand rules**. Reductions, concatenation and replication require legal right-hand operands and compatible domains.
22. **Group only explicit synchronizers.** Each `.sync(n).group("name")` identifies a complete chain. When sharing a decision, read the same stage of one chain in the receiving domain. Ordinary data paths have no grouping or cell controls. [Rules](language.en.md#distribution)
23. **Capture the accepted transaction.** Use one acceptance condition for the handshake and the register write. Capture data and its sideband fields together. [Worked example](language.en.md#acceptance)
