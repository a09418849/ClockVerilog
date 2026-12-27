# 實例化 Verilog module

[English](verilog-ip.md) · **繁體中文**

Rust 與 Python 版都從 ClockVerilog 的 module 定義及 `extern module` 宣告取得介面。宣告可以放在上層 `.cv` 內，或和上層一起傳入另一份 `.cv`。普通 Verilog 的 `.v` 實作由 Icarus、Yosys 等工具讀取。[Rust module 解析](../Rust/src/parser.rs#L120) · [Python module 解析](../Python/src/clockverilog.py#L338)

## 編譯器行為

1. 解析階層依賴，找到 instance 呼叫的 module。缺少對應的 ClockVerilog 定義或 `extern module` 時，兩版都回報 `INSTANCE_MODULE`。[Rust](../Rust/src/compiler.rs#L119) · [Python](../Python/src/clockverilog.py#L1227)
2. 依宣告檢查具名腳位是否齊全，以及方向、位寬和時脈域。實例中的 `.ip_clk(clk)` 會把介面的 `@(posedge ip_clk)` 映射成上層的 `@(posedge clk)`。資料輸出用 `.result(wire [7:0] ip_result)` 接收。若介面省略輸出時脈域，則可在實例用 `.result(wire [7:0] ip_result @(posedge clk))` 指定。[Rust](../Rust/src/compiler.rs#L828) · [Python](../Python/src/clockverilog.py#L1073)
3. 生成 Verilog 保留具名 instance。`extern` 只登記介面，實作由模擬或合成階段連結。Verilog 實作的真實接腳與時脈行為必須由下游工具和測試查驗。[Rust](../Rust/src/compiler.rs#L1015) · [Python](../Python/src/clockverilog.py#L1227)

時脈和重置輸出可在宣告中使用 `outclk` 和 `outrst`，再透過 `setclk` 和 `wirerst` 接收。[Rust 範例](../Rust/examples/external_ip.cv) · [Python 範例](../Python/examples/external_ip.cv)

## 實例

此處的 `ip_clk`、`operand` 和 `result` 分別對應原始 Verilog 的同名腳位。[介面](verilog-ip/byte_transform.cv) · [Verilog 實作](verilog-ip/byte_transform.v)

```verilog
extern module byte_transform(
    inclk ip_clk;
    input [7:0] operand @(posedge ip_clk);
    output [7:0] result @(posedge ip_clk);
);
```

從儲存庫根目錄擇一編譯。兩條命令將產物寫到不同的位置。

```sh
mkdir -p build

# Rust
cargo build --manifest-path Rust/Cargo.toml --release --locked --offline
Rust/target/release/clockverilog verification/verilog-ip/verilog_bridge.cv \
  verification/verilog-ip/byte_transform.cv -o build/rust-bridge.v

# Python
python3 Python/src/clockverilog.py verification/verilog-ip/verilog_bridge.cv \
  verification/verilog-ip/byte_transform.cv -o build/python-bridge.v
```

從 `build/` 選擇其中一份產物，再和既有 Verilog、測試平台一起 elaboration。以下用 Rust 的產物示範，Python 版使用 `build/python-bridge.v`。

```sh
iverilog -g2005 -s tb_verilog_bridge -o build/bridge.vvp \
  build/rust-bridge.v verification/verilog-ip/byte_transform.v \
  verification/verilog-ip/tb_verilog_bridge.v
vvp build/bridge.vvp
```

## 實測

| 測試 | Rust 和 Python 的結果 |
| --- | --- |
| 正確的 Verilog 實作 | 介面宣告來源時脈與在 instance 註明來源時脈兩種寫法，各通過 256 筆功能取樣。Yosys 也通過階層及結構檢查。 |
| 缺少 `extern module`，模組只存在於 `.v` | ClockVerilog 回報 `INSTANCE_MODULE`。直接把 `.v` 當 ClockVerilog 輸入也被拒絕。 |
| `.cv` 中的腳位名、方向、位寬或時脈域與宣告不符 | ClockVerilog 編譯失敗。實測涵蓋 `PIN_MISSING`、`PIN_UNKNOWN`、`PIN_DIRECTION`、`PIN_WIDTH` 和 `PIN_DOMAIN`。 |
| `extern` 與實例都省略輸出時脈域，輸出被用於驅動暫存器 | ClockVerilog 回報 `UNKNOWN_DOMAIN`。 |
| 介面宣告正確，漏傳 Verilog 實作或實作的輸出腳位改名 | 仍可產生 ClockVerilog 上層 RTL，Icarus elaboration 回報找不到 module 或具名腳位。 |
| 實作的輸出由 8 位改成 4 位 | Icarus 在 elaboration 警告並補位，功能測試抓到錯值。 |
| 實作改用下降緣，介面仍宣告上升緣 | Icarus elaboration 通過，功能測試抓到取樣週期錯誤。 |

重跑全部實驗需 Python 3、Icarus 和所選編譯器的工具鏈。可用 `rust`、`python` 或 `both` 選擇實作。加 `--yosys` 可重跑連結後的結構檢查。[本次結果](verilog-ip-results.json)

```sh
python3 verification/verify_external_ip.py both --yosys
```
