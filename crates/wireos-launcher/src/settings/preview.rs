//! The preview of a choice: a small drawing that the Settings app shows
//! in a card for each choice of an `enum`, as Mac Terminal shows its
//! profiles (`docs/unified-settings.md`).
//!
//! A preview is data, not a picture and not code: a list of elements in a
//! frame of the aspect ratio 4:3, each placed in fractions of the frame,
//! so that the Settings app draws any app's previews with nothing of the
//! app in it. Two kinds of element:
//!
//! - `{"rect": [x, y, w, h], "color": "#rrggbb"}`, a rectangle;
//! - `{"text": "...", "at": [x, y], "size": s, "color": "#rrggbb"}`, a
//!   line of text whose box has its top left corner at (x, y) and whose
//!   em size is `s` of the frame's height, with an optional `"font"`,
//!   `monospace`, `sans-serif`, or `serif`.
//!
//! x and w are fractions of the frame's width, y, h, and s of its height.
//! A preview comes from a declaration, which is untrusted: every number,
//! color, and string is bounded here.

use serde_json::{Map, Value};

use super::value::string_ok;

/// The most elements of one preview.
pub const MAX_ELEMENTS: usize = 16;
/// The longest text of an element, in bytes.
pub const MAX_TEXT_LENGTH: usize = 32;
/// The largest em size of a text, as a fraction of the frame's height.
pub const MAX_TEXT_SIZE: f64 = 0.5;
/// How far past the frame's edge a rectangle may reach, for sums such as
/// 0.1 + 0.9 that binary floating point does not hold exactly.
const EDGE_TOLERANCE: f64 = 1e-9;
/// The families a text may name, which every display has.
const FONTS: [&str; 3] = ["monospace", "sans-serif", "serif"];

/// Checks the preview `value`, and returns it as it was given: a list of
/// 1 to [`MAX_ELEMENTS`] elements, each with only the fields its kind
/// has, every one within its bounds.
pub fn parse_preview(value: Value) -> Result<Value, String> {
    let Value::Array(elements) = &value else {
        return Err("a preview is not a list of elements".to_owned());
    };
    if elements.is_empty() || elements.len() > MAX_ELEMENTS {
        return Err(format!("a preview has not 1 to {MAX_ELEMENTS} elements"));
    }
    for (index, element) in elements.iter().enumerate() {
        element_ok(element).map_err(|why| format!("element {}: {why}", index + 1))?;
    }
    Ok(value)
}

fn element_ok(element: &Value) -> Result<(), String> {
    let Value::Object(fields) = element else {
        return Err("not an object".to_owned());
    };
    color_ok(fields.get("color"))?;
    let allowed: &[&str] = if let Some(rect) = fields.get("rect") {
        let [x, y, w, h] = fractions::<4>(rect, "rect")?;
        if x + w > 1.0 + EDGE_TOLERANCE || y + h > 1.0 + EDGE_TOLERANCE {
            return Err("the rect reaches out of the frame".to_owned());
        }
        &["rect", "color"]
    } else if let Some(text) = fields.get("text") {
        text_ok(text)?;
        fractions::<2>(fields.get("at").unwrap_or(&Value::Null), "at")?;
        match fields.get("size").and_then(Value::as_f64) {
            Some(size) if size > 0.0 && size <= MAX_TEXT_SIZE => {}
            _ => {
                return Err(format!(
                    "size is not more than 0 and at most {MAX_TEXT_SIZE}"
                ));
            }
        }
        match fields.get("font") {
            None => {}
            Some(Value::String(font)) if FONTS.contains(&font.as_str()) => {}
            Some(_) => return Err("font is not monospace, sans-serif, or serif".to_owned()),
        }
        &["text", "at", "size", "font", "color"]
    } else {
        return Err("neither a rect nor a text".to_owned());
    };
    unknown(fields, allowed)
}

/// Refuses any field of `fields` but those `allowed`.
fn unknown(fields: &Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    match fields.keys().find(|name| !allowed.contains(&name.as_str())) {
        None => Ok(()),
        Some(name) => Err(format!("the element has the unknown field {name}")),
    }
}

/// `value` as `N` numbers, each from 0 to 1.
fn fractions<const N: usize>(value: &Value, name: &str) -> Result<[f64; N], String> {
    let refused = || format!("{name} is not {N} numbers from 0 to 1");
    let Value::Array(items) = value else {
        return Err(refused());
    };
    if items.len() != N {
        return Err(refused());
    }
    let mut numbers = [0.0; N];
    for (number, item) in numbers.iter_mut().zip(items) {
        *number = item
            .as_f64()
            .filter(|number| (0.0..=1.0).contains(number))
            .ok_or_else(refused)?;
    }
    Ok(numbers)
}

/// A color: `#` and six hexadecimal digits.
fn color_ok(value: Option<&Value>) -> Result<(), String> {
    match value {
        Some(Value::String(color))
            if color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            Ok(())
        }
        _ => Err("color is not #rrggbb".to_owned()),
    }
}

/// A text: 1 to [`MAX_TEXT_LENGTH`] bytes with no control character.
fn text_ok(value: &Value) -> Result<(), String> {
    match value {
        Value::String(text)
            if !text.is_empty() && text.len() <= MAX_TEXT_LENGTH && string_ok(text) =>
        {
            Ok(())
        }
        _ => Err(format!(
            "text is not 1 to {MAX_TEXT_LENGTH} bytes without a control character"
        )),
    }
}
