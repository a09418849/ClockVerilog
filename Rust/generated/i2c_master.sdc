# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_clk {}
if {![string is double -strict $CV_PERIOD_clk] || !($CV_PERIOD_clk > 0 && $CV_PERIOD_clk < Inf)} {error "Fill CV_PERIOD_clk with a finite positive clock period"}
# rst -> @(posedge clk); logical first-stage register: rst_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_1_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_1_FIRST_D with correct mapped pin count"}
# scl.i -> @(posedge clk); logical first-stage register: scl_i_sync_1 (3 stages)
set CV_SYNC_2_FIRST_D {}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_2_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_2_FIRST_D with correct mapped pin count"}
# sda.i -> @(posedge clk); logical first-stage register: sda_i_sync_1 (3 stages)
set CV_SYNC_3_FIRST_D {}
if {$CV_SYNC_3_FIRST_D eq ""} {error "Fill CV_SYNC_3_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_3_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_3_FIRST_D with correct mapped pin count"}
# RESET  rst.sync(3) -> state_i2c at @(posedge clk), active high, tap 3, synchronous guard. Raw reset needs destination edges.
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {clk} -period $CV_PERIOD_clk [get_ports {clk}]
# REVIEW sync-Q path rst_sync_3: 41 estimated RTL loads. Verify actual mapped loads separately.
# REVIEW sync-Q path scl_i_sync_3: 7 estimated RTL loads. Verify actual mapped loads separately.
# REVIEW sync-Q path sda_i_sync_3: 3 estimated RTL loads. Verify actual mapped loads separately.
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_2_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_3_FIRST_D]
