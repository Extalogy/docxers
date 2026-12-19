use crate::document::formatting::{Alignment, Formatting};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located<T> {
    pub line: usize,
    pub value: T,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Instruction {
    Filename(String),
    DefinePack {
        name: String,
        formatting: Formatting,
    },
    SetFormatting {
        command: FormatCommand,
        persist: bool,
    },
    Unpack(String),
    TextStart,
    TextEnd,
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatCommand {
    Alignment(Alignment),
    FontSize(u32),
    Bold(bool),
    Italic(bool),
    Underline(bool),
    Normal,
    Color(String),
}
