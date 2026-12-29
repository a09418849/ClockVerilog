# ClockVerilog 雙通道 DisplayPort 實驗

[English](README.md) · **繁體中文**

這裡有 21 個 ClockVerilog 模組，包含數位發送端、接收端與可合成的四時脈自測電路。自測電路每個影像時脈處理兩個 RGB888 像素，經兩條 RBR 速率的通道傳送。測試平台會檢查每個像素、幀與行的邊界，以及部分主串流屬性。

比對基準為 [Parretto DisplayPort v2.0.1](https://github.com/Parretto/DisplayPort/tree/67d47165b0200e2ceb52d229b47c6618e1002b79)。這份實驗自行設計收發架構，沿用 ClockVerilog 專案自己的格雷碼指標 FIFO。沒有附入上游原始碼、韌體、授權金鑰、合成工具或製程庫。實測涵蓋部分功能，尚未證明整個上游專案等效或符合 DisplayPort 規範。

## 先試編譯

在 Rust 目錄使用 POSIX 相容的命令列，備妥 Rust 1.75 以上版本與系統連結器。專案已附查表資料，編譯不需要 Python。

```sh
cargo build --release --locked --offline
./target/release/clockverilog -B displayport/*.cv --check --top dp_demo
mkdir -p build/displayport
./target/release/clockverilog -B displayport/*.cv --top dp_demo \
  -o build/displayport/displayport.v --manifest build/displayport/design.json \
  --sdc build/displayport/dp_demo.sdc -p pclk=20 -p tx_clk=26.936064 \
  -p link=6.172848 -p rx_clk=26
```

扇出上限維持 32。合成時工具可能移除通用緩衝器。全套模組共留下 17 則審查警告，其中 9 則涉及查表深度，另外選擇鏈、寬比較、格雷碼指標和明示跨域資料各 2 則。每個 FIFO 實例有兩組受讀取條件保護的資料陣列，頂層 SDC 列出共四組跨域路徑。時序分析前必須補上實際映射的端點、格雷碼偏斜及資料穩定時間約束，並檢查合成後的負載和查表路徑時序。

## 重跑測試

第一行需有 Python 3.9 以上版本和 Icarus Verilog。其他選項需要另行安裝對應工具。最後一行要提供有權使用的上游原始碼目錄，版本見上方連結。腳本不會下載工具或參考程式。

```sh
python3 displayport/verify.py
python3 displayport/verify.py --hd
python3 displayport/verify.py --synth
python3 displayport/verify.py --upstream /path/to/DisplayPort
```

高畫質測試使用支援時序模擬的 Verilator 5、Make 及 C++20。合成檢查使用外部 Yosys，採用通用邏輯。RTL、設計資訊、各頂層的 SDC 模板及紀錄都放在 `build/displayport/`。上游比對會執行原版編碼模組與解碼函式，另將原版擾碼與里德所羅門同位元函式暫存到模擬目錄，測試結束即移除。詳見[驗證腳本](verify.py)。這些參考程式都不會進入產生的電路。

| 項目 | 實測結果 |
| --- | --- |
| [編解碼](tb_codec.sv) | 1,024 組編碼輸入和 2,048 組解碼情況。536 組合法符號與輸入極性均符合上游編碼輸出及解碼函式。另檢查無效碼和極性錯誤。 |
| [擾碼](tb_whiten.sv)與[同位元](tb_sdp.sv) | 32,768 個位元組週期，同時對照逐位元模型與上游函式。8,192 筆 SDP 標頭或資料字對照上游同位元函式，另注入錯誤。 |
| [選配對齊器](tb_align.sv)和 [AXI Stream](tb_axis.sv) | 10 種位元偏移和對齊逾時。4,096 對像素，檢查背壓、等待時資料穩定及錯誤幀首旗標。 |
| [AUX 控制](tb_policy.sv) | 測過 ACK、NACK、DEFER、逾時、重試上限、頻寬不足、時脈恢復或等化失敗、HPD 重新啟動。 |
| [小畫面](tb_link.sv) | 三種時脈與相位組合，各跑 32 幀 16 × 4，逐一核對 2,048 個像素、128 行和 32 組 MSA。另測無效碼、讀端停止取用、溢位、共同重置及重新訓練。 |
| [高畫質自測](tb_hd.sv) | 兩幀 1280 × 720，逐一核對 1,843,200 個像素、1,440 行及兩組 MSA。來源停頓 0 拍。以 32,768 個鏈路符號為量測窗，量到 15,018 個像素時脈。名目 Mvid 四捨五入為 15,019，實際計數器一次增加 2。 |

## 整合條件

- [dp_demo](demo.cv) 連接動態彩條、發送端、接收端及交易層級的 AUX 回應器。四個時脈都要運作，共同重置至少保持最慢時脈的 18 拍。釋放重置後拉高已同步的 HPD。持續讀取時將 take 維持在高電位。拔線或故障後應重置兩端，捨棄尚未送完的資料。
- [dp_source](tx.cv) 把偶數和奇數像素分到兩條通道，每個像素依序傳 R、G、B。小畫面等滿八對像素才開始，高畫質模式等兩對即開始，接著必須連續提供有效影像。每行 80 個傳輸單元，每單元 35 個符號週期，各通道有 24 個資料符號和 11 個含 FS、FE 的填充位置。讀空會拉高 tx_error。鏈路本身無法透過 ready 停下。
- [dp_sink](rx.cv) 檢查訓練圖樣、極性、碼字、兩條通道的控制符號、MSA 邊界及填充長度，根據收到的畫面寬度及 MSA 邊界重建 SOF、EOL。成功取用後下一拍回傳有效資料。長時間停讀會使 FIFO 溢位。[axis.cv](axis.cv) 提供獨立測過的 48 位元串流介面，TUSER 表示幀首，TLAST 表示行尾。
- [fifo.cv](fifo.cv) 每端各有一個可存 16 對像素的 FIFO，分成兩組 26 位元資料陣列。指標以暫存後的格雷碼逐位同步，資料由明示的讀取條件保護。高畫質測試的四個時脈約為 50、37.125、162、38.46 MHz。每拍兩個像素，因此名目像素率為 74.25 MHz。此模式固定 Mvid/Nvid，尚未動態恢復影像時脈。

## 尚未涵蓋的範圍

實驗採用固定雙通道 MSA 欄位、簡化的消隱與訓練時序，並在位元組交易層處理部分 DPCD 暫存器。尚未實作原版控制韌體、實體 AUX、完整 HPD 時序、PHY、通道間偏斜校正、板卡移植、主機驅動介面、其他鏈路速率與通道數、10 位元色深、音訊封包排程及時脈恢復。對齊與 SDP 同位元為獨立模組。主迴路以已對齊的碼字為輸入。尚未使用上游完整收發端互測，模擬結果無法證明實體互通、繞線後時序及跨時脈安全。

## 緩衝器為何影響實際扇出

開啟 `-B` 後，編譯器在各模組估算的同步器末級最高負載為 13。扁平化和最佳化會改變電路。Yosys 0.52 合併了數條相同的重置同步鏈，並移除通用緩衝器。下表統計扁平化後 dp_demo 內每條不同輸出網路所連接的輸入腳數。

| 最高負載 | 通用 buf | 保留 BUF_X1 |
| --- | ---: | ---: |
| 同步器末級 Q | 54 | 31 |
| 其他 DFF 的 Q | 402 | 32 |
| 明示緩衝器輸出 | 已全部移除 | 26 |

第一輪在 33 條可識別的同步器末級網路中有 2 條超過 32，第二輪為 0 條。第一輪負載最高的普通 DFF 是接收端 FIFO 讀位址最低位。第二輪使用外部提供的 Nangate45 典型條件 Liberty 檔案保留 BUF_X1 邊界，其他邏輯維持通用形式。這項實驗只量連線數，目標製程仍須檢查時序、電容及實體擺放。

```sh
python3 displayport/pin_counts.py /path/to/NangateOpenCellLibrary_typical.lib
```
