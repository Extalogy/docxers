//! Public intermediate document model and formatting types.

/// Paragraph and run formatting values.
pub mod formatting;
/// Document blocks, paragraphs, runs, tables, lists, and images.
pub mod model;

pub use model::{
    Block, Document, Image, ListBlock, Paragraph, Run, RunContent, Table, TableCell, TableRow,
};
