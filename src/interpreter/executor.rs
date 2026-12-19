use std::error::Error;
use std::fmt;

use crate::document::model::Document;
use crate::parser::commands::{Instruction, Located};

use super::packs::PackStore;
use super::state::InterpreterState;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterpretError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for InterpretError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.message)
    }
}

impl Error for InterpretError {}

pub fn interpret(instructions: &[Located<Instruction>]) -> Result<Document, InterpretError> {
    let mut document = Document::new("output");
    let mut state = InterpreterState::default();
    let mut packs = PackStore::default();

    for located in instructions {
        match &located.value {
            Instruction::Filename(name) => document.filename = name.clone(),
            Instruction::DefinePack { name, formatting } => packs
                .insert(name.clone(), formatting.clone())
                .map_err(|message| error(located.line, message))?,
            Instruction::SetFormatting { command, persist } => {
                state.formatting.apply(command.clone());
                if *persist {
                    state.persistent_formatting.apply(command.clone());
                }
            }
            Instruction::Unpack(name) => {
                let pack = packs
                    .get(name)
                    .ok_or_else(|| error(located.line, format!("unknown pack '{name}'")))?;
                state.formatting.overlay(pack);
            }
            Instruction::TextStart => {
                state.text_scope = true;
                state.formatting = state.persistent_formatting.clone();
            }
            Instruction::TextEnd => {
                state.text_scope = false;
                state.formatting = state.persistent_formatting.clone();
            }
            Instruction::Text(text) => {
                let formatting = if state.text_scope {
                    state.formatting.clone()
                } else {
                    Default::default()
                };
                document.push_text(text.clone(), formatting);
            }
        }
    }

    Ok(document)
}

fn error(line: usize, message: impl Into<String>) -> InterpretError {
    InterpretError {
        line,
        message: message.into(),
    }
}
