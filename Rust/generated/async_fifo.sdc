# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_wr_clk {}
if {![string is double -strict $CV_PERIOD_wr_clk] || !($CV_PERIOD_wr_clk > 0 && $CV_PERIOD_wr_clk < Inf)} {error "Fill CV_PERIOD_wr_clk with a finite positive clock period"}
set CV_PERIOD_rd_clk {}
if {![string is double -strict $CV_PERIOD_rd_clk] || !($CV_PERIOD_rd_clk > 0 && $CV_PERIOD_rd_clk < Inf)} {error "Fill CV_PERIOD_rd_clk with a finite positive clock period"}
# r_up.q -> @(posedge wr_clk); logical first-stage register: u_control/r_up_q_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_1_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_1_FIRST_D with correct mapped pin count"}
# rgray.q[0] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_0_sync_1 (3 stages)
set CV_SYNC_2_FIRST_D {}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_2_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_2_FIRST_D with correct mapped pin count"}
# rgray.q[1] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_1_sync_1 (3 stages)
set CV_SYNC_3_FIRST_D {}
if {$CV_SYNC_3_FIRST_D eq ""} {error "Fill CV_SYNC_3_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_3_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_3_FIRST_D with correct mapped pin count"}
# rgray.q[2] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_2_sync_1 (3 stages)
set CV_SYNC_4_FIRST_D {}
if {$CV_SYNC_4_FIRST_D eq ""} {error "Fill CV_SYNC_4_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_4_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_4_FIRST_D with correct mapped pin count"}
# rgray.q[3] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_3_sync_1 (3 stages)
set CV_SYNC_5_FIRST_D {}
if {$CV_SYNC_5_FIRST_D eq ""} {error "Fill CV_SYNC_5_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_5_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_5_FIRST_D with correct mapped pin count"}
# rst -> @(posedge rd_clk); logical first-stage register: u_control/rst_sync_posedge_rd_clk_1 (3 stages)
set CV_SYNC_6_FIRST_D {}
if {$CV_SYNC_6_FIRST_D eq ""} {error "Fill CV_SYNC_6_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_6_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_6_FIRST_D with correct mapped pin count"}
# rst -> @(posedge wr_clk); logical first-stage register: u_control/rst_sync_posedge_wr_clk_1 (3 stages)
set CV_SYNC_7_FIRST_D {}
if {$CV_SYNC_7_FIRST_D eq ""} {error "Fill CV_SYNC_7_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_7_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_7_FIRST_D with correct mapped pin count"}
# w_up.q -> @(posedge rd_clk); logical first-stage register: u_control/w_up_q_sync_1 (3 stages)
set CV_SYNC_8_FIRST_D {}
if {$CV_SYNC_8_FIRST_D eq ""} {error "Fill CV_SYNC_8_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_8_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_8_FIRST_D with correct mapped pin count"}
# wgray.q[0] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_0_sync_1 (3 stages)
set CV_SYNC_9_FIRST_D {}
if {$CV_SYNC_9_FIRST_D eq ""} {error "Fill CV_SYNC_9_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_9_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_9_FIRST_D with correct mapped pin count"}
# wgray.q[1] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_1_sync_1 (3 stages)
set CV_SYNC_10_FIRST_D {}
if {$CV_SYNC_10_FIRST_D eq ""} {error "Fill CV_SYNC_10_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_10_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_10_FIRST_D with correct mapped pin count"}
# wgray.q[2] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_2_sync_1 (3 stages)
set CV_SYNC_11_FIRST_D {}
if {$CV_SYNC_11_FIRST_D eq ""} {error "Fill CV_SYNC_11_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_11_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_11_FIRST_D with correct mapped pin count"}
# wgray.q[3] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_3_sync_1 (3 stages)
set CV_SYNC_12_FIRST_D {}
if {$CV_SYNC_12_FIRST_D eq ""} {error "Fill CV_SYNC_12_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_12_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_12_FIRST_D with correct mapped pin count"}
# REVIEW independent lanes u_control/rgray -> @(posedge wr_clk) (CV_SYNC_2_FIRST_D, CV_SYNC_3_FIRST_D, CV_SYNC_4_FIRST_D, CV_SYNC_5_FIRST_D). Verify encoding, coherency, reset sequence, bit skew and source-to-first-D max delay. Replace conflicting false paths where required.
# REVIEW independent lanes u_control/wgray -> @(posedge rd_clk) (CV_SYNC_9_FIRST_D, CV_SYNC_10_FIRST_D, CV_SYNC_11_FIRST_D, CV_SYNC_12_FIRST_D). Verify encoding, coherency, reset sequence, bit skew and source-to-first-D max delay. Replace conflicting false paths where required.
# if_cdc u_storage/buffer -> u_storage/rd_data; guards: !(rd_rst_busy) && rd_take
# REVIEW source stability, destination data window and reset order. Unrelated clocks require a protocol-specific constraint, not a generic cycle count.
set CV_CDC_13_FROM {}
if {$CV_CDC_13_FROM eq ""} {error "Fill CV_CDC_13_FROM with actual mapped endpoint selector"}
set CV_CDC_13_TO {}
if {$CV_CDC_13_TO eq ""} {error "Fill CV_CDC_13_TO with actual mapped endpoint selector"}
set cv_pins [get_pins $CV_CDC_13_FROM]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count < 1} {error "Fill CV_CDC_13_FROM with correct mapped pin count"}
set cv_pins [get_pins $CV_CDC_13_TO]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count < 1} {error "Fill CV_CDC_13_TO with correct mapped pin count"}
set CV_CDC_13_SETUP {}
if {![string is integer -strict $CV_CDC_13_SETUP] || $CV_CDC_13_SETUP < 1} {error "Fill CV_CDC_13_SETUP with valid cycles"}
set CV_CDC_13_HOLD {}
if {![string is integer -strict $CV_CDC_13_HOLD] || $CV_CDC_13_HOLD < 0} {error "Fill CV_CDC_13_HOLD with valid cycles"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {wr_clk} -period $CV_PERIOD_wr_clk [get_ports {wr_clk}]
create_clock -name {rd_clk} -period $CV_PERIOD_rd_clk [get_ports {rd_clk}]
# REVIEW sync-Q path u_control/rst_sync_posedge_rd_clk_3: 15 estimated RTL loads. Check mapped Q and branch pins, transitions and capacitance.
# REVIEW sync-Q path u_control/rst_sync_posedge_wr_clk_3: 15 estimated RTL loads. Check mapped Q and branch pins, transitions and capacitance.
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
