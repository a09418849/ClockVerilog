# ClockVerilog 語言伺服器

[English](lsp.en.md) · **繁體中文** · [編譯器檢查](analysis.zh-TW.md)

## 安裝兩個執行檔

請從 `Rust/` 目錄執行，準備 Rust 1.75 以上、Cargo 及系統連結器。編譯器和語言伺服器都只使用 Rust 標準函式庫。編輯器透過標準輸入和輸出連接伺服器，編輯時不需要常駐服務、合成器、Python 或網路。

```sh
cargo build --locked --offline --release --bins
export PATH="$PWD/target/release:$PATH"
clockverilog --version
clockverilog tutorial/pip_width.cv --check
```

上面的 PATH 只對當前殼層有效。請從這個殼層啟動編輯器，或把兩個執行檔放在編輯器可以找到的位置。Windows 產物是 `clockverilog.exe` 和 `clockverilog-lsp.exe`。只需要命令列編譯器時，將 `--bins` 換成 `--bin clockverilog`。原有的 `cargo run` 仍預設執行編譯器。

## Neovim 0.11 與 LazyVim

[完整設定檔](../editors/neovim.lua) 會註冊 `.cv`，設定內建 LSP 用戶端，並在開啟對應檔案時啟動伺服器。可先依上節設定 PATH，在 `Rust/` 直接試用。

```sh
nvim -u ./editors/neovim.lua tutorial/pip_width.cv
```

長期使用時可把設定放入 Neovim 的 `init.lua` 或從中載入檔案。LazyVim 可將設定放在 `lua/config/options.lua`，確保開啟電路前已載入。請避免其他外掛重複啟動同一個伺服器，並保持檔案類型偵測開啟。若另有其他用途的 `.cv` 檔，請調整副檔名對應方式。

1. 用 `:set filetype?` 確認類型為 `clockverilog`。用 `:checkhealth vim.lsp` 檢查用戶端。無法啟動時，先看 `:echo exepath('clockverilog-lsp')` 是否有找到程式。
2. 開啟 [pip_width.cv](../tutorial/pip_width.cv)，游標移到 `wide.d` 右側的 `pip`，按 `K` 查看內部級數。此例應為一級。因為 `held.d` 有條件寫入，還會看到 `W_PIP_ENABLE`。
3. 只把 wide 那一行的右側改成 `pip((a+b)+c,1)`，在存檔前確認出現 `PIP_WIDTH`。復原後錯誤應消失。執行 `:lua vim.diagnostic.open_float()` 可展開游標所在的診斷。
4. 在 [top.cv](../showcase/top.cv) 把游標移到模組名 `leaf`，用 `:lua vim.lsp.buf.definition()` 跳到 [leaf.cv](../showcase/leaf.cv) 的宣告。把游標放在輸入訊號上，執行 `:lua vim.lsp.buf.references()` 查看本地引用。

## 其他編輯器與選項

將檔案規則設為 `*.cv`，語言識別字設為 `clockverilog`，執行檔設為 `clockverilog-lsp`，參數為 `--stdio`，採全文同步。伺服器接收以 Content-Length 標示位元組數的 JSON-RPC 訊息。直接從終端機啟動時，程式會等待用戶端傳送協定訊息。

請讓編輯器和建置命令的數字選項一致，例如 `clockverilog-lsp --stdio -s 3 -f 32 -i 32 -d 3 -l 32`。在 Lua 的執行檔參數清單中，每個選項和值都應各佔一個字串。更動後請重新啟動用戶端。最低級數 `-s` 也會決定省略級數的同步器長度，兩端設定不一致可能看到不同的延遲。

| 功能 | 目前行為 |
|---|---|
| 診斷 | 命令列與伺服器共用 Rust 分析。回報包含文件版本、UTF-16 位置、相關位置與建議。先列錯誤，再列警告，估算負載放最後。 |
| 游標說明 | 分析成功時可顯示訊號角色、位寬、時脈域、取樣級、群名、管線切點、辨識出的重置條件與直接跨域的接收條件。程式還沒寫完時，資訊可能較少。 |
| 導覽 | 可跳往已載入檔案的模組定義，或查同模組內的訊號定義與使用位置。文件符號包含連接埠、宣告、狀態和實例。 |
| 補全 | 在暫存器後輸入句點，依辨識到的讀寫位置提示 d 或 q。只有 sync 明寫參數後才提示 group。未完成的語法可能影響判斷。程式不會自動插入跨域授權或新切點。 |
| 顏色分類 | 全文語意標記可區分宣告、讀取、寫入、方法與關鍵字。實際顏色由用戶端決定。 |

## 檔案搜尋與限制

每份開啟的文件都會作為分析起點。伺服器沿著實例尋找其他已開啟文件及同目錄 `.cv` 檔中名稱唯一的模組。相同檔案以未存檔內容優先。自動搜尋使用本機 Unix 形式的檔案 URI，最多掃描 1,024 個目錄項目，讀取上限為每個一般檔案 2,000,000 位元組。請維持模組名稱唯一，其他目錄的相依檔可先在編輯器開啟。子模組的錯誤可在父模組實例上顯示，並附上子檔位置。

首版會在開啟、變更、儲存與關閉時重建已開啟文件的分析結果，忽略過期版本。滑鼠提示和導覽會重用這些結果。外部程式更動磁碟檔案後須重新整理。目前沒有全專案索引、檔案監聽、持久快取、改名或格式化功能。請保留 `pip` 中具有時序意義的括號。完整專案仍應用實際檔案清單執行命令列編譯，LSP 不會寫出 RTL 或時序檔。

## 驗證編輯器整合

請在 `Rust/` 執行。第一個測試需要 Python 3，會建置 Rust 語言伺服器。第二個需要 Neovim 0.11 以上，會使用剛才建置的除錯版。兩者都會模擬未存檔編輯，原始檔保持不變。

```sh
python3 scripts/verify_lsp.py
PATH="$PWD/target/debug:$PATH" nvim --headless -u NONE -i NONE -n -l tests/neovim.lua
```

[協定測試](../scripts/verify_lsp.py) 涵蓋繁中和表情符號之後的 UTF-16 位置、CRLF、未存檔版本、相依模組查找和編輯器請求。[Neovim 測試](../tests/neovim.lua) 會在空白設定中明確開啟檔案類型偵測，確認用戶端連線、讀取管線級數，最後檢查即時位寬錯誤。
