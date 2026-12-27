# ClockVerilog

[English](README.md) · **繁體中文**

ClockVerilog 是一套實驗性的硬體描述語言，可檢查時脈域並產生 Verilog-2001。編譯器會跨模組追蹤訊號位寬、暫存器的驅動來源及時脈邊緣，也能輸出跨時脈域的 JSON 清單與 SDC 約束模板。

## 選擇編譯器

兩個目錄各有完整的編譯器、18 個範例、產生的檔案、測試和文件。可單獨取出任一目錄使用。

| 版本 | 執行需求 | 語法文件 |
| --- | --- | --- |
| [Rust](Rust/README.zh-TW.md) | Rust 1.75 以上與 Cargo，僅使用標準函式庫 | [語法參考](Rust/docs/language.zh-TW.md) |
| [Python](Python/README.zh-TW.md) | Python 3.9 以上，僅使用標準函式庫 | [語法參考](Python/docs/language.zh-TW.md) |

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

## 編譯範例

從儲存庫根目錄擇一執行。兩版都會把 `build/counter.v` 寫入各自的目錄。

### Rust

```sh
cd Rust
cargo build --release --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
```

### Python

```sh
cd Python
mkdir -p build
python3 src/clockverilog.py examples/quickstart.cv -o build/counter.v
```

## 使用既有的 Verilog 模組

在 `.cv` 檔中以 `extern module` 宣告腳位及時脈域。編譯器會輸出具名腳位的實例。模擬或合成時，將原有 Verilog 實作與生成的 RTL 一起交給工具。[完整範例與實測結果](verification/verilog-ip.zh-TW.md)

## 驗證

[Rust 測試](Rust/docs/verification.zh-TW.md)與 [Python 測試](Python/docs/verification.zh-TW.md) 可獨立執行。如需比較兩版，請先備妥兩套工具鏈、Icarus Verilog 與 Yosys，再從儲存庫根目錄執行以下指令。

```sh
python3 verification/verify_against_python.py
python3 verification/verify_behavior.py
python3 verification/verify_external_ip.py both --yosys
```

0.1.0 版已比對 90 個編譯器案例，每版各執行 22 組 RTL 功能模擬。產生的 SDC 模板需填寫時脈週期及映射後的端點。實際設計仍需檢查跨域協定、衍生時脈和實體時序約束。
