# ClockVerilog

[English](README.md) · **繁體中文**

ClockVerilog 是實驗性的硬體描述語言，產生 Verilog-2001 前會檢查時脈域、暫存器驅動來源、位寬及估算負載。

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

## 五種設計選擇的合成實測

[前後程式碼、取捨與重現步驟](Rust/docs/optimization.zh-TW.md) · [可直接編譯的範例](Rust/showcase/)

| 電路 | 正反器數 | 映射後元件面積（µm²） | 面積變化 |
|---|---:|---:|---:|
| 故障記錄旗標 | 16 → 1 | 104.538 → 13.034 | -87.53% |
| 可重觸發的 16 拍脈衝 | 16 → 5 | 97.622 → 45.486 | -53.41% |
| 四路 8 位元累加器 | 32 → 32 | 393.946 → 302.442 | -23.23% |
| 四字暫存器檔 | 32 → 36 | 287.546 → 270.788 | -5.83% |
| 三位元組環形視窗 | 32 → 32 | 327.180 → 331.968 | +1.46% |

表中兩邊都是原創 ClockVerilog 設計。每個版本均在 RTL 與外部 Nangate45 典型條件映射後，通過 4,096 拍行為模型比對。面積差異反映此流程中的演算法選擇，編譯器無法保證自動縮小面積。環形視窗反而變大，因此在這個案例建議保留簡單的索引寫法。

## 0.3.1 的跨域分支範圍

只有 `if_cdc`、`else if_cdc` 和 `else_cdc` 可在各自的分支內明示跨域讀取暫存器。進入內層條件就重新判定。一般 `if`、`else if`、`else` 即使位於已標記的外層，仍會拒絕未同步的跨域資料。 [可編譯範例](Rust/tutorial/cdc_branches.cv) · [分支規則](Rust/docs/language.zh-TW.md#cdc-branches)

## 0.3.0 更新

- 一個來源或分支的 RTL 估算負載超過 32 時，預設停止編譯。扇入與深度僅警告。診斷列出檔案、行號及群組。請參閱[限制與升級注意事項](Rust/README.zh-TW.md#limits)。
- `rst.sync(3).group("gp12")` 在共用同步器後建立具名緩衝分支。`-B` 可拆分簡單控制條件。兩個子模組的實測中，合成器移除通用 `buf`，最大扇出仍為 128。自備緩衝元件後降到 16，面積增加 7.980 µm²。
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
