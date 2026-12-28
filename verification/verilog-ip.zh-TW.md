# 實例化 Verilog module

[English](verilog-ip.md) · **繁體中文**

Rust 編譯器從 ClockVerilog 的 module 定義及 `extern module` 宣告取得介面。宣告可以放在上層 `.cv` 內，或和上層一起傳入另一份 `.cv`。普通 Verilog 的 `.v` 實作由 Icarus、Yosys 等工具讀取。[Rust module 解析](../Rust/src/parser.rs#L807)

## 編譯器行為

1. 解析階層依賴，找到 instance 呼叫的 module。缺少對應的 ClockVerilog 定義或 `extern module` 時，編譯器會回報 `INSTANCE_MODULE`。[Rust](../Rust/src/compiler.rs#L229)
2. 依宣告檢查具名腳位是否齊全，以及方向、位寬和時脈域。實例中的 `.ip_clk(clk)` 會把介面的 `@(posedge ip_clk)` 映射成上層的 `@(posedge clk)`。資料輸出用 `.result(wire [7:0] ip_result)` 接收。若介面省略輸出時脈域，則可在實例用 `.result(wire [7:0] ip_result @(posedge clk))` 指定。[Rust](../Rust/src/compiler.rs#L3073)
3. 生成 Verilog 保留具名 instance。`extern` 只登記介面，實作由模擬或合成階段連結。Verilog 實作的真實接腳與時脈行為必須由下游工具和測試查驗。[Rust](../Rust/src/compiler.rs#L3382)

時脈和重置輸出可在宣告中使用 `outclk` 和 `outrst`，再透過 `setclk` 和 `wirerst` 接收。[Rust 範例](../Rust/examples/external_ip.cv)

## 實例

此處的 `ip_clk`、`operand` 和 `result` 分別對應原始 Verilog 的同名腳位。[介面](verilog-ip/byte_transform.cv) · [Verilog 實作](verilog-ip/byte_transform.v)

```verilog
extern module byte_transform(
    inclk ip_clk;
    input [7:0] operand @(posedge ip_clk);
    output [7:0] result @(posedge ip_clk);
);
```

從儲存庫根目錄執行以下指令。

```sh
mkdir -p build

# Rust
cargo build --manifest-path Rust/Cargo.toml --release --locked --offline
Rust/target/release/clockverilog verification/verilog-ip/verilog_bridge.cv \
  verification/verilog-ip/byte_transform.cv -o build/rust-bridge.v
```

將輸出的 RTL 與既有的 Verilog 模組、測試平台一起編譯。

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

使用 Python 3、Icarus 和 Rust 重跑測試。只有選用外部結構檢查時才需加上 `--yosys`。[與歷史版本的比較結果](verilog-ip-results.json)

```sh
python3 verification/verify_external_ip.py rust
```
