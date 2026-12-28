//! An app's system menu, as the app describes it in the area `menu` of the
//! system channel: a tree of items, which the system UI draws and the
//! launcher service checks.
//!
//! An app sends its whole system menu with `menu.set`, and the service keeps it
//! as it is parsed here: bounded, with every field checked and nothing
//! the service does not know. Only what is kept is passed on, so the
//! system UI never sees what the app wrote, only the system menu the service
//! made of it.
//!
//! An item may have shortcuts: keys that pick it when they are pressed
//! with the modifier of the platform's shortcuts, Command on a Mac and
//! Control elsewhere, which the display names. The app says only the
//! key, so that it need not know the platform.

use std::collections::HashSet;

use serde_json::{Map, Value, json};
use viewwire_sdk::{KeyEvent, ShortcutModifier};

use super::{Action, Failure, Outcome, event, no_such_method};

/// The most items a system menu has, counting the items in groups and not the
/// groups.
pub const MAX_ITEMS: usize = 64;
/// The most groups a system menu has.
pub const MAX_GROUPS: usize = 16;
/// The longest label, in characters (Unicode scalar values).
pub const MAX_LABEL_CHARS: usize = 64;
/// The longest `id`, in bytes, each an ASCII letter, a digit, `.`, `_`,
/// or `-`.
pub const MAX_ID_LENGTH: usize = 64;
/// The most shortcuts of an item.
pub const MAX_SHORTCUTS: usize = 4;

/// An item the user can pick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// What the app is told when the item is picked.
    pub id: String,
    pub label: String,
    /// Whether it shows a check mark, or in a radio group, the dot.
    pub checked: bool,
    /// Whether it can be picked; one that cannot is drawn dimmed.
    pub enabled: bool,
    /// The keys that pick it with the modifier of the platform's
    /// shortcuts, each one character, as a W3C `key` value is; the first
    /// is the one the system menu shows.
    pub shortcuts: Vec<String>,
}

impl Item {
    /// Whether `event` is a key of one of the item's shortcuts, pressed
    /// with `modifier` and neither Alt nor the other of Control and Meta.
    /// Shift is let be, since on many layouts it is what makes `+` of
    /// `=`.
    fn is_shortcut(&self, event: &KeyEvent, modifier: ShortcutModifier) -> bool {
        let held = match modifier {
            ShortcutModifier::Control => event.control && !event.meta,
            ShortcutModifier::Meta => event.meta && !event.control,
        };
        held && !event.alt && self.shortcuts.contains(&event.key)
    }
}

/// What a system menu holds at its top level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Item(Item),
    /// A section under a heading, of items only: a system menu is two levels
    /// deep at most. In a radio group at most one item is checked.
    Group {
        label: String,
        radio: bool,
        items: Vec<Item>,
    },
}

/// An app's system menu, checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Menu {
    pub entries: Vec<Entry>,
}

/// The keys of `object` must be among `known`: what the service does not
/// know is refused, not passed over, so that a system menu means one thing.
fn only(object: &Map<String, Value>, known: &[&str], what: &str) -> Result<(), Failure> {
    match object.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(Failure::params(format!(
            "{what} has an unknown field {key}"
        ))),
        None => Ok(()),
    }
}

/// Characters a label may not have: control characters, and those that
/// reorder the text around them, which would let a label show other
/// text than it seems to have.
fn forbidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn label(object: &Map<String, Value>, what: &str) -> Result<String, Failure> {
    let Some(Value::String(text)) = object.get("label") else {
        return Err(Failure::params(format!("{what}.label is not a string")));
    };
    let count = text.chars().count();
    if count == 0 || count > MAX_LABEL_CHARS || text.chars().any(forbidden) {
        return Err(Failure::params(format!(
            "{what}.label is empty, longer than {MAX_LABEL_CHARS} characters, or has a control character"
        )));
    }
    Ok(text.clone())
}

fn flag(
    object: &Map<String, Value>,
    name: &str,
    default: bool,
    what: &str,
) -> Result<bool, Failure> {
    match object.get(name) {
        None => Ok(default),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(Failure::params(format!("{what}.{name} is not a boolean"))),
    }
}

/// Whether `key` can be a shortcut: one character, as a W3C `key` value
/// of a key that produces one, and neither a space nor a control
/// character.
fn is_shortcut_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if !c.is_whitespace() && !forbidden(c))
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LENGTH
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Parses system menus, and counts what they hold against the limits.
#[derive(Default)]
struct Parser {
    items: usize,
    groups: usize,
    ids: HashSet<String>,
    shortcuts: HashSet<String>,
}

impl Parser {
    fn item(&mut self, object: &Map<String, Value>, what: &str) -> Result<Item, Failure> {
        only(
            object,
            &["id", "label", "checked", "enabled", "shortcuts"],
            what,
        )?;
        self.items += 1;
        if self.items > MAX_ITEMS {
            return Err(Failure::params(format!(
                "a menu has at most {MAX_ITEMS} items"
            )));
        }
        let id = match object.get("id") {
            Some(Value::String(id)) if is_id(id) => id.clone(),
            _ => {
                return Err(Failure::params(format!(
                    "{what}.id is not 1 to {MAX_ID_LENGTH} letters, digits, '.', '_', or '-'"
                )));
            }
        };
        if !self.ids.insert(id.clone()) {
            return Err(Failure::params(format!("two items have the id {id}")));
        }
        Ok(Item {
            label: label(object, what)?,
            checked: flag(object, "checked", false, what)?,
            enabled: flag(object, "enabled", true, what)?,
            shortcuts: self.shortcuts(object, what)?,
            id,
        })
    }

    /// The shortcuts of an item, none if it has the field not: at most
    /// four keys, none of them another item's or the same twice.
    fn shortcuts(
        &mut self,
        object: &Map<String, Value>,
        what: &str,
    ) -> Result<Vec<String>, Failure> {
        let Some(value) = object.get("shortcuts") else {
            return Ok(Vec::new());
        };
        let wrong = || {
            Failure::params(format!(
                "{what}.shortcuts is not a list of at most {MAX_SHORTCUTS} keys, each one character"
            ))
        };
        let Value::Array(keys) = value else {
            return Err(wrong());
        };
        if keys.len() > MAX_SHORTCUTS {
            return Err(wrong());
        }
        let mut parsed = Vec::with_capacity(keys.len());
        for key in keys {
            let Value::String(key) = key else {
                return Err(wrong());
            };
            if !is_shortcut_key(key) {
                return Err(wrong());
            }
            if !self.shortcuts.insert(key.clone()) {
                return Err(Failure::params(format!(
                    "{what}.shortcuts has {key}, which another shortcut has"
                )));
            }
            parsed.push(key.clone());
        }
        Ok(parsed)
    }

    fn entry(&mut self, value: &Value, what: &str) -> Result<Entry, Failure> {
        let Value::Object(object) = value else {
            return Err(Failure::params(format!("{what} is not an object")));
        };
        let Some(items) = object.get("items") else {
            return Ok(Entry::Item(self.item(object, what)?));
        };
        only(object, &["label", "items", "radio"], what)?;
        self.groups += 1;
        if self.groups > MAX_GROUPS {
            return Err(Failure::params(format!(
                "a menu has at most {MAX_GROUPS} groups"
            )));
        }
        let Value::Array(items) = items else {
            return Err(Failure::params(format!("{what}.items is not a list")));
        };
        let label = label(object, what)?;
        let radio = flag(object, "radio", false, what)?;
        let mut parsed = Vec::with_capacity(items.len().min(MAX_ITEMS));
        for (index, item) in items.iter().enumerate() {
            let what = format!("{what}.items[{index}]");
            // A group in a group is a third level, which a system menu has not.
            let Value::Object(item) = item else {
                return Err(Failure::params(format!("{what} is not an object")));
            };
            if item.contains_key("items") {
                return Err(Failure::params(format!("{what} is a group in a group")));
            }
            parsed.push(self.item(item, &what)?);
        }
        if radio && parsed.iter().filter(|item| item.checked).count() > 1 {
            return Err(Failure::params(format!(
                "{what} is a radio group with two items checked"
            )));
        }
        Ok(Entry::Group {
            label,
            radio,
            items: parsed,
        })
    }
}

impl Menu {
    /// The system menu of the parameters of `menu.set`, `items`, checked
    /// against the limits.
    pub fn parse(params: &Map<String, Value>) -> Result<Menu, Failure> {
        only(params, &["items"], "params")?;
        let Some(Value::Array(entries)) = params.get("items") else {
            return Err(Failure::params("items is not a list"));
        };
        // Counted before anything is parsed, so that a long list costs
        // nothing.
        if entries.len() > MAX_ITEMS {
            return Err(Failure::params(format!(
                "a menu has at most {MAX_ITEMS} items"
            )));
        }
        let mut parser = Parser::default();
        let entries = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| parser.entry(entry, &format!("items[{index}]")))
            .collect::<Result<_, _>>()?;
        Ok(Menu { entries })
    }

    /// Whether the system menu has nothing in it: such a system menu is no
    /// system menu.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `id` is an item of the system menu that can be picked.
    pub fn can_pick(&self, id: &str) -> bool {
        let pickable = |item: &Item| item.id == id && item.enabled;
        self.entries.iter().any(|entry| match entry {
            Entry::Item(item) => pickable(item),
            Entry::Group { items, .. } => items.iter().any(pickable),
        })
    }

    /// The item whose shortcut `event` is, with `modifier` the one of
    /// the display's platform, whether it can be picked or not.
    pub fn shortcut(&self, event: &KeyEvent, modifier: ShortcutModifier) -> Option<&Item> {
        let mut items = self.entries.iter().flat_map(|entry| match entry {
            Entry::Item(item) => std::slice::from_ref(item),
            Entry::Group { items, .. } => items.as_slice(),
        });
        items.find(|item| item.is_shortcut(event, modifier))
    }

    /// The system menu as JSON, every field written out, as the system UI is
    /// sent it.
    pub fn to_json(&self) -> Value {
        let item = |item: &Item| {
            json!({
                "id": item.id,
                "label": item.label,
                "checked": item.checked,
                "enabled": item.enabled,
                "shortcuts": item.shortcuts,
            })
        };
        let entries: Vec<Value> = self
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Item(one) => item(one),
                Entry::Group {
                    label,
                    radio,
                    items,
                } => json!({
                    "label": label,
                    "radio": radio,
                    "items": items.iter().map(item).collect::<Vec<_>>(),
                }),
            })
            .collect();
        Value::Array(entries)
    }
}

/// Answers the request for `action`, the part of the method's name after
/// `menu.`: `set`, the one method of the area.
pub fn handle(action: &str, params: &Map<String, Value>) -> Result<Outcome, Failure> {
    match action {
        "set" => Ok(Outcome::doing(Action::SetMenu(Menu::parse(params)?))),
        _ => Err(no_such_method()),
    }
}

/// `menu.picked`, to the app whose item `id` the user picked.
pub fn picked(id: &str) -> Vec<u8> {
    event("menu.picked", json!({"id": id}))
}

#[cfg(test)]
mod tests;
