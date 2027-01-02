# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_wr_clk {}
if {![string is double -strict $CV_PERIOD_wr_clk] || !($CV_PERIOD_wr_clk > 0 && $CV_PERIOD_wr_clk < Inf)} {error "Fill CV_PERIOD_wr_clk with a finite positive clock period"}
set CV_PERIOD_rd_clk {}
if {![string is double -strict $CV_PERIOD_rd_clk] || !($CV_PERIOD_rd_clk > 0 && $CV_PERIOD_rd_clk < Inf)} {error "Fill CV_PERIOD_rd_clk with a finite positive clock period"}
set cv_sync_pins [dict create]
# r_up.q -> @(posedge wr_clk); logical first-stage register: u_control/r_up_q_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_1_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_1_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_SYNC_1_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_SYNC_1_FIRST_D
# REVIEW launch u_control/rgray[0] (@(posedge rd_clk)) to u_control/rgray_q_0_sync_1/D. Resolve the driving Q or input port after mapping.
# rgray.q[0] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_0_sync_1 (3 stages)
set CV_LANE_2_FIRST_D {}
if {$CV_LANE_2_FIRST_D eq ""} {error "Fill CV_LANE_2_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_2_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_2_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_2_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_2_FIRST_D
# REVIEW launch u_control/rgray[1] (@(posedge rd_clk)) to u_control/rgray_q_1_sync_1/D. Resolve the driving Q or input port after mapping.
# rgray.q[1] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_1_sync_1 (3 stages)
set CV_LANE_3_FIRST_D {}
if {$CV_LANE_3_FIRST_D eq ""} {error "Fill CV_LANE_3_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_3_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_3_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_3_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_3_FIRST_D
# REVIEW launch u_control/rgray[2] (@(posedge rd_clk)) to u_control/rgray_q_2_sync_1/D. Resolve the driving Q or input port after mapping.
# rgray.q[2] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_2_sync_1 (3 stages)
set CV_LANE_4_FIRST_D {}
if {$CV_LANE_4_FIRST_D eq ""} {error "Fill CV_LANE_4_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_4_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_4_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_4_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_4_FIRST_D
# REVIEW launch u_control/rgray[3] (@(posedge rd_clk)) to u_control/rgray_q_3_sync_1/D. Resolve the driving Q or input port after mapping.
# rgray.q[3] -> @(posedge wr_clk); logical first-stage register: u_control/rgray_q_3_sync_1 (3 stages)
set CV_LANE_5_FIRST_D {}
if {$CV_LANE_5_FIRST_D eq ""} {error "Fill CV_LANE_5_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_5_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_5_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_5_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_5_FIRST_D
# rst -> @(posedge rd_clk); logical first-stage register: u_control/rst_sync_posedge_rd_clk_1 (3 stages)
set CV_SYNC_6_FIRST_D {}
if {$CV_SYNC_6_FIRST_D eq ""} {error "Fill CV_SYNC_6_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_6_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_6_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_SYNC_6_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_SYNC_6_FIRST_D
# rst -> @(posedge wr_clk); logical first-stage register: u_control/rst_sync_posedge_wr_clk_1 (3 stages)
set CV_SYNC_7_FIRST_D {}
if {$CV_SYNC_7_FIRST_D eq ""} {error "Fill CV_SYNC_7_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_7_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_7_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_SYNC_7_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_SYNC_7_FIRST_D
# w_up.q -> @(posedge rd_clk); logical first-stage register: u_control/w_up_q_sync_1 (3 stages)
set CV_SYNC_8_FIRST_D {}
if {$CV_SYNC_8_FIRST_D eq ""} {error "Fill CV_SYNC_8_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_8_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_8_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_SYNC_8_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_SYNC_8_FIRST_D
# REVIEW launch u_control/wgray[0] (@(posedge wr_clk)) to u_control/wgray_q_0_sync_1/D. Resolve the driving Q or input port after mapping.
# wgray.q[0] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_0_sync_1 (3 stages)
set CV_LANE_9_FIRST_D {}
if {$CV_LANE_9_FIRST_D eq ""} {error "Fill CV_LANE_9_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_9_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_9_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_9_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_9_FIRST_D
# REVIEW launch u_control/wgray[1] (@(posedge wr_clk)) to u_control/wgray_q_1_sync_1/D. Resolve the driving Q or input port after mapping.
# wgray.q[1] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_1_sync_1 (3 stages)
set CV_LANE_10_FIRST_D {}
if {$CV_LANE_10_FIRST_D eq ""} {error "Fill CV_LANE_10_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_10_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_10_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_10_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_10_FIRST_D
# REVIEW launch u_control/wgray[2] (@(posedge wr_clk)) to u_control/wgray_q_2_sync_1/D. Resolve the driving Q or input port after mapping.
# wgray.q[2] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_2_sync_1 (3 stages)
set CV_LANE_11_FIRST_D {}
if {$CV_LANE_11_FIRST_D eq ""} {error "Fill CV_LANE_11_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_11_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_11_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_11_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_11_FIRST_D
# REVIEW launch u_control/wgray[3] (@(posedge wr_clk)) to u_control/wgray_q_3_sync_1/D. Resolve the driving Q or input port after mapping.
# wgray.q[3] -> @(posedge rd_clk); logical first-stage register: u_control/wgray_q_3_sync_1 (3 stages)
set CV_LANE_12_FIRST_D {}
if {$CV_LANE_12_FIRST_D eq ""} {error "Fill CV_LANE_12_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_LANE_12_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_LANE_12_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_LANE_12_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_LANE_12_FIRST_D
set CV_BUS_13_REVIEWED {}
if {$CV_BUS_13_REVIEWED ne "1"} {error "Review CV_BUS_13_REVIEWED and supply implementation constraints before STA"}
# REVIEW independent lanes u_control/rgray -> @(posedge wr_clk) (CV_LANE_2_FIRST_D, CV_LANE_3_FIRST_D, CV_LANE_4_FIRST_D, CV_LANE_5_FIRST_D). Verify encoding, coherency, reset sequence, bit skew and source-to-first-D max delay. Constrain mapped launch Q to first D. Check exception precedence. No automatic timing cut.
set CV_BUS_14_REVIEWED {}
if {$CV_BUS_14_REVIEWED ne "1"} {error "Review CV_BUS_14_REVIEWED and supply implementation constraints before STA"}
# REVIEW independent lanes u_control/wgray -> @(posedge rd_clk) (CV_LANE_9_FIRST_D, CV_LANE_10_FIRST_D, CV_LANE_11_FIRST_D, CV_LANE_12_FIRST_D). Verify encoding, coherency, reset sequence, bit skew and source-to-first-D max delay. Constrain mapped launch Q to first D. Check exception precedence. No automatic timing cut.
# RESET u_control rst.sync(3) -> w_start at @(posedge wr_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> w_up at @(posedge wr_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> r_start at @(posedge rd_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> r_up at @(posedge rd_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> wfull at @(posedge wr_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> wgray at @(posedge wr_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> wptr at @(posedge wr_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> wr_ack at @(posedge wr_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> rd_valid at @(posedge rd_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> rempty at @(posedge rd_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> rgray at @(posedge rd_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# RESET u_control rst.sync(3) -> rptr at @(posedge rd_clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# if_cdc u_storage/buffer -> u_storage/rd_data; guards: !(rd_rst_busy) && rd_take
# REVIEW source stability, destination data window and reset order. Unrelated clocks require a protocol-specific constraint, not a generic cycle count.
set CV_CDC_15_FROM {}
if {$CV_CDC_15_FROM eq ""} {error "Fill CV_CDC_15_FROM with actual mapped endpoint selector"}
set CV_CDC_15_TO {}
if {$CV_CDC_15_TO eq ""} {error "Fill CV_CDC_15_TO with actual mapped endpoint selector"}
set cv_pins [get_pins $CV_CDC_15_FROM]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count < 1} {error "Fill CV_CDC_15_FROM with correct mapped pin count"}
set cv_pins [get_pins $CV_CDC_15_TO]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count < 1} {error "Fill CV_CDC_15_TO with correct mapped pin count"}
set CV_CDC_15_REVIEWED {}
if {$CV_CDC_15_REVIEWED ne "1"} {error "Review CV_CDC_15_REVIEWED and supply implementation constraints before STA"}
# Supply reviewed path constraints separately. No automatic cycle relationship.
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {wr_clk} -period $CV_PERIOD_wr_clk [get_ports {wr_clk}]
create_clock -name {rd_clk} -period $CV_PERIOD_rd_clk [get_ports {rd_clk}]
# REVIEW sync-Q path u_control/rst_sync_posedge_rd_clk_3: 15 estimated RTL loads. Verify actual mapped loads separately.
# REVIEW sync-Q path u_control/rst_sync_posedge_wr_clk_3: 15 estimated RTL loads. Verify actual mapped loads separately.
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_6_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_7_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_8_FIRST_D]
