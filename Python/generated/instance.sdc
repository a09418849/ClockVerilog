# ClockVerilog timing template: mandatory placeholders must be filled before STA.
# Logical register names must be mapped to actual implementation pins.
# A constraint is not a CDC/RDC protocol proof.
# Time units follow the STA tool (typically ns).
set CV_PERIOD_clka {}
if {![string is double -strict $CV_PERIOD_clka] || $CV_PERIOD_clka <= 0} {error "Fill CV_PERIOD_clka before running STA"}
set CV_PERIOD_clkb {}
if {![string is double -strict $CV_PERIOD_clkb] || $CV_PERIOD_clkb <= 0} {error "Fill CV_PERIOD_clkb before running STA"}
# flag -> ('posedge', 'clkb'); logical first stage: flag_sync_1
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D before running STA"}
# Add generated-clock, Gray bus skew, I/O and technology-specific constraints.

create_clock -name clka -period $CV_PERIOD_clka [get_ports {clka}]
create_clock -name clkb -period $CV_PERIOD_clkb [get_ports {clkb}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
