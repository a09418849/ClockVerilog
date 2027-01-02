# ClockVerilog 詳細語法參考（繁體中文）

[English](language.en.md) · **繁體中文**

版本 0.7.0。程式片段均連回已編譯的原始碼或實際輸出的 RTL。實際 Rust 編譯產物可參考
[計數器 RTL](../generated/quickstart.v) 與非同步 FIFO 的
[RTL](../generated/async_fifo.v)、[Yosys JSON](../generated/async_fifo.json)、
[SDC 模板](../generated/async_fifo.sdc)。執行 `python3 scripts/verify.py --with-yosys`
可重新產生[全部輸出](../generated/)。

<a id="diagnostics"></a>
## 編譯器可以告訴你什麼

[握手取樣](#acceptance) · [重置選擇](#reset-choice) · [同步器分群](#distribution) · [跨域分支](#cdc-branches) · [九個設計審查案例](intent.zh-TW.md#review)

時脈域註記描述訊號屬於哪個時脈域。在一般輸入或 `wire` 上寫 `@(posedge clk)`，光靠這個註記不會產生儲存元件。暫存器計算 `.d` 時，`.q` 代表有效邊緣前的值。同一邊緣的所有更新都讀取舊 Q，即使原始碼先寫了另一個暫存器，後面的運算仍讀到它的舊值。

| 診斷代碼 | 發生原因 | 建議處理 |
|---|---|---|
| `MULTIDRIVER` | 兩個獨立控制區塊更新同一暫存器，或同一路徑重複寫入重疊位元。 | 整合成一個判斷結構。明訂同拍請求的優先順序，若兩筆都要處理就保留兩筆。 |
| `W_TRUNCATE` | 一般賦值會捨棄超出目的位寬的高位。 | 核對資料與旗標的總寬度及順序。九位元寫入八位元會丟掉第 8 位。 |
| `SYNC_ALIAS` | 只把同步結果改名寫入 wire 或 DFF，外面加單項串接也一樣。 | 在條件或真正的運算中直接使用同步結果。子模組的輸入埠也可以直接使用。 |
| `GROUP_SOURCE` | 分群沒有緊接明寫級數的 `.sync(n)`。 | 移除一般邏輯上的分群。只有允許獨立取樣時才分開同步鏈。 |
| `CDC_BUS` / `W_MULTIBIT_LANES` | 整條匯流排直接跨域同步會被拒絕。拆成逐位同步可能通過但產生警告。 | 選擇[傳輸協定](intent.zh-TW.md#review)，檢查位元重新匯合的行為。警告僅涵蓋編譯器能辨認出同源的位元。 |
| `RAW_RESET` / `RESET_FORCE` | 直接讀取重置型別的訊號，或在一般資料運算中使用 `.force`。 | 一起確認[重置來源與觸發事件](#reset-choice)。 |
| `CDC` / `CDC_SOURCE` / `CDC_WIDTH` | 跨域讀取未獲允許、標記分支讀取的跨域來源未經暫存，或傳輸位寬不符。 | 逐項檢查實際分支、目的域條件、`.q` 來源與目的位寬。 |

只有警告時仍會輸出。出錯時停止產生檔案，磁碟上可能留著上次的結果。請先確認編譯成功，再使用該次輸出。即使沒有警告，編譯器也無法推斷哪一位代表行尾，或某個協定是否要求回覆。

## 同步器可見性與編譯期展開

- `{en.sync(3)}` 和 `{1{en.sync(3)}}` 仍然只取用同一個同步器輸出，拿來另取別名會觸發 `SYNC_ALIAS`。真正的多項串接可以使用。[打包範例](../tutorial/packing.cv) 以九位元接收 `{8'b0,en.sync(3)}`。若左側只有一位元，高八位會被截掉，並出現 `W_TRUNCATE`。對於特定與 0 或 1 運算後值不變的單位元寫法，會追蹤同步器來源並提出 `W_SYNC_TRANSPARENT`，保留原本的四態運算。
- 明確宣告 wire 或 reg。語言不提供 enum 和 struct 型別。[常數查表](../displayport/sdp.cv) 使用 localparam，單筆位寬須明訂為 1 至 128，筆數為 2 至 1024 的二次冪。必須提供剛好相符的已知、等寬常數字面值，最右邊一筆索引為 0。以 `coeff[index]` 讀取，時脈域取自位址。後端輸出帶未知預設值的 Verilog 組合函式，位址負載按查表埠計算，映射後須另查扇出。
- [具名參數特化](../displayport/video.cv) 先在上層求出覆寫值，再重新計算下層常數，檢查連接埠位寬、時脈域及負載。相同參數組合會共用 RTL。未知或重複參數、遞迴實例、執行期數值、覆寫 localparam 或 extern 都會失敗。建議明確指定頂層名稱，避免依賴編譯器自動產生的特化後綴。
- 動態陣列讀取按每層多工器計算位址負載。讀取 16 筆八位元資料，從最低位到最高位依序為 64、32、16、8。動態寫入也計入位址比較及資料分送。估算會排除串接兩側可證明對齊且相同的欄位。每個模組只列一條最長的具名多工路徑。

## 參數與時脈轉送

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

**級數和共用的關係**　在 [groups.cv](../showcase/groups.cv) 把 `"west"` 改成 `"east"`，會得到一條三級鏈。若第二處改用 `.sync(4).group("east")`，會得到一條四級鏈，兩處分別讀取第三、第四級。兩者可能相差一拍。要同拍決策，必須讀同一級。不同來源即使群名相同，資料仍各自獨立。

**預設級數會影響硬體**　使用 `-s 4` 時，[quickstart.cv](../examples/quickstart.cv) 的 `rst.sync` 會產生四級。這時若明寫三級跨域同步，就會得到 `SYNC_MIN`。同一時脈域的 `.sync(1)` 是延遲一個邊緣，沒有跨域時序例外。`-f` 只改變警告門檻。

### Verilog 屬性

Verilog-2001 屬性用來提示工具。跨域同步級使用 `ASYNC_REG="TRUE"`，狀態暫存器使用 `fsm_encoding="none"`。工具可能忽略這些提示，必要時可用 `--no-attributes`。請檢查映射結果。

分群的雙子模組範例在有、無屬性兩種模式下，均通過 Icarus Verilog-2001 解析與 Yosys 0.52 的 XC7、iCE40 合成測試。測試無法證明實體同步鏈保留或時序收斂。

另見 [0.7.0 逐項診斷](analysis.zh-TW.md) 與 [LSP](lsp.zh-TW.md)。省略同步級數會收到 `W_SYNC_IMPLICIT`。重新組合完整向量再比對時，混級會觸發 `CDC_VECTOR_STAGE`。單獨同步同源的多個位元仍需審查偏斜。

## 1. 模組、連接埠與組合邏輯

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

## 2. 暫存器的讀寫與保持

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

對暫存器 `q` 而言，`q.d` 只可寫，`q.q` 只可讀。未執行寫入時，暫存器保持原值，不會產生鎖存器。互斥分支可以更新同一個暫存器。在同一條執行路徑重複寫入重疊位元，或從兩個獨立控制區塊驅動同一暫存器，都會報錯。

當同一個 `if` 結構更新不同時脈域的暫存器時，編譯器會依每個目的端分別檢查條件和資料。不可寫入一般輸入埠，也不能使用尚未定義的 `wire`。

## 3. 時脈域繼承與跨域傳輸

時脈域同時看時脈和取樣邊緣。即使是同一個時脈，上升緣與下降緣仍屬於不同域。常數不帶時脈域。一般 `wire` 會從運算元繼承唯一可推導的時脈域。

下例 `combined` 的兩個來源都經過同步，無法單靠來源推導目的域，所以要明寫 `@(posedge clk_a)`。暫存器輸入、FSM 轉移條件及已知時脈的子模組輸入埠可提供目的域。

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

## 4. 重置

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

在事件列表中明寫重置邊緣會要求 RTL 具備非同步重置行為。最外層重置條件須符合相同來源和極性，並以常數完整重置暫存器。實際元件由實作工具選擇。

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

重置先經時脈取樣，停鐘時無法立即生效。每個時脈域要各自同步，並遵守該模組的重置脈寬、時脈啟動與握手要求。只延長重置時間仍需檢查跨重置域的風險。

<a id="reset-choice"></a>
### 重置在哪一拍生效？

分開選擇重置信號的傳遞路徑和暫存器的觸發事件。假設原本沒有重置、同步鏈已穩定，外部重置在 `clk` 停止期間完成一次由低到高再回低的脈衝。[直連範例](../tutorial/controls.cv)使用同樣原理的低有效寫法。

| 宣告與條件 | 暫存器或 FSM 事件 | 停鐘期間的完整脈衝 | 若保持重置直到時脈恢復 |
|---|---|---|---|
| `input rst @(posedge clk)` 搭配 `if (rst)` | `posedge clk` | 未取到 | 第一個上升緣取樣本域控制訊號 |
| `inrst rst` 搭配 `if (rst.sync(3))` | `posedge clk` | 未取到 | 第 4 個上升緣讀到末級的新值 |
| `inrst rst` 搭配 `if (rst.sync(3))` | `posedge clk or posedge rst` | 未取到 | 第 3 個上升緣後，由 **`rst_sync_3`** 上升觸發 |
| `inrst rst` 搭配 `if (rst.force)` | `posedge clk` | 未取到 | 第一個上升緣直接取樣原始準位 |
| `inrst rst` 搭配 `if (rst.force)` | `posedge clk or posedge rst` | 原始上升緣立即觸發 | 重置有效期間保持重置 |

查看 [reset_modes.v](../generated/reset_modes.v#L18-L34)，非同步事件接的是**最後一級取樣結果**。從第一次穩定取到高準位的上升緣算第 1 拍。第 3 拍，時脈驅動的邏輯先讀到末級舊值，接著末級才更新。末級的上升緣觸發非同步端，只有時脈事件的端點則在第 4 拍讀到新值。重置穩定解除後，若 enable 保持有效，兩端都能在解除後的第 4 個上升緣載入資料。[逐拍測試](../tests/tb_reset_edges.v)驗證理想 RTL 行為，實際硬體在取樣邊緣附近的變化仍要另做時序分析。

一般輸入適合已經同步到宣告時脈域的控制訊號。將外部重置改標成一般輸入會隱藏它的時序要求。停鐘時模組若視為無效，請明訂重置要維持多久，以及恢復後何時才能送請求。需要立即重置時，請審查直連路徑、極性、最短脈寬與解除時序。同步清空操作應與非同步重置分開。清除 FIFO 的有效狀態可以捨棄舊資料，但儲存位元仍可能保留原值。

### 直連重置

[停鐘測試](../tests/tb_controls.v) 使用[直連範例](../tutorial/controls.cv)。`.force` 只可用於最外層重置條件或 `statrst`，低有效時加 `!`。來源必須是重置信號。只有宣告相符的非同步邊緣時，停鐘期間才會立即重置。若只有時脈事件，仍須等時脈取樣。

同一重置條件的同類端點共用一則 `W_RESET_FORCE`，每個目標都會記入原生清單的 `reset_connections` 或選用網表的 `clockverilog.reset_connections`。[SDC](../tutorial/controls.sdc) 保留同步路徑的建立與保持檢查，以及非同步路徑的恢復與移除檢查。確認輸入時序、極性及解除方式後，才將各個 `CV_FORCE_*_REVIEWED` 填為 1。這些欄位只記錄人工確認，不會自動建立時序例外。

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

<a id="acceptance"></a>
### 在握手當拍保存資料

傳送端完成握手後就可以改變輸入。這個範例只有一個時脈，`link_up` 已屬於本域。連線不可用時不接受新請求。已接受的回應即使中途斷線也要保留，直到對方取走。重置會取消未完成的工作。重置及同步鏈啟動期間請暫停送出請求。

[request_slot.cv](../tutorial/request_slot.cv#L13-L27)

~~~verilog
reg [8:0] response @(posedge clk);
fsm slot @(posedge clk) begin
    wire req_ready = (slot.cur == EMPTY) && link_up && !rst.sync(3);
    wire rsp_valid = (slot.cur == FULL) && !rst.sync(3);
    statrst rst.sync(3) -> EMPTY;
    case EMPTY ('b0) begin
        if (req_valid && req_ready) -> FULL begin
            response.d = {req_last, req_data};
        end
    end
    case FULL ('b1) begin
        if (rsp_valid && rsp_ready) -> EMPTY;
    end
    default : EMPTY;
endfsm
~~~

用**邊緣前**的 `req_ready` 和 `rsp_valid` 搭配另一端的訊號判斷握手，並在**邊緣後**檢查暫存結果。回應格式為 `{行尾, 資料位元組}`，只在 `rsp_valid` 有效時讀取。

| 上升緣 | 邊緣前的輸入 | 握手情況 | 邊緣後的狀態與輸出 |
|---|---|---|---|
| k−1 | 連線不可用，請求有效，行尾為 1，資料為 `0x4B` | `req_ready=0`，尚未受理 | EMPTY，回應無效 |
| k | 連線恢復，請求保持不變 | 接受請求 | FULL，回應有效，值為 `0x14B` |
| k+1 | 斷線，請求撤除，資料改成 `0x27`，行尾改為 0，`rsp_ready=0` | 停等 | FULL，回應仍為 `0x14B` |
| k+2 | 連線可用，`rsp_ready=1` | 取走回應 | EMPTY，回應無效 |

`req_ready` 與資料寫入共用同一套受理條件。若只在狀態轉移時檢查 `link_up`，傳送端會以為握手成功，接收端卻沒記下請求。若移到 FULL 才擷取，就可能讀到下一筆輸入。FULL 中省略資料寫入，暫存器會保持上一筆。[測試台](../tests/tb_request_slot.v)用 `0x4B` 和 `0x27` 區分這些行為。

這個緩衝器在回應被取走的邊緣無法同時補入新請求。持續傳送且沒有停等時，每兩拍可受理一筆。若要求每拍一筆，必須明寫同拍取出與補入的行為。[onehot 範例](../examples/onehot.cv)刻意在 `finish` 讀取**第二個**運算元，兩次取樣各有不同的用途。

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

下例偵測上升緣後產生持續三拍的脈衝。
[events.v](../generated/events.v#L106-L110)

~~~verilog
assign src_rise_rise_pulse_3_hit = !(rst_sync_3) && (src_rise_rise_pulse_3_remaining == 2'd0) &&
    !src_rise_rise_pulse_3_pending && (src_rise_rise_pulse_3_valid && (src_rise & ~src_rise_rise_pulse_3_prev));
assign src_rise_rise_pulse_3_fire = !(rst_sync_3) && (src_rise_rise_pulse_3_remaining == 2'd0) &&
    !src_rise_rise_pulse_3_gap && (src_rise_rise_pulse_3_pending || src_rise_rise_pulse_3_hit);
assign src_rise_rise_pulse_3 = !(rst_sync_3) && ((src_rise_rise_pulse_3_remaining != 2'd0) || src_rise_rise_pulse_3_fire);
~~~

每組不同的時序條件有自己的偵測和計數邏輯。編譯器會檢查自動產生的名稱是否與使用者宣告衝突。完整範例見 [events.cv](../examples/events.cv)。

## 7. Pipeline 明確切分

編譯器先檢查管線內部運算的自然位寬，再對照外層運算和目的端所需的位寬。切點或旁路暫存可能改變結果時會報 `PIP_WIDTH`。請明寫補零，或用窄線路指定截位。若只有目的端受條件控制，編譯器以 `W_PIP_ENABLE` 提醒內部仍會前進。詳見[位寬與停等模擬](analysis.zh-TW.md#pipeline)。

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
`pip` 的內部暫存器沒有自動重置或致能。只讓目的暫存器保持，內部各級仍會前進。若 k+2 拍的結果來自第 k 拍，搭配的有效位、標籤與行尾也要來自第 k 拍。確認接收端能接收，或另外安排緩衝。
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

[async_fifo.v](../generated/async_fifo.v#L280-L291)

~~~verilog
always @(posedge rd_clk) begin
    if (rd_rst_busy) begin
        rd_data <= 8'd0;
    end else begin
        if (rd_take) begin
            rd_data <= (((raddr & 3'd4) != 3'd0) ? (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ?
    buffer_q_word_7[7:0] : buffer_q_word_6[7:0]) : (((raddr & 3'd1) != 3'd0) ? buffer_q_word_5[7:0] : buffer_q_word_4[7:0])) :
    (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ? buffer_q_word_3[7:0] : buffer_q_word_2[7:0]) : (((raddr & 3'd1) !=
    3'd0) ? buffer_q_word_1[7:0] : buffer_q_word_0[7:0])));
        end
    end
end
~~~

<a id="cdc-branches"></a>
### 跨域分支範圍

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

第一個 `a` 的賦值可以讀取 `held.q`。若把內層 `else` 的 `local_data` 改為 `held.q`，會得到 `error[CDC]`。最後的 `a` 賦值在 `!(take) && !(clear)` 下可跨域。一般的 `else if (clear)` 也會拒絕跨域讀取。請先確認傳輸協定，再標記真正的擷取分支。此語法範例的 `held.d = payload` 每個來源邊緣都會更新，呼叫端須在擷取期間保持資料穩定。若交易尚未完成，就要讓來源資料保持到確認回傳。

JSON 沿用 `if_cdc` 陣列名稱。每筆資料增加 `branch`，其值為 `if_cdc` 或 `else_cdc`，並保留完整條件路徑。SDC 模板會標明分支，需另外填寫映射後的腳位與週期。標記不會插入同步器，也不保證協定安全、資料穩定、順序或 MTBF。另見 [FIFO 範例](../examples/async_fifo.cv)。

`W_CDC_DECLARED` 提醒你有一條明示的跨域路徑要審查。`W_CDC_UNUSED` 表示該標記在對應目標上沒有實際跨域。先使用一般分支。要加標記前，先找出來源暫存器、本域擷取條件、來源保持時間，以及允許再寫入的確認訊號或 FIFO 規則。來自其他時脈域的條件仍需先轉成目的域可用的訊號。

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
`--sdc` 產生需要補齊的範本。時脈週期、第一級 D 腳位、跨域資料起訖點和審查欄位缺一就停止。一般單位元跨域同步僅對第一級 D 套用例外。索引位元保留路徑，請核對來源、最大延遲與位元間偏斜。跨域分支不再自動設定多週期路徑。衍生時脈、輸入輸出延遲及實體約束須手動補齊。詳見[時序審查](analysis.zh-TW.md#sdc)。

目前為 unsigned、靜態位寬及 range、常數運算（含 $clog2）、
具名參數特化（輸出 localparam）。不提供 signed、
任意程序迴圈、generate、任意 RAM inference 或 Verilog 原碼 parser。
詳見[驗證與限制](verification.zh-TW.md)。
