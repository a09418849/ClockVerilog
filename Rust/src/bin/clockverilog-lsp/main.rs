//! ClockVerilog language server. Stdio carries framed JSON-RPC only.
mod json;
mod project;
use clockverilog::{ast::*, Options};
use json::{array, quote, Value};
use project::{offset, Buffers, Project};
use std::io::{self, BufRead, Write};

const INIT: &str = r#"{"capabilities":{"positionEncoding":"utf-16","textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":true}},"hoverProvider":true,"definitionProvider":true,"referencesProvider":true,"documentSymbolProvider":true,"completionProvider":{"triggerCharacters":["."]},"semanticTokensProvider":{"legend":{"tokenTypes":["keyword","variable","property","number","function","namespace","string"],"tokenModifiers":["declaration","modification","readonly"]},"full":true}},"serverInfo":{"name":"clockverilog-lsp"}}"#;

fn frame(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut len = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((name, v)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse::<usize>().ok();
            }
        }
    }
    let n = len
        .filter(|n| *n <= 16 * 1024 * 1024)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid Content-Length"))?;
    let mut b = vec![0; n];
    input.read_exact(&mut b)?;
    String::from_utf8(b)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
fn send(s: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    write!(out, "Content-Length: {}\r\n\r\n{}", s.len(), s)?;
    out.flush()
}
fn publish(uri: &str, version: i64, list: &str) -> io::Result<()> {
    send(&format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{{"uri":{},"version":{version},"diagnostics":{list}}}}}"#,
        quote(uri)
    ))
}
fn complete(p: &Project, at: usize) -> String {
    let f = &p.files[0];
    let pre = f.src[..at].trim_end();
    let Some(base) = pre.strip_suffix('.') else {
        return "[]".into();
    };
    let mut ts = f.tokens.iter().filter(|t| t.span.end <= base.len()).rev();
    let Some(last) = ts.next() else {
        return "[]".into();
    };
    if last.text == ")" {
        let mut depth = 1;
        while let Some(t) = ts.next() {
            match t.text.as_str() {
                "(" => depth -= 1,
                ")" => depth += 1,
                _ => (),
            }
            if depth == 0 {
                if t.span.end < last.span.start
                    && !base[t.span.end..last.span.start].trim().is_empty()
                    && ts.next().is_some_and(|t| t.text == "sync")
                    && ts.next().is_some_and(|t| t.text == ".")
                {
                    return r#"[{"label":"group","detail":"Independent full synchronizer chain. Check reconvergence."}]"#.into();
                }
                break;
            }
        }
        return "[]".into();
    }
    let n = &last.text;
    // Scan tokens rather than the current line. An inline guard can
    // end before a write, and a read may start on a continuation line.
    let mut rhs = false;
    let mut nesting = 0;
    for t in ts {
        match t.text.as_str() {
            ";" | "begin" | "end" | "else" | "else_cdc" => break,
            ")" | "]" | "}" => nesting += 1,
            "(" | "[" | "{" if nesting > 0 => nesting -= 1,
            "=" | "(" | "[" | "{" | "," | "output" if nesting == 0 => {
                rhs = true;
                break;
            }
            _ => (),
        }
    }
    // Recovery can discard an incomplete statement. The declaration still
    // supplies the safe read/write distinction.
    let is_reg = f.module(last.span.start).is_some_and(|m| {
        m.body
            .iter()
            .any(|i| matches!(i,Item::Decl(d) if d.kind==DeclKind::Reg&&d.name==*n))
    });
    if is_reg {
        return if rhs {
            r#"[{"label":"q","detail":"Current register value"}]"#
        } else {
            r#"[{"label":"d","detail":"Next value on the owning event"}]"#
        }
        .into();
    }
    "[]".into()
}
fn tokens(f: &project::File) -> String {
    let mut data = vec![];
    let (mut prev_line, mut prev_col) = (0, 0);
    let mut line = 0;
    let mut col = 0;
    let mut pos = 0;
    let decls = f
        .modules
        .iter()
        .flat_map(|m| f.names(m))
        .map(|(_, sp, _)| sp.start)
        .collect::<std::collections::BTreeSet<_>>();
    for (i, t) in f.tokens.iter().enumerate() {
        for c in f.src[pos..t.span.start].chars() {
            if c == '\n' {
                line += 1;
                col = 0
            } else {
                col += c.len_utf16()
            }
        }
        pos = t.span.start;
        let prev = if i > 0 {
            f.tokens[i - 1].text.as_str()
        } else {
            ""
        };
        let mut mods = usize::from(decls.contains(&pos));
        let ty = match t.text.as_str() {
            "q" | "d" | "cur" if prev == "." => {
                mods |= if t.text == "d" { 2 } else { 4 };
                2
            }
            "module" | "endmodule" | "reg" | "wire" | "inclk" | "inrst" | "input" | "output"
            | "outclk" | "outrst" | "wirerst" | "posedge" | "negedge" | "begin" | "end" | "if"
            | "if_cdc" | "else" | "else_cdc" | "fsm" | "endfsm" | "statrst" | "case"
            | "default" | "extern" | "inout" | "parameter" | "localparam" => 0,
            "sync" | "group" | "pip" | "force" => 4,
            s if s.starts_with('"') => 6,
            s if s.starts_with(|c: char| c.is_ascii_digit() || c == '\'') => 3,
            _ if prev == "module" => 5,
            s if s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') => 1,
            _ => continue,
        };
        data.extend([
            line - prev_line,
            if line == prev_line {
                col - prev_col
            } else {
                col
            },
            t.text.encode_utf16().count(),
            ty,
            mods,
        ]);
        (prev_line, prev_col) = (line, col);
    }
    format!(r#"{{"data":{data:?}}}"#)
}
fn request(method: &str, params: &Value, p: &Project) -> String {
    let f = &p.files[0];
    if method == "textDocument/documentSymbol" {
        return array(f.modules.iter().flat_map(|m| f.names(m)).map(|(n, sp, k)| {
            format!(
                r#"{{"name":{},"kind":{k},"range":{},"selectionRange":{}}}"#,
                quote(&n),
                f.range(sp),
                f.range(sp)
            )
        }));
    }
    if method == "textDocument/semanticTokens/full" {
        return tokens(f);
    }
    let Some(at) = offset(&f.src, &params["position"]) else {
        return "null".into();
    };
    if method == "textDocument/completion" {
        return complete(p, at);
    }
    let Some((idx, t)) = f
        .tokens
        .iter()
        .enumerate()
        .find(|(_, t)| t.span.start <= at && at < t.span.end)
    else {
        return "null".into();
    };
    let Some(m) = f.module(at) else {
        return "null".into();
    };
    let mut name = &t.text;
    let member = idx >= 2 && f.tokens[idx - 1].text == ".";
    if member && matches!(name.as_str(), "d" | "q" | "cur") {
        name = &f.tokens[idx - 2].text;
    }
    if method == "textDocument/hover" {
        let mut info = vec![];
        if let Some(out) = &p.out {
            if let Some(s) = out
                .metadata
                .types
                .iter()
                .find(|s| s.module == m.name && s.name == *name)
            {
                info.push(format!(
                    "{} {}: {} bits {}",
                    s.role,
                    s.name,
                    s.width,
                    s.domain
                        .as_ref()
                        .map(ToString::to_string)
                        .unwrap_or_default()
                ));
            }
            for (span, note) in &out.notes {
                if span.start <= at && at < span.end && !info.contains(note) {
                    info.push(note.clone())
                }
            }
        }
        let hint=match t.text.as_str(){
            "d" if member=>"Write next value on the declared event.",
            "q" if member=>"Read current registered value.",
            "if_cdc"|"else_cdc"=>"Only direct registered data reads in this arm. Guards and nested arms are checked independently. Verify the transfer protocol.",
            "force"=>"Direct reset. Only an asynchronous event can assert with the clock stopped.",
            "group"=>"Independent synchronizer chain. Release cycles can differ.",
            _=>""
        };
        if !hint.is_empty() {
            info.push(hint.into())
        }
        if info.is_empty() {
            return "null".into();
        }
        return format!(
            r#"{{"contents":{{"kind":"plaintext","value":{}}},"range":{}}}"#,
            quote(&info.join("\n")),
            f.range(t.span)
        );
    }
    let module_ref=m.name==*name||m.body.iter().any(|it|matches!(it,Item::Instance(i) if i.module==*name && i.span.start<=at && at<i.span.end));
    let mut loc = vec![];
    let defs = method == "textDocument/definition";
    for file in &p.files {
        for scope in &file.modules {
            if !module_ref && (file.uri != f.uri || m.name != scope.name) {
                continue;
            }
            let declaration = file
                .names(scope)
                .into_iter()
                .find(|(n, _, k)| n == name && (*k == 2) == module_ref)
                .map(|(_, sp, _)| sp);
            if defs {
                if let Some(sp) = declaration {
                    loc.push(file.location(sp))
                }
                continue;
            }
            for (i, s) in file.tokens.iter().enumerate() {
                if s.text != *name
                    || s.span.start < scope.span.start
                    || s.span.start >= scope.span.end
                {
                    continue;
                }
                if i > 0 && file.tokens[i - 1].text == "." {
                    continue;
                }
                if declaration==Some(s.span){
                    if params["context"]["includeDeclaration"]!=Value::Bool(true){continue}
                }else if module_ref && !scope.body.iter().any(|it|matches!(it,Item::Instance(ins) if ins.module==*name && s.span.start==ins.span.start)){continue}
                loc.push(file.location(s.span));
            }
        }
    }
    array(loc)
}
fn main() -> io::Result<()> {
    let mut opts = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let dst = match flag.as_str() {
            "--stdio" => continue,
            "-f" => &mut opts.fanout,
            "-d" => &mut opts.mux_depth,
            "-i" => &mut opts.fanin,
            "-l" => &mut opts.logic_depth,
            "-s" => &mut opts.sync_min,
            _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, flag)),
        };
        *dst = args.next().and_then(|s| s.parse().ok()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "expected numeric threshold")
        })?;
    }
    let mut buffers = Buffers::new();
    let mut snapshots = std::collections::BTreeMap::new();
    let mut shutdown = false;
    let mut input = io::stdin().lock();
    while let Some(src) = frame(&mut input)? {
        let Some(m) = json::parse(&src) else {
            send(r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#)?;
            continue;
        };
        let method = m["method"].text();
        let id = m["id"].encode();
        let params = &m["params"];
        let doc = &params["textDocument"];
        let uri = doc["uri"].text();
        if method == "exit" {
            break;
        }
        if m["id"] == Value::Null {
            if shutdown {
                continue;
            }
            let version = doc["version"].integer().unwrap_or(0);
            match method {
                "textDocument/didOpen" => {
                    buffers.insert(uri.into(), (version, doc["text"].text().into()));
                }
                "textDocument/didChange" => {
                    let Some(old) = buffers.get_mut(uri) else {
                        continue;
                    };
                    let Some(change) = params["contentChanges"].list().last() else {
                        continue;
                    };
                    if version <= old.0 || change["range"] != Value::Null {
                        continue;
                    }
                    *old = (version, change["text"].text().into());
                }
                "textDocument/didSave" => {
                    if let (Some((_, text)), Value::String(s)) =
                        (buffers.get_mut(uri), &params["text"])
                    {
                        *text = s.clone();
                    }
                }
                "textDocument/didClose" => {
                    if let Some((v, _)) = buffers.remove(uri) {
                        publish(uri, v, "[]")?
                    }
                }
                _ => continue,
            }
            snapshots.clear();
            for (u, (v, _)) in &buffers {
                let project = Project::new(u, &buffers, &opts);
                publish(u, *v, &project.diagnostics())?;
                snapshots.insert(u.clone(), project);
            }
            continue;
        }
        let result = match method {
            "initialize" => INIT.to_string(),
            "shutdown" => {
                shutdown = true;
                "null".into()
            }
            "textDocument/definition"
            | "textDocument/references"
            | "textDocument/hover"
            | "textDocument/documentSymbol"
            | "textDocument/semanticTokens/full"
            | "textDocument/completion" => {
                if let Some(project) = snapshots.get(uri) {
                    request(method, params, project)
                } else {
                    "null".into()
                }
            }
            _ => {
                send(&format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32601,"message":"Method not found"}}}}"#
                ))?;
                continue;
            }
        };
        send(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#
        ))?;
    }
    Ok(())
}
