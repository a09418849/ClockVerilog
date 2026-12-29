//! Pre-synthesis load budgets. No library delay or cell mapping is inferred here.
use super::*;

type ResetGroup = (String, String, bool, bool, usize);
type Lanes = Vec<Option<String>>;

#[derive(Debug, Clone)]
pub struct LoadEstimate {
    pub module: String,
    pub driver: String,
    pub category: &'static str,
    pub count: usize,
}

#[derive(Clone, Default)]
pub(super) struct Distribution {
    pub reset_groups: BTreeMap<ResetGroup, BTreeSet<String>>,
    // Wiring transforms have no input pins. Carry their LSB-first origin map
    // to the next real operator, register, top-level port or explicit buffer.
    pub lanes: BTreeMap<String, Lanes>,
    pub consumers: BTreeMap<usize, String>,
    pub loads: BTreeMap<String, Vec<(usize, Span)>>,
    pub groups: Vec<Branch>,
    // Auto-buffer inputs, bottom up. Each leaf feeds a set of RTL bits.
    leaves: BTreeMap<String, Vec<(String, Span)>>,
    serial: usize,
    pub paths: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct Branch {
    pub module: String,
    pub source: String,
    pub name: String,
    pub label: String,
    pub width: usize,
    pub loads: usize,
}

fn net(s: &str) -> &str {
    let mut x = s;
    loop {
        if x.starts_with('(') && x.ends_with(')') && !x[1..x.len() - 1].contains(") ") {
            x = &x[1..x.len() - 1];
        } else if x.starts_with('!') || x.starts_with('~') {
            x = &x[1..];
        } else {
            return x;
        }
    }
}

impl Compiler {
    pub(super) fn origins(&self, v: &Value) -> Lanes {
        let k = net(&v.text);
        if let Some(bits) = self.dist.lanes.get(k) {
            return bits.clone();
        }
        if v.constant
            || !k
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_$[]:".contains(c))
        {
            return vec![None; v.width];
        }
        (0..v.width)
            .map(|i| {
                Some(if v.width == 1 {
                    k.to_owned()
                } else {
                    format!("{k}[{i}]")
                })
            })
            .collect()
    }

    pub(super) fn record_origin(&mut self, text: &str, source: &Value) {
        self.dist
            .lanes
            .insert(net(text).to_owned(), self.origins(source));
    }

    pub(super) fn alias(&mut self, name: &str, width: usize, v: &Value, sp: Span) {
        let mut lanes = self.origins(v);
        if lanes.iter().all(Option::is_none) {
            return;
        }
        lanes.resize(width, None);
        if self
            .m
            .ports
            .iter()
            .any(|p| p.kind == PortKind::Output && p.name == name)
        {
            for src in lanes.iter().flatten() {
                self.pin(src, 1, sp);
            }
        }
        self.dist.lanes.insert(name.to_owned(), lanes);
    }

    pub(super) fn operand(&mut self, v: &Value, span: Span) {
        for src in self.origins(v).iter().flatten() {
            self.pin(src, 1, span);
        }
    }

    fn pin(&mut self, key: &str, count: usize, span: Span) {
        if !key.is_empty() && !key.starts_with(|c: char| c.is_ascii_digit()) {
            self.dist
                .loads
                .entry(key.into())
                .or_default()
                .push((count, span));
        }
    }

    pub(super) fn consume(&mut self, src: &str, count: usize, span: Span) {
        let key = net(src);
        if let Some(bits) = self.dist.lanes.get(key).cloned() {
            for lane in bits.iter().flatten() {
                self.pin(lane, count, span);
            }
        } else {
            self.pin(key, count, span);
        }
    }

    pub(super) fn classify(&self, src: &str) -> (&'static str, String) {
        let mut root = src.split('[').next().unwrap_or(src);
        while let Some(b) = self.dist.groups.iter().find(|b| b.name == root) {
            root = net(&b.source);
        }
        let category = if root != src.split('[').next().unwrap_or(src) {
            "buffer"
        } else if self.syncs.values().any(|ch| {
            root.strip_prefix(&ch.info.prefix)
                .and_then(|s| s.strip_prefix('_'))
                .is_some_and(|s| s.parse::<usize>().is_ok())
        }) {
            "sync-Q"
        } else if self.direct.iter().any(|r| r.source == root) {
            "direct-reset"
        } else if self.syms.get(root).is_some_and(|s| s.kind == Kind::Reg) {
            "register-Q"
        } else if self
            .m
            .ports
            .iter()
            .any(|p| p.kind == PortKind::Input && p.name == root)
        {
            "input"
        } else {
            "logic"
        };
        (category, root.into())
    }

    pub(super) fn buffer(
        &mut self,
        src: &str,
        name: &str,
        width: usize,
        label: &str,
        span: Span,
    ) -> Result<()> {
        self.gen(name, span)?;
        self.dec.push(format!("wire {}{name};", bits(width)));
        let mut input = src.to_owned();
        if width > 1 && src.contains('[') {
            input = format!("cvsrc_{name}");
            self.gen(&input, span)?;
            self.dec.push(format!("wire {}{input};", bits(width)));
            self.assign.push(format!("assign {input} = {src};"));
        }
        for bit in 0..width {
            let suffix = if width == 1 {
                String::new()
            } else {
                format!("[{bit}]")
            };
            let inst = format!("cvbuf_{name}_{bit}");
            self.gen(&inst, span)?;
            let line = match &self.opts.buffer_cell {
                Some(cell) => format!("{cell} {inst} (.A({input}{suffix}), .Z({name}{suffix}));"),
                None => format!("buf {inst} ({name}{suffix}, {input}{suffix});"),
            };
            self.assign.push(line);
        }
        self.dist.groups.push(Branch {
            module: self.m.name.clone(),
            source: src.into(),
            name: name.into(),
            label: label.into(),
            width,
            loads: 0,
        });
        if width == 1 {
            self.consume(src, 1, span);
        } else {
            self.operand(&Value::data(src, width, None), span);
        }
        Ok(())
    }

    fn unique_branch(&mut self) -> String {
        self.dist.serial += 1;
        format!("__cv_branch_{}", self.dist.serial)
    }

    // Repeated control uses can share a root without replicating a synchronizer.
    pub(super) fn route(&mut self, src: &str, load: usize, span: Span) -> String {
        if !self.opts.auto_buffer {
            self.consume(src, load, span);
            return src.to_owned();
        }
        let leaf = self.unique_branch();
        self.dist
            .leaves
            .entry(src.into())
            .or_default()
            .push((leaf.clone(), span));
        self.consume(&leaf, load, span);
        leaf
    }

    pub(super) fn can_branch(&self, source: &Value, width: usize) -> bool {
        self.opts.auto_buffer
            && width > self.opts.branch.min(self.opts.fanout)
            && source.width == 1
            && !source.constant
            && source.kind != Kind::Reset
            && self.origins(source)[0].is_some()
    }

    // Repetition is wiring. Defer charging the branch until we know which
    // bits actually reach an operator or an output (a later slice can narrow it).
    pub(super) fn split_repeat(&mut self, src: &str, value: &mut Value, span: Span) {
        let cap = self.opts.branch.min(self.opts.fanout);
        let mut parts = vec![];
        let mut lanes = vec![];
        for lo in (0..value.width).step_by(cap) {
            let len = (value.width - lo).min(cap);
            let leaf = self.route(src, 0, span);
            parts.push(format!("{{{len}{{{leaf}}}}}"));
            lanes.extend((0..len).map(|_| Some(leaf.clone())));
        }
        parts.reverse();
        value.text = format!("{{{}}}", parts.join(", "));
        self.dist.lanes.insert(value.text.clone(), lanes);
    }

    // One mux per slice retains four-state ?: semantics. No new clock edges.
    fn select_parts(&mut self, src: &str, yes: &str, no: &str, width: usize, span: Span) -> String {
        let cap = self.opts.branch.min(self.opts.fanout);
        let mut parts = vec![];
        for lo in (0..width).step_by(cap) {
            let hi = (lo + cap).min(width) - 1;
            let sel = self.route(src, hi - lo + 1, span);
            parts.push(format!("({sel} ? {yes}[{hi}:{lo}] : {no}[{hi}:{lo}])"));
        }
        parts.reverse();
        format!("{{{}}}", parts.join(", "))
    }

    pub(super) fn split_select(
        &mut self,
        src: &str,
        yes: &Value,
        no: &Value,
        span: Span,
    ) -> Result<String> {
        let a = self.materialize(yes, span)?;
        let b = self.materialize(no, span)?;
        Ok(self.select_parts(src, &a, &b, yes.width, span))
    }

    pub(super) fn finish_distribution(&mut self, names: &BTreeMap<String, String>) -> Result<()> {
        let cap = self.opts.branch.min(self.opts.fanout);
        for (src, mut leaves) in std::mem::take(&mut self.dist.leaves) {
            while leaves.len() > cap {
                let mut parents = vec![];
                for chunk in leaves.chunks(cap) {
                    let parent = self.unique_branch();
                    for (name, span) in chunk {
                        self.buffer(&parent, name, 1, "auto", *span)?;
                    }
                    parents.push((parent, chunk[0].1));
                }
                leaves = parents;
            }
            for (name, span) in leaves {
                self.buffer(&src, &name, 1, "auto", span)?;
            }
        }
        for (k, v) in std::mem::take(&mut self.dist.loads) {
            self.dist
                .loads
                .entry(replace_identifiers(&k, names))
                .or_default()
                .extend(v);
        }
        for b in &mut self.dist.groups {
            b.source = replace_identifiers(&b.source, names);
            b.loads = (0..b.width)
                .map(|i| {
                    let k = if b.width == 1 {
                        b.name.clone()
                    } else {
                        format!("{}[{i}]", b.name)
                    };
                    self.dist
                        .loads
                        .get(&k)
                        .into_iter()
                        .flatten()
                        .map(|x| x.0)
                        .sum()
                })
                .max()
                .unwrap_or(0);
        }
        Ok(())
    }

    // Count the union of bit ranges written below a guard, separately per target.
    // A dynamic store reaches one decoder enable per word. Broadcast reaches all bits.
    fn guarded_load(&self, stmt: &Stmt, targets: &BTreeSet<String>) -> Result<(usize, String)> {
        fn collect(
            c: &Compiler,
            s: &Stmt,
            t: &BTreeSet<String>,
            ranges: &mut BTreeMap<String, Vec<(usize, usize)>>,
        ) -> Result<()> {
            match &s.k {
                StmtKind::Assign(l, _) => {
                    let dst = c.target(l)?;
                    if !t.contains(&dst.name) {
                        return Ok(());
                    }
                    let sym = &c.syms[&dst.name];
                    let r = ranges.entry(dst.name).or_default();
                    match dst.addr {
                        None => r.push((dst.lo, dst.hi)),
                        Some(a) if matches!(a.k, ExprKind::All) => {
                            r.push((0, sym.width * sym.depth - 1))
                        }
                        Some(a) => {
                            if let Ok(i) = c.num(&a) {
                                r.push((i * sym.width + dst.lo, i * sym.width + dst.hi))
                            } else {
                                r.push((0, sym.depth - 1))
                            }
                        }
                    }
                }
                StmtKind::If { yes, no, .. } => {
                    for a in yes.iter().chain(no) {
                        collect(c, a, t, ranges)?
                    }
                }
                StmtKind::Arrow { actions, .. } => {
                    for a in actions {
                        collect(c, a, t, ranges)?
                    }
                }
            }
            Ok(())
        }
        let mut ranges = BTreeMap::new();
        collect(self, stmt, targets, &mut ranges)?;
        let mut sum = 0;
        let mut breakdown = Vec::new();
        for (target, r) in &mut ranges {
            let before = sum;
            r.sort_unstable();
            let mut end = 0;
            for &(lo, hi) in r.iter() {
                sum += (hi + 1).saturating_sub(lo.max(end));
                end = end.max(hi + 1);
            }
            breakdown.push(format!("{target}={}", sum - before));
        }
        if let Some(scope) = &self.state_scope {
            let state = self.state_target();
            if targets.contains(&state) && self.targets(stmt)?.contains(&state) {
                sum += self.fsms[scope].width;
                breakdown.push(format!("{scope}_cur={}", self.fsms[scope].width));
            }
        }
        Ok((sum.max(1), breakdown.join(", ")))
    }

    // This routine only accepts the canonical nonblocking writes emitted by
    // body(). Nested branches, arrays, partial writes and CDC stay intact.
    // The case arm and priority remain in place. State is never duplicated.
    pub(super) fn split_actions(
        &mut self,
        g: &str,
        sp: Span,
        yes: &[String],
        no: &[String],
        cap: usize,
    ) -> Result<Option<Vec<String>>> {
        fn writes(lines: &[String]) -> Option<BTreeMap<&str, &str>> {
            let mut result = BTreeMap::new();
            for line in lines {
                let (lhs, rhs) = line.strip_suffix(';')?.split_once(" <= ")?;
                if result.insert(lhs, rhs).is_some() {
                    return None;
                }
            }
            Some(result)
        }
        let (Some(y), Some(n)) = (writes(yes), writes(no)) else {
            return Ok(None);
        };
        let targets: BTreeSet<_> = y.keys().chain(n.keys()).copied().collect();
        let scope = self.state_scope.as_ref().unwrap();
        let state = format!("{scope}_cur");
        let sw = self.fsms[scope].width;
        if targets.iter().any(|t| {
            *t != state
                && !self
                    .syms
                    .get(*t)
                    .is_some_and(|s| s.kind == Kind::Reg && s.depth == 0)
        }) {
            return Ok(None);
        }
        let mut lines = vec![];
        for t in targets {
            let w = if t == state { sw } else { self.syms[t].width };
            let mut arms = [
                y.get(t).copied().map(String::from),
                n.get(t).copied().map(String::from),
            ];
            let split = w > cap && t != state;
            if split {
                for expr in arms.iter_mut().flatten() {
                    let bus = self.unique_branch();
                    self.gen(&bus, sp)?;
                    self.dec.push(format!("wire {}{bus};", bits(w)));
                    self.assign.push(format!("assign {bus} = {expr};"));
                    *expr = bus;
                }
            }
            for lo in (0..w).step_by(if split { cap } else { w }) {
                let hi = if split { (lo + cap).min(w) - 1 } else { w - 1 };
                let suffix = if split {
                    format!("[{hi}:{lo}]")
                } else {
                    String::new()
                };
                let sel = self.route(g, hi - lo + 1, sp);
                let mut line = format!("if ({sel}) begin");
                if let Some(a) = &arms[0] {
                    line.push_str(&format!(" {t}{suffix} <= {a}{suffix};"));
                }
                if let Some(b) = &arms[1] {
                    line.push_str(&format!(" end else begin {t}{suffix} <= {b}{suffix};"));
                }
                line.push_str(" end");
                lines.push(line);
            }
        }
        Ok(Some(lines))
    }

    /// Split only plain, full-register updates. Freeze the RHS at the original
    /// destination width before slicing, so expression context and carry bits survive.
    pub(super) fn route_guard(
        &mut self,
        stmt: &Stmt,
        targets: &BTreeSet<String>,
        g: &str,
        span: Span,
        yes: &[String],
        no: &[String],
        cdc: bool,
    ) -> Result<Option<Vec<String>>> {
        let (load, detail) = self.guarded_load(stmt, targets)?;
        self.dist.consumers.insert(span.start, detail);
        if cdc {
            self.consume(g, load, span);
            return Ok(None);
        }
        let cap = self.opts.branch.min(self.opts.fanout);
        if !self.opts.auto_buffer {
            self.consume(g, load, span);
            return Ok(None);
        }
        if self.state_scope.is_some() {
            if load > cap {
                if let Some(split) = self.split_actions(g, span, yes, no, cap)? {
                    return Ok(Some(split));
                }
            }
            self.consume(g, load, span);
            return Ok(None);
        }
        let mut lines = vec![];
        let target = targets.first().unwrap();
        let rhs = |lines: &[String]| -> Option<String> {
            if lines.len() != 1 {
                return None;
            }
            Some(
                lines[0]
                    .strip_prefix(&format!("{target} <= "))?
                    .strip_suffix(';')?
                    .to_owned(),
            )
        };
        if load > cap
            && targets.len() == 1
            && rhs(yes).is_some()
            && (no.is_empty() || rhs(no).is_some())
            && self.syms[target].width == load
        {
            let mut buses = vec![];
            for expr in [rhs(yes), rhs(no)].into_iter().flatten() {
                let n = self.unique_branch();
                self.gen(&n, span)?;
                self.dec.push(format!("wire {}{n};", bits(load)));
                self.assign.push(format!("assign {n} = {expr};"));
                buses.push(n);
            }
            for lo in (0..load).step_by(cap) {
                let hi = (lo + cap).min(load) - 1;
                let sel = self.route(g, hi - lo + 1, span);
                let mut line =
                    format!("if ({sel}) {target}[{hi}:{lo}] <= {}[{hi}:{lo}];", buses[0]);
                if buses.len() == 2 {
                    line.push_str(&format!(
                        " else {target}[{hi}:{lo}] <= {}[{hi}:{lo}];",
                        buses[1]
                    ));
                }
                lines.push(line);
            }
        } else {
            let sel = self.route(g, load, span);
            lines.push(format!("if ({sel}) begin"));
            lines.extend(indent(yes.to_vec()));
            if !no.is_empty() {
                lines.push("end else begin".into());
                lines.extend(indent(no.to_vec()));
            }
            lines.push("end".into());
        }
        Ok(Some(lines))
    }

    pub(super) fn logic_depth(&mut self, d: &Decl) {
        fn depth(e: &Expr, paths: &BTreeMap<String, usize>) -> usize {
            use ExprKind::*;
            match &e.k {
                Id(n) => paths.get(n).copied().unwrap_or(0),
                Method(_, m, _) if m == "sync" => 0,
                Call(m, _) if m == "pip" => 0,
                _ => {
                    usize::from(matches!(&e.k, Unary(..) | Binary(..) | Ternary(..)))
                        + e.children()
                            .iter()
                            .map(|x| depth(x, paths))
                            .max()
                            .unwrap_or(0)
                }
            }
        }
        if let (DeclKind::Wire, Some(e)) = (d.kind, &d.rhs) {
            let n = depth(e, &self.dist.paths);
            self.dist.paths.insert(d.name.clone(), n);
            if n >= self.opts.logic_depth {
                self.warnings.push(format!(
                    "warning[W_LOGIC_DEPTH]: {}.{} has {n} dependent RTL operations",
                    self.m.name, d.name
                ));
            }
        }
    }
    pub(super) fn check_fanin(&mut self, op: &str, n: usize) {
        if n >= self.opts.fanin {
            self.warnings.push(format!(
                "warning[W_FANIN]: {}: {op} reads {n} operand bits (review at {})",
                self.m.name, self.opts.fanin
            ));
        }
    }
}
