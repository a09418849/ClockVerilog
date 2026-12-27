# ClockVerilog timing template: mandatory placeholders must be filled before STA.
# Logical register names must be mapped to actual implementation pins.
# A constraint is not a CDC/RDC protocol proof.
# Time units follow the STA tool (typically ns).
set CV_PERIOD_wr_clk {}
if {![string is double -strict $CV_PERIOD_wr_clk] || $CV_PERIOD_wr_clk <= 0} {error "Fill CV_PERIOD_wr_clk before running STA"}
set CV_PERIOD_rd_clk {}
if {![string is double -strict $CV_PERIOD_rd_clk] || $CV_PERIOD_rd_clk <= 0} {error "Fill CV_PERIOD_rd_clk before running STA"}
# u_control/rst -> ('posedge', 'wr_clk'); logical first stage: u_control/rst_sync_posedge_wr_clk_1
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D before running STA"}
# u_control/rst -> ('posedge', 'rd_clk'); logical first stage: u_control/rst_sync_posedge_rd_clk_1
set CV_SYNC_2_FIRST_D {}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D before running STA"}
# u_control/r_up -> ('posedge', 'wr_clk'); logical first stage: u_control/r_up_q_sync_1
set CV_SYNC_3_FIRST_D {}
if {$CV_SYNC_3_FIRST_D eq ""} {error "Fill CV_SYNC_3_FIRST_D before running STA"}
# u_control/w_up -> ('posedge', 'rd_clk'); logical first stage: u_control/w_up_q_sync_1
set CV_SYNC_4_FIRST_D {}
if {$CV_SYNC_4_FIRST_D eq ""} {error "Fill CV_SYNC_4_FIRST_D before running STA"}
# u_control/rgray[3] -> ('posedge', 'wr_clk'); logical first stage: u_control/rgray_q_3_sync_1
set CV_SYNC_5_FIRST_D {}
if {$CV_SYNC_5_FIRST_D eq ""} {error "Fill CV_SYNC_5_FIRST_D before running STA"}
# u_control/rgray[2] -> ('posedge', 'wr_clk'); logical first stage: u_control/rgray_q_2_sync_1
set CV_SYNC_6_FIRST_D {}
if {$CV_SYNC_6_FIRST_D eq ""} {error "Fill CV_SYNC_6_FIRST_D before running STA"}
# u_control/rgray[1] -> ('posedge', 'wr_clk'); logical first stage: u_control/rgray_q_1_sync_1
set CV_SYNC_7_FIRST_D {}
if {$CV_SYNC_7_FIRST_D eq ""} {error "Fill CV_SYNC_7_FIRST_D before running STA"}
# u_control/rgray[0] -> ('posedge', 'wr_clk'); logical first stage: u_control/rgray_q_0_sync_1
set CV_SYNC_8_FIRST_D {}
if {$CV_SYNC_8_FIRST_D eq ""} {error "Fill CV_SYNC_8_FIRST_D before running STA"}
# u_control/wgray[3] -> ('posedge', 'rd_clk'); logical first stage: u_control/wgray_q_3_sync_1
set CV_SYNC_9_FIRST_D {}
if {$CV_SYNC_9_FIRST_D eq ""} {error "Fill CV_SYNC_9_FIRST_D before running STA"}
# u_control/wgray[2] -> ('posedge', 'rd_clk'); logical first stage: u_control/wgray_q_2_sync_1
set CV_SYNC_10_FIRST_D {}
if {$CV_SYNC_10_FIRST_D eq ""} {error "Fill CV_SYNC_10_FIRST_D before running STA"}
# u_control/wgray[1] -> ('posedge', 'rd_clk'); logical first stage: u_control/wgray_q_1_sync_1
set CV_SYNC_11_FIRST_D {}
if {$CV_SYNC_11_FIRST_D eq ""} {error "Fill CV_SYNC_11_FIRST_D before running STA"}
# u_control/wgray[0] -> ('posedge', 'rd_clk'); logical first stage: u_control/wgray_q_0_sync_1
set CV_SYNC_12_FIRST_D {}
if {$CV_SYNC_12_FIRST_D eq ""} {error "Fill CV_SYNC_12_FIRST_D before running STA"}
# if_cdc u_storage/buffer -> u_storage/rd_data; ('posedge', 'wr_clk') -> ('posedge', 'rd_clk')
# Guards (documentary only): !(rd_rst_busy) && rd_take
set CV_CDC_13_FROM {}
if {$CV_CDC_13_FROM eq ""} {error "Fill CV_CDC_13_FROM before running STA"}
set CV_CDC_13_TO {}
if {$CV_CDC_13_TO eq ""} {error "Fill CV_CDC_13_TO before running STA"}
set CV_CDC_13_SETUP {}
if {![string is integer -strict $CV_CDC_13_SETUP] || $CV_CDC_13_SETUP < 1} {error "Fill CV_CDC_13_SETUP before running STA"}
set CV_CDC_13_HOLD {}
if {![string is integer -strict $CV_CDC_13_HOLD] || $CV_CDC_13_HOLD < 0} {error "Fill CV_CDC_13_HOLD before running STA"}
# Add generated-clock, Gray bus skew, I/O and technology-specific constraints.

create_clock -name wr_clk -period $CV_PERIOD_wr_clk [get_ports {wr_clk}]
create_clock -name rd_clk -period $CV_PERIOD_rd_clk [get_ports {rd_clk}]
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
