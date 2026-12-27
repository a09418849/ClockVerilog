"""Technology-independent, deliberately incomplete ClockVerilog SDC template."""

def select_top(mods, requested=None):
    if requested:
        if requested not in mods: raise ValueError("unknown top " + requested)
        return requested
    children = {r["module"] for rs in mods.values() for r in rs if r["kind"] == "instance"}
    roots = [k for k in mods if k not in children and not any(r.get("external") for r in mods[k])]
    if len(roots)!=1: raise ValueError("specify --top explicitly")
    return roots[0]

def build(mods, top=None):
    top=select_top(mods,top)
    header=["# ClockVerilog timing template: mandatory placeholders must be filled before STA.",
            "# Logical register names must be mapped to actual implementation pins.",
            "# A constraint is not a CDC/RDC protocol proof.",
            "# Time units follow the STA tool (typically ns)."]
    commands=[]; clocks={}; counter=0
    def require(key,kind):
        header.append("set "+key+" {}")
        if kind=="positive":
            guard=f"![string is double -strict ${key}] || ${key} <= 0"
        elif kind in ("setup","hold"):
            guard=f"![string is integer -strict ${key}] || ${key} < {1 if kind=='setup' else 0}"
        else:guard=f'${key} eq ""'
        header.append(f'if {{{guard}}} {{error "Fill {key} before running STA"}}')
    ports=next(r["ports"] for r in mods[top] if r["kind"]=="module_interface")
    for k,p in ports.items():
        if p["kind"]=="inclk":
            key="CV_PERIOD_"+k; require(key,"positive");clocks[k]=k
            commands.append(f"create_clock -name {k} -period ${key} [get_ports {{{k}}}]")
    def domain(d, mapping, path):
        if d is None:return None
        edge,c=d
        return edge,mapping.get(c,path+c)
    def walk(module,path,mapping):
        nonlocal counter
        for r in mods[module]:
            kind=r["kind"]
            if kind=="instance":
                cm={k:mapping.get(c,path+c) for k,c in r["clock_map"].items()}
                walk(r["module"],path+r["instance"]+"/",cm)
            elif kind=="sync" and r.get("cross"):
                frm=domain(r.get("source_domain"),mapping,path)
                dst=domain(r["domain"],mapping,path)
                if frm==dst:continue
                counter+=1;key=f"CV_SYNC_{counter}_FIRST_D"
                header.append(f"# {path}{r['source']} -> {dst}; logical first stage: {path}{r['prefix']}_1")
                require(key,"selector")
                commands.append(f"set_false_path -to [get_pins ${key}]")
            elif kind=="cdc_data":
                frm=domain(r["source_domain"],mapping,path)
                dst=domain(r["domain"],mapping,path)
                if frm==dst:continue
                counter+=1;k=f"CV_CDC_{counter}"
                header.append(f"# if_cdc {path+r['source']} -> {path+r['destination']}; {frm} -> {dst}")
                header.append("# Guards (documentary only): "+" && ".join(r["guards"]))
                for suff,kind in [("FROM","selector"),("TO","selector"),("SETUP","setup"),("HOLD","hold")]:
                    require(k+"_"+suff,kind)
                commands.append(f"set_multicycle_path -setup ${k}_SETUP -from [get_pins ${k}_FROM] -to [get_pins ${k}_TO]")
                commands.append(f"set_multicycle_path -hold ${k}_HOLD -from [get_pins ${k}_FROM] -to [get_pins ${k}_TO]")
            elif kind=="clock_gate":
                header.append("# REVIEW generated clock: "+path+r["output"]+" from "+path+r["source"])
    walk(top,"",clocks)
    header.append("# Add generated-clock, Gray bus skew, I/O and technology-specific constraints.")
    return "\n".join(header+[""]+commands)+"\n"
