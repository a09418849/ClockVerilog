# ClockVerilog timing template: mandatory placeholders must be filled before STA.
# Logical register names must be mapped to actual implementation pins.
# A constraint is not a CDC/RDC protocol proof.
# Time units follow the STA tool (typically ns).
set CV_PERIOD_clk {}
if {![string is double -strict $CV_PERIOD_clk] || $CV_PERIOD_clk <= 0} {error "Fill CV_PERIOD_clk before running STA"}
set CV_PERIOD_remote_clk {}
if {![string is double -strict $CV_PERIOD_remote_clk] || $CV_PERIOD_remote_clk <= 0} {error "Fill CV_PERIOD_remote_clk before running STA"}
# REVIEW generated clock: clk_gt_enable from clk
# remote_enable -> ('posedge', 'clk'); logical first stage: remote_enable_sync_1
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D before running STA"}
# REVIEW generated clock: clk_gt_remote_enable_sync from clk
# Add generated-clock, Gray bus skew, I/O and technology-specific constraints.

create_clock -name clk -period $CV_PERIOD_clk [get_ports {clk}]
create_clock -name remote_clk -period $CV_PERIOD_remote_clk [get_ports {remote_clk}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
