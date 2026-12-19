use crate::parser::commands::FormatCommand;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Formatting {
    pub font_size: Option<u32>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub color: Option<String>,
    pub alignment: Option<Alignment>,
}

impl Formatting {
    pub fn apply(&mut self, command: FormatCommand) {
        match command {
            FormatCommand::Alignment(value) => self.alignment = Some(value),
            FormatCommand::FontSize(value) => self.font_size = Some(value),
            FormatCommand::Bold(value) => self.bold = Some(value),
            FormatCommand::Italic(value) => self.italic = Some(value),
            FormatCommand::Underline(value) => self.underline = Some(value),
            FormatCommand::Normal => {
                self.bold = Some(false);
                self.italic = Some(false);
                self.underline = Some(false);
            }
            FormatCommand::Color(value) => self.color = Some(value),
        }
    }

    pub fn overlay(&mut self, other: &Formatting) {
        if other.font_size.is_some() {
            self.font_size = other.font_size;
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
        if other.color.is_some() {
            self.color.clone_from(&other.color);
        }
        if other.alignment.is_some() {
            self.alignment = other.alignment;
        }
    }
}
