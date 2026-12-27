# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_wr_clk {20}
if {![string is double -strict $CV_PERIOD_wr_clk] || !($CV_PERIOD_wr_clk > 0 && $CV_PERIOD_wr_clk < Inf)} {error "Fill CV_PERIOD_wr_clk with a finite positive clock period"}
set CV_PERIOD_rd_clk {30}
if {![string is double -strict $CV_PERIOD_rd_clk] || !($CV_PERIOD_rd_clk > 0 && $CV_PERIOD_rd_clk < Inf)} {error "Fill CV_PERIOD_rd_clk with a finite positive clock period"}
# r_up.q -> @(posedge wr_clk); logical first-stage register: u_control/r_up_q_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {_1149_/D}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
# rgray.q[0] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_0_sync_1 (3 stages)
set CV_SYNC_2_FIRST_D {_1152_/D}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D with mapped first-stage D pin selector"}
# rgray.q[1] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_1_sync_1 (3 stages)
set CV_SYNC_3_FIRST_D {_1155_/D}
if {$CV_SYNC_3_FIRST_D eq ""} {error "Fill CV_SYNC_3_FIRST_D with mapped first-stage D pin selector"}
# rgray.q[2] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_2_sync_1 (3 stages)
set CV_SYNC_4_FIRST_D {_1158_/D}
if {$CV_SYNC_4_FIRST_D eq ""} {error "Fill CV_SYNC_4_FIRST_D with mapped first-stage D pin selector"}
# rgray.q[3] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_3_sync_1 (3 stages)
set CV_SYNC_5_FIRST_D {_1161_/D}
if {$CV_SYNC_5_FIRST_D eq ""} {error "Fill CV_SYNC_5_FIRST_D with mapped first-stage D pin selector"}
# rst -> @(posedge rd_clk); logical first-stage register: u_control/rst_sync_posedge_rd_clk_1 (3 stages)
set CV_SYNC_6_FIRST_D {_1164_/D}
if {$CV_SYNC_6_FIRST_D eq ""} {error "Fill CV_SYNC_6_FIRST_D with mapped first-stage D pin selector"}
# rst -> @(posedge wr_clk); logical first-stage register: u_control/rst_sync_posedge_wr_clk_1 (3 stages)
set CV_SYNC_7_FIRST_D {_1167_/D}
if {$CV_SYNC_7_FIRST_D eq ""} {error "Fill CV_SYNC_7_FIRST_D with mapped first-stage D pin selector"}
# w_up.q -> @(posedge rd_clk); logical first-stage register: u_control/w_up_q_sync_1 (3 stages)
set CV_SYNC_8_FIRST_D {_1170_/D}
if {$CV_SYNC_8_FIRST_D eq ""} {error "Fill CV_SYNC_8_FIRST_D with mapped first-stage D pin selector"}
# wgray.q[0] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_0_sync_1 (3 stages)
set CV_SYNC_9_FIRST_D {_1173_/D}
if {$CV_SYNC_9_FIRST_D eq ""} {error "Fill CV_SYNC_9_FIRST_D with mapped first-stage D pin selector"}
# wgray.q[1] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_1_sync_1 (3 stages)
set CV_SYNC_10_FIRST_D {_1176_/D}
if {$CV_SYNC_10_FIRST_D eq ""} {error "Fill CV_SYNC_10_FIRST_D with mapped first-stage D pin selector"}
# wgray.q[2] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_2_sync_1 (3 stages)
set CV_SYNC_11_FIRST_D {_1179_/D}
if {$CV_SYNC_11_FIRST_D eq ""} {error "Fill CV_SYNC_11_FIRST_D with mapped first-stage D pin selector"}
# wgray.q[3] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_3_sync_1 (3 stages)
set CV_SYNC_12_FIRST_D {_1182_/D}
if {$CV_SYNC_12_FIRST_D eq ""} {error "Fill CV_SYNC_12_FIRST_D with mapped first-stage D pin selector"}
# if_cdc u_storage/buffer -> u_storage/rd_data; guards: !(rd_rst_busy) && rd_take
set CV_CDC_13_FROM {_1235_/CK _1236_/CK _1237_/CK _1238_/CK _1239_/CK _1240_/CK _1241_/CK _1242_/CK _1227_/CK _1228_/CK _1229_/CK _1230_/CK _1231_/CK _1232_/CK _1233_/CK _1234_/CK _1219_/CK _1220_/CK _1221_/CK _1222_/CK _1223_/CK _1224_/CK _1225_/CK _1226_/CK _1211_/CK _1212_/CK _1213_/CK _1214_/CK _1215_/CK _1216_/CK _1217_/CK _1218_/CK _1203_/CK _1204_/CK _1205_/CK _1206_/CK _1207_/CK _1208_/CK _1209_/CK _1210_/CK _1195_/CK _1196_/CK _1197_/CK _1198_/CK _1199_/CK _1200_/CK _1201_/CK _1202_/CK _1187_/CK _1188_/CK _1189_/CK _1190_/CK _1191_/CK _1192_/CK _1193_/CK _1194_/CK _1118_/CK _1119_/CK _1120_/CK _1121_/CK _1122_/CK _1123_/CK _1124_/CK _1125_/CK}
if {$CV_CDC_13_FROM eq ""} {error "Fill CV_CDC_13_FROM with actual mapped endpoint selector"}
set CV_CDC_13_TO {_1244_/D _1245_/D _1246_/D _1247_/D _1248_/D _1249_/D _1250_/D _1251_/D}
if {$CV_CDC_13_TO eq ""} {error "Fill CV_CDC_13_TO with actual mapped endpoint selector"}
set CV_CDC_13_SETUP {2}
if {![string is integer -strict $CV_CDC_13_SETUP] || $CV_CDC_13_SETUP < 1} {error "Fill CV_CDC_13_SETUP with valid cycles"}
set CV_CDC_13_HOLD {1}
if {![string is integer -strict $CV_CDC_13_HOLD] || $CV_CDC_13_HOLD < 0} {error "Fill CV_CDC_13_HOLD with valid cycles"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {wr_clk} -period $CV_PERIOD_wr_clk [get_ports {wr_clk}]
create_clock -name {rd_clk} -period $CV_PERIOD_rd_clk [get_ports {rd_clk}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_2_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_3_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_4_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_5_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_6_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_7_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_8_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_9_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_10_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_11_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_12_FIRST_D]
set_multicycle_path -setup $CV_CDC_13_SETUP -from [get_pins $CV_CDC_13_FROM] -to [get_pins $CV_CDC_13_TO]
set_multicycle_path -hold $CV_CDC_13_HOLD -from [get_pins $CV_CDC_13_FROM] -to [get_pins $CV_CDC_13_TO]
