//! The area `settings`: what an app may read and set, and what the
//! Settings app may.

use serde_json::{Map, Value, json};

use super::*;
use crate::registry::{APPS, registered};
use crate::settings::{Change, Declaration, system_declaration};
use crate::system_channel::METHOD_NOT_FOUND;

fn notes() -> Declaration {
    let text = json!({"app": "notes", "settings": [
        {"key": "fontSize", "title": "Text Size", "type": "integer", "minimum": 12, "maximum": 28, "default": 16},
        {"key": "start", "title": "Start", "type": "string", "enum": ["title", "body"],
         "enumTitles": ["Title", "Body"], "default": "title"},
    ]});
    Declaration::parse(&text.to_string(), "notes").unwrap()
}

fn calendar() -> Declaration {
    let text = json!({"app": "calendar", "settings": [
        {"key": "use24Hours", "title": "24-Hour Time", "type": "boolean", "default": false},
    ]});
    Declaration::parse(&text.to_string(), "calendar").unwrap()
}

fn settings() -> Settings {
    Settings::in_memory(vec![system_declaration(), notes(), calendar()])
}

fn params(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

/// Asks `action` as the app `program`, with the permission `settings`.
fn ask(
    settings: &mut Settings,
    program: &str,
    action: &str,
    value: Value,
) -> Result<Outcome, Failure> {
    let entry = registered(program);
    handle(
        Permission::Settings,
        action,
        &params(value),
        settings,
        Some(entry),
        APPS,
        KeyState::default(),
    )
}

/// Asks `action` as the Settings app.
fn edit(settings: &mut Settings, action: &str, value: Value) -> Result<Outcome, Failure> {
    edit_with(settings, action, value, KeyState::default())
}

/// Asks `action` as the Settings app, while the key is as `key` says.
fn edit_with(
    settings: &mut Settings,
    action: &str,
    value: Value,
    key: KeyState,
) -> Result<Outcome, Failure> {
    handle(
        Permission::SettingsEditor,
        action,
        &params(value),
        settings,
        None,
        APPS,
        key,
    )
}

#[test]
fn an_app_reads_every_setting_it_declared_with_its_value() {
    let mut settings = settings();
    let outcome = ask(&mut settings, "notes", "get", json!({})).unwrap();
    assert_eq!(
        outcome.result,
        json!({"values": {"fontSize": 16, "start": "title"}})
    );
    assert_eq!(outcome.action, None);
    // An app that declared none reads none.
    let outcome = ask(&mut settings, "reminders", "get", json!({})).unwrap();
    assert_eq!(outcome.result, json!({"values": {}}));
}

#[test]
fn an_app_sets_its_own_setting_and_the_change_is_to_be_told() {
    let mut settings = settings();
    let outcome = ask(
        &mut settings,
        "notes",
        "set",
        json!({"key": "fontSize", "value": 20}),
    )
    .unwrap();
    assert_eq!(outcome.result, json!({}));
    assert_eq!(
        outcome.action,
        Some(Action::SettingsChanged(vec![Change {
            app: "notes".to_owned(),
            key: "fontSize".to_owned(),
            value: json!(20),
        }]))
    );
    // The same again changes nothing, and nothing is told.
    let outcome = ask(
        &mut settings,
        "notes",
        "set",
        json!({"key": "fontSize", "value": 20}),
    )
    .unwrap();
    assert_eq!(outcome.action, None);
    assert_eq!(settings.value("notes", "fontSize"), Some(json!(20)));
}

#[test]
fn an_app_reaches_no_other_apps_settings_whatever_it_names() {
    let mut settings = settings();
    // An app parameter is not read: the key is the asking app's.
    let failure = ask(
        &mut settings,
        "notes",
        "set",
        json!({"app": "calendar", "key": "use24Hours", "value": true}),
    )
    .unwrap_err();
    assert_eq!(failure.code, INVALID_PARAMS);
    assert_eq!(settings.value("calendar", "use24Hours"), Some(json!(false)));
    let outcome = ask(&mut settings, "notes", "get", json!({"app": "calendar"})).unwrap();
    assert!(outcome.result["values"].get("use24Hours").is_none());
    // Nor the system's, nor the Settings app's methods.
    let failure = ask(
        &mut settings,
        "notes",
        "set",
        json!({"key": "model", "value": "openai/gpt-6-luna"}),
    )
    .unwrap_err();
    assert_eq!(failure.code, INVALID_PARAMS);
    for action in [
        "apps", "app", "setFor", "resetFor", "resetApp", "choices", "none",
    ] {
        let failure = ask(&mut settings, "notes", action, json!({"app": "calendar"})).unwrap_err();
        assert_eq!(failure.code, METHOD_NOT_FOUND, "{action}");
    }
    // Nor does the Settings app have an app's own methods.
    for action in ["get", "set"] {
        let failure = edit(
            &mut settings,
            action,
            json!({"key": "fontSize", "value": 18}),
        )
        .unwrap_err();
        assert_eq!(failure.code, METHOD_NOT_FOUND, "{action}");
    }
    // An app that is not one the user opens has no settings of its own.
    let failure = handle(
        Permission::Settings,
        "get",
        &Map::new(),
        &mut settings,
        None,
        APPS,
        KeyState::default(),
    )
    .unwrap_err();
    assert_eq!(failure.code, METHOD_NOT_FOUND);
}

#[test]
fn a_value_the_declaration_does_not_admit_is_refused_with_why() {
    let mut settings = settings();
    for (value, why) in [
        (
            json!({"key": "fontSize", "value": 40}),
            "fontSize: more than the maximum",
        ),
        (
            json!({"key": "fontSize", "value": "big"}),
            "fontSize: not a whole number",
        ),
        (
            json!({"key": "start", "value": "heading"}),
            "start: not one of the choices",
        ),
        (
            json!({"key": "other", "value": 1}),
            "notes has no setting other",
        ),
    ] {
        let failure = ask(&mut settings, "notes", "set", value).unwrap_err();
        assert_eq!(failure, Failure::new(INVALID_PARAMS, why));
    }
    let failure = ask(&mut settings, "notes", "set", json!({"key": 1, "value": 1})).unwrap_err();
    assert_eq!(failure, Failure::params("key is not a string"));
    let failure = ask(&mut settings, "notes", "set", json!({"key": "fontSize"})).unwrap_err();
    assert_eq!(failure, Failure::params("no value"));
}

#[test]
fn the_settings_app_lists_the_apps_that_declared_settings_the_system_first() {
    let mut settings = settings();
    let outcome = edit(&mut settings, "apps", json!({})).unwrap();
    assert_eq!(
        outcome.result["apps"],
        json!([
            {"app": "system", "name": "System", "color": "#8e8e93"},
            {"app": "calendar", "name": "Calendar", "color": "#2f6fde"},
            {"app": "notes", "name": "Notes", "color": "#e0a400"},
        ])
    );
}

#[test]
fn the_settings_app_reads_an_apps_declaration_and_values() {
    let mut settings = settings();
    settings.set("notes", "fontSize", &json!(22)).unwrap();
    let outcome = edit(&mut settings, "app", json!({"app": "notes"})).unwrap();
    assert_eq!(
        outcome.result,
        json!({"app": "notes", "name": "Notes", "color": "#e0a400", "settings": [
            {"key": "fontSize", "title": "Text Size", "type": "integer", "minimum": 12.0,
             "maximum": 28.0, "default": 16, "value": 22, "isSet": true},
            {"key": "start", "title": "Start", "type": "string", "enum": ["title", "body"],
             "enumTitles": ["Title", "Body"], "default": "title", "value": "title", "isSet": false},
        ]})
    );
    let failure = edit(&mut settings, "app", json!({"app": "reminders"})).unwrap_err();
    assert_eq!(failure, Failure::new(REFUSED, "reminders has no settings"));
}

#[test]
fn the_settings_app_sets_resets_and_restores_any_apps_settings() {
    let mut settings = settings();
    let outcome = edit(
        &mut settings,
        "setFor",
        json!({"app": "calendar", "key": "use24Hours", "value": true}),
    )
    .unwrap();
    let change = |app: &str, key: &str, value: Value| Change {
        app: app.to_owned(),
        key: key.to_owned(),
        value,
    };
    assert_eq!(
        outcome.action,
        Some(Action::SettingsChanged(vec![change(
            "calendar",
            "use24Hours",
            json!(true)
        )]))
    );
    edit(
        &mut settings,
        "setFor",
        json!({"app": "notes", "key": "fontSize", "value": 24}),
    )
    .unwrap();
    edit(
        &mut settings,
        "setFor",
        json!({"app": "notes", "key": "start", "value": "body"}),
    )
    .unwrap();
    let outcome = edit(
        &mut settings,
        "resetFor",
        json!({"app": "calendar", "key": "use24Hours"}),
    )
    .unwrap();
    assert_eq!(
        outcome.action,
        Some(Action::SettingsChanged(vec![change(
            "calendar",
            "use24Hours",
            json!(false)
        )]))
    );
    let outcome = edit(&mut settings, "resetApp", json!({"app": "notes"})).unwrap();
    assert_eq!(
        outcome.action,
        Some(Action::SettingsChanged(vec![
            change("notes", "fontSize", json!(16)),
            change("notes", "start", json!("title")),
        ]))
    );
    // Nothing more to restore: nothing to tell.
    let outcome = edit(&mut settings, "resetApp", json!({"app": "notes"})).unwrap();
    assert_eq!(outcome.action, None);
    let failure = edit(
        &mut settings,
        "setFor",
        json!({"app": "notes", "key": "fontSize", "value": 99}),
    )
    .unwrap_err();
    assert_eq!(failure.code, INVALID_PARAMS);
    let failure = edit(&mut settings, "resetApp", json!({"app": "nothing"})).unwrap_err();
    assert_eq!(failure.code, INVALID_PARAMS);
}

/// The Terminal's theme, with `count` themes in its image.
fn themes(count: usize) -> Settings {
    let text = json!({"app": "linux-ports/ghostty", "settings": [
        {"key": "theme", "title": "Theme", "type": "string", "enumFrom": "/usr/share/ghostty/themes",
         "enumDefaultTitle": "Ghostty's Colors", "default": ""},
    ]});
    let mut declaration = Declaration::parse(&text.to_string(), "linux-ports/ghostty").unwrap();
    if let Kind::Choice { values, .. } = &mut declaration.settings[0].kind {
        values.extend((0..count).map(|index| format!("Theme {index:04}")));
    }
    Settings::in_memory(vec![declaration])
}

#[test]
fn many_choices_are_counted_and_given_a_page_at_a_time_and_searched() {
    let mut settings = themes(1243);
    let outcome = edit(&mut settings, "app", json!({"app": "linux-ports/ghostty"})).unwrap();
    let theme = &outcome.result["settings"][0];
    assert_eq!(theme["choiceCount"], 1244);
    assert_eq!(theme["enumDefaultTitle"], "Ghostty's Colors");
    assert!(theme.get("enum").is_none());
    assert_eq!(outcome.result["name"], "Terminal");
    let page = |settings: &mut Settings, query: Value, offset: Value| {
        let mut asked = json!({"app": "linux-ports/ghostty", "key": "theme"});
        if !query.is_null() {
            asked["query"] = query;
        }
        if !offset.is_null() {
            asked["offset"] = offset;
        }
        edit(settings, "choices", asked)
    };
    let first = page(&mut settings, Value::Null, Value::Null)
        .unwrap()
        .result;
    assert_eq!(first["total"], 1244);
    assert_eq!(first["choices"].as_array().unwrap().len(), CHOICES_PAGE);
    assert_eq!(first["choices"][0], "");
    let last = page(&mut settings, Value::Null, json!(1200))
        .unwrap()
        .result;
    assert_eq!(last["choices"].as_array().unwrap().len(), 44);
    let found = page(&mut settings, json!("theme 012"), Value::Null)
        .unwrap()
        .result;
    assert_eq!(found["total"], 10);
    assert_eq!(found["choices"][0], "Theme 0120");
    assert!(page(&mut settings, json!("x".repeat(65)), Value::Null).is_err());
    assert!(page(&mut settings, Value::Null, json!(-1)).is_err());
    // A setting that is no choice has no choices.
    let mut notes = Settings::in_memory(vec![notes()]);
    let failure = edit(
        &mut notes,
        "choices",
        json!({"app": "notes", "key": "fontSize"}),
    )
    .unwrap_err();
    assert_eq!(failure.code, REFUSED);
}

#[test]
fn a_page_of_the_longest_choices_fits_in_a_message() {
    let text = json!({"app": "linux-ports/ghostty", "settings": [
        {"key": "theme", "title": "Theme", "type": "string", "enumFrom": "/t", "default": ""},
    ]});
    let mut declaration = Declaration::parse(&text.to_string(), "linux-ports/ghostty").unwrap();
    if let Kind::Choice { values, .. } = &mut declaration.settings[0].kind {
        // The longest a name of a file may be as a choice: 64 characters
        // of 4 bytes each.
        values.extend((0..4096).map(|index| format!("{index:04}{}", "\u{1f600}".repeat(60))));
    }
    let mut settings = Settings::in_memory(vec![declaration]);
    let outcome = edit(
        &mut settings,
        "choices",
        json!({"app": "linux-ports/ghostty", "key": "theme"}),
    )
    .unwrap();
    let response = super::super::result(1, outcome.result);
    assert!(
        response.len() < crate::system_channel::MAX_MESSAGE_LENGTH,
        "{}",
        response.len()
    );
}

#[test]
fn the_previews_of_choices_are_given_and_the_longest_declaration_fits_in_a_message() {
    let preview = |color: &str| {
        json!([{"rect": [0, 0, 1, 1], "color": color},
               {"text": "user$ ls", "at": [0.1, 0.1], "size": 0.2, "color": "#ffffff"}])
    };
    let text = json!({"app": "notes", "settings": [
        {"key": "theme", "title": "Theme", "type": "string", "enum": ["", "Dracula"],
         "enumPreviews": [preview("#282c34"), preview("#282a36")], "default": ""},
    ]});
    let declaration = Declaration::parse(&text.to_string(), "notes").unwrap();
    let mut settings = Settings::in_memory(vec![declaration]);
    let outcome = edit(&mut settings, "app", json!({"app": "notes"})).unwrap();
    assert_eq!(
        outcome.result["settings"][0]["enumPreviews"],
        json!([preview("#282c34"), preview("#282a36")])
    );

    // As many choices as fit in the longest file a declaration may be,
    // each drawn with the most elements, of the longest texts.
    let element = json!({"text": "\u{1f600}".repeat(8), "at": [0.123456789, 0.987654321],
                         "size": 0.123456789, "font": "sans-serif", "color": "#abcdef"});
    let drawing = vec![element; crate::settings::preview::MAX_ELEMENTS];
    let mut count = 1;
    let declared = |count: usize| {
        let values: Vec<String> = (0..count).map(|index| format!("{index}")).collect();
        json!({"app": "notes", "settings": [
            {"key": "theme", "title": "Theme", "type": "string", "enum": values,
             "enumPreviews": vec![drawing.clone(); count], "default": "0"},
        ]})
        .to_string()
    };
    while count < crate::settings::declaration::MAX_ENUM_VALUES
        && declared(count + 1).len() as u64 <= crate::settings::declaration::MAX_DECLARATION_LENGTH
    {
        count += 1;
    }
    let declaration = Declaration::parse(&declared(count), "notes").unwrap();
    let mut settings = Settings::in_memory(vec![declaration]);
    let outcome = edit(&mut settings, "app", json!({"app": "notes"})).unwrap();
    let response = super::super::result(1, outcome.result);
    assert!(
        response.len() < crate::system_channel::MAX_MESSAGE_LENGTH,
        "{}",
        response.len()
    );
}

#[test]
fn changes_are_events_for_the_app_and_for_the_settings_app() {
    let event: Value = serde_json::from_slice(&changed_event("fontSize", &json!(18))).unwrap();
    assert_eq!(
        event,
        json!({"jsonrpc": "2.0", "method": "settings.changed", "params": {"key": "fontSize", "value": 18}})
    );
    let event: Value =
        serde_json::from_slice(&changed_for_event("notes", "fontSize", &json!(18))).unwrap();
    assert_eq!(
        event["params"],
        json!({"app": "notes", "key": "fontSize", "value": 18})
    );
}

const DEMO: KeyState = KeyState {
    own: false,
    server: true,
    demo: true,
};

#[test]
fn a_demo_on_the_servers_key_offers_the_cheapest_models_alone_and_says_why() {
    let mut settings = settings();
    let page = edit_with(&mut settings, "app", json!({"app": "system"}), DEMO)
        .unwrap()
        .result;
    assert_eq!(page["apiKey"], json!({"own": false, "server": true}));
    let model = page["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|setting| setting["key"] == "model")
        .unwrap();
    let unavailable = model["unavailable"].as_array().unwrap();
    assert!(unavailable.contains(&json!("anthropic/claude-opus-5.6")));
    assert!(!unavailable.contains(&json!("openai/gpt-6-luna")));
    assert!(!unavailable.contains(&json!("deepseek/deepseek-v4.1-flash")));
    assert_eq!(model["unavailableNote"], "unavailable in demo mode");
    // The service refuses one, whatever the Settings app shows.
    let opus = json!({"app": "system", "key": "model", "value": "anthropic/claude-opus-5.6"});
    let failure = edit_with(&mut settings, "setFor", opus.clone(), DEMO).unwrap_err();
    assert_eq!(failure.code, REFUSED);
    assert!(failure.message.contains("unavailable in demo mode"));
    assert_eq!(
        settings.value(SYSTEM, MODEL),
        Some(json!("openai/gpt-6-luna"))
    );
    let deepseek =
        json!({"app": "system", "key": "model", "value": "deepseek/deepseek-v4.1-flash"});
    assert!(edit_with(&mut settings, "setFor", deepseek, DEMO).is_ok());
    assert_eq!(
        settings.value(SYSTEM, MODEL),
        Some(json!("deepseek/deepseek-v4.1-flash"))
    );
    let luna = json!({"app": "system", "key": "model", "value": "openai/gpt-6-luna"});
    assert!(edit_with(&mut settings, "setFor", luna, DEMO).is_ok());

    // With the user's own key, or off a demo, every model may be chosen.
    let own = KeyState { own: true, ..DEMO };
    let page = edit_with(&mut settings, "app", json!({"app": "system"}), own)
        .unwrap()
        .result;
    assert_eq!(page["settings"][0]["key"], "model");
    assert!(page["settings"][0].get("unavailable").is_none());
    assert!(edit_with(&mut settings, "setFor", opus.clone(), own).is_ok());
    assert!(edit(&mut settings, "setFor", opus).is_ok());
    // Another app's page says nothing of the key.
    let notes = edit_with(&mut settings, "app", json!({"app": "notes"}), DEMO).unwrap();
    assert!(notes.result.get("apiKey").is_none());
}

#[test]
fn the_users_own_key_goes_to_the_service_and_is_never_said_back() {
    let mut settings = settings();
    let key = "sk-or-v1-mine-0123";
    let outcome = edit(&mut settings, "setApiKey", json!({"apiKey": key})).unwrap();
    assert_eq!(outcome.result, json!({}));
    let Some(Action::SetApiKey(Some(given))) = &outcome.action else {
        panic!("not a key: {:?}", outcome.action);
    };
    assert_eq!(given.expose(), key);
    assert!(!format!("{outcome:?}").contains(key));
    // Not a setting: nothing is stored, and no app is told.
    assert!(outcome.events.is_empty());
    assert!(!format!("{:?}", settings.values(SYSTEM)).contains(key));
    let cleared = edit(&mut settings, "clearApiKey", json!({})).unwrap();
    assert_eq!(cleared.action, Some(Action::SetApiKey(None)));

    // What is not a key is refused, without quoting it.
    for sent in [json!({"apiKey": "sk or"}), json!({"apiKey": ""})] {
        let failure = edit(&mut settings, "setApiKey", sent).unwrap_err();
        assert_eq!(failure.code, INVALID_PARAMS);
        assert!(!failure.message.contains("sk or"), "{}", failure.message);
    }
    let failure = edit(&mut settings, "setApiKey", json!({"apiKey": key, "x": 1})).unwrap_err();
    assert_eq!(failure.code, INVALID_PARAMS);
    assert!(edit(&mut settings, "clearApiKey", json!({"x": 1})).is_err());
    // An app with its own settings cannot give one.
    let failure = ask(&mut settings, "notes", "setApiKey", json!({"apiKey": key})).unwrap_err();
    assert_eq!(failure.code, METHOD_NOT_FOUND);
}
