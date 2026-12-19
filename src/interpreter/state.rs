//! Internal interpreter state for formatting scopes.

use crate::document::formatting::Formatting;

#[derive(Clone, Debug, Default)]
pub(crate) struct InterpreterState {
    pub(crate) formatting: Formatting,
    pub(crate) persistent_formatting: Formatting,
    pub(crate) text_scope: bool,
}
