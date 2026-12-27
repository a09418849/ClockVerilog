# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_clk {10}
if {![string is double -strict $CV_PERIOD_clk] || !($CV_PERIOD_clk > 0 && $CV_PERIOD_clk < Inf)} {error "Fill CV_PERIOD_clk with a finite positive clock period"}
# rst -> @(posedge clk); logical first-stage register: rst_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {_579_/D}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
# scl.i -> @(posedge clk); logical first-stage register: scl_i_sync_1 (3 stages)
set CV_SYNC_2_FIRST_D {_576_/D}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D with mapped first-stage D pin selector"}
# sda.i -> @(posedge clk); logical first-stage register: sda_i_sync_1 (3 stages)
set CV_SYNC_3_FIRST_D {_573_/D}
if {$CV_SYNC_3_FIRST_D eq ""} {error "Fill CV_SYNC_3_FIRST_D with mapped first-stage D pin selector"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {clk} -period $CV_PERIOD_clk [get_ports {clk}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_2_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_3_FIRST_D]
