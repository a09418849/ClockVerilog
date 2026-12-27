#!/usr/bin/env python3
"""Targeted coverage for the newly implemented ClockVerilog constructs."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from clockverilog import compile_source,Error
from sdcgen import build
ROOT=Path(__file__).resolve().parents[1]
def src(name):return (ROOT/"examples"/(name+".cv")).read_text()
def ok(s):return compile_source(s,3)
def bad(s,code):
    try:ok(s)
    except Error as e:
        assert e.code==code,(code,e.code,str(e))
        return
    raise AssertionError("missing "+code)
def check(label,f):
    f();print("PASS",label)

def pipeline():
    out,_,_=ok(src("pipeline"))
    assert "pip_stage_1" in out and "pip_stage_2" in out
    bad(src("pipeline").replace("offset, 2)","offset, 1)"),"PIP_DEPTH")
def clock_gate():
    out,m,_=ok(src("clock_gate"))
    assert "_enable_latched" in out
    assert "always @(posedge clk)" in out and "remote_enable_sync_3" in out
    assert len([x for x in m["clock_gate"] if x["kind"]=="clock_gate"])==2
    bad(src("clock_gate").replace("gt(enable)","gt(enable & enable)"),"GATE_ENABLE")
def latch():
    out,_,_=ok(src("latch"))
    assert "always @*" in out and "y_latch_q" in out
    bad(src("latch").replace("data : y","data : data"),"LATCH")
def external_ip():
    out,m,_=ok(src("external_ip"))
    assert "clock_source u_source" in out and "module clock_source(" not in out
    bad(src("external_ip").replace("wire status @(posedge slow)","wire status"),"UNKNOWN_DOMAIN")
def params():
    out,_,_=ok(src("i2c_master"))
    assert "reg [8:0] div;" in out
    assert "assign scl = (scl_low ? 1'b0 : 1'bz)" in out
    assert "scl_i_sync_3" in out
def reset_logic():
    out,_,_=ok(src("reset_logic"))
    assert "assign rst = (reset_a | reset_b)" in out
    bad(src("reset_logic").replace("rst.sync(3)","rst"),"RAW_RESET")
def private_state():
    bad(src("onehot").replace("endmodule","wire z = ctrl.cur == IDLE; endmodule"),"FSM_SCOPE")
    bad(src("onehot").replace("default : IDLE;",""),"FSM_DEFAULT")
    bad(src("onehot").replace("'b0010","'b10"),"FSM_ENCODING_WIDTH")
    bad(src("onehot").replace("'b0010","'b0001"),"STATE_DUP")
def fsm_low():
    s=src("fsm_async").replace("or posedge rst","or negedge rst").replace("statrst rst.sync(3)","statrst !rst.sync(3)")
    out,_,_=ok(s)
    assert "or negedge rst_sync_3" in out
def regular_slice():
    s="""module aa(inclk clk; input [7:0] a @(posedge clk); output q.q;);
    reg [15:0] q @(posedge clk); q.d[7:0]=a; endmodule"""
    out,_,_=ok(s);assert "q[7:0] <= a;" in out
def domain_inference():
    s="""module t(inclk a; inclk b; inclk c; input x @(posedge a); input y @(posedge b); output z;);
    wire z @(posedge c)=x.sync(3)&y.sync(3); endmodule"""
    ok(s)
    bad(s.replace("wire z @(posedge c)","wire z"),"SYNC_CONTEXT")
def sdc():
    _,m,_=ok(src("async_fifo"));text=build(m,"async_fifo")
    assert "set CV_PERIOD_wr_clk {}" in text and "set CV_PERIOD_rd_clk {}" in text
    assert "set_false_path -to [get_pins" in text
    assert "set_multicycle_path -setup" in text and "set_multicycle_path -hold" in text
    assert 'error "Fill' in text
for function in (pipeline,clock_gate,latch,external_ip,params,reset_logic,private_state,fsm_low,regular_slice,domain_inference,sdc):check(function.__name__,function)
print("11/11 extended feature groups passed")
