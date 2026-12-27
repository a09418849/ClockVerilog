# ClockVerilog timing template: mandatory placeholders must be filled before STA.
# Logical register names must be mapped to actual implementation pins.
# A constraint is not a CDC/RDC protocol proof.
# Time units follow the STA tool (typically ns).
set CV_PERIOD_clk {}
if {![string is double -strict $CV_PERIOD_clk] || $CV_PERIOD_clk <= 0} {error "Fill CV_PERIOD_clk before running STA"}
# Add generated-clock, Gray bus skew, I/O and technology-specific constraints.

create_clock -name clk -period $CV_PERIOD_clk [get_ports {clk}]
