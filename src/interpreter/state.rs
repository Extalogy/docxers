use crate::document::formatting::Formatting;

#[derive(Clone, Debug, Default)]
pub struct InterpreterState {
    pub formatting: Formatting,
    pub persistent_formatting: Formatting,
    pub text_scope: bool,
}
