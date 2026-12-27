#!/usr/bin/env python3
"""Prototype HDL -> Verilog-2001. No RTL templates keyed to module names."""
import argparse, dataclasses, re, sys, json, pathlib, functools, collections
from dataclasses import dataclass, field
from typing import Any

# Source spans survive parsing and accompany type/lowering diagnostics.
LOC={}; SOURCE=""
class Error(Exception):
    def __init__(self,code,msg,help=None):
        super().__init__(f"error[{code}]: {msg}");self.code=code;self.span=None;self.help=help
    def render(self,path,source):
        if self.span is None:return str(self)+(f"\n  = help: {self.help}" if self.help else "")
        a,b=self.span;line=source.count("\n",0,a)+1;start=source.rfind("\n",0,a)+1;col=a-start+1
        row=source[start:source.find("\n",a) if "\n" in source[a:] else len(source)]
        gutter=" "*len(str(line));width=max(1,min(b-a,len(row)-col+1))
        return f"{self}\n {gutter}--> {path}:{line}:{col}\n {gutter} |\n {line} | {row}\n {gutter} | {' '*(col-1)}{'^'*width}"+(f"\n {gutter} = help: {self.help}" if self.help else "")
def fail(code,msg,help=None): raise Error(code,msg,help)
def parsed(fn):
    @functools.wraps(fn)
    def run(self,*args,**kw):
        start=self.i
        try:
            out=fn(self,*args,**kw)
            if out is not None:LOC[id(out)]=(self.spans[start][0],self.spans[max(start,self.i-1)][1])
            return out
        except Error as ex:
            if ex.span is None:ex.span=self.spans[min(self.i,len(self.spans)-1)]
            raise
    return run
def checked(fn):
    @functools.wraps(fn)
    def run(self,x,*args,**kw):
        try:return fn(self,x,*args,**kw)
        except Error as ex:
            if ex.span is None:ex.span=LOC.get(id(x))
            raise
    return run
def source_stem(x):
    x=peel(x)
    if x.op=="id":return x.args[0]
    if x.op=="member":return source_stem(x.args[0])+"_"+x.args[1]
    if x.op in ("slice","index"):
        return source_stem(x.args[0])+"_"+"_".join(str(event_int_key(a).args[0]) for a in x.args[1:])
    if x.op=="method":
        return source_stem(x.args[0])+"_"+x.args[1]+''.join("_"+str(event_int_key(a).args[0]) for a in x.args[2:])
    return re.sub(r"[^A-Za-z0-9_$]+","_",str(x)).strip("_")
def domtext(d):return f"@({d[0]} {d[1]})" if d else "constant / no clock"

TOKEN=r"//[^\n]*|/\*[\s\S]*?\*/|\s+|\d+'[bBdDhHoO][0-9a-fA-F_xXzZ]+|'[bB][01xXzZ_]+|'[xXzZ]|[0-9]+|\$clog2|[A-Za-z_][A-Za-z0-9_$]*|->|==|!=|<=|>=|&&|\|\||<<|>>|[(){}\[\],;:.=@+\-*/%&|^!~?<>]"
@dataclass(frozen=True)
class E:
    op:str
    args:tuple
def e(op,*a):return E(op,tuple(a))
def peel(x):
    while x.op=="group":x=x.args[0]
    return x
def temporal_alias(x):
    x=peel(x)
    while x.op in ("index","slice"):x=peel(x.args[0])
    return x.op=="method" and x.args[1] in ("sync","arst")
def event_int_key(x):
    if x.op!="lit":return x
    t=x.args[0];m=re.fullmatch(r"(\d+)'([bBdDhHoO])([0-9a-fA-F_]+)",t)
    if m:
        try:return e("lit",str(int(m[3].replace("_",""),{"b":2,"d":10,"h":16,"o":8}[m[2].lower()])))
        except ValueError:return x
    return x
def guard_key(x):
    x=peel(x)
    if x.op=="method" and x.args[1] in ("pulse","cnt","cnt_rst") and len(x.args)==3:
        base,method,n=x.args;n=event_int_key(n)
        if method=="pulse" and n==e("lit","1"):return guard_key(base)
        return e("method",guard_key(base),method,n)
    return E(x.op,tuple(guard_key(a) if isinstance(a,E) else a for a in x.args))
def const_value(x,env):
    op,a=x.op,x.args
    if op=="lit":
        t=a[0];m=re.fullmatch(r"(\d+)'([bBdDhHoO])([0-9a-fA-F_]+)",t)
        if m:
            try:return int(m[3].replace("_",""),{"b":2,"d":10,"h":16,"o":8}[m[2].lower()])
            except ValueError:fail("CONST",t)
        if t.isdigit():return int(t)
    if op=="id" and a[0] in env:return env[a[0]]
    if op=="group":return const_value(a[0],env)
    if op=="call" and a[0]=="$clog2" and len(a)==2:
        return max(0,(const_value(a[1],env)-1).bit_length())
    if op=="un":
        v=const_value(a[1],env);return {"!":int(not v),"~":~v,"+":v,"-":-v}[a[0]]
    if op=="bin":
        import operator
        lhs,rhs=const_value(a[1],env),const_value(a[2],env)
        ops={"+":operator.add,"-":operator.sub,"*":operator.mul,"/":operator.floordiv,"%":operator.mod,"<<":operator.lshift,">>":operator.rshift,"&":operator.and_,"|":operator.or_,"^":operator.xor,"==":operator.eq,"!=":operator.ne,"<":operator.lt,">":operator.gt,"<=":operator.le,">=":operator.ge,"&&":lambda a,b:bool(a and b),"||":lambda a,b:bool(a or b)}
        try:return int(ops[a[0]](lhs,rhs))
        except (KeyError,ValueError,ZeroDivisionError):fail("CONST","invalid constant operation")
    if op=="tern":return const_value(a[1] if const_value(a[0],env) else a[2],env)
    fail("CONST",f"expected compile-time integer: {x}")

@dataclass
class Assign:
    lhs:E; rhs:E
@dataclass
class If:
    cond:E; yes:list; no:list; cdc:bool=False
@dataclass
class Decl:
    kind:str; name:str; width:int=1; dom:Any=None; reset:Any=None; expr:Any=None; depth:int=0; rd:Any=None
@dataclass
class Port:
    kind:str; name:str; width:int=1; dom:Any=None; ref:Any=None
@dataclass
class FDecl:
    name:str; dom:tuple; reset:Any
@dataclass
class Arrow:
    target:str; actions:list
@dataclass
class State:
    name:str; encoding:str; stmts:list
@dataclass
class FBlock:
    name:str; roots:list; statrst:Any; cases:list; default:Any
@dataclass
class Instance:
    module:str; name:str; binds:list
@dataclass
class Module:
    name:str; ports:list; body:list; external:bool=False
class P:
    def __init__(self,s):
        self.ts=[];self.spans=[];self.consts={};at=0
        for m in re.finditer(TOKEN,s):
            if m.start()!=at:fail("LEX",f"unexpected token at offset {at}: {s[at:m.start()]!r}")
            at=m.end();t=m.group()
            if not(t.isspace() or t.startswith("//") or t.startswith("/*")):self.ts.append((t,s.count("\n",0,m.start())+1));self.spans.append((m.start(),m.end()))
        if at!=len(s):fail("LEX",f"unexpected suffix {s[at:at+20]}")
        self.ts.append(("<EOF>",s.count("\n")+1));self.spans.append((len(s),len(s)));self.i=0
    def peek(self,k=0):return self.ts[min(self.i+k,len(self.ts)-1)][0]
    def get(self):t=self.peek();self.i+=1;return t
    def accept(self,t):
        if self.peek()==t:self.i+=1;return True
        return False
    def need(self,t):
        if not self.accept(t):fail("SYNTAX",f"line {self.ts[self.i][1]}: expected {t!r}, got {self.peek()!r}")
    def name(self):
        t=self.get()
        if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_$]*",t):fail("SYNTAX",f"expected identifier, got {t}")
        if t.startswith("__") or t in ("if_cdc","cdc"):fail("RESERVED_NAME",t)
        return t
    def int(self):
        t=self.get()
        if not t.isdigit():fail("CONST",f"expected unsigned compile-time integer, got {t}")
        return int(t)
    def width(self):
        if not self.accept("["):return 1
        a=const_value(self.expr(),self.consts);self.need(":");b=const_value(self.expr(),self.consts);self.need("]")
        if b!=0 or not 0<=a<1024:fail("WIDTH","only [N:0], width 1..1024")
        return a+1
    def domain_inner(self):
        edge=self.get()
        if edge not in ("posedge","negedge"):fail("CLOCK","clock edge required")
        name=self.name()
        if self.accept("."):
            self.need("gt");self.need("(");g=self.expr();self.need(")")
            return (edge,name,g)
        return (edge,name)
    def event(self):
        self.need("@");self.need("(");d=self.domain_inner();r=None
        if self.accept("or"):r=self.domain_inner()
        self.need(")");return d,r
    @parsed
    def ports(self,ext=False):
        self.need("(");out=[]
        while self.peek()!=")":
            k=self.get()
            if k not in ("inclk","inrst","input","inout","output","outclk","outrst"):fail("PORT",f"unknown port {k}")
            if k in ("output","outclk","outrst") and ext:
                w=self.width() if k=="output" else 1;n=self.name();d=None
                if self.peek()=="@":
                    d,r=self.event()
                    if r:fail("PORT","external output annotation cannot have reset")
                out.append(Port(k,n,w,d))
            elif k in ("output","outclk","outrst"):
                n=self.name();ref=e("id",n)
                while self.accept("."):ref=e("member",ref,self.name())
                out.append(Port(k,n,ref=ref))
            else:
                w=self.width() if k in ("input","inout") else 1;n=self.name();d=None
                if self.peek()=="@":
                    d,r=self.event()
                    if r:fail("PORT","input event must have one clock only")
                if not ext and k in ("input","inout") and d is None:fail("INPUT_DOMAIN",n+" needs clock domain")
                out.append(Port(k,n,w,d))
            self.need(";")
        self.need(")");self.need(";");return out
    prec={"||":1,"&&":2,"|":3,"^":4,"&":5,"==":6,"!=":6,"<":7,">":7,"<=":7,">=":7,"<<":8,">>":8,"+":9,"-":9,"*":10,"/":10,"%":10}
    @parsed
    def expr(self,minp=0):
        start=self.i
        t=self.peek()
        if t in ("!","~","-","+"): self.get();x=e("un",t,self.expr(11))
        elif self.accept("("):x=e("group",self.expr());self.need(")")
        elif self.accept("{"):
            xs=[self.expr()]
            while self.accept(","):xs.append(self.expr())
            self.need("}");x=e("concat",*xs)
        elif re.fullmatch(r"\d+(?:'[bBdDhHoO][0-9a-fA-F_xXzZ]+)?|'[xXzZ]|'[bB][01xXzZ_]+",t):
            x=e("lit",self.get())
        else:
            n=self.get() if t=="$clog2" else self.name()
            if self.accept("("):
                args=[]
                if self.peek()!=")":
                    args.append(self.expr())
                    while self.accept(","):args.append(self.expr())
                self.need(")");x=e("call",n,*args)
            else:x=e("id",n)
        while True:
            LOC[id(x)]=(self.spans[start][0],self.spans[max(start,self.i-1)][1])
            if self.accept("."):
                m=self.name()
                if self.accept("("):
                    args=[]
                    if self.peek()!=")":
                        args.append(self.expr())
                        while self.accept(","):args.append(self.expr())
                    self.need(")");x=e("method",x,m,*args)
                elif m in ("sync","arst"):x=e("method",x,m)
                else:x=e("member",x,m)
            elif self.accept("["):
                a=self.expr()
                if self.accept(":"):b=self.expr();x=e("slice",x,a,b)
                else:x=e("index",x,a)
                self.need("]")
            elif self.peek() in self.prec and self.prec[self.peek()]>=minp:
                op=self.get();x=e("bin",op,x,self.expr(self.prec[op]+1))
            elif self.peek()=="?" and minp==0:
                self.get();a=self.expr();self.need(":");b=self.expr();x=e("tern",x,a,b)
            else:break
        return x
    def stmts(self):
        self.need("begin");l=[]
        while self.peek()!="end":
            if self.peek()=="<EOF>":fail("SYNTAX","unterminated block")
            l.append(self.statement())
        self.need("end");return l
    def action(self):
        return self.stmts() if self.peek()=="begin" else [self.statement()]
    @parsed
    def statement(self):
        if self.peek() in ("if","if_cdc"):
            cdc=self.get()=="if_cdc"
            self.need("(");c=self.expr();self.need(")")
            if self.peek()=="cdc":fail("CDC_SYNTAX","postfix cdc no longer supported","write if_cdc (condition) or else if_cdc (condition)")
            yes=self.action();no=self.action() if self.accept("else") else []
            return If(c,yes,no,cdc)
        if self.accept("->"):
            target=self.name()
            if self.accept(";"):return Arrow(target,[])
            return Arrow(target,self.stmts())
        lhs=self.expr();self.need("=");rhs=self.expr();self.need(";");return Assign(lhs,rhs)
    @parsed
    def decl(self):
        k=self.get()
        if k=="fsm":
            n=self.name();d,r=self.event();self.need(";");return FDecl(n,d,r)
        if k in ("parameter","localparam"):
            self.accept("int") or self.accept("integer")
            w=self.width() if self.peek()=="[" else 32
            n=self.name();self.need("=");x=self.expr();self.need(";")
            v=const_value(x,self.consts)
            if v<0 or v.bit_length()>w:fail("CONST_WIDTH",n)
            if n in self.consts:fail("DUP_NAME",n)
            self.consts[n]=v
            return Decl(k,n,w,expr=x)
        w=1 if k=="wirerst" else self.width();n=self.name()
        if k=="memory":
            self.need("[");lo=self.int();self.need(":");hi=self.int();self.need("]")
            if lo!=0 or hi<1:fail("MEMORY","requires [0:DEPTH-1]")
            self.need("@");self.need("(");d=self.domain_inner();self.need(",");rd=self.domain_inner();self.need(")");self.need(";")
            return Decl(k,n,w,d,depth=hi+1,rd=rd)
        depth=0
        if k=="reg" and self.accept("["):
            lo=self.int();self.need(":");hi=self.int();self.need("]")
            if lo!=0 or hi<1 or ((hi+1)&hi):fail("ARRAY_DEPTH","prototype requires [0:2^N-1]")
            depth=hi+1
        d=r=None
        if self.peek()=="@":d,r=self.event()
        if k in ("wire","wirerst"):
            if r:fail("DECL","wire cannot have reset event")
            self.need("=");x=self.expr();self.need(";");return Decl(k,n,w,d,expr=x)
        if not d:fail("CLOCK",n+" requires clock")
        self.need(";");return Decl(k,n,w,d,r,depth=depth)
    @parsed
    def instance(self):
        mod=self.name();name=self.name();self.need("(");binds=[]
        while self.peek()!=")":
            self.need(".");pin=self.name();self.need("(")
            if self.accept("wire"):
                w=self.width();n=self.name();d=None
                if self.peek()=="@":
                    d,r=self.event()
                    if r:fail("PIN_DOMAIN","annotation cannot have reset")
                binding=("out",n,w,d)
            elif self.accept("setclk"):binding=("outclk",self.name())
            elif self.accept("wirerst"):binding=("outrst",self.name())
            else:binding=("in",self.expr())
            self.need(")");binds.append((pin,binding))
            if not self.accept(","):break
        self.need(")");self.need(";")
        return Instance(mod,name,binds)
    @parsed
    def fblock(self,n):
        self.need("begin");roots=[];reset=None;cases=[];default=None
        while self.peek()!="end":
            t=self.peek()
            if t=="statrst":
                self.get();c=self.expr();a=self.statement()
                if not isinstance(a,Arrow):fail("FSM_RESET","statrst needs transition")
                if reset:fail("FSM_RESET","duplicate statrst")
                reset=(c,a)
            elif t=="case":
                self.get();name=self.name();self.need("(");enc=self.get();self.need(")")
                if not re.fullmatch(r"'[bB][01]+",enc):fail("FSM_ENCODING",enc)
                cases.append(State(name,enc,self.stmts()))
            elif t=="default":
                self.get()
                if default is not None:fail("FSM_DEFAULT","duplicate default")
                if self.accept(":"):
                    v=self.get();self.need(";");default=v
                else:default=self.stmts()
            elif t in ("wire","wirerst","localparam"):roots.append(self.decl())
            else:roots.append(self.statement())
        self.need("end")
        if default is None:fail("FSM_DEFAULT","explicit default required")
        return FBlock(n,roots,reset,cases,default)
    def parse(self):
        mods=[]
        while self.peek()!="<EOF>":
            self.consts={};ext=self.accept("extern");self.need("module");name=self.name();ports=self.ports(ext);body=[];fs=set()
            if ext:
                self.accept("endmodule");mods.append(Module(name,ports,body,True));continue
            while self.peek()!="endmodule":
                t=self.peek()
                if t=="<EOF>":fail("SYNTAX","unterminated module")
                if t in ("grayptr","memory"):
                    fail("REMOVED_PRIMITIVE",t+"; use ordinary registers and explicit CDC")
                if t in ("reg","wire","wirerst","fsm","parameter","localparam"):
                    v=self.decl();body.append(v)
                    if isinstance(v,FDecl):fs.add(v.name)
                elif t in fs and self.peek(1)=="begin":
                    body.append(self.fblock(self.get()))
                elif re.fullmatch(r"[A-Za-z_]\w*",t) and re.fullmatch(r"[A-Za-z_]\w*",self.peek(1)) and self.peek(2)=="(":
                    body.append(self.instance())
                else:body.append(self.statement())
            self.need("endmodule");mods.append(Module(name,ports,body))
        return mods

@dataclass
class R:
    width:int;dom:Any;v:str;kind:str="data";name:str=""
class C:
    def __init__(self,m,n,interfaces=None):
        self.gates={};self.consts={};self.interfaces=interfaces or {};self.signature={};self.instance_names=set();self.cdc_ctx=None;self.cdc_marks={};self.cdc_hits=set()
        self.m=m;self.min=n;self.syms={};self.regs={};self.mems={};self.fs={};self.local={};self.scope=None
        self.generated={};self.decs=[];self.assigns=[];self.seq=[];self.owners={};self.syncs={};self.arsts={};self.events={};self.event_uses={};self.warnings=[];self.manifest=[];self.state_names=set()
    def add(self,name,r):
        if name in self.syms or name in self.fs or name in self.mems or name in self.local or name in self.instance_names:fail("DUP_NAME",name)
        self.syms[name]=r
    def clock(self,d):
        if d is None:return
        if len(d)!=2:fail("CLOCK","gate must be elaborated on a sequential declaration")
        if d[1] not in self.syms or self.syms[d[1]].kind!="clock":fail("CLOCK",f"{d[1]} not inclk")
    def elaborated_clock(self,d):
        if d is None:return None
        if len(d)==2:self.clock(d);return d
        edge,clk,cond=d
        self.clock(("posedge",clk))
        if cond.op not in ("id","member","method") or (cond.op=="method" and cond.args[1]!="sync"):
            fail("GATE_ENABLE","gt requires a named enable or inline .sync")
        r=self.expr(cond,("posedge",clk))
        if r.width!=1:fail("GATE_ENABLE","one-bit enable required")
        key=(clk,r.v)
        if key not in self.gates:
            net=f"__gate_{len(self.gates)}"
            name=clk+"_gt_"+source_stem(cond)
            self.generated[net]=(name,"")
            self.gates[key]=net
            q=net+"_enable_latched"
            self.add(net,R(1,None,net,"clock",net))
            self.decs.extend([f"wire {net};",f"reg {q};"])
            self.seq.append(f"always @* begin\n    if (!{clk}) {q} = {r.v};\nend")
            self.assigns.append(f"assign {net} = {clk} & {q};")
            self.manifest.append({"kind":"clock_gate","source":clk,"output":net,"enable":r.v,"status":"REVIEW_GENERATED_CLOCK"})
        return edge,self.gates[key]
    def checkdom(self,a,b):
        if a is not None and b is not None and a!=b:
            fail("CDC",f"clock domain mismatch: found {domtext(a)}, expected {domtext(b)}",
                f"use .sync({self.min}) for supported single-bit CDC, or explicitly declare a data crossing using if_cdc; guards and addresses must remain local")
    @checked
    def resolve(self,ex):
        if ex.op=="id":
            n=ex.args[0]
            if n in self.local:return self.local[n]
            if n not in self.syms:fail("FORWARD_REF",n)
            r=self.syms[n]
            if r.kind in ("reg","grayptr"):fail("BARE_REG",n+".q required")
            if r.kind=="latch":fail("LATCH_READ",n+".latch.q required")
            if r.kind=="pad":fail("PAD_READ",n+".i.sync(n) required")
            return r
        if ex.op=="member":
            base,mem=ex.args
            if base.op=="member" and base.args[1]=="latch" and mem=="q":
                n=base.args[0].args[0]
                r=self.syms.get(n)
                if r is None or r.kind!="latch":fail("LATCH_READ",n)
                return R(r.width,r.dom,r.v,"data",n)
            if base.op!="id":fail("MEMBER","unsupported member")
            n=base.args[0]
            if mem=="cur":
                if self.scope!=n:fail("FSM_SCOPE",n+".cur private")
                return R(self.fs[n][1],self.fs[n][0].dom,"__state_"+n)
            if mem=="i":
                r=self.syms.get(n)
                if r is None or r.kind!="pad":fail("PAD_READ",n)
                return R(r.width,("dummy",n+"_i"),n,"pad_input",n)
            if n not in self.regs:fail("MEMBER",f"{n}.{mem} unavailable")
            d=self.regs[n]
            if mem=="q":
                if d.depth:fail("ARRAY_COMPLETE",n+".q[word][hi:lo] required")
                return R(d.width,d.dom,n,"data",n)
            if mem=="gray" and d.kind=="grayptr":return R(d.width,d.dom,"__gray_"+n,"gray",n)
            fail("PIN_DIRECTION",f"{n}.{mem} not readable")
        fail("EXPR","expected a readable reference")
    def literal(self,ex):
        return const_value(ex,self.consts)
        if ex.op!="lit":fail("CONST","integer literal required")
        t=ex.args[0];m=re.fullmatch(r"(\d+)'([bBdDhHoO])([0-9a-fA-F_]+)",t)
        if m:
            return int(m[3].replace("_",""),{"b":2,"d":10,"h":16,"o":8}[m[2].lower()])
        if t.isdigit():return int(t)
        fail("CONST",str(t))
    @checked
    def array_ref(self,x,member):
        # Exact syntax: array.q[word][hi:lo] or array.d[word][hi:lo].
        if x.op not in ("slice","index"):return None
        first=x.args[0]
        if first.op!="index":return None
        base,addr=first.args
        if base.op!="member" or base.args[1]!=member or base.args[0].op!="id":return None
        n=base.args[0].args[0];obj=self.regs.get(n)
        if obj is None or not obj.depth:return None
        h=self.literal(x.args[1]);l=self.literal(x.args[2]) if x.op=="slice" else h
        if h<l or h>=obj.width:fail("ARRAY_RANGE",n+f"[{h}:{l}] out of range")
        return obj,addr,h,l
    @checked
    def array_index(self,obj,addr,d):
        aw=(obj.depth-1).bit_length()
        old=self.cdc_ctx;self.cdc_ctx=None
        try:
            if addr.op=="lit":
                value=self.literal(addr)
                if not 0<=value<obj.depth:fail("ARRAY_INDEX",obj.name+f" word {value} out of range")
                return R(aw,None,f"{aw}'d{value}")
            r=self.expr(addr,d)
            if r.width!=aw:fail("ARRAY_INDEX",f"{obj.name}: expected {aw} word address bits, got {r.width}")
            return r
        finally:self.cdc_ctx=old
    def bank_net(self,obj,i,h,l):
        n=f"__arr_{obj.name}_{i}"
        if obj.width==1:return n
        return n+f"[{h}:{l}]"
    def bank_bits(self,obj,i,h,l):
        return [f"__arr_{obj.name}_{i}[{b}]" if obj.width>1 else f"__arr_{obj.name}_{i}" for b in range(l,h+1)]
    def cross(self,r,d,source_nets=None):
        if r.dom is None or d is None or r.dom==d:return r
        if self.cdc_ctx is None: self.checkdom(r.dom,d)
        if r.dom[0]=="dummy" or r.kind=="reset":fail("CDC_RESET","raw reset cannot be waived")
        if r.name not in self.regs and source_nets is None:
            fail("CDC_SOURCE","prototype cdc crossing requires explicit registered source .q; no combinational/port alias")
        target,guards,mark,endpoints=self.cdc_ctx
        dest=self.regs.get(target[1])
        if target[0]!="reg" or dest is None:
            fail("CDC_SINK","cdc crossing requires destination DFF or explicit DFF-array slice")
        srcnets=source_nets or ([f"{r.name}[{b}]" for b in range(self.regs[r.name].width)] if r.width>1 else [r.name])
        item={"kind":"cdc_data","source":r.name,"source_domain":r.dom,"domain":d,"source_nets":srcnets,
            "destination":dest.name,"destination_nets":endpoints,"guards":guards,"status":"DECLARED_UNPROVEN"}
        if item not in self.manifest:
            self.manifest.append(item)
            self.warnings.append(f"warning[W_CDC_DECLARED]: {r.name} {r.dom} -> {dest.name} {d}; guard={' && '.join(guards)}; protocol unproven; constraint required")
        self.cdc_hits.add(mark)
        return R(r.width,d,r.v,"data",r.name)
    @checked
    def anchors(self,x,allow_reset=False):
        arr=self.array_ref(x,"q")
        if arr:
            obj,addr,h,l=arr
            return {obj.dom}|self.anchors(addr,allow_reset)
        if x.op in ("id","member"):
            r=self.resolve(x)
            if r.kind=="clock":fail("CLOCK_OP","clock cannot be data")
            return {r.dom} if r.dom is not None and not (allow_reset and r.kind=="reset") else set()
        if x.op=="method":
            if x.args[1] in ("sync","arst"):return set()
            fail("TEMPORAL_CONTEXT",f"{x.args[1]} only supported as direct FSM guard")
        if x.op=="index" and x.args[0].op=="member" and x.args[0].args[1]=="r":
            n=x.args[0].args[0].args[0]
            if n not in self.mems:fail("MEMORY",n)
            return {self.mems[n].rd}
        out=set()
        for t in x.args:
            if isinstance(t,E):out|=self.anchors(t,allow_reset)
        return out
    def context(self,x,wanted=None,allow_reset=False):
        if wanted:return wanted
        a=self.anchors(x,allow_reset)
        if len(a)>1:fail("CDC","expression contains multiple unsynchronized domains "+str(a))
        return next(iter(a)) if a else None
    @checked
    def expr(self,x,d=None,allow_reset=False):
        op=x.op;a=x.args
        if op in ("id","member"):
            r=self.resolve(x)
            if r.kind=="clock":fail("CLOCK_OP","clock not data")
            if r.kind=="reset":
                if not allow_reset:fail("RAW_RESET",r.name+" needs .sync")
                return R(r.width,None,r.v,"reset",r.name)
            if r.kind=="pad_input":fail("PAD_READ","pad .i requires inline .sync(n)")
            if r.kind=="unknown":fail("UNKNOWN_DOMAIN",r.name+" requires external output domain annotation")
            return self.cross(r,d)
        if op=="lit":
            t=a[0];m=re.match(r"(\d+)'",t);w=int(m[1]) if m else 32
            if t in ("'x","'X"):fail("LITERAL","'x only state default")
            return R(w,None,t if m else f"32'd{int(t)}")
        if op=="call":
            if a[0]=="$clog2":return R(32,None,f"32'd{const_value(x,self.consts)}","constant")
            if a[0]=="pip":return self.pipeline(x,d)
            fail("CALL",a[0])
        if op=="group":
            r=self.expr(a[0],d,allow_reset);return R(r.width,r.dom,"("+r.v+")",r.kind,r.name)
        if op=="method":
            src,method,*args=a
            if method=="arst":fail("REMOVED_PRIMITIVE","arst; use reset level .sync(n), or temporal .rise.pulse(n) for sampled events")
            if method!="sync":fail("UNSUPPORTED",str(method))
            if not d:fail("SYNC_CONTEXT","explicit destination clock required")
            self.clock(d)
            if len(args)>1:fail("SYNC_ARG","only stage count")
            n=self.literal(args[0]) if args else self.min
            if n<1 or n>64:fail("SYNC_MIN","stage count 1..64")
            # Require an actual wire reference; constant slice allowed.
            if src.op in ("id","member"):r=self.resolve(src)
            elif src.op in ("index","slice"):
                r=self.expr(src,None,True)
            else:fail("SYNC_SOURCE","sync source must be readable wire (no chained sync)")
            if r.kind=="clock":fail("CLOCK_OP","cannot synchronize clock as data")
            cross=r.dom!=d or r.kind=="reset"
            if cross and n<self.min:fail("SYNC_MIN",f"{n} < project minimum {self.min}")
            if method=="arst":
                if r.kind!="reset" or r.width!=1:fail("ARST_TYPE","arst requires a reset reference")
                key=(r.v,d,n)
                if key not in self.arsts:
                    prefix=f"__arst_{len(self.arsts)}";self.arsts[key]=prefix
                    self.manifest.append({"kind":"async_assert_sync_release","source":r.v,"domain":d,"stages":n,"prefix":prefix,"release_edge":"negedge" if d[0]=="posedge" else "posedge"})
                return R(1,d,f"{self.arsts[key]}_{n}","reset_synced")
            if cross and r.width>1 and r.kind!="gray":fail("CDC_BUS","ordinary multi-bit CDC rejected; protocol proof required (no new primitive)")
            if r.dom is None:fail("SYNC_SOURCE","constant/unknown source")
            key=(r.v,d,r.width,r.kind,cross)
            if key not in self.syncs:
                prefix=f"__sync_{len(self.syncs)}";self.syncs[key]=[prefix,n];self.generated[prefix]=(source_stem(src)+"_sync",f"{d[0]}_{d[1]}")
                self.manifest.append({"kind":"gray_sync" if r.kind=="gray" else "sync","source":r.v,"source_domain":r.dom,"domain":d,"width":r.width,"prefix":prefix,"cross":cross})
            prefix,old=self.syncs[key];self.syncs[key][1]=max(n,old)
            return R(r.width,d,f"{prefix}_{n}")
        if op=="index" and a[0].op=="member" and a[0].args[1]=="r":
            n=a[0].args[0].args[0];m=self.mems.get(n)
            if not m:fail("MEMORY",n)
            self.checkdom(m.rd,d);idx=self.expr(a[1],m.rd)
            aw=(m.depth-1).bit_length()
            if idx.width!=aw:fail("MEMORY_ADDR",f"{n}: expected {aw} address bits, found {idx.width}")
            # Explicit bank read mux, no pretending the bits independently synchronize.
            v=f"{m.width}'d0"
            for i in reversed(range(m.depth)):v=f"(({idx.v} == {aw}'d{i}) ? __mem_{n}_{i} : {v})"
            return R(m.width,m.rd,v)
        arr=self.array_ref(x,"q")
        if arr:
            obj,addr,h,l=arr
            actual=d or obj.dom
            idx=self.array_index(obj,addr,actual);aw=(obj.depth-1).bit_length();width=h-l+1
            if addr.op=="lit":
                indices=[self.literal(addr)];v=self.bank_net(obj,indices[0],h,l)
            else:
                indices=list(range(obj.depth));v=f"{width}'d0"
                for i in reversed(indices):v=f"(({idx.v} == {aw}'d{i}) ? {self.bank_net(obj,i,h,l)} : {v})"
            nets=[b for i in indices for b in self.bank_bits(obj,i,h,l)]
            return self.cross(R(width,obj.dom,v,"data",obj.name),actual,nets)
        if op in ("index","slice"):
            if self.cdc_ctx is not None and a[0].op=="member" and a[0].args[1]=="q":
                src=self.resolve(a[0]);h=self.literal(a[1]);l=self.literal(a[2]) if op=="slice" else h
                if h<l or h>=src.width:fail("INDEX","slice outside width")
                if src.dom is not None and src.dom!=d:
                    v=src.v+(f"[{h}:{l}]" if op=="slice" else f"[{h}]")
                    return self.cross(R(h-l+1,src.dom,v,"data",src.name),
                        d,[f"{src.name}[{b}]" if src.width>1 else src.name for b in range(l,h+1)])
            r=self.expr(a[0],d,allow_reset);h=self.literal(a[1]);l=self.literal(a[2]) if op=="slice" else h
            if h<l or h>=r.width:fail("INDEX","slice outside width")
            base=r.v
            if r.width==1:return r
            if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_$]*",base):
                base=self.helper("expr",r.width,r.v,False,None)
            return R(h-l+1,r.dom,base+(f"[{h}:{l}]" if op=="slice" else f"[{h}]"),"data")
        if op=="un":
            r=self.expr(a[1],d,allow_reset);return R(1 if a[0]=="!" else r.width,r.dom,f"({a[0]}{r.v})")
        if op=="bin":
            l=self.expr(a[1],d,allow_reset);r=self.expr(a[2],d,allow_reset)
            self.checkdom(l.dom,r.dom)
            w=1 if a[0] in ("==","!=","<",">","<=",">=","&&","||") else l.width if a[0] in (">>","<<") else max(l.width,r.width)
            return R(w,l.dom or r.dom,f"({l.v} {a[0]} {r.v})")
        if op=="concat":
            rs=[self.expr(t,d,allow_reset) for t in a];ds={r.dom for r in rs if r.dom is not None}
            if len(ds)>1:fail("CDC","concat mixes domains")
            return R(sum(r.width for r in rs),next(iter(ds)) if ds else None,"{"+", ".join(r.v for r in rs)+"}")
        if op=="tern":
            g,t,f=[self.expr(t,d,allow_reset) for t in a]
            if g.width!=1:fail("GUARD_WIDTH","ternary condition requires one bit")
            ds={r.dom for r in (g,t,f) if r.dom is not None}
            if len(ds)>1:fail("CDC","ternary mixes domains")
            return R(max(t.width,f.width),next(iter(ds)) if ds else None,f"({g.v} ? {t.v} : {f.v})")
        fail("EXPR",str(x))
    def helper(self,stem,width,v,registered,domain):
        p=f"__helper_{len(self.generated)}"
        self.generated[p]=(f"{stem}_{len(self.generated)}","")
        self.decs.append(f"{'reg' if registered else 'wire'} {self.bits(width)}{p};")
        if registered:self.seq.append(f"always @({domain[0]} {domain[1]}) begin\n    {p} <= {v};\nend")
        else:self.assigns.append(f"assign {p} = {v};")
        return p
    def pipeline(self,x,d):
        if d is None:fail("PIP_CLOCK","pip requires consuming domain")
        if len(x.args)!=3:fail("PIP_ARG","pip(expression,depth)")
        n=const_value(x.args[2],self.consts)
        if not 0<=n<=64:fail("PIP_ARG","pipeline depth 0..64")
        def delay(r,stage,target):
            while stage<target:
                stage+=1
                if r.dom is None:continue
                r=R(r.width,d,self.helper(f"pip_stage_{stage}",r.width,r.v,True,d))
            return r
        def walk(y):
            op,a=y.op,y.args
            if op=="group":
                r,k=walk(a[0]);return delay(r,k,k+1),k+1
            if op=="bin":
                l,L=walk(a[1]);r,Rn=walk(a[2]);k=max(L,Rn)
                l=delay(l,L,k);r=delay(r,Rn,k)
                w=1 if a[0] in ("==","!=","<",">","<=",">=","&&","||") else l.width if a[0] in ("<<",">>") else max(l.width,r.width)
                return R(w,l.dom or r.dom,f"({l.v} {a[0]} {r.v})"),k
            if op=="un":
                r,k=walk(a[1]);return R(1 if a[0]=="!" else r.width,r.dom,f"({a[0]}{r.v})"),k
            if op in ("concat","tern"):
                vals=[walk(t) for t in a];k=max(z for _,z in vals);rs=[delay(v,z,k) for v,z in vals]
                dom=d if any(r.dom for r in rs) else None
                if op=="concat":return R(sum(v.width for v in rs),dom,"{"+", ".join(v.v for v in rs)+"}"),k
                g,l,r=rs
                if g.width!=1:fail("GUARD_WIDTH","pipeline ternary")
                return R(max(l.width,r.width),dom,f"({g.v} ? {l.v} : {r.v})"),k
            def temporal(z):return z.op in ("method","call") or any(temporal(t) for t in z.args if isinstance(t,E))
            if temporal(y):fail("PIP_SYNC","nested timing operators within pip are unsupported")
            return self.expr(y,d),0
        r,k=walk(x.args[1])
        if k!=n:fail("PIP_DEPTH",f"parentheses create {k} internal stages; requested {n}")
        return r
    def special(self,s):
        if not isinstance(s,Assign):return False
        l,r=s.lhs,s.rhs
        if l.op!="member":return False
        base,mem=l.args
        if mem=="o" and base.op=="id":
            n=base.args[0];pad=self.syms.get(n)
            if not pad or pad.kind!="pad":fail("PAD_WRITE",n)
            self.owner(("pad",n));v=self.expr(r,pad.dom)
            if v.width!=pad.width or temporal_alias(r):fail("PAD_WRITE","width or hidden sync")
            self.assigns.append(f"assign {n} = {v.v};")
            return True
        if mem=="d" and base.op=="member" and base.args[1]=="latch":
            n=base.args[0].args[0];r=peel(r)
            if r.op!="tern" or r.args[2]!=e("id",n):fail("LATCH","use y.latch.d = sel ? data : y")
            sel,data,_=r.args
            d=self.context(sel);v=self.expr(sel,d);t=self.expr(data,d)
            self.checkdom(v.dom,t.dom)
            if v.width!=1:fail("LATCH","enable requires one bit")
            net=f"__latch_{n}";self.generated[net]=(f"{n}_latch_q","")
            self.add(n,R(t.width,v.dom or t.dom,net,"latch",n));self.owner(("latch",n))
            self.decs.append(f"reg {self.bits(t.width)}{net};")
            self.seq.append(f"always @* begin\n    if ({v.v}) {net} = {t.v};\nend")
            return True
        return False
    def bits(self,w):return f"[{w-1}:0] " if w>1 else ""
    @checked
    def decl(self,s):
        if isinstance(s,FDecl):
            s.dom=self.elaborated_clock(s.dom)
            if s.name in self.syms or s.name in self.fs:fail("DUP_NAME",s.name)
            self.fs[s.name]=(s,0);return
        k,n,w=s.kind,s.name,s.width
        if k in ("parameter","localparam"):
            v=const_value(s.expr,self.consts)
            self.add(n,R(w,None,n,"constant",n));self.consts[n]=v
            self.decs.append(f"localparam {self.bits(w)}{n} = {w}'d{v};")
            return
        if s.dom:s.dom=self.elaborated_clock(s.dom)
        if s.reset and (len(s.reset)!=2 or s.reset[1] not in self.syms or self.syms[s.reset[1]].kind!="reset"):fail("RESET_TYPE","expected inrst/wirerst")
        if k in ("wire","wirerst"):
            wanted=self.context(s.expr,s.dom,k=="wirerst")
            if temporal_alias(s.expr):fail("SYNC_ALIAS",n+" pure temporal alias; keep .sync(n) at the consuming expression")
            r=self.expr(s.expr,wanted,k=="wirerst")
            if k=="wirerst" and r.width!=1:fail("RESET_WIDTH","reset is one bit")
            if r.width>w:self.warnings.append(f"warning[W_TRUNCATE]: {n}: {r.width} bits -> {w} bits; high bits discarded")
            dom=("dummy",n) if k=="wirerst" else r.dom or wanted
            self.add(n,R(w,dom,n,"reset" if k=="wirerst" else "data",n))
            self.decs.append(f"wire {self.bits(w)}{n};");self.assigns.append(f"assign {n} = {r.v};")
        elif k=="memory":
            self.clock(s.rd)
            if n in self.syms or n in self.mems:fail("DUP_NAME",n)
            if s.depth&(s.depth-1):fail("MEMORY","power of two depth required for this prototype")
            self.mems[n]=s
            for i in range(s.depth):self.decs.append(f"reg {self.bits(w)}__mem_{n}_{i};")
        else:
            self.add(n,R(w,s.dom,n,k,n));self.regs[n]=s
            if s.depth:
                if s.reset:fail("ARRAY_RESET","array async reset not implemented")
                for i in range(s.depth):
                    self.decs.append(f"reg {self.bits(w)}__arr_{n}_{i};")
                    self.generated[f"__arr_{n}_{i}"]=(f"{n}_q_word_{i}","")
            else:self.decs.append(f"reg {self.bits(w)}{n};")
            if k=="grayptr":
                if not s.reset or s.reset[0]!="posedge":fail("GRAY_RESET","grayptr requires explicit active-high reset")
                self.decs.append(f"reg {self.bits(w)}__gray_{n};")
    def dest_range(self,l,dest):
        if l.op in ("slice","index"):
            h=self.literal(l.args[1]);lo=self.literal(l.args[2]) if l.op=="slice" else h
            if not 0<=lo<=h<dest.width:fail("INDEX","write slice outside DFF width")
            return h,lo
        return dest.width-1,0
    @checked
    def target(self,l):
        ar=self.array_ref(l,"d")
        if ar:return ("reg",ar[0].name)
        if l.op in ("slice","index") and l.args[0].op=="member" and l.args[0].args[1]=="d":
            base=l.args[0];name=base.args[0].args[0]
            if name not in self.regs:fail("D_TARGET",name)
            dest=self.regs[name]
            if dest.depth:fail("ARRAY_COMPLETE","array.d[word][hi:lo] required")
            h,lo=self.dest_range(l,dest)
            return ("reg",name)
        if l.op=="member" and l.args[1]=="d" and l.args[0].op=="id":
            name=l.args[0].args[0]
            if name not in self.regs:fail("D_TARGET",name)
            if self.regs[name].depth:fail("ARRAY_COMPLETE",name+".d[word][hi:lo] required")
            return ("reg",name)
        if l.op=="index" and l.args[0].op=="member" and l.args[0].args[1]=="w":
            name=l.args[0].args[0].args[0]
            if name not in self.mems:fail("MEMORY",name)
            return ("mem",name)
        fail("LHS","only reg.d or array.d[word][hi:lo] writable outside FSM arrows")
    def targets(self,s):
        if isinstance(s,Assign):return {self.target(s.lhs)}
        if isinstance(s,If):return set.union(set(),*(self.targets(t) for t in s.yes+s.no))
        if isinstance(s,Arrow):return set.union({("state",self.scope)},*(self.targets(t) for t in s.actions))
        fail("STATEMENT",str(s))
    def duplicate_branches(self,s):
        if isinstance(s,If):
            seen=set();cur=s
            while isinstance(cur,If):
                if guard_key(cur.cond) in seen:fail("UNREACHABLE_CONDITION","identical condition in if-else chain")
                seen.add(guard_key(cur.cond))
                for t in cur.yes:self.duplicate_branches(t)
                if len(cur.no)==1 and isinstance(cur.no[0],If):cur=cur.no[0]
                else:
                    for t in cur.no:self.duplicate_branches(t)
                    break
        elif isinstance(s,Arrow):
            for t in s.actions:self.duplicate_branches(t)
    def paths(self,stmts,target):
        # number of assignments on any one executable path
        k=0
        for s in stmts:
            if isinstance(s,Assign):k+=int(self.target(s.lhs)==target)
            elif isinstance(s,If):k+=max(self.paths(s.yes,target),self.paths(s.no,target))
            elif isinstance(s,Arrow):k+=int(target==("state",self.scope))+self.paths(s.actions,target)
        return k
    @checked
    def guard(self,x,d,state=None):
        pulse=1
        if x.op=="method" and x.args[1]=="pulse":
            src,_,*aa=x.args
            if len(aa)!=1:fail("PULSE_ARG","pulse(n) requires one width")
            pulse=self.literal(aa[0]);x=src
            if not 1<=pulse<=65536:fail("PULSE_ARG","pulse width 1..65536")
            if not ((x.op=="member" and x.args[1] in ("rise","fall")) or (x.op=="method" and x.args[1] in ("cnt","cnt_rst"))):
                fail("PULSE_SOURCE","pulse must directly follow rise/fall/cnt/cnt_rst")
        if x.op=="member" and x.args[1] in ("rise","fall"):
            src=x.args[0];mode=x.args[1];n=1
        elif x.op=="method" and x.args[1] in ("cnt","cnt_rst"):
            src,mode,*aa=x.args
            if len(aa)!=1:fail("EVENT_ARG","counter requires one count")
            n=self.literal(aa[0])
        else:
            r=self.expr(x,d)
            if r.width!=1:fail("GUARD_WIDTH","guard must be 1 bit")
            return r.v
        if not state or state=="default" or not self.scope:fail("EVENT_SCOPE","temporal conditions only inside FSM case guards")
        fsblock=next(b for b in self.m.body if isinstance(b,FBlock) and b.name==self.scope)
        if not fsblock.statrst:fail("EVENT_RESET","explicit statrst required to initialize temporal hardware")
        if n<1 or n>65536:fail("EVENT_ARG","count 1..65536")
        r=self.expr(src,d)
        if r.width!=1:fail("EVENT_WIDTH","one bit required")
        key=(self.scope,r.v,d,mode,n,pulse)
        if key not in self.events:
            pref=f"__event_{len(self.events)}";self.events[key]=pref;self.event_uses[key]={state}
            stem=(source_stem(src)+(f"_{self.min}" if src.op=="method" and src.args[1]=="sync" and len(src.args)==2 else ""))+"_"+mode+(f"_{n}" if mode.startswith("cnt") else "")+f"_pulse_{pulse}"
            self.generated[pref]=(stem,self.scope)
            self.manifest.append({"kind":"event","source":r.v,"domain":d,"fsm":self.scope,"mode":mode,"count":n,"pulse":pulse,"output":pref})
        else:
            pref=self.events[key]
            if state not in self.event_uses[key]:
                self.warnings.append(f"warning[W_SHARED_EVENT]: {r.v}.{mode}{f'({n})' if mode.startswith('cnt') else ''}.pulse({pulse}) used in {self.scope} states {sorted(self.event_uses[key])} and {state}")
                self.event_uses[key].add(state)
        return pref
    def gray_increment(self,d,x,reset):
        if reset:
            if self.literal(x)!=0:fail("GRAY_RESET","grayptr resets to zero")
            return
        if x.op=="member" and x.args==(e("id",d.name),"q"):return
        if x.op!="bin" or x.args[0]!="+" or x.args[1]!=e("member",e("id",d.name),"q") or self.literal(x.args[2])!=1:
            fail("GRAY_STEP","grayptr may only hold or increment by one")
    def lines(self,stmts,target,d,indent="",state=None,reset=False,mark=None,guards=()):
        out=[]
        for s in stmts:
            if target not in self.targets(s):continue
            if isinstance(s,Assign):
                k,n=target
                if temporal_alias(s.rhs):fail("SYNC_ALIAS","pure temporal D assignment; include this DFF in the explicit .sync(n) at the consumer")
                old=self.cdc_ctx
                endpoints=[]
                if mark is not None and k=="reg":
                    dest=self.regs[n]
                    if dest.depth:
                        obj,addr,h,l=self.array_ref(s.lhs,"d")
                        inds=[self.literal(addr)] if addr.op=="lit" else range(dest.depth)
                        if any(i<0 or i>=dest.depth for i in inds):fail("ARRAY_INDEX",n+" word out of range")
                        endpoints=[b for i in inds for b in self.bank_bits(obj,i,h,l)]
                    else:
                        h,l=self.dest_range(s.lhs,dest)
                        endpoints=[f"{dest.name}[{b}]" for b in range(l,h+1)] if dest.width>1 else [dest.name]
                self.cdc_ctx=(target,list(guards),mark,endpoints) if mark is not None else None
                try:r=self.expr(s.rhs,d)
                finally:self.cdc_ctx=old
                if k=="reg":
                    dest=self.regs[n]
                    if mark is not None and r.width != (self.array_ref(s.lhs,"d")[2]-self.array_ref(s.lhs,"d")[3]+1 if dest.depth else self.dest_range(s.lhs,dest)[0]-self.dest_range(s.lhs,dest)[1]+1):
                        fail("CDC_WIDTH",f"{n}: explicit width match required in if_cdc branch")
                    if dest.depth:
                        obj,addr,h,l=self.array_ref(s.lhs,"d")
                        idx=self.array_index(dest,addr,d);aw=(dest.depth-1).bit_length()
                        if r.width!=h-l+1:fail("ARRAY_WIDTH",f"{n}: expected {h-l+1}, got {r.width}")
                        if addr.op=="lit":out.append(f"{indent}{self.bank_net(dest,self.literal(addr),h,l)} <= {r.v};")
                        else:
                            for i in range(dest.depth):out.append(f"{indent}if ({idx.v} == {aw}'d{i}) {self.bank_net(dest,i,h,l)} <= {r.v};")
                    elif dest.kind=="grayptr":
                        self.gray_increment(dest,s.rhs,reset)
                        out.append(f"{indent}{n} <= {r.v};")
                        # Increment is exactly +1; next binary width is explicit.
                        # Use sized temporary arithmetic in a separate width-constrained wire.
                        if reset:gr=f"{dest.width}'d0"
                        elif s.rhs==e("member",e("id",n),"q"):gr=f"__gray_{n}"
                        else:
                            nx=f"__nextgray_bin_{n}"
                            if not any(v.endswith(f" {nx};") for v in self.decs):
                                self.decs.append(f"wire {self.bits(dest.width)}{nx};");self.assigns.append(f"assign {nx} = {r.v};")
                            gr=f"({nx} ^ ({nx} >> 1))"
                        out.append(f"{indent}__gray_{n} <= {gr};")
                    else:
                        h,l=self.dest_range(s.lhs,dest);w=h-l+1
                        if r.width>w:self.warnings.append(f"warning[W_TRUNCATE]: {n}.d: {r.width} bits -> {w} bits; high bits discarded")
                        dst=n if h==dest.width-1 and l==0 else f"{n}[{h}:{l}]"
                        out.append(f"{indent}{dst} <= {r.v};")
                elif k=="mem":
                    m=self.mems[n];idx=self.expr(s.lhs.args[1],d);aw=(m.depth-1).bit_length()
                    if idx.width!=aw or r.width!=m.width:fail("MEMORY_WIDTH",n)
                    for i in range(m.depth):out.append(f"{indent}if ({idx.v} == {aw}'d{i}) __mem_{n}_{i} <= {r.v};")
            elif isinstance(s,If):
                g=self.guard(s.cond,d,state)
                active=mark
                if s.cdc and target in set.union(set(),*(self.targets(t) for t in s.yes)):
                    active=id(s);self.cdc_marks[active]=g
                yes=self.lines(s.yes,target,d,indent+"    ",state,reset,active,(*guards,g))
                no=self.lines(s.no,target,d,indent+"    ",state,reset,mark,(*guards,f"!({g})"))
                if yes or no:
                    out.append(f"{indent}if ({g}) begin");out.extend(yes);out.append(f"{indent}end")
                    if no:out[-1]+=" else begin";out.extend(no);out.append(f"{indent}end")
            elif isinstance(s,Arrow):
                if ("state",self.scope)==target:
                    if s.target not in self.state_names:fail("STATE_TARGET",s.target+" is not a state of this FSM")
                    out.append(f"{indent}__state_{self.scope} <= {s.target};")
                out.extend(self.lines(s.actions,target,d,indent,state,reset,mark,guards))
        return out
    def reset_test(self,event,d,stmt,target):
        if not isinstance(stmt,If):fail("ASYNC_RESET_UNUSED","expected top-level reset if")
        c=stmt.cond
        if event[0]=="negedge":
            if c.op!="un" or c.args[0]!="!":fail("RESET_POLARITY","expected active low condition")
            c=c.args[1]
        if c.op!="method" or c.args[1] not in ("sync","arst") or c.args[0]!=e("id",event[1]):fail("RESET_MATCH","reset condition must match declared raw reset")
        # arst is active-high only; sync supports either polarity.
        if c.args[1]=="arst" and event[0]!="posedge":fail("ARST_POLARITY","arst currently active-high only")
        actual=self.expr(c,d).v
        if target not in set.union(set(),*(self.targets(t) for t in stmt.yes)):fail("ASYNC_RESET_UNUSED",str(target))
        if not all(isinstance(t,Assign) and (t.rhs.op=="lit") for t in stmt.yes):fail("RESET_VALUE","async reset branch requires constants")
        for t in stmt.yes:
            if self.target(t.lhs)==target and t.lhs.op!="member":fail("RESET_VALUE","async reset must assign the whole DFF")
        return actual
    def owner(self,target):
        if target in self.owners:fail("MULTIDRIVER",str(target))
        self.owners[target]=True
    @checked
    def group(self,s):
        self.duplicate_branches(s)
        for target in sorted(self.targets(s)):
            k,n=target
            if k=="state":fail("FSM_SCOPE","arrow outside block")
            self.owner(target)
            if self.paths([s],target)>1:fail("MULTIDRIVER",n+" assigned twice on a path")
            obj=self.regs[n] if k=="reg" else self.mems[n];d=obj.dom
            sens=f"{d[0]} {d[1]}"
            if self.scope and d!=self.fs[self.scope][0].dom:fail("FSM_CLOCK",n)
            if obj.reset:
                pin=self.reset_test(obj.reset,d,s,target)
                if k=="reg" and obj.kind=="grayptr" and (s.cond.op!="method" or s.cond.args[1]!="arst"):
                    fail("GRAY_RESET","grayptr requires .arst(n) in the reset guard")
                sens+=f" or {obj.reset[0]} {pin}"
                code=[f"    if ({'!' if obj.reset[0]=='negedge' else ''}{pin}) begin"]
                code+=self.lines(s.yes,target,d,"        ",reset=True);code+=["    end else begin"]+self.lines(s.no,target,d,"        ")+["    end"]
            else:code=self.lines([s],target,d,"    ")
            self.seq.append("\n".join([f"always @({sens}) begin",*code,"end"]))
    @checked
    def fblock(self,b):
        if b.name not in self.fs:fail("FSM_DECL",b.name)
        fd,old_width=self.fs[b.name]
        if old_width!=0:fail("FSM_DUP",b.name)
        if not b.cases:fail("FSM_CASE","empty")
        width=len(b.cases[0].encoding)-2
        if width>128 or any(len(c.encoding)-2!=width for c in b.cases):fail("FSM_ENCODING_WIDTH","state code widths must match")
        vals=set()
        for c in b.cases:
            if c.name in self.local or c.name in self.syms or c.name in self.fs:fail("STATE_NAME",c.name)
            val=int(c.encoding[2:],2)
            if val in vals:fail("STATE_DUP",c.name)
            vals.add(val);self.local[c.name]=R(width,None,c.name)
            self.decs.append(f"localparam {self.bits(width)}{c.name} = {width}'d{val};")
        self.fs[b.name]=(fd,width);self.scope=b.name;self.state_names={c.name for c in b.cases}
        self.decs.append(f'(* fsm_encoding = "none" *) reg {self.bits(width)}__state_{b.name};');self.generated[f"__state_{b.name}"]=(f"{b.name}_cur","")
        for r in b.roots:
            if isinstance(r,Decl):
                if r.dom is None and r.kind in ("wire","wirerst"):r.dom=fd.dom
                self.decl(r)
            else:self.group(r)
        alltarget={("state",b.name)}
        for st in b.cases:
            for s in st.stmts:self.duplicate_branches(s);alltarget|=self.targets(s)
        if b.statrst:alltarget|=self.targets(b.statrst[1])
        default=b.default
        if isinstance(default,list):
            for s in default:alltarget|=self.targets(s)
        elif default!="'x" and default not in self.state_names:fail("STATE_TARGET",default)
        # Run conditions even if only state output uses them. No implicit reset of
        # generated condition counters except the explicit statrst.
        reset_c=None
        reset_src=None;reset_low=False
        if b.statrst:
            raw=peel(b.statrst[0])
            if raw.op=="un" and raw.args[0]=="!":
                reset_low=True;raw=peel(raw.args[1])
            if raw.op=="method" and raw.args[1]=="arst":fail("REMOVED_PRIMITIVE","arst; use reset.sync(n) or sampled pulse")
            if raw.op!="method" or raw.args[1]!="sync" or self.resolve(raw.args[0]).kind!="reset":
                fail("FSM_RESET","statrst must name synchronized reset explicitly")
            reset_src=raw.args[0]
            reset_c=self.expr(b.statrst[0],fd.dom).v
            if b.statrst[1].target not in self.state_names:fail("STATE_TARGET",b.statrst[1].target)
        if fd.reset and not b.statrst:fail("FSM_RESET","async FSM requires statrst")
        for target in sorted(alltarget):
            self.owner(target)
            k,n=target
            if k=="reg" and self.regs[n].dom!=fd.dom:fail("FSM_CLOCK",n)
            if k=="mem":fail("FSM_MEM","not implemented in FSM")
            obj_reset=fd.reset if k=="state" else self.regs[n].reset
            sens=f"{fd.dom[0]} {fd.dom[1]}"
            if obj_reset:
                if reset_src!=e("id",obj_reset[1]) or reset_low!=(obj_reset[0]=="negedge"):
                    fail("FSM_RESET","reset source or polarity mismatch")
                if target not in self.targets(b.statrst[1]):fail("FSM_RESET","async target not reset")
                if k=="reg":
                    actions=[t for t in b.statrst[1].actions if target in self.targets(t)]
                    if len(actions)!=1 or not isinstance(actions[0],Assign) or actions[0].rhs.op!="lit" or actions[0].lhs.op!="member":
                        fail("RESET_VALUE","async FSM reset actions require whole-register constants")
                pin=self.expr(raw,fd.dom).v
                sens+=f" or {obj_reset[0]} {pin}"
            code=[f"always @({sens}) begin"]
            if reset_c:
                code += [f"    if ({reset_c}) begin"]+self.lines([b.statrst[1]],target,fd.dom,"        ",reset=True)+["    end else begin"]
                lead="        "
            else:lead="    "
            code.append(lead+f"case (__state_{b.name})")
            for st in b.cases:
                if self.paths(st.stmts,target)>1:fail("MULTIDRIVER",f"{st.name}: {target}")
                code.append(lead+"    "+st.name+": begin")
                code+=self.lines(st.stmts,target,fd.dom,lead+"        ",st.name)
                code.append(lead+"    end")
            code.append(lead+"    default: begin")
            if isinstance(default,list):code+=self.lines(default,target,fd.dom,lead+"        ","default")
            elif k=="state":code.append(lead+"        "+f"__state_{b.name} <= "+(f"{width}'b{'x'*width}" if default=="'x" else default)+";")
            code.extend([lead+"    end",lead+"endcase"])
            if reset_c:code.append("    end")
            code.append("end");self.seq.append("\n".join(code))
        self.scope=None;self.state_names=set()
    def emit_temporal(self):
        for (src,d,n),pref in self.arsts.items():
            for i in range(1,n+1):self.decs.append(f'(* ASYNC_REG = "TRUE" *) reg {pref}_{i};')
            self.seq.append("\n".join([f"always @({'negedge' if d[0]=='posedge' else 'posedge'} {d[1]} or posedge {src}) begin",f"    if ({src}) begin",
                *[f"        {pref}_{i} <= 1'b1;" for i in range(1,n+1)],"    end else begin",f"        {pref}_1 <= 1'b0;",
                *[f"        {pref}_{i} <= {pref}_{i-1};" for i in range(2,n+1)],"    end","end"]))
        for (src,d,w,k,cross),(pref,n) in self.syncs.items():
            for i in range(1,n+1):self.decs.append((f'(* ASYNC_REG = "TRUE" *) ' if cross else '')+f"reg {self.bits(w)}{pref}_{i};")
            self.seq.append("\n".join([f"always @({d[0]} {d[1]}) begin",f"    {pref}_1 <= {src};",
                *[f"    {pref}_{i} <= {pref}_{i-1};" for i in range(2,n+1)],"end"]))
        # Pulses are defined in FSM sampling cycles, not an asynchronous edge stretcher.
        for (fsm,src,d,mode,n,pulse),pref in self.events.items():
            b=next(x for x in self.m.body if isinstance(x,FBlock) and x.name==fsm)
            reset=self.expr(b.statrst[0],d).v
            pw=max(1,(pulse-1).bit_length()); rem=pref+"_remaining";cool=pref+"_gap";fire=pref+"_fire";pending=pref+"_pending";hit=pref+"_hit"
            self.decs.extend([f"reg {self.bits(pw)}{rem};",f"reg {cool};",f"reg {pending};",f"wire {hit};",f"wire {fire};",f"wire {pref};"])
            zero=f"{pw}'d0";one=f"{pw}'d1"
            if mode in ("rise","fall"):
                self.decs.extend([f"reg {pref}_prev;",f"reg {pref}_valid;"])
                event=f"({src} & ~{pref}_prev)" if mode=="rise" else f"(~{src} & {pref}_prev)"
                event=f"{pref}_valid && {event}"
                self.seq.append("\n".join([f"always @({d[0]} {d[1]}) begin",
                    f"    {pref}_prev <= {src};",f"    if ({reset}) {pref}_valid <= 1'b0; else {pref}_valid <= 1'b1;","end"]))
            else:
                w=max(1,n.bit_length()); count=pref+"_count";self.decs.append(f"reg {self.bits(w)}{count};")
                event=f"({src} && ({count} == {w}'d{n-1}))"
                # Count only after the pulse has finished. During the low gap
                # a hit can be captured into pending, to emit on the next clock.
                last=0 if mode=="cnt" else n
                self.seq.append("\n".join([f"always @({d[0]} {d[1]}) begin",
                    f"    if ({reset}) {count} <= {w}'d0;",
                    f"    else if (({rem} != {zero}) || {pending}) begin end",
                    f"    else if (!{src}) {count} <= {w}'d0;",
                    f"    else if ({hit}) {count} <= {w}'d{last};",
                    f"    else if ({count} < {w}'d{n-1}) {count} <= {count} + {w}'d1;",
                    "end"]))
            self.assigns.append(f"assign {hit} = !({reset}) && ({rem} == {zero}) && !{pending} && ({event});")
            self.assigns.append(f"assign {fire} = !({reset}) && ({rem} == {zero}) && !{cool} && ({pending} || {hit});")
            self.assigns.append(f"assign {pref} = !({reset}) && (({rem} != {zero}) || {fire});")
            self.seq.append("\n".join([f"always @({d[0]} {d[1]}) begin",
                f"    if ({reset}) begin {rem} <= {zero}; {cool} <= 1'b0; {pending} <= 1'b0; end",
                f"    else if ({rem} != {zero}) begin",
                f"        {rem} <= {rem} - {one};",
                f"        {cool} <= ({rem} == {one});",
                "    end",
                f"    else if ({cool}) begin {cool} <= 1'b0; {pending} <= {hit}; end",
                f"    else if ({fire}) begin {rem} <= {pw}'d{pulse-1}; {cool} <= 1'b{int(pulse==1)}; {pending} <= 1'b0; end",
                "end"]))
    @checked
    def instance(self,s):
        if s.module not in self.interfaces:fail("INSTANCE_MODULE",s.module)
        if s.name in self.syms or s.name in self.instance_names or s.name in self.fs:fail("DUP_NAME",s.name)
        self.instance_names.add(s.name)
        ps=self.interfaces[s.module];bind={}
        for pin,b in s.binds:
            if pin in bind:fail("PIN_DUP",pin)
            if pin not in ps:fail("PIN_UNKNOWN",f"{s.module}.{pin}")
            bind[pin]=b
        if set(bind)!=set(ps):fail("PIN_MISSING",str(sorted(set(ps)-set(bind))))
        clocks={};connections={};pin_domains={}
        for pin,p in ps.items():
            if p["kind"]=="inclk":
                b=bind[pin]
                if b[0]!="in" or b[1].op!="id":fail("CLOCK_BIND",pin)
                r=self.resolve(b[1])
                if r.kind!="clock":fail("CLOCK_BIND",pin+" requires inclk")
                clocks[pin]=r.v;connections[pin]=r.v;pin_domains[pin]={"kind":"inclk","domain":None,"clock":r.v,"width":1}
        for pin,p in ps.items():
            if p["kind"]=="outclk":
                b=bind[pin]
                if b[0]!="outclk":fail("CLOCK_BIND",pin+" requires setclk")
                n=b[1];self.add(n,R(1,None,n,"clock",n))
                self.decs.append(f"wire {n};");clocks[pin]=n;connections[pin]=n
                pin_domains[pin]={"kind":"outclk","domain":None,"clock":n,"width":1}
        def mapped(dom):
            if dom is None:return None
            if dom[0] not in ("posedge","negedge") or dom[1] not in clocks:fail("PORT_DOMAIN",str(dom))
            return (dom[0],clocks[dom[1]])
        for pin,p in ps.items():
            kind=p["kind"];b=bind[pin]
            if kind in ("inclk","outclk"):continue
            if kind=="inrst":
                if b[0]!="in":fail("RESET_BIND",pin)
                r=self.resolve(b[1])
                if r.kind!="reset":fail("RESET_BIND",pin+" requires inrst/wirerst")
                connections[pin]=r.v;pin_domains[pin]={"kind":kind,"domain":r.dom,"width":r.width}
            elif kind=="input":
                if b[0]!="in":fail("PIN_DIRECTION",pin+" input requires expression")
                d=mapped(p["domain"])
                try:r=self.expr(b[1],d)
                except Error as ex:
                    err=Error("PIN_DOMAIN",s.name+"."+pin+": "+str(ex),f"pin expects {p['width']} bit(s) in {domtext(d)}; {ex.help or 'correct the input expression'}")
                    err.span=ex.span or LOC.get(id(b[1]));raise err
                if r.width!=p["width"]:fail("PIN_WIDTH",f"{s.name}.{pin}: expected {p['width']} bits, found {r.width} bits")
                connections[pin]=r.v;pin_domains[pin]={"kind":kind,"domain":d,"width":p["width"]}
            elif kind=="output":
                if b[0]!="out":fail("PIN_DIRECTION",pin+" output requires wire declaration")
                _,n,w,annotation=b
                if w!=p["width"]:fail("PIN_WIDTH",f"{s.name}.{pin}: expected {p['width']} bits, found {w} bits")
                d=mapped(p["domain"])
                if annotation is not None:
                    annotation=self.elaborated_clock(annotation);self.checkdom(d,annotation);d=d or annotation
                self.add(n,R(w,d,n,"unknown" if p.get("unknown") and d is None else "data",n));self.decs.append(f"wire {self.bits(w)}{n};")
                connections[pin]=n;pin_domains[pin]={"kind":kind,"domain":d,"width":w}
            elif kind=="outrst":
                if b[0]!="outrst":fail("RESET_BIND",pin+" requires wirerst")
                n=b[1];self.add(n,R(1,("dummy",n),n,"reset",n));self.decs.append(f"wire {n};")
                connections[pin]=n;pin_domains[pin]={"kind":kind,"domain":("dummy",n),"width":1}
            elif kind=="inout":
                if b[0]!="in" or b[1].op!="id":fail("PAD_BIND",pin)
                n=b[1].args[0];r=self.syms.get(n)
                if not r or r.kind!="pad" or r.width!=p["width"]:fail("PAD_BIND",pin)
                self.checkdom(r.dom,mapped(p["domain"]));connections[pin]=n
                pin_domains[pin]={"kind":kind,"domain":r.dom,"width":r.width}
            else:fail("INSTANCE_UNSUPPORTED",kind)
        self.seq.append(f"{s.module} {s.name} ("+", ".join(f".{pin}({connections[pin]})" for pin in ps)+");")
        self.manifest.append({"kind":"instance","module":s.module,"instance":s.name,"clock_map":clocks,"connections":connections,"pin_domains":pin_domains})
    def compile(self):
        # Header may export a body definition; only source ports enter first.
        for p in self.m.ports:
            if p.kind=="inclk":self.add(p.name,R(1,None,p.name,"clock",p.name))
        for p in self.m.ports:
            if p.kind in ("input","inout","inrst"):
                self.clock(p.dom);d=("dummy",p.name) if p.kind=="inrst" else p.dom
                self.add(p.name,R(p.width,d,p.name,"reset" if p.kind=="inrst" else "pad" if p.kind=="inout" else "data",p.name))
        for s in self.m.body:
            if isinstance(s,(Decl,FDecl)):self.decl(s)
            elif isinstance(s,FBlock):self.fblock(s)
            elif isinstance(s,Instance):self.instance(s)
            else:
                if not self.special(s):self.group(s)
        for n,(_,width) in self.fs.items():
            if width==0:fail("FSM_UNDEFINED",n)
        for n in self.regs:
            if ("reg",n) not in self.owners:fail("UNDRIVEN_REG",n)
        for n in self.mems:
            if ("mem",n) not in self.owners:fail("UNDRIVEN_MEM",n)
        self.emit_temporal()
        for item in self.manifest:
            if item["kind"] in ("sync","gray_sync"):
                item["stages"] = next(v[1] for v in self.syncs.values() if v[0] == item["prefix"])
        # Bit-splitting is NOT a proof of multi-bit coherency. Keep visibility
        # into a source bus whose bit lanes independently cross to one domain.
        groups={}
        for item in self.manifest:
            src=item.get("source","");match=re.fullmatch(r"(\w+)\[(\d+)\]",src)
            if match and item.get("cross"):
                key=(match[1],tuple(item["domain"]))
                groups.setdefault(key,set()).add(int(match[2]))
        for (name,d),bits in sorted(groups.items()):
            if len(bits)>1:
                self.warnings.append(f"warning[W_MULTIBIT_LANES]: {name} bits {sorted(bits)} cross independently to {d}; protocol/coherency proof required, simulation is not sign-off")
        for mark,g in self.cdc_marks.items():
            if mark not in self.cdc_hits:self.warnings.append(f"warning[W_CDC_UNUSED]: {g} marked if_cdc but no unsynchronized data crossing found")
        ps=[];names=set()
        for p in self.m.ports:
            if p.name in names:fail("PORT_DUP",p.name)
            names.add(p.name)
            if p.ref:
                r=self.resolve(p.ref);n=p.name
                if p.kind=="outclk" and r.kind!="clock":fail("OUTPUT_TYPE","outclk requires clock")
                if p.kind=="outrst" and r.kind!="reset":fail("OUTPUT_TYPE","outrst requires reset")
                if p.kind=="output" and r.kind in ("clock","reset","pad","latch"):fail("OUTPUT_TYPE",n)
                if r.v!=n:fail("PORT","only wire or .q direct output")
                isreg=n in self.regs
                self.signature[p.name]={"kind":p.kind,"width":r.width,"domain":r.dom}
                ps.append(f"    output {'reg' if isreg else 'wire'} {self.bits(r.width)}{n}")
                decl=f"{'reg' if isreg else 'wire'} {self.bits(r.width)}{n};"
                if decl in self.decs:self.decs.remove(decl)
            else:
                self.signature[p.name]={"kind":p.kind,"width":p.width,"domain":p.dom}
                ps.append(f"    {'inout' if p.kind=='inout' else 'input'} wire {self.bits(p.width)}{p.name}")
        result=f"module {self.m.name}(\n"+",\n".join(ps)+"\n);\n"
        result+="\n".join("    "+l for block in [*self.decs,"",*self.assigns,"",*self.seq] for l in block.split("\n"))+"\nendmodule\n"
        # Deterministic names come from HDL expressions, not discovery order.
        # Two destination domains or two independent FSMs get an explicit qualifier.
        counts=collections.Counter(stem for stem,_ in self.generated.values())
        mapping={p:stem+("_"+qual if counts[stem]>1 else "") for p,(stem,qual) in self.generated.items()}
        token=re.compile(r"[A-Za-z_][A-Za-z0-9_$]*")
        prefixes=sorted(mapping,key=len,reverse=True)
        def rename_token(t):
            for pref in prefixes:
                if t==pref or t.startswith(pref+"_"):return mapping[pref]+t[len(pref):]
            return t
        def rename(v):
            if isinstance(v,str):return token.sub(lambda m:rename_token(m[0]),v)
            if isinstance(v,list):return [rename(x) for x in v]
            if isinstance(v,tuple):return tuple(rename(x) for x in v)
            if isinstance(v,dict):return {k:rename(x) for k,x in v.items()}
            return v
        # Generated names cannot shadow any source name or each other.
        generated_tokens={t:rename_token(t) for t in token.findall(result) if rename_token(t)!=t}
        used=set(self.syms)|set(self.fs)|self.instance_names|set(self.local)|{p.name for p in self.m.ports}
        reverse={}
        for a,b in sorted(generated_tokens.items()):
            if b in used or (b in reverse and reverse[b]!=a):
                fail("GENERATED_NAME_COLLISION",f"generated signal {b!r} conflicts with a declaration or another generated name","rename the user signal or use a distinct source identifier")
            reverse[b]=a
        self.manifest.append({"kind":"module_interface","ports":self.signature,
            "symbols":{k:{"width":r.width,"domain":r.dom,"kind":r.kind} for k,r in self.syms.items()}})
        self.manifest=rename(self.manifest)
        return rename(result)

def compile_source(s,minimum):
    LOC.clear()
    if not 2<=minimum<=64:fail("SYNC_MIN","project minimum must be 2..64")
    outs=[];manifest={};warnings=[];interfaces={};mods={}
    for m in P(s).parse():
        if m.name in mods:fail("MODULE_DUP",m.name)
        mods[m.name]=m
    visiting=set()
    def build(name):
        if name in interfaces:return
        if name in visiting:fail("INSTANCE_CYCLE",name)
        if name not in mods:fail("INSTANCE_MODULE",name)
        visiting.add(name);m=mods[name]
        if m.external:
            sig={};clocks={p.name for p in m.ports if p.kind in ("inclk","outclk")}
            for p in m.ports:
                if p.name in sig:fail("PORT_DUP",p.name)
                if p.dom and (len(p.dom)!=2 or p.dom[1] not in clocks):fail("PORT_DOMAIN",p.name)
                sig[p.name]={"kind":p.kind,"width":p.width,"domain":p.dom,"unknown":p.kind=="output" and p.dom is None}
            interfaces[name]=sig;manifest[name]=[{"kind":"module_interface","ports":sig,"symbols":{},"external":True}]
            visiting.remove(name);return
        for st in m.body:
            if isinstance(st,Instance):build(st.module)
        c=C(m,minimum,interfaces);outs.append(c.compile());manifest[m.name]=c.manifest;warnings.extend(c.warnings);interfaces[name]=c.signature
        visiting.remove(name)
    for name in mods:build(name)
    return "`default_nettype none\n"+"\n".join(outs)+"`default_nettype wire\n",manifest,warnings

def main():
    import sdcgen
    p=argparse.ArgumentParser(description="ClockVerilog Python compiler — emits Verilog-2001")
    p.add_argument("source",nargs="+")
    p.add_argument("-o","--output")
    p.add_argument("--sync-min",type=int,default=3)
    p.add_argument("--manifest");p.add_argument("--sdc");p.add_argument("--top")
    p.add_argument("--check",action="store_true")
    p.add_argument("--emit",choices=["verilog","sdc","manifest"],default="verilog")
    p.add_argument("--version",action="version",version="ClockVerilog Python 0.1.0")
    a=p.parse_args()
    sources=[pathlib.Path(x) for x in a.source]
    source="\n".join(path.read_text() for path in sources)
    files=", ".join(a.source)
    try:
        out,m,w=compile_source(source,a.sync_min)
        manifest=json.dumps(m,indent=2)+"\n"
        sdc=sdcgen.build(m,a.top) if a.sdc or a.emit=="sdc" else None
        value={"verilog":out,"manifest":manifest,"sdc":sdc}[a.emit]
        writes=[]
        if not a.check:
            if a.output:writes.append((a.output,value))
            else:print(value,end="")
        if a.manifest:writes.append((a.manifest,manifest))
        if a.sdc:writes.append((a.sdc,sdc))
        for dest,data in writes:
            path=pathlib.Path(dest)
            if path.resolve() in [x.resolve() for x in sources]:fail("OUTPUT","refusing to overwrite source")
            path.parent.mkdir(parents=True,exist_ok=True);path.write_text(data)
        for msg in w:print(msg,file=sys.stderr)
    except Error as ex:print(ex.render(files,source),file=sys.stderr);return 1
    except (ValueError,OSError) as ex:print(f"error[INPUT]: {ex}",file=sys.stderr);return 1
    return 0
if __name__=="__main__":sys.exit(main())
