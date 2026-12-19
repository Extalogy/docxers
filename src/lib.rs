//! A text-to-DOCX interpreter with a reusable parser, document model, and WML backend.
//!
//! The public API supports parsing source text with [`parse`], interpreting the
//! resulting instructions with [`interpret`], and writing the document with
//! [`backend::docx::write_docx`].

#![warn(missing_docs)]

/// DOCX serialization using WordprocessingML and ZIP packaging.
pub mod backend;
/// The public intermediate document representation.
pub mod document;
/// Execution of parsed instructions into a document model.
pub mod interpreter;
/// Parsing and syntax types for the text language.
pub mod parser;

/// Interprets parsed instructions into a document.
pub use interpreter::{interpret, interpret_with_asset_dir};
/// Parses line-oriented docxers source into instructions.
pub use parser::parse;
