#!/usr/bin/env python3
"""Independent queue scoreboard. No internal RTL signals are used."""
import argparse,json,collections,pathlib,re
p=argparse.ArgumentParser();p.add_argument("trace");p.add_argument("meta");p.add_argument("--out");a=p.parse_args()
m=json.loads(pathlib.Path(a.meta).read_text());edges={(x["side"],x["edge"]):x["phase"] for x in m["edges"]}
queue=collections.deque();pending={};counts=collections.Counter();phase=collections.defaultdict(collections.Counter);errors=[];seen=set();epoch=0;done=False;maxq=0
def chk(ok,detail):
    if not ok:errors.append(detail)
for line in pathlib.Path(a.trace).read_text().splitlines():
    if line.startswith("RESET "):
        counts["flushed_words"]+=len(queue);queue.clear();epoch+=1;counts["resets"]+=1
        continue
    if line.startswith("RESET_PROBE "):
        tokens=line.split()
        counts["sync_reset_probes"]+=1
        chk(tokens[2:8]==["1","1","1","1","0","0"] and tokens[8]=="00",
            "synchronous reset not fully asserted after both clocks sampled: "+line)
        continue
    if line=="DONE":done=True;continue
    if not line.startswith(("PRE ","POST ")):continue
    f=line.split();tag,side,t=f[:3];t=int(t);edge=t+(1 if tag=="PRE" else -3);key=(side,edge);ph=edges.get(key,"unknown");pm=phase[ph]
    rst,we,re_,din,full,empty,wb,rb,wa,rv,data=f[3:]
    if tag=="PRE":
        chk(key in edges,f"unexpected edge {key}");chk(key not in seen,f"duplicate {key}");seen.add(key)
        if rst=="1":
            chk(we==re_=="0",f"external contract violated during raw reset @ {t}")
            counts["reset_edges_skipped"]+=1;pending[key]=(None,epoch,din);continue
        critical=[rst,we,re_,full,empty,wb,rb,wa,rv]
        if any(v not in ("0","1") for v in critical):
            errors.append(f"unknown control @ {t}: {line}");continue
        busy=wb if side=="W" else rb;block=full if side=="W" else empty;enable=we if side=="W" else re_
        chk(busy=="0" or block=="1",f"busy without blocked flag @ {t}")
        if rst=="1":chk(wb==rb=="1",f"raw reset not blocking @ {t}")
        accept=rst=="0" and busy=="0" and block=="0" and enable=="1"
        counts[side+"_edges"]+=1;pm[side+"_edges"]+=1
        if enable=="1" and block=="1" and busy=="0" and rst=="0":
            k="overflow_blocked" if side=="W" else "underflow_blocked";counts[k]+=1;pm[k]+=1
        if busy=="1" and enable=="1":counts["busy_requests_blocked"]+=1
        pending[key]=(accept,epoch,din)
    else:
        if key not in pending:errors.append(f"post without pre {key}");continue
        accept,old_epoch,old_data=pending.pop(key)
        if old_epoch!=epoch or accept is None:continue
        actual=wa if side=="W" else rv
        chk(actual==str(int(accept)),f"{side} ack @ {t}: expected {int(accept)}, got {actual}")
        if accept:
            k="writes" if side=="W" else "reads";counts[k]+=1;pm[k]+=1
            if side=="W":
                try:queue.append(int(old_data,16))
                except ValueError:errors.append(f"unknown written word @ {t}: {old_data}")
                maxq=max(maxq,len(queue));chk(len(queue)<=8,f"overflow @ {t}: occupancy {len(queue)}")
            else:
                if not queue:errors.append(f"underflow @ {t}")
                else:
                    expected=queue.popleft()
                    try:chk(int(data,16)==expected,f"read mismatch @ {t}: expected {expected:02x}, got {data}")
                    except ValueError:errors.append(f"unknown read @ {t}: {data}")
                if ph=="final_drain":counts["final_drain_reads"]+=1
chk(counts["sync_reset_probes"]==len(m["reset_epochs"]),"missing sync reset probes");chk(done,"missing DONE");chk(seen==set(edges),f"missing edges: {len(set(edges)-seen)}");chk(not pending,"unpaired pre/post");chk(epoch==len(m["reset_epochs"]),"missing reset")
chk(maxq==8,f"never filled to 8: {maxq}");chk(not queue,f"final queue not empty: {list(queue)}")
chk(counts["writes"]>40 and counts["reads"]>40,"insufficient pointer wraps")
chk(counts["overflow_blocked"]>0 and counts["underflow_blocked"]>0,"missing full/empty stress")
out={"passed":not errors,"seed":m["seed"],"periods_ns":m["periods"],"max_occupancy":maxq,"counts":dict(counts),"phases":{k:dict(v) for k,v in phase.items()},"errors":errors[:100],"error_count":len(errors)}
s=json.dumps(out,indent=2);print(s)
if a.out:pathlib.Path(a.out).write_text(s+"\n")
raise SystemExit(bool(errors))
