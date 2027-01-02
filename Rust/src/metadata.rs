//! Logical timing contract, independent of any synthesis engine.
//! Physical instance/pin names must be confirmed after mapping.
use crate::ast::{Diagnostic, Domain, PortKind, Result, Span};
use crate::compiler::{Metadata, PortInfo};
use std::collections::{BTreeMap, BTreeSet};
fn quote(s: &str) -> String {
    let mut v = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => v.push_str("\\\""),
            '\\' => v.push_str("\\\\"),
            '\n' => v.push_str("\\n"),
            '\r' => v.push_str("\\r"),
            '\t' => v.push_str("\\t"),
            c if c.is_control() => v.push_str(&format!("\\u{:04x}", c as u32)),
            _ => v.push(c),
        }
    }
    v.push('"');
    v
}
fn strmap(m: &BTreeMap<String, String>) -> String {
    format!(
        "{{{}}}",
        m.iter()
            .map(|(k, v)| format!("{}:{}", quote(k), quote(v)))
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn list<T>(items: impl IntoIterator<Item = T>, encode: impl Fn(T) -> String) -> String {
    format!(
        "[{}]",
        items.into_iter().map(encode).collect::<Vec<_>>().join(",")
    )
}

fn strings(items: &[String]) -> String {
    list(items, |s| quote(s))
}

pub fn json(m: &Metadata) -> String {
    encode(m, false)
}

/// The Yosys JSON frontend rejects null and boolean tokens even in extension fields.
pub fn yosys_extension(m: &Metadata) -> String {
    encode(m, true)
}

fn encode(m: &Metadata, yosys: bool) -> String {
    let absent = if yosys { "\"\"" } else { "null" };
    let flag = |value: bool| {
        if yosys {
            u8::from(value).to_string()
        } else {
            value.to_string()
        }
    };
    let domain = |d: &Option<Domain>| {
        d.as_ref()
            .map(|x| quote(&x.to_string()))
            .unwrap_or_else(|| absent.into())
    };
    let port =
        |p: &PortInfo| {
            format!(
            "{{\"name\":{},\"kind\":{},\"width\":{},\"domain\":{},\"clock_ref\":{},\"opaque\":{}}}",
            quote(&p.name), quote(&format!("{:?}", p.kind)), p.width, domain(&p.domain),
            p.clock_ref.as_deref().map(quote).unwrap_or_else(|| absent.into()), flag(p.opaque)
        )
        };
    let ports = m
        .ports
        .iter()
        .map(|(name, ports)| format!("{}:{}", quote(name), list(ports, port)))
        .collect::<Vec<_>>()
        .join(",\n");
    let syncs = list(&m.syncs, |s| {
        format!(
            concat!(
                "{{\"module\":{},\"source\":{},\"source_net\":{},\"source_domain\":{},",
                "\"domain\":{},\"prefix\":{},\"group\":{},\"registers\":{},\"stages\":{},\"width\":{},\"cross\":{}}}"
            ),
            quote(&s.module),
            quote(&s.source),
            quote(&s.source_net),
            quote(&s.source_domain.to_string()),
            quote(&s.destination.to_string()),
            quote(&s.prefix),
            quote(s.label()),
            list(1..=s.stages, |i| quote(&s.register(i))),
            s.stages,
            s.width,
            flag(s.cross)
        )
    });
    let crossings = list(&m.crossings, |c| {
        format!(
        concat!(
            "{{\"module\":{},\"source\":{},\"source_nets\":{},\"destination\":{},",
            "\"destination_nets\":{},\"from\":{},\"to\":{},\"guards\":{},\"branch\":{},\"status\":\"DECLARED_UNPROVEN\"}}"
        ),
        quote(&c.module), quote(&c.source), strings(&c.source_nets),
        quote(&c.destination), strings(&c.destination_nets), quote(&c.from.to_string()),
        quote(&c.to.to_string()), strings(&c.guards), quote(c.branch.keyword())
    )
    });
    let instances = list(&m.instances, |i| {
        format!(
            "{{\"module\":{},\"instance\":{},\"child\":{},\"clocks\":{},\"pins\":{}}}",
            quote(&i.module),
            quote(&i.name),
            quote(&i.child),
            strmap(&i.clock_map),
            list(&i.pins, |p| format!(
                concat!(
                "{{\"name\":{},\"kind\":{},\"width\":{},\"connection\":{},\"formal_domain\":{},",
                "\"mapped_domain\":{},\"actual_domain\":{}}}"
            ),
                quote(&p.name),
                quote(&format!("{:?}", p.kind)),
                p.width,
                quote(&p.connection),
                domain(&p.formal_domain),
                domain(&p.mapped_domain),
                domain(&p.actual_domain)
            ))
        )
    });
    let types = list(&m.types, |t| {
        format!(
            "{{\"module\":{},\"name\":{},\"width\":{},\"domain\":{},\"role\":{}}}",
            quote(&t.module),
            quote(&t.name),
            t.width,
            domain(&t.domain),
            quote(&t.role)
        )
    });
    let events = list(&m.events, |e| {
        format!(
            concat!(
                "{{\"module\":{},\"fsm\":{},\"source\":{},\"domain\":{},\"mode\":{},",
                "\"count\":{},\"pulse\":{},\"output\":{},\"states\":{}}}"
            ),
            quote(&e.module),
            quote(&e.fsm),
            quote(&e.source),
            quote(&e.domain.to_string()),
            quote(&e.mode),
            e.count,
            e.pulse,
            quote(&e.output),
            list(&e.states, |s| quote(s))
        )
    });
    let gates = list(&m.gates, |g| {
        format!(
        "{{\"module\":{},\"source\":{},\"output\":{},\"enable\":{},\"status\":\"REVIEW_GENERATED_CLOCK\"}}",
        quote(&g.module), quote(&g.clock), quote(&g.output), quote(&g.enable)
    )
    });
    let sampled = list(&m.sampled_resets, |(module, info)| {
        format!(
            "{{\"module\":{},\"summary\":{}}}",
            quote(module),
            quote(info)
        )
    });
    let resets = list(&m.reset_connections, |r| {
        format!(
        concat!("{{\"module\":{},\"source\":{},\"destination\":{},\"domain\":{},",
                "\"mode\":\"force\",\"stages\":0,\"assertion\":{},\"polarity\":{},\"status\":\"REVIEW_REQUIRED\"}}"),
        quote(&r.module),quote(&r.source),quote(&r.destination),quote(&r.domain.to_string()),
        quote(if r.asynchronous{"asynchronous"}else{"synchronous"}),
        quote(if r.active_low{"active_low"}else{"active_high"}))
    });
    let externals = list(&m.externals, |s| quote(s));
    let loads = list(&m.loads, |v| {
        format!(
            "{{\"module\":{},\"driver\":{},\"category\":{},\"estimated_loads\":{}}}",
            quote(&v.module),
            quote(&v.driver),
            quote(v.category),
            v.count
        )
    });
    let fanout = m.fanout;
    format!(
        "{{\n\"fanout_limit\":{fanout},\"rtl_loads\":{loads},\n\"ports\":{{{ports}}},\n\"syncs\":{syncs},\n\"if_cdc\":{crossings},\n\
         \"instances\":{instances},\n\"symbols\":{types},\n\"events\":{events},\n\
         \"clock_gates\":{gates},\n\"sampled_resets\":{sampled},\n\"reset_connections\":{resets},\n\"externals\":{externals}\n}}\n"
    )
}
pub fn top(m: &Metadata, requested: Option<&str>) -> Result<String> {
    if let Some(n) = requested {
        if m.ports.contains_key(n) {
            return Ok(n.into());
        }
        return Err(Diagnostic::new(
            "TOP",
            Span::default(),
            format!("unknown top {n}"),
        ));
    }
    let children = m
        .instances
        .iter()
        .map(|i| i.child.as_str())
        .collect::<BTreeSet<_>>();
    let roots = m
        .ports
        .keys()
        .filter(|x| !children.contains(x.as_str()) && !m.externals.contains(x.as_str()))
        .collect::<Vec<_>>();
    if roots.len() != 1 {
        return Err(Diagnostic::new(
            "TOP",
            Span::default(),
            "multiple possible tops; specify --top",
        ));
    }
    Ok((*roots[0]).clone())
}
fn join(path: &str, n: &str) -> String {
    if path.is_empty() {
        n.into()
    } else {
        format!("{path}/{n}")
    }
}
fn physical(d: &Domain, path: &str, clocks: &BTreeMap<String, String>) -> Domain {
    match d {
        Domain::Clock(e, c) => {
            Domain::Clock(*e, clocks.get(c).cloned().unwrap_or_else(|| join(path, c)))
        }
        Domain::Async(c) => Domain::Async(join(path, c)),
    }
}
// Opposite edges of the same physical clock are still timed paths.
fn same_clock(a: &Domain, b: &Domain) -> bool {
    a == b || matches!((a,b), (Domain::Clock(_,x),Domain::Clock(_,y)) if x==y)
}
/// Returns SDC/Tcl with deliberate mandatory fields. The caller must fill
/// clocks and mapped endpoint selectors. False paths are only to stage one.
pub fn sdc(m: &Metadata, top: &str) -> Result<String> {
    sdc_periods(m, top, &BTreeMap::new())
}
pub fn sdc_periods(m: &Metadata, top: &str, periods: &BTreeMap<String, f64>) -> Result<String> {
    let ports = m
        .ports
        .get(top)
        .ok_or_else(|| Diagnostic::new("TOP", Span::default(), "missing top"))?;
    let mut setup=vec!["# ClockVerilog SDC template: fill every blank before invoking STA.".to_string(),
        "# Physical names depend on the synthesized netlist. Verify selected pins and path coverage.".into(),
        "# Multicycle and false paths do not establish CDC protocol safety.".into(),
        "# Period units follow the timing tool (commonly ns).".into()];
    for (name, period) in periods {
        if !period.is_finite()
            || *period <= 0.
            || !ports
                .iter()
                .any(|p| p.kind == PortKind::InClock && p.name == *name)
        {
            return Err(Diagnostic::new(
                "CLOCK_PERIOD",
                Span::default(),
                format!("bad period or unknown input clock {name}"),
            ));
        }
    }
    let mut commands = vec![];
    let mut clocks = BTreeMap::new();
    for p in ports {
        if p.kind == PortKind::InClock {
            if let Some(period) = periods.get(&p.name) {
                clocks.insert(p.name.clone(), p.name.clone());
                commands.push(format!(
                    "create_clock -name {{{}}} -period {period} [get_ports {{{}}}]",
                    p.name, p.name
                ));
                continue;
            }
            let key = format!("CV_PERIOD_{}", p.name);
            let (tcl_name, value) = if p.name.contains('$') {
                (format!("{{{key}}}"), format!("${{{key}}}"))
            } else {
                (key.clone(), format!("${key}"))
            };
            setup.push(format!("set {tcl_name} {{}}"));
            setup.push(format!(
            "if {{![string is double -strict {value}] || !({value} > 0 && {value} < Inf)}} {{error \"Fill {key} with a finite positive clock period\"}}"
        ));
            commands.push(format!(
                "create_clock -name {{{}}} -period {value} [get_ports {{{}}}]",
                p.name, p.name
            ));
            clocks.insert(p.name.clone(), p.name.clone());
        }
    }
    // Check resolved objects before applying timing exceptions. Some STA tools
    // return opaque collections, others return ordinary Tcl lists.
    fn check_pins(setup: &mut Vec<String>, key: &str, width: usize) {
        setup.push(format!("set cv_pins [get_pins ${key}]"));
        setup.push("if {[llength [info commands sizeof_collection]]} {set cv_count [sizeof_collection $cv_pins]} else {set cv_count [llength $cv_pins]}".into());
        let test = if width == 0 {
            String::from("< 1")
        } else {
            format!("!= {width}")
        };
        setup.push(format!(
            "if {{$cv_count {test}}} {{error \"Fill {key} with correct mapped pin count\"}}"
        ));
    }
    let mut counter = 0usize;
    fn reviewed(setup: &mut Vec<String>, key: &str) {
        setup.push(format!("set {key} {{}}"));
        setup.push(format!("if {{${key} ne \"1\"}} {{error \"Review {key} and supply implementation constraints before STA\"}}"));
    }
    fn walk(
        m: &Metadata,
        modname: &str,
        path: &str,
        clocks: &BTreeMap<String, String>,
        setup: &mut Vec<String>,
        commands: &mut Vec<String>,
        counter: &mut usize,
    ) {
        for load in m
            .loads
            .iter()
            .filter(|v| v.module == modname && v.category == "sync-Q" && v.count > 1)
        {
            commands.push(format!("# REVIEW sync-Q path {}: {} estimated RTL loads. Verify actual mapped loads separately.",join(path,&load.driver),load.count));
        }
        for p in m.ports[modname]
            .iter()
            .filter(|p| p.kind == PortKind::OutClock)
        {
            if let Some(src) = p
                .clock_ref
                .as_ref()
                .filter(|src| clocks.contains_key(*src) && **src != p.name)
            {
                commands.push(format!(
                    "# Forwarded clock {} inherits {}. Check output latency.",
                    join(path, &p.name),
                    clocks[src]
                ));
            }
        }
        let mut buses = BTreeMap::<_, Vec<_>>::new();
        for s in m.syncs.iter().filter(|s| s.module == modname) {
            let a = physical(&s.source_domain, path, clocks);
            let b = physical(&s.destination, path, clocks);
            let first = join(path, &s.register(1));
            let last = join(path, &s.register(s.stages));
            if s.group.is_some() {
                setup.push(format!("# REVIEW group {}: {first} through {last}. Check chain preservation, reset release and reconvergence. Independent chains can disagree for a cycle.", s.label()));
            }
            if same_clock(&a, &b) {
                let reason = if a == b {
                    "same actual domain"
                } else {
                    "opposite edges of one clock"
                };
                commands.push(format!("# {first}: {reason}; no false path"));
                continue;
            }
            *counter += 1;
            let lane = s.source_net.split_once('[');
            let key = format!(
                "CV_{}_{}_FIRST_D",
                if lane.is_some() { "LANE" } else { "SYNC" },
                counter
            );
            if let Some((bus, _)) = lane {
                buses.entry((bus, b.clone())).or_default().push(key.clone());
                setup.push(format!("# REVIEW launch {} ({a}) to {first}/D. Resolve the driving Q or input port after mapping.",join(path,&s.source_net)));
            }
            setup.push(format!(
                "# {} -> {}; logical first-stage register: {} ({} stages)",
                s.source, b, first, s.stages
            ));
            setup.push(format!("set {key} {{}}"));
            setup.push(format!("if {{${key} eq \"\"}} {{error \"Fill {key} with mapped first-stage D pin selector\"}}"));
            check_pins(setup, &key, s.width);
            if m.syncs
                .iter()
                .any(|ch| ch.group.is_some() || ch.source_net.contains('['))
            {
                // Reject accidentally reused selectors before applying any exceptions.
                setup.push("set cv_pin_id $cv_pins".into());
                setup.push("if {[llength [info commands get_object_name]]} {set cv_pin_id [get_object_name $cv_pins]}".into());
                setup.push(format!("if {{[dict exists $cv_sync_pins $cv_pin_id]}} {{error \"Fill {key} with a distinct mapped first-stage D pin. Check for merged synchronizers\"}}"));
                setup.push(format!("dict set cv_sync_pins $cv_pin_id {key}"));
            }
            if lane.is_none() {
                commands.push(format!("set_false_path -to [get_pins ${key}]"));
            }
        }
        for ((bus, clock), pins) in buses {
            *counter += 1;
            reviewed(setup, &format!("CV_BUS_{}_REVIEWED", counter));
            setup.push(format!("# REVIEW independent lanes {} -> {clock} ({}). Verify encoding, coherency, reset sequence, bit skew and source-to-first-D max delay. Constrain mapped launch Q to first D. Check exception precedence. No automatic timing cut.",join(path,bus),pins.join(", ")));
        }
        for (_, info) in m
            .sampled_resets
            .iter()
            .filter(|(owner, _)| owner == modname)
        {
            setup.push(format!("# RESET {path} {info}"));
        }
        for r in m.reset_connections.iter().filter(|r| r.module == modname) {
            let dest = join(path, &r.destination);
            let source = join(path, &r.source);
            let domain = physical(&r.domain, path, clocks);
            let review = if r.asynchronous {
                "preserve recovery/removal and verify release"
            } else {
                "preserve setup/hold and specify source timing"
            };
            // No first-stage D pin exists. Fail closed until the integrator reviews the direct path.
            *counter += 1;
            let key = format!("CV_FORCE_{}_REVIEWED", counter);
            setup.push(format!("# REVIEW rst.force: {source} -> {dest} {domain}, {review}. Set {key} to 1 after review."));
            setup.push(format!("set {key} {{}}"));
            setup.push(format!(
                "if {{${key} ne \"1\"}} {{error \"Review {key} before STA\"}}"
            ));
        }
        for c in m.crossings.iter().filter(|c| c.module == modname) {
            if same_clock(
                &physical(&c.from, path, clocks),
                &physical(&c.to, path, clocks),
            ) {
                continue;
            }
            *counter += 1;
            let k = format!("CV_CDC_{}", counter);
            setup.push(format!(
                "# {} {} -> {}; guards: {}",
                c.branch.keyword(),
                join(path, &c.source),
                join(path, &c.destination),
                c.guards.join(" && ")
            ));
            setup.push("# REVIEW source stability, destination data window and reset order. Unrelated clocks require a protocol-specific constraint, not a generic cycle count.".into());
            for s in ["FROM", "TO"] {
                let key = format!("{k}_{s}");
                setup.push(format!("set {key} {{}}"));
                setup.push(format!("if {{${key} eq \"\"}} {{error \"Fill {key} with actual mapped endpoint selector\"}}"));
            }
            check_pins(setup, &format!("{k}_FROM"), 0);
            check_pins(setup, &format!("{k}_TO"), 0);
            reviewed(setup, &format!("{k}_REVIEWED"));
            setup.push(
                "# Supply reviewed path constraints separately. No automatic cycle relationship."
                    .into(),
            );
        }
        for gate in m.gates.iter().filter(|gate| gate.module == modname) {
            setup.push(format!(
                "# REVIEW generated clock: {} from {}",
                join(path, &gate.output),
                clocks
                    .get(&gate.clock)
                    .cloned()
                    .unwrap_or_else(|| join(path, &gate.clock))
            ));
        }
        for i in m.instances.iter().filter(|i| i.module == modname) {
            let child = i
                .clock_map
                .iter()
                .map(|(k, c)| {
                    (
                        k.clone(),
                        clocks.get(c).cloned().unwrap_or_else(|| join(path, c)),
                    )
                })
                .collect();
            walk(
                m,
                &i.child,
                &join(path, &i.name),
                &child,
                setup,
                commands,
                counter,
            );
        }
    }
    if m.syncs
        .iter()
        .any(|ch| ch.group.is_some() || ch.source_net.contains('['))
    {
        setup.push("set cv_sync_pins [dict create]".into());
    }
    walk(m, top, "", &clocks, &mut setup, &mut commands, &mut counter);
    setup.push("# Add generated-clock relationships, I/O delay, Gray bus skew and implementation-specific constraints.".into());
    setup.extend(commands);
    Ok(setup.join("\n") + "\n")
}
