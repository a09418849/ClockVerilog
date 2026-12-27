//! ClockVerilog compiler library. No third-party runtime dependencies.
pub mod ast;
mod lexer;
pub mod parser;
mod consteval;
pub mod compiler;
pub mod metadata;
pub use compiler::{Options,Output};
pub use ast::{Diagnostic,Result};
pub fn compile(source:&str, options:&Options)->Result<Output>{compiler::compile(parser::parse(source)?,options)}
