#!/usr/bin/env python3
"""Deterministic directed and randomized tests with an independent cycle model.
Samples PRE and POST after settling, not simulation delta cycles.
"""
import json,random,pathlib
from collections import Counter
P=pathlib.Path("generated"); P.mkdir(exist_ok=True)
PERIOD=20
def bit(n,w):return f"{w}'h{n:x}"
def generate_tb(name,top,clock,inputs,outputs,rows,expect,state_name,codes,stats):
    tb=f"`timescale 1ns/1ps\nmodule tb_{name};\n    reg {clock};\n"
    for k,w in inputs.items():tb+=f"    reg {f'[{w-1}:0] ' if w>1 else ''}{k};\n"
    for k,w in outputs.items():tb+=f"    wire {f'[{w-1}:0] ' if w>1 else ''}{k};\n"
    tb+=f"    {top} u_dut(.{clock}({clock}), "+", ".join(f".{k}({k})" for k in list(inputs)+list(outputs))+");\n"
    tb+=f"    initial begin\n        {clock} = 1'b0;\n"
    fmt=" ".join("%h" for _ in outputs)
    params=", ".join(outputs)
    for i,r in enumerate(rows):
        tb+="        "+" ".join(f"{k} = {bit(r[k],w)};" for k,w in inputs.items())+"\n"
        tb+=f'        #8; $display("PRE {i} {fmt}", {params});\n'
        tb+=f'        $display("STATE PRE {i} %h", u_dut.{state_name});\n'
        tb+=f"        #2; {clock} = 1'b1;\n"
        tb+=f'        #6; $display("POST {i} {fmt}", {params});\n'
        tb+=f'        $display("STATE POST {i} %h", u_dut.{state_name});\n'
        tb+=f"        #4; {clock} = 1'b0;\n"
    tb+='        $finish;\n    end\nendmodule\n'
    (P/f"tb_{name}.v").write_text(tb)
    (P/f"{name}_expected.json").write_text(json.dumps({"period_ns":PERIOD,"inputs":inputs,"outputs":outputs,"rows":rows,"expected":expect,"state_signal":state_name,"state_encoding":codes,"coverage":stats},indent=2)+"\n")

# FSM test: priority, holding, wrap, reset abort, all four states.
rng=random.Random(91720);rows=[];ex={};cov=Counter();st=None;res=None;pipe=[None]*3
inp={"rst":1,"start":1,"finish":1,"cancel":1,"consume":1,"data":8}
out={"ready":1,"busy":1,"valid":1,"result":8}
codes={"IDLE":1,"WAITING":2,"REPORT":4,"DRAIN":8}
def one_out(s,reset,data):
    return [int(s=="IDLE" and not reset),int(s=="WAITING" and not reset),int(s=="REPORT" and not reset),data]
def one_step(r):
    global st,res,pipe
    i=len(rows);rows.append(r);sync=pipe[-1];old=st
    if i>=4:ex[f"PRE {i}"]={"out":one_out(st,sync,res),"state":codes[st],"time_ns":i*PERIOD+8}
    if sync:
        if st not in ("IDLE",None):cov["reset_abort"]+=1
        st="IDLE";res=0
    elif st=="IDLE":
        if r["start"]:st="WAITING";res=r["data"];cov["accepted"]+=1
    elif st=="WAITING":
        if r["cancel"]:
            st="DRAIN";cov["cancelled"]+=1
            if r["finish"]:cov["cancel_over_finish"]+=1
        elif r["finish"]:
            st="REPORT";res=(res+r["data"])&255;cov["completed"]+=1
        else:cov["wait_cycles"]+=1
    elif st=="REPORT":
        if r["consume"]:st="DRAIN";cov["consumed"]+=1
        else:cov["report_hold_cycles"]+=1
    elif st=="DRAIN":st="IDLE"
    pipe=[r["rst"],*pipe[:-1]]
    if st is not None:cov["state_"+st]+=1
    if old is not None and st is not None:cov[f"edge_{old}_to_{st}"]+=1
    if i>=3:ex[f"POST {i}"]={"out":one_out(st,pipe[-1],res),"state":codes[st],"time_ns":i*PERIOD+16}
def one(**kw):one_step({k:kw.get(k,0) for k in inp})
for _ in range(8):one(rst=1)
for _ in range(5):one()
# directed: wait hold -> finish -> report hold -> consume -> drain -> idle
one(start=1,data=240);one(data=70);one(finish=1,data=45)
one();one();one(consume=1);one()
one(start=1,data=10);one(finish=1,cancel=1,data=5);one()
# directed reset during waiting
one(start=1,data=90)
for _ in range(8):one(rst=1)
for _ in range(5):one()
for i in range(600):
    reset=120<=i<128 or 380<=i<388
    one(rst=int(reset),start=int(not reset and rng.random()<.48),finish=int(not reset and rng.random()<.35),cancel=int(not reset and rng.random()<.16),consume=int(not reset and rng.random()<.35),data=rng.randrange(256))
assert all(cov[k]>0 for k in ("cancel_over_finish","wait_cycles","report_hold_cycles","reset_abort","state_DRAIN"))
generate_tb("onehot","onehot_controller","clk",inp,out,rows,ex,"ctrl_cur",codes,dict(cov))

# APB model: request driver retains offered payload until handshake;
# PREADY independent of SETUP. Memory emulator uses byte masks and readbacks.
# Model exact earlier master: idle bubble after each completion.
rng=random.Random(44912);rows=[];ex={};cov=Counter();pipe=[None]*3;st=None
addr=wr=wdata=strb=rdata=err=done=None;pending=None;offered=None
inp={"rst":1,"req_valid":1,"req_addr":32,"req_write":1,"req_wdata":32,"req_strb":4,"PREADY":1,"PRDATA":32,"PSLVERR":1}
out={"req_ready":1,"PSEL":1,"PENABLE":1,"PSTRB":4,"PPROT":3,"PADDR":32,"PWRITE":1,"PWDATA":32,"rdata":32,"error":1,"done":1}
codes={"IDLE":0,"SETUP":1,"ACCESS":2}
mem={i*4:rng.getrandbits(32) for i in range(32)}
trans=[];observed_wait=0
def apb_out(s,rst):
    return [int(s=="IDLE" and not rst),int(s in ("SETUP","ACCESS")),int(s=="ACCESS"),strb if wr else 0,0,addr,wr,wdata,rdata,err,done]
def apb_step(r):
    global st,addr,wr,wdata,strb,rdata,err,done,pending,offered,pipe,observed_wait
    i=len(rows);rows.append(r);sync=pipe[-1];old=st
    if i>=4:ex[f"PRE {i}"]={"out":apb_out(st,sync),"state":codes[st],"time_ns":i*PERIOD+8}
    if sync:
        if pending is not None:cov["aborted_by_reset"]+=1;pending=None;observed_wait=0
        st="IDLE";addr=wr=wdata=strb=rdata=err=done=0
    else:
        done=0
        if st=="IDLE" and r["req_valid"]:
            st="SETUP";addr=r["req_addr"];wr=r["req_write"];wdata=r["req_wdata"];strb=r["req_strb"]
            assert pending is None
            pending=(addr,wr,wdata,strb);cov["accepted"]+=1;offered=None;observed_wait=0
        elif st=="SETUP":
            assert pending is not None
            st="ACCESS";cov["setup_cycles"]+=1
            if r["PREADY"]:cov["pready_high_in_setup"]+=1
        elif st=="ACCESS":
            assert pending==(addr,wr,wdata,strb)
            if r["PREADY"]:
                done=1;err=r["PSLVERR"]
                if wr:
                    cov["writes"]+=1
                    if strb not in (0,15):cov["partial_write"]+=1
                    if not err:
                        mask=sum(255<<(8*b) for b in range(4) if strb&(1<<b))
                        mem[addr]=(mem[addr]&~mask)|(wdata&mask)
                else:
                    cov["reads"]+=1;rdata=r["PRDATA"]
                    assert rdata==mem[addr]
                cov["completed"]+=1;cov["error_responses"]+=err
                cov["zero_wait" if not observed_wait else "with_wait"]+=1
                trans.append({"cycle":i,"addr":addr,"write":wr,"wdata":wdata,"strb":strb if wr else 0,"prdata":r["PRDATA"],"error":err,"wait_cycles":observed_wait})
                pending=None;observed_wait=0;st="IDLE"
            else:
                cov["wait_cycles"]+=1;observed_wait+=1
        if r["req_valid"] and old!="IDLE":cov["busy_request_not_accepted"]+=1
    pipe=[r["rst"],*pipe[:-1]]
    if st is not None:cov["state_"+st]+=1
    if i>=3:ex[f"POST {i}"]={"out":apb_out(st,pipe[-1]),"state":codes[st],"time_ns":i*PERIOD+16}
def apb(reset=0,valid=None,offer=None,pready=None,errbit=None):
    global offered
    if reset:offered=None
    if offer is not None:offered=offer
    if valid is None:valid=offered is not None
    # Drive new invalid payload while req_valid=0 to test payload capture.
    a,w,d,s=offered if offered is not None else (rng.randrange(32)*4,rng.randrange(2),rng.getrandbits(32),rng.randrange(16))
    ready=int(rng.random()<.53) if pready is None else pready
    e=int(rng.random()<.13) if errbit is None else errbit
    rd=mem.get(addr,0) if st=="ACCESS" else rng.getrandbits(32)
    apb_step({"rst":reset,"req_valid":int(valid),"req_addr":a,"req_write":w,"req_wdata":d,"req_strb":s,"PREADY":ready,"PRDATA":rd,"PSLVERR":e})
# Boot; directed write+partial write+read (incl errors and stalls).
for _ in range(8):apb(reset=1,valid=0,pready=0)
for _ in range(5):apb(valid=0)
apb(offer=(4,1,0xaabbccdd,15),pready=1,errbit=0)
apb(valid=0,pready=1,errbit=0)
apb(valid=0,pready=1,errbit=0)
apb(offer=(4,1,0x11223344,5),pready=1,errbit=0)
apb(valid=0,pready=1,errbit=0)
for _ in range(4):apb(valid=0,pready=0,errbit=1)
apb(valid=0,pready=1,errbit=0)
apb(offer=(4,0,0,15),pready=1,errbit=0)
apb(valid=0,pready=1,errbit=1)
apb(valid=0,pready=1,errbit=1)
# abort an accepted transfer while PREADY low, hold reset long enough.
apb(offer=(8,0,0,0),pready=0);apb(valid=0,pready=0)
for _ in range(8):apb(reset=1,valid=0,pready=0)
for _ in range(5):apb(valid=0)
for i in range(1040):
    reset=280<=i<290 or 690<=i<700
    if not reset and offered is None and rng.random()<.73:
        offered=(rng.randrange(32)*4,rng.randrange(2),rng.getrandbits(32),rng.randrange(16))
    apb(reset=int(reset),valid=False if reset else None,pready=0 if reset else None)
# Drain remaining request/transaction.
for _ in range(20):apb(valid=offered is not None,pready=1,errbit=0)
assert pending is None and offered is None
assert cov["accepted"]==cov["completed"]+cov["aborted_by_reset"]
assert all(cov[k]>0 for k in ("reads","writes","partial_write","zero_wait","with_wait","error_responses","busy_request_not_accepted","aborted_by_reset","pready_high_in_setup"))
generate_tb("apb_master","apb_master","pclk",inp,out,rows,ex,"state_apb_cur",codes,dict(cov))
# Identical stimuli and expectations; only private state encoding changes.
one_codes={"IDLE":1,"SETUP":2,"ACCESS":4}
x={k:{**v,"state":1<<v["state"]} for k,v in ex.items()}
generate_tb("apb_onehot","apb_onehot","pclk",inp,out,rows,x,"state_apb_cur",one_codes,dict(cov))
(P/"apb_transactions_expected.json").write_text(json.dumps(trans,indent=2)+"\n")
print("onehot cycle and APB vectors generated; APB:",dict(cov))
