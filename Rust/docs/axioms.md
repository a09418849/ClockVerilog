# ClockVerilog design principles

**English** · [繁體中文](axioms.zh-TW.md)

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
13. **FSM state does not leak** — `state.cur` only within `state begin ... end`.
14. **Transition-first FSM** — `if (ready) -> NEXT;`
15. **Explicit illegal-state policy** — `default : IDLE;` or `default : 'x;`.
16. **Reviewable crossings** — `if_cdc (take) rd.d = bank.q[addr][7:0];`.
