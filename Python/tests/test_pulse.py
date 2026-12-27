#!/usr/bin/env python3
import pathlib,sys,json
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"src"))
from clockverilog import compile_source,Error
base="""module t(inclk clk; inrst rst; input a @(posedge clk); output z.q;);
reg z @(posedge clk);
fsm s @(posedge clk);
s begin
statrst rst.sync(3) -> IDLE begin z.d=1'b0; end
case IDLE ('b0) begin
if (a.rise.pulse(3)) -> ACTIVE begin z.d=1'b1; end
end
case ACTIVE ('b1) begin
if (a.rise.pulse(3)) -> IDLE begin z.d=1'b0; end
end
default : IDLE;
end
endmodule"""
tests=[
("shared across states",base,None,1),
("pulse 0",base.replace("pulse(3)","pulse(0)"),"PULSE_ARG",0),
("non-event pulse",base.replace("a.rise.pulse(3)","a.pulse(3)"),"PULSE_SOURCE",0),
("different pulse widths distinct",base.replace("a.rise.pulse(3)) -> IDLE","a.rise.pulse(4)) -> IDLE"),None,0),
("bare/default width identical",base.replace("a.rise.pulse(3)) -> ACTIVE","a.rise) -> ACTIVE").replace("a.rise.pulse(3)) -> IDLE","a.rise.pulse(1)) -> IDLE"),None,1),
("duplicate conditional",
base.replace("if (a.rise.pulse(3)) -> ACTIVE begin z.d=1'b1; end",
"if (a.rise) -> ACTIVE; else if (a.rise.pulse(1)) -> ACTIVE;"),"UNREACHABLE_CONDITION",0),
("duplicate explicit width constant",
base.replace("if (a.rise.pulse(3)) -> ACTIVE begin z.d=1'b1; end",
"if (a.rise) -> ACTIVE; else if (a.rise.pulse(1'd1)) -> ACTIVE;"),"UNREACHABLE_CONDITION",0),
("cnt pulse canonical",base.replace("a.rise.pulse(3)) -> ACTIVE","a.cnt(3)) -> ACTIVE").replace("a.rise.pulse(3)) -> IDLE","a.cnt(3).pulse(1)) -> IDLE"),None,1),
("legacy grayptr rejected",base.replace("reg z","grayptr z"),"REMOVED_PRIMITIVE",0),
("legacy memory rejected",base.replace("reg z","memory z"),"REMOVED_PRIMITIVE",0),
("legacy arst rejected",base.replace("rst.sync(3)","rst.arst(3)"),"REMOVED_PRIMITIVE",0),
("arbitrary bus still rejected","module t(inclk ca; inclk cb; input [3:0] a @(posedge ca); input x @(posedge cb); output y.q;); reg y @(posedge cb); y.d=(a.sync(3)==4'd0) & x; endmodule","CDC_BUS",0),
]
bad=0
for name,src,want,nw in tests:
    err=None;warn=[]
    try:out,manifest,warn=compile_source(src,3)
    except Error as exc:err=str(exc)
    good=err is not None and err.startswith("error["+want+"]") if want else err is None and sum("W_SHARED_EVENT" in w for w in warn)==nw
    bad+=not good
    print("PASS" if good else "FAIL",name,err or "; ".join(warn))
print(f"{len(tests)-bad}/{len(tests)} passed");assert bad==0
