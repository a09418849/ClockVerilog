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
5. 先使用預設限制。記下超限來源、接收端與門檻，再決定是否調整。提高 `-f` 只允許觀察電路。警告較少、產生程式較短或沒有 CDC 標記，都無法證明電路更安全。

## 如何理解扇出

以下兩欄分別測量兩份設計，資料寬度皆為 64 位元。第一份使用一般輸入，第二份改成在目的時脈取樣的 `en.sync(3)`。表中的數值代表該訊號直接驅動的元件輸入腳數。[原始結果](../benchmarks/logic.json)

| 表達式 | 一般輸入 en | 第三級 Q | 映射後的組合元件 |
|---|---:|---:|---|
| `en ? d : 64'd0` | 64 | 64 | 64 個 AND2 |
| `{64{en}} & d` | 64 | 64 | 64 個 AND2 |
| `en ? d : z` | 64 | 64 | 64 個 MUX2 |
| `en ? d : d` | 0 | 0 | 選擇邏輯被消除 |

前三種同步版本各保留三個 DFF。第一、二級各驅動下一級 D，最後一級 Q 驅動選擇邏輯。固定為零的分支能簡化成 AND。一般輸入埠的實際驅動器在模組外部。只看位寬，不能斷定元件型別、轉換時間、路徑延遲或是否違反時序。

`-f 32` 是全專案預設的 RTL 預算，與製程無關。優先審查 `sync-Q`。同來源、同目的域的同步鏈共用，在要求的級數**之後**分支。直接複製同步器可能使接收端在不同拍看到變化。`.group("name")` 與 `-B` 不增加拍數。合成工具可能移除通用緩衝器，所以映射後要核對 Q 與每條分支的腳位、轉換時間、電容、佈線與解除重置時序，不能只看訊號名稱。

manifest 的 `rtl_loads` 包含有記錄的同步器級數和超過一個估算負載的來源。`branches` 記錄分支，向量分支取各位元最大值。重複、串接、切片和靜態別名會追溯到來源位元，已知子模組的輸入也會回推。任意運算的布林拆解、黑盒內部、跨階層最佳化及共用邏輯都可能影響實際結果。扇入與邏輯深度維持警告。

[guard.cv](../tutorial/guard.cv) 的 enable 控制 64 位元加法結果和 1 位元狀態。同步重置會更新狀態並保持資料，因此兩個條件的估算負載都達 65。以下從 Rust 目錄執行，第一行預期被拒絕。

```sh
cargo run --locked --offline -- tutorial/guard.cv --check
cargo run --locked --offline -- tutorial/guard.cv -B --manifest guard.json -o guard.v
```

拆分前先算完整位寬的加法，保留跨區進位。FSM 狀態只寫一次。可以拆分的同步重置在同一個時序程序最後更新，保持最高優先權。若重置未指定資料值，就以原本的 Q 保持資料。巢狀優先條件、陣列、部分寫入、CDC 與非同步重置可能無法自動拆分，剩餘超限應逐一處理。

## 時序邊界

- `.sync(n)` 需要目的時脈取樣，太短的脈衝可能遺失。依需求選擇握手、計數器或 FIFO。將匯流排逐位同步無法保證資料一致。
- `.force` 略過同步。停鐘時只有非同步事件能立即重置。即使警告已合併，仍應逐一審查 `reset_connections` 的恢復與移除、建立與保持，以及重新啟動順序。
- `if_cdc`、`else if_cdc` 和 `else_cdc` 僅授權各自分支，內層條件重新判斷。記錄來源穩定時間、目的取樣點與重置順序。[FIFO](../examples/async_fifo.cv) 示範已暫存的格雷碼指標與資料擷取。位元偏斜與最大延遲須另外驗證，避免整體假路徑蓋過必要限制。
- SDC 是模板。填入實際週期與映射腳位後，核對查詢結果及未約束路徑。第一級的例外只涵蓋對應 D 腳。無關時脈之間無法靠填寫拍數保證正確，應依實際協定替換限制。直通時脈保留來源身分，不另建獨立時脈。

## 重現比較

AMBA 範例依使用者提供的 **amba-offline-rebuilt-linux-x86_64.tar.gz** 介面改寫，SHA-256 為 `698a26bbbeebace76849bcf38388b04afbd8b2e3d0c5439b95d5f2ec6415a648`。參考 RTL 和原始測試平台由外部提供。專案內含[手寫流水線](../benchmarks/pipeline.v)與測試平台。請在 Rust 目錄執行。

```sh
cargo build --release --locked --offline
./target/release/clockverilog benchmarks/amba/apb_payload.cv -B --check
./target/release/clockverilog benchmarks/amba/ahb_to_apb.cv -f 512 --check
python3 scripts/measure_logic.py --liberty "$LIB" --cells "$CELLS"
python3 scripts/measure_amba.py --examples "$EXAMPLES" --liberty "$LIB" --cells "$CELLS"
```

僅最後兩行需要 Python 3、Icarus 12、Yosys 0.52 與 ABC。LIB 和 CELLS 指向 Nangate45 typical 的 Liberty 及配套 Verilog 模型，EXAMPLES 指向原附件解壓後的 examples 目錄。結果寫入 build/logic、build/amba。兩側都使用展平、DFF 映射及相同的 ABC 元件庫。面積以 µm² 加總，最大扇出按網路計算直接相連的元件輸入腳，含重置，排除 CK。未做布局繞線與時序簽核。

[AMBA 量測結果](../benchmarks/amba.json) 包含完整重置和兩種資料路徑版本。原始 Verilog 使用預設位寬。完整重置等寬資料版本採用 `-f 512` 量測，兩種資料路徑版本在預設限制使用 `-B`，只有指定元件的版本加入 `--buffer-cell BUF_X1`。RTL 和映射後都核對 IJTAG 三次成功讀取，以及最後一次刻意用舊值比較時的實際新值。AHB 另測七種不支援的 burst 編碼都被本地拒絕。橋接器另測九筆交易、五次兩拍錯誤。AXI 範例鎖存設定及一筆待寫資料，重新填入時可能有空拍，未重寫從屬端，也未認證獨占或非對齊交易。驗證範圍限於指定交易。
