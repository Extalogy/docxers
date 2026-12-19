use std::collections::HashMap;

use crate::document::formatting::Formatting;

#[derive(Clone, Debug, Default)]
pub struct PackStore {
    packs: HashMap<String, Formatting>,
}

impl PackStore {
    pub fn insert(&mut self, name: String, formatting: Formatting) -> Result<(), String> {
        if self.packs.contains_key(&name) {
            return Err(format!("pack '{name}' is already defined"));
        }
        self.packs.insert(name, formatting);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Formatting> {
        self.packs.get(name)
    }
}
