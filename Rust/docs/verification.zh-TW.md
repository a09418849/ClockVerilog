# Rust 版驗證與限制

[English](verification.md) · **繁體中文**

## 0.7.0 驗證

從 `Rust/` 執行 `python3 scripts/verify_intent.py` 驗證位寬、停等、預取 FIFO 與跨位元組視窗。執行 `python3 scripts/verify_lsp.py` 以標準輸入輸出驗證編輯器協定。詳見[新版檢查](analysis.zh-TW.md)和[語言伺服器](lsp.zh-TW.md)。下方 0.2.0 的歷史報告及其已填值的時序檔僅供追溯。請依現行編譯器重新產生範本。

[設計意圖、同步器與原始 Verilog 對照](intent.zh-TW.md)

### 本版驗證結果

Rust 1.75.0 和穩定版 1.101.0 各通過 79 項測試。另在 Linux 的 Neovim 0.11.5 實測檔案辨識、語言伺服器連線、游標提示與未存檔前的位寬診斷。[新電路測試](analysis.zh-TW.md) 均有獨立的預期值。

| 範圍 | 結果 |
|---|---|
| [前端](../results/v0.7.0/parity.json) | 90 個案例，逐例確認新版警告與舊參考版的時序例外差異 |
| [行為](../results/v0.7.0/behavior.json)與[外部 Verilog](../results/v0.7.0/external-ip.json) | 每版各 22 組行為模擬和 20 項外部 IP 檢查 |
| [RTL 與選用 JSON](../results/v0.7.0/rtl.json) | 18 個設計完成讀回，重新執行 9 組行為模擬 |
| [命令列與時序範本](../results/v0.7.0/contracts.json) | 正確拒絕 105 個非法輸入，18 份範本合計逐一漏填 58 個欄位，皆會阻止執行 |
| [選用的映射測試](../results/v0.7.0/mapped.json) | 6 個映射設計，8 組零延遲與 24 組傳播延遲模擬。另測 4 筆 I2C 傳輸，OpenSTA 核對 7 個設計的腳位。 |

記錄只涵蓋這些測試電路和指定工具版本。專案未附合成器、時序分析程式或標準元件庫。

[分群測試](../tests/distribution.rs) 涵蓋完整同步鏈、同群重用、拒絕別名、分群重置及第一級時序例外。[SDC 測試](../scripts/verify_contracts.py) 拒絕漏填、多選和重複腳位，包含不同選取式對應到同一名稱的情況。[RTL 測試](../scripts/verify_showcase.py) 讓其中一群的第一級延後取樣並核對兩個使用端。另外在兩種重置策略下，各用 4,096 拍比對有無屬性的 FSM 加法器。

<a id="timing-examples"></a>
## 重跑時序範例

從 `Rust/` 目錄執行。前兩行只需要 Rust 工具鏈和連結器。後續模擬使用 Icarus Verilog。編譯器輸出 Verilog-2001，測試台使用 SystemVerilog 的 `$fatal`。

```sh
cargo run --locked --offline -- tutorial/request_slot.cv --check
cargo build --release --locked --offline
mkdir -p build/guide
./target/release/clockverilog tutorial/request_slot.cv -o build/guide/request_slot.v
iverilog -g2012 -s tb_request_slot -o build/guide/slot build/guide/request_slot.v tests/tb_request_slot.v
vvp build/guide/slot
./target/release/clockverilog examples/reset_modes.cv -o build/guide/reset_modes.v
iverilog -g2012 -s tb_reset_edges -o build/guide/edges build/guide/reset_modes.v tests/tb_reset_edges.v
vvp build/guide/edges
```

- [單筆緩衝器測試](../tests/tb_request_slot.v)將 256 個位元組分別搭配兩種行尾值，涵蓋連線不可用、握手後更換輸入、斷線，以及回應停等零到三拍。必須看到 `PASS request_slot accepted=512 retired=512`。
- [重置時序測試](../tests/tb_reset_edges.v)先送出完全沒有時脈邊緣的重置脈衝，再檢查 [reset_modes.cv](../examples/reset_modes.cv) 兩個上升緣暫存器的重置與解除拍數。必須看到 `PASS reset_edges stopped pulse, assertion and release`。直連路徑另見 [tb_controls.v](../tests/tb_controls.v)。
- 完整回歸中的 [verify_docs.py](../scripts/verify_docs.py) 會重新編譯這兩個設計，同時檢查程序結束碼與完成紀錄。腳本還會核對其他範例，請依[完整指令順序](#run-suite)準備檔案。

### 確認測試真的能抓到錯誤

另存一份 [request_slot.cv](../tutorial/request_slot.cv)，每次只改一處。重新編譯副本，再執行請求測試。以下三種修改在 0.6.0 都能編譯且沒有警告，模擬都能抓到錯誤。

| 修改方式 | 測試觀察到的結果 |
|---|---|
| 將 `link_up` 移出 `req_ready` 運算式，只在 EMPTY 的轉移條件中檢查。 | 連線不可用時，傳送端仍看到 ready 有效。 |
| 將整個 `response.d` 寫入動作從受理當拍移到 FULL → EMPTY 的轉移。 | 第一筆有效回應的資料仍為未知值。 |
| 將 `{req_last, req_data}` 改為 `{1'b0, req_data}`。 | 編號 0–255 都通過，編號 256 遺失第 8 位。 |

驗證新介面時，逐拍統計實際握手次數，在有效期間以四態比較核對每個必要欄位，並檢查停等時資料是否穩定。明訂重置是否取消未完成的交易。為等待設上限，未達預期筆數就結束也要報錯。測試若只用 `$finish` 結束，即使印出非零錯誤數，模擬程序仍可能回傳成功。

## 0.3.1 跨域分支驗證

[分支測試](../tests/cdc_branches.rs) 涵蓋巢狀標記與跨域資料的 256 種組合、混合條件鏈、重置分支、FSM 轉移、診斷與 SDC 條件。執行 `cargo test --offline --locked --test cdc_branches` 即可重跑。選用的 `python3 scripts/verify_showcase.py` 會對預設及 `--no-attributes` 兩種輸出各跑 [1,024 組輸入](../tutorial/tb_cdc_branches.v)，檢查穩定資料下的選擇與保持行為，沒有模擬亞穩態。

## 編譯器回歸驗證

固定的 Python 參考版缺少新版警告。比對器逐例列出透明遮罩、隱含級數、動態讀取及錯誤後仍保留的警告。額外警告、遺漏警告和錯誤代碼不符都會使比對失敗。另核對舊有時序例外已換成逐位及逐筆審查。

`cargo test --locked --offline` 只需 Rust 工具鏈，包含清空執行檔搜尋路徑後的內建範例、原生中繼資料與 SDC 測試。[原創電路對照](optimization.zh-TW.md) 另外記錄 RTL 和映射後的結果。下方 RTL 回歸指令需要 Python 3.9 以上、Icarus Verilog 及 Tcl。只有測試選用的網表匯出時，才需在 `verify.py`、`verify_controls.py`、`verify_docs.py` 加上 `--with-yosys`。

歷史相容性測試從 Git 取出固定的 Python 參考版，僅在舊版比對中使用 `-f 2048`。一般測試另行確認扇出超限時會警告且可正常輸出。比對涵蓋 90 個前端案例和每版 22 組模擬。請從保有 Git 歷史的專案根目錄執行。

```sh
mkdir -p build/reference
git archive 1cac60f1dccaf78372be2ca81e77e549bce61999 Python | tar -x -C build/reference
python3 verification/verify_against_python.py
python3 verification/verify_behavior.py
python3 verification/verify_external_ip.py both
```

## 截至 0.2.0 的歷史測量結果

| 項目 | 紀錄 |
| --- | --- |
| Rust 原生測試 | Rust 1.75.0 與 1.101.0 各通過 21 項原生測試。[摘要](../results/summary.json) |
| JSON 讀回 | 18 份網表經 Yosys 讀回並通過結構檢查，轉回 Verilog 後的 9 組模擬與原始 RTL 得分一致。 |
| 前端比對 | Python 基準有 62 組測試，共 72 次編譯呼叫。加上 18 個範例，兩版共比對 90 個案例，全數通過。[比對報告](../results/parity.json) |
| RTL 產生、展開與結構 | 18 個範例均通過。Yosys 在 `latch` 找到 1 個刻意宣告的鎖存器，`clock_gate` 有 2 個，其餘範例為 0 個。[結構報告](../results/rtl-structure.json) |
| 功能模擬 | 每版各有 9 組基準測試和 13 組補充測試，涵蓋全部範例與程式生成的測試電路。[功能報告](../results/behavior.json) |
| 命令列與 Tcl | 正確拒絕 105 個非法輸入。18 份空白 SDC 模板都會報錯，另逐一檢查了 57 個必填欄位。[測試紀錄](../results/contracts.json) |
| 單元映射 | 6 個設計通過 8 組零延遲及 24 組單元延遲模擬。另有 1 個 I2C 設計以三態緩衝器完成 4 筆零延遲傳輸。[映射報告](../results/mapped.json) |
| 映射後端點 | OpenSTA 載入 7 份已填寫的 SDC，核對 19 個第一級 D 腳位、64 個 FIFO 來源及 8 個接收端。另以 Yosys 網表檢查共 57 級同步器的連接。 |

[產生的檔案](../generated/) 來自 Rust 編譯器。跨版本測試比較診斷、警告、時序資料和模擬觀察值。比對時會統一部分符號角色名稱、自動產生的識別字和宣告順序。兩個實作對事件所屬狀態和部分二進位狀態常數的表示方式有差異。

### 0.2.0 的測試範圍

Python 基準保留原始輸入。測試程式只替 Rust 轉換舊 FSM、陣列宣告及 I2C 除頻器的巢狀選擇式。90 項比對涵蓋兩版共同功能。新版語法另由原生測試與下列兩個電路驗證。

- [controls.cv](../tutorial/controls.cv) 的原始 RTL 和 JSON 讀回結果都以 256 種輸入驗證歸約與位元延伸，並確認停鐘時的重置行為與四個字的整批清零。另逐一移除三個 SDC 審查欄位，確認 Tcl 會中止。
- [bank32.cv](../tutorial/bank32.cv) 宣告 32 個 32 位元字，使用 `rf.d[:][31:0]` 清零。檢查 32 筆寫入、扇出警告與 JSON 合成結果。[RTL](../tutorial/bank32.v) · [JSON](../tutorial/bank32.json) · [SDC](../tutorial/bank32.sdc)
- [文件檢查](../scripts/verify_docs.py) 會比對兩種語言的範例與實際原始碼，並檢查儲存庫內的 RTL 是否符合本次編譯結果。

### JSON 讀回與重置

使用 Yosys 0.52 讀入 18 個範例的 JSON，逐一執行 `synth` 與 `check -assert`，外部 IP 範例另載入測試實作。比較測試對 Rust RTL、歷史 Python RTL 與 JSON 網表各執行 22 組模擬。鎖存器測試讓致能先關閉 1 ns 再更改資料，避免兩個訊號在同一時間變化造成競態。

脈衝測試的重置經過三級同步。樣本 1 和 2 在原始 RTL 為 0，Yosys 處理後為 X。自樣本 3 起到 119，三者逐拍相符。直接用 Yosys 處理 Verilog 和經 JSON 讀回兩種方式的全部 120 筆樣本一致。比較報告在 `pulse_before_synchronized_reset` 記錄起始值。匯出使用 `proc -noopt`，保留測試中用來注入 X 的 FSM 狀態暫存器。合成後的內部名稱和未定值行為仍可能改變。

## 0.2.0 歷史建置與執行成本

在 Linux x86-64、2 顆 CPU 的運算配額、8 GiB 記憶體上限、Rust 1.101.0、Yosys 0.52 測量。Release 執行檔為 1,603,264 位元組。時間包括啟動行程，重複測試取中位數。峰值為 Linux `wait4` 記錄的單一行程最高常駐記憶體，未加總同時執行的行程。

| 工作 | 次數 | 經過時間 | 峰值 RSS |
| --- | ---: | ---: | ---: |
| 空白 target 目錄離線建置 Release | 1 | 13.50 秒 | 261 MiB |
| 無變更重跑建置 | 7 | 33.2 毫秒 | 16.4 MiB |
| 僅更新 main.rs 時間戳後重建 | 1 | 1.28 秒 | 149 MiB |
| 計數器轉 Verilog | 21 | 1.80 毫秒 | 1.9 MiB |
| 非同步 FIFO 轉 Verilog | 21 | 3.74 毫秒 | 2.2 MiB |
| 非同步 FIFO 轉 Yosys JSON | 15 | 67.42 毫秒 | 14.4 MiB |
| 舊版 Python 將非同步 FIFO 轉 Verilog | 11 | 277.96 毫秒 | 18.1 MiB |

乾淨建置使用約 23.01 CPU 秒。數值會隨硬體、工具鏈及設計規模變動。

<a id="run-suite"></a>
## 重跑測試

請在 Rust 版目錄執行。測試環境使用 Rust 與 Cargo 1.101.0、Python 3.12.14、Icarus Verilog 12.0、Yosys 0.52 和 Tcl 8.6.16。原生測試也使用 Rust 1.75.0 執行。

```sh
python3 scripts/verify.py
python3 scripts/verify_showcase.py
python3 scripts/verify_contracts.py
python3 scripts/verify_controls.py
python3 scripts/verify_docs.py
```

選用的單元映射及延遲測試另需 Yosys、ABC、OpenSTA、本機的 Nangate 相容模型和三份不同條件的 Liberty 單元庫。此次使用 OpenSTA 2.0.17，檔案雜湊記錄於映射報告。[單元庫版本](https://github.com/mflowgen/freepdk-45nm/tree/d3be42a72ca6eabff54a4f3be50c16613f69f1b6)

```sh
python3 scripts/verify_mapped.py \
  --model /path/to/stdcells.v \
  --liberty-typ /path/to/stdcells.lib \
  --liberty-min /path/to/stdcells-bc.lib \
  --liberty-max /path/to/stdcells-wc.lib
```

紀錄、向量和模擬結果位於 `build/`。映射與 SDC 測試使用第一個指令重新產生的 RTL、JSON 和 SDC。

## 功能與時序涵蓋範圍

- 非同步 FIFO 測試包括順向、反向及相位漂移的時脈配置，三次的寫入／讀取筆數分別為 121／108、128／121、143／132。測試涵蓋停鐘、重置、寫滿及讀空。
- APB 二進位與獨熱編碼各比對 2,195 筆觀察值，涵蓋 265 筆接受的請求、263 筆完成、2 筆因重置中斷及 243 個等待週期。APB 範例同時只處理一筆命令。
- 狀態機測試涵蓋優先順序、維持和取消。事件測試涵蓋邊緣、計數與脈衝寬度。另比對 100 筆管線輸入及 3,200 筆固定種子的組合邏輯輸入。
- OpenSTA 從 Q 訊號辨認 FIFO 來源暫存器，以其時脈腳位查詢資料路徑，核對 64 個來源及 8 個接收端。測試填入審查欄位以驗證路徑可達性，未設定固定的跨域多週期數。
- 快速、典型及慢速三種條件均量測反相器的延遲來確認 SDF 回註。模擬採理想時脈，僅涵蓋佈局前的單元傳播延遲。佈局後寄生參數、完整的建立及保持時間、衍生時脈、輸入輸出延遲和實體偏斜仍需額外檢查。

## 非同步 FIFO 的重置與實體限制

兩個時脈域各自取樣同步重置。重置有效期間應停止讀寫請求，並讓重置維持到兩個時脈都已恢復且充分取樣。初始化期間須遵守各端的忙碌旗標和握手訊號。重置會捨棄尚未讀出的資料，儲存單元仍可能保留舊值。

格雷碼指標的各位元分別同步。實作時仍需驗證位元間偏斜、資料穩定性、同步器擺放與平均故障間隔，並檢查跨時脈域及跨重置域的安全性。SDC 模板中的時脈週期、第一級同步器 D 腳位、跨域資料端點及審查欄位都需依映射後的設計填妥，並另外加入符合協定的限制。

## 已知限制

- 暫存器與陣列的每個固定字索引採單一驅動來源，同一時脈的不同邊緣視為不同時脈域。
- 運算式使用無號數和靜態位寬，參數可具名覆寫。目前未支援依位置覆寫、一般化產生迴圈及通用 RAM 推導。
- `if_cdc` 可標記並記錄跨域傳輸。協定的正確性和資料穩定性仍需另外驗證。
- I2C 範例涵蓋單一主控端、7 位元位址及單一位元組傳輸。重複起始、仲裁、匯流排復原與電氣規格驗證超出範例範圍。
- 時脈閘及鎖存器需要對應製程的單元映射和時序檢查。
