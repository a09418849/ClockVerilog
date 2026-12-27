#!/usr/bin/env python3
import pathlib,json,sys
trace=pathlib.Path(sys.argv[1])
expected=json.loads(pathlib.Path("generated/pulse_expected.json").read_text())
observed={k:bits for _,k,bits in (x.split() for x in trace.read_text().splitlines() if x.startswith("P "))}
errors=[(k,exp,observed.get(k)) for k,exp in expected.items() if observed.get(k)!=exp]
names=["rise","fall","cnt","cnt_rst","cnt(1)","bare_cnt"]
widths=[3,3,3,3,3,1];max_runs={}
for i,n in enumerate(names):
    longest=run=0
    for k in sorted(map(int,expected)):
        b=observed.get(str(k),"??????")[i]
        run=run+1 if b=="1" else 0
        longest=max(longest,run)
    max_runs[n]=longest
    assert longest<=widths[i], (n,longest,widths[i])
assert not errors, errors
result={"passed":True,"cycles":len(expected),"event_samples":len(expected)*len(names),"max_contiguous_high_samples":max_runs,"errors":errors}
print(json.dumps(result,indent=2))
