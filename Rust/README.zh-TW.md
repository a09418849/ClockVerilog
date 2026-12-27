# ClockVerilog Rust 版

[English](README.md) · **繁體中文**

Rust 版編譯器會檢查 ClockVerilog 原始碼，並輸出 Verilog-2001、SDC 約束模板與 JSON 時脈域資訊。這個目錄可獨立使用。

## 快速開始

請安裝 Rust 1.75 以上與 Cargo。編譯器僅使用標準函式庫，可離線建置。Windows 的執行檔為 `target/release/clockverilog.exe`。在本目錄執行以下指令。

```sh
cargo build --release --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
./target/release/clockverilog examples/async_fifo.cv --check
./target/release/clockverilog examples/async_fifo.cv --top async_fifo \
  -o build/async_fifo.v --sdc build/async_fifo.sdc \
  --manifest build/async_fifo.json
./target/release/clockverilog --help
```

## 時脈域與暫存器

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

透過 `.d` 指定暫存器下一個值，透過 `.q` 讀取目前的值。編譯器會推導組合訊號的時脈域。單一位元的準位訊號跨域時，在使用位置寫出同步鏈，例如 `a.d = local_enable & remote.q.sync(3);`。單純替同步結果設定別名會觸發 `SYNC_ALIAS`。多位元跨域需搭配傳輸協定，`if_cdc` 可記錄受條件控制的跨域傳輸供審查。

## 明確指定狀態編碼

```verilog
fsm state @(posedge clk);
state begin
    statrst rst.sync(3) -> IDLE;
    case IDLE ('b001) begin
        if (start) -> RUN;
    end
    case RUN ('b010) begin
        if (trigger.cnt(5)) -> DONE;
    end
    case DONE ('b100) begin
        if (ack) -> IDLE;
    end
    default : IDLE;
end
```

狀態機使用程式指定的編碼，預設轉移會回到 `IDLE`。[完整獨熱編碼範例](examples/onehot.cv)

## 命令列選項

可一次傳入一份或多份 `.cv`。編譯器會依相依關係解析模組。既有 Verilog 模組使用 `extern module` 宣告介面，模擬或合成時另行加入原始 `.v`。

| 選項 | 用途 |
| --- | --- |
| `-o FILE` | 將選定的輸出寫入檔案 |
| `--check` | 執行語法與型別檢查 |
| `--sync-min N` | 設定同步鏈的最少級數，預設為 3 |
| `--sdc FILE` | 輸出時序約束模板 |
| `--manifest FILE` | 輸出時脈域與跨域資訊 |
| `--top MODULE` | 指定產生 SDC 時使用的頂層模組 |
| `--emit FORMAT` | 選擇 `verilog`、`sdc` 或 `manifest` |

## 測試

執行 `cargo test --locked --offline` 可測試編譯器。如需 RTL 模擬及結構檢查，請安裝 Python 3.9 以上、Icarus Verilog 與 Yosys，然後執行 `python3 scripts/verify.py`。新產物會寫入 `build/rtl/`。

[語法參考](docs/language.zh-TW.md) · [設計原則](docs/axioms.zh-TW.md) · [驗證與限制](docs/verification.zh-TW.md)

## 範例

每個範例都在 [generated/](generated/) 內附有 Verilog、SDC 模板與 JSON 清單。

| 原始碼 | 功能 | 輸出 |
| --- | --- | --- |
| [quickstart.cv](examples/quickstart.cv) | 致能計數器及預設維持 | [quickstart.v](generated/quickstart.v) |
| [async_fifo.cv](examples/async_fifo.cv) | 8×8 非同步 FIFO、格雷碼指標與重置握手 | [async_fifo.v](generated/async_fifo.v) |
| [apb_master.cv](examples/apb_master.cv) | 二進位狀態編碼的 APB 主控端 | [apb_master.v](generated/apb_master.v) |
| [apb_onehot.cv](examples/apb_onehot.cv) | 獨熱狀態編碼的 APB 主控端 | [apb_onehot.v](generated/apb_onehot.v) |
| [i2c_master.cv](examples/i2c_master.cv) | I2C 讀寫與時脈延展 | [i2c_master.v](generated/i2c_master.v) |
| [onehot.cv](examples/onehot.cv) | 獨熱狀態轉移及優先順序 | [onehot.v](generated/onehot.v) |
| [events.cv](examples/events.cv) | 邊緣偵測、計數與脈衝寬度 | [events.v](generated/events.v) |
| [pipeline.cv](examples/pipeline.cv) | 管線級數與運算元對齊 | [pipeline.v](generated/pipeline.v) |
| [sync.cv](examples/sync.cv) | 共享同步鏈與接收端時脈域 | [sync.v](generated/sync.v) |
| [reset_modes.cv](examples/reset_modes.cv) | 同步及非同步重置 | [reset_modes.v](generated/reset_modes.v) |
| [reset_logic.cv](examples/reset_logic.cv) | 使用 `wirerst` 的重置邏輯 | [reset_logic.v](generated/reset_logic.v) |
| [array_concat.cv](examples/array_concat.cv) | 陣列定址、切片與串接 | [array_concat.v](generated/array_concat.v) |
| [instance.cv](examples/instance.cv) | 跨模組時脈映射 | [instance.v](generated/instance.v) |
| [external_ip.cv](examples/external_ip.cv) | 外部 Verilog 模組介面 | [external_ip.v](generated/external_ip.v) |
| [clock_gate.cv](examples/clock_gate.cv) | 時脈閘與跨域傳輸 | [clock_gate.v](generated/clock_gate.v) |
| [latch.cv](examples/latch.cv) | 明確宣告的鎖存器 | [latch.v](generated/latch.v) |
| [fsm_async.cv](examples/fsm_async.cv) | 非同步重置及預設狀態 | [fsm_async.v](generated/fsm_async.v) |
| [comb.cv](examples/comb.cv) | 組合邏輯與位寬 | [comb.v](generated/comb.v) |
