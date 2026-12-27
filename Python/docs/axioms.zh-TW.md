# ClockVerilog 設計原則

[English](axioms.md) · **繁體中文**

這些規則說明如何用 ClockVerilog 描述硬體，並在編譯時檢查時序意圖。

1. **明確區分硬體角色**。時脈用 `inclk clk;` 宣告，暫存器則用 `reg a @(posedge clk);`。
2. **先定義後使用**。寫下 `wire b = a.q;` 前要先宣告 `a`。
3. **宣告組合邏輯時一併定義**，例如 `wire [7:0] y = a + b;`。
4. **單一驅動來源**。每個正反器只能有一個擁有者，每條線路只定義一次。
5. **讀寫分離**。寫入 `a.d = b & c;`，讀取 `wire x = a.q;`。
6. **未更新時維持原值**。在 `if (en) a.d = data;` 中，`en` 為零時暫存器維持原值。
7. **在使用位置寫明同步操作**，例如 `a.d = remote.q.sync(3) & en;`。
8. **自動繼承時脈域**。編譯器從 `wire c = a.q & b;` 的運算元推導時脈域。
9. **明確處理時脈域衝突**。多個同步訊號可指定接收端，例如 `wire c @(posedge clk) = a.sync(3) & b.sync(3);`。
10. **明確表示時序級數**。`pip(((a*b)+c)+d, 2)` 指定兩個內部管線切點。
11. **明確要求鎖存器**，例如 `y.latch.d = sel ? data : y;`。時脈閘結構也會使用鎖存器。
12. **時脈、重置和雙向腳位分別檢查**，相關操作有 `rst.sync`、`sda.i.sync` 和 `sda.o`。
13. **狀態只在狀態機內可見**。`state.cur` 限用於 `state begin ... end`。
14. **優先表達狀態轉移**，例如 `if (ready) -> NEXT;`。
15. **明確指定非法狀態的處理方式**，例如 `default : IDLE;` 或 `default : 'x;`。
16. **保留跨域傳輸的審查資訊**，例如 `if_cdc (take) rd.d = bank.q[addr][7:0];`。
