pub mod commands;
pub mod errors;
pub mod lexer;

#[path = "parser.rs"]
mod syntax;

pub use syntax::parse;
