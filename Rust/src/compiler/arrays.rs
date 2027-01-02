//! Ownership, constant lookup and address distribution for one-dimensional arrays.
use super::*;
impl Compiler {
    pub(super) fn pure_sync(&self, e: &Expr) -> bool {
        use ExprKind::*;
        match &e.ungroup().k {
            Method(src, m, _) => m == "sync" || (m == "group" && self.pure_sync(src)),
            Index(x, _) | Slice(x, _, _) => self.pure_sync(x),
            Concat(xs) => xs.len() == 1 && self.pure_sync(&xs[0]),
            Repeat(n, x) => self.num(n).ok() == Some(1) && self.pure_sync(x),
            _ => false,
        }
    }
    // Prove equal lanes only within equally aligned concatenations.
    pub(super) fn common_bits(&self, a: &Expr, b: &Expr) -> usize {
        use ExprKind::*;
        fn part(c: &Compiler, e: &Expr) -> Option<(usize, String)> {
            match &e.ungroup().k {
                Lit(t) => Some((consteval::literal(t, e.span).ok()?.0, t.clone())),
                Id(_) | Member(..) => {
                    let v = c.reference(e, false).ok()?;
                    Some((v.width, v.text))
                }
                Index(base, i) => Some((1, format!("{}[{}]", part(c, base)?.1, c.num(i).ok()?))),
                Slice(base, h, l) => Some((
                    c.num(h).ok()?.checked_sub(c.num(l).ok()?)? + 1,
                    format!(
                        "{}[{}:{}]",
                        part(c, base)?.1,
                        c.num(h).ok()?,
                        c.num(l).ok()?
                    ),
                )),
                _ => None,
            }
        }
        if let (Concat(xs), Concat(ys)) = (&a.ungroup().k, &b.ungroup().k) {
            let mut n = 0;
            for (x, y) in xs.iter().rev().zip(ys.iter().rev()) {
                match (part(self, x), part(self, y)) {
                    (Some((w, s)), Some((z, t))) if w == z => {
                        if s == t {
                            n += w
                        }
                    }
                    _ => break,
                }
            }
            return n;
        }
        0
    }
    pub(super) fn claim_words(&mut self, n: &str, s: &Stmt) -> Result<()> {
        let writes = self.writes(std::slice::from_ref(s), n)?;
        if writes.iter().any(|x| x.0.is_none()) || self.owners.contains_key(n) {
            return self.owner(n, s.span);
        }
        let owners = self.word_owners.entry(n.into()).or_default();
        let mut current = BTreeMap::new();
        for (word, _, _, sp) in writes {
            let i = word.unwrap();
            if let Some(first) = owners.get(&i) {
                return Err(Diagnostic::new(
                    "MULTIDRIVER",
                    sp,
                    format!("{n}[{i}] already has a driver in another conditional root"),
                )
                .related(*first, "first driver of this word")
                .help("merge writes to this word under one root and define priority")
                .help("use independent roots only for disjoint constant word indices"));
            }
            current.entry(i).or_insert(sp);
        }
        owners.extend(current);
        Ok(())
    }
    pub(super) fn read_bank(
        &mut self,
        s: &Symbol,
        a: &Value,
        hi: usize,
        lo: usize,
        span: Span,
    ) -> String {
        let aw = a.width;
        self.review.reads.push(span);
        self.review.notes.push((
            span,
            format!("{}: {} words, {aw} RTL selection levels", s.net, s.depth),
        ));
        if aw >= self.opts.mux_depth {
            self.review.diagnostics.push(Diagnostic::new("W_ARRAY_MUX_DEPTH",span,format!("{} dynamic read expands to {aw} RTL selection levels for {} words. Check the mapped implementation separately",s.net,s.depth)));
        }
        let mut layer: Vec<_> = (0..s.depth)
            .map(|i| Self::bank(&s.net, i, hi, lo, s.width))
            .collect();
        for (bit, origin) in self.origins(a).iter().enumerate().take(aw) {
            let sel = format!("(({} & {aw}'d{}) != {aw}'d0)", a.text, 1usize << bit);
            if let Some(src) = origin {
                self.consume(src, (hi - lo + 1) * (layer.len() / 2), span);
            }
            layer = layer
                .chunks_exact(2)
                .map(|pair| format!("({sel} ? {} : {})", pair[1], pair[0]))
                .collect();
        }
        layer.remove(0)
    }
    pub(super) fn lookup<'a>(&self, x: &'a Expr) -> Option<(Symbol, &'a Expr)> {
        if let ExprKind::Index(a, i) = &x.k {
            let s = self.syms.get(a.ungroup().id()?)?;
            if s.kind == Kind::Constant && s.depth > 0 {
                return Some((s.clone(), i));
            }
        }
        None
    }
    pub(super) fn table(&mut self, d: &Decl, size: &Expr, rhs: &Expr, w: usize) -> Result<()> {
        let depth = self.num(size)?;
        if !(2..=1024).contains(&depth) || !depth.is_power_of_two() || d.width.is_none() || w > 128
        {
            return Err(Diagnostic::new(
                "TABLE_SHAPE",
                d.span,
                "use 2..1024 power-of-two entries, each with an explicit width of 1..128 bits",
            ));
        }
        let ExprKind::Concat(items) = &rhs.ungroup().k else {
            return Err(Diagnostic::new(
                "TABLE_INIT",
                rhs.span,
                "expected a list of sized literals, highest index first",
            ));
        };
        if items.len() != depth {
            return Err(Diagnostic::new(
                "TABLE_INIT",
                rhs.span,
                format!("expected {depth} entries, found {}", items.len()),
            ));
        }
        let n = &d.name;
        let aw = depth.trailing_zeros() as usize;
        let index = if n == "cv_index" {
            "cv_table_index"
        } else {
            "cv_index"
        };
        let mut body = format!(
            "function {}{n};\n    input {}{index};\n    begin\n        case ({index})\n",
            bits(w),
            bits(aw)
        );
        for (i, item) in items.iter().rev().enumerate() {
            let ExprKind::Lit(t) = &item.ungroup().k else {
                return Err(Diagnostic::new(
                    "TABLE_INIT",
                    item.span,
                    "use a sized literal for each entry",
                ));
            };
            let (width, value, text) = consteval::literal(t, item.span)?;
            if w != width || value.is_none() || !t.contains('\'') {
                return Err(Diagnostic::new(
                    "TABLE_WIDTH",
                    item.span,
                    format!("entry {i} must be a known {w}-bit literal"),
                ));
            }
            body.push_str(&format!("            {aw}'d{i}: {n} = {text};\n"));
        }
        body.push_str(&format!(
            "            default: {n} = {w}'bx;\n        endcase\n    end\nendfunction"
        ));
        self.add(
            n,
            Symbol {
                kind: Kind::Constant,
                width: w,
                domain: None,
                net: n.clone(),
                depth,
                event: None,
            },
            d.span,
        )?;
        self.array_decls.insert(n.clone(), d.span);
        self.dec.push(body);
        if aw >= self.opts.mux_depth {
            self.review.diagnostics.push(Diagnostic::new("W_TABLE_DEPTH",d.span,format!("{n} has {depth} entries; address loads count lookup ports, check mapped fanout and delay")))
        }
        Ok(())
    }
}
