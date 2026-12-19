//! Internal storage for named formatting packs.

use std::collections::HashMap;

use crate::document::formatting::Formatting;

/// A collection of uniquely named reusable formatting packs.
#[derive(Clone, Debug, Default)]
pub(crate) struct PackStore {
    packs: HashMap<String, Formatting>,
}

impl PackStore {
    /// Inserts a pack and rejects duplicate names.
    pub(crate) fn insert(&mut self, name: String, formatting: Formatting) -> Result<(), String> {
        if self.packs.contains_key(&name) {
            return Err(format!("pack '{name}' is already defined"));
        }
        self.packs.insert(name, formatting);
        Ok(())
    }

    /// Returns a previously registered pack by name.
    pub(crate) fn get(&self, name: &str) -> Option<&Formatting> {
        self.packs.get(name)
    }
}
