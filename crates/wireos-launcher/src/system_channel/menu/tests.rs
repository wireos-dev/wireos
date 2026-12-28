use super::*;
use crate::system_channel::INVALID_PARAMS;

fn parsed(items: Value) -> Result<Menu, Failure> {
    let params = json!({"items": items});
    Menu::parse(params.as_object().unwrap())
}

fn refused(items: Value) -> String {
    let failure = parsed(items.clone()).expect_err(&items.to_string());
    assert_eq!(failure.code, INVALID_PARAMS, "{items}");
    failure.message
}

fn item(id: &str) -> Value {
    json!({"id": id, "label": id})
}

/// The Terminal's system menu, as it sends it.
fn terminal() -> Value {
    json!([
        {"label": "Font Size", "items": [
            {"id": "font.larger", "label": "Larger"},
            {"id": "font.smaller", "label": "Smaller"},
            {"id": "font.default", "label": "Default", "enabled": false},
        ]},
        {"label": "Theme", "radio": true, "items": [
            {"id": "theme.ghostty", "label": "Ghostty", "checked": true},
            {"id": "theme.dracula", "label": "Dracula"},
        ]},
        {"id": "about", "label": "Über ghostty-vw ✓"},
    ])
}

#[test]
fn a_menu_of_items_and_groups_is_kept_with_every_field_written_out() {
    let menu = parsed(terminal()).unwrap();
    assert_eq!(menu.entries.len(), 3);
    let Entry::Group {
        label,
        radio,
        items,
    } = &menu.entries[1]
    else {
        panic!("a group");
    };
    assert_eq!((label.as_str(), *radio, items.len()), ("Theme", true, 2));
    assert!(items[0].checked && items[0].enabled && !items[1].checked);
    let json = menu.to_json();
    assert_eq!(
        json[0]["items"][2],
        json!({"id": "font.default", "label": "Default", "checked": false, "enabled": false, "shortcuts": []})
    );
    assert_eq!(json[0]["radio"], false);
    assert_eq!(json[2]["label"], "Über ghostty-vw ✓");
    // What the service sends is what it takes again, unchanged.
    assert_eq!(parsed(json).unwrap(), menu);
    // No items is no system menu.
    assert!(parsed(json!([])).unwrap().is_empty());
}

#[test]
fn only_an_enabled_item_of_the_menu_can_be_picked() {
    let menu = parsed(terminal()).unwrap();
    assert!(menu.can_pick("font.larger"));
    assert!(menu.can_pick("theme.dracula"));
    assert!(menu.can_pick("about"));
    for id in [
        "font.default",
        "Theme",
        "Font Size",
        "",
        "font",
        "font.larger ",
    ] {
        assert!(!menu.can_pick(id), "{id}");
    }
    assert!(!Menu::default().can_pick("about"));
}

#[test]
fn a_menu_beyond_the_limits_is_refused() {
    // The most items, and the most groups, are taken; one more is not.
    let most: Vec<Value> = (0..MAX_ITEMS).map(|n| item(&format!("i{n}"))).collect();
    assert!(parsed(Value::Array(most.clone())).is_ok());
    let mut more = most.clone();
    more.push(item("one-more"));
    assert!(refused(Value::Array(more)).contains("at most 64 items"));
    // Items in groups count.
    let split = json!([
        {"label": "A", "items": most[..32]},
        {"label": "B", "items": most[32..]},
        item("one-more"),
    ]);
    assert!(refused(split).contains("at most 64 items"));
    let group = |n: usize| json!({"label": format!("g{n}"), "items": [item(&format!("g{n}"))]});
    let groups: Vec<Value> = (0..MAX_GROUPS).map(group).collect();
    assert!(parsed(Value::Array(groups.clone())).is_ok());
    let mut more = groups;
    more.push(group(99));
    assert!(refused(Value::Array(more)).contains("at most 16 groups"));

    // A label and an id of the longest length, and one longer.
    let long = "é".repeat(MAX_LABEL_CHARS);
    assert!(parsed(json!([{"id": "a", "label": long}])).is_ok());
    refused(json!([{"id": "a", "label": format!("{long}x")}]));
    let id = "a".repeat(MAX_ID_LENGTH);
    assert!(parsed(json!([item(&id)])).is_ok());
    refused(json!([{"id": format!("{id}a"), "label": "x"}]));
}

#[test]
fn a_menu_that_is_not_one_is_refused() {
    for items in [
        json!(null),
        json!({}),
        json!("items"),
        json!([1]),
        json!([[]]),
        // An item without an id, or a label, or with ones of the wrong
        // kind, or empty.
        json!([{"label": "x"}]),
        json!([{"id": "x"}]),
        json!([{"id": 1, "label": "x"}]),
        json!([{"id": "x", "label": 1}]),
        json!([{"id": "", "label": "x"}]),
        json!([{"id": "x", "label": ""}]),
        // Not an id: a space, a slash, what is not ASCII.
        json!([{"id": "a b", "label": "x"}]),
        json!([{"id": "a/b", "label": "x"}]),
        json!([{"id": "é", "label": "x"}]),
        // Control characters, and those that reorder text.
        json!([{"id": "x", "label": "a\nb"}]),
        json!([{"id": "x", "label": "a\u{1b}[2J"}]),
        json!([{"id": "x", "label": "a\u{202e}b"}]),
        json!([{"id": "x", "label": "a\u{2066}b"}]),
        json!([{"id": "x", "label": "\u{85}"}]),
        // Flags that are not booleans.
        json!([{"id": "x", "label": "x", "checked": 1}]),
        json!([{"id": "x", "label": "x", "enabled": "no"}]),
        // Fields the service does not know.
        json!([{"id": "x", "label": "x", "color": "red"}]),
        json!([{"label": "g", "items": [], "id": "g"}]),
        // Two items of one id, also in different groups.
        json!([item("x"), item("x")]),
        json!([{"label": "g", "items": [item("x")]}, item("x")]),
        // A group whose items are not a list, or are groups.
        json!([{"label": "g", "items": {}}]),
        json!([{"label": "g", "items": [{"label": "h", "items": []}]}]),
        json!([{"label": "g", "items": [1]}]),
        json!([{"label": "", "items": []}]),
        // A radio group with two checked.
        json!([{"label": "g", "radio": true, "items": [
            {"id": "a", "label": "a", "checked": true},
            {"id": "b", "label": "b", "checked": true},
        ]}]),
    ] {
        refused(items);
    }
    // Two checked are a radio group's mistake, not a group's.
    let checks = json!([{"label": "g", "items": [
        {"id": "a", "label": "a", "checked": true},
        {"id": "b", "label": "b", "checked": true},
    ]}]);
    assert!(parsed(checks).is_ok());
    // Parameters other than items.
    let params = json!({"items": [], "title": "x"});
    assert!(Menu::parse(params.as_object().unwrap()).is_err());
    assert!(Menu::parse(&Map::new()).is_err());
}

#[test]
fn the_area_has_one_method() {
    let params = json!({"items": [item("a")]});
    let params = params.as_object().unwrap();
    let outcome = handle("set", params).unwrap();
    let Some(Action::SetMenu(menu)) = outcome.action else {
        panic!("a menu to set");
    };
    assert!(menu.can_pick("a"));
    assert_eq!(outcome.result, json!({}));
    for other in ["picked", "get", "Set", ""] {
        assert_eq!(handle(other, params).unwrap_err().code, -32601);
    }
    let event: Value = serde_json::from_slice(&picked("font.larger")).unwrap();
    assert_eq!(
        event,
        json!({"jsonrpc": "2.0", "method": "menu.picked", "params": {"id": "font.larger"}})
    );
}

fn key(key: &str, control: bool, meta: bool, alt: bool) -> KeyEvent {
    KeyEvent {
        phase: viewwire_sdk::KeyPhase::Down,
        layer: viewwire_sdk::LayerId::from_wire(1).unwrap(),
        code: String::new(),
        key: key.to_owned(),
        shift: false,
        control,
        alt,
        meta,
        repeat: false,
        text: String::new(),
    }
}

#[test]
fn shortcuts_are_kept_and_matched_with_the_platforms_modifier() {
    let menu = parsed(json!([
        {"label": "Font Size", "items": [
            {"id": "font.larger", "label": "Larger", "shortcuts": ["=", "+"]},
            {"id": "font.smaller", "label": "Smaller", "shortcuts": ["-"]},
        ]},
        {"id": "find", "label": "Find", "shortcuts": ["ф"]},
    ]))
    .unwrap();
    assert_eq!(
        menu.to_json()[0]["items"][0]["shortcuts"],
        json!(["=", "+"])
    );
    let found =
        |event: &KeyEvent, modifier| menu.shortcut(event, modifier).map(|item| item.id.as_str());
    let (control, meta) = (ShortcutModifier::Control, ShortcutModifier::Meta);
    assert_eq!(
        found(&key("+", true, false, false), control),
        Some("font.larger")
    );
    assert_eq!(
        found(&key("-", false, true, false), meta),
        Some("font.smaller")
    );
    assert_eq!(found(&key("ф", true, false, false), control), Some("find"));
    // The other modifier, both, Alt, no modifier, or another key.
    assert_eq!(found(&key("+", false, true, false), control), None);
    assert_eq!(found(&key("+", true, false, false), meta), None);
    assert_eq!(found(&key("+", true, true, false), control), None);
    assert_eq!(found(&key("+", true, false, true), control), None);
    assert_eq!(found(&key("+", false, false, false), control), None);
    assert_eq!(found(&key("0", true, false, false), control), None);
    // Shift is let be: it makes + of = on many layouts.
    let shifted = KeyEvent {
        shift: true,
        ..key("+", true, false, false)
    };
    assert_eq!(found(&shifted, control), Some("font.larger"));
}

#[test]
fn shortcuts_that_are_not_keys_or_are_taken_are_refused() {
    let with =
        |shortcuts: Value| refused(json!([{"id": "a", "label": "A", "shortcuts": shortcuts}]));
    for wrong in [
        json!("+"),
        json!([1]),
        json!([""]),
        json!(["ab"]),
        json!(["Enter"]),
        json!([" "]),
        json!(["\u{7}"]),
        json!(["\u{202e}"]),
        json!(["a", "b", "c", "d", "e"]),
    ] {
        assert!(with(wrong.clone()).contains("shortcuts"), "{wrong}");
    }
    assert!(with(json!(["+", "+"])).contains("another shortcut"));
    let taken = refused(json!([
        {"id": "a", "label": "A", "shortcuts": ["+"]},
        {"label": "G", "items": [{"id": "b", "label": "B", "shortcuts": ["+"]}]},
    ]));
    assert!(taken.contains("another shortcut"), "{taken}");
    // Four are allowed, and none is the same as no field.
    assert!(parsed(json!([{"id": "a", "label": "A", "shortcuts": ["1", "2", "3", "4"]}])).is_ok());
    assert_eq!(
        parsed(json!([{"id": "a", "label": "a", "shortcuts": []}])).unwrap(),
        parsed(json!([item("a")])).unwrap()
    );
}
