# ClockVerilog

[English](README.md) · **繁體中文**

ClockVerilog 是實驗性的硬體描述語言，產生 Verilog-2001 前會檢查時脈域、暫存器驅動來源、位寬及估算負載。

**0.7.0** 新增獨立的 Rust 語言伺服器。編譯器會攔下可能遺失高位元的管線切點，以及同一完整向量混用不同同步級再比對的情況。升級時請重新產生 SDC，逐位同步的指標與跨域資料需要單獨審查。

[新版檢查、FIFO 和位元視窗](Rust/docs/analysis.zh-TW.md) · [編輯器安裝與使用](Rust/docs/lsp.zh-TW.md) · [測試與限制](Rust/docs/verification.zh-TW.md)

## 先試編譯器

安裝 Rust 1.75 以上、Cargo 與系統連結器即可。編譯器只使用 Rust 標準函式庫。請從專案根目錄開始，切換目錄後的第一條指令會印出計數器的 Verilog。`--check` 成功時回傳 0，不寫入檔案。

```sh
cd Rust
cargo run --locked --offline -- --demo
cargo run --locked --offline -- examples/quickstart.cv --check
cargo run --locked --offline -- showcase/lanes_after.cv -o lanes.v
cargo test --locked --offline
```

這些指令不需要 Python、合成器或時序分析工具。可直接修改 [quickstart.cv](Rust/examples/quickstart.cv) 再檢查，並把產生的 RTL 交給自選的模擬器或合成器。

[命令列與範例](Rust/README.zh-TW.md) · [語法](Rust/docs/language.zh-TW.md) · [驗證範圍](Rust/docs/verification.zh-TW.md) · [既有 Verilog 模組](verification/verilog-ip.zh-TW.md)

## 哪一拍才算收到資料？

試著編譯[單筆請求範例](Rust/tutorial/request_slot.cv)。同一個上升緣，`req_valid && req_ready` 成立才接受請求。此時把資料和行尾旗標一起寫入 `response.d`。下一拍輸入可改變，接收端停等時仍從 `response.q` 讀到原來那一筆。

[九個容易誤判的情境](Rust/docs/intent.zh-TW.md#review) · [握手逐拍圖解](Rust/docs/language.zh-TW.md#acceptance) · [停鐘重置對照](Rust/docs/language.zh-TW.md#reset-choice) · [重跑 512 筆測試](Rust/docs/verification.zh-TW.md#timing-examples)

## 獨立同步鏈

只有明寫級數的 `.sync(n)` 能接 `.group("群名")`。各群從原始訊號開始獨立取樣，同一模組內，來源、位寬、目的時脈與邊緣、群名相同時會共用一條鏈。級數不同會取用不同級的輸出。[兩群範例](Rust/showcase/groups.cv) 產生六個同步暫存器，可直接查看[編譯出的 RTL](Rust/showcase/groups.v) 與 [SDC 模板](Rust/showcase/groups.sdc)。

**只有能接受不同拍看到變化的使用端才適合分群。** 必須同拍決策或解除重置時，請共用同一條鏈的同一級。編譯器會警告多條獨立跨域同步鏈的風險。合成器仍可能合併等價暫存器，請參閱[分群規則與升級說明](Rust/docs/language.zh-TW.md#distribution)。

`-f N` 預設為 32。每個來源的 RTL 估算負載超過 N 時，`W_FANOUT` 會列出位置與各處負載。只有同步器的扇出警告會標示群組並提示分群。改動門檻不改變 RTL 或時序約束。只有警告時照常輸出，`--check` 不寫檔。

編譯器會在可辨識的宣告、控制區塊、模組或檔案邊界繼續檢查。出錯時會回傳非零退出碼，保留既有檔案。單一條件區塊或 FSM 可能只列出第一個錯誤。缺少結束標記時，可能跳過部分內容。修正後請重新檢查完整設計。

## 編譯檢查與影像範例

單項串接無法替同步器另取別名。真正的[九位元串接](Rust/tutorial/packing.cv)可以編譯。動態陣列位址納入扇出檢查，互不重疊的常數字可分別驅動，並支援常數查表與具名實例參數。詳見[語言說明](Rust/docs/language.zh-TW.md)。

[雙通道 DisplayPort 實驗](Rust/displayport/README.zh-TW.md)在四個時脈下逐一核對兩幀 720p，共 1,843,200 個像素。上游比對涵蓋編解碼、擾碼及 SDP 同位元。完整鏈路互通、實體層及板卡仍待驗證。從 Rust 目錄執行以下指令即可檢查全部模組。

```sh
cargo run --locked --offline -- displayport/*.cv --check --top dp_demo
```

## 用 `pip()` 對齊不同長度的資料路徑

同一筆輸入要算兩個乘積再加上偏移量。下方兩行來自[完整範例](Rust/examples/pipeline.cv)，分別指定一級與兩級內部流水線。

```verilog
y1.d = pip((a*d) + (c*d) + offset, 1);
y2.d = pip(((a*d) + (c*d)) + offset, 2);
```

括號決定暫存位置，最後一個數字檢查最長內部路徑的級數。編譯器自動延遲 `offset`，目的暫存器另計。輸入在第 k 個上升緣取樣後，兩筆結果分別在 k+1 和 k+2 出現。級數與括號不符會報 `PIP_DEPTH`。`pip()` 限於同一時脈域。有效旗標、標籤和行尾要另行對齊，停等時內部各級仍會前進。

```sh
cargo run --locked --offline -- examples/pipeline.cv
```

## 與原始 Verilog 的實測比較

[手寫流水線](Rust/benchmarks/pipeline.v) 需要 7 個時序賦值，ClockVerilog 只需上方 2 個。兩者映射後各有 224 個 DFF，在 RTL 和映射後各通過 197 次輸出比對。AMBA 各列以同一套原始 Verilog 測試平台跑完指定交易，改寫時有調整功能的地方列在最後一欄。

| 電路 | 原始 Verilog 面積 µm² | ClockVerilog 面積 µm² | 變化 | 可驗證的差異 |
|---|---:|---:|---:|---|
| 流水線 | 8,128.428 | 8,107.414 | -0.26% | 自動對齊旁路運算元 |
| APB4 | 672.182 | 667.660 | -0.67% | 保留完整資料重置 |
| APB4／只重置控制 | 672.182 | 596.638 | -11.24% | 重置腳 93 → 2，最大扇出 93 → 57 |
| AHB-Lite | 1,503.698 | 1,486.408 | -1.15% | 只接受 SINGLE，拒絕其他命令 |
| AHB → APB | 766.080 | 770.336 | +0.56% | 單一命令擷取點，保留兩拍 ERROR |
| AXI4 | 815.024 | 1,456.350 | +78.69% | 鎖存設定，增加一格寫入緩衝，連續寫入有空拍 |

使用外部 Yosys 0.52、ABC 與 Nangate45 typical。數字是單次元件映射結果，包含設計取捨。APB 的資料只在有效交易取樣，不能用於要求重置時清除資料的場合。AXI4 額外的狀態與儲存空間有明顯成本。這些案例未做實體時序簽核或完整協定認證。

[設計意圖與驗證方式](Rust/docs/intent.zh-TW.md) · [AMBA 原始碼](Rust/benchmarks/amba/) · [語法與限制](Rust/docs/language.zh-TW.md)

## RTL 檢查

- [寬選擇器範例](Rust/tutorial/sync_load.cv) 有兩處 65 位元操作，共用的同步器 Q 端估算負載為 130。
- 同一重置來源的同類警告會合併，SDC 仍逐一要求確認。模組常數可決定輸入埠寬，`outclk PCLK = HCLK;` 可轉送同域輸入時脈。

## 跨域分支範圍

只有 `if_cdc`、`else if_cdc` 和 `else_cdc` 可在各自的分支內明示跨域讀取暫存器。進入內層條件就重新判定。一般 `if`、`else if`、`else` 即使位於已標記的外層，仍會拒絕未同步的跨域資料。 [可編譯範例](Rust/tutorial/cdc_branches.cv) · [分支規則](Rust/docs/language.zh-TW.md#cdc-branches)

## 輸出格式

- `--no-attributes` 可移除工具屬性，`--manifest` 產生原生中繼資料。SDC 模板仍需核對腳位。只有主動指定 `--json` 或 `--emit json` 匯出網表時會使用本機安裝的 Yosys。專案沒有附帶合成器、時序分析工具及元件庫。

## 暫存器的讀寫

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

透過 `.q` 讀出舊值，透過 `.d` 寫入新值。重置和致能共用同一條優先順序。分開用兩個獨立區塊驅動 `count` 會觸發 `MULTIDRIVER`。[檢視 Verilog](Rust/generated/quickstart.v)
