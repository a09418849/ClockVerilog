#!/usr/bin/env python3
import sys,json
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from clockverilog import compile_source,Error
base=Path("examples/async_fifo.cv").read_text()
tests=[
("correct hierarchy+cdc",base,None),
("legacy postfix cdc rejected",base.replace("else if_cdc (rd_take) begin","else if (rd_take) cdc begin"),"CDC_SYNTAX"),
("no cdc on storage read",base.replace("else if_cdc (rd_take) begin","else if (rd_take) begin"),"CDC"),
("missing array bit range on D",base.replace("buffer.d[waddr][7:0]","buffer.d[waddr]"),"ARRAY_COMPLETE"),
("missing array bit range on Q",base.replace("buffer.q[raddr][7:0]","buffer.q[raddr]"),"ARRAY_COMPLETE"),
("wrong array write addr domain",base.replace("buffer.d[waddr]","buffer.d[raddr]"),"CDC"),
("wrong array read addr domain even marked",base.replace("buffer.q[raddr]","buffer.q[waddr]"),"CDC"),
("invalid array slice",base.replace("buffer.q[raddr][7:0]","buffer.q[raddr][8:0]"),"ARRAY_RANGE"),
("wrong word index constant",base.replace("buffer.q[raddr]","buffer.q[8]"),"ARRAY_INDEX"),
("wrong guard domain",base.replace("else if_cdc (rd_take)","else if_cdc (wr_take)"),"CDC"),
("width mismatch in cdc",base.replace("buffer.q[raddr][7:0]","buffer.q[raddr][3:0]"),"CDC_WIDTH"),
("wrong instance address domain",base.replace(".raddr(raddr)",".raddr(waddr)"),"PIN_DOMAIN"),
("wrong instance enable domain",base.replace(".rd_take(rd_take)",".rd_take(wr_take)"),"PIN_DOMAIN"),
("wrong instance output explicit width",base.replace(".raddr(wire [2:0] raddr)",".raddr(wire [3:0] raddr)"),"PIN_WIDTH"),
("untyped instance output",base.replace(".raddr(wire [2:0] raddr)",".raddr(raddr)"),"PIN_DIRECTION"),
("unknown pin",base.replace(".raddr(raddr)",".raddrX(raddr)"),"PIN_UNKNOWN"),
("missing pin",base.replace("        .raddr(raddr),\n",""),"PIN_MISSING"),
("wrong clock pin",base.replace("fifo_storage u_storage (\n        .wr_clk(wr_clk)","fifo_storage u_storage (\n        .wr_clk(wr_take)"),"CLOCK_BIND"),
("wrong reset pin",base.replace(".rst(rst)",".rst(wr_clk)"),"RESET_BIND"),
("cdc scope local to branch",base.replace("else if_cdc (rd_take) begin\n        rd_data.d = buffer.q[raddr][7:0];\n    end","else if_cdc (rd_take) begin\n        rd_data.d = 8'd0;\n    end else begin\n        rd_data.d = buffer.q[raddr][7:0];\n    end"),"CDC"),
("if_cdc permits single statement",base.replace("else if_cdc (rd_take) begin\n        rd_data.d = buffer.q[raddr][7:0];\n    end","else if_cdc (rd_take) rd_data.d = buffer.q[raddr][7:0];"),None),
("unnecessary cdc merely warning",base.replace("if (wr_take) begin\n        buffer","if_cdc (wr_take) begin\n        buffer"),None),
("wrong protocol same domain intentionally unproven",base.replace("wire rd_take = rd_en && !empty;","wire rd_take = rd_en;"),None),
("partial write legal",base.replace("buffer.d[waddr][7:0] = din;","buffer.d[waddr][3:0] = din[3:0];"),None)
]
renamed="""module producer(inclk local_clk; input a @(posedge local_clk); output q.q;);
reg q @(posedge local_clk); q.d=a; endmodule
module consumer(inclk receive_clk; input a @(posedge receive_clk); output y.q;);
reg y @(posedge receive_clk); y.d=a; endmodule
module parent(inclk fast; inclk slow; input msg @(posedge fast); output out;);
producer u_p(.local_clk(fast),.a(msg),.q(wire v));
consumer u_c(.receive_clk(slow),.a(v.sync(3)),.y(wire out)); endmodule
"""
tests.extend([
 ("renamed formal clock mapping and inline instance sync",renamed,None),
 ("renamed domain actually checked",renamed.replace(".a(v.sync(3))",".a(v)"),"PIN_DOMAIN"),
 ("same actual clock accepts direct connection",renamed.replace(".receive_clk(slow),.a(v.sync(3))",".receive_clk(fast),.a(v)"),None),
 ("unknown Verilog black box not guessed",renamed.replace("consumer u_c","opaque u_c"),"INSTANCE_MODULE")
])
passed=0
for name,src,want in tests:
    er=None;warn=[];m={}
    try:_,m,warn=compile_source(src,3)
    except Error as ex:er=str(ex)
    ok=(er is None) if want is None else (er is not None and er.startswith(f"error[{want}]"))
    if name=="correct hierarchy+cdc":
        rec=[r for r in m["fifo_storage"] if r["kind"]=="cdc_data"]
        ok=ok and len(rec)==1 and len(rec[0]["source_nets"])==64 and rec[0]["guards"]==["!(rd_rst_busy)","rd_take"] and len([r for r in m["async_fifo"] if r["kind"]=="instance"])==2
        ok=ok and m["async_fifo"][0]["pin_domains"]["waddr"]["domain"]==("posedge","wr_clk") and m["async_fifo"][0]["pin_domains"]["raddr"]["domain"]==("posedge","rd_clk")
    if name=="unnecessary cdc merely warning":ok=ok and any("W_CDC_UNUSED" in w for w in warn)
    passed+=bool(ok)
    print("PASS" if ok else "FAIL",name,er or "; ".join(w for w in warn if "W_CDC_" in w))
print(f"{passed}/{len(tests)} compiler cases passed")
assert passed==len(tests)
