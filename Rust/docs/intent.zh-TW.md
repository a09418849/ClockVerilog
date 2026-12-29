# ClockVerilog 電路設計與審查方法

[English](intent.en.md) · **繁體中文** · [語法](language.zh-TW.md) · [命令列](../README.zh-TW.md)

## 先確認外部看得到的行為

請先列出時脈與取樣邊緣、哪一拍接受交易、輸出有效期間、停等時須保持的資料、停鐘期間的重置要求。接著確認延遲、吞吐量與無效週期的輸出是否屬於介面規格。兩個設計即使通過同一份測試，也可能在這些地方不同。

以 [APB 完整重置](../benchmarks/amba/apb.cv) 和 [APB 只重置控制狀態](../benchmarks/amba/apb_payload.cv) 為例。後者在 `cmd_ready && cmd_valid` 時擷取命令，在 `PENABLE && PREADY` 時擷取回應。FSM 管理交易順序，每個資料暫存器有唯一寫入來源，交易間保持原值。這能減少重置負載，但無效期間的輸出可能未初始化或保留上一筆資料。若必須抹除機密、對外腳位必須安全清零，就應保留原重置。編譯器不會自行刪除明示重置。

## 給作者與程式碼生成工具的設計原則

1. 先宣告時脈域，每條 wire 定義一次。用 `.q` 讀，用 `.d` 在同一個控制結構內更新，沒寫入就保持。兩個寫入埠若允許同拍寫不同位址，應逐字解碼並處理同址衝突，不能用全域優先順序丟掉另一筆。
2. 用一個行內 FSM 描述協定階段，共用擷取動作集中到同一入口。[橋接器](../benchmarks/amba/ahb_to_apb.cv) 以 `ERR` 表示第一拍錯誤，用 `second.q` 與 `IDLE` 重疊表示第二拍。若在 APB 還停等時接受新命令，就改變了 AHB 的握手規格。
3. 單次選擇用一層三元運算。優先順序用時序分支明示。平行運算用 [pip](../examples/pipeline.cv) 的括號劃分暫存位置，核對最長路徑的級數。有效旗標、標籤及周邊控制由設計者另行對齊。流水線暫存器每個邊緣都前進，沒有自動背壓。
4. 外部 Verilog 的介面宣告只檢查連線、位寬與宣告的時脈域。遇到時序或寫入權責不清的設計，先重新安排演算法。提出新語法前，先寫出可執行的最小反例。
5. 調整門檻前先記錄估算負載和使用位置。警告數量減少無法證明設計更安全。

## 如何理解扇出

以下兩欄分別測量兩份設計，資料寬度皆為 64 位元。第一份使用一般輸入，第二份改成在目的時脈取樣的 `en.sync(3)`。表中的數值代表該訊號直接驅動的元件輸入腳數。[原始結果](../benchmarks/logic.json)

| 表達式 | 一般輸入 en | 第三級 Q | 映射後的組合元件 |
|---|---:|---:|---|
| `en ? d : 64'd0` | 64 | 64 | 64 個 AND2 |
| `{64{en}} & d` | 64 | 64 | 64 個 AND2 |
| `en ? d : z` | 64 | 64 | 64 個 MUX2 |
| `en ? d : d` | 0 | 0 | 選擇邏輯被消除 |

前三種同步版本各保留三個 DFF。第一、二級各驅動下一級 D，最後一級 Q 驅動選擇邏輯。固定為零的分支能簡化成 AND。一般輸入埠的實際驅動器在模組外部。只看位寬，不能斷定元件型別、轉換時間、路徑延遲或是否違反時序。

### RTL 設計意圖與獨立取樣

先決定各使用端何時取樣、是否必須在同一拍得到相同結果。編譯器檢查時脈域並產生 RTL。元件映射、元件選擇、緩衝與驅動能力交由實作流程決定。`-f` 只調整警告門檻。

在 [sync_load.cv](../tutorial/sync_load.cv) 中，一個同步完成的訊號控制兩個 65 位元運算，第三級 Q 的估算負載為 130。兩處需要同拍一致時就應保留共用同步鏈。提高門檻、另取別名或加入不改變數值的運算都無法改善電路。

只有確定可獨立取樣時才使用[明示分群](language.zh-TW.md#distribution)。各群從同一個原始訊號開始，來源會多驅動各條鏈的第一級。各級負載依實際使用位置計算。請核對原生中繼資料中的 `syncs[].registers` 與 `rtl_loads`。合成後從第一級 D 追到末級 Q，核對實際負載與重新匯合路徑，再於目標流程確認時序、電容及佈線。

[guard.cv](../tutorial/guard.cv) 的 enable 控制 64 位元加法結果和 1 位元狀態。同步重置會更新狀態並保持資料，因此兩個條件的估算負載都達 65。以下從 Rust 目錄執行，第一行會成功並提出兩則 W_FANOUT 警告。

```sh
cargo run --locked --offline -- tutorial/guard.cv --check
cargo run --locked --offline -- tutorial/guard.cv --manifest guard.json -o guard.v
```

## 時序邊界

- `.sync(n)` 需要目的時脈取樣，太短的脈衝可能遺失。依需求選擇握手、計數器或 FIFO。將匯流排逐位同步無法保證資料一致。
- `.force` 略過同步。停鐘時只有非同步事件能立即重置。即使警告已合併，仍應逐一審查 `reset_connections` 的恢復與移除、建立與保持，以及重新啟動順序。
- `if_cdc`、`else if_cdc` 和 `else_cdc` 僅授權各自分支，內層條件重新判斷。記錄來源穩定時間、目的取樣點與重置順序。[FIFO](../examples/async_fifo.cv) 示範已暫存的格雷碼指標與資料擷取。位元偏斜與最大延遲須另外驗證，避免整體假路徑蓋過必要限制。
- SDC 是模板。填入實際週期與映射腳位後，核對查詢結果及未約束路徑。第一級的例外只涵蓋對應 D 腳。無關時脈之間無法靠填寫拍數保證正確，應依實際協定替換限制。直通時脈保留來源身分，不另建獨立時脈。

## 重現比較

AMBA 範例依使用者提供的 **amba-offline-rebuilt-linux-x86_64.tar.gz** 介面改寫，SHA-256 為 `698a26bbbeebace76849bcf38388b04afbd8b2e3d0c5439b95d5f2ec6415a648`。參考 RTL 和原始測試平台由外部提供。專案內含[手寫流水線](../benchmarks/pipeline.v)與測試平台。請在 Rust 目錄執行。

```sh
cargo build --release --locked --offline
./target/release/clockverilog benchmarks/amba/apb_payload.cv --check
./target/release/clockverilog benchmarks/amba/ahb_to_apb.cv -f 512 --check
python3 scripts/measure_logic.py --liberty "$LIB" --cells "$CELLS"
python3 scripts/measure_amba.py --examples "$EXAMPLES" --liberty "$LIB" --cells "$CELLS"
```

僅最後兩行需要 Python 3、Icarus 12、Yosys 0.52 與 ABC。LIB 和 CELLS 指向 Nangate45 typical 的 Liberty 及配套 Verilog 模型，EXAMPLES 指向原附件解壓後的 examples 目錄。結果寫入 build/logic、build/amba。兩側都使用展平、DFF 映射及相同的 ABC 元件庫。面積以 µm² 加總，最大扇出按網路計算直接相連的元件輸入腳，含重置，排除 CK。未做布局繞線與時序簽核。

[AMBA 量測結果](../benchmarks/amba.json) 涵蓋兩種 APB 重置策略。只重置控制的版本使用預設警告門檻，完整重置及其他寬資料路徑使用 `-f 512`。RTL 和映射後都核對 IJTAG 三次成功讀取，以及最後一次刻意用舊值比較時的實際新值。AHB 另測七種不支援的 burst 編碼都被本地拒絕。橋接器另測九筆交易、五次兩拍錯誤。AXI 範例鎖存設定及一筆待寫資料，重新填入時可能有空拍，未重寫從屬端，也未認證獨占或非對齊交易。驗證範圍限於指定交易。
