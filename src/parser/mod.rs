//! Lexer and parser for the line-oriented docxers language.

/// Parsed instruction and formatting-command types.
pub mod commands;
/// Syntax error type returned by [`parse`].
pub mod errors;
mod lexer;

#[path = "parser.rs"]
mod syntax;

/// Parses source text into line-numbered instructions.
pub use syntax::parse;
