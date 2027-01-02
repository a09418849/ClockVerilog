//! ClockVerilog compiler library. No third-party runtime dependencies.
pub mod ast;
pub mod compiler;
mod consteval;
pub mod lexer;
pub mod metadata;
pub mod parser;
pub use ast::{Diagnostic, Result};
pub use compiler::{Options, Output};

pub fn compile(source: &str, options: &Options) -> Result<Output> {
    compile_files(&[("<input>", source)], options)
}

pub fn render_files(files: &[(&str, &str)], d: &Diagnostic) -> String {
    d.render_mapped(&|mut sp| {
        for &(path, text) in files {
            if sp.start <= text.len() {
                return (path, text, sp);
            }
            sp.start -= text.len() + 1;
            sp.end = sp.end.saturating_sub(text.len() + 1);
        }
        ("<input>", "", sp)
    })
}

/// Lex files separately so even an unterminated comment cannot consume another file.
pub fn compile_files(files: &[(&str, &str)], options: &Options) -> Result<Output> {
    let (mut out, issues) = analyze_files(files, options)?;
    out.warnings
        .extend(issues.iter().map(|e| render_files(files, e)));
    Ok(out)
}

/// Use the exact CLI analysis without rendering byte locations as strings.
pub fn analyze_files(
    files: &[(&str, &str)],
    options: &Options,
) -> Result<(Output, Vec<Diagnostic>)> {
    let mut issues = Vec::new();
    let mut modules = Vec::new();
    let mut offset = 0;
    for &(_, src) in files {
        modules.extend(parser::recover(src, offset, &mut issues));
        offset += src.len() + 1;
    }
    if modules.is_empty() && !issues.is_empty() {
        let mut first = issues.remove(0);
        first.additional = issues;
        return Err(first);
    }
    let mut out = compiler::compile_reporting(modules, options, &mut issues)?;
    if options.source_comments {
        // Keep absolute paths out of RTL. Input numbers follow CLI file order.
        let mut rtl = String::new();
        for line in out.verilog.lines() {
            if let Some(mut at) = line
                .trim()
                .strip_prefix("// cv-byte ")
                .and_then(|x| x.parse::<usize>().ok())
            {
                for (index, (_, src)) in files.iter().enumerate() {
                    if at <= src.len() {
                        let prefix = &src[..at];
                        let row = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
                        let col = prefix.rsplit('\n').next().unwrap_or("").len() + 1;
                        rtl.push_str(&format!(
                            "    // cv input {} line {row} byte {col}\n",
                            index + 1
                        ));
                        break;
                    }
                    at -= src.len() + 1;
                }
            } else {
                rtl.push_str(line);
                rtl.push('\n');
            }
        }
        out.verilog = rtl;
    }
    Ok((out, issues))
}
