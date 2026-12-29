//! The checks of a choice's preview: what is taken, and every bound.

use serde_json::{Value, json};

use super::declaration::{Declaration, Kind};
use super::preview::*;

/// A preview as a terminal's might be: its background, and a word.
fn terminal() -> Value {
    json!([
        {"rect": [0, 0, 1, 1], "color": "#282a36"},
        {"text": "user$ ls", "at": [0.06, 0.1], "size": 0.14, "font": "monospace",
         "color": "#F8F8F2"},
    ])
}

/// The preview `preview` with its element `index` changed by `change`.
fn with(index: usize, change: impl FnOnce(&mut Value)) -> Value {
    let mut preview = terminal();
    change(&mut preview[index]);
    preview
}

fn refused(preview: Value) -> String {
    parse_preview(preview.clone()).expect_err(&preview.to_string())
}

#[test]
fn a_preview_is_taken_as_it_is_written() {
    assert_eq!(parse_preview(terminal()).unwrap(), terminal());
}

#[test]
fn a_preview_has_one_to_sixteen_elements_each_a_rect_or_a_text() {
    assert!(refused(json!([])).contains("not 1 to 16"));
    let many: Vec<Value> = (0..=MAX_ELEMENTS).map(|_| terminal()[0].clone()).collect();
    assert!(refused(json!(many)).contains("not 1 to 16"));
    let most: Vec<Value> = (0..MAX_ELEMENTS).map(|_| terminal()[0].clone()).collect();
    assert!(parse_preview(json!(most)).is_ok());
    assert!(refused(json!({"rect": [0, 0, 1, 1]})).contains("not a list"));
    assert!(refused(json!(["rect"])).contains("element 1: not an object"));
    assert!(refused(json!([{"color": "#000000"}])).contains("neither a rect nor a text"));
    assert!(
        refused(json!([{"circle": [0.5, 0.5, 0.1], "color": "#000000"}]))
            .contains("neither a rect nor a text")
    );
    let both = with(0, |element| element["text"] = json!("a"));
    assert!(refused(both).contains("unknown field text"));
    let extra = with(1, |element| element["onTap"] = json!("run"));
    assert!(refused(extra).contains("element 2: the element has the unknown field onTap"));
}

#[test]
fn places_and_sizes_are_fractions_of_the_frame() {
    let rect = |value: Value| with(0, |element| element["rect"] = value);
    assert!(parse_preview(rect(json!([0.1, 0.2, 0.9, 0.8]))).is_ok());
    for bad in [
        json!([0, 0, 1]),
        json!([0, 0, 1, 1, 0]),
        json!([-0.1, 0, 0.5, 0.5]),
        json!([0, 0, 1.5, 1]),
        json!([0, "0", 1, 1]),
        json!("0 0 1 1"),
    ] {
        assert!(
            refused(rect(bad.clone())).contains("rect is not 4 numbers"),
            "{bad}"
        );
    }
    assert!(refused(rect(json!([0.5, 0, 0.6, 1]))).contains("out of the frame"));
    assert!(refused(rect(json!([0, 0.5, 1, 0.6]))).contains("out of the frame"));
    let at = |value: Value| with(1, |element| element["at"] = value);
    assert!(refused(at(json!([0.5]))).contains("at is not 2 numbers"));
    assert!(refused(at(json!([0.5, 1.01]))).contains("at is not 2 numbers"));
    assert!(
        refused(with(1, |element| element
            .as_object_mut()
            .unwrap()
            .remove("at")
            .map(drop)
            .unwrap()))
        .contains("at is not")
    );
    let size = |value: Value| with(1, |element| element["size"] = value);
    assert!(parse_preview(size(json!(MAX_TEXT_SIZE))).is_ok());
    for bad in [json!(0), json!(-0.1), json!(0.51), json!("0.1")] {
        assert!(refused(size(bad.clone())).contains("size is not"), "{bad}");
    }
}

#[test]
fn colors_texts_and_fonts_are_bounded() {
    let color = |value: Value| with(0, |element| element["color"] = value);
    for bad in [
        json!("#fff"),
        json!("282a36"),
        json!("#282a3g"),
        json!("#282a366"),
        json!("red"),
        json!(0x282a36),
    ] {
        assert!(
            refused(color(bad.clone())).contains("color is not #rrggbb"),
            "{bad}"
        );
    }
    let text = |value: Value| with(1, |element| element["text"] = value);
    assert!(parse_preview(text(json!("x".repeat(MAX_TEXT_LENGTH)))).is_ok());
    for bad in [
        json!(""),
        json!("x".repeat(MAX_TEXT_LENGTH + 1)),
        json!("a\nb"),
        json!("a\u{1b}[31m"),
        json!(1),
    ] {
        assert!(
            refused(text(bad.clone())).contains("text is not 1 to 32 bytes"),
            "{bad}"
        );
    }
    // Eleven characters of three bytes each are 33 bytes.
    assert!(refused(text(json!("✓".repeat(11)))).contains("text is not"));
    let font = |value: Value| with(1, |element| element["font"] = value);
    assert!(parse_preview(font(json!("serif"))).is_ok());
    assert!(refused(font(json!("Comic Sans"))).contains("font is not"));
}

#[test]
fn an_enum_carries_a_preview_for_each_choice_and_the_settings_app_is_given_them() {
    let theme = |previews: Value| {
        let text = json!({"app": "notes", "settings": [
            {"key": "theme", "title": "Theme", "type": "string", "enum": ["", "Dracula"],
             "enumPreviews": previews, "default": ""}
        ]});
        Declaration::parse(&text.to_string(), "notes")
    };
    let declaration = theme(json!([terminal(), terminal()])).unwrap();
    let Kind::Choice { previews, .. } = &declaration.settings[0].kind else {
        panic!("not a choice");
    };
    assert_eq!(previews.as_deref(), Some(&[terminal(), terminal()][..]));
    assert!(
        theme(json!([terminal()]))
            .unwrap_err()
            .contains("not as long as enum")
    );
    let broken = with(0, |element| element["color"] = json!("#000"));
    assert!(
        theme(json!([terminal(), broken]))
            .unwrap_err()
            .contains("the preview of Dracula: element 1: color is not")
    );
    let from = json!({"app": "notes", "settings": [
        {"key": "theme", "title": "Theme", "type": "string", "enumFrom": "/t",
         "enumPreviews": [terminal()], "default": ""}
    ]});
    assert!(
        Declaration::parse(&from.to_string(), "notes")
            .unwrap_err()
            .contains("no enumTitles or enumPreviews")
    );
    let field = json!({"app": "notes", "settings": [
        {"key": "name", "title": "Name", "type": "string", "enumPreviews": [], "default": ""}
    ]});
    assert!(
        Declaration::parse(&field.to_string(), "notes")
            .unwrap_err()
            .contains("no choices")
    );
}
