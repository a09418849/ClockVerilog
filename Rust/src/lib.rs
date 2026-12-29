//! ClockVerilog compiler library. No third-party runtime dependencies.
pub mod ast;
pub mod compiler;
mod consteval;
mod lexer;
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
    out.warnings
        .extend(issues.iter().map(|e| render_files(files, e)));
    Ok(out)
}
