# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_clk {}
if {![string is double -strict $CV_PERIOD_clk] || !($CV_PERIOD_clk > 0 && $CV_PERIOD_clk < Inf)} {error "Fill CV_PERIOD_clk with a finite positive clock period"}
# REVIEW rst.force: rst_n -> rf @(posedge clk), preserve setup/hold and specify source timing. Set CV_FORCE_1_REVIEWED to 1 after review.
set CV_FORCE_1_REVIEWED {}
if {$CV_FORCE_1_REVIEWED ne "1"} {error "Review CV_FORCE_1_REVIEWED before STA"}
# REVIEW rst.force: rst_n -> sampled @(posedge clk), preserve setup/hold and specify source timing. Set CV_FORCE_2_REVIEWED to 1 after review.
set CV_FORCE_2_REVIEWED {}
if {$CV_FORCE_2_REVIEWED ne "1"} {error "Review CV_FORCE_2_REVIEWED before STA"}
# REVIEW rst.force: rst_n -> mode_cur @(posedge clk), preserve recovery/removal and verify release. Set CV_FORCE_3_REVIEWED to 1 after review.
set CV_FORCE_3_REVIEWED {}
if {$CV_FORCE_3_REVIEWED ne "1"} {error "Review CV_FORCE_3_REVIEWED before STA"}
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {clk} -period $CV_PERIOD_clk [get_ports {clk}]
