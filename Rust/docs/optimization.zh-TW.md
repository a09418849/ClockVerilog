# ClockVerilog 電路改寫實測

[English](optimization.en.md) · **繁體中文**

以下五組原創電路各用兩份 ClockVerilog 表達相同介面。面積差異來自範例展示的設計取捨。編譯器負責檢查驅動來源、時脈域及位寬，並為動態讀取產生平衡選擇樹。演算法由設計者選擇。

每組均在 RTL 與映射後網表模擬 4,096 拍，逐拍和獨立的行為模型比對。[測試平台](../showcase/tb_pairs.v) 在每個上升緣後檢查輸出，涵蓋重觸發、清除與寫入同拍、溢位及位址回繞。這些測試未涵蓋形式等價、布局繞線與時序簽核。元件面積下降不保證時序或 FPGA 資源用量改善。

| 電路 | 正反器數 | 映射後元件面積（µm²） | 面積變化 |
|---|---:|---:|---:|
| 故障記錄旗標 | 16 → 1 | 104.538 → 13.034 | -87.53% |
| 可重觸發的 16 拍脈衝 | 16 → 5 | 97.622 → 45.486 | -53.41% |
| 四路 8 位元累加器 | 32 → 32 | 393.946 → 302.442 | -23.23% |
| 四字暫存器檔 | 32 → 36 | 287.546 → 270.788 | -5.83% |
| 三位元組環形視窗 | 32 → 32 | 327.180 → 331.968 | +1.46% |

暫存器檔和環形視窗的問題來自先前對 [CV32E40P](https://github.com/openhwgroup/cv32e40p/tree/b353438ff469c030c89f6804f3b24a2852880e8b) 與 [core_jpeg_decoder](https://github.com/ultraembedded/core_jpeg_decoder/tree/6c81abeba4596b038a27f8258620d3cd91dfbff6) 的研究。這裡用自行設計的小型介面與測試平台重做實驗，未移植上游 RTL。表格僅涵蓋這些範例，不能推算整顆 CPU 或 JPEG 解碼器的改善幅度。

## 故障記錄旗標

對外只需知道是否發生過故障。把縮減運算放在暫存器前，只保留一個記錄位元。若軟體要逐一讀取故障來源，就必須保留原始向量。

映射面積 104.538 → 13.034 µm² (-87.53%) · 正反器 16 → 1

**改寫前** · [alarm_before.cv](../showcase/alarm_before.cv)

```verilog
    input [15:0] faults @(posedge clk);
    output alarm;
);
    reg [15:0] seen @(posedge clk);
    if (clear) seen.d = 16'd0;
    else seen.d = seen.q | faults;
    wire alarm = |seen.q;
```

**改寫後** · [alarm_after.cv](../showcase/alarm_after.cv)

```verilog
    input [15:0] faults @(posedge clk);
    output alarm;
);
    reg sticky @(posedge clk);
    if (clear) sticky.d = 1'b0;
    else sticky.d = sticky.q | (|faults);
    wire alarm = sticky.q;
```

## 可重觸發的 16 拍脈衝

原本的移位暫存器只觀察一個位元。改用有效旗標與剩餘拍數，觸發當拍和接下來 15 拍保持有效，途中重觸發會重新計數。同步清除優先於啟動。計數器會增加進位路徑。

映射面積 97.622 → 45.486 µm² (-53.41%) · 正反器 16 → 5

**改寫前** · [pulse_before.cv](../showcase/pulse_before.cv)

```verilog
    input start @(posedge clk);
    output busy;
);
    reg [15:0] delay @(posedge clk);
    if (clear) delay.d = 16'd0;
    else if (start) delay.d = 16'hffff;
    else delay.d = {1'b0, delay.q[15:1]};
    wire busy = delay.q[0];
```

**改寫後** · [pulse_after.cv](../showcase/pulse_after.cv)

```verilog
    input start @(posedge clk);
    output busy;
);
    reg [3:0] left @(posedge clk);
    reg active @(posedge clk);
    if (clear) begin
        active.d = 1'b0;
        left.d = 4'd0;
    end else if (start) begin
        active.d = 1'b1;
        left.d = 4'd15;
    end else if (active.q) begin
        active.d = left.q != 4'd0;
        left.d = left.q - 4'd1;
    end
    wire busy = active.q;
```

## 四路 8 位元累加器

每拍只更新一個位址。先用索引讀出舊值再加，寫回同一字，讓四路共用加法器。代價是加法器前多了選擇路徑。編譯器會把動態讀取展開成按位址位元分層的平衡選擇樹。

映射面積 393.946 → 302.442 µm² (-23.23%) · 正反器 32 → 32

**改寫前** · [lanes_before.cv](../showcase/lanes_before.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] delta @(posedge clk);
    output value;
);
    reg [7:0] sums {4} @(posedge clk);
    if (clear) sums.d[:][7:0] = 8'd0;
    else begin
        if (addr == 2'd0) sums.d[0][7:0] = sums.q[0][7:0] + delta;
        if (addr == 2'd1) sums.d[1][7:0] = sums.q[1][7:0] + delta;
        if (addr == 2'd2) sums.d[2][7:0] = sums.q[2][7:0] + delta;
        if (addr == 2'd3) sums.d[3][7:0] = sums.q[3][7:0] + delta;
    end
    wire [7:0] value = sums.q[addr][7:0];
```

**改寫後** · [lanes_after.cv](../showcase/lanes_after.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] delta @(posedge clk);
    output value;
);
    reg [7:0] sums {4} @(posedge clk);
    wire [7:0] value = sums.q[addr][7:0];
    if (clear) sums.d[:][7:0] = 8'd0;
    else sums.d[addr][7:0] = value + delta;
```

## 四字暫存器檔

把清除訊號的負載由 32 個資料位元減至 4 個有效位元。無效資料讀回零，清除當拍即使寫入也不會被讀到。代價為四個額外正反器及讀取遮罩。**舊資料仍可能留在儲存元件中**，要求實體清除時不可採用。

映射面積 287.546 → 270.788 µm² (-5.83%) · 正反器 32 → 36

**改寫前** · [bank_before.cv](../showcase/bank_before.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input wr @(posedge clk);
    input [7:0] data @(posedge clk);
    output value;
);
    reg [7:0] words {4} @(posedge clk);
    if (clear) words.d[:][7:0] = 8'd0;
    else if (wr) words.d[addr][7:0] = data;
    wire [7:0] value = words.q[addr][7:0];
```

**改寫後** · [bank_after.cv](../showcase/bank_after.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input wr @(posedge clk);
    input [7:0] data @(posedge clk);
    output value;
);
    reg [7:0] words {4} @(posedge clk);
    reg live {4} @(posedge clk);
    if (clear) live.d[:][0] = 1'b0;
    else if (wr) live.d[addr][0] = 1'b1;
    if (wr) words.d[addr][7:0] = data;
    wire [7:0] value = live.q[addr][0] ? words.q[addr][7:0] : 8'd0;
```

## 三位元組環形視窗

每個未清除的時脈邊緣會更新指定位址，並從該位址循環讀取三個位元組。把資料串接兩遍後位移可以省去兩次位址加法。不過小電路的選擇邏輯較貴，本次建議保留原始索引寫法。

映射面積 327.180 → 331.968 µm² (+1.46%) · 正反器 32 → 32

**改寫前** · [ring_before.cv](../showcase/ring_before.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] data @(posedge clk);
    output window;
);
    reg [7:0] samples {4} @(posedge clk);
    if (clear) samples.d[:][7:0] = 8'd0;
    else samples.d[addr][7:0] = data;
    wire [1:0] next_addr = addr + 2'd1;
    wire [1:0] last_addr = addr + 2'd2;
    wire [23:0] window = {samples.q[last_addr][7:0], samples.q[next_addr][7:0], samples.q[addr][7:0]};
```

**改寫後** · [ring_after.cv](../showcase/ring_after.cv)

```verilog
    input [1:0] addr @(posedge clk);
    input [7:0] data @(posedge clk);
    output window;
);
    reg [7:0] samples {4} @(posedge clk);
    if (clear) samples.d[:][7:0] = 8'd0;
    else samples.d[addr][7:0] = data;
    wire [31:0] packed_data = {samples.q[3][7:0], samples.q[2][7:0], samples.q[1][7:0], samples.q[0][7:0]};
    wire [63:0] rotated = {packed_data, packed_data} >> {addr, 3'd0};
    wire [23:0] window = rotated[23:0];
```

## 獨立取樣與合成

[分群範例](../showcase/groups.cv) 讓兩個使用端各自取樣三級。[編譯出的 RTL](../showcase/groups.v) 包含六個同步暫存器。[測試平台](../showcase/tb_independent.v) 刻意讓 west 第一級晚一拍取樣，確認 east 使用端仍按原時序更新。此測試驗證 RTL 連線，未模擬類比亞穩態。

| Yosys 0.52 步驟 | 相異的同步暫存器 Q 網路 | 使用端暫存器 |
|---|---:|---:|
| `proc -noopt` | 6 | 2 |
| `synth -top groups` | 3 | 2 |

即使帶有 `ASYNC_REG`，本次合成仍將兩群對應的各級合併。兩個名稱都留下，但指向同一條網路。應核對相異的連線與驅動暫存器。RTL 每群負載降低無法保證實作結果。使用 [SDC 模板](../showcase/groups.sdc) 前須核對第一級腳位。如果映射時合併了同步鏈，先重新審查實作和約束，再套用時序例外。

可從 Rust 目錄執行下列選用實驗，比對兩份網表中六個以 `en_sync_` 開頭的訊號所對應的位元編號。

```sh
mkdir -p build
yosys -p 'read_verilog showcase/groups.v; proc -noopt; write_json build/pre.json; synth -top groups; write_json build/post.json'
```

## 重現方式

由 Rust 目錄執行 `cargo test --locked --offline` 可驗證編譯器。備妥 Icarus Verilog 後，執行 `python3 scripts/verify_showcase.py` 進行 RTL 模擬，包含獨立取樣及兩群重置的 512 拍測試。

表格為獨立的外部實驗，使用 Yosys 0.52（fee39a328）、外部 ABC 流程及 Nangate Open Cell Library 典型條件。可自行選擇接受 Verilog 的合成器。若要重現本次數值，請自行提供工具，以 `LIB` 設定 Liberty 絕對路徑、`CELLS` 設定對應 Verilog 元件模型路徑。以下指令範例使用不含空白的路徑。元件庫 SHA-256 為 `8d540a4d4cf6d09d27c87ad067857a9c0c2eeb023ab7a56e058cd3113db4e9b1`.

```sh
cargo build --offline --locked
mkdir -p build/pairs
for src in showcase/*_*.cv; do
    m=$(basename "$src" .cv)
    ./target/debug/clockverilog "$src" -o "build/pairs/$m.v"
    yosys -p "read_verilog build/pairs/$m.v; synth -flatten -top $m -noabc; dfflibmap -liberty $LIB; abc -liberty $LIB; clean; stat -liberty $LIB; write_verilog -noattr build/pairs/$m.map" > "build/pairs/$m.log"
done
grep 'Chip area for module' build/pairs/*.log
iverilog -g2005 -s tb_pairs -o build/pairs/sim showcase/tb_pairs.v build/pairs/*.map "$CELLS"
vvp build/pairs/sim
```
