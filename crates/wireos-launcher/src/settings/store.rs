//! Where the values the user set are kept: one table of rows (app, key,
//! value, when it was set), in SQLite.
//!
//! The store holds what the user set and nothing else: no default, and
//! nothing reconciled with a declaration. It is behind [`Store`], so that
//! the store of a connection, in memory, can become a file of each user's
//! once users log in, without the rest of the service knowing.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

/// What keeps the values a user set.
pub trait Store: Send {
    /// The value the user set for `key` of `app`, if any.
    fn get(&self, app: &str, key: &str) -> Result<Option<Value>, String>;
    /// Sets `key` of `app` to `value`, in place of what it was.
    fn set(&mut self, app: &str, key: &str, value: &Value) -> Result<(), String>;
    /// Forgets the value the user set for `key` of `app`. Whether there
    /// was one.
    fn remove(&mut self, app: &str, key: &str) -> Result<bool, String>;
}

/// The store in SQLite.
pub struct SqliteStore {
    connection: Connection,
}

/// The one table, made if it is not there.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS settings (
    app TEXT NOT NULL,
    key TEXT NOT NULL,
    -- JSON: a boolean, a number, or a string.
    value TEXT NOT NULL,
    -- When it was set, in milliseconds since 1970 in UTC.
    set_at INTEGER NOT NULL,
    PRIMARY KEY (app, key)
) STRICT;
";

fn described(error: rusqlite::Error) -> String {
    format!("the store of settings: {error}")
}

impl SqliteStore {
    /// A store in memory, which lasts as long as the value.
    pub fn in_memory() -> Result<SqliteStore, String> {
        SqliteStore::with(Connection::open_in_memory().map_err(described)?)
    }

    /// The store in the file `path`, made if it does not exist.
    pub fn open(path: &std::path::Path) -> Result<SqliteStore, String> {
        SqliteStore::with(Connection::open(path).map_err(described)?)
    }

    fn with(connection: Connection) -> Result<SqliteStore, String> {
        connection.execute_batch(SCHEMA).map_err(described)?;
        Ok(SqliteStore { connection })
    }
}

fn now_ms() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

impl Store for SqliteStore {
    fn get(&self, app: &str, key: &str) -> Result<Option<Value>, String> {
        let text: Option<String> = self
            .connection
            .query_row(
                "SELECT value FROM settings WHERE app = ?1 AND key = ?2",
                params![app, key],
                |row| row.get(0),
            )
            .optional()
            .map_err(described)?;
        // A row that is not JSON was not written here; it reads as none.
        Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
    }

    fn set(&mut self, app: &str, key: &str, value: &Value) -> Result<(), String> {
        self.connection
            .execute(
                "INSERT INTO settings (app, key, value, set_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (app, key) DO UPDATE SET value = excluded.value, set_at = excluded.set_at",
                params![app, key, value.to_string(), now_ms()],
            )
            .map_err(described)?;
        Ok(())
    }

    fn remove(&mut self, app: &str, key: &str) -> Result<bool, String> {
        let removed = self
            .connection
            .execute(
                "DELETE FROM settings WHERE app = ?1 AND key = ?2",
                params![app, key],
            )
            .map_err(described)?;
        Ok(removed > 0)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_value_is_set_replaced_and_removed() {
        let mut store = SqliteStore::in_memory().unwrap();
        assert_eq!(store.get("notes", "fontSize").unwrap(), None);
        store.set("notes", "fontSize", &json!(18)).unwrap();
        assert_eq!(store.get("notes", "fontSize").unwrap(), Some(json!(18)));
        store.set("notes", "fontSize", &json!(20)).unwrap();
        assert_eq!(store.get("notes", "fontSize").unwrap(), Some(json!(20)));
        // Another app's key of the same name is another row.
        assert_eq!(store.get("calendar", "fontSize").unwrap(), None);
        assert!(store.remove("notes", "fontSize").unwrap());
        assert!(!store.remove("notes", "fontSize").unwrap());
        assert_eq!(store.get("notes", "fontSize").unwrap(), None);
    }

    #[test]
    fn every_scalar_is_kept_as_it_was_set() {
        let mut store = SqliteStore::in_memory().unwrap();
        for (key, value) in [
            ("on", json!(true)),
            ("size", json!(13.5)),
            ("count", json!(-4)),
            ("text", json!("a \"quoted\" value; DROP TABLE settings")),
            ("empty", json!("")),
        ] {
            store.set("app", key, &value).unwrap();
            assert_eq!(store.get("app", key).unwrap(), Some(value));
        }
    }

    #[test]
    fn a_store_in_a_file_is_there_when_it_is_opened_again() {
        let path =
            std::env::temp_dir().join(format!("wireos-settings-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let mut store = SqliteStore::open(&path).unwrap();
            store.set("notes", "fontSize", &json!(22)).unwrap();
        }
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(store.get("notes", "fontSize").unwrap(), Some(json!(22)));
        drop(store);
        std::fs::remove_file(&path).unwrap();
    }
}
