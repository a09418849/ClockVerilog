# ClockVerilog 詳細語法參考（繁體中文）

[English](language.en.md) · **繁體中文**

版本 0.1.0。以下短程式用來說明轉譯規則。實際 Rust 編譯產物可參考
[計數器 RTL](../generated/quickstart.v) 與非同步 FIFO 的
[RTL](../generated/async_fifo.v)、[CDC manifest](../generated/async_fifo.json)、
[SDC 模板](../generated/async_fifo.sdc)。執行 `python3 scripts/verify.py --compile-only`
可重新產生[全部輸出](../generated/)。

## 1. Module、Port、組合邏輯

Port 集中在 header；以分號分隔。input/inout 必須指定 clock edge，
inrst 和 inclk 為特殊型別。output 寬度及 domain 由 body 實際定義推導。
DFF 的輸出要用 output q.q。

| ClockVerilog | Verilog-2001 |
|---|---|
| `inclk clk;` | `input wire clk` |
| `inrst rst;` | `input wire rst` |
| `input [7:0] a @(posedge clk);` | `input wire [7:0] a` |
| `output sum;` | `output wire ... sum` |
| `output q.q;` | `output reg ... q` |
| `wire [15:0] sum = a + b;` | `wire [15:0] sum; assign sum = a + b;` |

組合邏輯宣告即是定義；不允許隱式建立 wire，或先定義後再賦值。
未寫位寬代表一位元，bus 須完整宣告。unsigned 運算依 Verilog sizing
及 zero-extension，編譯器估算寬度並對可辨識的截斷警告；instance pin
及陣列寫入要求精確位寬。若需要 carry bit，應明確擴大結果。
無尺寸十進位常數使用 32-bit unsigned。

~~~verilog
wire [23:0] packed_data = {a, b};
wire [3:0] nibble = b[3:0];
wire [16:0] sum = sel ? a + b : b;
~~~
~~~verilog
wire [23:0] packed_data;
wire [3:0] nibble;
wire [16:0] sum;
assign packed_data = {a,b};
assign nibble = b[3:0];
assign sum = sel ? (a+b) : b;
~~~

範例：[comb.cv](../examples/comb.cv)。

## 2. 正反器讀寫分離與條件式預設維持

~~~verilog
reg [7:0] q @(posedge clk);
if (enable)
    q.d = data;
else if (clear)
    q.d = 8'd0;
~~~
~~~verilog
reg [7:0] q;
always @(posedge clk) begin
    if (enable) q <= data;
    else if (clear) q <= 8'd0;
end
~~~

q.d 只可寫，q.q 為 wire 值，只可讀。省略 else 代表 DFF 保持，
不會因為不完整分支新增 latch。互斥分支可以寫入同一個 DFF；同一
可執行路徑重複寫入、不同根區塊寫入同一 DFF 皆報錯。
若 if-else 同時包含不同 domain 的 DFF，每個目標仍獨立檢查
guard 及資料。不可賦值給 input，不可使用未定義 wire，
不可讀 .d、寫 .q。

## 3. Clock Domain 自動繼承及 CDC

時脈型別包含 clock identity 與 edge。常數為中性。不同 edge 即使
同一 clock，本版本也視為不同 domain。

~~~verilog
wire c = a.q & b;
wire joined @(posedge clk) = a.q.sync(3) & b.q.sync(3);
~~~

只有當無法推導目標 clock 時才需要明確指定域。
DFF、FSM guard 或 instance formal input 可提供目的 domain。

~~~verilog
reg q @(posedge clk);
q.d = local_en & remote.q.sync(3);
~~~
~~~verilog
(* ASYNC_REG = "TRUE" *) reg remote_q_sync_1;
(* ASYNC_REG = "TRUE" *) reg remote_q_sync_2;
(* ASYNC_REG = "TRUE" *) reg remote_q_sync_3;
always @(posedge clk) begin
    remote_q_sync_1 <= remote;
    remote_q_sync_2 <= remote_q_sync_1;
    remote_q_sync_3 <= remote_q_sync_2;
end
always @(posedge clk) q <= local_en & remote_q_sync_3;
~~~

- .sync 等價專案最低合法層數，預設 3，可用 --sync-min 修改。
- 跨域層數不足報錯；同域 delay 不建立 CDC false path。
- 同來源、同目標域共享同步鏈的前段；不同目標域各自產生鏈。
- 跨域同步限定一位元。註冊 Gray pointer 可逐 bit sync，
  但仍需實體 bus skew 約束，不能視為任意 bus 都安全。
- 禁止把單純同步鏈藏到中間 wire 或 DFF；直接在消費點使用。
  instance input 允許 inline .sync，因為其本身就是消費端。

~~~verilog
wire hidden @(posedge clk) = remote.q.sync(3); // error
q.d = remote.q.sync(3);                         // error
q.d = en & remote.q.sync(3).sync(2);             // error
~~~

Rust 風格診斷示意：

~~~text
error[SYNC_MIN]: 1 stages below project minimum 3
 --> demo.cv:8:22
  |
8 |     q.d = en & remote.q.sync(1);
  |                ^^^^^^^^^^^^^^^^
~~~

## 4. Reset

inrst、wirerst 一律具有獨立 dummy domain，即使由同域邏輯產生。
使用時要針對目標 domain 同步。

~~~verilog
wirerst combined_rst = rst_a | rst_b;
reg q @(posedge clk);
if (combined_rst.sync(3)) q.d = 1'b0;
else if (en) q.d = data;
~~~
~~~verilog
wire combined_rst = rst_a | rst_b;
// 三級 DFF 以 clk 取樣 combined_rst
always @(posedge clk)
    if (combined_rst_sync_3) q <= 1'b0;
    else if (en) q <= data;
~~~

如果明確在 @() 使用非同步 reset，須有相同 reset、極性、同步後的
判斷及完整無條件常數 reset 值。未用到直接報錯，不偷偷替換 cell。

~~~verilog
reg q @(posedge clk or negedge rst_n);
if (!rst_n.sync(3)) q.d = 1'b0;
else q.d = data;
~~~
~~~verilog
always @(posedge clk or negedge rst_n_sync_3)
    if (!rst_n_sync_3) q <= 1'b0;
    else q <= data;
~~~

**這不是 raw asynchronous assertion / synchronous deassertion。**
reset 本身先經 clock 取樣，停鐘時無法立即 reset。
外部需要遵守 reset pulse、clock 運作與各模組的握手契約；
不能把單純延長 reset 視為消除所有 RDC。

## 5. FSM：狀態轉移優先表示

~~~verilog
fsm ctrl @(posedge clk);
reg valid @(posedge clk);
ctrl begin
    wire busy = ctrl.cur == RUN;
    statrst rst.sync(3) -> IDLE begin
        valid.d = 1'b0;
    end
    case IDLE ('b001) begin
        if (start) -> RUN;
    end
    case RUN ('b010) begin
        if (cancel) -> IDLE;
        else if (complete) -> DONE begin
            valid.d = 1'b1;
        end
    end
    case DONE ('b100) begin
        if (consume) -> IDLE begin
            valid.d = 1'b0;
        end
    end
    default : IDLE;
end
~~~
~~~verilog
localparam [2:0] IDLE=3'b001, RUN=3'b010, DONE=3'b100;
(* fsm_encoding = "none" *) reg [2:0] ctrl_cur;
assign busy = (ctrl_cur == RUN);
always @(posedge clk) begin
    if (rst_sync_3) ctrl_cur <= IDLE;
    else case (ctrl_cur)
      IDLE: if (start) ctrl_cur <= RUN;
      RUN: if (cancel) ctrl_cur <= IDLE;
           else if (complete) ctrl_cur <= DONE;
      DONE: if (consume) ctrl_cur <= IDLE;
      default: ctrl_cur <= IDLE;
    endcase
end
always @(posedge clk) begin
    if (rst_sync_3) valid <= 1'b0;
    else case (ctrl_cur)
      RUN: if (!cancel && complete) valid <= 1'b1;
      DONE: if (consume) valid <= 1'b0;
      default: begin end
    endcase
end
~~~

狀態名為 module localparam，檢查重複名稱、重複碼、位寬。
Binary、one-hot、其他手動編碼使用同一套語法。
實作把條件樹分解為各 DFF 的程序而保留 priority。
ctrl.cur 只能在自己的 block 中擷取；Moore/Mealy 輸出
於 FSM 內定義後可作為 port。所有被更新的 DFF 必須同 clock/edge。
沒有符合條件時維持狀態與未被更新的 DFF。statrst 必須明確寫 reset。
default 強制要求，並有三種方式：

| 寫法 | 含義 |
|---|---|
| `default : IDLE;` | 非預期編碼回復 IDLE |
| `default : 'x;` | 不在意非法狀態，可能有助最佳化但不保證復原 |
| `default begin if (healthy) -> IDLE; else -> RECOVER; end` | 自訂復原 |

狀態是 edge-triggered，所以 default 缺少資料賦值不會產生 latch。
若採自訂復原而分支未命中，原狀態維持，不能保證 liveness。

## 6. 時序條件 rise / fall / cnt / cnt_rst / pulse

~~~verilog
if (trigger.rise.pulse(3)) -> START;
else if (trigger.fall) -> WAIT;
else if (trigger.cnt(5)) -> RESET;
else if (trigger.cnt_rst(5).pulse(2)) -> DONE;
~~~

只可作為命名 FSM case 中 if/else if 的完整單獨條件，不可當 wire
或與其他條件做任意組合。
- rise/fall 檢測取樣後的 edge。
- cnt(N) 連續 N 個 high 後觸發，high 持續可重數。
- cnt_rst(N) 觸發後須取樣到 low 才重新武裝。
- 計數中途 low 歸零；pulse(W) 觸發 W 個週期，預設 1。
- pulse 期間不重新觸發或延長；結束後保留 low 分隔週期。
  忙碌期間發生的 edge、low-high 可以漏接。
- 持續於背景執行，FSM 在其他 state 可能漏接事件。
- 同一 FSM 中相同條件共用一組電路；不同 state 使用相同條件會 Warning，
  同組 if-else 重複則 error。必須有 statrst。

轉譯含 history/valid DFF、counter、remaining/gap/pending，
例如用 src_repeat_cnt_3_pulse_3 作為訊號名稱，內部 DFF 亦使用同前綴。
完整可執行範例見 [events.cv](../examples/events.cv)，實際轉譯由編譯器產生。

## 7. Pipeline 明確切分

~~~verilog
y1.d = pip((a*d) + (c*d) + offset, 1);
y2.d = pip(((a*d) + (c*d)) + offset, 2);
~~~
~~~verilog
// y1：乘法後切一級
always @(posedge clk) begin
    ad_1 <= a*d; cd_1 <= c*d; off_1 <= offset;
    y1 <= ad_1 + cd_1 + off_1;
end
// y2：乘法及總和後各切一級
always @(posedge clk) begin
    ad_1 <= a*d; cd_1 <= c*d; off_1 <= offset;
    sum_2 <= ad_1+cd_1; off_2 <= off_1;
    y2 <= sum_2+off_2;
end
~~~

每個顯式括號 operand group 產生一個級數，最長內部路徑要符合
第二參數；較短的 bypass 自動補 DFF。y1/y2 的目的端 DFF 不計入。
pip 目前不自動 reset/enable，也不推測 valid 與 sideband。
內部混用 CDC sync 會報錯，避免延遲含義不明。

## 8. 顯式 latch、Clock Gate

~~~verilog
y.latch.d = sel ? data : y;
a.d = y.latch.q;
~~~
~~~verilog
reg [7:0] y_latch_q;
always @* if (sel) y_latch_q = data;
always @(posedge clk) a <= y_latch_q;
~~~

唯一一般 latch 的產生方式是顯式要求它。

~~~verilog
reg a @(posedge clk.gt(enable));
reg b @(posedge clk.gt(remote_enable.sync));
~~~
~~~verilog
reg clk_gt_enable_enable_latched;
always @* if (!clk) clk_gt_enable_enable_latched = enable;
wire clk_gt_enable;
assign clk_gt_enable = clk & clk_gt_enable_enable_latched;
~~~

remote enable 對**未 gate 的原始 clock** 同步。只允許具名一位元
enable 或 inline .sync，組合邏輯先定義 wire。通用 latch+AND
是功能轉譯，不保證 mapping 為 ICG cell；需確認生成時脈、clock-gating
timing、scan/test enable 與停鐘 reset。

## 9. 陣列、綁線與顯式 CDC

~~~verilog
reg [7:0] buffer [0:7] @(posedge wr_clk);
if (wr_take) buffer.d[waddr][7:0] = din;
~~~
~~~verilog
reg [7:0] buffer_q_word_0; // ... word 7
always @(posedge wr_clk) begin
    if (wr_take) begin
        if (waddr == 3'd0) buffer_q_word_0 <= din;
        // ... 其餘 word
    end
end
~~~

完整指定 word 和 bit 範圍，read 同樣用 buffer.q[word][hi:lo]。
可結合原有 concat，例如 {8'b0, data}。
沒有 memory 關鍵字；此版本展開為 DFF banks 及 read mux，
不保證 RAM inference。動態地址精確位寬、陣列深度為 2 的冪次。

~~~verilog
if (rd_rst_busy) rd_data.d = 8'd0;
else if_cdc (rd_take)
    rd_data.d = buffer.q[raddr][7:0];
~~~
~~~verilog
always @(posedge rd_clk)
    if (rd_rst_busy) rd_data <= 8'd0;
    else if (rd_take)
        rd_data <= (raddr == 3'd0 ? buffer_q_word_0 : /* ... */ 8'd0);
~~~

if_cdc / else if_cdc 仍檢查 guard、來源已註冊 .q、
目的 DFF、位寬及 domain，只針對該 true branch 標記 crossing，
其餘分支正常檢查。**不自動證明**資料穩定、握手、Gray code、
MTBF 或順序。是供 manifest、SDC 與人工審核使用的資訊。

## 10. Inout、Instance、外部 Verilog IP

~~~verilog
inout sda @(posedge clk);
sda.o = drive_low.q ? 1'b0 : 1'bz;
wire idle = local_en & sda.i.sync;
~~~
~~~verilog
inout wire sda;
assign sda = drive_low ? 1'b0 : 1'bz;
// sda 經 clock 同步器後成為 sda_i_sync_3
assign idle = local_en & sda_i_sync_3;
~~~

Named pin 如 Verilog，output 必須在 pin 內接收宣告，input 可使用合法算式。

~~~verilog
alu u_alu (
    .clk(clk_b),
    .a(data + remote.q.sync(3)),
    .b(16'd1),
    .result(wire [15:0] result)
);
~~~
~~~verilog
wire [15:0] result;
alu u_alu(.clk(clk_b), .a(data + remote_q_sync_3),
          .b(16'd1), .result(result));
~~~

Instance 一律檢查方向、位寬和 formal clock 到 actual clock 的映射。
對外部 IP 使用一份 extern module 的 metadata 宣告，實際 Verilog 另行編譯。
外部 output 接收線須先標註時脈域，才能作為邏輯運算元。輸入 pad 透過 `.i.sync` 取樣。

~~~verilog
extern module ip(
    inclk src;
    inrst rst;
    outclk out_clk;
    outrst out_rst;
    output status;
);
ip u_ip(
    .src(clk), .rst(rst),
    .out_clk(setclk derived),
    .out_rst(wirerst reset),
    .status(wire status @(posedge derived))
);
~~~

轉譯得到普通 instance 與 derived/reset/status wire，不生成另一個 ip module。
setclk 僅接收 clock output pin，不允許由任意 data logic 改動 clock。

## 11. SDC、manifest、目前限制

`--manifest` 記錄符號角色、位寬、時脈域、同步鏈、階層 pin 映射、
宣告的跨域端點與 guard，以及事件和時脈閘。Pin 映射同時記錄 formal、
mapped 與 actual 時脈域，端點候選值可對回 RTL 的邏輯位元。
--sdc 輸出 fail-closed 模板，時脈 period、mapped 第一級 D pin、
CDC setup/hold multicycle endpoint 及 cycle 都要填寫，否則 error。
同步鏈只有第一級 D pin false path，其他級保留時序分析。
generated clock、Gray skew、I/O delay 及物理約束需手動補齊。

目前為 unsigned、靜態位寬及 range、常數運算（含 $clog2）、
固定 parameter（輸出 localparam）。不提供 signed、parameter override、
任意程序迴圈、generate、任意 RAM inference 或 Verilog 原碼 parser。
詳見[驗證與限制](verification.zh-TW.md)。
