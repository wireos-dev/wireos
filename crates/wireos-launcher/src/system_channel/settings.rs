//! The area `settings` of the system channel: an app reads and sets its
//! own settings with the permission `settings`, and the Settings app
//! reads and sets every app's with the permission `settingsEditor`
//! (design decision 31).
//!
//! An app is known here by the entry it was started from, never by what
//! it says: it names only a key, and reaches only its own settings. What
//! it sends is checked against its declaration. Nothing here starts or
//! draws: a change is returned as an [`Action`], whose events the
//! service sends to the apps that are told of it.
//!
//! The Settings app also gives the user's own OpenRouter API key, with
//! `settings.setApiKey`, which is no setting: it is never stored, and
//! goes to the service as an [`Action`], which keeps it in memory for
//! the connection. Nothing here says it back.

use serde_json::{Map, Value, json};

use super::{Action, Failure, INVALID_PARAMS, Outcome, REFUSED, no_such_method};
use crate::agent::ApiKey;
use crate::registry::{Permission, RegisteredApp};
use crate::settings::{
    DEMO_MODELS, DEMO_UNAVAILABLE, Declaration, Kind, MODEL, SYSTEM, Setting, Settings,
};

/// How many choices of an `enumFrom` one `settings.choices` gives.
pub const CHOICES_PAGE: usize = 100;
/// The longest query of `settings.choices`, in characters.
pub const MAX_QUERY_CHARS: usize = 64;

/// What the system's own settings are called in the Settings app.
const SYSTEM_NAME: &str = "System";

/// What the service knows of the model's key, which the Settings app
/// shows on the system's page and which decides the models a public
/// demo offers. Never the key itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyState {
    /// Whether the user gave their own key, for this connection.
    pub own: bool,
    /// Whether the server has a key of its own.
    pub server: bool,
    /// Whether the system runs as a public demo.
    pub demo: bool,
}

impl KeyState {
    /// Whether the model `model` may be chosen: any, but on a demo on
    /// the server's key, only one of [`DEMO_MODELS`], since the server's
    /// owner pays for it.
    pub fn allows(self, model: &str) -> bool {
        !self.demo || self.own || DEMO_MODELS.contains(&model)
    }
}

/// Answers `action` of an app whose entry is `asker`, with `permission`.
/// `registry` names the apps for the Settings app, and `key` is what it
/// is told of the model's key.
pub fn handle(
    permission: Permission,
    action: &str,
    params: &Map<String, Value>,
    settings: &mut Settings,
    asker: Option<&RegisteredApp>,
    registry: &[RegisteredApp],
    key: KeyState,
) -> Result<Outcome, Failure> {
    match permission {
        Permission::Settings => {
            let app = asker.map(RegisteredApp::id).ok_or_else(no_such_method)?;
            own(action, params, settings, app)
        }
        Permission::SettingsEditor => editor(action, params, settings, registry, key),
        _ => Err(no_such_method()),
    }
}

/// The methods of an app, on its own settings.
fn own(
    action: &str,
    params: &Map<String, Value>,
    settings: &mut Settings,
    app: &str,
) -> Result<Outcome, Failure> {
    match action {
        "get" => {
            let values = settings.values(app).unwrap_or_default();
            Ok(Outcome::of(json!({"values": values})))
        }
        "set" => {
            let key = string(params, "key")?;
            let value = params
                .get("value")
                .ok_or_else(|| Failure::params("no value"))?;
            let change = settings.set(app, key, value).map_err(refused)?;
            Ok(changed(change.into_iter().collect()))
        }
        _ => Err(no_such_method()),
    }
}

/// The methods of the Settings app, on every app's settings.
fn editor(
    action: &str,
    params: &Map<String, Value>,
    settings: &mut Settings,
    registry: &[RegisteredApp],
    state: KeyState,
) -> Result<Outcome, Failure> {
    match action {
        "apps" => Ok(Outcome::of(json!({"apps": apps(settings, registry)}))),
        "app" => {
            let declaration = declared(settings, string(params, "app")?)?;
            Ok(Outcome::of(app(settings, declaration, registry, state)))
        }
        "choices" => choices(settings, params),
        "setFor" => {
            let app = string(params, "app")?;
            let key = string(params, "key")?;
            let value = params
                .get("value")
                .ok_or_else(|| Failure::params("no value"))?;
            if app == SYSTEM
                && key == MODEL
                && let Some(model) = value.as_str()
                && !state.allows(model)
            {
                return Err(Failure::new(
                    REFUSED,
                    format!(
                        "{model} is {DEMO_UNAVAILABLE}: give your own OpenRouter API key to choose it"
                    ),
                ));
            }
            let change = settings.set(app, key, value).map_err(refused)?;
            Ok(changed(change.into_iter().collect()))
        }
        "resetFor" => {
            let app = string(params, "app")?;
            let key = string(params, "key")?;
            let change = settings.reset(app, key).map_err(refused)?;
            Ok(changed(change.into_iter().collect()))
        }
        "resetApp" => {
            let app = string(params, "app")?;
            Ok(changed(settings.reset_app(app).map_err(refused)?))
        }
        // The user's own key: checked here, kept by the service. An
        // error never quotes what was sent.
        "setApiKey" => {
            let Some(Value::String(text)) = params.get("apiKey") else {
                return Err(Failure::params("apiKey is not a string"));
            };
            if params.len() != 1 {
                return Err(Failure::params(
                    "setApiKey takes an apiKey and nothing else",
                ));
            }
            let key = ApiKey::new(text).map_err(refused)?;
            Ok(Outcome::doing(Action::SetApiKey(Some(key))))
        }
        "clearApiKey" if params.is_empty() => Ok(Outcome::doing(Action::SetApiKey(None))),
        "clearApiKey" => Err(Failure::params("clearApiKey takes no parameters")),
        _ => Err(no_such_method()),
    }
}

fn refused(why: String) -> Failure {
    Failure::new(INVALID_PARAMS, why)
}

fn changed(changes: Vec<crate::settings::Change>) -> Outcome {
    let action = (!changes.is_empty()).then_some(Action::SettingsChanged(changes));
    Outcome {
        action,
        ..Outcome::of(json!({}))
    }
}

/// The parameter `name`, which must be a string.
fn string<'a>(params: &'a Map<String, Value>, name: &str) -> Result<&'a str, Failure> {
    match params.get(name) {
        Some(Value::String(value)) => Ok(value),
        _ => Err(Failure::params(format!("{name} is not a string"))),
    }
}

fn declared<'a>(settings: &'a Settings, app: &str) -> Result<&'a Declaration, Failure> {
    settings
        .declaration(app)
        .ok_or_else(|| Failure::new(REFUSED, format!("{app} has no settings")))
}

/// The name and the color an app is shown with.
fn shown(app: &str, registry: &[RegisteredApp]) -> (String, String) {
    match registry.iter().find(|entry| entry.id() == app) {
        Some(entry) => (entry.name.to_owned(), format!("#{:06x}", entry.color)),
        None if app == SYSTEM => (SYSTEM_NAME.to_owned(), "#8e8e93".to_owned()),
        None => (app.to_owned(), "#8e8e93".to_owned()),
    }
}

/// The apps that declared settings, the system first, then as the
/// registry has them. An app that declared none is not listed.
fn apps(settings: &Settings, registry: &[RegisteredApp]) -> Vec<Value> {
    let mut ids: Vec<&str> = Vec::new();
    if settings
        .declaration(SYSTEM)
        .is_some_and(|found| !found.settings.is_empty())
    {
        ids.push(SYSTEM);
    }
    for entry in registry {
        if settings
            .declaration(entry.id())
            .is_some_and(|found| !found.settings.is_empty())
        {
            ids.push(entry.id());
        }
    }
    ids.into_iter()
        .map(|app| {
            let (name, color) = shown(app, registry);
            json!({"app": app, "name": name, "color": color})
        })
        .collect()
}

/// An app's settings, each as its declaration has it, with the value it
/// reads and whether the user set it. The choices of an `enumFrom` are
/// not listed, only counted: `settings.choices` gives them a page at a
/// time, so that no response is longer than a message may be.
///
/// The system's page also says whose key the model is asked with, and
/// which models cannot be chosen, with why.
fn app(
    settings: &Settings,
    declaration: &Declaration,
    registry: &[RegisteredApp],
    state: KeyState,
) -> Value {
    let (name, color) = shown(&declaration.app, registry);
    let system = declaration.app == SYSTEM;
    let listed: Vec<Value> = declaration
        .settings
        .iter()
        .map(|setting| {
            let mut described = describe(setting);
            if system
                && setting.key == MODEL
                && let Kind::Choice { values, .. } = &setting.kind
            {
                let unavailable: Vec<&String> =
                    values.iter().filter(|value| !state.allows(value)).collect();
                if !unavailable.is_empty() {
                    described["unavailable"] = json!(unavailable);
                    described["unavailableNote"] = DEMO_UNAVAILABLE.into();
                }
            }
            let value = settings.value(&declaration.app, &setting.key);
            described["value"] = value.unwrap_or(Value::Null);
            described["isSet"] = settings.is_set(&declaration.app, &setting.key).into();
            described
        })
        .collect();
    let mut result =
        json!({"app": declaration.app, "name": name, "color": color, "settings": listed});
    if system {
        result["apiKey"] = json!({"own": state.own, "server": state.server});
    }
    result
}

/// A setting as the Settings app shows it.
fn describe(setting: &Setting) -> Value {
    let mut described = json!({
        "key": setting.key,
        "title": setting.title,
        "default": setting.default,
    });
    if let Some(description) = &setting.description {
        described["description"] = description.as_str().into();
    }
    match &setting.kind {
        Kind::Boolean => described["type"] = "boolean".into(),
        Kind::Number {
            integer,
            minimum,
            maximum,
            step,
        } => {
            described["type"] = if *integer { "integer" } else { "number" }.into();
            for (name, bound) in [("minimum", minimum), ("maximum", maximum), ("step", step)] {
                if let Some(bound) = bound {
                    described[name] = json!(bound);
                }
            }
        }
        Kind::Text { max_length } => {
            described["type"] = "string".into();
            if let Some(most) = max_length {
                described["maxLength"] = json!(most);
            }
        }
        Kind::Choice {
            values,
            titles,
            previews,
            from,
            default_title,
        } => {
            described["type"] = "string".into();
            if from.is_some() {
                described["choiceCount"] = json!(values.len());
                if let Some(title) = default_title {
                    described["enumDefaultTitle"] = title.as_str().into();
                }
            } else {
                described["enum"] = json!(values);
                if let Some(titles) = titles {
                    described["enumTitles"] = json!(titles);
                }
                if let Some(previews) = previews {
                    described["enumPreviews"] = json!(previews);
                }
            }
        }
    }
    described
}

/// A page of the choices of a setting, those whose value has `query` in
/// it, whatever the case, from the `offset`th of them.
fn choices(settings: &Settings, params: &Map<String, Value>) -> Result<Outcome, Failure> {
    let declaration = declared(settings, string(params, "app")?)?;
    let key = string(params, "key")?;
    let setting = declaration
        .setting(key)
        .ok_or_else(|| Failure::new(REFUSED, format!("no setting {key}")))?;
    let Kind::Choice { values, .. } = &setting.kind else {
        return Err(Failure::new(REFUSED, format!("{key} is not a choice")));
    };
    let query = match params.get("query") {
        None => "",
        Some(Value::String(query)) if query.chars().count() <= MAX_QUERY_CHARS => query,
        Some(_) => return Err(Failure::params("query is not a short string")),
    };
    let offset = match params.get("offset") {
        None => 0,
        Some(offset) => offset
            .as_u64()
            .and_then(|offset| usize::try_from(offset).ok())
            .ok_or_else(|| Failure::params("offset is not a whole number"))?,
    };
    let query = query.to_lowercase();
    let matching: Vec<&String> = values
        .iter()
        .filter(|value| value.to_lowercase().contains(&query))
        .collect();
    let page: Vec<&String> = matching
        .iter()
        .skip(offset)
        .take(CHOICES_PAGE)
        .copied()
        .collect();
    Ok(Outcome::of(
        json!({"choices": page, "total": matching.len()}),
    ))
}

/// The event that tells an app that its setting `key` is `value` now.
pub fn changed_event(key: &str, value: &Value) -> Vec<u8> {
    super::event("settings.changed", json!({"key": key, "value": value}))
}

/// The event that tells the Settings app that `key` of `app` is `value`
/// now.
pub fn changed_for_event(app: &str, key: &str, value: &Value) -> Vec<u8> {
    super::event(
        "settings.changed",
        json!({"app": app, "key": key, "value": value}),
    )
}

#[cfg(test)]
mod tests;
