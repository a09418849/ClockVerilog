# ClockVerilog 詳細語法參考（繁體中文）

[English](language.en.md) · **繁體中文**

版本 0.6.0。程式片段均連回已編譯的原始碼或實際輸出的 RTL。實際 Rust 編譯產物可參考
[計數器 RTL](../generated/quickstart.v) 與非同步 FIFO 的
[RTL](../generated/async_fifo.v)、[Yosys JSON](../generated/async_fifo.json)、
[SDC 模板](../generated/async_fifo.sdc)。執行 `python3 scripts/verify.py --with-yosys`
可重新產生[全部輸出](../generated/)。

## 0.5.0 的同步器可見性與編譯期展開

- `{en.sync(3)}` 和 `{1{en.sync(3)}}` 仍然只取用同一個同步器輸出，拿來另取別名會觸發 `SYNC_ALIAS`。真正的多項串接可以使用。[打包範例](../tutorial/packing.cv) 以九位元接收 `{8'b0,en.sync(3)}`。若左側只有一位元，高八位會被截掉，並出現 `W_TRUNCATE`。對於特定與 0 或 1 運算後值不變的單位元寫法，會追蹤同步器來源並提出 `W_SYNC_TRANSPARENT`，保留原本的四態運算。
- 明確宣告 wire 或 reg。語言不提供 enum 和 struct 型別。[常數查表](../displayport/sdp.cv) 使用 localparam，單筆位寬須明訂為 1 至 128，筆數為 2 至 1024 的二次冪。必須提供剛好相符的已知、等寬常數字面值，最右邊一筆索引為 0。以 `coeff[index]` 讀取，時脈域取自位址。後端輸出帶未知預設值的 Verilog 組合函式，位址負載按查表埠計算，映射後須另查扇出。
- [具名參數特化](../displayport/video.cv) 先在上層求出覆寫值，再重新計算下層常數，檢查連接埠位寬、時脈域及負載。相同參數組合會共用 RTL。未知或重複參數、遞迴實例、執行期數值、覆寫 localparam 或 extern 都會失敗。建議明確指定頂層名稱，避免依賴編譯器自動產生的特化後綴。
- 動態陣列讀取按每層多工器計算位址負載。讀取 16 筆八位元資料，從最低位到最高位依序為 64、32、16、8。動態寫入也計入位址比較及資料分送。估算會排除串接兩側可證明對齊且相同的欄位。每個模組只列一條最長的具名多工路徑。

## 0.5.0 設計與審查

[設計意圖、同步器與原始 Verilog 對照](intent.zh-TW.md)

模組層級的 `parameter` 和 `localparam` 先按相依關係求值，可用在輸入埠寬。循環相依與無法解析的常數會被拒絕。實例可具名覆寫參數，輸出 RTL 使用固定的 localparam。其餘資料宣告仍須先定義再使用。見 [guard.cv](../tutorial/guard.cv)。

表頭的 `outclk PCLK = HCLK;` 只允許轉送本模組的 `inclk`，禁止資料、反相或閘控運算。既有重置轉送寫成 `outrst PRESETn;` 搭配 `wirerst PRESETn = HRESETn;`。見[橋接器](../benchmarks/amba/ahb_to_apb.cv)。

<a id="distribution"></a>
## 負載分配與工具可攜性

請參閱[限制與短選項](../README.zh-TW.md#limits)及[實測取捨](optimization.zh-TW.md)。所有門檻由命令列調整。預設值為設計檢查的起點，與特定元件庫無關。

### 獨立同步鏈

[groups.cv](../showcase/groups.cv#L11-L12)

~~~verilog
if (en.sync(3).group("east")) x.d = d[0];
if (en.sync(3).group("west")) y.d = d[1];
~~~

- 只有明寫級數的 `.sync(n)` 後面可以緊接一次分群。群名須為雙引號包住的識別字。省略分群時使用預設群，保留名稱 `default`。單獨使用 `.sync` 或 `.sync()` 仍採用專案最小級數。分群照常檢查來源、位寬、時脈域與級數。
- 同一模組內，來源、目的時脈及邊緣、位寬和群名相同就重用同一條鏈。同群要求不同級數時，取用最長鏈上的對應級。不同群（含預設群）從第一級起各自取樣原訊號。[編譯結果](../showcase/groups.v) 共有六個同步暫存器，分群不會在指定的級數之外增加延遲。
- 同步器必須在使用位置可見。`wire alias = en.sync(3).group("east");` 和 `x.d = en.sync(3).group("east");` 都會觸發 `SYNC_ALIAS`。單項串接也不能隱藏同步器。請直接用在控制條件、真正的資料運算或經檢查的輸入埠連接，參閱[兩個子模組](../showcase/top.cv)。
- 舊版的一般輸入、wire、暫存器讀取、切片及陣列讀取應直接移除分群。例如改用 `if (flag.q) x.d = d;`，不要為了保留舊寫法而新增延遲。`rst.force`、連續兩次分群、切片之後分群都會觸發 `GROUP_SOURCE`。
- 同一模組內，同一跨域來源進入相同目的域的不同同步鏈會觸發 `W_SYNC_GROUP_CDC`。取樣邊緣附近發生的變化可能在不同拍被觀察到，重新匯合時可能組成原本不會出現的狀態。需要一致致能或同拍解除重置時請共用一條鏈。逐筆確認的傳輸應評估握手協定。編譯警告無法涵蓋所有跨階層重新匯合。
- [SDC 模板](../showcase/groups.sdc) 對每條實際跨域鏈分別要求映射後的第一級 D 腳。同一時脈的路徑（含相反邊緣）及級間路徑仍需計時。請核對選取結果與映射後的完整鏈。未填、查無腳位、多選或重複指向同一腳位會使 Tcl 檢查在套用例外前停止。工具使用不透明集合時，請在 STA 工具內確認物件身分。若鏈已被合併，須回頭檢查實作並修訂約束。
- 原生中繼資料在 `syncs[].group` 記錄群名，並以 `syncs[].registers` 依序列出各級名稱。請直接讀取清單，避免用前綴推算。各級 Q 的負載列在 `rtl_loads`，移除舊的緩衝分支欄位 `branches`。
- 0.6 移除 `-B`、`-b`、`--auto-buffer`、`--branch`、`--buffer-cell` 和 `--sdc-fanout`。編譯器負責描述 RTL 行為。元件映射、驅動能力、佈線、插入緩衝器和實體扇出限制由實作流程處理。編譯器不會為滿足 `-f` 自動複製同步器。

- 依來源或運算式估算 RTL 負載。控制向量寫入時，兩個分支對同一目的位元只算一次。整體清除計入全部位元，動態寫入估算每字一個致能，直接向量資料按來源位元計算。已知子模組的輸入負載會回推至實例連線。黑盒、別名、重疊切片、解碼邏輯、合成最佳化及元件電容都可能造成誤差。通過檢查無法保證映射後扇出達標。線路的運算及選擇深度依語法結構警告，未推算延遲。

### Verilog 屬性

Verilog-2001 屬性用來提示工具。跨域同步級使用 `ASYNC_REG="TRUE"`，狀態暫存器使用 `fsm_encoding="none"`。工具可能忽略這些提示，必要時可用 `--no-attributes`。請檢查映射結果。

分群的雙子模組範例在有、無屬性兩種模式下，均通過 Icarus Verilog-2001 解析與 Yosys 0.52 的 XC7、iCE40 合成測試。測試無法證明實體同步鏈保留或時序收斂。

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
| `wire [16:0] sum = sel ? a + b : b;` | `wire [16:0] sum; assign sum = sel ? a + b : b;` |

組合邏輯宣告即是定義；不允許隱式建立 wire，或先定義後再賦值。
未寫位寬代表一位元，bus 須完整宣告。unsigned 運算依 Verilog sizing
及 zero-extension，編譯器估算寬度並對可辨識的截斷警告；instance pin
及陣列寫入要求精確位寬。若需要 carry bit，應明確擴大結果。
無尺寸十進位常數使用 32-bit unsigned。

[comb.cv](../examples/comb.cv#L11-L14)

~~~verilog
wire [16:0] sum = sel ? a + b : b;
wire [23:0] packed_data = {a, b};
wire [3:0] nibble = b[3:0];
wire eq = a == b;
~~~

[comb.v](../generated/comb.v#L12-L15)

~~~verilog
assign sum = (sel ? (a + b) : b);
assign packed_data = {a, b};
assign nibble = b[3:0];
assign eq = (a == b);
~~~

範例：[comb.cv](../examples/comb.cv)。

### 運算式與資料延伸

歸約運算 `&`、`|`、`^`、`~&`、`~|`、`~^`、`^~` 產生一位元結果。運算元須為合法右值，仍要符合時脈域規則。[實測範例](../tutorial/controls.cv#L23-L25) 使用 `{{8{value[7]}}, value}` 複製最高位元。補零可串接指定位寬的零常數。重複次數須為正整數常數，結果上限為 1024 位元。沒有 `.sext` 或 `.zext` 方法。

同一個 `?:` 的條件或任一分支內都不能再包含 `?:`，加括號也一樣。彼此獨立的選擇可以並列。跨 wire 串接達三層會收到 `W_MUX_DEPTH`，可先解碼互斥條件或用時序分支明確指定優先順序。

## 2. 正反器讀寫分離與條件式預設維持

[quickstart.cv](../examples/quickstart.cv#L7-L11)

~~~verilog
reg [7:0] count @(posedge clk);
if (rst.sync)
    count.d = 8'd0;
else if (enable)
    count.d = count.q + 8'd1;
~~~

[quickstart.v](../generated/quickstart.v#L11-L19)

~~~verilog
always @(posedge clk) begin
    if (rst_sync_3) begin
        count <= 8'd0;
    end else begin
        if (enable) begin
            count <= (count + 8'd1);
        end
    end
end
~~~

q.d 只可寫，q.q 為 wire 值，只可讀。省略 else 代表 DFF 保持，
不會因為不完整分支新增 latch。互斥分支可以寫入同一個 DFF；同一
可執行路徑重複寫入相同位元、不同根區塊寫入同一 DFF 皆報錯。
若 if-else 同時包含不同 domain 的 DFF，每個目標仍獨立檢查
guard 及資料。不可賦值給 input，不可使用未定義 wire，
不可讀 .d、寫 .q。

## 3. Clock Domain 自動繼承及 CDC

時脈型別包含 clock identity 與 edge。常數為中性。不同 edge 即使
同一 clock，本版本也視為不同 domain。

[sync.cv](../examples/sync.cv#L16-L18)

~~~verilog
a.d = data + remote.q.sync(3);
b.d = flag & remote.q.sync(4);
wire combined @(posedge clk_a) = remote.q.sync(3) & flag.sync(3);
~~~

只有當無法推導目標 clock 時才需要明確指定域。
DFF、FSM guard 或 instance formal input 可提供目的 domain。

[sync.cv](../examples/sync.cv#L12-L18)

~~~verilog
reg remote @(posedge src_clk);
remote.d = level;
reg [7:0] a @(posedge clk_a);
reg b @(posedge clk_b);
a.d = data + remote.q.sync(3);
b.d = flag & remote.q.sync(4);
wire combined @(posedge clk_a) = remote.q.sync(3) & flag.sync(3);
~~~

[sync.v](../generated/sync.v#L24-L49)

~~~verilog
assign combined = (remote_q_sync_posedge_clk_a_3 & flag_sync_3);
always @(posedge src_clk) begin
    remote <= level;
end
always @(posedge clk_a) begin
    a <= (data + remote_q_sync_posedge_clk_a_3);
end
always @(posedge clk_b) begin
    b <= (flag & remote_q_sync_posedge_clk_b_4);
end
always @(posedge clk_a) begin
    flag_sync_1 <= flag;
    flag_sync_2 <= flag_sync_1;
    flag_sync_3 <= flag_sync_2;
end
always @(posedge clk_a) begin
    remote_q_sync_posedge_clk_a_1 <= remote;
    remote_q_sync_posedge_clk_a_2 <= remote_q_sync_posedge_clk_a_1;
    remote_q_sync_posedge_clk_a_3 <= remote_q_sync_posedge_clk_a_2;
end
always @(posedge clk_b) begin
    remote_q_sync_posedge_clk_b_1 <= remote;
    remote_q_sync_posedge_clk_b_2 <= remote_q_sync_posedge_clk_b_1;
    remote_q_sync_posedge_clk_b_3 <= remote_q_sync_posedge_clk_b_2;
    remote_q_sync_posedge_clk_b_4 <= remote_q_sync_posedge_clk_b_3;
end
~~~

- .sync 等價專案最低合法層數，預設 3，可用 --sync-min 修改。
- 跨域層數不足報錯；同域 delay 不建立 CDC false path。
- 同一來源、目的域和群組才共享同步鏈前段。不同群組或目的域各自產生完整的鏈。
- 跨域同步限定一位元。註冊 Gray pointer 可逐 bit sync，
  但仍需實體 bus skew 約束，不能視為任意 bus 都安全。
- 禁止把單純同步鏈藏到中間 wire 或 DFF；直接在消費點使用。
  instance input 允許 inline .sync，因為其本身就是消費端。

把 `sync.cv` 第一個 `remote.q.sync(3)` 改成一級後，編譯器會標出違規位置。

~~~text
error[SYNC_MIN]: 1 stages below project minimum 3
 --> build/bad-sync.cv:16:18
  |
16 |     a.d = data + remote.q.sync(1);
  |                  ^^^^^^^^^^^^^^^^
~~~

## 4. Reset

inrst、wirerst 一律具有獨立 dummy domain，即使由同域邏輯產生。
用作一般邏輯訊號時要針對目標時脈域同步。

[reset_logic.cv](../examples/reset_logic.cv#L8-L13)

~~~verilog
wirerst rst = reset_a | reset_b;
reg [7:0] count @(posedge clk);
if (rst.sync(3))
    count.d = 8'd0;
else if (en)
    count.d = count.q + 8'd1;
~~~

[reset_logic.v](../generated/reset_logic.v#L13-L27)

~~~verilog
assign rst = (reset_a | reset_b);
always @(posedge clk) begin
    if (rst_sync_3) begin
        count <= 8'd0;
    end else begin
        if (en) begin
            count <= (count + 8'd1);
        end
    end
end
always @(posedge clk) begin
    rst_sync_1 <= rst;
    rst_sync_2 <= rst_sync_1;
    rst_sync_3 <= rst_sync_2;
end
~~~

如果明確在 @() 使用非同步 reset，須有相同 reset、極性、對應的
重置條件及完整無條件常數 reset 值。未用到直接報錯，不偷偷替換 cell。

[reset_modes.cv](../examples/reset_modes.cv#L11-L24)

~~~verilog
reg synchronous @(posedge clk);
reg asynchronous @(posedge clk or posedge rst);
reg falling @(negedge clk or negedge rst_n);
if (rst.sync(3)) begin
    synchronous.d = 1'b0;
    asynchronous.d = 1'b0;
end else if (en) begin
    synchronous.d = 1'b1;
    asynchronous.d = 1'b1;
end
if (!rst_n.sync(3))
    falling.d = 1'b0;
else
    falling.d = din;
~~~

[reset_modes.v](../generated/reset_modes.v#L18-L52)

~~~verilog
always @(posedge clk or posedge rst_sync_3) begin
    if (rst_sync_3) begin
        asynchronous <= 1'b0;
    end else begin
        if (en) begin
            asynchronous <= 1'b1;
        end
    end
end
always @(posedge clk) begin
    if (rst_sync_3) begin
        synchronous <= 1'b0;
    end else begin
        if (en) begin
            synchronous <= 1'b1;
        end
    end
end
always @(negedge clk or negedge rst_n_sync_3) begin
    if (!rst_n_sync_3) begin
        falling <= 1'b0;
    end else begin
        falling <= din;
    end
end
always @(negedge clk) begin
    rst_n_sync_1 <= rst_n;
    rst_n_sync_2 <= rst_n_sync_1;
    rst_n_sync_3 <= rst_n_sync_2;
end
always @(posedge clk) begin
    rst_sync_1 <= rst;
    rst_sync_2 <= rst_sync_1;
    rst_sync_3 <= rst_sync_2;
end
~~~

**上述 `.sync` 的限制**

重置本身先經時脈取樣，停鐘時無法立即重置。
外部需要遵守 reset pulse、clock 運作與各模組的握手契約；
不能把單純延長 reset 視為消除所有 RDC。

### 直連重置

[停鐘測試](../tests/tb_controls.v) 使用[直連範例](../tutorial/controls.cv)。`.force` 只可用於最外層重置條件或 `statrst`，低有效時加 `!`。來源必須是重置信號。只有宣告相符的非同步邊緣時，停鐘期間才會立即重置。若只有時脈事件，仍須等時脈取樣。

同一重置條件的同類端點共用一條 `W_RESET_FORCE`，每個目標仍分別記入 `clockverilog.reset_connections`。[SDC](../tutorial/controls.sdc) 保留同步路徑的建立與保持檢查，以及非同步路徑的恢復與移除檢查。確認輸入時序、極性及解除方式後，才將各個 `CV_FORCE_*_REVIEWED` 填為 1。這些欄位只記錄人工確認，不會自動建立時序例外。

## 5. FSM：狀態轉移優先表示

[onehot.cv](../examples/onehot.cv#L14-L41)

~~~verilog
reg [7:0] result @(posedge clk);
fsm ctrl @(posedge clk) begin
    wire ready = (ctrl.cur == IDLE) && !rst.sync(3);
    wire busy = (ctrl.cur == WAITING) && !rst.sync(3);
    wire valid = (ctrl.cur == REPORT) && !rst.sync(3);

    statrst rst.sync(3) -> IDLE begin
        result.d = 8'd0;
    end
    case IDLE ('b0001) begin
        if (start) -> WAITING begin
            result.d = data;
        end
    end
    case WAITING ('b0010) begin
        if (cancel) -> DRAIN;
        else if (finish) -> REPORT begin
            result.d = result.q + data;
        end
    end
    case REPORT ('b0100) begin
        if (consume) -> DRAIN;
    end
    case DRAIN ('b1000) begin
        -> IDLE;
    end
    default : IDLE;
endfsm
~~~

[onehot.v](../generated/onehot.v#L15-L61)

~~~verilog
localparam [3:0] __cv_state_4_ctrl_IDLE = 4'b0001;
localparam [3:0] __cv_state_4_ctrl_WAITING = 4'b0010;
localparam [3:0] __cv_state_4_ctrl_REPORT = 4'b0100;
localparam [3:0] __cv_state_4_ctrl_DRAIN = 4'b1000;
(* fsm_encoding = "none" *) reg [3:0] ctrl_cur;
(* ASYNC_REG = "TRUE" *) reg rst_sync_1;
(* ASYNC_REG = "TRUE" *) reg rst_sync_2;
(* ASYNC_REG = "TRUE" *) reg rst_sync_3;
assign ready = (((ctrl_cur == __cv_state_4_ctrl_IDLE)) && (!rst_sync_3));
assign busy = (((ctrl_cur == __cv_state_4_ctrl_WAITING)) && (!rst_sync_3));
assign valid = (((ctrl_cur == __cv_state_4_ctrl_REPORT)) && (!rst_sync_3));
always @(posedge clk) begin
    if (rst_sync_3) begin
        ctrl_cur <= __cv_state_4_ctrl_IDLE;
        result <= 8'd0;
    end else begin
        case (ctrl_cur)
            __cv_state_4_ctrl_IDLE: begin
                if (start) begin
                    ctrl_cur <= __cv_state_4_ctrl_WAITING;
                    result <= data;
                end
            end
            __cv_state_4_ctrl_WAITING: begin
                if (cancel) begin
                    ctrl_cur <= __cv_state_4_ctrl_DRAIN;
                end else begin
                    if (finish) begin
                        ctrl_cur <= __cv_state_4_ctrl_REPORT;
                        result <= (result + data);
                    end
                end
            end
            __cv_state_4_ctrl_REPORT: begin
                if (consume) begin
                    ctrl_cur <= __cv_state_4_ctrl_DRAIN;
                end
            end
            __cv_state_4_ctrl_DRAIN: begin
                ctrl_cur <= __cv_state_4_ctrl_IDLE;
            end
            default: begin
                ctrl_cur <= __cv_state_4_ctrl_IDLE;
            end
        endcase
    end
end
~~~

FSM 宣告時就定義內容，以 `endfsm` 結束。狀態名稱只在該 FSM 內有效，不同 FSM 可重用相同名稱。編譯器會檢查名稱、編碼與位寬，並為輸出的 localparam 加上識別前綴。
Binary、one-hot、其他手動編碼使用同一套語法。
同一 FSM 中事件列表相同的更新共用一個 always 和 case。狀態轉移和同一分支的資料寫入共用條件，保留原先的優先順序。
ctrl.cur 只能在自己的 block 中擷取；Moore/Mealy 輸出
於 FSM 內定義後可作為 port。所有被更新的 DFF 必須同 clock/edge。
沒有符合條件時維持狀態與未被更新的 DFF。使用非同步重置或時序條件時需要 statrst。
default 強制要求，並有三種方式：

| 寫法 | 含義 |
|---|---|
| `default : IDLE;` | 非預期編碼回復 IDLE |
| `default : 'x;` | 不在意非法狀態，可能有助最佳化但不保證復原 |
| `default begin if (healthy) -> IDLE; else -> RECOVER; end` | 自訂復原 |

狀態是 edge-triggered，所以 default 缺少資料賦值不會產生 latch。
若採自訂復原而分支未命中，原狀態維持，不能保證 liveness。

## 6. 時序條件 rise / fall / cnt / cnt_rst / pulse

[events.cv](../examples/events.cv#L17-L30)

~~~verilog
reg out_rise @(posedge clk);
fsm state_rise @(posedge clk) begin
    statrst rst.sync(3) -> RUN_rise begin
        out_rise.d = 1'b0;
    end
    case RUN_rise ('b0) begin
        if (src_rise.rise.pulse(3)) -> RUN_rise begin
            out_rise.d = 1'b1;
        end else -> RUN_rise begin
            out_rise.d = 1'b0;
        end
    end
    default : RUN_rise;
endfsm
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

[pipeline.cv](../examples/pipeline.cv#L10-L13)

~~~verilog
reg [31:0] y1 @(posedge clk);
reg [31:0] y2 @(posedge clk);
y1.d = pip((a*d) + (c*d) + offset, 1);
y2.d = pip(((a*d) + (c*d)) + offset, 2);
~~~

[pipeline.v](../generated/pipeline.v#L19-L48)

~~~verilog
always @(posedge clk) begin
    pip_a_d_stage_1_0 <= (a * d);
end
always @(posedge clk) begin
    pip_c_d_stage_1_1 <= (c * d);
end
always @(posedge clk) begin
    pip_offset_stage_1_2 <= offset;
end
always @(posedge clk) begin
    y1 <= ((pip_a_d_stage_1_0 + pip_c_d_stage_1_1) + pip_offset_stage_1_2);
end
always @(posedge clk) begin
    pip_a_d_stage_1_3 <= (a * d);
end
always @(posedge clk) begin
    pip_c_d_stage_1_4 <= (c * d);
end
always @(posedge clk) begin
    pip_pip_a_d_stage_1_3_pip_c_d_stage_1_4_stage_2_5 <= (pip_a_d_stage_1_3 + pip_c_d_stage_1_4);
end
always @(posedge clk) begin
    pip_offset_stage_1_6 <= offset;
end
always @(posedge clk) begin
    pip_pip_offset_stage_1_6_stage_2_7 <= pip_offset_stage_1_6;
end
always @(posedge clk) begin
    y2 <= (pip_pip_a_d_stage_1_3_pip_c_d_stage_1_4_stage_2_5 + pip_pip_offset_stage_1_6_stage_2_7);
end
~~~

每個顯式括號 operand group 產生一個級數，最長內部路徑要符合
第二參數；較短的 bypass 自動補 DFF。y1/y2 的目的端 DFF 不計入。
pip 目前不自動 reset/enable，也不推測 valid 與 sideband。
內部混用 CDC sync 會報錯，避免延遲含義不明。

## 8. 顯式 latch、Clock Gate

[latch.cv](../examples/latch.cv#L7-L9)

~~~verilog
y.latch.d = sel ? data : y;
reg [7:0] a @(posedge clk);
a.d = y.latch.q;
~~~

[latch.v](../generated/latch.v#L8-L14)

~~~verilog
reg [7:0] y_latch_q;
always @* begin
    if (sel) y_latch_q = data;
end
always @(posedge clk) begin
    a <= y_latch_q;
end
~~~

唯一一般 latch 的產生方式是顯式要求它。

[clock_gate.cv](../examples/clock_gate.cv#L9-L12)

~~~verilog
reg a @(posedge clk.gt(enable));
reg b @(posedge clk.gt(remote_enable.sync));
a.d = !a.q;
b.d = !b.q;
~~~

[clock_gate.v](../generated/clock_gate.v#L10-L30)

~~~verilog
wire clk_gt_enable;
reg clk_gt_enable_enable_latched;
wire clk_gt_remote_enable_sync;
reg clk_gt_remote_enable_sync_enable_latched;
(* ASYNC_REG = "TRUE" *) reg remote_enable_sync_1;
(* ASYNC_REG = "TRUE" *) reg remote_enable_sync_2;
(* ASYNC_REG = "TRUE" *) reg remote_enable_sync_3;
assign clk_gt_enable = clk & clk_gt_enable_enable_latched;
assign clk_gt_remote_enable_sync = clk & clk_gt_remote_enable_sync_enable_latched;
always @* begin
    if (!clk) clk_gt_enable_enable_latched = enable;
end
always @* begin
    if (!clk) clk_gt_remote_enable_sync_enable_latched = remote_enable_sync_3;
end
always @(posedge clk_gt_enable) begin
    a <= (!a);
end
always @(posedge clk_gt_remote_enable_sync) begin
    b <= (!b);
end
~~~

remote enable 對**未 gate 的原始 clock** 同步。只允許具名一位元
enable 或 inline .sync，組合邏輯先定義 wire。通用 latch+AND
是功能轉譯，不保證 mapping 為 ICG cell；需確認生成時脈、clock-gating
timing、scan/test enable 與停鐘 reset。

## 9. 陣列、綁線與顯式 CDC

[async_fifo.cv](../examples/async_fifo.cv#L100-L105)

~~~verilog
reg [7:0] buffer {8} @(posedge wr_clk);
reg [7:0] rd_data @(posedge rd_clk);

if (wr_take) begin
    buffer.d[waddr][7:0] = din;
end
~~~

[async_fifo.v](../generated/async_fifo.v#L260-L279)

~~~verilog
reg [7:0] buffer_q_word_0;
reg [7:0] buffer_q_word_1;
reg [7:0] buffer_q_word_2;
reg [7:0] buffer_q_word_3;
reg [7:0] buffer_q_word_4;
reg [7:0] buffer_q_word_5;
reg [7:0] buffer_q_word_6;
reg [7:0] buffer_q_word_7;
always @(posedge wr_clk) begin
    if (wr_take) begin
        if (waddr == 3'd0) buffer_q_word_0[7:0] <= din;
        if (waddr == 3'd1) buffer_q_word_1[7:0] <= din;
        if (waddr == 3'd2) buffer_q_word_2[7:0] <= din;
        if (waddr == 3'd3) buffer_q_word_3[7:0] <= din;
        if (waddr == 3'd4) buffer_q_word_4[7:0] <= din;
        if (waddr == 3'd5) buffer_q_word_5[7:0] <= din;
        if (waddr == 3'd6) buffer_q_word_6[7:0] <= din;
        if (waddr == 3'd7) buffer_q_word_7[7:0] <= din;
    end
end
~~~

完整指定 word 和 bit 範圍，read 同樣用 buffer.q[word][hi:lo]。
可結合原有 concat，例如 {8'b0, data}。
沒有 memory 關鍵字；此版本展開為 DFF banks 及 read mux，
不保證 RAM inference。動態地址精確位寬、陣列深度為 2 的冪次。

[async_fifo.cv](../examples/async_fifo.cv#L107-L110)

~~~verilog
if (rd_rst_busy)
    rd_data.d = 8'd0;
else if_cdc (rd_take) begin
    rd_data.d = buffer.q[raddr][7:0];
~~~

[async_fifo.v](../generated/async_fifo.v#L280-L288)

~~~verilog
always @(posedge rd_clk) begin
    if (rd_rst_busy) begin
        rd_data <= 8'd0;
    end else begin
        if (rd_take) begin
            rd_data <= (((raddr & 3'd4) != 3'd0) ? (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ? buffer_q_word_7[7:0] : buffer_q_word_6[7:0]) : (((raddr & 3'd1) != 3'd0) ? buffer_q_word_5[7:0] : buffer_q_word_4[7:0])) : (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ? buffer_q_word_3[7:0] : buffer_q_word_2[7:0]) : (((raddr & 3'd1) != 3'd0) ? buffer_q_word_1[7:0] : buffer_q_word_0[7:0])));
        end
    end
end
~~~

<a id="cdc-branches"></a>
### 0.3.1 的跨域分支範圍

只有 `if_cdc`、`else if_cdc` 和 `else_cdc` 可在各自的分支內明示跨域讀取暫存器。進入內層條件就重新判定。一般 `if`、`else if`、`else` 即使位於已標記的外層，仍會拒絕未同步的跨域資料。

條件本身一律依目的時脈域檢查。`else_cdc` 不接條件。若仍有條件，使用 `else if_cdc (條件)`。重置之後的分支與 FSM 轉移動作也遵循同一規則。即使已標記，跨域來源仍須為明示的暫存器 `.q`，目的須為 DFF，且位寬必須相符。

[cdc_branches.cv](../tutorial/cdc_branches.cv#L20-L28)

~~~verilog
if_cdc (take) begin
    a.d = held.q + 8'd1;
    if (clear) b.d = 8'd0;
    else b.d = local_data;
end else if (clear) begin
    a.d = 8'd0;
end else_cdc begin
    a.d = backup.q;
end
~~~

第一個 `a` 的賦值可以讀取 `held.q`。若把內層 `else` 的 `local_data` 改為 `held.q`，會得到 `error[CDC]`。最後的 `a` 賦值在 `!(take) && !(clear)` 下可跨域。舊版若依賴外層許可，需要在實際傳輸的分支重新標記，或採用合適的同步協定。

JSON 沿用 `if_cdc` 陣列名稱。每筆資料增加 `branch`，其值為 `if_cdc` 或 `else_cdc`，並保留完整條件路徑。SDC 模板會標明分支，需另外填寫映射後的腳位與週期。標記不會插入同步器，也不保證協定安全、資料穩定、順序或 MTBF。另見 [FIFO 範例](../examples/async_fifo.cv)。

### 整批寫入與錯誤提示

名稱後的 `{N}` 是字數，限一維、深度為 2 到 1024 的二次冪。只允許在寫入端以 `[:]` 選取所有字，必須指定完整位元範圍並提供等寬常數，不能用在標記跨域的分支。整批寫入達 256 位元時會發出 `W_ARRAY_FANOUT`。同一控制區塊可寫入互不重疊的字或位元。動態位址可能與任何字重疊。不同區塊可以各自擁有互不重疊的常數字索引。動態或整批寫入保留整個陣列的驅動權。

把 [controls.cv](../tutorial/controls.cv) 的 `[:]` 改成 `[*]` 即可重現下列診斷。每則錯誤最多列出三個建議，按優先順序排列。

~~~text
error[ARRAY_SELECTOR]: invalid index or bit selector
 --> build/bad-selector.cv:16:14
  |
16 |         rf.d[*][7:0] = 8'd0;
  |              ^
  = help: use [address][hi:lo] for one array element
  = help: use .d[:][hi:lo] for all elements on write
  = help: use [hi:lo] for a packed bit range
~~~

## 10. Inout、Instance、外部 Verilog IP

[i2c_master.cv](../examples/i2c_master.cv#L42-L43)

~~~verilog
scl.o = scl_low.q ? 1'b0 : 1'bz;
sda.o = sda_low.q ? 1'b0 : 1'bz;
~~~

[i2c_master.v](../generated/i2c_master.v#L61-L62)

~~~verilog
assign scl = (scl_low ? 1'b0 : 1'bz);
assign sda = (sda_low ? 1'b0 : 1'bz);
~~~

Named pin 如 Verilog，output 必須在 pin 內接收宣告，input 可使用合法算式。

[instance.cv](../examples/instance.cv#L18-L23)

~~~verilog
child u_alu (
    .clk(clkb),
    .a(data + flag.sync(3)),
    .b(16'd1),
    .result(wire [15:0] result)
);
~~~

[instance.v](../generated/instance.v#L20-L28)

~~~verilog
(* ASYNC_REG = "TRUE" *) reg flag_sync_1;
(* ASYNC_REG = "TRUE" *) reg flag_sync_2;
(* ASYNC_REG = "TRUE" *) reg flag_sync_3;
child u_alu (.clk(clkb), .a((data + flag_sync_3)), .b(16'd1), .result(result));
always @(posedge clkb) begin
    flag_sync_1 <= flag;
    flag_sync_2 <= flag_sync_1;
    flag_sync_3 <= flag_sync_2;
end
~~~

Instance 一律檢查方向、位寬和 formal clock 到 actual clock 的映射。
對外部 IP 使用一份 extern module 的 metadata 宣告，實際 Verilog 另行編譯。
外部 output 接收線須先標註時脈域，才能作為邏輯運算元。輸入 pad 透過 `.i.sync` 取樣。

[external_ip.cv](../examples/external_ip.cv#L1-L27)

~~~verilog
// Only an interface contract: the Verilog implementation is supplied separately.
extern module clock_source(
    inclk source;
    inrst rst;
    outclk generated_clk;
    outrst reset_out;
    output status;
);

module external_ip(
    inclk clk;
    inrst rst;
    output ready.q;
);
    clock_source u_source (
        .source(clk),
        .rst(rst),
        .generated_clk(setclk slow),
        .reset_out(wirerst child_rst),
        .status(wire status @(posedge slow))
    );
    reg ready @(posedge slow);
    if (child_rst.sync(3))
        ready.d = 1'b0;
    else
        ready.d = status;
endmodule
~~~

轉譯得到普通 instance 與 slow/child_rst/status wire，不生成另一個 ip module。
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
具名參數特化（輸出 localparam）。不提供 signed、
任意程序迴圈、generate、任意 RAM inference 或 Verilog 原碼 parser。
詳見[驗證與限制](verification.zh-TW.md)。
