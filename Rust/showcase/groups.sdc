# ClockVerilog SDC template: fill every blank before invoking STA.
# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.
# Multicycle and false paths do not establish CDC protocol safety.
# Period units follow the timing tool (commonly ns).
set CV_PERIOD_src {}
if {![string is double -strict $CV_PERIOD_src] || !($CV_PERIOD_src > 0 && $CV_PERIOD_src < Inf)} {error "Fill CV_PERIOD_src with a finite positive clock period"}
set CV_PERIOD_clk {}
if {![string is double -strict $CV_PERIOD_clk] || !($CV_PERIOD_clk > 0 && $CV_PERIOD_clk < Inf)} {error "Fill CV_PERIOD_clk with a finite positive clock period"}
set cv_sync_pins [dict create]
# REVIEW group east: en_sync_1_east through en_sync_3_east. Check chain preservation, reset release and reconvergence. Independent chains can disagree for a cycle.
# en -> @(posedge clk); logical first-stage register: en_sync_1_east (3 stages)
set CV_SYNC_1_FIRST_D {}
if {$CV_SYNC_1_FIRST_D eq ""} {error "Fill CV_SYNC_1_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_1_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_1_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_SYNC_1_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_SYNC_1_FIRST_D
# REVIEW group west: en_sync_1_west through en_sync_3_west. Check chain preservation, reset release and reconvergence. Independent chains can disagree for a cycle.
# en -> @(posedge clk); logical first-stage register: en_sync_1_west (3 stages)
set CV_SYNC_2_FIRST_D {}
if {$CV_SYNC_2_FIRST_D eq ""} {error "Fill CV_SYNC_2_FIRST_D with mapped first-stage D pin selector"}
set cv_pins [get_pins $CV_SYNC_2_FIRST_D]
if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}
if {$cv_count != 1} {error "Fill CV_SYNC_2_FIRST_D with correct mapped pin count"}
set cv_pin_id $cv_pins
if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}
if {[dict exists $cv_sync_pins $cv_pin_id]} {error "Fill CV_SYNC_2_FIRST_D with a distinct mapped first-stage D pin. Check for merged synchronizers"}
dict set cv_sync_pins $cv_pin_id CV_SYNC_2_FIRST_D
# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.
create_clock -name {src} -period $CV_PERIOD_src [get_ports {src}]
create_clock -name {clk} -period $CV_PERIOD_clk [get_ports {clk}]
set_false_path -to [get_pins $CV_SYNC_1_FIRST_D]
set_false_path -to [get_pins $CV_SYNC_2_FIRST_D]
