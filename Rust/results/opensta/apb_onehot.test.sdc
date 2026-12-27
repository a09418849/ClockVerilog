# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_pclk {10}
if {![string is double -strict $CV_PERIOD_pclk] || !($CV_PERIOD_pclk > 0 && $CV_PERIOD_pclk < Inf)} {error "Fill CV_PERIOD_pclk with a finite positive clock period"}
# rst -> @(posedge pclk); logical first-stage register: rst_sync_1 (3 stages)
set CV_SYNC_1_FIRST_D {_770_/D}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {pclk} -period $CV_PERIOD_pclk [get_ports {pclk}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
