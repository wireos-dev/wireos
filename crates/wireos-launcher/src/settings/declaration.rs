//! An app's declaration of its settings: what each is called, its type,
//! its bounds, and its default, read from a JSON file that comes with
//! the app (`docs/unified-settings.md`).
//!
//! A declaration is untrusted: it comes from a repository of apps or from
//! an image. Every part of it is checked and bounded here, and one that
//! breaks any rule is refused whole, so that the app has no settings
//! rather than settings the system half understands.

use serde_json::{Map, Value};

use super::preview::parse_preview;
use super::value::{admit, string_ok};

/// The longest declaration file that is read, in bytes.
pub const MAX_DECLARATION_LENGTH: u64 = 32 * 1024;
/// The most settings an app declares.
pub const MAX_SETTINGS: usize = 64;
/// The longest key, in bytes.
pub const MAX_KEY_LENGTH: usize = 64;
/// The longest string value, in bytes.
pub const MAX_STRING_LENGTH: usize = 1024;
/// The longest title of a setting or of a choice, in characters.
pub const MAX_TITLE_CHARS: usize = 64;
/// The longest description of a setting, in characters.
pub const MAX_DESCRIPTION_CHARS: usize = 256;
/// The most values of an `enum` written in the declaration.
pub const MAX_ENUM_VALUES: usize = 64;
/// The most values of an `enum` read from a directory, `enumFrom`.
pub const MAX_ENUM_FROM_VALUES: usize = 4096;
/// The largest magnitude of a bound, a step, or a number's default: the
/// largest whole number every JSON implementation keeps exact, 2^53 - 1.
pub const MAX_NUMBER: f64 = 9_007_199_254_740_991.0;

/// What kind of value a setting holds, and what bounds it.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Boolean,
    /// A number, a whole one if `integer`, at least `minimum` and at most
    /// `maximum`, and a whole number of `step`s from `minimum`, or from
    /// zero without one.
    Number {
        integer: bool,
        minimum: Option<f64>,
        maximum: Option<f64>,
        step: Option<f64>,
    },
    /// A string of at most `max_length` characters, and in any case at
    /// most [`MAX_STRING_LENGTH`] bytes, with no control character.
    Text {
        max_length: Option<usize>,
    },
    /// One of `values`, each shown as its title. The values of a choice
    /// read from a directory of an image, `enumFrom`, are filled in when
    /// the image is found; until then it has only `""`.
    Choice {
        values: Vec<String>,
        titles: Option<Vec<String>>,
        /// For each value, the drawing the Settings app shows it with,
        /// checked by [`parse_preview`]; only of a choice written in the
        /// declaration.
        previews: Option<Vec<Value>>,
        from: Option<String>,
        default_title: Option<String>,
    },
}

/// One setting, as its app declared it.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub kind: Kind,
    pub default: Value,
}

/// How an adapted port is given its settings: a file the service writes
/// before the program starts and binds read-only into its sandbox.
#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    /// The path of the file in the sandbox.
    pub file: String,
    pub format: Format,
    /// For each key, the name the program reads it by; a key without one
    /// is not written.
    pub names: Vec<(String, String)>,
}

/// The formats an adapter writes. Only `key-value` so far; the others
/// that `docs/unified-settings.md` names are added with the first port
/// that needs one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `name = value`, a line for each, as Ghostty's configuration is.
    KeyValue,
}

/// An app's declaration, checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    /// The app's ID: its program, or the port it is the image of.
    pub app: String,
    pub settings: Vec<Setting>,
    pub adapter: Option<Adapter>,
}

impl Declaration {
    /// Parses the declaration of the app `app` from `text`.
    pub fn parse(text: &str, app: &str) -> Result<Declaration, String> {
        let value: Value =
            serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
        let Value::Object(object) = value else {
            return Err("not an object".to_owned());
        };
        let mut fields = Fields::new(object, "the declaration");
        let named = fields.string("app")?.ok_or("no app")?;
        if named != app {
            return Err(format!("it is the declaration of {named}, not of {app}"));
        }
        let list = fields.array("settings")?.ok_or("no settings")?;
        if list.len() > MAX_SETTINGS {
            return Err(format!("more than {MAX_SETTINGS} settings"));
        }
        let mut settings: Vec<Setting> = Vec::with_capacity(list.len());
        for (index, item) in list.into_iter().enumerate() {
            let setting =
                parse_setting(item).map_err(|why| format!("setting {}: {why}", index + 1))?;
            if settings.iter().any(|other| other.key == setting.key) {
                return Err(format!("{} is declared twice", setting.key));
            }
            settings.push(setting);
        }
        let adapter = match fields.take("adapter") {
            None => None,
            Some(value) => {
                Some(parse_adapter(value, &settings).map_err(|why| format!("adapter: {why}"))?)
            }
        };
        fields.done()?;
        Ok(Declaration {
            app: app.to_owned(),
            settings,
            adapter,
        })
    }

    /// The setting `key`, if it is declared.
    pub fn setting(&self, key: &str) -> Option<&Setting> {
        self.settings.iter().find(|setting| setting.key == key)
    }
}

/// The fields of a JSON object, taken one by one; [`Fields::done`] refuses
/// any that was not taken, so that a misspelt field is an error and not a
/// bound that silently does not hold.
struct Fields {
    object: Map<String, Value>,
    what: &'static str,
}

impl Fields {
    fn new(object: Map<String, Value>, what: &'static str) -> Fields {
        Fields { object, what }
    }

    fn take(&mut self, name: &str) -> Option<Value> {
        self.object.remove(name)
    }

    fn string(&mut self, name: &str) -> Result<Option<String>, String> {
        match self.take(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(format!("{name} is not a string")),
        }
    }

    fn array(&mut self, name: &str) -> Result<Option<Vec<Value>>, String> {
        match self.take(name) {
            None => Ok(None),
            Some(Value::Array(items)) => Ok(Some(items)),
            Some(_) => Err(format!("{name} is not an array")),
        }
    }

    fn number(&mut self, name: &str) -> Result<Option<f64>, String> {
        match self.take(name) {
            None => Ok(None),
            Some(Value::Number(number)) => {
                let number = number.as_f64().filter(|number| number.abs() <= MAX_NUMBER);
                number.map(Some).ok_or(format!("{name} is too large"))
            }
            Some(_) => Err(format!("{name} is not a number")),
        }
    }

    fn done(self) -> Result<(), String> {
        match self.object.keys().next() {
            None => Ok(()),
            Some(name) => Err(format!("{} has the unknown field {name}", self.what)),
        }
    }
}

/// Whether `key` is a key: 1 to [`MAX_KEY_LENGTH`] ASCII letters, digits,
/// `.`, `_`, or `-`.
pub fn key_ok(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY_LENGTH
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// A title, or a description: 1 to `most` characters, none of them a
/// control character or a line separator.
fn text(value: String, name: &str, most: usize) -> Result<String, String> {
    let count = value.chars().count();
    if count == 0 || count > most || !string_ok(&value) {
        return Err(format!(
            "{name} is not 1 to {most} characters without a control character"
        ));
    }
    Ok(value)
}

fn parse_setting(item: Value) -> Result<Setting, String> {
    let Value::Object(object) = item else {
        return Err("not an object".to_owned());
    };
    let mut fields = Fields::new(object, "the setting");
    let key = fields.string("key")?.ok_or("no key")?;
    if !key_ok(&key) {
        return Err(format!(
            "the key is not 1 to {MAX_KEY_LENGTH} letters, digits, ., _, or -"
        ));
    }
    let in_key = |why: String| format!("{key}: {why}");
    let title = text(
        fields
            .string("title")?
            .ok_or("no title")
            .map_err(|why| in_key(why.to_owned()))?,
        "title",
        MAX_TITLE_CHARS,
    )
    .map_err(in_key)?;
    let description = match fields.string("description").map_err(in_key)? {
        Some(value) => Some(text(value, "description", MAX_DESCRIPTION_CHARS).map_err(in_key)?),
        None => None,
    };
    let kind = parse_kind(&mut fields).map_err(in_key)?;
    let default = fields
        .take("default")
        .ok_or_else(|| in_key("no default".to_owned()))?;
    fields.done().map_err(in_key)?;
    let setting = Setting {
        key: key.clone(),
        title,
        description,
        kind,
        default: Value::Null,
    };
    let default = admit(&setting, &default).map_err(|why| in_key(format!("the default: {why}")))?;
    Ok(Setting { default, ..setting })
}

fn parse_kind(fields: &mut Fields) -> Result<Kind, String> {
    let kind = fields.string("type")?.ok_or("no type")?;
    match kind.as_str() {
        "boolean" => Ok(Kind::Boolean),
        "integer" | "number" => parse_number(fields, kind == "integer"),
        "string" => parse_string(fields),
        _ => Err(format!(
            "the type {kind} is not boolean, integer, number, or string"
        )),
    }
}

fn parse_number(fields: &mut Fields, integer: bool) -> Result<Kind, String> {
    let minimum = fields.number("minimum")?;
    let maximum = fields.number("maximum")?;
    let step = fields.number("step")?;
    let whole = |value: Option<f64>| value.is_none_or(|value| value.fract() == 0.0);
    if integer && !(whole(minimum) && whole(maximum) && whole(step)) {
        return Err("a bound or the step of an integer is not a whole number".to_owned());
    }
    if let (Some(minimum), Some(maximum)) = (minimum, maximum)
        && minimum > maximum
    {
        return Err("the minimum is more than the maximum".to_owned());
    }
    if step.is_some_and(|step| step <= 0.0) {
        return Err("the step is not more than zero".to_owned());
    }
    Ok(Kind::Number {
        integer,
        minimum,
        maximum,
        step,
    })
}

fn parse_string(fields: &mut Fields) -> Result<Kind, String> {
    let max_length = fields.number("maxLength")?;
    let values = fields.array("enum")?;
    let titles = fields.array("enumTitles")?;
    let previews = fields.array("enumPreviews")?;
    let from = fields.string("enumFrom")?;
    let default_title = fields.string("enumDefaultTitle")?;
    if let Some(max_length) = max_length {
        if values.is_some() || from.is_some() {
            return Err("a choice has no maxLength".to_owned());
        }
        if max_length.fract() != 0.0 || !(1.0..=MAX_STRING_LENGTH as f64).contains(&max_length) {
            return Err(format!(
                "maxLength is not a whole number from 1 to {MAX_STRING_LENGTH}"
            ));
        }
        return Ok(Kind::Text {
            max_length: Some(max_length as usize),
        });
    }
    match (values, from) {
        (None, None) => {
            if titles.is_some() || previews.is_some() || default_title.is_some() {
                return Err("titles of choices, but no choices".to_owned());
            }
            Ok(Kind::Text { max_length: None })
        }
        (Some(_), Some(_)) => Err("both enum and enumFrom".to_owned()),
        (Some(values), None) => {
            if default_title.is_some() {
                return Err("enumDefaultTitle is for enumFrom".to_owned());
            }
            let values = choices(values)?;
            let titles = match titles {
                None => None,
                Some(titles) if titles.len() == values.len() => Some(
                    titles
                        .into_iter()
                        .map(|title| match title {
                            Value::String(title) => {
                                text(title, "a title of a choice", MAX_TITLE_CHARS)
                            }
                            _ => Err("a title of a choice is not a string".to_owned()),
                        })
                        .collect::<Result<Vec<String>, String>>()?,
                ),
                Some(_) => return Err("enumTitles is not as long as enum".to_owned()),
            };
            let previews = match previews {
                None => None,
                Some(previews) if previews.len() == values.len() => Some(
                    previews
                        .into_iter()
                        .zip(&values)
                        .map(|(preview, value)| {
                            parse_preview(preview)
                                .map_err(|why| format!("the preview of {value}: {why}"))
                        })
                        .collect::<Result<Vec<Value>, String>>()?,
                ),
                Some(_) => return Err("enumPreviews is not as long as enum".to_owned()),
            };
            Ok(Kind::Choice {
                values,
                titles,
                previews,
                from: None,
                default_title: None,
            })
        }
        (None, Some(from)) => {
            if titles.is_some() || previews.is_some() {
                return Err("the choices of enumFrom have no enumTitles or enumPreviews".to_owned());
            }
            if !path_ok(&from) {
                return Err("enumFrom is not an absolute path inside the image".to_owned());
            }
            let default_title = match default_title {
                Some(title) => Some(text(title, "enumDefaultTitle", MAX_TITLE_CHARS)?),
                None => None,
            };
            Ok(Kind::Choice {
                values: vec![String::new()],
                titles: None,
                previews: None,
                from: Some(from),
                default_title,
            })
        }
    }
}

/// The values of an `enum`: 1 to [`MAX_ENUM_VALUES`] strings, each a
/// value a string setting may have, no two alike.
fn choices(values: Vec<Value>) -> Result<Vec<String>, String> {
    if values.is_empty() || values.len() > MAX_ENUM_VALUES {
        return Err(format!("enum has not 1 to {MAX_ENUM_VALUES} values"));
    }
    let mut taken: Vec<String> = Vec::with_capacity(values.len());
    for value in values {
        let Value::String(value) = value else {
            return Err("a value of enum is not a string".to_owned());
        };
        if value.len() > MAX_STRING_LENGTH || !string_ok(&value) {
            return Err("a value of enum is too long or has a control character".to_owned());
        }
        if taken.contains(&value) {
            return Err(format!("enum has {value} twice"));
        }
        taken.push(value);
    }
    Ok(taken)
}

/// A path in an image: absolute, of components made of letters, digits,
/// and `+`, `.`, `_`, `-`, none of them `.` or `..`, as the manifest's
/// paths are.
pub fn path_ok(value: &str) -> bool {
    let component_ok = |component: &str| {
        !component.is_empty()
            && component != "."
            && component != ".."
            && component
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+._-".contains(&byte))
    };
    value
        .strip_prefix('/')
        .is_some_and(|rest| rest.split('/').all(component_ok))
}

fn parse_adapter(value: Value, settings: &[Setting]) -> Result<Adapter, String> {
    let Value::Object(object) = value else {
        return Err("not an object".to_owned());
    };
    let mut fields = Fields::new(object, "the adapter");
    let file = fields.string("file")?.ok_or("no file")?;
    if !path_ok(&file) {
        return Err("file is not an absolute path inside the image".to_owned());
    }
    let format = match fields.string("format")?.ok_or("no format")?.as_str() {
        "key-value" => Format::KeyValue,
        other => return Err(format!("the format {other} is not key-value")),
    };
    let Some(Value::Object(table)) = fields.take("names") else {
        return Err("names is not an object".to_owned());
    };
    let mut names = Vec::with_capacity(table.len());
    for (key, name) in table {
        if !settings.iter().any(|setting| setting.key == key) {
            return Err(format!("{key} is not a declared setting"));
        }
        let Value::String(name) = name else {
            return Err(format!("the name of {key} is not a string"));
        };
        if !key_ok(&name) {
            return Err(format!(
                "the name of {key} is not 1 to {MAX_KEY_LENGTH} letters, digits, ., _, or -"
            ));
        }
        names.push((key, name));
    }
    fields.done()?;
    Ok(Adapter {
        file,
        format,
        names,
    })
}
