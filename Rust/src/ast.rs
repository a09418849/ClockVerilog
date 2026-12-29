use std::fmt;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}
impl Span {
    pub fn join(self, b: Span) -> Span {
        Span {
            start: self.start.min(b.start),
            end: self.end.max(b.end),
        }
    }
}
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub help: Option<String>,
    pub additional: Vec<Diagnostic>,
    pub sites: Vec<(Span, String)>,
    pub related: Option<(Span, String)>,
}
pub type Result<T> = std::result::Result<T, Diagnostic>;
impl Diagnostic {
    pub fn new(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Self {
            code,
            span,
            message: message.into(),
            help: None,
            additional: vec![],
            sites: vec![],
            related: None,
        }
    }
    pub fn help(mut self, help: impl Into<String>) -> Self {
        let h = help.into();
        if let Some(v) = self.help.as_mut() {
            if v.lines().count() < 3 {
                v.push('\n');
                v.push_str(&h)
            }
        } else {
            self.help = Some(h)
        }
        self
    }
    pub fn related(mut self, sp: Span, msg: impl Into<String>) -> Self {
        self.related = Some((sp, msg.into()));
        self
    }
    pub fn render(&self, file: &str, source: &str) -> String {
        self.render_mapped(&|span| (file, source, span))
    }

    pub fn render_mapped<'a>(&self, locate: &impl Fn(Span) -> (&'a str, &'a str, Span)) -> String {
        let mut msg = self.to_string();
        let mut show = |span, mark: char, label: &str| {
            let (file, source, local) = locate(span);
            let bytes = source.as_bytes();
            let start = local.start.min(bytes.len());
            let line = bytes[..start].iter().filter(|&&b| b == 10).count() + 1;
            let begin = bytes[..start]
                .iter()
                .rposition(|&b| b == 10)
                .map_or(0, |i| i + 1);
            let end = bytes[start..]
                .iter()
                .position(|&b| b == 10)
                .map_or(bytes.len(), |i| start + i);
            let col = start - begin;
            let len = local.end.min(end).saturating_sub(start).max(1);
            msg.push_str(&format!(
                "\n --> {file}:{line}:{}\n  |\n{line} | {}\n  | {}{}",
                col + 1,
                String::from_utf8_lossy(&bytes[begin..end]),
                " ".repeat(col),
                mark.to_string().repeat(len)
            ));
            if !label.is_empty() {
                msg.push(' ');
                msg.push_str(label);
            }
        };
        if self.sites.is_empty() {
            show(self.span, '^', "");
        }
        for (span, label) in &self.sites {
            show(*span, '^', label);
        }
        if let Some((span, label)) = &self.related {
            show(*span, '-', label);
        }
        if let Some(h) = &self.help {
            for tip in h.lines().take(3) {
                msg.push_str(&format!("\n  = help: {tip}"));
            }
        }
        for diagnostic in &self.additional {
            msg.push('\n');
            msg.push_str(&diagnostic.render_mapped(locate));
        }
        msg
    }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level = if self.code.starts_with("W_") {
            "warning"
        } else {
            "error"
        };
        write!(f, "{level}[{}]: {}", self.code, self.message)
    }
}
impl std::error::Error for Diagnostic {}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Expr {
    pub k: ExprKind,
    pub span: Span,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExprKind {
    Id(String),
    Lit(String),
    Group(Box<Expr>),
    Member(Box<Expr>, String),
    Method(Box<Expr>, String, Vec<Expr>),
    Call(String, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Slice(Box<Expr>, Box<Expr>, Box<Expr>),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    All,
    Repeat(Box<Expr>, Box<Expr>),
    Concat(Vec<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
}
impl Expr {
    pub fn id(&self) -> Option<&str> {
        if let ExprKind::Id(n) = &self.k {
            Some(n)
        } else {
            None
        }
    }
    pub fn ungroup(&self) -> &Expr {
        if let ExprKind::Group(x) = &self.k {
            x.ungroup()
        } else {
            self
        }
    }
    pub fn repr(&self) -> String {
        use ExprKind::*;
        match &self.k {
            Id(n) | Lit(n) => n.clone(),
            Group(x) => format!("({})", x.repr()),
            Member(x, m) => format!("{}.{m}", x.repr()),
            Method(x, m, a) => format!(
                "{}.{m}({})",
                x.repr(),
                a.iter().map(Expr::repr).collect::<Vec<_>>().join(",")
            ),
            Call(n, a) => format!(
                "{n}({})",
                a.iter().map(Expr::repr).collect::<Vec<_>>().join(",")
            ),
            Index(x, i) => format!("{}[{}]", x.repr(), i.repr()),
            Slice(x, h, l) => format!("{}[{}:{}]", x.repr(), h.repr(), l.repr()),
            Unary(op, x) => format!("{op}{}", x.repr()),
            Binary(op, l, r) => format!("{} {op} {}", l.repr(), r.repr()),
            All => ":".into(),
            Repeat(n, x) => format!("{{{}{{{}}}}}", n.repr(), x.repr()),
            Concat(a) => format!(
                "{{{}}}",
                a.iter().map(Expr::repr).collect::<Vec<_>>().join(",")
            ),
            Ternary(c, t, f) => format!("{} ? {} : {}", c.repr(), t.repr(), f.repr()),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Edge {
    Pos,
    Neg,
}
impl fmt::Display for Edge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if *self == Edge::Pos {
            "posedge"
        } else {
            "negedge"
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Domain {
    Clock(Edge, String),
    Async(String),
}
impl fmt::Display for Domain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clock(e, c) => write!(f, "@({e} {c})"),
            Self::Async(n) => write!(f, "asynchronous({n})"),
        }
    }
}
#[derive(Debug, Clone)]
pub struct ClockExpr {
    pub edge: Edge,
    pub clock: String,
    pub gate: Option<Expr>,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub struct Event {
    pub clock: ClockExpr,
    pub reset: Option<(Edge, String)>,
}
pub type Range = Option<(Expr, Expr)>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortKind {
    InClock,
    InReset,
    Input,
    Inout,
    Output,
    OutClock,
    OutReset,
}
#[derive(Debug, Clone)]
pub struct Port {
    pub forward: Option<String>,
    pub kind: PortKind,
    pub name: String,
    pub width: Range,
    pub event: Option<Event>,
    pub q: bool,
    pub span: Span,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclKind {
    Wire,
    WireReset,
    Reg,
    Parameter,
    Localparam,
}
#[derive(Debug, Clone)]
pub struct Decl {
    pub kind: DeclKind,
    pub name: String,
    pub width: Range,
    pub array: Option<Expr>,
    pub event: Option<Event>,
    pub rhs: Option<Expr>,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub enum StmtKind {
    Assign(Expr, Expr),
    If {
        cond: Expr,
        yes: Vec<Stmt>,
        no: Vec<Stmt>,
        yes_cdc: bool,
        no_cdc: bool,
    },
    Arrow {
        target: String,
        actions: Vec<Stmt>,
    },
}
#[derive(Debug, Clone)]
pub struct Stmt {
    pub k: StmtKind,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub struct State {
    pub name: String,
    pub code: String,
    pub stmts: Vec<Stmt>,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub enum DefaultState {
    Recover(String),
    DontCare,
    Block(Vec<Stmt>),
}
#[derive(Debug, Clone)]
pub struct Fsm {
    pub name: String,
    pub roots: Vec<Item>,
    pub reset: Option<(Expr, Stmt)>,
    pub cases: Vec<State>,
    pub default: DefaultState,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub enum Bind {
    Input(Expr),
    Output {
        kind: PortKind,
        name: String,
        width: Range,
        event: Option<Event>,
        span: Span,
    },
}
#[derive(Debug, Clone)]
pub struct Instance {
    pub overrides: Vec<(String, Expr)>,
    pub module: String,
    pub name: String,
    pub pins: Vec<(String, Bind)>,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub enum Item {
    Decl(Decl),
    Stmt(Stmt),
    FsmDecl(String, Event, Span),
    Fsm(Fsm),
    Instance(Instance),
}
#[derive(Debug, Clone)]
pub struct Module {
    pub name: String,
    pub ports: Vec<Port>,
    pub body: Vec<Item>,
    pub external: bool,
    pub span: Span,
}

impl Expr {
    pub fn children(&self) -> Vec<&Expr> {
        use ExprKind::*;
        match &self.k {
            Group(a) | Member(a, _) | Unary(_, a) => vec![a],
            Repeat(a, b) | Binary(_, a, b) | Index(a, b) => vec![a, b],
            Ternary(a, b, c) | Slice(a, b, c) => vec![a, b, c],
            Call(_, xs) | Concat(xs) => xs.iter().collect(),
            Method(a, _, xs) => std::iter::once(a.as_ref()).chain(xs.iter()).collect(),
            _ => vec![],
        }
    }
    pub fn ternary(&self) -> Option<Span> {
        if matches!(self.k, ExprKind::Ternary(..)) {
            Some(self.span)
        } else {
            self.children().into_iter().find_map(Self::ternary)
        }
    }
}
