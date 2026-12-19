//! Executes parsed source instructions into an intermediate document.

mod executor;
mod packs;
mod state;

pub use executor::{InterpretError, interpret, interpret_with_asset_dir};
