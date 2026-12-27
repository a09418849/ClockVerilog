# ClockVerilog timing template: mandatory placeholders must be filled before STA.
# Logical register names must be mapped to actual implementation pins.
# A constraint is not a CDC/RDC protocol proof.
# Time units follow the STA tool (typically ns).
set CV_PERIOD_src_clk {}
if {![string is double -strict $CV_PERIOD_src_clk] || $CV_PERIOD_src_clk <= 0} {error "Fill CV_PERIOD_src_clk before running STA"}
set CV_PERIOD_clk_a {}
if {![string is double -strict $CV_PERIOD_clk_a] || $CV_PERIOD_clk_a <= 0} {error "Fill CV_PERIOD_clk_a before running STA"}
set CV_PERIOD_clk_b {}
if {![string is double -strict $CV_PERIOD_clk_b] || $CV_PERIOD_clk_b <= 0} {error "Fill CV_PERIOD_clk_b before running STA"}
# remote -> ('posedge', 'clk_a'); logical first stage: remote_q_sync_posedge_clk_a_1
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D before running STA"}
# remote -> ('posedge', 'clk_b'); logical first stage: remote_q_sync_posedge_clk_b_1
set CV_SYNC_2_FIRST_D {}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D before running STA"}
# flag -> ('posedge', 'clk_a'); logical first stage: flag_sync_1
set CV_SYNC_3_FIRST_D {}
if {$CV_SYNC_3_FIRST_D eq ""} {error "Fill CV_SYNC_3_FIRST_D before running STA"}
# Add generated-clock, Gray bus skew, I/O and technology-specific constraints.

create_clock -name src_clk -period $CV_PERIOD_src_clk [get_ports {src_clk}]
create_clock -name clk_a -period $CV_PERIOD_clk_a [get_ports {clk_a}]
create_clock -name clk_b -period $CV_PERIOD_clk_b [get_ports {clk_b}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_2_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_3_FIRST_D]
