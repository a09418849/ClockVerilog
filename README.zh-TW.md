# ClockVerilog

[English](README.md) · **繁體中文**

ClockVerilog 是實驗性的硬體描述語言。編譯器會跨模組檢查位寬、暫存器驅動來源和時脈域，並產生 Verilog-2001、SDC 約束模板與 Yosys 網表。

本版只維護 Rust 編譯器。使用 Rust 1.75 以上、Cargo 和系統連結器即可離線建置，沒有第三方 crate。產生 RTL、SDC 和舊版時脈域清單都不需要 Python 或 Yosys。

[命令列與 18 個範例](Rust/README.zh-TW.md) · [語法參考](Rust/docs/language.zh-TW.md) · [測試與限制](Rust/docs/verification.zh-TW.md)

## 0.2.0 語法變更

舊版原始碼需要調整。FSM 宣告後直接接 `begin`，用 `endfsm` 結束。陣列名稱後改以大括號標示字數。巢狀三元運算會報錯。詳見[遷移與新語法](Rust/README.zh-TW.md#v020)及[已模擬的範例](Rust/tutorial/controls.cv)。

## 從原始碼建置

```sh
cd Rust
cargo build --locked --offline --release
cargo test --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
```

## 產生單一 Yosys JSON

將 `yosys` 放在 PATH 中。以下指令在 `Rust/` 執行，會產生一份網表，並讀回檢查。

```sh
./target/release/clockverilog examples/quickstart.cv --emit json -o build/counter.json
yosys -p 'read_json build/counter.json; hierarchy -check -top counter; check -assert'
```

[範例網表](Rust/generated/quickstart.json) 使用標準的 `modules`，並在 `clockverilog` 保留時脈域、同步鏈、跨域宣告和實例對應。Yosys 重新輸出網表時會捨棄擴充欄位，請保留原檔。若需同時產生 RTL、SDC 和一份 JSON，請參閱[輸出選項](Rust/README.zh-TW.md)。

## 帶有致能輸入的計數器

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

計數器在 `clk` 上升緣取樣 `enable`，透過 `.q` 讀取暫存器目前的值，透過 `.d` 指定下一個值。兩個分支都未執行時，暫存器維持原值。編譯器會為 `rst.sync` 產生同步鏈。[查看產生的 Verilog](Rust/generated/quickstart.v)

## 使用既有的 Verilog 模組

在 `.cv` 檔中以 `extern module` 宣告腳位及時脈域。編譯器會輸出具名腳位的實例。模擬或合成時，將原有 Verilog 實作與生成的 RTL 一起交給工具。[完整範例與實測結果](verification/verilog-ip.zh-TW.md)

## 驗證與舊版相容性

Python 只用於測試。執行一般測試需 Python 3.9 以上、Icarus Verilog、Tcl 與 Yosys。以下指令從儲存庫根目錄執行。

```sh
python3 Rust/scripts/verify.py
python3 Rust/scripts/verify_contracts.py
python3 Rust/scripts/verify_controls.py
python3 Rust/scripts/verify_docs.py
python3 verification/verify_external_ip.py rust --yosys
```

如需重跑與原始 Python 編譯器的比對，請在包含原始提交的 Git 儲存庫執行以下指令。基準程式只會解壓到 Git 忽略的測試目錄。

```sh
mkdir -p build/reference
git archive 1cac60f1dccaf78372be2ca81e77e549bce61999 Python | tar -x -C build/reference
python3 verification/verify_against_python.py
python3 verification/verify_behavior.py --yosys
python3 verification/verify_external_ip.py both --yosys
```

測試程式會替 Rust 轉換舊版 FSM、陣列宣告及 I2C 除頻運算式。共比對 90 個編譯器案例，每版各執行 22 組 RTL 功能模擬。產生的 SDC 模板需填寫時脈週期及映射後的端點。實際設計仍需檢查跨域協定、衍生時脈和實體時序約束。
