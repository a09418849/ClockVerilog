//! An immutable snapshot of one root and its local instance dependencies.
use super::json::{array, quote, Value};
use clockverilog::{
    analyze_files,
    ast::*,
    lexer::{lex, Token},
    parser, Options, Output,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

pub type Buffers = BTreeMap<String, (i64, String)>;

pub fn position(s: &str, at: usize) -> String {
    let mut end = at.min(s.len());
    while !s.is_char_boundary(end) {
        end -= 1
    }
    let pre = &s[..end];
    let line = pre.bytes().filter(|&b| b == b'\n').count();
    let col = pre
        .rsplit('\n')
        .next()
        .unwrap_or("")
        .trim_end_matches('\r')
        .encode_utf16()
        .count();
    format!(r#"{{"line":{line},"character":{col}}}"#)
}
pub fn offset(src: &str, p: &Value) -> Option<usize> {
    let line = usize::try_from(p["line"].integer()?).ok()?;
    let mut col = usize::try_from(p["character"].integer()?).ok()?;
    let start = if line == 0 {
        0
    } else {
        src.match_indices('\n').nth(line - 1)?.0 + 1
    };
    let text = src[start..].split(['\r', '\n']).next()?;
    for (i, c) in text.char_indices() {
        if col == 0 {
            return Some(start + i);
        }
        col = col.checked_sub(c.len_utf16())?;
    }
    Some(start + text.len())
}
fn path(uri: &str) -> Option<PathBuf> {
    let bytes = uri.strip_prefix("file://")?.as_bytes();
    if !bytes.starts_with(b"/") {
        return None;
    }
    let mut i = 0;
    let mut out = vec![];
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let h = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?))
}
fn uri_for(path: &std::path::Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char)
        } else {
            out.push_str(&format!("%{b:02X}"))
        }
    }
    out
}

pub struct File {
    pub uri: String,
    pub src: String,
    pub start: usize,
    pub tokens: Vec<Token>,
    pub modules: Vec<Module>,
}
impl File {
    fn new(uri: &str, src: &str, start: usize) -> Self {
        let modules = parser::recover(src, 0, &mut vec![]);
        let mut tokens = lex(src, &mut vec![]);
        tokens.pop();
        Self {
            uri: uri.into(),
            src: src.into(),
            start,
            tokens,
            modules,
        }
    }
    pub fn range(&self, sp: Span) -> String {
        format!(
            r#"{{"start":{},"end":{}}}"#,
            position(&self.src, sp.start),
            position(&self.src, sp.end)
        )
    }
    pub fn location(&self, sp: Span) -> String {
        format!(
            r#"{{"uri":{},"range":{}}}"#,
            quote(&self.uri),
            self.range(sp)
        )
    }
    pub fn module(&self, at: usize) -> Option<&Module> {
        self.modules
            .iter()
            .find(|m| m.span.start <= at && at < m.span.end)
    }
    pub fn names(&self, m: &Module) -> Vec<(String, Span, u8)> {
        let mut syms = vec![];
        let mut add = |name: &str, sp: Span, kind: u8| {
            if let Some(t) = self
                .tokens
                .iter()
                .find(|t| t.span.start >= sp.start && t.span.end <= sp.end && t.text == name)
            {
                syms.push((name.to_owned(), t.span, kind));
            }
        };
        add(&m.name, m.span, 2);
        for p in &m.ports {
            if !matches!(
                p.kind,
                PortKind::Output | PortKind::OutClock | PortKind::OutReset
            ) {
                add(&p.name, p.span, 13)
            }
        }
        for item in &m.body {
            match item {
                Item::Decl(d) => add(
                    &d.name,
                    d.span,
                    if matches!(d.kind, DeclKind::Parameter | DeclKind::Localparam) {
                        14
                    } else {
                        13
                    },
                ),
                Item::FsmDecl(n, _, sp) => add(n, *sp, 23),
                Item::Fsm(f) => {
                    for r in &f.roots {
                        if let Item::Decl(d) = r {
                            add(&d.name, d.span, 13)
                        }
                    }
                    for c in &f.cases {
                        add(&c.name, c.span, 22)
                    }
                }
                Item::Instance(i) => {
                    add(&i.name, i.span, 19);
                    for (_, binding) in &i.pins {
                        if let Bind::Output { name, span, .. } = binding {
                            add(name, *span, 13)
                        }
                    }
                }
                _ => (),
            }
        }
        syms
    }
}

pub struct Project {
    pub files: Vec<File>,
    pub out: Option<Output>,
    issues: Vec<Diagnostic>,
}
impl Project {
    pub fn new(root: &str, buffers: &Buffers, opts: &Options) -> Self {
        let mut files = vec![File::new(root, &buffers[root].1, 0)];
        let mut known = BTreeSet::new();
        let mut candidates = vec![];
        let mut i = 0;
        while i < files.len() {
            let file = &files[i];
            known.extend(file.modules.iter().map(|m| m.name.clone()));
            let needed = file
                .modules
                .iter()
                .flat_map(|m| &m.body)
                .filter_map(|it| {
                    if let Item::Instance(ins) = it {
                        Some(ins.module.clone())
                    } else {
                        None
                    }
                })
                .collect::<BTreeSet<_>>();
            if !needed.is_subset(&known) && i == 0 {
                let mut paths = BTreeSet::new();
                for (uri, (_, src)) in buffers {
                    if let Some(p) = path(uri) {
                        paths.insert(p);
                    }
                    if uri != root {
                        candidates.push(File::new(uri, src, 0));
                    }
                }
                if let Some(p) = path(root) {
                    if let Some(dir) = p.parent().and_then(|d| fs::read_dir(d).ok()) {
                        for e in dir.flatten().take(1024) {
                            let p = e.path();
                            if paths.contains(&p)
                                || p.extension().map_or(true, |s| s != "cv")
                                || !e.file_type().is_ok_and(|k| k.is_file())
                                || !e.metadata().is_ok_and(|m| m.len() <= 2_000_000)
                            {
                                continue;
                            }
                            if let Ok(s) = fs::read_to_string(&p) {
                                candidates.push(File::new(&uri_for(&p), &s, 0));
                            }
                        }
                    }
                }
            }
            for name in needed {
                if known.contains(&name) {
                    continue;
                }
                let indices = candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.modules.iter().any(|m| m.name == name))
                    .map(|(k, _)| k)
                    .collect::<Vec<_>>();
                if let [index] = indices[..] {
                    let mut child = candidates.remove(index);
                    let prev = files.last().unwrap();
                    child.start = prev.start + prev.src.len() + 1;
                    known.extend(child.modules.iter().map(|m| m.name.clone()));
                    files.push(child);
                }
            }
            i += 1;
        }
        let sources = files
            .iter()
            .map(|f| (f.uri.as_str(), f.src.as_str()))
            .collect::<Vec<_>>();
        let (out, mut issues) = match analyze_files(&sources, opts) {
            Ok((out, issues)) => (Some(out), issues),
            Err(mut e) => {
                let mut list = std::mem::take(&mut e.additional);
                list.insert(0, e);
                (None, list)
            }
        };
        issues.sort_by_key(|d| (d.code.starts_with("W_"), d.code == "W_FANOUT", d.span.start));
        Self { files, out, issues }
    }
    fn local(&self, s: Span) -> (&File, Span) {
        let f = self
            .files
            .iter()
            .rev()
            .find(|f| s.start >= f.start)
            .unwrap();
        (
            f,
            Span {
                start: s.start - f.start,
                end: s.end.saturating_sub(f.start),
            },
        )
    }
    pub fn diagnostics(&self) -> String {
        let root = &self.files[0];
        let mut list = vec![];
        for issue in &self.issues {
            let (f, span) = self.local(issue.span);
            let mut message = issue.message.clone();
            if let Some(tip) = &issue.help {
                message.push('\n');
                message.push_str(tip)
            }
            let mut related = issue
                .sites
                .iter()
                .chain(issue.related.iter())
                .map(|(s, label)| {
                    let (file, local) = self.local(*s);
                    format!(
                        r#"{{"location":{},"message":{}}}"#,
                        file.location(local),
                        quote(label)
                    )
                })
                .collect::<Vec<_>>();
            let shown = if f.start == 0 {
                span
            } else {
                related.push(format!(
                    r#"{{"location":{},"message":{}}}"#,
                    f.location(span),
                    quote(&message)
                ));
                root.modules
                    .iter()
                    .flat_map(|m| &m.body)
                    .find_map(|item| match item {
                        Item::Instance(ins) if f.modules.iter().any(|m| m.name == ins.module) => {
                            Some(ins.span)
                        }
                        _ => None,
                    })
                    .unwrap_or_default()
            };
            list.push(format!(r#"{{"range":{},"severity":{},"source":"clockverilog","code":{},"message":{},"relatedInformation":{}}}"#,root.range(shown),if issue.code.starts_with("W_"){2}else{1},quote(issue.code),quote(&message),array(related)));
        }
        array(list)
    }
}
