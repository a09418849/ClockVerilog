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
    // to the next real operator, register, top-level port.
    pub lanes: BTreeMap<String, Lanes>,
    pub consumers: BTreeMap<usize, String>,
    pub loads: BTreeMap<String, Vec<(usize, Span)>>,
    pub paths: BTreeMap<String, usize>,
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

    pub(super) fn classify(&self, root: &str) -> &'static str {
        if self.direct.iter().any(|r| r.source == root) {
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
        }
    }

    pub(super) fn finish_distribution(&mut self, names: &BTreeMap<String, String>) {
        for (k, v) in std::mem::take(&mut self.dist.loads) {
            self.dist
                .loads
                .entry(replace_identifiers(&k, names))
                .or_default()
                .extend(v);
        }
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

    pub(super) fn count_guard(
        &mut self,
        stmt: &Stmt,
        targets: &BTreeSet<String>,
        g: &str,
        span: Span,
    ) -> Result<()> {
        let (load, detail) = self.guarded_load(stmt, targets)?;
        self.dist.consumers.insert(span.start, detail);
        self.consume(g, load, span);
        Ok(())
    }

    // Return depth after the last explicit cut. Track the longest segment
    // separately so a deep input to pip does not disappear at the cut.
    fn segment(&self, e: &Expr, pipe: bool, max: &mut usize) -> usize {
        use ExprKind::*;
        let d = match &e.k {
            Id(n) => self.dist.paths.get(n).copied().unwrap_or(0),
            Method(_, m, _) if m == "sync" => 0,
            Call(m, args) if m == "pip" => args.first().map_or(0, |x| self.segment(x, true, max)),
            Group(x) if pipe => {
                self.segment(x, true, max);
                0
            }
            _ => {
                usize::from(matches!(&e.k, Unary(..) | Binary(..) | Ternary(..)))
                    + e.children()
                        .iter()
                        .map(|x| self.segment(x, pipe, max))
                        .max()
                        .unwrap_or(0)
            }
        };
        *max = (*max).max(d);
        d
    }
    pub(super) fn rhs_depth(&mut self, e: &Expr, name: &str) -> usize {
        let mut max = 0;
        let d = self.segment(e, false, &mut max);
        if max >= self.opts.logic_depth && (e.id().is_none() || !self.dist.paths.contains_key(name))
        {
            self.review.diagnostics.push(Diagnostic::new(
                "W_LOGIC_DEPTH",
                e.span,
                format!(
                    "{}.{} has up to {max} dependent RTL operations in one segment",
                    self.m.name, name
                ),
            ));
        }
        d
    }
    pub(super) fn logic_depth(&mut self, d: &Decl) {
        if let (DeclKind::Wire, Some(e)) = (d.kind, &d.rhs) {
            let depth = self.rhs_depth(e, &d.name);
            self.dist.paths.insert(d.name.clone(), depth);
        }
    }
    pub(super) fn check_fanin(&mut self, op: &str, n: usize, sp: Span) {
        if n >= self.opts.fanin {
            self.review.diagnostics.push(Diagnostic::new(
                "W_FANIN",
                sp,
                format!(
                    "{}: {op} reads {n} operand bits (review at {})",
                    self.m.name, self.opts.fanin
                ),
            ));
        }
    }
}
