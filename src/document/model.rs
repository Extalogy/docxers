//! Backend-independent document structures.

use super::formatting::Formatting;
use crate::parser::commands::ListKind;

/// Intermediate representation of a Word document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// Filename requested by the source, without an extension.
    pub filename: String,
    /// Main document body blocks.
    pub blocks: Vec<Block>,
    /// Optional default header paragraphs.
    pub header: Option<Vec<Paragraph>>,
    /// Optional default footer paragraphs.
    pub footer: Option<Vec<Paragraph>>,
}

/// A block-level document element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A paragraph with independently formatted runs.
    Paragraph(Paragraph),
    /// A table.
    Table(Table),
    /// A bulleted or numbered list.
    List(ListBlock),
    /// A page break.
    PageBreak,
    /// An embedded raster image.
    Image(Image),
}

/// A paragraph containing text, links, or a dynamic field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paragraph {
    /// Inline runs in reading order.
    pub runs: Vec<Run>,
    /// Paragraph and inherited run formatting.
    pub formatting: Formatting,
}

/// An inline paragraph run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Text or field content.
    pub content: RunContent,
    /// Formatting applied to the run.
    pub formatting: Formatting,
}

/// The content represented by a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunContent {
    /// Plain text.
    Text(String),
    /// A clickable external hyperlink.
    Hyperlink {
        /// HTTP or HTTPS destination.
        url: String,
        /// Display label.
        text: String,
    },
    /// A dynamic Word page-number field.
    PageNumber,
}

/// A table with rows and cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// Table rows.
    pub rows: Vec<TableRow>,
}

/// A table row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRow {
    /// Cells in this row.
    pub cells: Vec<TableCell>,
}

/// One textual table cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableCell {
    /// Cell text.
    pub text: String,
    /// Formatting inherited when the cell was parsed.
    pub formatting: Formatting,
}

/// A list and its formatted items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListBlock {
    /// Bulleted or numbered style.
    pub kind: ListKind,
    /// List paragraphs in order.
    pub items: Vec<Paragraph>,
}

/// Embedded PNG or JPEG image data and its display size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// File extension without a leading dot.
    pub extension: String,
    /// MIME content type for the image.
    pub content_type: String,
    /// Original encoded image bytes.
    pub data: Vec<u8>,
    /// Display width in English Metric Units.
    pub width_emu: u32,
    /// Display height in English Metric Units.
    pub height_emu: u32,
}

impl Document {
    /// Creates an empty document with the requested filename.
    pub fn new(filename: impl Into<String>) -> Self {
        Self {
            filename: filename.into(),
            blocks: Vec::new(),
            header: None,
            footer: None,
        }
    }

    /// Adds a paragraph containing one plain-text run.
    pub fn push_text(&mut self, text: impl Into<String>, formatting: Formatting) {
        self.blocks.push(Block::Paragraph(Paragraph {
            runs: vec![Run {
                content: RunContent::Text(text.into()),
                formatting: formatting.clone(),
            }],
            formatting,
        }));
    }
}
