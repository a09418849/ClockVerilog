//! Pre-synthesis load budgets. No library delay or cell mapping is inferred here.
use super::*;

#[derive(Clone, Default)]
pub(super) struct Distribution {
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
    pub(super) fn operand(&mut self, v: &Value, span: Span) {
        let key = net(&v.text);
        if !v.constant
            && !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_$[]:".contains(c))
        {
            self.consume(key, 1, span);
        }
    }

    pub(super) fn consume(&mut self, src: &str, count: usize, span: Span) {
        let key = net(src);
        if !key.is_empty() && !key.starts_with(|c: char| c.is_ascii_digit()) {
            self.dist
                .loads
                .entry(key.into())
                .or_default()
                .push((count, span));
        }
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
        self.consume(src, 1, span);
        Ok(())
    }

    fn unique_branch(&mut self) -> String {
        self.dist.serial += 1;
        format!("__cv_branch_{}", self.dist.serial)
    }

    // Repeated control uses can share a root without replicating a synchronizer.
    fn route(&mut self, src: &str, load: usize, span: Span) -> String {
        if !self.opts.auto_buffer || self.state_scope.is_some() {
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
            b.loads = self
                .dist
                .loads
                .get(&b.name)
                .into_iter()
                .flatten()
                .map(|x| x.0)
                .sum();
        }
        Ok(())
    }

    // Count the union of bit ranges written below a guard, separately per target.
    // A dynamic store reaches one decoder enable per word. Broadcast reaches all bits.
    fn guarded_load(&self, stmt: &Stmt, targets: &BTreeSet<String>) -> Result<usize> {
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
        for r in ranges.values_mut() {
            r.sort_unstable();
            let mut end = 0;
            for &(lo, hi) in r.iter() {
                sum += (hi + 1).saturating_sub(lo.max(end));
                end = end.max(hi + 1);
            }
        }
        Ok(sum.max(1))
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
        let load = self.guarded_load(stmt, targets)?;
        if cdc || self.state_scope.is_some() {
            self.consume(g, load, span);
            return Ok(None);
        }
        let cap = self.opts.branch.min(self.opts.fanout);
        if !self.opts.auto_buffer {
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
