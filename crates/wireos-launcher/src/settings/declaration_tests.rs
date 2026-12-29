//! The checks of a declaration: what is taken, and every bound.

use serde_json::{Value, json};

use super::declaration::*;

fn parse(value: Value) -> Result<Declaration, String> {
    Declaration::parse(&value.to_string(), "notes")
}

/// A declaration of one setting, `setting`.
fn one(setting: Value) -> Result<Declaration, String> {
    parse(json!({"app": "notes", "settings": [setting]}))
}

fn refused(setting: Value) -> String {
    one(setting.clone()).expect_err(&setting.to_string())
}

#[test]
fn the_declaration_of_notes_is_taken_as_it_is_written() {
    let declaration = parse(json!({
        "app": "notes",
        "settings": [
            {
                "key": "fontSize",
                "title": "Text Size",
                "description": "The size of a note's body text.",
                "type": "integer",
                "minimum": 12,
                "maximum": 28,
                "default": 16
            },
            {
                "key": "newNoteStartsWith",
                "title": "New Notes Start With",
                "type": "string",
                "enum": ["title", "heading", "body"],
                "enumTitles": ["Title", "Heading", "Body"],
                "default": "title"
            }
        ]
    }))
    .unwrap();
    assert_eq!(declaration.app, "notes");
    assert_eq!(declaration.settings.len(), 2);
    let size = declaration.setting("fontSize").unwrap();
    assert_eq!(size.title, "Text Size");
    assert_eq!(
        size.kind,
        Kind::Number {
            integer: true,
            minimum: Some(12.0),
            maximum: Some(28.0),
            step: None
        }
    );
    assert_eq!(size.default, json!(16));
    let starts = declaration.setting("newNoteStartsWith").unwrap();
    assert!(
        matches!(&starts.kind, Kind::Choice { values, titles: Some(titles), .. }
        if values == &["title", "heading", "body"] && titles[1] == "Heading")
    );
    assert!(declaration.setting("other").is_none());
    assert_eq!(declaration.adapter, None);
}

#[test]
fn a_declaration_of_another_app_or_that_is_not_one_is_refused() {
    let other = json!({"app": "calendar", "settings": []});
    assert_eq!(
        parse(other).unwrap_err(),
        "it is the declaration of calendar, not of notes"
    );
    assert_eq!(parse(json!([])).unwrap_err(), "not an object");
    assert_eq!(parse(json!({"app": "notes"})).unwrap_err(), "no settings");
    assert_eq!(parse(json!({"settings": []})).unwrap_err(), "no app");
    assert!(
        Declaration::parse("{", "notes")
            .unwrap_err()
            .starts_with("not JSON")
    );
    let extra = json!({"app": "notes", "settings": [], "version": 2});
    assert_eq!(
        parse(extra).unwrap_err(),
        "the declaration has the unknown field version"
    );
    // No settings at all is a declaration, of none.
    let none = parse(json!({"app": "notes", "settings": []})).unwrap();
    assert!(none.settings.is_empty());
}

#[test]
fn at_most_64_settings_and_no_key_twice() {
    let setting = |index: usize| json!({"key": format!("k{index}"), "title": "T", "type": "boolean", "default": false});
    let settings: Vec<Value> = (0..MAX_SETTINGS).map(setting).collect();
    assert!(parse(json!({"app": "notes", "settings": settings})).is_ok());
    let settings: Vec<Value> = (0..=MAX_SETTINGS).map(setting).collect();
    assert_eq!(
        parse(json!({"app": "notes", "settings": settings})).unwrap_err(),
        "more than 64 settings"
    );
    let twice = vec![setting(1), setting(1)];
    assert_eq!(
        parse(json!({"app": "notes", "settings": twice})).unwrap_err(),
        "k1 is declared twice"
    );
}

#[test]
fn a_key_is_1_to_64_bytes_of_letters_digits_dots_underscores_and_hyphens() {
    let with_key =
        |key: &str| json!({"key": key, "title": "T", "type": "boolean", "default": true});
    for key in ["a", "fontSize", "font.size_2-x", &"k".repeat(64)] {
        assert!(one(with_key(key)).is_ok(), "{key}");
    }
    for key in [
        "",
        &"k".repeat(65),
        "font size",
        "größe",
        "a/b",
        "a\nb",
        "a=b",
    ] {
        let error = refused(with_key(key));
        assert!(error.contains("the key is not 1 to 64"), "{key}: {error}");
    }
}

#[test]
fn titles_and_descriptions_are_bounded_and_have_no_control_character() {
    let with = |title: &str, description: &str| json!({"key": "k", "title": title, "description": description, "type": "boolean", "default": true});
    assert!(one(with(&"é".repeat(64), &"d".repeat(256))).is_ok());
    assert!(refused(with("", "d")).contains("title is not"));
    assert!(refused(with(&"t".repeat(65), "d")).contains("title is not"));
    assert!(refused(with("a\nb", "d")).contains("title is not"));
    assert!(refused(with("t", &"d".repeat(257))).contains("description is not"));
    assert!(refused(with("t", "tab\there")).contains("description is not"));
    let without = json!({"key": "k", "type": "boolean", "default": true});
    assert_eq!(refused(without), "setting 1: k: no title");
}

#[test]
fn a_setting_has_a_known_type_and_no_unknown_field() {
    let base = |kind: &str| json!({"key": "k", "title": "T", "type": kind, "default": true});
    assert!(refused(base("object")).contains("the type object is not"));
    assert!(refused(base("array")).contains("the type array is not"));
    let mut extra = base("boolean");
    extra["min"] = json!(1);
    assert_eq!(
        refused(extra),
        "setting 1: k: the setting has the unknown field min"
    );
    let no_default = json!({"key": "k", "title": "T", "type": "boolean"});
    assert_eq!(refused(no_default), "setting 1: k: no default");
}

#[test]
fn the_default_must_be_a_value_the_setting_admits() {
    let number = |default: Value| json!({"key": "k", "title": "T", "type": "integer", "minimum": 0, "maximum": 10, "step": 2, "default": default});
    assert!(one(number(json!(4))).is_ok());
    for default in [
        json!(11),
        json!(-1),
        json!(3),
        json!(4.5),
        json!("4"),
        json!(null),
    ] {
        let error = refused(number(default.clone()));
        assert!(error.contains("the default"), "{default}: {error}");
    }
    let boolean = json!({"key": "k", "title": "T", "type": "boolean", "default": 0});
    assert!(refused(boolean).contains("the default: not a boolean"));
    let choice = json!({"key": "k", "title": "T", "type": "string", "enum": ["a"], "default": "b"});
    assert!(refused(choice).contains("not one of the choices"));
}

#[test]
fn the_bounds_of_a_number_are_consistent() {
    let number = |kind: &str, extra: Value| {
        let mut setting = json!({"key": "k", "title": "T", "type": kind, "default": 1});
        for (name, value) in extra.as_object().unwrap() {
            setting[name] = value.clone();
        }
        setting
    };
    assert!(
        one(number(
            "number",
            json!({"minimum": 0.5, "maximum": 2.5, "step": 0.5})
        ))
        .is_ok()
    );
    assert!(refused(number("integer", json!({"minimum": 0.5}))).contains("not a whole number"));
    assert!(refused(number("integer", json!({"step": 0.5}))).contains("not a whole number"));
    assert!(
        refused(number("number", json!({"minimum": 3, "maximum": 2}))).contains("minimum is more")
    );
    assert!(refused(number("number", json!({"step": 0}))).contains("step is not more than zero"));
    assert!(refused(number("number", json!({"step": -1}))).contains("step is not more than zero"));
    assert!(refused(number("number", json!({"maximum": 1e300}))).contains("too large"));
    assert!(refused(number("number", json!({"minimum": "0"}))).contains("not a number"));
}

#[test]
fn a_string_is_a_field_or_a_choice_and_its_bounds_are_checked() {
    let string = |extra: Value| {
        let mut setting = json!({"key": "k", "title": "T", "type": "string", "default": "a"});
        for (name, value) in extra.as_object().unwrap() {
            setting[name] = value.clone();
        }
        setting
    };
    assert!(one(string(json!({}))).is_ok());
    assert!(one(string(json!({"maxLength": 1024}))).is_ok());
    assert!(refused(string(json!({"maxLength": 0}))).contains("maxLength"));
    assert!(refused(string(json!({"maxLength": 1025}))).contains("maxLength"));
    assert!(refused(string(json!({"maxLength": 2.5}))).contains("maxLength"));
    assert!(refused(string(json!({"enum": ["a"], "maxLength": 3}))).contains("no maxLength"));
    assert!(refused(string(json!({"enum": []}))).contains("enum has not 1 to 64"));
    let many: Vec<String> = (0..=MAX_ENUM_VALUES)
        .map(|index| format!("v{index}"))
        .collect();
    assert!(refused(string(json!({"enum": many}))).contains("enum has not 1 to 64"));
    assert!(refused(string(json!({"enum": ["a", "a"]}))).contains("enum has a twice"));
    assert!(refused(string(json!({"enum": ["a", 1]}))).contains("not a string"));
    assert!(refused(string(json!({"enum": ["a", "b\nc"]}))).contains("control character"));
    let long = "x".repeat(MAX_STRING_LENGTH + 1);
    assert!(refused(string(json!({"enum": ["a", long]}))).contains("too long"));
    assert!(
        refused(string(json!({"enum": ["a", "b"], "enumTitles": ["A"]}))).contains("not as long")
    );
    assert!(refused(string(json!({"enumTitles": ["A"]}))).contains("no choices"));
    assert!(refused(string(json!({"enum": ["a"], "enumFrom": "/usr"}))).contains("both"));
    let default = string(json!({"maxLength": 4}));
    assert!(one(default).is_ok());
    let mut too_long = string(json!({"maxLength": 4}));
    too_long["default"] = json!("abcde");
    assert!(refused(too_long).contains("maxLength"));
    let mut control = string(json!({}));
    control["default"] = json!("line\nbreak");
    assert!(refused(control).contains("control character"));
}

#[test]
fn a_choice_from_a_directory_names_a_path_inside_the_image_and_defaults_to_nothing() {
    let theme = |from: &str, default: &str| {
        json!({"key": "theme", "title": "Theme", "type": "string", "enumFrom": from,
               "enumDefaultTitle": "Ghostty's Colors", "default": default})
    };
    let declaration = one(theme("/usr/share/ghostty/themes", "")).unwrap();
    let setting = declaration.setting("theme").unwrap();
    assert_eq!(
        setting.kind,
        Kind::Choice {
            values: vec![String::new()],
            titles: None,
            previews: None,
            from: Some("/usr/share/ghostty/themes".to_owned()),
            default_title: Some("Ghostty's Colors".to_owned()),
        }
    );
    for from in [
        "usr/share",
        "/usr/../etc",
        "/",
        "/usr//share",
        "/usr/share/",
        "--bind",
    ] {
        assert!(
            refused(theme(from, "")).contains("enumFrom is not"),
            "{from}"
        );
    }
    // Until the image is read, nothing but "" is a choice.
    assert!(refused(theme("/usr/share/ghostty/themes", "Dracula")).contains("the default"));
}

#[test]
fn an_adapter_names_a_file_a_known_format_and_declared_keys() {
    let with = |adapter: Value| {
        parse(json!({
            "app": "notes",
            "settings": [{"key": "fontSize", "title": "Size", "type": "integer", "default": 13}],
            "adapter": adapter,
        }))
    };
    let adapter = with(json!({
        "file": "/home/app/.config/ghostty/config",
        "format": "key-value",
        "names": {"fontSize": "font-size"},
    }))
    .unwrap()
    .adapter
    .unwrap();
    assert_eq!(adapter.file, "/home/app/.config/ghostty/config");
    assert_eq!(adapter.format, Format::KeyValue);
    assert_eq!(
        adapter.names,
        [("fontSize".to_owned(), "font-size".to_owned())]
    );
    let error = |adapter: Value| with(adapter).unwrap_err();
    assert!(
        error(json!({"file": "relative", "format": "key-value", "names": {}}))
            .contains("file is not")
    );
    assert!(error(json!({"file": "/a", "format": "shell", "names": {}})).contains("format shell"));
    assert!(
        error(json!({"file": "/a", "format": "key-value", "names": {"other": "x"}}))
            .contains("not a declared")
    );
    assert!(
        error(json!({"file": "/a", "format": "key-value", "names": {"fontSize": "a b"}}))
            .contains("the name of fontSize")
    );
    assert!(
        error(json!({"file": "/a", "format": "key-value", "names": {"fontSize": "x\ny"}}))
            .contains("the name of fontSize")
    );
    assert!(error(json!({"file": "/a", "format": "key-value"})).contains("names is not"));
    assert!(
        error(json!({"file": "/a", "format": "key-value", "names": {}, "run": "sh"}))
            .contains("unknown field run")
    );
}
