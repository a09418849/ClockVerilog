#!/usr/bin/env python3
"""Generate pulse FSM coverage and independently expected outputs by sampled-cycle model."""
import random,pathlib,json
spec=[("rise","rise",1,3),("fall","fall",1,3),("repeat","cnt",3,3),("once","cnt_rst",3,3),("fast","cnt",1,3),("bare","cnt",5,1)]
s="module pulse_test(\n    inclk clk;\n    inrst rst;\n"
for name,mode,n,width in spec:s+=f"    input src_{name} @(posedge clk);\n    output out_{name}.q;\n"
s+=");\n"
for name,mode,n,width in spec:
    method=mode if n==1 and mode in ("rise","fall") else f"{mode}({n})"
    if name!="bare":method+=f".pulse({width})"
    s+=f"""    reg out_{name} @(posedge clk);
    fsm state_{name} @(posedge clk);
    state_{name} begin
        statrst rst.sync(3) -> RUN_{name} begin
            out_{name}.d = 1'b0;
        end
        case RUN_{name} ('b0) begin
            if (src_{name}.{method}) -> RUN_{name} begin
                out_{name}.d = 1'b1;
            end else -> RUN_{name} begin
                out_{name}.d = 1'b0;
            end
        end
        default : RUN_{name};
    end
"""
s+="endmodule\n"
rng=random.Random(719); cycles=120
rst=[int(k<8 or 76<=k<85) for k in range(cycles)]
wave=[]
for k in range(cycles):
    # Deliberately create edges DURING pulse, sustained high, midcount lows,
    # cnt_rst low+high while busy, and a second reset.
    edge=int((k%6) in (1,3,4)) if k<42 else int(rng.random()<.45)
    group=int(k>=12 and (k<44 or 45<=k<48 or 50<=k<53 or 55<=k<70 or k>=88))
    wave.append([edge,1-edge,group,group,1 if k>=12 else 0,group])
# Model at sampled clock edges, independent of generated HDL text.
class Event:
    def __init__(self,mode,n,p):self.mode=mode;self.n=n;self.p=p;self.rem=0;self.gap=0;self.pending=False;self.prev=None;self.count=0
    def sample(self,b,reset):
        prev=self.prev
        if reset:
            self.rem=0;self.gap=0;self.pending=False;self.prev=None;self.count=0;return 0
        self.prev=b
        if self.rem:
            self.rem-=1
            if not self.rem:self.gap=1
            return 1
        if self.pending:
            assert not self.gap
            self.pending=False
            self.rem=self.p-1
            if self.p==1:self.gap=1
            return 1
        if self.mode in ("rise","fall"):
            hit=(prev==0 and b==1) if self.mode=="rise" else (prev==1 and b==0)
        else:
            if not b:self.count=0;hit=False
            else:hit=self.count==self.n-1
            if b and not hit and self.count<self.n-1:self.count+=1
        if hit:
            if self.mode=="cnt":self.count=0
            if self.mode=="cnt_rst":self.count=self.n
        if self.gap:
            self.gap=0;self.pending=hit
            return 0
        if hit:
            self.rem=self.p-1
            if self.p==1:self.gap=1
            return 1
        return 0
events=[Event(m,n,p) for _,m,n,p in spec]
expected={}
for k,row in enumerate(wave):
    # At edge k the old three-stage reset serial shift holds input k-3.
    if k<3:continue
    expected[k]="".join(str(ev.sample(b,rst[k-3])) for ev,b in zip(events,row))
h="`timescale 1ns/1ps\nmodule tb_pulse;\n  reg clk,rst;\n"
for name,_,_,_ in spec:h+=f"  reg src_{name}; wire out_{name};\n"
h+="  pulse_test u_dut(.clk(clk),.rst(rst),"+", ".join(f".src_{n}(src_{n}),.out_{n}(out_{n})" for n,_,_,_ in spec)+");\n  initial begin\n    clk=0; rst=1;\n"
for k,row in enumerate(wave):
    h+=f"    rst=1'b{rst[k]}; "+" ".join(f"src_{n}=1'b{v};" for (n,_,_,_),v in zip(spec,row))+"\n"
    h+="    #5; clk=1; #1;\n"
    h+=f'    $display("P {k} '+ "%b"*len(spec)+'", '+", ".join(f"out_{n}" for n,_,_,_ in spec)+");\n"
    h+="    #4; clk=0;\n"
h+="    $finish;\n  end\nendmodule\n"
pathlib.Path("generated/tb_pulse.v").write_text(h)
pathlib.Path("generated/pulse_expected.json").write_text(json.dumps(expected,indent=2)+"\n")
