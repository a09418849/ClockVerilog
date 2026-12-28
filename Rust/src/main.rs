mod yosys;
use clockverilog::{compile, metadata, Options};
use std::{env, fs, path::PathBuf, process::ExitCode};
fn usage() {
    println!(
        "ClockVerilog {}
{}",
        env!("CARGO_PKG_VERSION"),
        r#"Usage: clockverilog <file.cv>... [options]
  --demo                  Compile a built-in counter without a source file
  --check                 Validate only, no tools or output files
  -o, --output FILE       Write primary output (default stdout)
  --emit FORMAT           verilog (default), manifest, sdc, json
  --manifest FILE         Native metadata, no external tools
  --json FILE             Optional Yosys netlist using an installed yosys
  --sdc FILE --top NAME   Write an SDC template for the selected top
  -p CLOCK=PERIOD         Fill a positive period in the template (repeatable)
  --sdc-fanout            Add set_max_fanout for tools supporting this command
  -s, --sync-min N        Minimum synchronizer stages (3, range 2..64)
  -f, --fanout N          Maximum estimated RTL loads (32, hard error)
  -i, --fanin N           Reduction/comparison warning threshold (32)
  -d, --mux-depth N       Wire mux chain warning threshold (3)
  -l, --logic-depth N     Wire expression depth warning threshold (32)
  -B, --auto-buffer       Try branching simple synchronous controls
  -b, --branch N          Branching target with -B (16, minimum 2)
  --buffer-cell NAME      User-supplied cell with A/Z pins instead of buf
  --no-attributes         Omit FSM and synchronizer attributes from RTL
  -V, --version           Print the version"#
    );
}
fn run_limit(flag: &str, v: Option<String>) -> Result<usize, String> {
    v.and_then(|s| s.parse().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("{flag} expects a positive integer"))
}
fn run() -> std::result::Result<(), String> {
    let mut args = env::args().skip(1);
    let mut demo = false;
    let mut periods = std::collections::BTreeMap::new();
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
            "--demo" => demo = true,
            "-s" | "--sync-min" => opts.sync_min = run_limit(&a, args.next())?,
            "-i" | "--fanin" => opts.fanin = run_limit(&a, args.next())?,
            "-f" | "--fanout" => opts.fanout = run_limit(&a, args.next())?,
            "-d" | "--mux-depth" => opts.mux_depth = run_limit(&a, args.next())?,
            "-l" | "--logic-depth" => opts.logic_depth = run_limit(&a, args.next())?,
            "-b" | "--branch" => opts.branch = run_limit(&a, args.next())?,
            "-B" | "--auto-buffer" => opts.auto_buffer = true,
            "--no-attributes" => opts.attributes = false,
            "--buffer-cell" => opts.buffer_cell = Some(args.next().ok_or("missing cell name")?),
            "--sdc-fanout" => opts.sdc_fanout = true,
            "-p" => {
                let value = args.next().ok_or("expected CLOCK=PERIOD")?;
                let (name, text) = value.split_once('=').ok_or("expected CLOCK=PERIOD")?;
                let v = text
                    .parse::<f64>()
                    .map_err(|_| "expected a numeric period")?;
                if !v.is_finite() || v <= 0.0 || periods.insert(name.to_owned(), v).is_some() {
                    return Err(format!("invalid or duplicate period: {value}"));
                }
            }
            _ if a.starts_with('-') => return Err(format!("unknown option {a}")),
            _ => files.push(PathBuf::from(a)),
        }
    }
    if demo {
        if !files.is_empty() {
            return Err("--demo takes no files".into());
        }
        files.push(PathBuf::from("<demo>"));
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
        let text = if demo {
            include_str!("../examples/quickstart.cv").to_string()
        } else {
            fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?
        };
        let start = source.len();
        source.push_str(&text);
        let end = source.len();
        source.push('\n');
        map.push((p, start, end, text));
    }
    let render = |mut e: clockverilog::ast::Diagnostic| {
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
    };
    let compiled = compile(&source, &opts).map_err(|mut e| {
        let extra = std::mem::take(&mut e.additional);
        let help = e.help.take();
        let code = e.code;
        let mut text = render(e);
        for (span, msg) in extra {
            text.push('\n');
            text.push_str(&render(clockverilog::ast::Diagnostic::new(code, span, msg)));
        }
        if let Some(h) = help {
            for tip in h.lines().take(3) {
                text.push_str(&format!("\n  = help: {tip}"));
            }
        }
        text
    })?;
    for w in &compiled.warnings {
        eprintln!("{w}")
    }
    if !matches!(emit.as_str(), "verilog" | "manifest" | "sdc" | "json") {
        return Err(format!("unknown emit mode {emit}"));
    }
    if top.is_some() {
        metadata::top(&compiled.metadata, top.as_deref()).map_err(|e| e.to_string())?;
    }
    if !periods.is_empty() && emit != "sdc" && sdc.is_none() {
        return Err("-p needs --sdc or --emit sdc".into());
    }
    let make_sdc =
        |t: &str| metadata::sdc_periods(&compiled.metadata, t, &periods).map_err(|e| e.to_string());
    if check {
        if emit == "sdc" || sdc.is_some() {
            let t = metadata::top(&compiled.metadata, top.as_deref()).map_err(|e| e.to_string())?;
            make_sdc(&t)?;
        }
        return Ok(());
    }
    if opts.buffer_cell.is_some() && (json.is_some() || emit == "json") {
        return Err("custom cells require the target tool and its library. Use --manifest for native metadata".into());
    }
    let data = if emit == "verilog" {
        compiled.verilog.clone()
    } else if emit == "json" {
        yosys::export(&compiled)?
    } else if emit == "manifest" {
        metadata::json(&compiled.metadata)
    } else if emit == "sdc" {
        let t = metadata::top(&compiled.metadata, top.as_deref()).map_err(|e| e.to_string())?;
        make_sdc(&t)?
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
        writes.push((p, make_sdc(&t)?));
    }
    if !check {
        if let Some(p) = out {
            writes.push((p, data));
        } else {
            print!("{data}");
        }
    }
    if demo {
        files.clear();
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
