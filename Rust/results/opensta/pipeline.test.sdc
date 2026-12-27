# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_clk {10}
if {![string is double -strict $CV_PERIOD_clk] || !($CV_PERIOD_clk > 0 && $CV_PERIOD_clk < Inf)} {error "Fill CV_PERIOD_clk with a finite positive clock period"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {clk} -period $CV_PERIOD_clk [get_ports {clk}]
