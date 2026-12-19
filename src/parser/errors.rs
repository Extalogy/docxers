//! Syntax errors returned by the parser.

use std::error::Error;
use std::fmt;

/// A syntax error associated with a source line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// One-based line number where parsing failed.
    pub line: usize,
    /// Human-readable diagnostic.
    pub message: String,
}

impl ParseError {
    /// Creates a parser error for the specified source line.
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    /// Formats the source location and syntax diagnostic.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.message)
    }
}

impl Error for ParseError {}
