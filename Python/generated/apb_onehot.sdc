# ClockVerilog timing template: mandatory placeholders must be filled before STA.
# Logical register names must be mapped to actual implementation pins.
# A constraint is not a CDC/RDC protocol proof.
# Time units follow the STA tool (typically ns).
set CV_PERIOD_pclk {}
if {![string is double -strict $CV_PERIOD_pclk] || $CV_PERIOD_pclk <= 0} {error "Fill CV_PERIOD_pclk before running STA"}
# rst -> ('posedge', 'pclk'); logical first stage: rst_sync_1
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D before running STA"}
# Add generated-clock, Gray bus skew, I/O and technology-specific constraints.

create_clock -name pclk -period $CV_PERIOD_pclk [get_ports {pclk}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
