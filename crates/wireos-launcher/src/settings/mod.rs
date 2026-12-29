//! Unified settings: every app's settings, (app, key) → value, in one
//! store that the launcher service keeps for the user, as
//! `docs/unified-settings.md` describes them (design decision 31).

pub mod declaration;
pub mod store;
pub mod value;

pub use declaration::{Adapter, Declaration, Format, Kind, Setting};
pub use store::{SqliteStore, Store};

#[cfg(test)]
mod declaration_tests;
