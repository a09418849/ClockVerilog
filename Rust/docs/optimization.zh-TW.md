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

## 分群與實體扇出

[上層](../showcase/top.cv) 把同一個同步重置送到兩個 [64 位元子模組](../showcase/leaf.cv)。原始條件在每個實例控制 64 個位元。使用 `-B -b 16` 後每個實例分成四段，各更新 16 個位元。兩個具名分支共用一條三級同步鏈。[測試平台](../showcase/tb_groups.v) 對每個設定執行 512 拍，從初始化三拍後開始檢查重置延遲。

| 編譯選項 | 映射後緩衝器 | 同步鏈末級 Q 負載 | 最大扇出 | 面積（µm²） |
|---|---:|---:|---:|---:|
| `-f 64` | 0 | 128 | 128 | 762.622 |
| `-B` | 0 | 128 | 128 | 762.622 |
| `-B --buffer-cell BUF_X1` | 10 | 2 | 16 | 770.602 |

各列以 `showcase/leaf.cv showcase/top.cv --no-attributes` 加上對應參數編譯。套用下方流程，頂層改為 `top` 並在讀取 RTL 前加入 `read_liberty -lib $LIB`。每條網路統計映射後的元件輸入腳，排除 CK。三種網表均通過相同模擬。通用緩衝器在最佳化時被移除。實體元件版本保留十個緩衝器，增加 7.980 µm²。`BUF_X1` 是此次外部元件庫的名稱，編譯器沒有附帶元件模型。仍需檢查自己的映射網表、電容和轉換時間。FPGA 流程可能更適合用暫存器複製或專用繞線。

## 重現方式

在 `Rust/` 下執行 `cargo test --locked --offline` 即可檢查編譯。若要比對 RTL，安裝 Python 和 Icarus Verilog 後執行 `python3 scripts/verify_showcase.py`。腳本也會測試分支及簡單的直通緩衝器模型。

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
