//! Analysis before introducing any register or exception. No logic rewrites.
use super::*;

#[derive(Default)]
pub(super) struct Review {
    pub diagnostics: Vec<Diagnostic>,
    pub branches: BTreeMap<usize, (Diagnostic, bool)>,
    pub reads: Vec<Span>,
    pub sampled: Vec<(String, String)>,
    pub crossed: usize,
    pub masked: BTreeMap<String, Vec<Option<String>>>,
    pub taps: BTreeMap<String, (String, usize, usize, String, Span)>,
    pub notes: Vec<(Span, String)>,
}

pub(super) fn has_pipe(e: &Expr) -> bool {
    matches!(&e.k,ExprKind::Call(n,_) if n=="pip") || e.children().into_iter().any(has_pipe)
}

pub(super) fn complementary(e: &Expr, one: bool) -> bool {
    use ExprKind::*;
    let Binary(op, a, b) = &e.ungroup().k else {
        return false;
    };
    if op != if one { "||" } else { "&&" } {
        return false;
    }
    let negates = |a: &Expr, b: &Expr| matches!(&a.ungroup().k,Unary(o,t) if o=="!" && t.ungroup().repr()==b.ungroup().repr());
    negates(a, b) || negates(b, a)
}

impl Compiler {
    // This read-only pass never emits RTL or charges a load. Invalid operands
    // still receive the normal, more specific diagnostic during lowering.
    pub(super) fn natural(&self, e: &Expr) -> usize {
        use ExprKind::*;
        if let Some((table, _)) = self.lookup(e) {
            return table.width;
        }
        match &e.k {
            Id(_) | Member(..) => self.reference(e, true).map_or(0, |v| v.width),
            Lit(t) => consteval::literal(t, e.span).map_or(0, |v| v.0),
            Group(a) | Method(a, _, _) => self.natural(a),
            Call(n, v) if n == "pip" => v.first().map_or(0, |a| self.natural(a)),
            Call(..) => 32,
            Index(..) => 1,
            Slice(_, h, l) => self
                .num(h)
                .unwrap_or(0)
                .saturating_sub(self.num(l).unwrap_or(0))
                .saturating_add(1),
            Unary(o, a) => unary_width(o, self.natural(a)),
            Binary(o, a, b) => bin_width(o, self.natural(a), self.natural(b)),
            Ternary(_, a, b) => self.natural(a).max(self.natural(b)),
            Repeat(n, a) => self.num(n).unwrap_or(0).saturating_mul(self.natural(a)),
            Concat(v) => v
                .iter()
                .fold(0usize, |w, a| w.saturating_add(self.natural(a))),
            All => 0,
        }
    }
    pub(super) fn contexts(&self, op: &str, a: &Expr, b: &Expr, w: usize) -> (usize, usize) {
        match op {
            "&&" | "||" => (0, 0),
            "<<" | ">>" => (w.max(self.natural(a)), 0),
            _ => {
                let outer = if matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
                    0
                } else {
                    w
                };
                let common = outer.max(self.natural(a)).max(self.natural(b));
                (common, common)
            }
        }
    }

    // A grouped expression and an ungrouped bypass can both become registers.
    // A plain narrow value is safe to delay and zero extend. A narrow operation
    // might lose a carry, shifted bits, or complemented high bits.
    pub(super) fn check_cut(&self, e: &Expr, v: &TypedStage, stage: usize, w: usize) -> Result<()> {
        let sensitive = Self::sensitive(e);
        if sensitive && !v.v.constant && v.stage < stage && v.v.width < w {
            return Err(Diagnostic::new(
                "PIP_WIDTH",
                e.span,
                format!(
                    "pipeline cut at stage {} would evaluate {} at {} bits in a {w}-bit context",
                    v.stage + 1,
                    e.repr(),
                    v.v.width
                ),
            )
            .help("zero-extend operands before the operation to preserve high bits")
            .help("for intentional truncation, compute in an explicitly narrow wire before pip")
            .help("keep the same cut parentheses and align valid separately"));
        }
        Ok(())
    }
    fn sensitive(e: &Expr) -> bool {
        use ExprKind::*;
        match &e.ungroup().k {
            Binary(op, a, b) if matches!(op.as_str(), "&" | "|" | "^") => {
                Self::sensitive(a) || Self::sensitive(b)
            }
            Binary(op, ..) => matches!(op.as_str(), "+" | "-" | "*" | "<<" | ">>" | "/" | "%"),
            Unary(op, _) => matches!(op.as_str(), "~" | "-"),
            Ternary(_, a, b) => Self::sensitive(a) || Self::sensitive(b),
            _ => false,
        }
    }
    pub(super) fn check_vector(&mut self, v: &Value, sp: Span, compare: bool) -> Result<()> {
        if v.width < 2 || self.review.taps.is_empty() {
            return Ok(());
        }
        let lanes = self
            .review
            .masked
            .get(&v.text)
            .cloned()
            .unwrap_or_else(|| self.origins(v));
        let taps = lanes
            .iter()
            .flatten()
            .filter_map(|n| self.review.taps.get(n))
            .collect::<Vec<_>>();
        if taps.len() < 2 {
            return Ok(());
        }
        let bus = &taps[0].0;
        if taps.iter().any(|t| &t.0 != bus) {
            return Ok(());
        }
        let ids = taps.iter().map(|t| t.1).collect::<BTreeSet<_>>();
        if ids.len() < 2 || taps.iter().all(|t| t.2 == taps[0].2) {
            return Ok(());
        }
        let full = ids.len() == v.width && self.syms.get(bus).is_some_and(|s| s.width == v.width);
        let error = full && compare;
        let mut issue=Diagnostic::new(if error{"CDC_VECTOR_STAGE"}else{"W_CDC_VECTOR_STAGE"},sp,
            format!("{bus} recombines different synchronizer taps in {}. The word can mix samples from different cycles",v.domain.as_ref().map(ToString::to_string).unwrap_or_default()))
            .help("use the same tap for every pointer bit and review Gray encoding, skew and reset")
            .help("keep unrelated status decisions separate");
        for (name, bit, depth, group, span) in taps {
            issue.sites.push((
                *span,
                format!("{name}[{bit}] uses stage {depth}, group {group}"),
            ));
        }
        if error {
            return Err(issue);
        }
        self.review.diagnostics.push(issue);
        Ok(())
    }
}

// Only split generated expression whitespace. Preserve strings, comments,
// attributes, directives and tokens, including escaped identifiers.
pub(super) fn wrap(rtl: &str) -> String {
    let mut out = String::new();
    for line in rtl.lines() {
        let mut rest = line;
        if line.is_ascii()
            && !line.contains(['"', '\\'])
            && !line.contains("//")
            && !line.contains("/*")
        {
            while rest.len() > 128 {
                let Some(at) = rest[..124].rfind(' ').filter(|i| *i > 16) else {
                    break;
                };
                out.push_str(&rest[..at]);
                out.push_str("\n        ");
                rest = &rest[at + 1..];
            }
        }
        out.push_str(rest);
        out.push('\n');
    }
    out
}

impl Compiler {
    pub(super) fn review_reset(&mut self, e: &Expr, ev: &RegEvent, target: &str) {
        use ExprKind::*;
        let (base, low) = match &e.ungroup().k {
            Unary(op, v) if op == "!" => (v.ungroup(), true),
            _ => (e.ungroup(), false),
        };
        let Method(src, name, args) = &sync_base(base).k else {
            return;
        };
        if name != "sync"
            || !src
                .id()
                .and_then(|n| self.syms.get(n))
                .is_some_and(|s| s.kind == Kind::Reset)
        {
            return;
        }
        let stages = args
            .first()
            .and_then(|v| self.num(v).ok())
            .unwrap_or(self.opts.sync_min);
        let description = format!(
            "{} -> {target} at {}, active {}, tap {stages}, {}. Raw reset needs destination edges.",
            base.repr(),
            ev.domain,
            if low { "low" } else { "high" },
            if ev.reset.is_some() {
                "asynchronous pin driven by sampled reset"
            } else {
                "synchronous guard"
            }
        );
        self.review.notes.push((e.span, description.clone()));
        self.review.sampled.push((self.m.name.clone(), description));
    }
    pub(super) fn finish_review(&mut self, names: &BTreeMap<String, String>) {
        for (_, (diag, used)) in std::mem::take(&mut self.review.branches) {
            if !used {
                self.review.diagnostics.push(diag);
            }
        }
        let mut seen = HashSet::new();
        for diagnostic in &mut self.review.diagnostics {
            diagnostic.message = replace_identifiers(&diagnostic.message, names);
        }
        self.review
            .diagnostics
            .retain(|w| seen.insert((w.code, w.span, w.message.clone())));
        for (_, note) in &mut self.review.notes {
            *note = replace_identifiers(note, names);
        }
    }
    // Limit advice to a recognizable structural pattern. Never infer an
    // interface protocol from signal names or change the transition.
    pub(super) fn review_fsm(&mut self) {
        use ExprKind::*;
        fn mentions(e: &Expr, name: &str) -> bool {
            e.id() == Some(name) || e.children().iter().any(|c| mentions(c, name))
        }
        fn depends(
            e: &Expr,
            n: &str,
            w: &BTreeMap<&str, &Expr>,
            seen: &mut BTreeSet<String>,
        ) -> bool {
            if let Some(id) = e.id() {
                return id == n
                    || (seen.insert(id.into())
                        && w.get(id).is_some_and(|rhs| depends(rhs, n, w, seen)));
            }
            e.children().iter().any(|x| depends(x, n, w, seen))
        }
        fn transitions<'a>(ss: &'a [Stmt], out: &mut Vec<(&'a Expr, &'a str)>) {
            for s in ss {
                if let StmtKind::If { cond, yes, no, .. } = &s.k {
                    for t in yes {
                        if let StmtKind::Arrow { target, .. } = &t.k {
                            out.push((cond, target));
                        }
                    }
                    transitions(yes, out);
                    transitions(no, out);
                }
            }
        }
        let mut wires = BTreeMap::new();
        let mut captures = vec![];
        for item in &self.m.body {
            if let Item::Stmt(Stmt {
                k: StmtKind::If { cond, yes, .. },
                ..
            }) = item
            {
                for s in yes {
                    if let StmtKind::Assign(lhs, rhs) = &s.k {
                        if let Ok(t) = self.target(lhs) {
                            if self.syms[&t.name].width > 1 && self.num(rhs).is_err() {
                                captures.push((cond, t.name));
                            }
                        }
                    }
                }
            }
            let items = if let Item::Fsm(f) = item {
                &f.roots[..]
            } else {
                std::slice::from_ref(item)
            };
            for i in items {
                if let Item::Decl(Decl {
                    name,
                    rhs: Some(expr),
                    kind: DeclKind::Wire,
                    ..
                }) = i
                {
                    wires.insert(name.as_str(), expr);
                }
            }
        }
        for item in &self.m.body {
            let Item::Fsm(f) = item else { continue };
            let mut trans = vec![];
            for case in &f.cases {
                transitions(&case.stmts, &mut trans);
            }
            for (cond, state) in trans {
                let Some(valid) = cond.id() else { continue };
                for (accept, reg) in &captures {
                    if accept.id() == Some(valid)
                        || !depends(accept, valid, &wires, &mut BTreeSet::new())
                    {
                        continue;
                    }
                    let used = wires.values().any(|expr| {
                        if let Ternary(c, a, _) = &expr.ungroup().k {
                            return mentions(a, reg)
                                && depends(c, state, &wires, &mut BTreeSet::new());
                        }
                        false
                    });
                    if used {
                        self.review.diagnostics.push(Diagnostic::new("W_FSM_CAPTURE",cond.span,format!("{} enters {state} on {valid} but {reg} is captured under {}",f.name,accept.repr())).related(accept.span,"payload capture condition").help("check stalls. Use one acceptance event if the transition requires fresh data"));
                    }
                }
            }
        }
    }
}

/// A conditional increment is only a candidate for simplification when all
/// uses, including intermediate wires, end under the same positive guard.
impl Compiler {
    pub(super) fn guarded_steps(&mut self) {
        use ExprKind::*;
        fn uses(e: &Expr, names: &BTreeSet<String>) -> bool {
            e.id().is_some_and(|n| names.contains(n))
                || e.children().into_iter().any(|e| uses(e, names))
        }
        fn protected(
            s: &Stmt,
            guard: &str,
            on: bool,
            names: &BTreeSet<String>,
            count: &mut usize,
        ) -> bool {
            match &s.k {
                StmtKind::Assign(lhs, rhs) => {
                    if uses(lhs, names) {
                        return false;
                    }
                    if uses(rhs, names) {
                        *count += 1;
                        return on;
                    }
                    true
                }
                StmtKind::If { cond, yes, no, .. } => {
                    !uses(cond, names)
                        && yes.iter().all(|t| {
                            protected(
                                t,
                                guard,
                                on || cond.ungroup().id() == Some(guard),
                                names,
                                count,
                            )
                        })
                        && no.iter().all(|t| protected(t, guard, on, names, count))
                }
                _ => false,
            }
        }
        if self
            .m
            .body
            .iter()
            .any(|it| matches!(it, Item::Instance(_) | Item::Fsm(_)))
        {
            return;
        }
        for (i, it) in self.m.body.iter().enumerate() {
            let Item::Decl(Decl {
                kind: DeclKind::Wire,
                rhs: Some(e),
                name,
                ..
            }) = it
            else {
                continue;
            };
            let Binary(op, _, inc) = &e.ungroup().k else {
                continue;
            };
            let Ternary(ctrl, one, zero) = &inc.ungroup().k else {
                continue;
            };
            let Some(guard) = ctrl.id() else { continue };
            if op != "+"
                || self.num(one).ok() != Some(1)
                || self.num(zero).ok() != Some(0)
                || self.natural(one) != self.natural(zero)
            {
                continue;
            }
            let mut names = BTreeSet::from([name.clone()]);
            let mut count = 0;
            let safe = self.m.body[i + 1..].iter().all(|other| match other {
                Item::Decl(d) => {
                    if d.event
                        .as_ref()
                        .and_then(|ev| ev.clock.gate.as_ref())
                        .is_some_and(|g| uses(g, &names))
                    {
                        return false;
                    }
                    if d.rhs.as_ref().is_some_and(|rhs| uses(rhs, &names)) {
                        if d.kind != DeclKind::Wire {
                            return false;
                        }
                        names.insert(d.name.clone());
                    }
                    true
                }
                Item::Stmt(s) => protected(s, guard, false, &names, &mut count),
                _ => false,
            });
            if safe && count > 0 && !self.m.ports.iter().any(|p| names.contains(&p.name)) {
                self.review.diagnostics.push(Diagnostic::new("W_GUARDED_STEP",inc.span,format!("{name} selects an increment with {guard}. All {count} observed consumers are guarded by {guard}")).help("compare an unconditional increment of the same width. Keep the enable on the register and verify stalls and flags"));
            }
        }
    }
}
