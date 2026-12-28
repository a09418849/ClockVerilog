# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_src_clk {}
if {![string is double -strict $CV_PERIOD_src_clk] || !($CV_PERIOD_src_clk > 0 && $CV_PERIOD_src_clk < Inf)} {error "Fill CV_PERIOD_src_clk with a finite positive clock period"}
set CV_PERIOD_clk_a {}
if {![string is double -strict $CV_PERIOD_clk_a] || !($CV_PERIOD_clk_a > 0 && $CV_PERIOD_clk_a < Inf)} {error "Fill CV_PERIOD_clk_a with a finite positive clock period"}
set CV_PERIOD_clk_b {}
if {![string is double -strict $CV_PERIOD_clk_b] || !($CV_PERIOD_clk_b > 0 && $CV_PERIOD_clk_b < Inf)} {error "Fill CV_PERIOD_clk_b with a finite positive clock period"}
# flag -> @(posedge clk_a); logical first-stage register: flag_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_1_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_1_FIRST_D with correct mapped pin count"}
# remote.q -> @(posedge clk_a); logical first-stage register: remote_q_sync_posedge_clk_a_1 (3 stages)
set CV_SYNC_2_FIRST_D {}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_2_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_2_FIRST_D with correct mapped pin count"}
# remote.q -> @(posedge clk_b); logical first-stage register: remote_q_sync_posedge_clk_b_1 (4 stages)
set CV_SYNC_3_FIRST_D {}
if {$CV_SYNC_3_FIRST_D eq ""} {error "Fill CV_SYNC_3_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_3_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_3_FIRST_D with correct mapped pin count"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {src_clk} -period $CV_PERIOD_src_clk [get_ports {src_clk}]
create_clock -name {clk_a} -period $CV_PERIOD_clk_a [get_ports {clk_a}]
create_clock -name {clk_b} -period $CV_PERIOD_clk_b [get_ports {clk_b}]
# REVIEW sync-Q path remote_q_sync_posedge_clk_a_3: 2 estimated RTL loads. Check mapped Q and branch pins, transitions and capacitance.
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_2_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_3_FIRST_D]
