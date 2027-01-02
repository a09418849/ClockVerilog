use crate::ast::*;
use crate::consteval;
mod arrays;
mod distribution;
mod intent;
mod specialize;
use distribution::Distribution;
pub use distribution::LoadEstimate;
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Wire,
    Neutral,
    Unknown,
    Reg,
    Clock,
    Reset,
    Pad,
    Latch,
    Constant,
}
#[derive(Debug, Clone)]
struct Symbol {
    kind: Kind,
    width: usize,
    domain: Option<Domain>,
    net: String,
    depth: usize,
    event: Option<RegEvent>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct RegEvent {
    domain: Domain,
    reset: Option<(Edge, String)>,
}
#[derive(Debug, Clone)]
struct Value {
    text: String,
    width: usize,
    domain: Option<Domain>,
    kind: Kind,
    source: Option<RegisterRead>,
    constant: bool,
}
impl Value {
    fn data(text: impl Into<String>, width: usize, domain: Option<Domain>) -> Self {
        Self {
            text: text.into(),
            width,
            domain,
            kind: Kind::Wire,
            source: None,
            constant: false,
        }
    }
    fn literal(text: String, w: usize) -> Self {
        Self {
            text,
            width: w,
            domain: None,
            kind: Kind::Constant,
            source: None,
            constant: true,
        }
    }
}
#[derive(Debug, Clone)]
struct RegisterRead {
    name: String,
    lo: usize,
    hi: usize,
    word: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct PortInfo {
    pub name: String,
    pub kind: PortKind,
    pub width: usize,
    pub domain: Option<Domain>,
    pub clock_ref: Option<String>,
    pub opaque: bool,
}

#[derive(Debug, Clone)]
pub struct SyncInfo {
    pub module: String,
    pub source: String,
    pub source_net: String,
    pub source_domain: Domain,
    pub destination: Domain,
    pub prefix: String,
    pub group: Option<String>,
    pub stages: usize,
    pub width: usize,
    pub cross: bool,
}

impl SyncInfo {
    pub fn label(&self) -> &str {
        self.group.as_deref().unwrap_or("default")
    }
    pub fn register(&self, i: usize) -> String {
        match &self.group {
            Some(g) => format!("{}_{i}_{g}", self.prefix),
            None => format!("{}_{i}", self.prefix),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CdcBranch {
    If,
    Else,
}
impl CdcBranch {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::If => "if_cdc",
            Self::Else => "else_cdc",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdcInfo {
    pub branch: CdcBranch,
    pub module: String,
    pub source: String,
    pub source_nets: Vec<String>,
    pub destination: String,
    pub destination_nets: Vec<String>,
    pub from: Domain,
    pub to: Domain,
    pub guards: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PinInfo {
    pub name: String,
    pub kind: PortKind,
    pub width: usize,
    pub connection: String,
    pub formal_domain: Option<Domain>,
    pub mapped_domain: Option<Domain>,
    pub actual_domain: Option<Domain>,
}

#[derive(Debug, Clone)]
pub struct InstanceInfo {
    pub module: String,
    pub name: String,
    pub child: String,
    pub clock_map: BTreeMap<String, String>,
    pub pins: Vec<PinInfo>,
}

#[derive(Debug, Clone)]
pub struct EventInfo {
    pub module: String,
    pub fsm: String,
    pub source: String,
    pub domain: Domain,
    pub mode: String,
    pub count: usize,
    pub pulse: usize,
    pub output: String,
    pub states: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct GateInfo {
    pub module: String,
    pub clock: String,
    pub output: String,
    pub enable: String,
}
#[derive(Debug, Clone)]
pub struct TypeInfo {
    pub module: String,
    pub name: String,
    pub width: usize,
    pub domain: Option<Domain>,
    pub role: String,
}
#[derive(Debug, Clone)]
pub struct DirectReset {
    pub module: String,
    pub source: String,
    pub destination: String,
    pub domain: Domain,
    pub active_low: bool,
    pub asynchronous: bool,
}
#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub sampled_resets: Vec<(String, String)>,
    pub loads: Vec<LoadEstimate>,
    pub fanout: usize,
    pub reset_connections: Vec<DirectReset>,
    pub ports: BTreeMap<String, Vec<PortInfo>>,
    pub syncs: Vec<SyncInfo>,
    pub crossings: Vec<CdcInfo>,
    pub instances: Vec<InstanceInfo>,
    pub types: Vec<TypeInfo>,
    pub events: Vec<EventInfo>,
    pub gates: Vec<GateInfo>,
    pub externals: BTreeSet<String>,
}
#[derive(Debug, Clone)]
pub struct Output {
    pub notes: Vec<(Span, String)>,
    pub verilog: String,
    pub metadata: Metadata,
    pub warnings: Vec<String>,
}
#[derive(Debug, Clone)]
pub struct Options {
    pub sync_min: usize,
    pub fanout: usize,
    pub fanin: usize,
    pub mux_depth: usize,
    pub logic_depth: usize,
    pub attributes: bool,
    pub source_comments: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            sync_min: 3,
            fanout: 32,
            fanin: 32,
            mux_depth: 3,
            logic_depth: 32,
            attributes: true,
            source_comments: false,
        }
    }
}

pub fn compile(modules: Vec<Module>, options: &Options) -> Result<Output> {
    let mut issues = vec![];
    let mut out = compile_reporting(modules, options, &mut issues)?;
    out.warnings.extend(issues.iter().map(ToString::to_string));
    Ok(out)
}

pub(crate) fn compile_reporting(
    modules: Vec<Module>,
    options: &Options,
    issues: &mut Vec<Diagnostic>,
) -> Result<Output> {
    if modules.is_empty() {
        return Err(Diagnostic::new(
            "MODULE",
            Span::default(),
            "source contains no module",
        ));
    }
    if !(2..=64).contains(&options.sync_min) {
        return Err(Diagnostic::new(
            "SYNC_MIN",
            Span::default(),
            "project minimum must be 2..64",
        ));
    }
    if [
        options.fanin,
        options.fanout,
        options.logic_depth,
        options.mux_depth,
    ]
    .contains(&0)
    {
        return Err(Diagnostic::new(
            "LIMIT",
            Span::default(),
            "limits must be positive",
        ));
    }
    let mut names = BTreeMap::new();
    let mut order = vec![];
    for m in modules {
        if names.contains_key(&m.name) {
            issues.push(Diagnostic::new(
                "MODULE_DUP",
                m.span,
                format!("duplicate module {}", m.name),
            ));
            continue;
        }
        order.push(m.name.clone());
        names.insert(m.name.clone(), m);
    }
    specialize::expand(&mut names, &mut order, options, issues)?;
    let mut out = Output {
        notes: vec![],
        verilog: "`default_nettype none\n".into(),
        metadata: Metadata {
            fanout: options.fanout,
            ..Metadata::default()
        },
        warnings: vec![],
    };
    let mut visiting = BTreeSet::new();
    let mut summaries = BTreeMap::new();
    let mut failed = BTreeSet::new();
    fn visit(
        n: &str,
        names: &BTreeMap<String, Module>,
        opts: &Options,
        visiting: &mut BTreeSet<String>,
        out: &mut Output,
        summaries: &mut BTreeMap<String, Distribution>,
        issues: &mut Vec<Diagnostic>,
        failed: &mut BTreeSet<String>,
    ) -> Result<()> {
        if out.metadata.ports.contains_key(n) || failed.contains(n) {
            return Ok(());
        }
        let m = names.get(n).ok_or_else(|| {
            Diagnostic::new(
                "INSTANCE_MODULE",
                Span::default(),
                format!("unknown module {n}; provide its ClockVerilog or extern signature"),
            )
        })?;
        if !visiting.insert(n.to_string()) {
            return Err(Diagnostic::new(
                "INSTANCE_CYCLE",
                m.span,
                format!("recursive instance of {n}"),
            ));
        }
        for item in &m.body {
            if let Item::Instance(i) = item {
                if names.contains_key(&i.module) {
                    if let Err(e) = visit(
                        &i.module, names, opts, visiting, out, summaries, issues, failed,
                    ) {
                        issues.push(e);
                        failed.insert(i.module.clone());
                    }
                }
            }
        }
        visiting.remove(n);
        let mut c = Compiler::new(m.clone(), opts.clone(), out.metadata.ports.clone());
        // A broken child has no reliable port signature. Check unrelated items
        // in the parent without pretending the failed instance is valid.
        c.m.body
            .retain(|it| !matches!(it,Item::Instance(i) if failed.contains(&i.module)));
        // Parsing and specialization may already have discarded a driver.
        // Its absence cannot prove that a register is undriven.
        let blocked = c.m.body.len() != m.body.len()
            || issues.iter().any(|d| {
                !d.code.starts_with("W_") && (m.span.start..m.span.end).contains(&d.span.start)
            });
        for item in &m.body {
            if let Item::Instance(i) = item {
                let Some(child) = summaries.get(&i.module) else {
                    continue;
                };
                for (pin, _) in &i.pins {
                    let prefix = format!("{pin}[");
                    for (key, loads) in child.loads.range(pin.clone()..) {
                        if key != pin && !key.starts_with(pin) {
                            break;
                        }
                        if key == pin || key.starts_with(&prefix) {
                            c.child_loads
                                .insert((i.name.clone(), key.clone()), loads.clone());
                        }
                    }
                }
            }
        }
        let before = issues.len();
        let (rtl, ports) = c.lower(issues, blocked)?;
        let broken = blocked || issues.len() > before;
        out.notes.append(&mut c.review.notes);
        out.metadata.sampled_resets.append(&mut c.review.sampled);
        issues.append(&mut c.review.diagnostics);
        // Independent samplers can resolve on different destination cycles.
        let mut families = BTreeMap::new();
        for ch in c.syncs.values().filter(|ch| ch.info.cross) {
            families
                .entry((&ch.info.source_net, &ch.info.destination))
                .or_insert_with(Vec::new)
                .push(ch);
        }
        for ((source, domain), family) in families {
            if family.len() < 2 {
                continue;
            }
            let mut warning = Diagnostic::new("W_SYNC_GROUP_CDC", family[0].span,
                format!("{n}.{source}: {} independent synchronizers into {domain} may observe transitions on different cycles", family.len()))
                .help("share one chain for coherent decisions or reset release. Check reconvergence and confirm that synthesis preserved the intended chains");
            for ch in family {
                warning.sites.push((
                    ch.span,
                    format!(
                        "group {}: {} through {}",
                        ch.info.label(),
                        ch.info.register(1),
                        ch.info.register(ch.info.stages)
                    ),
                ));
            }
            issues.push(warning);
        }
        // Index the actual emitted stage names once. Never infer a group from
        // a user signal's spelling or from the presence of a name suffix.
        let mut taps = BTreeMap::new();
        for chain in c.syncs.values() {
            for i in 1..=chain.info.stages {
                taps.insert(chain.info.register(i), &chain.info);
            }
        }
        for (src, uses) in &c.dist.loads {
            let count: usize = uses.iter().map(|a| a.0).sum();
            let root = src.split('[').next().unwrap_or(src);
            let tap = taps.get(root);
            let category = if tap.is_some() {
                "sync-Q"
            } else {
                c.classify(root)
            };
            if count > 1 || category == "sync-Q" {
                out.metadata.loads.push(LoadEstimate {
                    module: n.into(),
                    driver: src.clone(),
                    category,
                    count,
                });
            }
            if count > opts.fanout {
                let group = tap
                    .map(|s| format!(" (group {})", s.label()))
                    .unwrap_or_default();
                let hint = if tap.is_some_and(|s| !s.cross) {
                    "review the same-domain delay and its consumers. Separate .sync(n).group(\"name\") chains may be merged by synthesis"
                } else if tap.is_some() {
                    "only for independent consumers, consider .sync(n).group(\"east\") and .sync(n).group(\"west\"). Each chain may sample on a different cycle. Keep one chain if consumers must agree"
                } else if category == "direct-reset" {
                    "review payload resets and preserve release checks"
                } else {
                    "review the consumers and their enable conditions. Check actual loads after synthesis"
                };
                let mut sites = BTreeMap::new();
                for &(load, sp) in uses {
                    sites.entry(sp.start).or_insert((sp, 0usize)).1 += load;
                }
                let message = format!(
                    "{n}.{src}{group}: {count} estimated RTL loads exceed threshold {} [{category}, source {root}]",
                    opts.fanout
                );
                let mut warning = Diagnostic::new("W_FANOUT", uses[0].1, message).help(hint);
                for (_, (sp, load)) in sites {
                    let mut label = if load == 0 {
                        "instance connection".to_string()
                    } else {
                        format!("{load} estimated load(s)")
                    };
                    if let Some(dest) = c.dist.consumers.get(&sp.start) {
                        label.push_str(&format!("; destinations: {dest}"));
                    }
                    warning.sites.push((sp, label));
                }
                issues.push(warning);
            }
        }
        if broken {
            failed.insert(n.to_owned());
            return Ok(());
        }

        summaries.insert(n.into(), c.dist);
        out.verilog.push_str(&rtl);
        out.metadata.ports.insert(n.to_string(), ports);
        out.metadata
            .syncs
            .extend(c.syncs.into_values().map(|s| s.info));
        out.metadata.crossings.extend(c.crossings);
        out.metadata.instances.extend(c.instances);
        out.metadata.events.extend(c.event_info);
        out.metadata.gates.extend(c.gate_info);
        out.metadata.reset_connections.extend(c.direct);
        if m.external {
            out.metadata.externals.insert(n.to_owned());
        } else {
            out.metadata
                .types
                .extend(c.syms.iter().map(|(name, s)| TypeInfo {
                    module: n.into(),
                    name: name.clone(),
                    width: s.width,
                    domain: s.domain.clone(),
                    role: format!("{:?}", s.kind),
                }));
        }

        Ok(())
    }
    for n in order {
        if let Err(e) = visit(
            &n,
            &names,
            options,
            &mut visiting,
            &mut out,
            &mut summaries,
            issues,
            &mut failed,
        ) {
            issues.push(e);
            failed.insert(n);
        }
    }
    if let Some(index) = issues.iter().position(|d| !d.code.starts_with("W_")) {
        let mut first = issues.remove(index);
        first.additional = std::mem::take(issues);
        return Err(first);
    }
    out.verilog.push_str("`default_nettype wire\n");
    Ok(out)
}
#[derive(Debug, Clone)]
struct SyncChain {
    info: SyncInfo,
    span: Span,
}
#[derive(Debug, Clone)]
struct FsmDesc {
    ev: RegEvent,
    width: usize,
    states: BTreeMap<String, u128>,
    span: Span,
}
#[derive(Debug, Clone)]
struct CrossCtx {
    branch: CdcBranch,
    dest: String,
    nets: Vec<String>,
    guards: Vec<String>,
}
#[derive(Debug, Clone)]
struct EventGen {
    name: String,
    stem: String,
    fsm: String,
    source: Value,
    domain: Domain,
    mode: String,
    count: usize,
    pulse: usize,
    reset: String,
    states: BTreeSet<String>,
    span: Span,
}
#[derive(Debug, Clone)]
struct Target {
    name: String,
    lo: usize,
    hi: usize,
    addr: Option<Expr>,
}
#[derive(Debug, Clone)]
struct TypedStage {
    v: Value,
    stage: usize,
}
struct Compiler {
    review: intent::Review,
    m: Module,
    opts: Options,
    interfaces: BTreeMap<String, Vec<PortInfo>>,
    syms: BTreeMap<String, Symbol>,
    consts: BTreeMap<String, (u128, usize)>,
    fsms: BTreeMap<String, FsmDesc>,
    declared: BTreeSet<String>,
    generated: BTreeSet<String>,
    owners: BTreeMap<String, Span>,
    word_owners: BTreeMap<String, BTreeMap<usize, Span>>,
    state_scope: Option<String>,
    dec: Vec<String>,
    assign: Vec<String>,
    seq: Vec<String>,
    syncs: BTreeMap<String, SyncChain>,
    crossings: Vec<CdcInfo>,
    instances: Vec<InstanceInfo>,
    events: BTreeMap<String, EventGen>,
    gates: BTreeMap<String, String>,
    temp: usize,
    scope_reset: Option<String>,
    state_case: Option<String>,
    direct: Vec<DirectReset>,
    array_decls: BTreeMap<String, Span>,
    dist: Distribution,
    child_loads: BTreeMap<(String, String), Vec<(usize, Span)>>,
    mux_paths: BTreeMap<String, Vec<String>>,
    event_info: Vec<EventInfo>,
    gate_info: Vec<GateInfo>,
}
fn bits(w: usize) -> String {
    if w == 1 {
        String::new()
    } else {
        format!("[{}:0] ", w - 1)
    }
}
fn stem(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            if gap && !out.is_empty() && !out.ends_with('_') {
                out.push('_')
            }
            gap = false;
            out.push(c)
        } else {
            gap = true
        }
    }
    if out.is_empty() {
        "expr".into()
    } else {
        out
    }
}
fn merge_domain(a: Option<Domain>, b: Option<Domain>, sp: Span) -> Result<Option<Domain>> {
    if let (Some(x), Some(y)) = (&a, &b) {
        if x != y {
            return Err(Diagnostic::new("CDC",sp,format!("clock domain mismatch: found {x}, expected {y}")).help("synchronize a single-bit level explicitly, or mark only the accepting branch with if_cdc or else_cdc for a reviewed registered data crossing"));
        }
    }
    Ok(a.or(b))
}
fn sync_base(e: &Expr) -> &Expr {
    match &e.k {
        ExprKind::Method(base, m, _) if m == "group" => base,
        _ => e,
    }
}
fn contains_sync(e: &Expr) -> bool {
    matches!(&e.k,ExprKind::Method(_,m,_) if m=="sync")
        || e.children().into_iter().any(contains_sync)
}
fn unary_width(op: &str, width: usize) -> usize {
    if matches!(op, "!" | "|" | "&" | "^" | "~|" | "~&" | "~^" | "^~") {
        1
    } else {
        width
    }
}
fn replicated(count: usize, mut value: Value, sp: Span) -> Result<Value> {
    value.width = value
        .width
        .checked_mul(count)
        .filter(|w| (1..=1024).contains(w))
        .ok_or_else(|| {
            Diagnostic::new("REPEAT_WIDTH", sp, "replication must produce 1..1024 bits")
                .help("use a positive constant repeat count")
        })?;
    value.text = format!("{{{count}{{{}}}}}", value.text);
    value.source = None;
    Ok(value)
}
fn force_parts(c: &Expr) -> Option<(&Expr, bool)> {
    let (node, low) = match &c.ungroup().k {
        ExprKind::Unary(op, v) if op == "!" => (v.ungroup(), true),
        _ => (c.ungroup(), false),
    };
    if let ExprKind::Method(src, m, args) = &node.k {
        if m == "force" && args.is_empty() {
            return Some((src, low));
        }
    }
    None
}
fn bad_force(sp: Span) -> Diagnostic {
    Diagnostic::new(
        "RESET_FORCE",
        sp,
        "direct reset is restricted to a complete reset condition",
    )
    .help("use if (rst.force) or if (!rst_n.force) at the control root")
    .help("use statrst rst.force -> IDLE inside an FSM")
    .help("use rst.sync(3) for a sampled level")
}
fn state_label(fsm: &str, label: &str) -> String {
    format!("__cv_state_{}_{}_{}", fsm.len(), fsm, label)
}
fn bad_selector(sp: Span) -> Diagnostic {
    Diagnostic::new(
        "ARRAY_SELECTOR",
        sp,
        "[:] is only valid as the word selector of an array write",
    )
    .help("read one word with array.q[address][hi:lo]")
    .help("write all words with array.d[:][hi:lo] = constant")
}
impl Compiler {
    fn new(m: Module, opts: Options, interfaces: BTreeMap<String, Vec<PortInfo>>) -> Self {
        Self {
            review: Default::default(),
            direct: Vec::new(),
            array_decls: BTreeMap::new(),
            dist: Distribution::default(),
            child_loads: BTreeMap::new(),
            mux_paths: BTreeMap::new(),
            m,
            opts,
            interfaces,
            syms: BTreeMap::new(),
            consts: BTreeMap::new(),
            fsms: BTreeMap::new(),
            declared: BTreeSet::new(),
            generated: BTreeSet::new(),
            owners: BTreeMap::new(),
            word_owners: BTreeMap::new(),
            state_scope: None,
            dec: vec![],
            assign: vec![],
            seq: vec![],
            syncs: BTreeMap::new(),
            crossings: vec![],
            instances: vec![],
            events: BTreeMap::new(),
            gates: BTreeMap::new(),
            temp: 0,
            scope_reset: None,
            state_case: None,
            event_info: vec![],
            gate_info: vec![],
        }
    }
    fn reserve(&mut self, n: &str, sp: Span) -> Result<()> {
        if !self.declared.insert(n.into()) || self.generated.contains(n) {
            return Err(Diagnostic::new(
                "DUP_NAME",
                sp,
                format!("duplicate or generated name {n}"),
            ));
        }
        Ok(())
    }
    fn gen(&mut self, n: &str, sp: Span) -> Result<()> {
        if self.declared.contains(n) || !self.generated.insert(n.into()) {
            return Err(Diagnostic::new(
                "GENERATED_NAME_COLLISION",
                sp,
                format!("generated signal {n} collides with a declaration"),
            ));
        }
        Ok(())
    }
    fn add(&mut self, n: &str, s: Symbol, sp: Span) -> Result<()> {
        self.reserve(n, sp)?;
        self.syms.insert(n.into(), s);
        Ok(())
    }
    fn sym(&self, n: &str, sp: Span) -> Result<Symbol> {
        self.syms.get(n).cloned().ok_or_else(|| {
            Diagnostic::new("FORWARD_REF", sp, format!("{n} is not defined before use"))
        })
    }
    fn num(&self, x: &Expr) -> Result<usize> {
        usize::try_from(consteval::evaluate(x, &self.consts)?)
            .map_err(|_| Diagnostic::new("CONST", x.span, "constant is outside supported range"))
    }
    fn width(&self, r: &Range) -> Result<usize> {
        match r {
            None => Ok(1),
            Some((h, l)) => {
                let hi = self.num(h)?;
                let lo = self.num(l)?;
                if lo != 0 || hi >= 1024 {
                    Err(Diagnostic::new(
                        "WIDTH",
                        h.span.join(l.span),
                        "declaration requires [N:0], width 1..1024",
                    ))
                } else {
                    Ok(hi + 1)
                }
            }
        }
    }
    fn clock(&self, n: &str, sp: Span) -> Result<String> {
        let s = self.sym(n, sp)?;
        if s.kind != Kind::Clock {
            return Err(Diagnostic::new(
                "CLOCK_TYPE",
                sp,
                format!("{n} is not inclk/setclk"),
            ));
        }
        Ok(s.net)
    }
    fn reset(&self, n: &str, sp: Span) -> Result<String> {
        let s = self.sym(n, sp)?;
        if s.kind != Kind::Reset {
            return Err(Diagnostic::new(
                "RESET_TYPE",
                sp,
                format!("{n} is not inrst/wirerst"),
            ));
        }
        Ok(s.net)
    }
    fn event(&mut self, e: &Event) -> Result<RegEvent> {
        let clk = self.clock(&e.clock.clock, e.clock.span)?;
        let base = Domain::Clock(Edge::Pos, clk.clone());
        let net = if let Some(g) = &e.clock.gate {
            // Only direct single-bit references or a single synchronization expression.
            let gx = g.ungroup();
            if !matches!(
                &gx.k,
                ExprKind::Id(_) | ExprKind::Member(_, _) | ExprKind::Method(_, _, _)
            ) {
                return Err(Diagnostic::new("GATE_ENABLE",g.span,"gt requires a named one-bit enable or inline .sync(n); define combination logic first"));
            }
            let v = self.expr(g, Some(base), false, None)?;
            if v.width != 1 {
                return Err(Diagnostic::new(
                    "GATE_ENABLE",
                    g.span,
                    "gate enable must be one bit",
                ));
            }
            let key = format!("{clk}_{}", v.text);
            if let Some(n) = self.gates.get(&key) {
                n.clone()
            } else {
                let n = format!("{}_gt_{}", clk, stem(&g.repr()));
                let le = format!("{n}_enable_latched");
                self.gen(&n, g.span)?;
                self.gen(&le, g.span)?;
                self.dec.push(format!("wire {n};"));
                self.dec.push(format!("reg {le};"));
                self.seq.push(format!(
                    "always @* begin\n    if (!{clk}) {le} = {};\nend",
                    v.text
                ));
                self.assign.push(format!("assign {n} = {clk} & {le};"));
                self.gates.insert(key, n.clone());
                self.gate_info.push(GateInfo {
                    module: self.m.name.clone(),
                    clock: clk,
                    output: n.clone(),
                    enable: v.text,
                });
                n
            }
        } else {
            clk
        };
        let reset = if let Some((edge, n)) = &e.reset {
            Some((*edge, self.reset(n, e.clock.span)?))
        } else {
            None
        };
        Ok(RegEvent {
            domain: Domain::Clock(e.clock.edge, net),
            reset,
        })
    }
    fn plain_event(&mut self, e: &Event) -> Result<Domain> {
        let v = self.event(e)?;
        if v.reset.is_some() {
            return Err(Diagnostic::new(
                "CLOCK",
                e.clock.span,
                "domain annotation cannot specify reset",
            ));
        }
        Ok(v.domain)
    }
    fn val_of(&self, s: &Symbol) -> Value {
        Value {
            text: s.net.clone(),
            width: s.width,
            domain: s.domain.clone(),
            kind: s.kind,
            source: None,
            constant: matches!(s.kind, Kind::Constant | Kind::Neutral),
        }
    }
    fn reference(&self, x: &Expr, allow_reset: bool) -> Result<Value> {
        use ExprKind::*;
        match &x.ungroup().k {
            Id(n) => {
                let s = self.sym(n, x.span)?;
                match s.kind {
                    Kind::Constant if s.depth > 0 => Err(Diagnostic::new(
                        "TABLE_INDEX",
                        x.span,
                        format!("read {n}[address]"),
                    )),
                    Kind::Reg => Err(Diagnostic::new(
                        "BARE_REG",
                        x.span,
                        format!("read {n}.q, not bare {n}"),
                    )),
                    Kind::Latch => Err(Diagnostic::new(
                        "LATCH_READ",
                        x.span,
                        format!("read {n}.latch.q"),
                    )),
                    Kind::Clock => Err(Diagnostic::new(
                        "CLOCK_OP",
                        x.span,
                        "clock cannot be used as data",
                    )),
                    Kind::Reset if !allow_reset => Err(Diagnostic::new(
                        "RAW_RESET",
                        x.span,
                        "use reset.sync(n) as data",
                    )
                    .help("reset level is asynchronous even if derived from synchronous logic")),
                    Kind::Pad => Err(Diagnostic::new("PAD_READ", x.span, "use pad.i.sync(n)")),
                    _ => Ok(self.val_of(&s)),
                }
            }
            Member(base, m) => {
                if m == "cur" {
                    let n = base.id().ok_or_else(|| {
                        Diagnostic::new("FSM_SCOPE", x.span, "invalid FSM state reference")
                    })?;
                    if self.state_scope.as_deref() != Some(n) {
                        return Err(Diagnostic::new(
                            "FSM_SCOPE",
                            x.span,
                            "FSM state is private to its block",
                        ));
                    }
                    let f = self
                        .fsms
                        .get(n)
                        .ok_or_else(|| Diagnostic::new("FSM_DECL", x.span, "unknown FSM"))?;
                    return Ok(Value::data(
                        format!("{n}_cur"),
                        f.width,
                        Some(f.ev.domain.clone()),
                    ));
                }
                if m == "q" {
                    if let ExprKind::Member(b, l) = &base.k {
                        if l == "latch" {
                            let n = b.id().ok_or_else(|| {
                                Diagnostic::new("LATCH_READ", x.span, "invalid latch")
                            })?;
                            let s = self.sym(n, x.span)?;
                            if s.kind != Kind::Latch {
                                return Err(Diagnostic::new("LATCH_READ", x.span, "not a latch"));
                            }
                            return Ok(self.val_of(&s));
                        }
                    }
                    let n = base.id().ok_or_else(|| {
                        Diagnostic::new("MEMBER", x.span, "expected register name")
                    })?;
                    let s = self.sym(n, x.span)?;
                    if s.kind != Kind::Reg {
                        return Err(Diagnostic::new("PIN_DIRECTION", x.span, ".q requires DFF"));
                    }
                    if s.depth > 0 {
                        return Err(Diagnostic::new(
                            "ARRAY_COMPLETE",
                            x.span,
                            "array requires .q[word][hi:lo]",
                        )
                        .related(self.array_decls[&s.net], "array declared here")
                        .help(format!(
                            "use {}.q[address][{}:0]",
                            s.net,
                            s.width - 1
                        )));
                    }
                    let mut v = self.val_of(&s);
                    v.source = Some(RegisterRead {
                        name: n.into(),
                        lo: 0,
                        hi: s.width - 1,
                        word: None,
                    });
                    return Ok(v);
                }
                if m == "i" {
                    let n = base
                        .id()
                        .ok_or_else(|| Diagnostic::new("PAD_READ", x.span, "invalid pad"))?;
                    let s = self.sym(n, x.span)?;
                    if s.kind != Kind::Pad {
                        return Err(Diagnostic::new(
                            "PAD_READ",
                            x.span,
                            ".i requires inout port",
                        ));
                    }
                    return Ok(Value {
                        text: s.net,
                        width: s.width,
                        domain: Some(Domain::Async(format!("{n}_i"))),
                        kind: Kind::Pad,
                        source: None,
                        constant: false,
                    });
                }
                Err(Diagnostic::new(
                    "PIN_DIRECTION",
                    x.span,
                    format!("{} is not readable", x.repr()),
                ))
            }
            _ => Err(Diagnostic::new(
                "EXPR",
                x.span,
                "expected readable wire reference",
            )),
        }
    }
    fn array_parts(&self, x: &Expr, m: &str) -> Option<(String, Expr, Expr, Expr)> {
        let (inner, h, l) = match &x.k {
            ExprKind::Slice(b, h, l) => (b.as_ref(), h.as_ref(), l.as_ref()),
            ExprKind::Index(b, i) => (b.as_ref(), i.as_ref(), i.as_ref()),
            _ => return None,
        };
        if let ExprKind::Index(base, word) = &inner.k {
            if let ExprKind::Member(id, mem) = &base.k {
                if mem == m {
                    if let Some(n) = id.id() {
                        if self
                            .syms
                            .get(n)
                            .is_some_and(|s| s.kind == Kind::Reg && s.depth > 0)
                        {
                            return Some((n.into(), word.as_ref().clone(), h.clone(), l.clone()));
                        }
                    }
                }
            }
        }
        None
    }
    fn range_of(&self, h: &Expr, l: &Expr, width: usize) -> Result<(usize, usize)> {
        let hi = self.num(h)?;
        let lo = self.num(l)?;
        if hi < lo || hi >= width {
            return Err(Diagnostic::new(
                "INDEX",
                h.span.join(l.span),
                format!("slice [{hi}:{lo}] outside width {width}"),
            ));
        }
        Ok((hi, lo))
    }
    fn bank(n: &str, i: usize, hi: usize, lo: usize, w: usize) -> String {
        let s = format!("{n}_q_word_{i}");
        if w == 1 {
            s
        } else {
            format!("{s}[{hi}:{lo}]")
        }
    }
    fn register_bits(
        symbol: &Symbol,
        name: &str,
        lo: usize,
        hi: usize,
        word: Option<usize>,
    ) -> Vec<String> {
        let bits = |net: String| {
            (lo..=hi).map(move |bit| {
                if symbol.width == 1 {
                    net.clone()
                } else {
                    format!("{net}[{bit}]")
                }
            })
        };
        if symbol.depth == 0 {
            bits(name.to_owned()).collect()
        } else {
            let (start, end) = word.map_or((0, symbol.depth), |i| (i, i + 1));
            (start..end)
                .flat_map(|i| bits(format!("{name}_q_word_{i}")))
                .collect()
        }
    }
    fn addr(&mut self, e: &Expr, s: &Symbol, d: Option<Domain>) -> Result<Value> {
        if matches!(e.k, ExprKind::All) {
            return Err(bad_selector(e.span));
        }
        let aw = (usize::BITS - (s.depth - 1).leading_zeros()) as usize;
        if let Ok(k) = self.num(e) {
            if k >= s.depth {
                return Err(Diagnostic::new(
                    "ARRAY_INDEX",
                    e.span,
                    format!("{} index {k} outside 0..={}", s.net, s.depth - 1),
                )
                .related(self.array_decls[&s.net], "array declared here")
                .help(format!("use an index smaller than {}", s.depth)));
            }
            return Ok(Value::literal(format!("{aw}'d{k}"), aw));
        }
        let v = self.expr(e, d, false, None).map_err(|err| {
            err.related(self.array_decls[&s.net], "array declared here")
                .help(format!(
                    "supply a {aw}-bit address in the consuming clock domain"
                ))
                .help("use [:] only for a full-array constant write")
        })?;
        if v.width != aw {
            return Err(Diagnostic::new(
                "ARRAY_INDEX",
                e.span,
                format!("expected {aw} word address bits, found {}", v.width),
            )
            .related(self.array_decls[&s.net], "array declared here")
            .help(format!("provide a {aw}-bit address for {} words", s.depth)));
        }
        Ok(v)
    }
    fn cross(
        &mut self,
        mut v: Value,
        d: Option<Domain>,
        ctx: Option<&CrossCtx>,
        sp: Span,
    ) -> Result<Value> {
        if let (Some(a), Some(b)) = (&v.domain, &d) {
            if a != b {
                if let Some(c) = ctx {
                    if let Some(src) = v.source.clone() {
                        if matches!(a, Domain::Clock(_, _)) && matches!(b, Domain::Clock(_, _)) {
                            let info = CdcInfo {
                                branch: c.branch,
                                module: self.m.name.clone(),
                                source_nets: Self::register_bits(
                                    &self.syms[&src.name],
                                    &src.name,
                                    src.lo,
                                    src.hi,
                                    src.word,
                                ),
                                source: src.name,
                                destination: c.dest.clone(),
                                destination_nets: c.nets.clone(),
                                from: a.clone(),
                                to: b.clone(),
                                guards: c.guards.clone(),
                            };
                            self.review.crossed += 1;
                            if !self.crossings.contains(&info) {
                                let message = format!(
                                    "{} -> {} ({a} -> {b}) via {} under {}. Protocol not proven",
                                    info.source,
                                    info.destination,
                                    info.branch.keyword(),
                                    info.guards.join(" && ")
                                );
                                self.review.notes.push((sp, message.clone()));
                                self.review.diagnostics.push(Diagnostic::new(
                                    "W_CDC_DECLARED",
                                    sp,
                                    message,
                                ));
                                self.crossings.push(info);
                            }
                            v.domain = d;
                            return Ok(v);
                        }
                    }
                    return Err(Diagnostic::new("CDC_SOURCE",sp,format!("{} only permits a crossing from an explicit registered .q to a DFF data input",c.branch.keyword())));
                }
                merge_domain(v.domain.clone(), d, sp)?;
            }
        } else if v.domain.is_none() && !v.constant && v.kind != Kind::Constant && d.is_some() {
            return Err(Diagnostic::new(
                "UNKNOWN_DOMAIN",
                sp,
                format!("{} has no declared source domain", v.text),
            )
            .help("annotate the external output binding with its source clock"));
        }
        Ok(v)
    }
    fn anchors(&self, x: &Expr, out: &mut BTreeSet<Domain>, allow_reset: bool) -> Result<()> {
        use ExprKind::*;
        if let Some((_, idx)) = self.lookup(x) {
            return self.anchors(idx, out, allow_reset);
        }
        if let Some((n, idx, _, _)) = self.array_parts(x, "q") {
            let s = self.sym(&n, x.span)?;
            if let Some(d) = s.domain {
                out.insert(d);
            }
            self.anchors(&idx, out, allow_reset)?;
            return Ok(());
        }
        match &x.k {
            All => return Err(bad_selector(x.span)),
            Repeat(_, a) => self.anchors(a, out, allow_reset)?,
            Lit(_) => {}
            Id(_) | Member(_, _) => {
                let v = self.reference(x, allow_reset)?;
                if let Some(d) = v.domain {
                    if !allow_reset || v.kind != Kind::Reset {
                        out.insert(d);
                    }
                }
            }
            Method(src, m, _) if m == "group" => self.anchors(src, out, allow_reset)?,
            Method(_, m, _) if m == "sync" => {}
            Method(_, m, _) if m == "force" => return Err(bad_force(x.span)),
            Method(_, _, _) => {
                return Err(Diagnostic::new(
                    "TEMPORAL_CONTEXT",
                    x.span,
                    "temporal conditions are only valid as FSM case guards",
                ))
            }
            Group(a) | Unary(_, a) => self.anchors(a, out, allow_reset)?,
            Index(a, b) | Binary(_, a, b) => {
                self.anchors(a, out, allow_reset)?;
                self.anchors(b, out, allow_reset)?;
            }
            Slice(a, b, c) | Ternary(a, b, c) => {
                self.anchors(a, out, allow_reset)?;
                self.anchors(b, out, allow_reset)?;
                self.anchors(c, out, allow_reset)?;
            }
            Concat(a) | Call(_, a) => {
                for e in a {
                    self.anchors(e, out, allow_reset)?;
                }
            }
        }
        Ok(())
    }
    fn context(
        &self,
        x: &Expr,
        requested: Option<Domain>,
        allow_reset: bool,
    ) -> Result<Option<Domain>> {
        if requested.is_some() {
            return Ok(requested);
        }
        let mut ds = BTreeSet::new();
        self.anchors(x, &mut ds, allow_reset)?;
        if ds.len() > 1 {
            return Err(Diagnostic::new(
                "CDC",
                x.span,
                format!(
                    "expression has conflicting domains: {}",
                    ds.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
        Ok(ds.into_iter().next())
    }
    fn sliced(
        &mut self,
        x: &Expr,
        hi: &Expr,
        lo: &Expr,
        sp: Span,
        d: Option<Domain>,
        allow_reset: bool,
        ctx: Option<&CrossCtx>,
    ) -> Result<Value> {
        let direct = ctx.is_some() && matches!(&x.ungroup().k,ExprKind::Member(_,m) if m=="q");
        let v = self.expr(
            x,
            if direct { None } else { d.clone() },
            allow_reset,
            if direct { None } else { ctx },
        )?;
        let (h, l) = self.range_of(hi, lo, v.width)?;
        if v.width == 1 {
            return if direct {
                self.cross(v, d, ctx, sp)
            } else {
                Ok(v)
            };
        }
        // Verilog-2001 does not support (arithmetic expression)[n:m]. Materialize a typed wire.
        let name = v.text.as_bytes();
        let is_net = name
            .first()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || *ch == b'_')
            && name
                .iter()
                .all(|ch| ch.is_ascii_alphanumeric() || *ch == b'_' || *ch == b'$');
        let base = if is_net {
            v.text.clone()
        } else {
            self.materialize(&v, sp)?
        };
        let mut z = Value::data(
            if h == l {
                format!("{base}[{h}]")
            } else {
                format!("{base}[{h}:{l}]")
            },
            h - l + 1,
            v.domain.clone(),
        );
        let lanes = self.origins(&v);
        if lanes.iter().any(Option::is_some) {
            self.dist
                .lanes
                .insert(z.text.clone(), lanes[l..=h].to_vec());
        }
        z.source = v.source.map(|s| RegisterRead {
            lo: s.lo + l,
            hi: s.lo + h,
            ..s
        });
        z.constant = v.constant;
        if direct {
            self.cross(z, d, ctx, sp)
        } else {
            Ok(z)
        }
    }
    fn materialize(&mut self, v: &Value, sp: Span) -> Result<String> {
        let n = format!("__cv_expr_{}", self.temp);
        self.temp += 1;
        self.gen(&n, sp)?;
        self.dec.push(format!("wire {}{n};", bits(v.width)));
        self.assign.push(format!("assign {n} = {};", v.text));
        Ok(n)
    }
    fn expression_sync(
        &mut self,
        x: &Expr,
        src: &Expr,
        args: &[Expr],
        group: Option<&str>,
        d: Option<Domain>,
    ) -> Result<Value> {
        let to=d.ok_or_else(||Diagnostic::new("SYNC_CONTEXT",x.span,"cannot infer destination clock").help("declare wire ... @(posedge destination_clock) = ... or use inside a destination DFF"))?;
        if !matches!(&to, Domain::Clock(_, _)) {
            return Err(Diagnostic::new(
                "SYNC_CONTEXT",
                x.span,
                "sync requires real destination clock",
            ));
        }
        if args.len() > 1 {
            return Err(Diagnostic::new(
                "SYNC_ARG",
                x.span,
                "sync takes at most one stage count",
            ));
        }
        let n = if args.is_empty() {
            self.review.diagnostics.push(
                Diagnostic::new(
                    "W_SYNC_IMPLICIT",
                    x.span,
                    format!(
                        ".sync() selects stage {} from the effective -s minimum",
                        self.opts.sync_min
                    ),
                )
                .help(format!(
                    "write .sync({}) to keep this latency when changing -s",
                    self.opts.sync_min
                )),
            );
            self.opts.sync_min
        } else {
            self.num(&args[0])?
        };
        if !(1..=64).contains(&n) {
            return Err(Diagnostic::new(
                "SYNC_MIN",
                x.span,
                "sync stages must be 1..64",
            ));
        }
        if contains_sync(src) {
            return Err(Diagnostic::new(
                "SYNC_SOURCE",
                x.span,
                "chained sync is not permitted",
            ));
        }
        if !matches!(
            &src.ungroup().k,
            ExprKind::Id(_)
                | ExprKind::Member(_, _)
                | ExprKind::Index(_, _)
                | ExprKind::Slice(_, _, _)
        ) {
            return Err(Diagnostic::new(
                "SYNC_SOURCE",
                src.span,
                "sync source must be a readable WireRef",
            ));
        }
        let v = if matches!(&src.ungroup().k, ExprKind::Id(_) | ExprKind::Member(_, _)) {
            self.reference(src, true)?
        } else {
            self.expr(src, None, true, None)?
        };
        let from=v.domain.clone().ok_or_else(||Diagnostic::new("SYNC_SOURCE",src.span,"sync source has no declared clock/reset/pad domain").help("for an external-IP output, add its source clock annotation to the inline wire pin binding"))?;
        let cross = from != to;
        if cross && n < self.opts.sync_min {
            return Err(Diagnostic::new(
                "SYNC_MIN",
                x.span,
                format!("{n} stages below project minimum {}", self.opts.sync_min),
            ));
        }
        if cross && v.width != 1 {
            return Err(Diagnostic::new("CDC_BUS",x.span,"ordinary multi-bit CDC is not supported").help("use a CDC protocol; explicitly declare each separately synchronized Gray pointer lane or if_cdc data path"));
        }
        let label = group.unwrap_or("default");
        self.review.notes.push((x.span,format!("{}: {from} -> {to}, tap {n}, group {label}, {}. Sampling requires destination edges.",src.repr(),if args.is_empty(){"from -s"}else{"explicit"})));
        let lane = if cross {
            v.text.split_once('[').and_then(|(bus, tail)| {
                Some((
                    bus.to_owned(),
                    tail.strip_suffix(']')?.parse::<usize>().ok()?,
                ))
            })
        } else {
            None
        };
        let key = format!("{}|{}|{}|{}", v.text, to, v.width, group.unwrap_or(""));
        let nkey = format!("__cv_sync_{}", self.syncs.len());
        let prefix = if let Some(s) = self.syncs.get_mut(&key) {
            s.info.stages = s.info.stages.max(n);
            s.info.prefix.clone()
        } else {
            let prefix = nkey;
            let info = SyncInfo {
                module: self.m.name.clone(),
                source: src.repr(),
                source_net: v.text,
                source_domain: from,
                destination: to.clone(),
                prefix: prefix.clone(),
                group: group.map(str::to_owned),
                stages: n,
                width: v.width,
                cross,
            };
            self.syncs.insert(key, SyncChain { info, span: x.span });
            prefix
        };
        let name = format!("{prefix}_{n}");
        if let Some((bus, index)) = lane {
            self.review
                .taps
                .insert(name.clone(), (bus, index, n, label.to_owned(), x.span));
        }
        Ok(Value::data(name, v.width, Some(to)))
    }
    fn expr(
        &mut self,
        x: &Expr,
        d: Option<Domain>,
        allow_reset: bool,
        ctx: Option<&CrossCtx>,
    ) -> Result<Value> {
        self.sized(x, d, allow_reset, ctx, 0)
    }
    fn sized(
        &mut self,
        x: &Expr,
        d: Option<Domain>,
        allow_reset: bool,
        ctx: Option<&CrossCtx>,
        expected: usize,
    ) -> Result<Value> {
        use ExprKind::*;
        if let Some((table, idx)) = self.lookup(x) {
            let a = self.addr(idx, &table, d)?;
            self.operand(&a, idx.span);
            let mut v = Value::data(format!("{}({})", table.net, a.text), table.width, a.domain);
            v.constant = a.constant;
            return Ok(v);
        }
        if let Some((n, addr, h, l)) = self.array_parts(x, "q") {
            if matches!(addr.k, All) {
                return Err(bad_selector(addr.span));
            }
            let s = self.sym(&n, x.span)?;
            let (hi, lo) = self.range_of(&h, &l, s.width).map_err(|e| {
                Diagnostic::new("ARRAY_RANGE", e.span, e.message)
                    .related(self.array_decls[&n], "array declared here")
                    .help(format!(
                        "read a full word with {n}.q[address][{}:0]",
                        s.width - 1
                    ))
            })?;
            let use_d = d.clone().or(s.domain.clone());
            let a = self.addr(&addr, &s, use_d)?;
            let word = self.num(&addr).ok();
            let w = hi - lo + 1;
            let text = if let Some(i) = word {
                Self::bank(&n, i, hi, lo, s.width)
            } else {
                self.read_bank(&s, &a, hi, lo, addr.span)
            };
            let mut v = Value::data(text, w, s.domain.clone());
            v.source = Some(RegisterRead {
                name: n,
                lo,
                hi,
                word,
            });
            return self.cross(v, d, ctx, x.span);
        }
        match &x.k {
            All => Err(bad_selector(x.span)),
            Repeat(n, v) => {
                let count = self.num(n)?;
                let value = self.expr(v, d, allow_reset, ctx)?;
                let lanes = self.origins(&value);
                let result = replicated(count, value, x.span)?;
                self.dist.lanes.insert(
                    result.text.clone(),
                    lanes.iter().cycle().take(result.width).cloned().collect(),
                );
                Ok(result)
            }
            Lit(t) => {
                let (w, _, text) = consteval::literal(t, x.span)?;
                Ok(Value::literal(text, w))
            }
            Id(_) | Member(_, _) => {
                let mut v = self.reference(x, allow_reset)?;
                if allow_reset && v.kind == Kind::Reset {
                    v.domain = None;
                    return Ok(v);
                }
                if v.kind == Kind::Pad {
                    return Err(Diagnostic::new(
                        "PAD_READ",
                        x.span,
                        "inout read requires inline .i.sync(n)",
                    ));
                }
                if v.kind == Kind::Unknown {
                    return Err(Diagnostic::new(
                        "UNKNOWN_DOMAIN",
                        x.span,
                        format!("{} has no declared source domain", v.text),
                    )
                    .help("annotate the external output binding with its source clock"));
                }
                self.cross(v, d, ctx, x.span)
            }
            Group(a) => {
                let mut v = self.sized(a, d, allow_reset, ctx, expected)?;
                if let Some(lanes) = self.review.masked.get(&v.text).cloned() {
                    self.review.masked.insert(format!("({})", v.text), lanes);
                }
                v.text = format!("({})", v.text);
                Ok(v)
            }
            Method(src, m, args) if m == "group" => {
                let label = args
                    .first()
                    .and_then(Expr::id)
                    .ok_or_else(|| Diagnostic::new("GROUP_NAME", x.span, "missing group label"))?;
                if let Method(signal, op, stages) = &src.k {
                    if op == "sync" && stages.len() == 1 {
                        return self.expression_sync(x, signal, stages, Some(label), d);
                    }
                }
                Err(Diagnostic::new(
                    "GROUP_SOURCE",
                    x.span,
                    "group requires an explicit .sync(n)",
                ))
            }
            Method(src, m, args) if m == "sync" => self.expression_sync(x, src, args, None, d),
            Method(_, m, _) if m == "force" => Err(bad_force(x.span)),
            Method(_, m, _) => Err(Diagnostic::new(
                "TEMPORAL_CONTEXT",
                x.span,
                format!("{m} is not a data expression"),
            )),
            Call(n, args) if n == "pip" => self.pipeline(x, args, d, expected),
            Call(n, _) if n == "$clog2" => {
                let v = self.num(x)?;
                Ok(Value::literal(format!("32'd{v}"), 32))
            }
            Call(n, _) => Err(Diagnostic::new(
                "CALL",
                x.span,
                format!("unsupported function {n}"),
            )),
            Index(a, i) => self.sliced(a, i, i, x.span, d, allow_reset, ctx),
            Slice(a, h, l) => self.sliced(a, h, l, x.span, d, allow_reset, ctx),
            Unary(op, a) => {
                let v = self.sized(
                    a,
                    d,
                    allow_reset,
                    ctx,
                    if matches!(op.as_str(), "~" | "+" | "-") {
                        expected
                    } else {
                        0
                    },
                )?;
                let w = unary_width(op, v.width);
                if w == 1 && !v.constant {
                    self.check_fanin(op, v.width, x.span);
                }
                if op != "!" && op != "~" || op == "!" && v.width > 1 {
                    self.operand(&v, a.span);
                }
                Ok(Value {
                    constant: v.constant,
                    ..Value::data(format!("({op}{})", v.text), w, v.domain)
                })
            }
            Binary(op, a, b) => {
                let (wa, wb) = if intent::has_pipe(x) {
                    self.contexts(op, a, b, expected)
                } else {
                    (0, 0)
                };
                let left = self.sized(a, d.clone(), allow_reset, ctx, wa)?;
                let right = self.sized(b, d, allow_reset, ctx, wb)?;
                if matches!(op.as_str(), "==" | "!=") {
                    self.check_vector(&left, a.span, true)?;
                    self.check_vector(&right, b.span, true)?;
                }
                let ad = if allow_reset && left.kind == Kind::Reset {
                    None
                } else {
                    left.domain.clone()
                };
                let bd = if allow_reset && right.kind == Kind::Reset {
                    None
                } else {
                    right.domain.clone()
                };
                let dom = merge_domain(ad, bd, x.span)?;
                let w = bin_width(op, left.width, right.width);
                let text = format!("({} {op} {})", left.text, right.text);
                if op == "^" && (left.constant ^ right.constant) {
                    let vector = if left.constant { &right } else { &left };
                    self.review
                        .masked
                        .insert(text.clone(), self.origins(vector));
                }
                // Preserve four-state Verilog. A mapper can still erase a binary
                // identity gate, exposing the original sync-Q load to its users.
                let identity = |arg: &Expr| match op.as_str() {
                    "|" | "^" | "||" => {
                        self.num(arg).ok() == Some(0) || intent::complementary(arg, false)
                    }
                    "&" | "&&" => self.num(arg).ok() == Some(1) || intent::complementary(arg, true),
                    _ => false,
                };
                let transparent = if left.width == 1 && right.width == 1 {
                    if contains_sync(a) && identity(b) {
                        Some(&left)
                    } else if contains_sync(b) && identity(a) {
                        Some(&right)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(source) = transparent.filter(|v| self.origins(v)[0].is_some()) {
                    self.record_origin(&text, source);
                    self.review.diagnostics.push(Diagnostic::new("W_SYNC_TRANSPARENT",x.span,"a binary identity can hide a synchronizer and disappear during mapping. Complementary terms may propagate X in four-state simulation").help("consume .sync(n) directly where the value is used. Preserve real reset and data conditions"));
                } else {
                    self.operand(&left, a.span);
                    self.operand(&right, b.span);
                }
                if w == 1 {
                    self.check_fanin(
                        op,
                        usize::from(!left.constant) * left.width
                            + usize::from(!right.constant) * right.width,
                        x.span,
                    );
                }
                Ok(Value {
                    constant: left.constant && right.constant,
                    ..Value::data(text, w, dom)
                })
            }
            Concat(xs) => {
                let mut width = 0;
                let mut dom = None;
                let mut parts = vec![];
                let mut origins = vec![];
                let mut constant = true;
                for e in xs {
                    let v = self.expr(e, d.clone(), allow_reset, ctx)?;
                    origins.push(self.origins(&v));
                    width += v.width;
                    dom = merge_domain(dom, v.domain, e.span)?;
                    parts.push(v.text);
                    constant &= v.constant;
                }
                if width > 1024 {
                    return Err(Diagnostic::new(
                        "WIDTH",
                        x.span,
                        "concatenation exceeds 1024 bits",
                    ));
                }
                let text = format!("{{{}}}", parts.join(", "));
                self.dist
                    .lanes
                    .insert(text.clone(), origins.into_iter().rev().flatten().collect());
                let value = Value {
                    constant,
                    ..Value::data(text, width, dom)
                };
                self.check_vector(&value, x.span, false)?;
                Ok(value)
            }
            Ternary(c, t, f) => {
                let a = self.expr(c, d.clone(), allow_reset, None)?;
                if a.width != 1 {
                    return Err(Diagnostic::new(
                        "GUARD_WIDTH",
                        c.span,
                        "?: condition must be one bit",
                    ));
                }
                let w = if intent::has_pipe(x) {
                    expected.max(self.natural(x))
                } else {
                    0
                };
                let b = self.sized(t, d.clone(), allow_reset, ctx, w)?;
                let z = self.sized(f, d, allow_reset, ctx, w)?;
                self.operand(&b, x.span);
                let text = format!("({} ? {} : {})", a.text, b.text, z.text);
                if b.text != z.text {
                    if !a.constant {
                        let load = if b.width == z.width {
                            b.width.saturating_sub(self.common_bits(t, f))
                        } else {
                            b.width.max(z.width)
                        };
                        if load != 0 {
                            self.consume(&a.text, load, c.span);
                        }
                    }
                    self.operand(&z, x.span);
                }
                let dom = merge_domain(
                    merge_domain(a.domain.clone(), b.domain.clone(), x.span)?,
                    z.domain.clone(),
                    x.span,
                )?;
                Ok(Value {
                    constant: a.constant && b.constant && z.constant,
                    ..Value::data(text, b.width.max(z.width), dom)
                })
            }
        }
    }
    fn width_warning(&mut self, n: &str, from: usize, to: usize, sp: Span) {
        if from > to {
            self.review.diagnostics.push(Diagnostic::new(
                "W_TRUNCATE",
                sp,
                format!("{n}: {from}-bit expression assigned to {to} bits; high bits discarded"),
            ));
        }
    }
    fn mux_chain(&mut self, d: &Decl) {
        fn longest(e: &Expr, paths: &BTreeMap<String, Vec<String>>) -> Vec<String> {
            if let Some(n) = e.id() {
                return paths.get(n).cloned().unwrap_or_default();
            }
            if matches!(&e.k,ExprKind::Method(_,m,_) if m=="sync")
                || matches!(&e.k,ExprKind::Call(n,_) if n=="pip")
            {
                return vec![];
            }
            let mut path = e
                .children()
                .into_iter()
                .map(|x| longest(x, paths))
                .max_by_key(Vec::len)
                .unwrap_or_default();
            if matches!(e.k, ExprKind::Ternary(..)) {
                path.push(String::new())
            }
            path
        }
        if d.kind != DeclKind::Wire {
            return;
        }
        if let Some(rhs) = &d.rhs {
            let mut path = longest(rhs, &self.mux_paths);
            if path.last().is_some_and(String::is_empty) {
                *path.last_mut().unwrap() = d.name.clone();
            }
            if !path.is_empty() {
                self.mux_paths.insert(d.name.clone(), path);
            }
        }
    }
    fn decl(&mut self, d: &Decl) -> Result<()> {
        self.mux_chain(d);
        self.logic_depth(d);
        let width = self.width(&d.width)?;
        if matches!(d.kind, DeclKind::Parameter | DeclKind::Localparam) {
            if d.event.is_some() {
                return Err(Diagnostic::new(
                    "CONST",
                    d.span,
                    "constant cannot declare clock",
                ));
            }
            let rhs = d
                .rhs
                .as_ref()
                .ok_or_else(|| Diagnostic::new("CONST", d.span, "constant requires expression"))?;
            if let Some(size) = &d.array {
                return self.table(d, size, rhs, width);
            }
            let w = if d.width.is_none() { 32 } else { width };
            let value = if let ExprKind::Unary(op, arg) = &rhs.ungroup().k {
                if op == "-" && d.width.is_some() && w <= 128 {
                    consteval::evaluate(arg, &self.consts)?.wrapping_neg()
                        & (u128::MAX >> (128 - w))
                } else {
                    consteval::evaluate(rhs, &self.consts)?
                }
            } else {
                consteval::evaluate(rhs, &self.consts)?
            };
            if w < 128 && value >= (1u128 << w) {
                return Err(Diagnostic::new(
                    "CONST_WIDTH",
                    d.span,
                    "constant does not fit declared width",
                ));
            }
            self.add(
                &d.name,
                Symbol {
                    kind: Kind::Constant,
                    width: w,
                    domain: None,
                    net: d.name.clone(),
                    depth: 0,
                    event: None,
                },
                d.span,
            )?;
            self.consts.insert(d.name.clone(), (value, w));
            // Parameters are elaborated/frozen; no unsafe Verilog override of checked widths.
            self.dec
                .push(format!("localparam {}{} = {w}'d{value};", bits(w), d.name));
            return Ok(());
        }
        if d.kind == DeclKind::Reg {
            let ev = self.event(d.event.as_ref().ok_or_else(|| {
                Diagnostic::new("CLOCK", d.span, "register needs explicit clock event")
            })?)?;
            let depth = if let Some(n) = &d.array {
                let count = self.num(n).map_err(|_| {
                    Diagnostic::new(
                        "ARRAY_DEPTH",
                        n.span,
                        "word count must be a known unsigned constant",
                    )
                    .help("write {32} or use a previously declared localparam")
                })?;
                if !(2..=1024).contains(&count) || !count.is_power_of_two() {
                    return Err(Diagnostic::new(
                        "ARRAY_DEPTH",
                        n.span,
                        format!("invalid word count {count}"),
                    )
                    .help("use a power of two between 2 and 1024")
                    .help("use {32} for indices 0 through 31"));
                }
                if ev.reset.is_some() {
                    return Err(Diagnostic::new(
                        "ARRAY_RESET",
                        d.span,
                        "asynchronous reset of an array is unsupported",
                    )
                    .help("use synchronous .d[:][hi:lo] clearing")
                    .help("reset a validity register instead"));
                }
                self.array_decls.insert(d.name.clone(), d.span);
                count
            } else {
                0
            };
            self.add(
                &d.name,
                Symbol {
                    kind: Kind::Reg,
                    width,
                    domain: Some(ev.domain.clone()),
                    net: d.name.clone(),
                    depth,
                    event: Some(ev),
                },
                d.span,
            )?;
            if depth == 0 {
                self.dec.push(format!("reg {}{};", bits(width), d.name))
            } else {
                for i in 0..depth {
                    let n = format!("{}_q_word_{i}", d.name);
                    self.gen(&n, d.span)?;
                    self.dec.push(format!("reg {}{n};", bits(width)));
                }
            }
            return Ok(());
        }
        let rhs = d.rhs.as_ref().ok_or_else(|| {
            Diagnostic::new(
                "WIRE_DEFINITION",
                d.span,
                "wire must be defined at declaration",
            )
        })?;
        if self.pure_sync(rhs) {
            return Err(Diagnostic::new(
                "SYNC_ALIAS",
                rhs.span,
                "a pure synchronization chain must be visible at its consuming expression",
            ).help("use .sync(n) at the consumer; braces or one repetition do not add logic")
            .help("for real packing, declare the full width, e.g. wire [8:0] mask @(posedge clk) = {8'b0, en.sync(3)};"));
        }
        let reset = d.kind == DeclKind::WireReset;
        if reset && d.width.is_some() {
            return Err(Diagnostic::new("RESET_WIDTH", d.span, "wirerst is one bit"));
        }
        let domain = if let Some(e) = &d.event {
            Some(self.plain_event(e)?)
        } else {
            self.context(rhs, None, reset)?
        };
        let v = self.sized(rhs, domain.clone(), reset, None, width)?;
        if reset && v.width != 1 {
            return Err(Diagnostic::new(
                "RESET_WIDTH",
                rhs.span,
                "reset expression must be one bit",
            ));
        }
        if !reset && v.kind == Kind::Pad {
            return Err(Diagnostic::new(
                "CDC",
                rhs.span,
                "pad requires inline .i.sync(n)",
            ));
        }
        if !reset && v.width > width {
            self.width_warning(&d.name, v.width, width, rhs.span)
        }
        self.alias(&d.name, width, &v, rhs.span);
        if let Some(lanes) = self
            .review
            .masked
            .get(&v.text)
            .cloned()
            .filter(|l| l.len() == width)
        {
            self.review.masked.insert(d.name.clone(), lanes);
        }
        let dom = if reset {
            Some(Domain::Async(d.name.clone()))
        } else {
            v.domain.or(domain)
        };
        let s = Symbol {
            kind: if reset {
                Kind::Reset
            } else if v.constant && dom.is_none() {
                Kind::Neutral
            } else {
                Kind::Wire
            },
            width,
            domain: dom,
            net: d.name.clone(),
            depth: 0,
            event: None,
        };
        self.add(&d.name, s, d.span)?;
        self.dec.push(format!("wire {}{};", bits(width), d.name));
        self.assign.push(format!("assign {} = {};", d.name, v.text));
        Ok(())
    }
    fn target(&self, x: &Expr) -> Result<Target> {
        use ExprKind::*;
        if let Some((n, a, h, l)) = self.array_parts(x, "d") {
            let s = self.sym(&n, x.span)?;
            let (hi, lo) = self.range_of(&h, &l, s.width).map_err(|e| {
                e.related(self.array_decls[&n], "array declared here")
                    .help(format!("use [{0}:0] for a full word", s.width - 1))
            })?;
            return Ok(Target {
                name: n,
                lo,
                hi,
                addr: Some(a),
            });
        }
        let (base, slice) = match &x.k {
            Slice(q, h, l) => (q.as_ref(), Some((h.as_ref(), l.as_ref()))),
            Index(q, i) => (q.as_ref(), Some((i.as_ref(), i.as_ref()))),
            _ => (x, None),
        };
        if let Member(b, m) = &base.k {
            if m == "d" {
                let n = b.id().ok_or_else(|| {
                    Diagnostic::new("LHS", x.span, "expected a register .d target")
                })?;
                let s = self.sym(n, x.span)?;
                if s.kind != Kind::Reg {
                    return Err(Diagnostic::new(
                        "D_TARGET",
                        x.span,
                        "only DFF .d can be assigned",
                    ));
                }
                if s.depth > 0 {
                    return Err(Diagnostic::new(
                        "ARRAY_COMPLETE",
                        x.span,
                        "array.d[word][hi:lo] required",
                    )
                    .related(self.array_decls[&s.net], "array declared here")
                    .help(format!("use {}.d[address][{}:0]", s.net, s.width - 1))
                    .help("use [:] instead of an address to clear every word"));
                }
                let (hi, lo) = if let Some((h, l)) = slice {
                    self.range_of(h, l, s.width)?
                } else {
                    (s.width - 1, 0)
                };
                return Ok(Target {
                    name: n.into(),
                    hi,
                    lo,
                    addr: None,
                });
            }
        }
        Err(Diagnostic::new("LHS",x.span,"only register.d, explicit array/bit slice or dedicated latch/pad operation can be written"))
    }
    fn state_target(&self) -> String {
        format!("@state:{}", self.state_scope.as_deref().unwrap_or(""))
    }
    fn targets(&self, s: &Stmt) -> Result<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        match &s.k {
            StmtKind::Assign(l, _) => {
                out.insert(self.target(l)?.name);
            }
            StmtKind::If { yes, no, .. } => {
                for t in yes.iter().chain(no) {
                    out.extend(self.targets(t)?);
                }
            }
            StmtKind::Arrow { actions, .. } => {
                if self.state_scope.is_none() {
                    return Err(Diagnostic::new(
                        "FSM_SCOPE",
                        s.span,
                        "transition outside FSM",
                    ));
                }
                out.insert(self.state_target());
                for t in actions {
                    out.extend(self.targets(t)?);
                }
            }
        }
        Ok(out)
    }
    // Union the possible writes of exclusive arms. Only sequential siblings
    // can collide. Unknown addresses conservatively reserve the entire array.
    fn writes(&self, ss: &[Stmt], name: &str) -> Result<Vec<(Option<usize>, usize, usize, Span)>> {
        let mut prior: Vec<(Option<usize>, usize, usize, Span)> = Vec::new();
        for stmt in ss {
            let next = match &stmt.k {
                StmtKind::Assign(lhs, _) => {
                    let t = self.target(lhs)?;
                    if t.name != name {
                        continue;
                    }
                    let word = t.addr.as_ref().and_then(|a| self.num(a).ok());
                    let dynamic = t.addr.is_some() && word.is_none();
                    vec![(
                        word,
                        if dynamic { 0 } else { t.lo },
                        if dynamic { usize::MAX } else { t.hi },
                        lhs.span,
                    )]
                }
                StmtKind::If { yes, no, .. } => {
                    let mut both = self.writes(yes, name)?;
                    both.extend(self.writes(no, name)?);
                    both
                }
                StmtKind::Arrow { actions, .. } => {
                    let mut arm = self.writes(actions, name)?;
                    if self.state_target() == name {
                        if !arm.is_empty() {
                            return Err(Diagnostic::new(
                                "MULTIDRIVER",
                                stmt.span,
                                "nested transitions write the same state",
                            ));
                        }
                        arm.push((None, 0, 0, stmt.span));
                    }
                    arm
                }
            };
            for &(word, lo, hi, span) in &next {
                for &(other, a, b, first) in &prior {
                    if (word.is_none() || other.is_none() || word == other) && lo <= b && a <= hi {
                        if name.starts_with("@state:") {
                            return Err(Diagnostic::new(
                                "MULTIDRIVER",
                                span,
                                "two transitions may update the same FSM state on one edge",
                            )
                            .related(first, "first possible transition here")
                            .help("use if / else if to make the transition priority explicit")
                            .help(
                                "combine the guards when both transitions enter the same state",
                            ));
                        }
                        return Err(Diagnostic::new(
                            "MULTIDRIVER",
                            span,
                            format!("overlapping writes to {name} on one executable path (bits {}..{}). The compiler cannot prove the two writes are disjoint.{}",
                                lo.max(a),hi.min(b).min(self.syms[name].width-1),if self.syms[name].depth>0 {" A dynamic index may select the same word. Source order does not define priority."}else{""}),
                        )
                        .related(first, "first possible write here")
                        .help(if self.syms[name].depth>0 {"for two ports, decode EACH word: if (we_b && b == k) ... else if (we_a && a == k) ... with constant k"}else{"put mutually exclusive writes in if / else branches"})
                        .help(if self.syms[name].depth>0 {"a global if / else drops one of two simultaneous writes to different addresses; use it only for a single write port"}else{"use disjoint constant indices or non-overlapping slices"})
                        .help("keep broadcast and dynamic writes on separate paths"));
                    }
                }
            }
            prior.extend(next);
        }
        Ok(prior)
    }
    fn guard_key(x: &Expr) -> String {
        let x = x.ungroup();
        if let ExprKind::Method(base, m, a) = &x.k {
            if m == "pulse"
                && a.len() == 1
                && consteval::evaluate(&a[0], &BTreeMap::new()).ok() == Some(1)
            {
                return Self::guard_key(base);
            }
            if matches!(m.as_str(), "pulse" | "cnt" | "cnt_rst") {
                return format!(
                    "{}.{m}({})",
                    Self::guard_key(base),
                    a.iter()
                        .map(|arg| consteval::evaluate(arg, &BTreeMap::new())
                            .map(|v| v.to_string())
                            .unwrap_or_else(|_| arg.repr()))
                        .collect::<Vec<_>>()
                        .join(",")
                );
            }
        }
        x.repr().replace(' ', "")
    }
    fn duplicate_guards(&self, s: &Stmt) -> Result<()> {
        if let StmtKind::If { .. } = &s.k {
            let mut seen = HashSet::new();
            let mut cur = s;
            loop {
                if let StmtKind::If { cond, yes, no, .. } = &cur.k {
                    if !seen.insert(Self::guard_key(cond)) {
                        return Err(Diagnostic::new(
                            "UNREACHABLE_CONDITION",
                            cond.span,
                            "duplicate condition in if/else-if chain",
                        ));
                    }
                    for t in yes {
                        self.duplicate_guards(t)?
                    }
                    if no.len() == 1 && matches!(&no[0].k, StmtKind::If { .. }) {
                        cur = &no[0];
                        continue;
                    }
                    for t in no {
                        self.duplicate_guards(t)?
                    }
                }
                break;
            }
        } else if let StmtKind::Arrow { actions, .. } = &s.k {
            for t in actions {
                self.duplicate_guards(t)?
            }
        }
        Ok(())
    }
    fn owner(&mut self, n: &str, sp: Span) -> Result<()> {
        if let Some(first) = self
            .owners
            .insert(n.into(), sp)
            .or_else(|| self.word_owners.get(n)?.values().next().copied())
        {
            Err(Diagnostic::new(
                "MULTIDRIVER",
                sp,
                format!("{n} has more than one driver/conditional root"),
            ).related(first,"first update block owns this register")
            .help("collect all writes under one conditional root, including reset")
            .help("for independent ports decode each constant word inside that root")
            .help("define same-word arbitration explicitly; a global else may lose a concurrent write"))
        } else {
            Ok(())
        }
    }
    fn temporal_guard(&mut self, x: &Expr, d: &Domain) -> Result<Option<String>> {
        let mut base = x;
        let mut pulse = 1;
        if let ExprKind::Method(s, m, a) = &x.k {
            if m == "pulse" {
                if a.len() != 1 {
                    return Err(Diagnostic::new(
                        "PULSE_ARG",
                        x.span,
                        "pulse requires one width",
                    ));
                }
                pulse = self.num(&a[0])?;
                base = s;
            }
        }
        let (src, mode, count) = match &base.k {
            ExprKind::Member(s, m) if m == "rise" || m == "fall" => (s.as_ref(), m.clone(), 1),
            ExprKind::Method(s, m, a) if m == "cnt" || m == "cnt_rst" => {
                if a.len() != 1 {
                    return Err(Diagnostic::new(
                        "EVENT_ARG",
                        x.span,
                        "counter requires one count",
                    ));
                }
                (s.as_ref(), m.clone(), self.num(&a[0])?)
            }
            _ => {
                if pulse != 1 || matches!(&x.k,ExprKind::Method(_,m,_) if m=="pulse") {
                    return Err(Diagnostic::new(
                        "PULSE_SOURCE",
                        x.span,
                        "pulse follows rise/fall/cnt/cnt_rst",
                    ));
                }
                return Ok(None);
            }
        };
        let fsm = self.state_scope.clone().ok_or_else(|| {
            Diagnostic::new(
                "EVENT_SCOPE",
                x.span,
                "event operators only inside an FSM state guard",
            )
        })?;
        let state = self.state_case.clone().ok_or_else(|| {
            Diagnostic::new(
                "EVENT_SCOPE",
                x.span,
                "event operators only inside an FSM case",
            )
        })?;
        if state == "default" {
            return Err(Diagnostic::new(
                "EVENT_SCOPE",
                x.span,
                "event requires named FSM state",
            ));
        }
        let reset = self.scope_reset.clone().ok_or_else(|| {
            Diagnostic::new(
                "EVENT_RESET",
                x.span,
                "event logic requires explicit statrst",
            )
        })?;
        if !(1..=65536).contains(&count) {
            return Err(Diagnostic::new(
                "EVENT_ARG",
                x.span,
                "event count must be 1..65536",
            ));
        }
        if !(1..=65536).contains(&pulse) {
            return Err(Diagnostic::new(
                "PULSE_ARG",
                x.span,
                "pulse width must be 1..65536",
            ));
        }
        let v = self.expr(src, Some(d.clone()), false, None)?;
        if v.width != 1 {
            return Err(Diagnostic::new(
                "EVENT_WIDTH",
                src.span,
                "event source must be one bit",
            ));
        }
        let key = format!("{fsm}|{}|{d}|{mode}|{count}|{pulse}", v.text);
        if let Some(ev) = self.events.get_mut(&key) {
            if ev.states.insert(state.clone()) {
                self.review.diagnostics.push(Diagnostic::new(
                    "W_SHARED_EVENT",
                    x.span,
                    format!("{} used in multiple states of {fsm}", ev.name),
                ));
            }
            return Ok(Some(ev.name.clone()));
        }
        let n = format!("__cv_event_{}", self.events.len());
        let mut states = BTreeSet::new();
        states.insert(state);
        let event_stem = format!(
            "{}_{}{}_pulse_{pulse}",
            stem(&src.repr()),
            mode,
            if mode.starts_with("cnt") {
                format!("_{count}")
            } else {
                String::new()
            }
        );
        self.events.insert(
            key,
            EventGen {
                name: n.clone(),
                stem: event_stem,
                fsm,
                source: v,
                domain: d.clone(),
                mode,
                count,
                pulse,
                reset,
                states,
                span: x.span,
            },
        );
        Ok(Some(n))
    }
    fn guard(&mut self, x: &Expr, d: &Domain) -> Result<String> {
        self.rhs_depth(x, "condition");
        if let Some(v) = self.temporal_guard(x, d)? {
            return Ok(v);
        }
        let v = self.expr(x, Some(d.clone()), false, None)?;
        if v.width != 1 {
            return Err(Diagnostic::new(
                "GUARD_WIDTH",
                x.span,
                "if/else condition must be 1 bit",
            ));
        }
        Ok(v.text)
    }
    fn assign_target(
        &mut self,
        target: &Target,
        r: &Expr,
        d: &Domain,
        branch: Option<CdcBranch>,
        guards: &[String],
    ) -> Result<Vec<String>> {
        if self.pure_sync(r) {
            return Err(Diagnostic::new(
                "SYNC_ALIAS",
                r.span,
                "pure sync followed by a DFF hides another timing stage",
            )
            .help("use the final synchronizer stage directly in the consuming expression"));
        }
        let s = self.sym(&target.name, r.span)?;
        if let Some(Expr {
            k: ExprKind::All, ..
        }) = target.addr.as_ref()
        {
            if branch.is_some() || target.lo != 0 || target.hi + 1 != s.width {
                return Err(Diagnostic::new(
                    "ARRAY_BROADCAST",
                    r.span,
                    "broadcast requires a full word outside if_cdc and else_cdc",
                )
                .help(format!(
                    "use {}.d[:][{}:0] under a synchronous condition",
                    target.name,
                    s.width - 1
                )));
            }
            let v = self.expr(r, Some(d.clone()), false, None)?;
            if !v.constant || v.width != s.width {
                return Err(Diagnostic::new(
                    "ARRAY_BROADCAST",
                    r.span,
                    "broadcast requires an exact-width constant",
                )
                .related(self.array_decls[&s.net], "array declared here")
                .help(format!("use {}'d0 to clear every word", s.width))
                .help("use a single address for dynamic data"));
            }
            if s.depth * s.width >= 256 {
                self.review.diagnostics.push(Diagnostic::new(
                    "W_ARRAY_FANOUT",
                    r.span,
                    format!(
                        "{} broadcasts to {} bits; check fanout and memory inference",
                        target.name,
                        s.depth * s.width
                    ),
                ));
            }
            return Ok((0..s.depth)
                .map(|i| {
                    format!(
                        "{} <= {};",
                        Self::bank(&target.name, i, s.width - 1, 0, s.width),
                        v.text
                    )
                })
                .collect());
        }
        let idx = target
            .addr
            .as_ref()
            .map(|a| self.addr(a, &s, Some(d.clone())))
            .transpose()?;
        let word = target.addr.as_ref().and_then(|a| self.num(a).ok());
        let crossing = branch.map(|branch| CrossCtx {
            branch,
            dest: target.name.clone(),
            nets: Self::register_bits(&s, &target.name, target.lo, target.hi, word),
            guards: guards.to_vec(),
        });
        self.rhs_depth(r, &target.name);
        let w = target.hi - target.lo + 1;
        if !guards.is_empty() && intent::has_pipe(r) {
            self.review.diagnostics.push(
                Diagnostic::new(
                    "W_PIP_ENABLE",
                    r.span,
                    format!(
                        "{} is guarded by {} but pip stages advance on every {} edge",
                        target.name,
                        guards.join(" && "),
                        d
                    ),
                )
                .help("align valid with the pipeline and check stalls and reset release"),
            );
        }
        let v = self.sized(r, Some(d.clone()), false, crossing.as_ref(), w)?;
        if (branch.is_some() || idx.is_some()) && v.width != w {
            if branch.is_none() && idx.is_some() {
                return Err(Diagnostic::new(
                    "WIDTH",
                    r.span,
                    format!("{} word write expects {w} bits, got {}", s.net, v.width),
                )
                .related(self.array_decls[&s.net], "array declared here")
                .help("use a sized literal, explicit slice or concatenation"));
            }
            let code = if branch.is_some() {
                "CDC_WIDTH"
            } else {
                "WIDTH"
            };
            return Err(Diagnostic::new(
                code,
                r.span,
                format!(
                    "explicit width match required: expected {w}, got {}",
                    v.width
                ),
            ));
        }
        self.operand(&v, r.span);
        self.width_warning(&target.name, v.width, w, r.span);
        if let Some(idx) = idx {
            if let Some(i) = word {
                return Ok(vec![format!(
                    "{} <= {};",
                    Self::bank(&target.name, i, target.hi, target.lo, s.width),
                    v.text
                )]);
            }
            for source in self.origins(&idx).into_iter().flatten() {
                self.consume(&source, s.depth, r.span);
            }
            for source in self.origins(&v).into_iter().flatten() {
                self.consume(&source, s.depth - 1, r.span);
            }
            return Ok((0..s.depth)
                .map(|i| {
                    format!(
                        "if ({} == {}'d{i}) {} <= {};",
                        idx.text,
                        idx.width,
                        Self::bank(&target.name, i, target.hi, target.lo, s.width),
                        v.text
                    )
                })
                .collect());
        }
        let dst = if target.lo == 0 && target.hi + 1 == s.width {
            target.name.clone()
        } else {
            format!("{}[{}:{}]", target.name, target.hi, target.lo)
        };
        Ok(vec![format!("{dst} <= {};", v.text)])
    }
    fn body(
        &mut self,
        ss: &[Stmt],
        targets: &BTreeSet<String>,
        d: &Domain,
        arm: Option<(CdcBranch, Span)>,
        guards: Vec<String>,
    ) -> Result<Vec<String>> {
        let branch = arm.map(|(mark, _)| mark);
        if let Some((mark, id)) = arm {
            self.review.branches.entry(id.start).or_insert_with(|| {
                let message = format!(
                    "{} under {} has no direct cross-domain data read",
                    mark.keyword(),
                    guards.join(" && ")
                );
                (Diagnostic::new("W_CDC_UNUSED", id, message), false)
            });
        }
        let mut out = vec![];
        for s in ss {
            if self.targets(s)?.is_disjoint(targets) {
                continue;
            }
            match &s.k {
                StmtKind::Assign(l, r) => {
                    let t = self.target(l)?;
                    let before = self.review.crossed;
                    out.extend(self.assign_target(&t, r, d, branch, &guards)?);
                    if let Some((_, id)) = arm {
                        if self.review.crossed > before {
                            if let Some((_, used)) = self.review.branches.get_mut(&id.start) {
                                *used = true;
                            }
                            self.review.notes.push((
                                l.span,
                                format!(
                                    "{} receives {} under {}",
                                    t.name,
                                    r.repr(),
                                    guards.join(" && ")
                                ),
                            ));
                        }
                    }
                }
                StmtKind::If {
                    cond,
                    yes,
                    no,
                    yes_cdc,
                    no_cdc,
                } => {
                    let g = self.guard(cond, d)?;
                    let mut yg = guards.clone();
                    yg.push(g.clone());
                    if (*yes_cdc || *no_cdc) && self.num(cond).is_ok() {
                        self.review.diagnostics.push(Diagnostic::new("W_CDC_CONSTANT",cond.span,format!("constant CDC condition {}. Enclosing guards: {}",cond.repr(),if guards.is_empty(){"none".to_owned()}else{guards.join(" && ")})).help("mark the actual acceptance branch when its other assignments allow it"));
                    }
                    let mut ng = guards.clone();
                    ng.push(format!("!({g})"));
                    // Keep the complete path for timing review, but each arm
                    // gets permission only from its own keyword.
                    let yy = self.body(
                        yes,
                        targets,
                        d,
                        yes_cdc.then_some((CdcBranch::If, cond.span)),
                        yg,
                    )?;
                    let nn = self.body(
                        no,
                        targets,
                        d,
                        no_cdc.then_some((
                            CdcBranch::Else,
                            no.first().map_or(s.span, |item| item.span),
                        )),
                        ng,
                    )?;
                    if !yy.is_empty() || !nn.is_empty() {
                        self.count_guard(s, targets, &g, cond.span)?;
                        out.push(format!("if ({g}) begin"));
                        out.extend(indent(yy));
                        out.push("end".into());
                        if !nn.is_empty() {
                            if let Some(last) = out.last_mut() {
                                last.push_str(" else begin")
                            }
                            out.extend(indent(nn));
                            out.push("end".into());
                        }
                    }
                }
                StmtKind::Arrow {
                    target: state,
                    actions,
                } => {
                    let scope = self
                        .state_scope
                        .clone()
                        .ok_or_else(|| Diagnostic::new("FSM_SCOPE", s.span, "arrow outside FSM"))?;
                    let f = self
                        .fsms
                        .get(&scope)
                        .ok_or_else(|| Diagnostic::new("FSM_DECL", s.span, "unknown FSM"))?;
                    if !f.states.contains_key(state) {
                        return Err(Diagnostic::new(
                            "STATE_TARGET",
                            s.span,
                            format!("{state} not a state of {scope}"),
                        ));
                    }
                    if targets.contains(&self.state_target()) {
                        out.push(format!("{scope}_cur <= {};", state_label(&scope, state)))
                    }
                    out.extend(self.body(actions, targets, d, arm, guards.clone())?);
                }
            }
        }
        Ok(out)
    }
    fn record_direct(&mut self, c: &Expr, ev: &RegEvent, destination: &str) -> Result<String> {
        let (src, low) = force_parts(c).ok_or_else(|| bad_force(c.span))?;
        let signal = self.reset(src.id().ok_or_else(|| bad_force(src.span))?, src.span)?;
        let asynchronous = ev.reset.is_some();
        if let Some((p, pin)) = &ev.reset {
            if pin != &signal {
                return Err(Diagnostic::new(
                    "RESET_MATCH",
                    c.span,
                    format!("expected direct reset from {pin}"),
                ));
            }
            if low != (*p == Edge::Neg) {
                return Err(Diagnostic::new(
                    "RESET_POLARITY",
                    c.span,
                    "reset polarity differs from the declared event",
                )
                .help(if low {
                    "use negedge for active-low reset"
                } else {
                    "use posedge for active-high reset"
                }));
            }
        }
        // Group diagnostics only. Each destination keeps its own timing review.
        self.dist
            .reset_groups
            .entry((
                signal.clone(),
                ev.domain.to_string(),
                low,
                asynchronous,
                c.span.start,
            ))
            .or_default()
            .insert(destination.to_owned());
        self.review.notes.push((
            c.span,
            format!(
                "{signal}.force -> {destination} at {}, active {}, {}",
                ev.domain,
                if low { "low" } else { "high" },
                if asynchronous {
                    "asynchronous assertion, check recovery/removal"
                } else {
                    "requires a clock edge"
                }
            ),
        ));
        self.direct.push(DirectReset {
            module: self.m.name.clone(),
            source: signal.clone(),
            destination: destination.into(),
            domain: ev.domain.clone(),
            active_low: low,
            asynchronous,
        });
        Ok(if low { format!("!{signal}") } else { signal })
    }
    fn reset_condition(&mut self, c: &Expr, ev: &RegEvent) -> Result<String> {
        let (polarity, signal) = ev.reset.as_ref().ok_or_else(|| {
            Diagnostic::new("RESET_MATCH", c.span, "missing async reset declaration")
        })?;
        let x = if *polarity == Edge::Neg {
            if let ExprKind::Unary(op, v) = &c.ungroup().k {
                if op == "!" {
                    v.ungroup()
                } else {
                    return Err(Diagnostic::new(
                        "RESET_POLARITY",
                        c.span,
                        "active-low reset needs !rst.sync(n)",
                    ));
                }
            } else {
                return Err(Diagnostic::new(
                    "RESET_POLARITY",
                    c.span,
                    "active-low reset needs !rst.sync(n)",
                ));
            }
        } else {
            c.ungroup()
        };
        if let ExprKind::Method(src, m, _) = &sync_base(x).k {
            if m == "sync"
                && src
                    .id()
                    .map(|n| self.reset(n, src.span))
                    .transpose()?
                    .as_ref()
                    == Some(signal)
            {
                return Ok(self.expr(x, Some(ev.domain.clone()), false, None)?.text);
            }
        }
        Err(Diagnostic::new("RESET_MATCH",c.span,"async event must use the same declared reset and polarity, with .sync(n)").help("remove unused async reset from @() to use synchronous DFF, or correct the reset branch"))
    }
    fn reset_assignment(&self, body: &[Stmt], target: &str) -> Result<()> {
        let mut found = 0;
        for s in body {
            match &s.k {
                StmtKind::Assign(l, r) if self.target(l)?.name == target => {
                    let t = self.target(l)?;
                    let sym = self.sym(&t.name, l.span)?;
                    if t.addr.is_some() || t.lo != 0 || t.hi + 1 != sym.width {
                        return Err(Diagnostic::new(
                            "RESET_VALUE",
                            l.span,
                            "async reset must define the entire DFF",
                        ));
                    }
                    consteval::evaluate(r, &self.consts)?;
                    found += 1;
                }
                StmtKind::If { .. } if self.targets(s)?.contains(target) => {
                    return Err(Diagnostic::new(
                        "RESET_VALUE",
                        s.span,
                        "async reset assignment must be unconditional constant",
                    ))
                }
                StmtKind::Arrow { actions, .. } => {
                    self.reset_assignment(actions, target)?;
                    found += 1;
                }
                _ => {}
            }
        }
        if found != 1 {
            Err(Diagnostic::new(
                "ASYNC_RESET_UNUSED",
                Span::default(),
                format!(
                    "{target} declares async reset but does not have one complete reset assignment"
                ),
            )
            .help("remove async reset from @() or add explicit reset value"))
        } else {
            Ok(())
        }
    }
    fn group(&mut self, s: &Stmt) -> Result<()> {
        self.duplicate_guards(s)?;
        let targets = self.targets(s)?;
        for n in targets {
            if n.starts_with("@state:") {
                return Err(Diagnostic::new(
                    "FSM_SCOPE",
                    s.span,
                    "FSM arrow outside case/default/statrst",
                ));
            }
            let sym = self.sym(&n, s.span)?;
            if sym.depth > 0 {
                self.claim_words(&n, s)?;
            } else {
                self.owner(&n, s.span)?;
                self.writes(std::slice::from_ref(s), &n)?;
            }
            let ev = sym
                .event
                .ok_or_else(|| Diagnostic::new("D_TARGET", s.span, "target is not a DFF"))?;
            if let Some(scope) = &self.state_scope {
                let f = &self.fsms[scope];
                if f.ev.domain != ev.domain {
                    return Err(Diagnostic::new(
                        "FSM_CLOCK",
                        s.span,
                        format!("{n} must share FSM clock domain"),
                    ));
                }
            }
            if let StmtKind::If { cond, .. } = &s.k {
                self.review_reset(cond, &ev, &n);
            }
            let mut sensitivity = clock_sensitivity(&ev.domain)?;
            let direct = match &s.k {
                StmtKind::If {
                    cond,
                    yes,
                    no,
                    yes_cdc: false,
                    no_cdc,
                } if force_parts(cond).is_some() => Some((cond, yes, no, no_cdc)),
                _ => None,
            };
            let lines = if let Some((cond, yes, no, no_cdc)) = direct {
                if yes.iter().any(|a| !matches!(a.k, StmtKind::Assign(..))) {
                    return Err(Diagnostic::new(
                        "RESET_VALUE",
                        cond.span,
                        "direct reset needs unconditional reset assignments",
                    )
                    .help("move enabled writes into the else branch"));
                }
                if !yes.iter().any(|a|matches!(&a.k,StmtKind::Assign(l,_) if self.target(l).is_ok_and(|t|t.name==n))){
                    return Err(Diagnostic::new("RESET_VALUE",cond.span,format!("direct reset needs an unconditional assignment to {n}")))
                }
                let g = self.record_direct(cond, &ev, &n)?;
                self.consume(&g, sym.width * sym.depth.max(1), cond.span);
                for a in yes {
                    if let StmtKind::Assign(l, r) = &a.k {
                        if self.target(l)?.name == n
                            && !self.expr(r, Some(ev.domain.clone()), false, None)?.constant
                        {
                            return Err(Diagnostic::new(
                                "RESET_VALUE",
                                r.span,
                                "direct reset requires a constant reset value",
                            ));
                        }
                    }
                }
                if let Some((p, pin)) = &ev.reset {
                    self.reset_assignment(yes, &n)?;
                    sensitivity.push_str(&format!(" or {p} {pin}"));
                }
                let mut out = vec![format!("if ({g}) begin")];
                out.extend(indent(self.body(
                    yes,
                    &BTreeSet::from([n.clone()]),
                    &ev.domain,
                    None,
                    vec![g.clone()],
                )?));
                out.push("end else begin".into());
                out.extend(indent(
                    self.body(
                        no,
                        &BTreeSet::from([n.clone()]),
                        &ev.domain,
                        no_cdc.then_some((
                            CdcBranch::Else,
                            no.first().map_or(s.span, |item| item.span),
                        )),
                        vec![format!("!({g})")],
                    )?,
                ));
                out.push("end".into());
                out
            } else if let Some((p, _)) = &ev.reset {
                let (c, yes, no, no_cdc) = if let StmtKind::If {
                    cond,
                    yes,
                    no,
                    yes_cdc: false,
                    no_cdc,
                } = &s.k
                {
                    (cond, yes, no, no_cdc)
                } else {
                    return Err(Diagnostic::new(
                        "ASYNC_RESET_UNUSED",
                        s.span,
                        "async DFF requires top-level reset condition",
                    ));
                };
                self.reset_assignment(yes, &n)?;
                let pin = self.reset_condition(c, &ev)?;
                self.consume(&pin, sym.width * sym.depth.max(1), c.span);
                sensitivity.push_str(&format!(" or {p} {pin}"));
                let cond = if *p == Edge::Neg {
                    format!("!{pin}")
                } else {
                    pin
                };
                let mut lines = vec![format!("if ({cond}) begin")];
                lines.extend(indent(self.body(
                    yes,
                    &BTreeSet::from([n.clone()]),
                    &ev.domain,
                    None,
                    vec![],
                )?));
                lines.push("end else begin".into());
                lines.extend(indent(
                    self.body(
                        no,
                        &BTreeSet::from([n.clone()]),
                        &ev.domain,
                        no_cdc.then_some((
                            CdcBranch::Else,
                            no.first().map_or(s.span, |item| item.span),
                        )),
                        vec![format!("!({cond})")],
                    )?,
                ));
                lines.push("end".into());
                lines
            } else {
                self.body(
                    std::slice::from_ref(s),
                    &BTreeSet::from([n.clone()]),
                    &ev.domain,
                    None,
                    vec![],
                )?
            };
            self.seq.push(sequential(&sensitivity, lines));
        }
        Ok(())
    }
    fn special_assign(&mut self, s: &Stmt) -> Result<bool> {
        let (l, r) = match &s.k {
            StmtKind::Assign(l, r) => (l, r),
            _ => return Ok(false),
        };
        if let ExprKind::Member(base, m) = &l.k {
            if m == "o" {
                let n = base
                    .id()
                    .ok_or_else(|| Diagnostic::new("PAD_WRITE", l.span, "invalid inout target"))?;
                let sym = self.sym(n, l.span)?;
                if sym.kind != Kind::Pad {
                    return Err(Diagnostic::new("PAD_WRITE", l.span, ".o requires inout"));
                }
                self.owner(n, l.span)?;
                let v = self.sized(r, sym.domain, false, None, sym.width)?;
                if self.pure_sync(r) || v.width != sym.width {
                    return Err(Diagnostic::new(
                        "PAD_WRITE",
                        r.span,
                        "pin output requires width match and cannot hide pure sync alias",
                    ));
                }
                self.assign.push(format!("assign {n} = {};", v.text));
                return Ok(true);
            }
            if m == "d" {
                if let ExprKind::Member(b, k) = &base.k {
                    if k == "latch" {
                        let n = b.id().ok_or_else(|| {
                            Diagnostic::new("LATCH", l.span, "invalid latch name")
                        })?;
                        if self.state_scope.is_some() {
                            return Err(Diagnostic::new(
                                "LATCH",
                                l.span,
                                "declare deliberate latch outside FSM",
                            ));
                        }
                        let (sel, data, hold) = if let ExprKind::Ternary(c, t, f) = &r.ungroup().k {
                            (c, t, f)
                        } else {
                            return Err(Diagnostic::new(
                                "LATCH",
                                r.span,
                                "use y.latch.d = sel ? data : y",
                            ));
                        };
                        if hold.id() != Some(n) {
                            return Err(Diagnostic::new(
                                "LATCH",
                                hold.span,
                                "latch false branch must explicitly hold itself",
                            ));
                        }
                        let dom = self.context(sel, None, false)?;
                        let a = self.expr(sel, dom.clone(), false, None)?;
                        if a.width != 1 {
                            return Err(Diagnostic::new(
                                "LATCH",
                                sel.span,
                                "latch enable must be 1 bit",
                            ));
                        }
                        let b = self.expr(data, dom.clone(), false, None)?;
                        let domain = merge_domain(a.domain, b.domain, r.span)?;
                        let name = format!("{n}_latch_q");
                        self.gen(&name, l.span)?;
                        self.add(
                            n,
                            Symbol {
                                kind: Kind::Latch,
                                width: b.width,
                                domain,
                                net: name.clone(),
                                depth: 0,
                                event: None,
                            },
                            l.span,
                        )?;
                        self.owner(n, l.span)?;
                        self.dec.push(format!("reg {}{name};", bits(b.width)));
                        self.seq.push(format!(
                            "always @* begin\n    if ({}) {name} = {};\nend",
                            a.text, b.text
                        ));
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
    fn fsm_decl(&mut self, n: &str, e: &Event, sp: Span) -> Result<()> {
        let ev = self.event(e)?;
        self.reserve(n, sp)?;
        self.fsms.insert(
            n.into(),
            FsmDesc {
                ev,
                width: 0,
                states: BTreeMap::new(),
                span: sp,
            },
        );
        Ok(())
    }
    fn fsm(&mut self, f: &Fsm) -> Result<()> {
        let fd = self
            .fsms
            .get(&f.name)
            .cloned()
            .ok_or_else(|| Diagnostic::new("FSM_DECL", f.span, "FSM must be declared first"))?;
        if fd.width > 0 {
            return Err(Diagnostic::new("FSM_DUP", f.span, "FSM defined twice"));
        }
        if f.cases.is_empty() {
            return Err(Diagnostic::new("FSM_CASE", f.span, "FSM has no cases"));
        }
        let mut states = BTreeMap::new();
        let mut vals = HashSet::new();
        let mut width = 0;
        for st in &f.cases {
            let raw = st
                .code
                .strip_prefix("'b")
                .or_else(|| st.code.strip_prefix("'B"))
                .ok_or_else(|| {
                    Diagnostic::new(
                        "FSM_ENCODING",
                        st.span,
                        "state code must be explicit 'b... binary bits",
                    )
                })?;
            if raw.is_empty() || raw.len() > 128 || !raw.bytes().all(|c| c == b'0' || c == b'1') {
                return Err(Diagnostic::new(
                    "FSM_ENCODING",
                    st.span,
                    "invalid state code",
                ));
            }
            if width == 0 {
                width = raw.len()
            } else if width != raw.len() {
                return Err(Diagnostic::new(
                    "FSM_ENCODING_WIDTH",
                    st.span,
                    "state codes must have the same explicit width",
                ));
            }
            let code = u128::from_str_radix(raw, 2)
                .map_err(|_| Diagnostic::new("FSM_ENCODING", st.span, "invalid binary encoding"))?;
            if !vals.insert(code) {
                return Err(Diagnostic::new(
                    "STATE_DUP",
                    st.span,
                    "duplicate state encoding",
                ));
            }
            let label = state_label(&f.name, &st.name);
            self.gen(&label, st.span)?;
            self.add(
                &st.name,
                Symbol {
                    kind: Kind::Constant,
                    width,
                    domain: None,
                    net: label.clone(),
                    depth: 0,
                    event: None,
                },
                st.span,
            )?;
            self.consts.insert(st.name.clone(), (code, width));
            states.insert(st.name.clone(), code);
            self.dec.push(format!(
                "localparam {}{} = {width}'b{raw};",
                bits(width),
                label
            ));
        }
        let cur = format!("{}_cur", f.name);
        self.gen(&cur, f.span)?;
        self.dec.push(format!(
            "{}reg {}{cur};",
            if self.opts.attributes {
                "(* fsm_encoding = \"none\" *) "
            } else {
                ""
            },
            bits(width)
        ));
        self.fsms.insert(
            f.name.clone(),
            FsmDesc {
                ev: fd.ev.clone(),
                width,
                states: states.clone(),
                span: fd.span,
            },
        );
        self.state_scope = Some(f.name.clone());
        let reset_guard = if let Some((r, arrow)) = &f.reset {
            if let StmtKind::Arrow { target, .. } = &arrow.k {
                if !states.contains_key(target) {
                    return Err(Diagnostic::new(
                        "STATE_TARGET",
                        arrow.span,
                        "unknown reset state",
                    ));
                }
            }
            if force_parts(r).is_some() {
                Some(self.record_direct(r, &fd.ev, &cur)?)
            } else {
                let arg = match &r.ungroup().k {
                    ExprKind::Unary(op, x) if op == "!" => x.ungroup(),
                    _ => r.ungroup(),
                };
                if let ExprKind::Method(src, m, _) = &sync_base(arg).k {
                    if m != "sync" {
                        return Err(bad_force(r.span));
                    }
                    self.reset(
                        src.id().ok_or_else(|| {
                            Diagnostic::new("FSM_RESET", r.span, "statrst needs a reset signal")
                        })?,
                        r.span,
                    )?;
                } else {
                    return Err(Diagnostic::new(
                        "FSM_RESET",
                        r.span,
                        "use statrst rst.sync(3) or statrst rst.force",
                    ));
                }
                if fd.ev.reset.is_some() {
                    self.reset_condition(r, &fd.ev)?;
                }
                Some(self.expr(r, Some(fd.ev.domain.clone()), false, None)?.text)
            }
        } else {
            if fd.ev.reset.is_some() {
                return Err(Diagnostic::new(
                    "ASYNC_RESET_UNUSED",
                    f.span,
                    "async FSM requires statrst",
                ));
            }
            None
        };
        if let Some((cond, _)) = &f.reset {
            self.review_reset(cond, &fd.ev, &f.name);
        }
        self.scope_reset = reset_guard.clone();
        for r in &f.roots {
            match r {
                Item::Decl(d) => {
                    let decl = d.clone();
                    if decl.kind == DeclKind::Wire && decl.event.is_none() {
                        // FSM root expressions have an unambiguous consuming clock.
                        self.mux_chain(&decl);
                        let rhs = decl.rhs.as_ref().ok_or_else(|| {
                            Diagnostic::new("WIRE_DEFINITION", decl.span, "wire requires RHS")
                        })?;
                        if let Domain::Clock(edge, clock) = &fd.ev.domain {
                            let dom = self.context(rhs, Some(fd.ev.domain.clone()), false)?;
                            if self.pure_sync(rhs) {
                                return Err(Diagnostic::new(
                                    "SYNC_ALIAS",
                                    rhs.span,
                                    "pure sync alias is forbidden",
                                ));
                            }
                            let w = self.width(&decl.width)?;
                            self.logic_depth(&decl);
                            let v = self.sized(rhs, dom.clone(), false, None, w)?;
                            self.width_warning(&decl.name, v.width, w, rhs.span);
                            self.alias(&decl.name, w, &v, rhs.span);
                            self.add(
                                &decl.name,
                                Symbol {
                                    kind: Kind::Wire,
                                    width: w,
                                    domain: v.domain.or(dom),
                                    net: decl.name.clone(),
                                    depth: 0,
                                    event: None,
                                },
                                decl.span,
                            )?;
                            self.dec.push(format!("wire {}{};", bits(w), decl.name));
                            self.assign
                                .push(format!("assign {} = {};", decl.name, v.text));
                            let _ = (edge, clock);
                        }
                    } else {
                        self.decl(&decl)?
                    }
                }
                Item::Stmt(s) => self.group(s)?,
                _ => {
                    return Err(Diagnostic::new(
                        "FSM_ROOT",
                        f.span,
                        "only wire definitions and DFF assignments at FSM root",
                    ))
                }
            }
        }
        let mut targets = BTreeSet::from([self.state_target()]);
        for s in &f.cases {
            for t in &s.stmts {
                self.duplicate_guards(t)?;
                targets.extend(self.targets(t)?);
            }
        }
        if let Some((_, a)) = &f.reset {
            targets.extend(self.targets(a)?);
        }
        if let DefaultState::Block(v) = &f.default {
            for t in v {
                self.duplicate_guards(t)?;
                targets.extend(self.targets(t)?);
            }
        }
        if let DefaultState::Recover(n) = &f.default {
            if !states.contains_key(n) {
                return Err(Diagnostic::new(
                    "STATE_TARGET",
                    f.span,
                    "invalid default state",
                ));
            }
        }
        // Scheme A: collect nonblocking updates per sensitivity list within this FSM.
        let mut groups = BTreeMap::<String, BTreeSet<String>>::new();
        for target in targets {
            self.owner(&target, f.span)?;
            let is_state = target == self.state_target();
            let ev = if is_state {
                fd.ev.clone()
            } else {
                self.sym(&target, f.span)?.event.ok_or_else(|| {
                    Diagnostic::new("FSM_CLOCK", f.span, "FSM data target must be DFF")
                })?
            };
            if ev.domain != fd.ev.domain {
                return Err(Diagnostic::new(
                    "FSM_CLOCK",
                    f.span,
                    format!("{target} must share FSM clock and edge"),
                ));
            }
            let mut sense = clock_sensitivity(&ev.domain)?;
            let direct = f.reset.as_ref().filter(|(c, _)| force_parts(c).is_some());
            if !is_state {
                if let Some((c, reset)) = direct {
                    if self.targets(reset)?.contains(&target) {
                        self.reset_assignment(std::slice::from_ref(reset), &target)?;
                    }
                    self.record_direct(c, &ev, &target)?;
                }
            }
            if let Some((p, raw)) = &ev.reset {
                let (c, a) = f.reset.as_ref().ok_or_else(|| {
                    Diagnostic::new(
                        "ASYNC_RESET_UNUSED",
                        f.span,
                        "async FSM data register requires statrst",
                    )
                })?;
                let pin = if direct.is_some() {
                    raw.clone()
                } else {
                    self.reset_condition(c, &ev)?
                };
                if !is_state {
                    self.reset_assignment(std::slice::from_ref(a), &target)?;
                }
                sense.push_str(&format!(" or {p} {pin}"));
            }
            groups.entry(sense).or_default().insert(target);
        }
        // Walk each source branch once per group so a transition and its
        // data actions share the same guard, including else-if priority.
        for (sense, group) in groups {
            let d = &fd.ev.domain;
            self.state_case = None;
            let mut reset_lines = Vec::new();
            if let Some((_, a)) = &f.reset {
                let reset = std::slice::from_ref(a);
                for target in &group {
                    self.writes(reset, target)?;
                }
                reset_lines = self.body(reset, &group, d, None, vec![])?;
            }
            let mut cases = vec![format!("case ({cur})")];
            for state in &f.cases {
                for target in &group {
                    self.writes(&state.stmts, target)?;
                }
                self.state_case = Some(state.name.clone());
                let label = state_label(&f.name, &state.name);
                let body = self.body(
                    &state.stmts,
                    &group,
                    d,
                    None,
                    vec![format!("{cur} == {label}")],
                )?;
                // Empty named arms must suppress the default on a hold.
                cases.push(format!("    {label}: begin"));
                cases.extend(indent(indent(body)));
                cases.push("    end".into());
            }
            self.state_case = Some("default".into());
            let is_state = group.contains(&self.state_target());
            let fallback = match &f.default {
                DefaultState::Recover(n) if is_state => {
                    vec![format!("{cur} <= {};", state_label(&f.name, n))]
                }
                DefaultState::DontCare if is_state => vec![format!("{cur} <= {width}'bx;")],
                DefaultState::Block(ss) => {
                    for target in &group {
                        self.writes(ss, target)?;
                    }
                    self.body(ss, &group, d, None, vec!["default".into()])?
                }
                _ => vec![],
            };
            cases.push("    default: begin".into());
            cases.extend(indent(indent(fallback)));
            cases.push("    end".into());
            cases.push("endcase".into());
            let lines = if let Some(c) = &reset_guard {
                if let Some((r, _)) = &f.reset {
                    let count: usize = group
                        .iter()
                        .map(|t| {
                            if t == &self.state_target() {
                                width
                            } else {
                                self.syms[t].width * self.syms[t].depth.max(1)
                            }
                        })
                        .sum();
                    self.consume(c, count, r.span);
                }
                let mut lines = vec![format!("if ({c}) begin")];
                lines.extend(indent(reset_lines));
                lines.push("end else begin".into());
                lines.extend(indent(cases));
                lines.push("end".into());
                lines
            } else {
                cases
            };
            self.seq.push(sequential(&sense, lines));
        }
        for label in states.keys() {
            self.syms.remove(label);
            self.consts.remove(label);
            self.declared.remove(label);
        }
        self.state_scope = None;
        self.state_case = None;
        self.scope_reset = None;
        Ok(())
    }
    fn pipeline(
        &mut self,
        x: &Expr,
        args: &[Expr],
        d: Option<Domain>,
        expected: usize,
    ) -> Result<Value> {
        if args.len() != 2 {
            return Err(Diagnostic::new(
                "PIP_ARG",
                x.span,
                "pip(expression, stage_count) requires exactly two arguments",
            ));
        }
        let d = d.ok_or_else(|| {
            Diagnostic::new("SYNC_CONTEXT", x.span, "pip needs a destination clock")
        })?;
        if !matches!(&d, Domain::Clock(_, _)) {
            return Err(Diagnostic::new("PIP_CLOCK", x.span, "pip needs real clock"));
        }
        let count = self.num(&args[1])?;
        if count > 64 {
            return Err(Diagnostic::new(
                "PIP_ARG",
                x.span,
                "pipeline depth must be 0..64",
            ));
        }
        let v = self.pipe_expr(&args[0], &d, expected)?;
        self.review.notes.push((x.span,format!("pip: {count} internal stages at {d}, result {} bits. Destination DFF adds one edge. Internal stages run unconditionally.",v.v.width)));
        if v.stage != count {
            return Err(Diagnostic::new("PIP_DEPTH",x.span,format!("explicit parentheses create {} internal stages, requested {count}",v.stage)).help("each explicit operand grouping inserts one stage; bypass operands are aligned automatically"));
        }
        Ok(v.v)
    }
    fn pipe_delay(
        &mut self,
        mut v: TypedStage,
        to: usize,
        d: &Domain,
        sp: Span,
    ) -> Result<TypedStage> {
        while v.stage < to {
            v.stage += 1;
            if v.v.constant {
                continue;
            }
            let name = format!(
                "pip_{}_stage_{}_{}",
                stem(&v.v.text).chars().take(42).collect::<String>(),
                v.stage,
                self.temp
            );
            self.temp += 1;
            self.gen(&name, sp)?;
            self.dec.push(format!("reg {}{name};", bits(v.v.width)));
            self.seq.push(sequential(
                &clock_sensitivity(d)?,
                vec![format!("{name} <= {};", v.v.text)],
            ));
            self.operand(&v.v, sp);
            v.v = Value::data(name, v.v.width, Some(d.clone()));
        }
        Ok(v)
    }
    fn pipe_expr(&mut self, e: &Expr, d: &Domain, expected: usize) -> Result<TypedStage> {
        use ExprKind::*;
        match &e.k {
            Group(a) => {
                let v = self.pipe_expr(a, d, expected)?;
                let to = v.stage + 1;
                self.check_cut(a, &v, to, expected)?;
                self.review
                    .notes
                    .push((e.span, format!("pip cut {to}: {} bits, {d}", v.v.width)));
                self.pipe_delay(v, to, d, e.span)
            }
            Binary(op, a, b) => {
                let (wa, wb) = self.contexts(op, a, b, expected);
                let l = self.pipe_expr(a, d, wa)?;
                let r = self.pipe_expr(b, d, wb)?;
                let stage = l.stage.max(r.stage);
                self.check_cut(a, &l, stage, wa)?;
                self.check_cut(b, &r, stage, wb)?;
                let l = self.pipe_delay(l, stage, d, e.span)?.v;
                let r = self.pipe_delay(r, stage, d, e.span)?.v;
                self.operand(&l, a.span);
                self.operand(&r, b.span);
                Ok(TypedStage {
                    stage,
                    v: Value {
                        constant: l.constant && r.constant,
                        ..Value::data(
                            format!("({} {op} {})", l.text, r.text),
                            bin_width(op, l.width, r.width),
                            Some(d.clone()),
                        )
                    },
                })
            }
            Unary(op, a) => {
                let v = self.pipe_expr(
                    a,
                    d,
                    if matches!(op.as_str(), "~" | "+" | "-") {
                        expected
                    } else {
                        0
                    },
                )?;
                if op != "~" && (op != "!" || v.v.width > 1) {
                    self.operand(&v.v, a.span);
                }
                Ok(TypedStage {
                    stage: v.stage,
                    v: Value {
                        constant: v.v.constant,
                        ..Value::data(
                            format!("({op}{})", v.v.text),
                            unary_width(op, v.v.width),
                            Some(d.clone()),
                        )
                    },
                })
            }
            Repeat(n, x) => {
                let count = self.num(n)?;
                let v = self.pipe_expr(x, d, 0)?;
                let lanes = self.origins(&v.v);
                let value = replicated(count, v.v, e.span)?;
                self.dist.lanes.insert(
                    value.text.clone(),
                    lanes.iter().cycle().take(value.width).cloned().collect(),
                );
                Ok(TypedStage {
                    stage: v.stage,
                    v: value,
                })
            }
            Concat(xs) => {
                let mut vs = vec![];
                let mut stage = 0;
                for a in xs {
                    let v = self.pipe_expr(a, d, 0)?;
                    stage = stage.max(v.stage);
                    vs.push(v)
                }
                let mut w = 0;
                let mut parts = vec![];
                let mut constant = true;
                let mut origins = vec![];
                for v in vs {
                    let v = self.pipe_delay(v, stage, d, e.span)?.v;
                    w += v.width;
                    if w > 1024 {
                        return Err(Diagnostic::new(
                            "WIDTH",
                            e.span,
                            "concatenation exceeds 1024 bits",
                        ));
                    }
                    origins.push(self.origins(&v));
                    parts.push(v.text);
                    constant &= v.constant;
                }
                let text = format!("{{{}}}", parts.join(", "));
                self.dist
                    .lanes
                    .insert(text.clone(), origins.into_iter().rev().flatten().collect());
                Ok(TypedStage {
                    stage,
                    v: Value {
                        constant,
                        ..Value::data(text, w, Some(d.clone()))
                    },
                })
            }
            Ternary(c, a, b) => {
                let w = expected.max(self.natural(e));
                let g = self.pipe_expr(c, d, 0)?;
                let l = self.pipe_expr(a, d, w)?;
                let r = self.pipe_expr(b, d, w)?;
                let aligned = g.stage.max(l.stage).max(r.stage);
                self.check_cut(a, &l, aligned, w)?;
                self.check_cut(b, &r, aligned, w)?;
                if g.v.width != 1 {
                    return Err(Diagnostic::new(
                        "GUARD_WIDTH",
                        c.span,
                        "pipeline mux condition must be one bit",
                    ));
                }
                let stage = g.stage.max(l.stage).max(r.stage);
                let g = self.pipe_delay(g, stage, d, e.span)?.v;
                let l = self.pipe_delay(l, stage, d, e.span)?.v;
                let r = self.pipe_delay(r, stage, d, e.span)?.v;
                self.operand(&l, a.span);
                if l.text != r.text {
                    self.operand(&r, b.span);
                    if !g.constant {
                        self.consume(&g.text, l.width.max(r.width), c.span);
                    }
                }
                Ok(TypedStage {
                    stage,
                    v: Value::data(
                        format!("({} ? {} : {})", g.text, l.text, r.text),
                        l.width.max(r.width),
                        Some(d.clone()),
                    ),
                })
            }
            Call(n, _) if n == "pip" => Err(Diagnostic::new(
                "PIP_NESTED",
                e.span,
                "nested pip is not supported; use grouping",
            )),
            // A sync within pip may hide source latency relative to bypass; reject rather than guess.
            Method(_, m, _) if m == "sync" => Err(Diagnostic::new(
                "PIP_SYNC",
                e.span,
                "sync inside pip has ambiguous temporal provenance; separate protocols explicitly",
            )),
            _ => {
                if contains_sync(e) {
                    return Err(Diagnostic::new(
                        "PIP_SYNC",
                        e.span,
                        "sync within pip is not supported",
                    ));
                }
                Ok(TypedStage {
                    v: self.expr(e, Some(d.clone()), false, None)?,
                    stage: 0,
                })
            }
        }
    }
    fn port_inputs(&mut self) -> Result<()> {
        let ports = self.m.ports.clone();
        let mut seen = BTreeSet::new();
        for p in &ports {
            if !seen.insert(&p.name) {
                return Err(Diagnostic::new(
                    "PORT_DUP",
                    p.span,
                    format!("duplicate port {}", p.name),
                ));
            }
            if p.kind == PortKind::InClock || (self.m.external && p.kind == PortKind::OutClock) {
                if p.event.is_some() {
                    return Err(Diagnostic::new(
                        "CLOCK",
                        p.span,
                        "inclk cannot have clock event",
                    ));
                }
                self.add(
                    &p.name,
                    Symbol {
                        kind: Kind::Clock,
                        width: 1,
                        domain: None,
                        net: p.name.clone(),
                        depth: 0,
                        event: None,
                    },
                    p.span,
                )?;
            }
        }
        for p in &ports {
            if let Some(src) = &p.forward {
                if !ports
                    .iter()
                    .any(|q| q.kind == PortKind::InClock && &q.name == src)
                {
                    return Err(Diagnostic::new(
                        "CLOCK_FORWARD",
                        p.span,
                        "outclk can forward only a local inclk",
                    ));
                }
                self.add(
                    &p.name,
                    Symbol {
                        kind: Kind::Clock,
                        width: 1,
                        domain: None,
                        net: src.clone(),
                        depth: 0,
                        event: None,
                    },
                    p.span,
                )?;
                self.assign.push(format!("assign {} = {src};", p.name));
            }
        }
        for p in &ports {
            if matches!(
                p.kind,
                PortKind::Input | PortKind::Inout | PortKind::InReset
            ) {
                let w = self.width(&p.width)?;
                let annotated = p.event.as_ref().map(|e| self.plain_event(e)).transpose()?;
                let (kind, domain) = match p.kind {
                    PortKind::InReset => (Kind::Reset, Some(Domain::Async(p.name.clone()))),
                    PortKind::Inout => (Kind::Pad, annotated),
                    _ => (Kind::Wire, annotated),
                };
                self.add(
                    &p.name,
                    Symbol {
                        kind,
                        width: w,
                        domain,
                        net: p.name.clone(),
                        depth: 0,
                        event: None,
                    },
                    p.span,
                )?;
            }
        }
        Ok(())
    }
    fn instance(&mut self, i: &Instance) -> Result<()> {
        let ports = self.interfaces.get(&i.module).cloned().ok_or_else(|| {
            Diagnostic::new(
                "INSTANCE_MODULE",
                i.span,
                format!("unknown module {}", i.module),
            )
        })?;
        self.reserve(&i.name, i.span)?;
        let mut binds = BTreeMap::new();
        for (n, b) in &i.pins {
            if binds.insert(n.clone(), b.clone()).is_some() {
                return Err(Diagnostic::new(
                    "PIN_DUP",
                    i.span,
                    format!("duplicate pin {n}"),
                ));
            }
            if !ports.iter().any(|p| p.name == *n) {
                return Err(Diagnostic::new(
                    "PIN_UNKNOWN",
                    i.span,
                    format!("unknown pin {}.{n}", i.module),
                ));
            }
        }
        for p in &ports {
            if !binds.contains_key(&p.name) {
                return Err(Diagnostic::new(
                    "PIN_MISSING",
                    i.span,
                    format!("missing pin {}.{}", i.name, p.name),
                ));
            }
        }
        let mut clocks = BTreeMap::new();
        let mut con = BTreeMap::new();
        let mut domains = BTreeMap::new();
        for p in &ports {
            if p.kind == PortKind::InClock {
                if let Bind::Input(x) = &binds[&p.name] {
                    let n = x.id().ok_or_else(|| {
                        Diagnostic::new("CLOCK_BIND", x.span, "inclk needs typed clock identifier")
                    })?;
                    let net = self
                        .clock(n, x.span)
                        .map_err(|e| Diagnostic::new("CLOCK_BIND", e.span, e.message))?;
                    clocks.insert(p.name.clone(), net.clone());
                    con.insert(p.name.clone(), net);
                } else {
                    return Err(Diagnostic::new(
                        "CLOCK_BIND",
                        i.span,
                        "inclk requires clock reference",
                    ));
                }
            }
        }
        // Bind produced clocks first, so data outputs referencing a child outclk map correctly.
        for p in &ports {
            if p.kind == PortKind::OutClock {
                if let Bind::Output {
                    kind: PortKind::OutClock,
                    name,
                    width: None,
                    event: None,
                    span,
                } = &binds[&p.name]
                {
                    let identity = p
                        .clock_ref
                        .as_ref()
                        .and_then(|r| clocks.get(r))
                        .cloned()
                        .unwrap_or_else(|| name.clone());
                    self.add(
                        name,
                        Symbol {
                            kind: Kind::Clock,
                            width: 1,
                            domain: None,
                            net: identity.clone(),
                            depth: 0,
                            event: None,
                        },
                        *span,
                    )?;
                    self.dec.push(format!("wire {name};"));
                    clocks.insert(p.name.clone(), identity.clone());
                    if let Some(reference) = &p.clock_ref {
                        clocks.insert(reference.clone(), identity);
                    }
                    con.insert(p.name.clone(), name.clone());
                } else {
                    return Err(Diagnostic::new(
                        "CLOCK_BIND",
                        i.span,
                        "outclk requires .pin(setclk name)",
                    ));
                }
            }
        }
        // Data inputs checked before outputs are added: an instance cannot read its own output.
        for p in &ports {
            match p.kind {
                PortKind::Input => {
                    let x = if let Bind::Input(x) = &binds[&p.name] {
                        x
                    } else {
                        return Err(Diagnostic::new(
                            "PIN_DIRECTION",
                            i.span,
                            "input requires a readable expression",
                        ));
                    };
                    let d = map_domain(&p.domain, &clocks, x.span)?;
                    let inferred = if d.is_none() {
                        self.context(x, None, false)?
                    } else {
                        d.clone()
                    };
                    let v = self.sized(x, inferred, false, None, p.width).map_err(|e| {
                        Diagnostic::new(
                            "PIN_DOMAIN",
                            e.span,
                            format!("{}.{}: {}", i.name, p.name, e.message),
                        )
                        .help(e.help.unwrap_or_else(|| {
                            "verify mapped formal clock, source domain and direction".into()
                        }))
                    })?;
                    if v.width != p.width {
                        return Err(Diagnostic::new(
                            "PIN_WIDTH",
                            x.span,
                            format!(
                                "{}.{} expects {} bits, found {}",
                                i.name, p.name, p.width, v.width
                            ),
                        ));
                    }
                    if !v.constant {
                        for (bit, lane) in self.origins(&v).into_iter().enumerate() {
                            let Some(lane) = lane else {
                                continue;
                            };
                            let key = if p.width == 1 {
                                p.name.clone()
                            } else {
                                format!("{}[{bit}]", p.name)
                            };
                            if let Some(child) =
                                self.child_loads.get(&(i.name.clone(), key)).cloned()
                            {
                                self.consume(&lane, 0, x.span);
                                for (count, sp) in child {
                                    self.consume(&lane, count, sp);
                                }
                            } else {
                                self.consume(&lane, 1, x.span);
                            }
                        }
                    }
                    domains.insert(p.name.clone(), (d, v.domain));
                    con.insert(p.name.clone(), v.text);
                }
                PortKind::InReset => {
                    if let Bind::Input(x) = &binds[&p.name] {
                        let n = x.id().ok_or_else(|| {
                            Diagnostic::new("RESET_BIND", x.span, "inrst requires reset reference")
                        })?;
                        let net = self
                            .reset(n, x.span)
                            .map_err(|e| Diagnostic::new("RESET_BIND", e.span, e.message))?;
                        let actual = Some(Domain::Async(net.clone()));
                        domains.insert(p.name.clone(), (actual.clone(), actual));
                        con.insert(p.name.clone(), net);
                    } else {
                        return Err(Diagnostic::new(
                            "RESET_BIND",
                            i.span,
                            "inrst requires reset reference",
                        ));
                    }
                }
                PortKind::Inout => {
                    if let Bind::Input(x) = &binds[&p.name] {
                        let n = x.id().ok_or_else(|| {
                            Diagnostic::new("PAD_BIND", x.span, "inout requires physical inout net")
                        })?;
                        let s = self.sym(n, x.span)?;
                        if s.kind != Kind::Pad || s.width != p.width {
                            return Err(Diagnostic::new(
                                "PAD_BIND",
                                x.span,
                                "inout width/type mismatch",
                            ));
                        }
                        merge_domain(
                            s.domain.clone(),
                            map_domain(&p.domain, &clocks, x.span)?,
                            x.span,
                        )?;
                        domains.insert(p.name.clone(), (s.domain.clone(), s.domain));
                        con.insert(p.name.clone(), s.net);
                    } else {
                        return Err(Diagnostic::new(
                            "PAD_BIND",
                            i.span,
                            "inout requires physical net",
                        ));
                    }
                }
                _ => {}
            }
        }
        for p in &ports {
            match p.kind {
                PortKind::Output => {
                    if let Bind::Output {
                        kind: PortKind::Output,
                        name,
                        width,
                        event,
                        span,
                    } = &binds[&p.name]
                    {
                        let w = self.width(width)?;
                        if w != p.width {
                            return Err(Diagnostic::new(
                                "PIN_WIDTH",
                                *span,
                                format!(
                                    "{}.{} expects {} bits, found {w}",
                                    i.name, p.name, p.width
                                ),
                            ));
                        }
                        let mapped = map_domain(&p.domain, &clocks, *span)?;
                        let annotated = event.as_ref().map(|e| self.plain_event(e)).transpose()?;
                        let dom = merge_domain(mapped, annotated, *span)?;
                        let kind = if dom.is_some() {
                            Kind::Wire
                        } else if p.opaque {
                            Kind::Unknown
                        } else {
                            Kind::Neutral
                        };
                        domains.insert(p.name.clone(), (dom.clone(), dom.clone()));
                        self.add(
                            name,
                            Symbol {
                                kind,
                                width: w,
                                domain: dom,
                                net: name.clone(),
                                depth: 0,
                                event: None,
                            },
                            *span,
                        )?;
                        self.dec.push(format!("wire {}{name};", bits(w)));
                        con.insert(p.name.clone(), name.clone());
                    } else {
                        return Err(Diagnostic::new(
                            "PIN_DIRECTION",
                            i.span,
                            format!(
                                "output {}.{} requires inline wire declaration",
                                i.name, p.name
                            ),
                        ));
                    }
                }
                PortKind::OutReset => {
                    if let Bind::Output {
                        kind: PortKind::OutReset,
                        name,
                        width: None,
                        event: None,
                        span,
                    } = &binds[&p.name]
                    {
                        let actual = Some(Domain::Async(name.clone()));
                        domains.insert(p.name.clone(), (actual.clone(), actual.clone()));
                        self.add(
                            name,
                            Symbol {
                                kind: Kind::Reset,
                                width: 1,
                                domain: actual,
                                net: name.clone(),
                                depth: 0,
                                event: None,
                            },
                            *span,
                        )?;
                        self.dec.push(format!("wire {name};"));
                        con.insert(p.name.clone(), name.clone());
                    } else {
                        return Err(Diagnostic::new(
                            "RESET_BIND",
                            i.span,
                            "outrst requires .pin(wirerst name)",
                        ));
                    }
                }
                _ => {}
            }
        }
        let pins = ports
            .iter()
            .map(|p| format!(".{}({})", p.name, con[&p.name]))
            .collect::<Vec<_>>()
            .join(", ");
        self.seq.push(format!("{} {} ({pins});", i.module, i.name));
        let pins = ports
            .iter()
            .map(|p| {
                let (mapped_domain, actual_domain) = domains.remove(&p.name).unwrap_or_default();
                PinInfo {
                    name: p.name.clone(),
                    kind: p.kind,
                    width: p.width,
                    connection: con[&p.name].clone(),
                    formal_domain: p.domain.clone(),
                    mapped_domain,
                    actual_domain,
                }
            })
            .collect();
        self.instances.push(InstanceInfo {
            module: self.m.name.clone(),
            name: i.name.clone(),
            child: i.module.clone(),
            clock_map: clocks,
            pins,
        });
        Ok(())
    }
    fn emit_syncs(&mut self) -> Result<BTreeMap<String, String>> {
        let mut names = BTreeMap::new();
        let mut destinations = BTreeMap::<String, BTreeSet<Domain>>::new();
        let mut lanes = BTreeMap::<(&str, &Domain), BTreeSet<usize>>::new();
        for ch in self.syncs.values() {
            destinations
                .entry(format!("{}_sync", stem(&ch.info.source)))
                .or_default()
                .insert(ch.info.destination.clone());
            if ch.info.cross {
                if let Some((bus, bit)) = ch.info.source_net.split_once('[') {
                    if let Some(bit) = bit
                        .strip_suffix(']')
                        .and_then(|bit| bit.parse::<usize>().ok())
                    {
                        lanes
                            .entry((bus, &ch.info.destination))
                            .or_default()
                            .insert(bit);
                    }
                }
            }
        }
        for ((bus, destination), bits) in lanes {
            if bits.len() > 1 {
                self.review.diagnostics.push(Diagnostic::new("W_MULTIBIT_LANES",self.syncs.values().find(|ch|ch.info.source_net.split_once('[').is_some_and(|(n,_)|n==bus)&&ch.info.destination==*destination).map(|c|c.span).unwrap_or(self.m.span),format!("{bus} lanes {bits:?} cross independently to {destination}; verify coherency and skew"
                )));
            }
        }
        let keys = self.syncs.keys().cloned().collect::<Vec<_>>();
        for key in keys {
            let ch = self.syncs[&key].clone();
            let src = ch.info.source.clone();
            let stem_name = format!("{}_sync", stem(&src));
            let prefix = if destinations[&stem_name].len() > 1 {
                format!("{stem_name}_{}", stem(&ch.info.destination.to_string()))
            } else {
                stem_name
            };
            let placeholder = ch.info.prefix.clone();
            self.syncs.get_mut(&key).unwrap().info.prefix = prefix;
            let w = ch.info.width;
            let sense = clock_sensitivity(&ch.info.destination)?;
            let mut lines = vec![];
            self.operand(&Value::data(ch.info.source_net.clone(), w, None), ch.span);
            for i in 1..=ch.info.stages {
                if i > 1 {
                    self.operand(
                        &Value::data(format!("{placeholder}_{}", i - 1), w, None),
                        ch.span,
                    );
                }
                let old = format!("{placeholder}_{i}");
                let new = self.syncs[&key].info.register(i);
                self.gen(&new, ch.span)?;
                names.insert(old.clone(), new.clone());
                self.dec.push(format!(
                    "{}reg {}{old};",
                    if self.opts.attributes && ch.info.cross {
                        "(* ASYNC_REG = \"TRUE\" *) "
                    } else {
                        ""
                    },
                    bits(w)
                ));
                lines.push(format!(
                    "{old} <= {};",
                    if i == 1 {
                        ch.info.source_net.clone()
                    } else {
                        format!("{placeholder}_{}", i - 1)
                    }
                ));
            }
            let mut block = sequential(&sense, lines);
            if self.opts.source_comments {
                block.insert_str(0, &format!("// cv-byte {}\n", ch.span.start));
            }
            self.seq.push(block);
        }
        Ok(names)
    }
    fn emit_events(&mut self, names: &mut BTreeMap<String, String>) -> Result<()> {
        let keys = self.events.keys().cloned().collect::<Vec<_>>();
        let mut stems = BTreeMap::<String, usize>::new();
        for ev in self.events.values() {
            *stems.entry(ev.stem.clone()).or_default() += 1;
        }
        for key in keys {
            let e = self.events[&key].clone();
            let prefix = if stems[&e.stem] > 1 {
                format!("{}_{}", e.stem, stem(&e.fsm))
            } else {
                e.stem.clone()
            };
            let p = e.name;
            let rem = format!("{p}_remaining");
            let gap = format!("{p}_gap");
            let pending = format!("{p}_pending");
            let hit = format!("{p}_hit");
            let fire = format!("{p}_fire");
            let pw = (usize::BITS - (e.pulse - 1).leading_zeros()).max(1) as usize;
            let zero = format!("{pw}'d0");
            let one = format!("{pw}'d1");
            let sense = clock_sensitivity(&e.domain)?;
            let reset = e.reset;
            let src = e.source.text;
            self.event_info.push(EventInfo {
                module: self.m.name.clone(),
                fsm: e.fsm,
                source: src.clone(),
                domain: e.domain,
                mode: e.mode.clone(),
                count: e.count,
                pulse: e.pulse,
                output: prefix.clone(),
                states: e.states,
            });
            for (suffix, w, ty) in [
                ("", 1, "wire"),
                ("_remaining", pw, "reg"),
                ("_gap", 1, "reg"),
                ("_pending", 1, "reg"),
                ("_hit", 1, "wire"),
                ("_fire", 1, "wire"),
            ] {
                let old = format!("{p}{suffix}");
                let new = format!("{prefix}{suffix}");
                self.gen(&new, e.span)?;
                names.insert(old.clone(), new);
                self.dec.push(format!("{ty} {}{old};", bits(w)));
            }
            let event = if e.mode == "rise" || e.mode == "fall" {
                let prev = format!("{p}_prev");
                let valid = format!("{p}_valid");
                for (old, suffix) in [(prev.clone(), "_prev"), (valid.clone(), "_valid")] {
                    let new = format!("{prefix}{suffix}");
                    self.gen(&new, e.span)?;
                    names.insert(old.clone(), new);
                    self.dec.push(format!("reg {old};"));
                }
                self.seq.push(sequential(
                    &sense,
                    vec![
                        format!("{prev} <= {src};"),
                        format!("if ({reset}) {valid} <= 1'b0; else {valid} <= 1'b1;"),
                    ],
                ));
                if e.mode == "rise" {
                    format!("{valid} && ({src} & ~{prev})")
                } else {
                    format!("{valid} && (~{src} & {prev})")
                }
            } else {
                let w = (usize::BITS - e.count.leading_zeros()).max(1) as usize;
                let count = format!("{p}_count");
                let new = format!("{prefix}_count");
                self.gen(&new, e.span)?;
                names.insert(count.clone(), new);
                self.dec.push(format!("reg {}{count};", bits(w)));
                let last = if e.mode == "cnt" { 0 } else { e.count };
                self.seq.push(sequential(
                    &sense,
                    vec![
                        format!("if ({reset}) {count} <= {w}'d0;"),
                        format!("else if (({rem} != {zero}) || {pending}) begin end"),
                        format!("else if (!{src}) {count} <= {w}'d0;"),
                        format!("else if ({hit}) {count} <= {w}'d{last};"),
                        format!(
                            "else if ({count} < {w}'d{}) {count} <= {count} + {w}'d1;",
                            e.count - 1
                        ),
                    ],
                ));
                format!("({src} && ({count} == {w}'d{}))", e.count - 1)
            };
            self.assign.push(format!(
                "assign {hit} = !({reset}) && ({rem} == {zero}) && !{pending} && ({event});"
            ));
            self.assign.push(format!("assign {fire} = !({reset}) && ({rem} == {zero}) && !{gap} && ({pending} || {hit});"));
            self.assign.push(format!(
                "assign {p} = !({reset}) && (({rem} != {zero}) || {fire});"
            ));
            self.seq.push(sequential(&sense,vec![
                format!("if ({reset}) begin {rem} <= {zero}; {gap} <= 1'b0; {pending} <= 1'b0; end"),
                format!("else if ({rem} != {zero}) begin"),format!("    {rem} <= {rem} - {one};"),format!("    {gap} <= ({rem} == {one});"),"end".into(),
                format!("else if ({gap}) begin {gap} <= 1'b0; {pending} <= {hit}; end"),
                format!("else if ({fire}) begin {rem} <= {pw}'d{}; {gap} <= 1'b{}; {pending} <= 1'b0; end",e.pulse-1,u8::from(e.pulse==1))
            ]));
        }
        Ok(())
    }
    fn resolve_constants(&mut self) -> Result<()> {
        // Resolve module constants before port widths. Freeze them in the RTL so
        // the simulator cannot silently override widths that were type checked.
        let mut pending: Vec<_> = self
            .m
            .body
            .iter()
            .filter_map(|item| match item {
                Item::Decl(d) if matches!(d.kind, DeclKind::Parameter | DeclKind::Localparam) => {
                    Some(d.clone())
                }
                _ => None,
            })
            .collect();
        while !pending.is_empty() {
            let mut deferred = Vec::new();
            let mut first_error = None;
            let before = pending.len();
            for d in pending {
                match self.decl(&d) {
                    Err(e) if e.code == "CONST" => {
                        first_error.get_or_insert(e);
                        deferred.push(d);
                    }
                    other => other?,
                }
            }
            if deferred.len() == before {
                return Err(first_error.unwrap().help(
                    "check for a missing constant, dependency cycle or invalid unsigned expression",
                ));
            }
            pending = deferred;
        }
        Ok(())
    }
    fn lower_item(&mut self, item: &Item) -> Result<()> {
        let first = (self.assign.len(), self.seq.len(), self.review.reads.len());
        match item {
            Item::Decl(d) if matches!(d.kind, DeclKind::Parameter | DeclKind::Localparam) => (),
            Item::Decl(d) => self.decl(d)?,
            Item::Stmt(s) => {
                if !self.special_assign(s)? {
                    self.group(s)?
                }
            }
            Item::FsmDecl(n, e, sp) => self.fsm_decl(n, e, *sp)?,
            Item::Fsm(f) => self.fsm(f)?,
            Item::Instance(i) => self.instance(i)?,
        }
        if self.opts.source_comments {
            let span = match item {
                Item::Decl(d) => d.span,
                Item::Stmt(s) => s.span,
                Item::Fsm(f) => f.span,
                Item::Instance(i) => i.span,
                Item::FsmDecl(_, _, s) => *s,
            };
            let mut comment = format!("// cv-byte {}\n", span.start);
            for read in &self.review.reads[first.2..] {
                comment.push_str(&format!("// cv-byte {}\n", read.start));
            }
            for block in self.assign[first.0..]
                .iter_mut()
                .chain(&mut self.seq[first.1..])
            {
                block.insert_str(0, &comment);
            }
        }
        Ok(())
    }

    // Reset only the mutable lowering state. Child interfaces and their load
    // summaries were computed earlier and can be reused without cloning.
    fn restart(&mut self) {
        let mut clean = Self::new(
            self.m.clone(),
            self.opts.clone(),
            std::mem::take(&mut self.interfaces),
        );
        clean.child_loads = std::mem::take(&mut self.child_loads);
        *self = clean;
    }

    fn prepare(&mut self, issues: &mut Vec<Diagnostic>) -> Result<()> {
        loop {
            let Err(e) = self.resolve_constants().and_then(|_| self.port_inputs()) else {
                return Ok(());
            };
            let covers = |sp: Span| sp.start <= e.span.start && e.span.start < sp.end;
            if let Some(i) = self.m.ports.iter().position(|p| covers(p.span)) {
                self.m.ports.remove(i);
            } else if let Some(i) = self.m.body.iter().position(|item| {
                matches!(item, Item::Decl(d) if matches!(d.kind, DeclKind::Localparam | DeclKind::Parameter)
                    && covers(d.span))
            }) {
                self.m.body.remove(i);
            } else {
                return Err(e);
            }
            issues.push(e);
            self.restart();
        }
    }

    // Replay only on failure. Partial writes, names and loads from a rejected
    // root must not leak into subsequent checks.
    fn lower_body(&mut self, issues: &mut Vec<Diagnostic>) -> Result<()> {
        let items = std::mem::take(&mut self.m.body);
        let mut accepted = Vec::new();
        for item in &items {
            if let Err(e) = self.lower_item(item) {
                issues.push(e);
                self.m.body = items.iter().filter(|item| {
                    matches!(item, Item::Decl(d) if matches!(d.kind, DeclKind::Parameter | DeclKind::Localparam))
                }).cloned().collect();
                self.restart();
                self.resolve_constants()?;
                self.port_inputs()?;
                for &prior in &accepted {
                    self.lower_item(prior)?;
                }
            } else {
                accepted.push(item)
            }
        }
        self.m.body = items;
        Ok(())
    }

    fn lower(
        &mut self,
        issues: &mut Vec<Diagnostic>,
        blocked: bool,
    ) -> Result<(String, Vec<PortInfo>)> {
        let before = issues.len();
        self.prepare(issues)?;
        if self.m.external {
            let mut signature = vec![];
            let ports = self.m.ports.clone();
            // external generated clocks use fresh identities, which inputs/outputs can refer to.
            for p in &ports {
                let width = self.width(&p.width)?;
                let domain = if p.kind == PortKind::InReset || p.kind == PortKind::OutReset {
                    Some(Domain::Async(p.name.clone()))
                } else {
                    p.event.as_ref().map(|e| self.plain_event(e)).transpose()?
                };
                let opaque = p.kind == PortKind::Output && domain.is_none();
                signature.push(PortInfo {
                    name: p.name.clone(),
                    kind: p.kind,
                    width,
                    domain,
                    opaque,
                    clock_ref: if p.kind == PortKind::OutClock {
                        Some(p.name.clone())
                    } else {
                        None
                    },
                });
            }
            return Ok((String::new(), signature));
        }
        self.lower_body(issues)?;
        if !blocked && issues.len() == before {
            self.review_fsm();
            self.guarded_steps();
        }
        if blocked || issues.len() > before {
            // Report loads on the accepted subset. Skip cascading end-of-module
            // errors about missing outputs or undriven targets.
            let mut names = self.emit_syncs()?;
            self.emit_events(&mut names)?;
            self.finish_review(&names);
            self.finish_distribution(&names);
            return Ok((String::new(), vec![]));
        }
        for (n, s) in &self.syms {
            if s.kind == Kind::Reg
                && !self.owners.contains_key(n)
                && !self.word_owners.contains_key(n)
            {
                issues.push(Diagnostic::new(
                    "UNDRIVEN_REG",
                    self.m
                        .body
                        .iter()
                        .find_map(|it| match it {
                            Item::Decl(d) if &d.name == n => Some(d.span),
                            _ => None,
                        })
                        .unwrap_or(self.m.span),
                    format!("{n} never assigned"),
                ));
            }
        }
        for (n, f) in &self.fsms {
            if f.width == 0 {
                issues.push(Diagnostic::new(
                    "FSM_UNDEFINED",
                    f.span,
                    format!("{n} has no body"),
                ));
            }
        }
        let mut vports = vec![];
        let mut sig = vec![];
        for p in self.m.ports.clone() {
            let s = match self.sym(&p.name, p.span) {
                Ok(s) => s,
                Err(e) => {
                    issues.push(e);
                    continue;
                }
            };
            let kind = p.kind;
            let (dir, reg) = match kind {
                PortKind::Input | PortKind::InClock | PortKind::InReset => ("input", "wire"),
                PortKind::Inout => ("inout", "wire"),
                PortKind::Output => {
                    if (p.q && s.kind != Kind::Reg)
                        || (!p.q
                            && !matches!(
                                s.kind,
                                Kind::Wire | Kind::Neutral | Kind::Unknown | Kind::Constant
                            ))
                    {
                        issues.push(Diagnostic::new(
                            "OUTPUT_TYPE",
                            p.span,
                            "output requires declared wire or explicit DFF .q",
                        ));
                        continue;
                    }
                    if s.depth > 0 {
                        issues.push(Diagnostic::new(
                            "OUTPUT_TYPE",
                            p.span,
                            "register array is not a port",
                        ));
                        continue;
                    }
                    ("output", if p.q { "reg" } else { "wire" })
                }
                PortKind::OutClock => {
                    if s.kind != Kind::Clock {
                        issues.push(Diagnostic::new(
                            "OUTPUT_TYPE",
                            p.span,
                            "outclk requires clock",
                        ));
                        continue;
                    }
                    ("output", "wire")
                }
                PortKind::OutReset => {
                    if s.kind != Kind::Reset {
                        issues.push(Diagnostic::new(
                            "OUTPUT_TYPE",
                            p.span,
                            "outrst requires reset",
                        ));
                        continue;
                    }
                    ("output", "wire")
                }
            };
            if dir == "output" {
                let old = format!("{reg} {}{};", bits(s.width), p.name);
                self.dec.retain(|d| d != &old);
                if s.net != p.name && kind != PortKind::OutClock {
                    self.assign.push(format!("assign {} = {};", p.name, s.net))
                }
                if s.kind == Kind::Constant {
                    issues.push(Diagnostic::new(
                        "OUTPUT_TYPE",
                        p.span,
                        "export constant through explicitly declared wire",
                    ));
                    continue;
                }
            }
            vports.push(format!("{dir} {reg} {}{}", bits(s.width), p.name));
            sig.push(PortInfo {
                name: p.name.clone(),
                kind,
                width: s.width,
                domain: s.domain.clone(),
                clock_ref: if kind == PortKind::OutClock {
                    Some(s.net)
                } else {
                    None
                },
                opaque: s.kind == Kind::Unknown,
            });
        }
        let mut names = self.emit_syncs()?;
        self.emit_events(&mut names)?;
        self.finish_review(&names);
        self.finish_distribution(&names);
        let mut paths = self
            .mux_paths
            .values()
            .filter(|p| p.len() >= self.opts.mux_depth)
            .collect::<Vec<_>>();
        paths.sort_by_key(|p| std::cmp::Reverse(p.len()));
        if let Some(path) = paths.first() {
            self.review.diagnostics.push(Diagnostic::new("W_MUX_DEPTH",self.m.body.iter().find_map(|it|match it{Item::Decl(d) if path.last()==Some(&d.name)=>Some(d.span),_=>None}).unwrap_or(self.m.span),format!("{} serial selections: {}; {} named paths at threshold or deeper in {}; review timing or independent decoding",path.len(),path.join(" -> "),paths.len(),self.m.name)))
        }
        for ((signal, domain, low, async_reset, start), destinations) in &self.dist.reset_groups {
            let check = if *async_reset {
                "asynchronous, check recovery/removal and release"
            } else {
                "synchronous, check setup/hold"
            };
            let polarity = if *low { "active-low" } else { "active-high" };
            let names = destinations.iter().cloned().collect::<Vec<_>>().join(", ");
            self.review.diagnostics.push(Diagnostic::new("W_RESET_FORCE",Span{start:*start,end:*start+1},format!("{}: {signal} -> target count {} [{}] {domain} bypasses synchronization ({polarity}, {check})",self.m.name,destinations.len(),names)));
        }
        for chain in self.syncs.values_mut() {
            chain.info.source_net = replace_identifiers(&chain.info.source_net, &names);
        }
        for event in &mut self.event_info {
            event.source = replace_identifiers(&event.source, &names);
        }
        for gate in &mut self.gate_info {
            gate.enable = replace_identifiers(&gate.enable, &names);
        }
        for instance in &mut self.instances {
            for pin in &mut instance.pins {
                pin.connection = replace_identifiers(&pin.connection, &names);
            }
        }
        for c in &mut self.crossings {
            c.guards = c
                .guards
                .iter()
                .map(|x| replace_identifiers(x, &names))
                .collect();
        }
        let mut rtl = format!(
            "module {}(\n{}\n);\n",
            self.m.name,
            vports
                .iter()
                .map(|p| format!("    {p}"))
                .collect::<Vec<_>>()
                .join(",\n")
        );
        for x in self
            .dec
            .iter()
            .chain(self.assign.iter())
            .chain(self.seq.iter())
        {
            rtl.push_str(&indent(x.lines().map(str::to_string).collect()).join("\n"));
            rtl.push('\n');
        }
        rtl.push_str("endmodule\n\n");
        Ok((intent::wrap(&replace_identifiers(&rtl, &names)), sig))
    }
}
fn bin_width(op: &str, a: usize, b: usize) -> usize {
    match op {
        "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||" => 1,
        "<<" | ">>" => a,
        _ => a.max(b),
    }
}
fn clock_sensitivity(d: &Domain) -> Result<String> {
    match d {
        Domain::Clock(e, n) => Ok(format!("{e} {n}")),
        _ => Err(Diagnostic::new(
            "CLOCK",
            Span::default(),
            "no clock for sequential process",
        )),
    }
}
fn indent(v: Vec<String>) -> Vec<String> {
    v.into_iter().map(|s| format!("    {s}")).collect()
}
fn sequential(sense: &str, lines: Vec<String>) -> String {
    format!("always @({sense}) begin\n{}\nend", indent(lines).join("\n"))
}
fn map_domain(
    d: &Option<Domain>,
    clocks: &BTreeMap<String, String>,
    sp: Span,
) -> Result<Option<Domain>> {
    match d {
        None => Ok(None),
        Some(Domain::Clock(e, c)) => Ok(Some(Domain::Clock(
            *e,
            clocks.get(c).cloned().ok_or_else(|| {
                Diagnostic::new(
                    "PIN_DOMAIN",
                    sp,
                    format!("formal clock {c} is not mapped to an input/output clock pin"),
                )
            })?,
        ))),
        Some(Domain::Async(s)) => Ok(Some(Domain::Async(s.clone()))),
    }
}
fn replace_identifiers(s: &str, names: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            word.push(c)
        } else {
            if !word.is_empty() {
                out.push_str(names.get(&word).map(String::as_str).unwrap_or(&word));
                word.clear()
            }
            out.push(c)
        }
    }
    if !word.is_empty() {
        out.push_str(names.get(&word).map(String::as_str).unwrap_or(&word))
    }
    out
}
