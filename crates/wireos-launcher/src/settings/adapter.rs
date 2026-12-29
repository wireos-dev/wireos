//! What an adapter writes: a port's settings in the format of its own
//! settings file, from the values its declaration reads.
//!
//! An adapter is data, never code: the format is one of the service's,
//! and every value is written escaped for it. The service writes the
//! file outside the sandbox and binds it read-only to the adapter's path
//! inside, so that the port reads it as its own settings file and cannot
//! change it.

use serde_json::{Map, Value};

use super::declaration::{Adapter, Format};
use super::value::string_ok;

/// The first line of every file an adapter writes.
const HEADER: &str =
    "# Written by WireOS from the user's settings, which the Settings app changes.";

/// The file `adapter` writes for `values`, every setting of the port with
/// the value it reads. A key the adapter has no name for is not written.
pub fn contents(adapter: &Adapter, values: &Map<String, Value>) -> String {
    match adapter.format {
        Format::KeyValue => key_value(adapter, values),
    }
}

/// `name = value` lines: a boolean or a number as JSON writes it, and a
/// string in double quotes, with `"` and `\` after a backslash.
fn key_value(adapter: &Adapter, values: &Map<String, Value>) -> String {
    let mut text = format!("{HEADER}\n");
    for (key, name) in &adapter.names {
        let written = match values.get(key) {
            Some(Value::Bool(value)) => value.to_string(),
            Some(Value::Number(value)) => value.to_string(),
            // A string with a control character is never admitted; this
            // keeps one from ending a line, whatever let it through.
            Some(Value::String(value)) if string_ok(value) => {
                let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\"")
            }
            _ => continue,
        };
        text.push_str(&format!("{name} = {written}\n"));
    }
    text
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn adapter() -> Adapter {
        Adapter {
            file: "/home/app/.config/ghostty/config".to_owned(),
            format: Format::KeyValue,
            names: vec![
                ("fontSize".to_owned(), "font-size".to_owned()),
                ("theme".to_owned(), "theme".to_owned()),
                ("bold".to_owned(), "bold-is-bright".to_owned()),
            ],
        }
    }

    fn values(pairs: Value) -> Map<String, Value> {
        pairs.as_object().unwrap().clone()
    }

    #[test]
    fn each_named_setting_is_a_line_of_its_name_and_value() {
        let text = contents(
            &adapter(),
            &values(json!({"fontSize": 15, "theme": "Dracula", "bold": true, "other": 1})),
        );
        assert_eq!(
            text,
            format!("{HEADER}\nfont-size = 15\ntheme = \"Dracula\"\nbold-is-bright = true\n")
        );
    }

    #[test]
    fn a_string_is_quoted_and_escaped_and_never_ends_a_line() {
        let text = contents(
            &adapter(),
            &values(json!({"theme": "a \"b\" \\ c", "fontSize": 13.5})),
        );
        assert!(text.contains("theme = \"a \\\"b\\\" \\\\ c\"\n"), "{text}");
        assert!(text.contains("font-size = 13.5\n"), "{text}");
        for value in ["one\ntheme = x", "a\rb", "a\u{2028}b", "nul\0"] {
            let text = contents(&adapter(), &values(json!({"theme": value})));
            assert_eq!(text, format!("{HEADER}\n"), "{value:?}");
        }
    }
}
