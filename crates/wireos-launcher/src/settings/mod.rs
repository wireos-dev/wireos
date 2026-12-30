//! Unified settings: every app's settings, (app, key) → value, in one
//! store that the launcher service keeps for the user, as
//! `docs/unified-settings.md` describes them (design decision 31).
//!
//! Each app declares its settings in a file that comes with it; the
//! service reads every declaration as it starts ([`load`]), keeps what
//! the user set in a [`Store`], and gives an app each value reconciled
//! with its declaration ([`value::read`]). An app reads and sets its own
//! over the system channel; the Settings app reads and sets every app's.

use serde_json::{Map, Value};

pub mod adapter;
pub mod declaration;
pub mod load;
pub mod preview;
pub mod store;
pub mod value;

pub use declaration::{Adapter, Declaration, Format, Kind, Setting};
pub use store::{SqliteStore, Store};

/// The app ID of the system's own settings, such as the model.
pub const SYSTEM: &str = "system";

/// The key of the system's setting of the model, OpenRouter's ID of
/// the one the agent asks (design decision 36).
pub const MODEL: &str = "model";

/// The models of [`MODEL`] that a public demo offers on the server's
/// key, the cheapest: GPT-6 Luna, the default, and DeepSeek V4.1 Flash,
/// which costs less still. The others are shown and cannot be chosen
/// there unless the user gave their own key (design decision 36).
pub const DEMO_MODELS: [&str; 2] = ["openai/gpt-6-luna", "deepseek/deepseek-v4.1-flash"];

/// Why a model not in [`DEMO_MODELS`] cannot be chosen on a demo, as the
/// Settings app shows it after the model's title.
pub const DEMO_UNAVAILABLE: &str = "unavailable in demo mode";

/// The system's declaration, which comes with the launcher service.
const SYSTEM_DECLARATION: &str = include_str!("system.json");

/// The system's own declaration.
pub fn system_declaration() -> Declaration {
    Declaration::parse(SYSTEM_DECLARATION, SYSTEM).expect("the system's declaration is valid")
}

/// A store that keeps nothing, for the moment a store is moved.
struct Nowhere;

impl Store for Nowhere {
    fn get(&self, _app: &str, _key: &str) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn set(&mut self, _app: &str, _key: &str, _value: &Value) -> Result<(), String> {
        Err("no store".to_owned())
    }
    fn remove(&mut self, _app: &str, _key: &str) -> Result<bool, String> {
        Err("no store".to_owned())
    }
}

/// A setting whose value, as an app reads it, changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub app: String,
    pub key: String,
    pub value: Value,
}

/// The settings of one user: the apps' declarations and the store of
/// what the user set.
pub struct Settings {
    declarations: Vec<Declaration>,
    store: Box<dyn Store>,
}

impl Settings {
    /// The settings that `declarations` declare, the user's values kept in
    /// `store`. The first declaration of an app is the one taken.
    pub fn new(declarations: Vec<Declaration>, store: Box<dyn Store>) -> Settings {
        let mut unique: Vec<Declaration> = Vec::with_capacity(declarations.len());
        for declaration in declarations {
            if !unique.iter().any(|other| other.app == declaration.app) {
                unique.push(declaration);
            }
        }
        Settings {
            declarations: unique,
            store,
        }
    }

    /// The settings that `declarations` declare, kept in memory for as
    /// long as the value lasts: a connection's, until users log in.
    pub fn in_memory(declarations: Vec<Declaration>) -> Settings {
        let store = SqliteStore::in_memory().expect("SQLite opens a database in memory");
        Settings::new(declarations, Box::new(store))
    }

    /// Takes `declarations` in place of the ones there were, as when the
    /// apps are upgraded, keeping what the user set: each value is
    /// reconciled with the new declaration as it is read.
    pub fn redeclare(&mut self, declarations: Vec<Declaration>) {
        let store = std::mem::replace(&mut self.store, Box::new(Nowhere));
        *self = Settings::new(declarations, store);
    }

    /// Every declaration, in the order they were given.
    pub fn declarations(&self) -> &[Declaration] {
        &self.declarations
    }

    /// The declaration of `app`, if it declared settings.
    pub fn declaration(&self, app: &str) -> Option<&Declaration> {
        self.declarations
            .iter()
            .find(|declaration| declaration.app == app)
    }

    /// What the user set for `key` of `app`, as it is stored. A store
    /// that fails is said in the log, and reads as nothing set.
    fn stored(&self, app: &str, key: &str) -> Option<Value> {
        self.store.get(app, key).unwrap_or_else(|error| {
            eprintln!("settings: {error}");
            None
        })
    }

    /// Whether the user set `key` of `app` to a value the declaration
    /// admits, reconciled: what Reset would change.
    pub fn is_set(&self, app: &str, key: &str) -> bool {
        let Some(setting) = self.declaration(app).and_then(|found| found.setting(key)) else {
            return false;
        };
        self.stored(app, key)
            .is_some_and(|stored| value::counts(setting, &stored))
    }

    /// The value of `key` of `app` as the app reads it.
    pub fn value(&self, app: &str, key: &str) -> Option<Value> {
        let setting = self.declaration(app)?.setting(key)?;
        Some(value::read(setting, self.stored(app, key).as_ref()))
    }

    /// Every setting `app` declared, with the value it reads.
    pub fn values(&self, app: &str) -> Option<Map<String, Value>> {
        let declaration = self.declaration(app)?;
        let read = |setting: &Setting| {
            let stored = self.stored(app, &setting.key);
            (setting.key.clone(), value::read(setting, stored.as_ref()))
        };
        Some(declaration.settings.iter().map(read).collect())
    }

    /// The setting `key` of `app`, or why there is none.
    fn setting(&self, app: &str, key: &str) -> Result<Setting, String> {
        let declaration = self
            .declaration(app)
            .ok_or_else(|| format!("{app} has no settings"))?;
        let setting = declaration.setting(key);
        setting
            .cloned()
            .ok_or_else(|| format!("{app} has no setting {key}"))
    }

    /// Sets `key` of `app` to `value`, which its declaration must admit.
    /// The change, if what the app reads changed.
    pub fn set(&mut self, app: &str, key: &str, value: &Value) -> Result<Option<Change>, String> {
        let setting = self.setting(app, key)?;
        let admitted = value::admit(&setting, value).map_err(|why| format!("{key}: {why}"))?;
        let before = self.value(app, key);
        self.store.set(app, key, &admitted)?;
        Ok(self.changed(app, key, before))
    }

    /// Forgets what the user set for `key` of `app`, which reads as its
    /// default again. The change, if what the app reads changed.
    pub fn reset(&mut self, app: &str, key: &str) -> Result<Option<Change>, String> {
        self.setting(app, key)?;
        let before = self.value(app, key);
        self.store.remove(app, key)?;
        Ok(self.changed(app, key, before))
    }

    /// Restores the defaults of `app`: forgets what the user set for
    /// every key it declares. A value of a key it no longer declares
    /// stays, unseen, as reading leaves it. The changes.
    pub fn reset_app(&mut self, app: &str) -> Result<Vec<Change>, String> {
        let declaration = self
            .declaration(app)
            .ok_or_else(|| format!("{app} has no settings"))?;
        let keys: Vec<String> = declaration
            .settings
            .iter()
            .map(|setting| setting.key.clone())
            .collect();
        let mut changes = Vec::new();
        for key in keys {
            changes.extend(self.reset(app, &key)?);
        }
        Ok(changes)
    }

    fn changed(&self, app: &str, key: &str, before: Option<Value>) -> Option<Change> {
        let value = self.value(app, key)?;
        (before.as_ref() != Some(&value)).then(|| Change {
            app: app.to_owned(),
            key: key.to_owned(),
            value,
        })
    }
}

#[cfg(test)]
mod declaration_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod reconcile_tests;
#[cfg(test)]
mod tests;
