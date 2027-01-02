use crate::ast::*;
use crate::lexer::{lex, Token};
pub fn parse(src: &str) -> Result<Vec<Module>> {
    let mut errors = Vec::new();
    let modules = recover(src, 0, &mut errors);
    if !errors.is_empty() {
        let mut first = errors.remove(0);
        first.additional = errors;
        return Err(first);
    }
    if modules.is_empty() {
        return Err(Diagnostic::new(
            "MODULE",
            Span::default(),
            "source contains no module",
        ));
    }
    Ok(modules)
}

pub fn recover(src: &str, offset: usize, errors: &mut Vec<Diagnostic>) -> Vec<Module> {
    let first = errors.len();
    let mut t = lex(src, errors);
    for e in &mut errors[first..] {
        e.span.start += offset;
        e.span.end += offset;
    }
    for token in &mut t {
        token.span.start += offset;
        token.span.end += offset;
    }
    let mut p = Parser { t, i: 0 };
    let mut mods = vec![];
    while p.peek() != "<EOF>" {
        let start = p.i;
        match p.module(errors) {
            Ok(m) => mods.push(m),
            Err(e) => {
                errors.push(e);
                p.i = start + 1;
                while !matches!(p.peek(), "module" | "extern" | "<EOF>") {
                    p.take();
                }
            }
        }
    }
    mods
}
struct Parser {
    t: Vec<Token>,
    i: usize,
}
impl Parser {
    fn peek(&self) -> &str {
        &self.t[self.i.min(self.t.len() - 1)].text
    }
    fn next(&self, k: usize) -> &str {
        &self.t[(self.i + k).min(self.t.len() - 1)].text
    }
    fn sp(&self) -> Span {
        self.t[self.i.min(self.t.len() - 1)].span
    }
    fn prev(&self) -> Span {
        self.t[self.i.saturating_sub(1)].span
    }
    fn take(&mut self) -> Token {
        let v = self.t[self.i.min(self.t.len() - 1)].clone();
        if self.i + 1 < self.t.len() {
            self.i += 1;
        }
        v
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.peek() == s {
            self.take();
            true
        } else {
            false
        }
    }
    fn need(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(Diagnostic::new(
                "SYNTAX",
                self.sp(),
                format!("expected {s:?}, found {:?}", self.peek()),
            ))
        }
    }
    fn is_id(s: &str) -> bool {
        s.as_bytes()
            .first()
            .map_or(false, |c| c.is_ascii_alphabetic() || *c == b'_')
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
    }
    fn name(&mut self) -> Result<String> {
        let x = self.take();
        if !Self::is_id(&x.text)
            || x.text.starts_with("__cv_")
            || [
                "endfsm",
                "if",
                "if_cdc",
                "else",
                "else_cdc",
                "begin",
                "end",
                "module",
                "endmodule",
                "case",
                "default",
                "statrst",
                "reg",
                "wire",
                "fsm",
                "input",
                "output",
                "inclk",
                "inrst",
                "inout",
                "outclk",
                "outrst",
                "setclk",
                "wirerst",
                "parameter",
                "localparam",
                "cdc",
                "always",
                "initial",
                "assign",
                "deassign",
                "force",
                "release",
                "posedge",
                "negedge",
                "or",
                "and",
                "not",
                "xor",
                "xnor",
                "nand",
                "nor",
                "buf",
                "bufif0",
                "bufif1",
                "notif0",
                "notif1",
                "tran",
                "tranif0",
                "tranif1",
                "rtran",
                "rtranif0",
                "rtranif1",
                "nmos",
                "pmos",
                "cmos",
                "rnmos",
                "rpmos",
                "rcmos",
                "pullup",
                "pulldown",
                "generate",
                "endgenerate",
                "genvar",
                "integer",
                "real",
                "realtime",
                "time",
                "signed",
                "unsigned",
                "tri",
                "tri0",
                "tri1",
                "triand",
                "trior",
                "wand",
                "wor",
                "supply0",
                "supply1",
                "task",
                "endtask",
                "function",
                "endfunction",
                "for",
                "while",
                "repeat",
                "forever",
                "wait",
                "disable",
                "fork",
                "join",
                "casex",
                "casez",
                "endcase",
                "specify",
                "endspecify",
                "specparam",
                "primitive",
                "endprimitive",
                "table",
                "endtable",
                "event",
            ]
            .contains(&x.text.as_str())
        {
            return Err(Diagnostic::new(
                "IDENTIFIER",
                x.span,
                format!("invalid or reserved identifier {:?}", x.text),
            ));
        }
        Ok(x.text)
    }
    fn range(&mut self) -> Result<Range> {
        if !self.eat("[") {
            return Ok(None);
        }
        let h = self.expr(0)?;
        self.need(":")?;
        let l = self.expr(0)?;
        self.need("]")?;
        Ok(Some((h, l)))
    }
    fn edge(&mut self) -> Result<Edge> {
        let t = self.take();
        match t.text.as_str() {
            "posedge" => Ok(Edge::Pos),
            "negedge" => Ok(Edge::Neg),
            _ => Err(Diagnostic::new(
                "CLOCK",
                t.span,
                "expected posedge or negedge",
            )),
        }
    }
    fn event(&mut self) -> Result<Event> {
        let s = self.sp();
        self.need("@")?;
        self.need("(")?;
        let edge = self.edge()?;
        let clock = self.name()?;
        let gate = if self.eat(".") {
            self.need("gt")?;
            self.need("(")?;
            let g = self.expr(0)?;
            self.need(")")?;
            Some(g)
        } else {
            None
        };
        let reset = if self.eat("or") {
            Some((self.edge()?, self.name()?))
        } else {
            None
        };
        self.need(")")?;
        Ok(Event {
            clock: ClockExpr {
                edge,
                clock,
                gate,
                span: s.join(self.prev()),
            },
            reset,
        })
    }
    fn opt_event(&mut self) -> Result<Option<Event>> {
        if self.peek() == "@" {
            Ok(Some(self.event()?))
        } else {
            Ok(None)
        }
    }
    fn args(&mut self) -> Result<Vec<Expr>> {
        self.need("(")?;
        let mut a = vec![];
        if self.peek() != ")" {
            loop {
                a.push(self.expr(0)?);
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.need(")")?;
        Ok(a)
    }
    fn prec(op: &str) -> Option<u8> {
        Some(match op {
            "||" => 1,
            "&&" => 2,
            "|" => 3,
            "^" => 4,
            "&" => 5,
            "==" | "!=" => 6,
            "<" | ">" | "<=" | ">=" => 7,
            "<<" | ">>" => 8,
            "+" | "-" => 9,
            "*" | "/" | "%" => 10,
            _ => return None,
        })
    }
    fn expr(&mut self, min: u8) -> Result<Expr> {
        let start = self.sp();
        let tok = self.take();
        let mut x = match tok.text.as_str() {
            "!" | "~" | "-" | "+" | "|" | "&" | "^" | "~|" | "~&" | "~^" | "^~" => Expr {
                k: ExprKind::Unary(tok.text, Box::new(self.expr(11)?)),
                span: start.join(self.prev()),
            },
            "(" => {
                let v = self.expr(0)?;
                self.need(")")?;
                Expr {
                    k: ExprKind::Group(Box::new(v)),
                    span: start.join(self.prev()),
                }
            }
            "{" => {
                let first = self.expr(0)?;
                let repeat = self.eat("{");
                let mut a = vec![if repeat { self.expr(0)? } else { first.clone() }];
                while self.eat(",") {
                    a.push(self.expr(0)?);
                }
                self.need("}")?;
                let k = if repeat {
                    self.need("}")?;
                    let value = if a.len() == 1 {
                        a.pop().unwrap()
                    } else {
                        Expr {
                            k: ExprKind::Concat(a),
                            span: start.join(self.prev()),
                        }
                    };
                    ExprKind::Repeat(Box::new(first), Box::new(value))
                } else {
                    ExprKind::Concat(a)
                };
                Expr {
                    k,
                    span: start.join(self.prev()),
                }
            }
            s if s
                .as_bytes()
                .first()
                .map_or(false, |b| b.is_ascii_digit() || *b == b'\'') =>
            {
                Expr {
                    k: ExprKind::Lit(tok.text),
                    span: start,
                }
            }
            s if Self::is_id(s) || s == "$clog2" => {
                if self.peek() == "(" {
                    let a = self.args()?;
                    Expr {
                        k: ExprKind::Call(tok.text, a),
                        span: start.join(self.prev()),
                    }
                } else {
                    Expr {
                        k: ExprKind::Id(tok.text),
                        span: start,
                    }
                }
            }
            _ => {
                return Err(Diagnostic::new(
                    "EXPR",
                    tok.span,
                    format!("expected expression, found {:?}", tok.text),
                ))
            }
        };
        loop {
            if self.eat(".") {
                let m = if self.eat("force") {
                    if self.peek() == "(" {
                        return Err(Diagnostic::new(
                            "RESET_FORCE",
                            self.sp(),
                            "force takes no arguments",
                        )
                        .help("write rst.force without parentheses"));
                    }
                    "force".into()
                } else {
                    self.name()?
                };
                if m == "sext" || m == "zext" {
                    return Err(Diagnostic::new(
                        "EXTENSION",
                        self.prev(),
                        "use explicit bit concatenation",
                    )
                    .help("zero extension: {8'd0, x}")
                    .help("sign extension of an 8-bit x: {{8{x[7]}}, x}"));
                }
                if m == "arst" {
                    return Err(Diagnostic::new(
                        "REMOVED_PRIMITIVE",
                        self.prev(),
                        "use reset.sync(n) or a sampled FSM event",
                    ));
                }
                let k = if m == "group" {
                    self.need("(")?;
                    let arg = self.take();
                    let label = arg
                        .text
                        .strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or("");
                    if !Self::is_id(label) || label == "default" {
                        return Err(Diagnostic::new("GROUP_NAME",arg.span,"expected a quoted identifier, e.g. group(\"gp12\"); omit group for the default chain"));
                    }
                    self.need(")")?;
                    if !matches!(&x.k, ExprKind::Method(_, op, args) if op == "sync" && args.len() == 1)
                    {
                        return Err(Diagnostic::new("GROUP_SOURCE", start.join(self.prev()),
                            "only an explicit .sync(n) can be followed by .group(\"name\")")
                            .help("use plain data, wire or .q references directly")
                            .help("for independently sampled controls, write en.sync(3).group(\"east\") at the consumer"));
                    }
                    ExprKind::Method(
                        Box::new(x),
                        m,
                        vec![Expr {
                            k: ExprKind::Id(label.to_owned()),
                            span: arg.span,
                        }],
                    )
                } else if self.peek() == "(" {
                    ExprKind::Method(Box::new(x), m, self.args()?)
                } else if m == "sync" || m == "force" {
                    ExprKind::Method(Box::new(x), m, vec![])
                } else {
                    ExprKind::Member(Box::new(x), m)
                };
                x = Expr {
                    k,
                    span: start.join(self.prev()),
                };
            } else if self.eat("[") {
                let word = matches!(&x.k,ExprKind::Member(_,m) if m=="d"||m=="q");
                let invalid = |span| {
                    Diagnostic::new("ARRAY_SELECTOR", span, "invalid index or bit selector")
                        .help("use [address][hi:lo] for one array element")
                        .help("use .d[:][hi:lo] for all elements on write")
                        .help("use [hi:lo] for a packed bit range")
                };
                let a = if self.eat(":") {
                    if !word || self.peek() != "]" {
                        return Err(invalid(self.prev()));
                    }
                    Expr {
                        k: ExprKind::All,
                        span: self.prev(),
                    }
                } else {
                    self.expr(0).map_err(|err| {
                        if err.code == "EXPR" {
                            invalid(err.span)
                        } else {
                            err
                        }
                    })?
                };
                let k = if self.eat(":") {
                    let b = self.expr(0).map_err(|_| invalid(self.sp()))?;
                    ExprKind::Slice(Box::new(x), Box::new(a), Box::new(b))
                } else {
                    ExprKind::Index(Box::new(x), Box::new(a))
                };
                if !self.eat("]") {
                    return Err(invalid(self.sp()));
                }
                x = Expr {
                    k,
                    span: start.join(self.prev()),
                };
            } else if let Some(p) = Self::prec(self.peek()) {
                if p < min {
                    break;
                }
                let op = self.take().text;
                let y = self.expr(p + 1)?;
                x = Expr {
                    k: ExprKind::Binary(op, Box::new(x), Box::new(y)),
                    span: start.join(self.prev()),
                };
            } else if min == 0 && self.eat("?") {
                let a = self.expr(0)?;
                self.need(":")?;
                let b = self.expr(0)?;
                if let Some(sp) = x.ternary().or_else(|| a.ternary()).or_else(|| b.ternary()) {
                    return Err(Diagnostic::new(
                        "NESTED_TERNARY",
                        sp,
                        "nested conditional expression",
                    )
                    .related(start, "outer selection starts here")
                    .help("name independent combinational results with wires")
                    .help("use if / else for explicit sequential priority")
                    .help("check X/Z behavior before replacing a conditional expression"));
                }
                x = Expr {
                    k: ExprKind::Ternary(Box::new(x), Box::new(a), Box::new(b)),
                    span: start.join(self.prev()),
                };
            } else {
                break;
            }
        }
        Ok(x)
    }
    fn port(&mut self, ext: bool) -> Result<Port> {
        let s = self.take();
        let k = match s.text.as_str() {
            "inclk" => PortKind::InClock,
            "inrst" => PortKind::InReset,
            "input" => PortKind::Input,
            "inout" => PortKind::Inout,
            "output" => PortKind::Output,
            "outclk" => PortKind::OutClock,
            "outrst" => PortKind::OutReset,
            _ => {
                return Err(Diagnostic::new(
                    "PORT",
                    s.span,
                    format!("unknown port type {}", s.text),
                ))
            }
        };
        let width =
            if matches!(k, PortKind::Input | PortKind::Inout) || ext && k == PortKind::Output {
                self.range()?
            } else {
                None
            };
        let name = self.name()?;
        let forward = if !ext && k == PortKind::OutClock && self.eat("=") {
            Some(self.name()?)
        } else {
            None
        };
        let q = if k == PortKind::Output && self.eat(".") {
            self.need("q")?;
            true
        } else {
            false
        };
        let event = self.opt_event()?;
        self.need(";")?;
        if !ext
            && matches!(
                k,
                PortKind::Output | PortKind::OutClock | PortKind::OutReset
            )
            && event.is_some()
        {
            return Err(Diagnostic::new(
                "PORT_DOMAIN",
                s.span,
                "output domain is inherited from its definition",
            ));
        }
        if !ext && matches!(k, PortKind::Input | PortKind::Inout) && event.is_none() {
            return Err(Diagnostic::new(
                "INPUT_DOMAIN",
                s.span,
                "input/inout requires @(posedge clk)",
            )
            .help("write same-domain logic as a wire in its parent")
            .help("use the real sampling event at a module boundary"));
        }
        Ok(Port {
            forward,
            kind: k,
            name,
            width,
            event,
            q,
            span: s.span.join(self.prev()),
        })
    }
    fn decl(&mut self) -> Result<Decl> {
        let s = self.take();
        let kind = match s.text.as_str() {
            "reg" => DeclKind::Reg,
            "wire" => DeclKind::Wire,
            "wirerst" => DeclKind::WireReset,
            "parameter" => DeclKind::Parameter,
            "localparam" => DeclKind::Localparam,
            _ => return Err(Diagnostic::new("DECL", s.span, "expected declaration")),
        };
        if matches!(kind, DeclKind::Parameter | DeclKind::Localparam) {
            self.eat("int");
            self.eat("integer");
        }
        let width = self.range()?;
        let name = self.name()?;
        let array = if matches!(kind, DeclKind::Reg | DeclKind::Localparam) && self.eat("{") {
            let count = self.expr(0).map_err(|_| {
                Diagnostic::new("ARRAY_DEPTH", self.sp(), "expected a word count")
                    .help("declare reg [31:0] rf {32} @(posedge clk);")
            })?;
            if !self.eat("}") {
                return Err(Diagnostic::new(
                    "ARRAY_DEPTH",
                    self.sp(),
                    "expected a single word count followed by }",
                )
                .help("use {32} for 32 words"));
            }
            Some(count)
        } else {
            None
        };
        if self.peek() == "[" || self.peek() == "{" {
            if array.is_some() {
                return Err(Diagnostic::new(
                    "ARRAY_DIMENSION",
                    self.sp(),
                    "only one array dimension is supported",
                )
                .help("flatten the address into one index"));
            }
            let sp = self.sp();
            let count = if self.next(1) == "0" && self.next(2) == ":" {
                self.next(3)
                    .parse::<usize>()
                    .ok()
                    .and_then(|v| v.checked_add(1))
            } else {
                None
            };
            return Err(
                Diagnostic::new("ARRAY_DECL", sp, "declare the word count in braces")
                    .help(format!(
                        "write {name} {{{}}} after the packed width",
                        count.unwrap_or(32)
                    ))
                    .help("indices start at zero"),
            );
        }
        let event = self.opt_event()?;
        let rhs = if kind != DeclKind::Reg {
            self.need("=")?;
            Some(self.expr(0)?)
        } else {
            None
        };
        self.need(";")?;
        Ok(Decl {
            kind,
            name,
            width,
            array,
            event,
            rhs,
            span: s.span.join(self.prev()),
        })
    }
    fn actions(&mut self) -> Result<Vec<Stmt>> {
        if self.eat("begin") {
            let mut a = vec![];
            while self.peek() != "end" {
                if self.peek() == "<EOF>" {
                    return Err(Diagnostic::new("SYNTAX", self.sp(), "unterminated block"));
                }
                a.push(self.stmt()?);
            }
            self.need("end")?;
            Ok(a)
        } else {
            Ok(vec![self.stmt()?])
        }
    }
    fn block(&mut self) -> Result<Vec<Stmt>> {
        self.need("begin")?;
        let mut a = vec![];
        while self.peek() != "end" {
            if self.peek() == "<EOF>" {
                return Err(Diagnostic::new("SYNTAX", self.sp(), "unterminated block"));
            }
            a.push(self.stmt()?);
        }
        self.need("end")?;
        Ok(a)
    }
    fn stmt(&mut self) -> Result<Stmt> {
        let s = self.sp();
        let k = if self.peek() == "if" || self.peek() == "if_cdc" {
            let yes_cdc = self.take().text == "if_cdc";
            self.need("(")?;
            let cond = self.expr(0)?;
            self.need(")")?;
            if self.peek() == "cdc" {
                return Err(Diagnostic::new(
                    "CDC_SYNTAX",
                    self.sp(),
                    "use if_cdc, not postfix cdc",
                ));
            }
            let yes = self.actions()?;
            let no_cdc = self.eat("else_cdc");
            if no_cdc && self.peek() == "(" {
                return Err(
                    Diagnostic::new("CDC_SYNTAX", self.sp(), "else_cdc has no condition")
                        .help("use else if_cdc (condition) for a conditional crossing")
                        .help("use else_cdc begin ... end for the final branch"),
                );
            }
            let no = if no_cdc || self.eat("else") {
                self.actions()?
            } else {
                vec![]
            };
            StmtKind::If {
                cond,
                yes,
                no,
                yes_cdc,
                no_cdc,
            }
        } else if self.peek() == "else_cdc" {
            return Err(Diagnostic::new("CDC_SYNTAX",s,"else_cdc requires a preceding if or if_cdc")
                .help("use else_cdc for the final branch or else if_cdc (condition) for another conditional branch"));
        } else if self.eat("->") {
            let target = self.name()?;
            let actions = if self.eat(";") { vec![] } else { self.block()? };
            StmtKind::Arrow { target, actions }
        } else {
            let l = self.expr(0)?;
            self.need("=")?;
            let r = self.expr(0)?;
            self.need(";")?;
            StmtKind::Assign(l, r)
        };
        Ok(Stmt {
            k,
            span: s.join(self.prev()),
        })
    }
    fn fsm(&mut self, name: String, start: Span) -> Result<Fsm> {
        self.need("begin")?;
        let mut roots = vec![];
        let mut cases = vec![];
        let mut reset = None;
        let mut default = None;
        while self.peek() != "endfsm" {
            match self.peek() {
                "fsm" => {
                    return Err(Diagnostic::new("FSM_NESTED", self.sp(), "nested FSM")
                        .help("finish this FSM with endfsm before declaring another"))
                }
                "end" | "endmodule" | "<EOF>" => {
                    return Err(Diagnostic::new("FSM_END", self.sp(), "missing endfsm")
                        .related(start, "FSM starts here")
                        .help("close case bodies with end and the FSM with endfsm"))
                }
                "statrst" => {
                    self.take();
                    if reset.is_some() {
                        return Err(Diagnostic::new("FSM_RESET", self.sp(), "duplicate statrst"));
                    }
                    let c = self.expr(0)?;
                    let a = self.stmt()?;
                    if !matches!(&a.k, StmtKind::Arrow { .. }) {
                        return Err(Diagnostic::new(
                            "FSM_RESET",
                            a.span,
                            "statrst requires -> STATE",
                        ));
                    }
                    reset = Some((c, a));
                }
                "case" => {
                    let s = self.take().span;
                    let n = self.name()?;
                    self.need("(")?;
                    let code = self.take();
                    self.need(")")?;
                    let stmts = self.block()?;
                    cases.push(State {
                        name: n,
                        code: code.text,
                        stmts,
                        span: s.join(self.prev()),
                    })
                }
                "default" => {
                    self.take();
                    if default.is_some() {
                        return Err(Diagnostic::new(
                            "FSM_DEFAULT",
                            self.sp(),
                            "duplicate default",
                        ));
                    }
                    default = Some(if self.eat(":") {
                        let v = self.take();
                        self.need(";")?;
                        if v.text == "'x" {
                            DefaultState::DontCare
                        } else if Self::is_id(&v.text) {
                            DefaultState::Recover(v.text)
                        } else {
                            return Err(Diagnostic::new(
                                "FSM_DEFAULT",
                                v.span,
                                "expected state name or 'x",
                            ));
                        }
                    } else {
                        DefaultState::Block(self.block()?)
                    });
                }
                "wire" | "wirerst" | "localparam" => roots.push(Item::Decl(self.decl()?)),

                _ => roots.push(Item::Stmt(self.stmt()?)),
            }
        }
        self.need("endfsm")?;
        let default = default.ok_or_else(|| {
            Diagnostic::new(
                "FSM_DEFAULT",
                start,
                "FSM requires explicit default : STATE; or default : 'x;",
            )
        })?;
        Ok(Fsm {
            name,
            roots,
            reset,
            cases,
            default,
            span: start.join(self.prev()),
        })
    }
    fn instance(&mut self) -> Result<Instance> {
        let s = self.sp();
        let module = self.name()?;
        let mut overrides = Vec::new();
        if self.eat("#") {
            self.need("(")?;
            loop {
                self.need(".")?;
                let key = self.name()?;
                self.need("(")?;
                let value = self.expr(0)?;
                self.need(")")?;
                overrides.push((key, value));
                if !self.eat(",") {
                    break;
                }
            }
            self.need(")")?;
        }
        let name = self.name()?;
        self.need("(")?;
        let mut pins = vec![];
        if self.peek() != ")" {
            loop {
                self.need(".")?;
                let pin = self.name()?;
                self.need("(")?;
                let b = if matches!(self.peek(), "wire" | "setclk" | "wirerst") {
                    let k = self.take();
                    let kind = match k.text.as_str() {
                        "wire" => PortKind::Output,
                        "setclk" => PortKind::OutClock,
                        _ => PortKind::OutReset,
                    };
                    let width = if kind == PortKind::Output {
                        self.range()?
                    } else {
                        None
                    };
                    let name = self.name()?;
                    let event = self.opt_event()?;
                    Bind::Output {
                        kind,
                        name,
                        width,
                        event,
                        span: k.span.join(self.prev()),
                    }
                } else {
                    Bind::Input(self.expr(0)?)
                };
                self.need(")")?;
                pins.push((pin, b));
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.need(")")?;
        self.need(";")?;
        Ok(Instance {
            overrides,
            module,
            name,
            pins,
            span: s.join(self.prev()),
        })
    }
    fn module(&mut self, errors: &mut Vec<Diagnostic>) -> Result<Module> {
        let s = self.sp();
        let external = self.eat("extern");
        self.need("module")?;
        let name = self.name()?;
        self.need("(")?;
        let mut ports = vec![];
        while self.peek() != ")" {
            let start = self.i;
            match self.port(external) {
                Ok(port) => ports.push(port),
                Err(e) => {
                    self.i = start;
                    while !matches!(self.peek(), ";" | "module" | "endmodule" | "<EOF>") {
                        self.take();
                    }
                    if !self.eat(";") {
                        return Err(e);
                    }
                    errors.push(e);
                }
            }
        }
        self.need(")")?;
        self.need(";")?;
        let mut body = vec![];
        if !external {
            while self.peek() != "endmodule" {
                if matches!(self.peek(), "<EOF>" | "module" | "extern") {
                    errors.push(Diagnostic::new("SYNTAX", self.sp(), "missing endmodule"));
                    break;
                }
                let start = self.i;
                let checkpoint = body.len();
                let item = (|| -> Result<Item> {
                    Ok(match self.peek() {
                        "enum" | "struct" | "typedef" => {
                            return Err(Diagnostic::new(
                                "EXPLICIT_STORAGE",
                                self.sp(),
                                "declare hardware explicitly as wire or reg",
                            )
                            .help("use localparam for named values and slices for fields"))
                        }
                        "memory" | "grayptr" | "arst" => {
                            return Err(Diagnostic::new(
                                "REMOVED_PRIMITIVE",
                                self.sp(),
                                "use ordinary registers, explicit CDC, and reset.sync(n)",
                            ))
                        }
                        "wire" | "wirerst" | "reg" | "parameter" | "localparam" => {
                            Item::Decl(self.decl()?)
                        }
                        "fsm" => {
                            let s = self.take().span;
                            let n = self.name()?;
                            let ev = self.event()?;
                            if self.peek() != "begin" {
                                return Err(Diagnostic::new(
                                    "FSM_DECL",
                                    self.sp(),
                                    "an FSM must be defined at its declaration",
                                )
                                .help(format!("write fsm {n} @(...) begin ... endfsm"))
                                .help("move dependent register declarations above the FSM"));
                            }
                            body.push(Item::FsmDecl(n.clone(), ev, s.join(self.prev())));
                            Item::Fsm(self.fsm(n, s)?)
                        }
                        x if Self::is_id(x)
                            && (self.next(1) == "#"
                                || Self::is_id(self.next(1)) && self.next(2) == "(") =>
                        {
                            Item::Instance(self.instance()?)
                        }
                        _ => Item::Stmt(self.stmt()?),
                    })
                })();
                match item {
                    Ok(i) => body.push(i),
                    Err(e) => {
                        errors.push(e);
                        body.truncate(checkpoint);
                        self.resume_item(start);
                    }
                }
            }
        }
        self.eat("endmodule");
        Ok(Module {
            name,
            ports,
            body,
            external,
            span: s.join(self.prev()),
        })
    }

    // Rescan from the failing item's first token. A failed expression may
    // already have consumed its semicolon. Never promote a nested branch
    // to an independent driver in the surrounding module.
    fn resume_item(&mut self, start: usize) {
        self.i = start;
        let fsm = self.peek() == "fsm";
        let mut depth = 0usize;
        loop {
            if matches!(self.peek(), "endmodule" | "module" | "extern" | "<EOF>") {
                break;
            }
            if self.i > start
                && depth == 0
                && !fsm
                && matches!(
                    self.peek(),
                    "reg" | "wire" | "wirerst" | "localparam" | "parameter" | "fsm"
                )
            {
                break;
            }
            let token = self.take();
            if fsm {
                if token.text == "endfsm" {
                    break;
                }
                continue;
            }
            match token.text.as_str() {
                "begin" => depth += 1,
                "end" => depth = depth.saturating_sub(1),
                _ => (),
            }
            if depth == 0
                && matches!(token.text.as_str(), ";" | "end")
                && !matches!(self.peek(), "else" | "else_cdc")
            {
                break;
            }
        }
    }
}
