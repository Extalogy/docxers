//! Internal interpreter state for formatting scopes.

use crate::document::formatting::Formatting;

/// Mutable formatting state used while executing a source document.
#[derive(Clone, Debug, Default)]
pub(crate) struct InterpreterState {
    /// Current formatting, including block-local overrides.
    pub(crate) formatting: Formatting,
    /// Formatting properties marked persistent.
    pub(crate) persistent_formatting: Formatting,
    /// Whether execution is currently inside a text block.
    pub(crate) text_scope: bool,
}
