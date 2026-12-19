//! Formatting properties shared by document elements and formatting packs.

use crate::parser::commands::FormatCommand;

/// Paragraph alignment supported by the text language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    /// Align text to the left margin.
    Left,
    /// Center text between the margins.
    Center,
    /// Align text to the right margin.
    Right,
    /// Justify text between both margins.
    Justify,
}

/// Optional text and paragraph formatting properties.
///
/// `None` means that the property is not explicitly set and Word may use its
/// default or a paragraph style's value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Formatting {
    /// Font size in points.
    pub font_size: Option<u32>,
    /// Font family or typeface name.
    pub font_family: Option<String>,
    /// Whether bold is enabled.
    pub bold: Option<bool>,
    /// Whether italics are enabled.
    pub italic: Option<bool>,
    /// Whether underline is enabled.
    pub underline: Option<bool>,
    /// Whether subscript is enabled.
    pub subscript: Option<bool>,
    /// Whether superscript is enabled.
    pub superscript: Option<bool>,
    /// Six-digit RGB hexadecimal color.
    pub color: Option<String>,
    /// Paragraph alignment.
    pub alignment: Option<Alignment>,
    /// Built-in Word heading level, from one to six.
    pub heading_level: Option<u8>,
}

impl Formatting {
    /// Applies a formatting command to this set of properties.
    pub fn apply(&mut self, command: FormatCommand) {
        match command {
            FormatCommand::Alignment(value) => self.alignment = Some(value),
            FormatCommand::FontSize(value) => self.font_size = Some(value),
            FormatCommand::FontFamily(value) => self.font_family = Some(value),
            FormatCommand::Bold(value) => self.bold = Some(value),
            FormatCommand::Italic(value) => self.italic = Some(value),
            FormatCommand::Underline(value) => self.underline = Some(value),
            FormatCommand::Subscript(value) => self.subscript = Some(value),
            FormatCommand::Superscript(value) => self.superscript = Some(value),
            FormatCommand::Normal => {
                self.bold = Some(false);
                self.italic = Some(false);
                self.underline = Some(false);
                self.subscript = Some(false);
                self.superscript = Some(false);
            }
            FormatCommand::Color(value) => self.color = Some(value),
            FormatCommand::Heading(value) => self.heading_level = Some(value),
        }
    }

    /// Overlays properties explicitly set in `other`, preserving the rest.
    pub fn overlay(&mut self, other: &Formatting) {
        if other.font_size.is_some() {
            self.font_size = other.font_size;
        }
        if other.font_family.is_some() {
            self.font_family.clone_from(&other.font_family);
        }
        if other.bold.is_some() {
            self.bold = other.bold;
        }
        if other.italic.is_some() {
            self.italic = other.italic;
        }
        if other.underline.is_some() {
            self.underline = other.underline;
        }
        if other.subscript.is_some() {
            self.subscript = other.subscript;
        }
        if other.superscript.is_some() {
            self.superscript = other.superscript;
        }
        if other.color.is_some() {
            self.color.clone_from(&other.color);
        }
        if other.alignment.is_some() {
            self.alignment = other.alignment;
        }
        if other.heading_level.is_some() {
            self.heading_level = other.heading_level;
        }
    }
}
