# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_clka {}
if {![string is double -strict $CV_PERIOD_clka] || !($CV_PERIOD_clka > 0 && $CV_PERIOD_clka < Inf)} {error "Fill CV_PERIOD_clka with a finite positive clock period"}
set CV_PERIOD_clkb {}
if {![string is double -strict $CV_PERIOD_clkb] || !($CV_PERIOD_clkb > 0 && $CV_PERIOD_clkb < Inf)} {error "Fill CV_PERIOD_clkb with a finite positive clock period"}
# flag -> @(posedge clkb); logical first-stage register: flag_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_1_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_1_FIRST_D with correct mapped pin count"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {clka} -period $CV_PERIOD_clka [get_ports {clka}]
create_clock -name {clkb} -period $CV_PERIOD_clkb [get_ports {clkb}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
