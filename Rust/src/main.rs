mod yosys;
use clockverilog::{compile, metadata, Options};
use std::{env, fs, path::PathBuf, process::ExitCode};
fn usage() {
    eprintln!("ClockVerilog 0.2.0\nUsage: clockverilog <file.cv>... [-o out.v] [--check] [--sync-min N]\n       [--emit verilog|sdc|manifest|json] [--sdc template.sdc] [--json design.json | --manifest types.json] [--top name]");
}
fn run() -> std::result::Result<(), String> {
    let mut args = env::args().skip(1);
    let mut files = Vec::<PathBuf>::new();
    let mut out = None;
    let mut manifest = None;
    let mut json = None;
    let mut sdc = None;
    let mut top = None;
    let mut emit = String::from("verilog");
    let mut check = false;
    let mut opts = Options::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            "-V" | "--version" => {
                println!("ClockVerilog {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-o" | "--output" => {
                out = Some(PathBuf::from(args.next().ok_or("missing output path")?))
            }
            "--json" => json = Some(PathBuf::from(args.next().ok_or("missing JSON path")?)),
            "--manifest" => {
                manifest = Some(PathBuf::from(args.next().ok_or("missing manifest path")?))
            }
            "--sdc" => sdc = Some(PathBuf::from(args.next().ok_or("missing SDC path")?)),
            "--emit" => emit = args.next().ok_or("missing emit mode")?,
            "--top" => top = Some(args.next().ok_or("missing top")?),
            "--check" => check = true,
            "--sync-min" => {
                opts.sync_min = args
                    .next()
                    .ok_or("missing sync count")?
                    .parse()
                    .map_err(|_| "invalid sync count")?
            }
            _ if a.starts_with('-') => return Err(format!("unknown option {a}")),
            _ => files.push(PathBuf::from(a)),
        }
    }
    if files.is_empty() {
        usage();
        return Err("no input files".into());
    }
    if [
        json.is_some(),
        manifest.is_some(),
        matches!(emit.as_str(), "json" | "manifest"),
    ]
    .into_iter()
    .filter(|x| *x)
    .count()
        > 1
    {
        return Err(
            "choose only one JSON output (--json, --manifest, --emit json or --emit manifest)"
                .into(),
        );
    }
    let mut source = String::new();
    let mut map = vec![];
    for p in &files {
        let text = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let start = source.len();
        source.push_str(&text);
        let end = source.len();
        source.push('\n');
        map.push((p, start, end, text));
    }
    let compiled = compile(&source, &opts).map_err(|mut e| {
        for (p, start, end, text) in &map {
            if e.span.start >= *start && e.span.start <= *end {
                e.related = e.related.take().and_then(|(sp, msg)| {
                    (sp.start >= *start && sp.end <= *end).then(|| {
                        (
                            clockverilog::ast::Span {
                                start: sp.start - start,
                                end: sp.end - start,
                            },
                            msg,
                        )
                    })
                });
                e.span.start -= *start;
                e.span.end = e.span.end.saturating_sub(*start);
                return e.render(&p.display().to_string(), text);
            }
        }
        e.render("<input>", &source)
    })?;
    for w in &compiled.warnings {
        eprintln!("{w}")
    }
    let data = if emit == "verilog" {
        compiled.verilog.clone()
    } else if emit == "json" {
        yosys::export(&compiled)?
    } else if emit == "manifest" {
        metadata::json(&compiled.metadata)
    } else if emit == "sdc" {
        let t = metadata::top(&compiled.metadata, top.as_deref()).map_err(|e| e.to_string())?;
        metadata::sdc(&compiled.metadata, &t).map_err(|e| e.to_string())?
    } else {
        return Err(format!("unknown emit mode {emit}"));
    };
    let mut writes = vec![];
    if let Some(p) = json {
        writes.push((p, yosys::export(&compiled)?));
    }
    if let Some(p) = manifest {
        writes.push((p, metadata::json(&compiled.metadata)));
    }
    if let Some(p) = sdc {
        let t = metadata::top(&compiled.metadata, top.as_deref()).map_err(|e| e.to_string())?;
        writes.push((
            p,
            metadata::sdc(&compiled.metadata, &t).map_err(|e| e.to_string())?,
        ));
    }
    if !check {
        if let Some(p) = out {
            writes.push((p, data));
        } else {
            print!("{data}");
        }
    }
    let inputs = files
        .iter()
        .map(|path| fs::canonicalize(path).map_err(|err| format!("{}: {err}", path.display())))
        .collect::<std::result::Result<std::collections::BTreeSet<_>, _>>()?;
    let mut outputs = std::collections::BTreeSet::new();
    for (path, _) in &writes {
        let canonical = if path.exists() {
            fs::canonicalize(path)
        } else {
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(std::path::Path::new("."));
            let name = path
                .file_name()
                .ok_or_else(|| format!("invalid output path {}", path.display()))?;
            fs::canonicalize(parent).map(|dir| dir.join(name))
        }
        .map_err(|err| format!("{}: {err}", path.display()))?;
        if inputs.contains(&canonical) {
            return Err(format!("refusing to overwrite input {}", path.display()));
        }
        if !outputs.insert(canonical) {
            return Err(format!("duplicate output path {}", path.display()));
        }
    }
    for (path, contents) in writes {
        fs::write(&path, contents).map_err(|err| format!("{}: {err}", path.display()))?;
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
