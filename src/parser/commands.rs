//! Public syntax tree for parsed docxers source.

use crate::document::formatting::{Alignment, Formatting};

/// A parsed instruction paired with its source line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located<T> {
    /// One-based line number in the source file.
    pub line: usize,
    /// The instruction parsed from that line.
    pub value: T,
}

/// A line-oriented instruction accepted by the docxers language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Instruction {
    /// Selects the output filename.
    Filename(String),
    /// Defines a reusable formatting pack.
    DefinePack {
        /// Pack name.
        name: String,
        /// Formatting values stored by the pack.
        formatting: Formatting,
    },
    /// Changes the current formatting state.
    SetFormatting {
        /// Formatting property to set.
        command: FormatCommand,
        /// Whether the property remains active in later text blocks.
        persist: bool,
    },
    /// Applies a named pack to the current text block.
    Unpack(String),
    /// Begins a text scope.
    TextStart,
    /// Ends a text scope and restores persistent formatting.
    TextEnd,
    /// Adds one line of ordinary text.
    Text(String),
    /// Adds a paragraph containing plain and property-formatted inline runs.
    RichText(Vec<InlineSegment>),
    /// Adds a manual page break.
    PageBreak,
    /// Adds an ordered or unordered list.
    List {
        /// Numbering style.
        kind: ListKind,
        /// List item text in source order.
        items: Vec<String>,
    },
    /// Adds a table with rows and cells.
    Table(Vec<Vec<String>>),
    /// Adds a hyperlink paragraph.
    Hyperlink {
        /// HTTP or HTTPS destination.
        url: String,
        /// Link label shown in the document.
        text: String,
    },
    /// Adds an image from the source directory.
    Image {
        /// Image path, absolute or relative to the source file.
        path: String,
        /// Display width in millimetres.
        width_mm: u32,
        /// Display height in millimetres.
        height_mm: u32,
    },
    /// Sets the document header content.
    Header(Vec<RegionItem>),
    /// Sets the document footer content.
    Footer(Vec<RegionItem>),
}

/// Numbering style for a list block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    /// A bulleted list.
    Bulleted,
    /// A numbered list.
    Numbered,
}

/// One line of header or footer content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegionItem {
    /// Literal text.
    Text(String),
    /// A dynamic Word page-number field.
    PageNumber,
}

/// Vertical baseline position for an inline text run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalAlignment {
    /// Render text below the baseline.
    Subscript,
    /// Render text above the baseline.
    Superscript,
}

/// Text content and optional inline vertical-position property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSegment {
    /// Segment text.
    pub text: String,
    /// Vertical alignment for this segment, if it is subscript or superscript.
    pub vertical_alignment: Option<VerticalAlignment>,
}

/// A formatting property command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatCommand {
    /// Paragraph alignment.
    Alignment(Alignment),
    /// Font size in points.
    FontSize(u32),
    /// Font family or typeface name.
    FontFamily(String),
    /// Bold toggle.
    Bold(bool),
    /// Italic toggle.
    Italic(bool),
    /// Underline toggle.
    Underline(bool),
    /// Subscript toggle.
    Subscript(bool),
    /// Superscript toggle.
    Superscript(bool),
    /// Reset bold, italic, underline, subscript, and superscript.
    Normal,
    /// RGB hexadecimal font color.
    Color(String),
    /// Built-in Word heading level, from one to six.
    Heading(u8),
}
