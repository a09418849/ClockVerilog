//! Resolve overrides before checking ports, CDC, loads and hierarchy.
//! The generated Verilog contains only checked, frozen specializations.
use super::*;

type Key = (String, BTreeMap<String, u128>);
struct Context<'a> {
    issues: &'a mut Vec<Diagnostic>,
    templates: &'a BTreeMap<String, Module>,
    options: &'a Options,
    active: BTreeSet<String>,
    cache: BTreeMap<Key, String>,
    output: BTreeMap<String, Module>,
}
impl Context<'_> {
    fn build(&mut self, key: Key, span: Span) -> Result<String> {
        if self.active.contains(&key.0) {
            return Err(Diagnostic::new(
                "INSTANCE_CYCLE",
                span,
                format!("recursive instance of {}", key.0),
            ));
        }
        if let Some(n) = self.cache.get(&key) {
            return Ok(n.clone());
        }
        let mut m = self
            .templates
            .get(&key.0)
            .ok_or_else(|| {
                Diagnostic::new("INSTANCE_MODULE", span, format!("unknown module {}", key.0))
            })?
            .clone();
        if !key.1.is_empty() {
            if m.external {
                return Err(Diagnostic::new(
                    "PARAMETER",
                    span,
                    "extern signatures must have fixed widths",
                ));
            }
            if self.cache.len() > 4096 {
                return Err(Diagnostic::new(
                    "PARAMETER",
                    span,
                    "too many module specializations",
                ));
            }
            let mut id = self.cache.len();
            loop {
                let name = format!("{}__cv_{id}", key.0);
                if !self.templates.contains_key(&name) && !self.output.contains_key(&name) {
                    m.name = name;
                    break;
                }
                id += 1;
            }
            for (n, value) in &key.1 {
                let parameter = m
                    .body
                    .iter_mut()
                    .find_map(|x| match x {
                        Item::Decl(d) if d.kind == DeclKind::Parameter && d.name == *n => Some(d),
                        _ => None,
                    })
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "PARAMETER",
                            span,
                            format!("{} has no overridable parameter {n}", key.0),
                        )
                        .help("use a named parameter; localparam is private")
                    })?;
                parameter.rhs = Some(Expr {
                    k: ExprKind::Lit(format!("128'd{value}")),
                    span,
                });
            }
        }
        self.active.insert(key.0.clone());
        self.cache.insert(key.clone(), m.name.clone());
        let mut scope = Compiler::new(m.clone(), self.options.clone(), BTreeMap::new());
        // An invalid override must not suppress later instances or statements.
        // The ordinary lowering pass diagnoses unresolved parent constants.
        let resolved = scope.resolve_constants().is_ok();
        m.body.retain_mut(|item| {
            let Item::Instance(i) = item else { return true };
            if !resolved && !i.overrides.is_empty() {
                return false;
            }
            match self.child(i, &scope) {
                Ok(name) => {
                    i.module = name;
                    true
                }
                Err(e) => {
                    self.issues.push(e);
                    false
                }
            }
        });
        self.active.remove(&key.0);
        let name = m.name.clone();
        self.output.insert(name.clone(), m);
        Ok(name)
    }

    fn child(&mut self, i: &mut Instance, scope: &Compiler) -> Result<String> {
        let mut overrides = BTreeMap::new();
        for (n, x) in std::mem::take(&mut i.overrides) {
            let value = consteval::evaluate(&x, &scope.consts).map_err(|err| {
                err.help("use an unsigned compile-time expression from the parent module")
            })?;
            if overrides.insert(n.clone(), value).is_some() {
                return Err(Diagnostic::new(
                    "PARAMETER",
                    x.span,
                    format!("duplicate override of {n}"),
                ));
            }
        }
        self.build((i.module.clone(), overrides), i.span)
    }
}
pub(super) fn expand(
    names: &mut BTreeMap<String, Module>,
    order: &mut Vec<String>,
    options: &Options,
    issues: &mut Vec<Diagnostic>,
) -> Result<()> {
    let instances = names.values().flat_map(|m| m.body.iter()).filter_map(|it| {
        if let Item::Instance(i) = it {
            Some(i)
        } else {
            None
        }
    });
    if !instances.clone().any(|i| !i.overrides.is_empty()) {
        return Ok(());
    }
    let used: BTreeSet<_> = instances.map(|i| i.module.clone()).collect();
    let mut ctx = Context {
        issues,
        templates: names,
        options,
        active: BTreeSet::new(),
        cache: BTreeMap::new(),
        output: BTreeMap::new(),
    };
    for n in order.iter().filter(|n| !used.contains(*n)) {
        if let Err(e) = ctx.build((n.clone(), BTreeMap::new()), names[n].span) {
            ctx.issues.push(e);
        }
    }
    let seen: BTreeSet<_> = ctx.cache.keys().map(|k| k.0.clone()).collect();
    if let Some(n) = order
        .iter()
        .find(|n| ctx.issues.is_empty() && !seen.contains(*n))
    {
        ctx.issues.push(Diagnostic::new(
            "INSTANCE_CYCLE",
            names[n].span,
            format!("unreachable recursive hierarchy containing {n}"),
        ));
    }
    *order = ctx.output.keys().cloned().collect();
    *names = ctx.output;
    Ok(())
}
