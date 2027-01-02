# ClockVerilog Rust 版

[English](README.md) · **繁體中文**

Rust 版編譯器會檢查 ClockVerilog 原始碼，並輸出 Verilog-2001、SDC 約束模板與 JSON 時脈域資訊。這個目錄可獨立使用。

**0.7.0** 新增獨立的 Rust 語言伺服器。編譯器會攔下可能遺失高位元的管線切點，以及同一完整向量混用不同同步級再比對的情況。升級時請重新產生 SDC，逐位同步的指標與跨域資料需要單獨審查。

[新版檢查、FIFO 和位元視窗](docs/analysis.zh-TW.md) · [編輯器安裝與使用](docs/lsp.zh-TW.md) · [測試與限制](docs/verification.zh-TW.md)

## 快速開始

請安裝 Rust 1.75 以上與 Cargo。編譯器僅使用標準函式庫，可離線建置。Windows 的執行檔為 `target/release/clockverilog.exe`。在本目錄執行以下指令。

```sh
cargo run --locked --offline -- --demo
cargo build --release --locked --offline
mkdir -p build
./target/release/clockverilog examples/quickstart.cv -o build/counter.v
./target/release/clockverilog examples/async_fifo.cv --check
./target/release/clockverilog examples/async_fifo.cv --top async_fifo \
  -o build/async_fifo.v --sdc build/async_fifo.sdc \
  --manifest build/async_fifo.json
./target/release/clockverilog --help
```

## 從編譯結果讀懂時序

執行 `cargo run --offline --locked -- tutorial/request_slot.cv`，找出 `req_ready` 的組合條件與 `response` 唯一的寫入位置。輸入的 `@(posedge clk)` 標示所屬時脈域，要保存請求，還要明寫暫存器更新。對照[握手逐拍圖解](docs/language.zh-TW.md#acceptance)、[可執行測試](docs/verification.zh-TW.md#timing-examples)與[九個審查案例](docs/intent.zh-TW.md#review)。

`--check` 通過只代表原始碼符合編譯器的檢查規則。請先讀警告，再確認資料有效時機、跨域協定和[停鐘重置](docs/language.zh-TW.md#reset-choice)。更改 `-s` 可能改變省略級數的同步鏈長度，`-f` 只改警告門檻。

## 獨立同步鏈

只有明寫級數的 `.sync(n)` 能接 `.group("群名")`。各群從原始訊號開始獨立取樣，同一模組內，來源、位寬、目的時脈與邊緣、群名相同時會共用一條鏈。級數不同會取用不同級的輸出。[兩群範例](showcase/groups.cv) 產生六個同步暫存器，可直接查看[編譯出的 RTL](showcase/groups.v) 與 [SDC 模板](showcase/groups.sdc)。

**只有能接受不同拍看到變化的使用端才適合分群。** 必須同拍決策或解除重置時，請共用同一條鏈的同一級。編譯器會警告多條獨立跨域同步鏈的風險。合成器仍可能合併等價暫存器，請參閱[分群規則與升級說明](docs/language.zh-TW.md#distribution)。

`-f N` 預設為 32。每個來源的 RTL 估算負載超過 N 時，`W_FANOUT` 會列出位置與各處負載。只有同步器的扇出警告會標示群組並提示分群。改動門檻不改變 RTL 或時序約束。只有警告時照常輸出，`--check` 不寫檔。

編譯器會在可辨識的宣告、控制區塊、模組或檔案邊界繼續檢查。出錯時會回傳非零退出碼，保留既有檔案。單一條件區塊或 FSM 可能只列出第一個錯誤。缺少結束標記時，可能跳過部分內容。修正後請重新檢查完整設計。

## 編譯檢查與影像範例

單項串接無法替同步器另取別名。真正的[九位元串接](tutorial/packing.cv)可以編譯。動態陣列位址納入扇出檢查，互不重疊的常數字可分別驅動，並支援常數查表與具名實例參數。詳見[語言說明](docs/language.zh-TW.md)。

[雙通道 DisplayPort 實驗](displayport/README.zh-TW.md)在四個時脈下逐一核對兩幀 720p，共 1,843,200 個像素。上游比對涵蓋編解碼、擾碼及 SDP 同位元。完整鏈路互通、實體層及板卡仍待驗證。從 Rust 目錄執行以下指令即可檢查全部模組。

```sh
cargo run --locked --offline -- displayport/*.cv --check --top dp_demo
```

## 設計與審查

先描述可以觀察的時序行為，再決定資料重置、延遲與跨域策略。用 `pip()` 的括號指定暫存位置，第二個引數檢查最長內部級數，旁路運算元自動對齊。 [設計意圖、同步器與原始 Verilog 對照](docs/intent.zh-TW.md)

```sh
cargo run --locked --offline -- examples/pipeline.cv
cargo run --locked --offline -- tutorial/guard.cv --check
```

[寬選擇器範例](tutorial/sync_load.cv) 有兩處 65 位元操作，共用的同步器 Q 端估算負載為 130。

## 跨域分支範圍

只有 `if_cdc`、`else if_cdc` 和 `else_cdc` 可在各自的分支內明示跨域讀取暫存器。進入內層條件就重新判定。一般 `if`、`else if`、`else` 即使位於已標記的外層，仍會拒絕未同步的跨域資料。 [可編譯範例](tutorial/cdc_branches.cv) · [分支規則](docs/language.zh-TW.md#cdc-branches)

```sh
cargo run --locked --offline -- tutorial/cdc_branches.cv --check
```

<a id="limits"></a>
## RTL 負載限制與分群

[五組原創電路前後對照與實測](docs/optimization.zh-TW.md) · [分群語意及可攜性](docs/language.zh-TW.md#distribution)

每個子模組的控制條件影響 64 位元，兩個重置群組都超過預設的 32。使用 SDC 前須逐一核對兩群第一級的 D 腳。

```sh
./target/release/clockverilog showcase/leaf.cv showcase/top.cv --check
./target/release/clockverilog showcase/leaf.cv showcase/top.cv --top top -p clk=10 -o build/top.v --sdc build/top.sdc --manifest build/top.json
```

| 選項 | 用途 |
|---|---|
| `--demo` | 不需輸入檔即可編譯內建計數器 |
| `-f N` | 估算負載超過 N 時警告並列出使用位置，預設 32 |
| `-i N` | 縮減與比較運算的運算元位數達 N 時警告，預設 32 |
| `-d N` / `-l N` | 線路連續選擇或陣列讀取層數／運算式相依層數達 N 時警告，預設 3／32 |
| `-s N` | 同步鏈最少級數，範圍 2–64，預設 3 |
| `--source-comments` | 在 RTL 區塊前標示輸入檔序號、行號及位元組欄位 |
| `--no-attributes` | 移除 RTL 中的 FSM 與同步器屬性 |
| `-p CLOCK=PERIOD` | 在 SDC 填入頂層時脈正週期，多個時脈可重複指定 |

重現舊版測試時，`apb_master`、`apb_onehot`、`i2c_master` 使用 `-f 256`，`tutorial/controls.cv` 使用 `-f 64`，`tutorial/bank32.cv` 使用 `-f 1024`。這些較寬的範例預設會觸發扇出警告。調整限制不會修復電路，請先檢查實際負載。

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

透過 `.d` 指定暫存器下一個值，透過 `.q` 讀取目前的值。編譯器會推導組合訊號的時脈域。單一位元的準位訊號跨域時，在使用位置寫出同步鏈，例如 `a.d = data + remote.q.sync(3);`。單純替同步結果設定別名會觸發 `SYNC_ALIAS`。多位元跨域需搭配傳輸協定，編譯器會記錄明示的跨域傳輸供審查。

## 明確指定狀態編碼

```verilog
module onehot_controller(
    inclk clk;
    inrst rst;
    input start @(posedge clk);
    input finish @(posedge clk);
    input cancel @(posedge clk);
    input consume @(posedge clk);
    input [7:0] data @(posedge clk);
    output ready;
    output busy;
    output valid;
    output result.q;
);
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
endmodule
```

狀態機使用程式指定的編碼，預設轉移會回到 `IDLE`。[完整獨熱編碼範例](examples/onehot.cv)

<a id="v020"></a>

## 0.2.0 遷移與新語法

- 將原本分開的 FSM 宣告與內容合併。時脈事件後直接接 `begin`，最後寫 `endfsm`。使用到的訊號要先定義。狀態名稱只在所屬 FSM 內可見。相同事件的狀態轉移和資料更新共用一個 `case`，同一分支的條件只判斷一次。
- 陣列名稱後用 `{4}` 表示四個字，索引從 0 到 3。只支援一維，深度為 2 至 1024 的二次冪。`rf.d[:][7:0]` 可把相同的 8 位元常數寫進所有字。讀取時要指定單一位址。
- 單層 `?:` 可保留。巢狀選擇請改用有明確優先順序的時序分支，或先解出互斥的控制訊號。資料延伸使用串接與重複，歸約運算的輸入仍須遵守時脈域規則。
- `rst.sync` 需要時脈取樣。下例的 `!rst_n.force` 直接使用低有效重置，編譯器會合併同條件的 `W_RESET_FORCE` 警告。停鐘時只有宣告了重置邊緣的 `mode` 立即重置，`sampled` 和 `rf` 等待下一個時脈上升緣。使用前應確認重置解除時序。

32 × 32 位元陣列的完整寫法見 [bank32.cv](tutorial/bank32.cv) 與[編譯結果](tutorial/bank32.v)。

[原始碼](tutorial/controls.cv) · [Verilog](tutorial/controls.v) · [JSON](tutorial/controls.json) · [SDC](tutorial/controls.sdc) · [測試平台](tests/tb_controls.v)

```verilog
module controls(
    inclk clk;
    inrst rst_n;
    input we @(posedge clk);
    input [1:0] addr @(posedge clk);
    input [7:0] data @(posedge clk);
    output value;
    output flags;
    output extended;
    output active;
    output sampled.q;
);
    reg [7:0] rf {4} @(posedge clk);
    reg sampled @(posedge clk);
    if (!rst_n.force) begin
        rf.d[:][7:0] = 8'd0;
        sampled.d = 1'b0;
    end else begin
        if (we) rf.d[addr][7:0] = data;
        sampled.d = 1'b1;
    end

    wire [7:0] value = rf.q[addr][7:0];
    wire [5:0] flags = {|value, &value, ^value, ~|value, ~&value, ~^value};
    wire [15:0] extended = {{8{value[7]}}, value};

    fsm mode @(posedge clk or negedge rst_n) begin
        wire active = mode.cur == RUN;
        statrst !rst_n.force -> IDLE;
        case IDLE ('b0) begin
            if (we) -> RUN;
        end
        case RUN ('b1) begin
            if (!we) -> IDLE;
        end
        default : IDLE;
    endfsm
endmodule
```

```sh
./target/release/clockverilog tutorial/controls.cv -f 64 -o build/controls.v \
  --manifest build/controls.json --sdc build/controls.sdc
python3 scripts/verify_controls.py
```

## 命令列選項

可一次傳入一份或多份 `.cv`。編譯器會依相依關係解析模組。既有 Verilog 模組使用 `extern module` 宣告介面，模擬或合成時另行加入原始 `.v`。

| 選項 | 用途 |
| --- | --- |
| `-o FILE` | 將選定的輸出寫入檔案 |
| `--check` | 執行語法與型別檢查 |
| `--sync-min N` | 設定同步鏈的最少級數，預設為 3 |
| `--sdc FILE` | 輸出時序約束模板 |
| `--json FILE` | 以 Yosys 產生含時脈域資訊的單一網表 |
| `--manifest FILE` | 輸出時脈域與跨域資訊 |
| `--top MODULE` | 指定產生 SDC 時使用的頂層模組 |
| `--emit FORMAT` | 選擇 `verilog`、`sdc`、`json` 或 `manifest` |

## 單一 JSON 網表

`--json FILE` 可搭配 Verilog、SDC 輸出。只需 JSON 時使用 `--emit json -o FILE`。編譯器透過標準輸入將 RTL 交給 Yosys 的 `proc -noopt` 與 `write_json`，保留原生的 `creator`、`modules`、元件及連線，並在最外層加入 `clockverilog`。例如，讀取 `clockverilog.syncs` 可取得同步鏈。`extern module` 會成為黑盒子，請另外以 `read_verilog` 載入真實實作。

Yosys 0.52 的讀取器不接受布林值與 `null`。擴充欄位的 `opaque`、`cross` 使用 0 或 1，缺少的時脈域及時脈參照使用空字串。Yosys 會忽略此擴充，重新輸出時會遺失它，請保留原檔。這些欄位描述原始碼的邏輯關係，映射後的腳位仍需核對。

僅需原生時脈域資料時，可用 `--manifest FILE` 或 `--emit manifest`，不需要 Yosys。每次只能選一種 JSON 輸出。

```sh
./target/release/clockverilog examples/async_fifo.cv --json build/netlist.json -o build/async_fifo.v
yosys -p 'read_json build/netlist.json; hierarchy -check -top async_fifo; check -assert'
```

## 測試

執行 `cargo test --locked --offline` 即可測試編譯器。`python3 scripts/verify.py` 的 RTL 模擬需要 Python 3.9 以上和 Icarus Verilog。原創電路對照使用 `python3 scripts/verify_showcase.py`。只有要測試外部網表時才需在 `verify.py` 加上 `--with-yosys`。

[語法參考](docs/language.zh-TW.md) · [設計原則](docs/axioms.zh-TW.md) · [驗證與限制](docs/verification.zh-TW.md)

## 範例

每個範例都在 [generated/](generated/) 內附有 Verilog、SDC 模板與含時脈域資訊的 Yosys JSON 網表。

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
