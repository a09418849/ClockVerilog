#!/usr/bin/env python3
"""Deterministic multi-rate stimulus; edge observations scored independently."""
import random, pathlib, json, argparse
from collections import defaultdict
p=argparse.ArgumentParser();p.add_argument("--seed",type=int,default=817);p.add_argument("--reverse",action="store_true");p.add_argument("--drift",action="store_true");p.add_argument("--out",default="generated/tb_fifo.v");a=p.parse_args()
rng=random.Random(a.seed); ev=defaultdict(list); meta=[]
wp,rp=(22,26) if a.drift else (30,20) if a.reverse else (20,30)
# Fixed phase tests separate posedges by 5 ns; drift sweeps relative phase (>=1 ns).
# Pauses hold low, never shorten high.
end=10600
resets=[(1,163),(2381,2993),(6211,6893)]
pauses={"W":[(6160,6510)],"R":[(2310,2710),(6150,6590)]}
def phase(t):
    if t<350:return "initial"
    if t<800:return "fill"
    if t<1370:return "drain"
    if t<2381:return "random1"
    if t<3400:return "reset_pause"
    if t<3900:return "fill2"
    if t<4500:return "drain2"
    if t<6211:return "random2"
    if t<7350:return "both_pause"
    if t<9700:return "random3"
    return "final_drain"
def requests(t,s):
    if any(start-5<=t<=stop+5 for start,stop in resets):return 0
    f=phase(t)
    if f in ("initial","reset_pause","both_pause"):return 1
    if f.startswith("fill"):return int(s=="W")
    if "drain" in f:return int(s=="R")
    return int(rng.random()<(0.69 if s=="W" else 0.61))
def trace(t,s,tag):
    args="rst, wr_en, rd_en, din, full, empty, wr_rst_busy, rd_rst_busy, wr_ack, rd_valid, rd_data"
    ev[t].append(f'$display("{tag} {s} {t} %b %b %b %h %b %b %b %b %b %b %h", {args});')
for start,stop in resets:
    ev[start].append("rst = 1'b1; wr_en = 1'b0; rd_en = 1'b0;");ev[start].append(f'$display("RESET {start}");')
    ev[stop-2].append(f'$display("RESET_PROBE {stop-2} %b %b %b %b %b %b %h", wr_rst_busy, rd_rst_busy, full, empty, wr_ack, rd_valid, rd_data);')
    ev[stop].append("rst = 1'b0;")
for s,per,offset,clk,req in [('W',wp,10,'wr_clk','wr_en'),('R',rp,15,'rd_clk','rd_en')]:
    for t in range(offset,end-5,per):
        if any(lo<=t<hi for lo,hi in pauses[s]):continue
        # input changes 4 ns before sampling, before pre trace
        ev[t-4].append(f"{req} = 1'b{requests(t,s)};")
        if s=="W":ev[t-4].append(f"din = 8'h{rng.randrange(256):02x};")
        trace(t-1,s,"PRE");ev[t].append(f"{clk} = 1'b1;")
        trace(t+3,s,"POST");ev[t+per//2].append(f"{clk} = 1'b0;")
        meta.append({"edge":t,"side":s,"phase":phase(t)})
ev[4].append("wr_clk = 1'b0;")
ev[5].append("rd_clk = 1'b0;")
h="""`timescale 1ns/1ps
module tb_fifo;
  reg wr_clk, rd_clk, rst, wr_en, rd_en;
  reg [7:0] din;
  wire full, empty, wr_rst_busy, rd_rst_busy, wr_ack, rd_valid;
  wire [7:0] rd_data;
  async_fifo u_dut(.wr_clk(wr_clk), .rd_clk(rd_clk), .rst(rst), .wr_en(wr_en), .rd_en(rd_en), .din(din),
    .full(full), .empty(empty), .wr_rst_busy(wr_rst_busy), .rd_rst_busy(rd_rst_busy),
    .wr_ack(wr_ack), .rd_valid(rd_valid), .rd_data(rd_data));
  initial begin
    rst=0; wr_en=0; rd_en=0; din=0;
"""
lines=[h];prev=0
for t,items in sorted(ev.items()):
    lines.append(f"    #{t-prev};")
    lines.extend("    "+x for x in items);prev=t
lines+=['    #20; $display("DONE"); $finish;', '  end','endmodule','']
path=pathlib.Path(a.out);path.write_text("\n".join(lines))
path.with_suffix(".json").write_text(json.dumps({"seed":a.seed,"periods":[wp,rp],"reset_epochs":resets,"pauses":pauses,"edges":sorted(meta,key=lambda x:x["edge"])},indent=2)+"\n")
