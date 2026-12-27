#!/usr/bin/env python3
import sys,json,re,subprocess,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from clockverilog import compile_source,Error

def run(src):return compile_source(src,3)
def expect_error(src,code):
    try:run(src)
    except Error as e:
        assert e.code==code,(e.code,code)
        return e
    raise AssertionError(f"missing {code}")

base="""module names(inclk clk; inrst rst; input in @(posedge clk); output z.q;);
reg a @(posedge clk);
a.d = in;
reg z @(posedge clk);
fsm s @(posedge clk);
s begin
statrst rst.sync(3) -> IDLE begin z.d = 1'b0; end
case IDLE ('b0) begin
if (a.q.cnt(3).pulse(2)) -> IDLE begin z.d = 1'b1; end
else -> IDLE begin z.d = 1'b0; end
end
default : IDLE;
end
endmodule
"""
out,man,w=run(base)
assert "wire a_q_cnt_3_pulse_2;" in out and "reg [1:0] a_q_cnt_3_pulse_2_count;" in out
assert "if (a_q_cnt_3_pulse_2)" in out and "reg s_cur;" in out
assert "reg rst_sync_3;" in out and not re.search(r"__event_|__sync_|__state_",out)
assert any(x["kind"]=="event" and x["output"]=="a_q_cnt_3_pulse_2" for x in man["names"])
print("PASS direct event output and intermediate names")
expect_error(base.replace("reg z @(posedge clk);","wire a_q_cnt_3_pulse_2 = in;\nreg z @(posedge clk);"),"GENERATED_NAME_COLLISION")
print("PASS generated names cannot silently collide")
sync="""module t(inclk ca; inclk cb; input x @(posedge ca); input en @(posedge cb); output y.q;);
reg a @(posedge ca);
a.d = x;
reg y @(posedge cb);
y.d = a.q.sync(3) & en;
endmodule
"""
out,m,w=run(sync);assert "a_q_sync_3" in out
assert len([x for x in m["t"] if x["kind"]=="sync"])==1
print("PASS sync signal names follow expression")
both=sync.replace("y.d = a.q.sync(3) & en;","y.d = a.q.sync(3) & en;\nwire other @(negedge cb) = a.q.sync(3) & 1'b1;")
out,m,w=run(both)
assert "a_q_sync_posedge_cb_3" in out and "a_q_sync_negedge_cb_3" in out
print("PASS deterministic domain qualifiers distinguish two receiving domains")
bad=sync.replace("a.q.sync(3)","a.q")
err=expect_error(bad,"CDC")
diag=err.render("demo.hdl",bad);print(diag)
assert "demo.hdl:5:" in diag and "^" in diag and "found @(posedge ca), expected @(posedge cb)" in diag
print("PASS source-span domain diagnostic")
short=sync.replace("sync(3)","sync(1)")
expect_error(short,"SYNC_MIN")
print("PASS too few sync stages")
expect_error(sync.replace("a.q.sync(3) & en","a.q.sync(3)"),"SYNC_ALIAS")
print("PASS hidden pure synchronizer alias")
expect_error(sync.replace("a.q.sync(3) & en","a.d & en"),"PIN_DIRECTION")
print("PASS DFF .d cannot appear on RHS")
expect_error(sync.replace("a.q.sync(3) & en","a.q.sync(3).sync(3) & en"),"SYNC_SOURCE")
print("PASS chained sync rejected")
# Verify exact if_cdc syntax, local-only guards, and branch-local exception.
decl=sync.replace("y.d = a.q.sync(3) & en;","if_cdc (en) y.d = a.q;")
out,m,w=run(decl)
assert any(r["kind"]=="cdc_data" for r in m["t"])
expect_error(decl.replace("(en)","(a.q)"),"CDC")
print("PASS if_cdc one-statement source and guard check")
expect_error(decl.replace("if_cdc (en) y.d = a.q;","if_cdc (en) y.d = a.q; else y.d = a.q;"),"CDC")
print("PASS crossed-data permission never escapes else branch")
print("11/11 naming and diagnostic cases passed")
