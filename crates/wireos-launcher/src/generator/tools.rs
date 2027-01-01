//! The tools the model writes an app with, as the launcher service
//! offers them to the agent over MCP for a prompt of the home screen's
//! field (design decision 35): the agent gives them to the model as it
//! gives an app's, without the prefix `generator.`.

use serde_json::{Value, json};

/// What the tools' names begin with, and the ID the agent is given for
/// the prompt's app.
pub const PREFIX: &str = "generator";

/// One of the tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    WriteFile,
    EditFile,
    ReadFile,
    DeleteFile,
    ListFiles,
    BuildAndTry,
    Finish,
    StartNewApp,
}

impl Tool {
    pub const ALL: [Tool; 8] = [
        Tool::WriteFile,
        Tool::EditFile,
        Tool::ReadFile,
        Tool::DeleteFile,
        Tool::ListFiles,
        Tool::BuildAndTry,
        Tool::Finish,
        Tool::StartNewApp,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tool::WriteFile => "write_file",
            Tool::EditFile => "edit_file",
            Tool::ReadFile => "read_file",
            Tool::DeleteFile => "delete_file",
            Tool::ListFiles => "list_files",
            Tool::BuildAndTry => "build_and_try",
            Tool::Finish => "finish",
            Tool::StartNewApp => "start_new_app",
        }
    }

    /// The tool named `name`, as the agent names it: `generator.NAME`.
    pub fn named(name: &str) -> Option<Tool> {
        let name = name.strip_prefix(PREFIX)?.strip_prefix('.')?;
        Tool::ALL.into_iter().find(|tool| tool.name() == name)
    }

    fn title(self) -> &'static str {
        match self {
            Tool::WriteFile => "Write a file",
            Tool::EditFile => "Edit a file",
            Tool::ReadFile => "Read a file",
            Tool::DeleteFile => "Delete a file",
            Tool::ListFiles => "List the files",
            Tool::BuildAndTry => "Build and try the app",
            Tool::Finish => "Put the app on the home screen",
            Tool::StartNewApp => "Start a new app",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Tool::WriteFile => {
                "Writes a source file of the app, in place of what it held. A path is src/NAME.ts \
                 or src/NAME.tsx, NAME of lowercase letters, digits, and hyphens; the build starts \
                 from src/main.ts. At most 12 files, 24 KiB each, 128 KiB in all."
            }
            Tool::EditFile => {
                "Replaces text in a file: the one place that holds old_text with new_text, or, \
                 with edits, each old_text with its new_text in the order given, each in the file \
                 as the ones before it left it. Each old_text must occur exactly once: give enough \
                 of it. If one does not, nothing is changed. Make every change of a file that a \
                 fix needs in one call with edits, at most 32."
            }
            Tool::ReadFile => "The text of a source file.",
            Tool::DeleteFile => "Removes a source file.",
            Tool::ListFiles => "The app's source files and their sizes.",
            Tool::BuildAndTry => {
                "Type-checks the sources with TypeScript, bundles them with Bun, then starts the \
                 app on a screen no one sees and describes what it drew, after it starts and after \
                 each action: tap a text, tap at x and y, type into a text field by its \
                 placeholder (and press Enter with submit), drag from a text or from x and y to \
                 to_x and to_y as a finger does, or wait. Returns the compiler's errors, or what \
                 the app wrote to its standard error and the screen; for a tap or a drag that \
                 changed nothing, the layer that took it. The app has \
                 no network while it is tried. Call it after every change, before finish."
            }
            Tool::Finish => {
                "Puts the app, as it was last built and tried, on the user's home screen, for this \
                 session. Call it only after build_and_try succeeded on the files as they are. \
                 Calling it again after more changes replaces the app this conversation made."
            }
            Tool::StartNewApp => {
                "Forgets the files, so that the next finish makes another app instead of replacing \
                 the one this conversation made. For when the user asks for a different app."
            }
        }
    }

    fn read_only(self) -> bool {
        matches!(self, Tool::ReadFile | Tool::ListFiles)
    }

    fn input_schema(self) -> Value {
        let path = json!({"type": "string", "description": "src/NAME.ts or src/NAME.tsx"});
        match self {
            Tool::WriteFile => json!({
                "type": "object",
                "properties": {"path": path, "content": {"type": "string"}},
                "required": ["path", "content"],
            }),
            Tool::EditFile => json!({
                "type": "object",
                "properties": {
                    "path": path,
                    "old_text": {"type": "string", "description": "One replacement: the text to replace"},
                    "new_text": {"type": "string", "description": "One replacement: what replaces it"},
                    "edits": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": super::files::MAX_EDITS,
                        "description": "Several replacements, made in order, instead of old_text and new_text",
                        "items": {
                            "type": "object",
                            "properties": {
                                "old_text": {"type": "string"},
                                "new_text": {"type": "string"},
                            },
                            "required": ["old_text", "new_text"],
                        },
                    },
                },
                "required": ["path"],
            }),
            Tool::ReadFile | Tool::DeleteFile => json!({
                "type": "object",
                "properties": {"path": path},
                "required": ["path"],
            }),
            Tool::ListFiles | Tool::StartNewApp => json!({"type": "object", "properties": {}}),
            Tool::BuildAndTry => json!({
                "type": "object",
                "properties": {
                    "actions": {
                        "type": "array",
                        "maxItems": super::trial::MAX_ACTIONS,
                        "description": "What to do to the app after it starts, in order.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "kind": {"type": "string", "enum": ["tap", "type", "drag", "wait"]},
                                "text": {"type": "string", "description": "tap: the text drawn to tap; type: what to type; drag: the text drawn to start at"},
                                "x": {"type": "number", "description": "tap: where; drag: where to start, without text"},
                                "y": {"type": "number"},
                                "to_x": {"type": "number", "description": "drag: where to release"},
                                "to_y": {"type": "number"},
                                "field": {"type": "string", "description": "type: the field's placeholder; empty for the first field"},
                                "submit": {"type": "boolean", "description": "type: press Enter after"},
                                "ms": {"type": "integer", "description": "wait: how long, at most 10000"},
                            },
                            "required": ["kind"],
                        },
                    },
                },
            }),
            Tool::Finish => json!({
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "The app's name under its icon: 1 to 20 characters"},
                    "icon": {"type": "string", "description": "What the icon shows: 1 or 2 characters, a letter, digit, or symbol drawn in one color, such as \"\u{2605}\", \"%\", or \"Tc\"; no emoji, nor a symbol that some screens draw as one, such as \u{2600} or \u{2714}"},
                    "color": {"type": "string", "description": "The icon's color, #rrggbb, dark enough that white text reads on it"},
                    "hosts": {
                        "type": "array",
                        "maxItems": super::MAX_HOSTS,
                        "items": {"type": "string"},
                        "description": "The hosts the app fetches from with net, such as api.open-meteo.com, which the user is asked to allow when the app first opens",
                    },
                },
                "required": ["name", "icon", "color"],
            }),
        }
    }
}

/// The result of `tools/list` for the generator's prompt.
pub fn list() -> Value {
    let tools: Vec<Value> = Tool::ALL
        .iter()
        .map(|tool| {
            json!({
                "name": format!("{PREFIX}.{}", tool.name()),
                "title": tool.title(),
                "description": tool.description(),
                "inputSchema": tool.input_schema(),
                "annotations": {"readOnlyHint": tool.read_only()},
            })
        })
        .collect();
    json!({"tools": tools})
}

/// A result of `tools/call` that says `text`, an error if `error`.
pub fn result(text: &str, error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": error})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_listed_under_the_prefix_and_found_by_its_name() {
        let listed = list();
        let names: Vec<&str> = listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), Tool::ALL.len());
        for (name, tool) in names.iter().zip(Tool::ALL) {
            assert_eq!(Tool::named(name), Some(tool));
            // The agent drops the prefix: what is left is a function's name.
            let short = name.strip_prefix("generator.").unwrap();
            assert!(short.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
        }
        assert_eq!(Tool::named("write_file"), None);
        assert_eq!(Tool::named("calendar.write_file"), None);
        assert_eq!(Tool::named("generator.nothing"), None);
    }

    #[test]
    fn build_and_try_offers_every_action_the_trial_takes() {
        let schema = Tool::BuildAndTry.input_schema();
        let kinds = &schema["properties"]["actions"]["items"]["properties"]["kind"]["enum"];
        assert_eq!(kinds, &json!(["tap", "type", "drag", "wait"]));
        assert!(Tool::BuildAndTry.description().contains("drag from a text"));
    }

    #[test]
    fn edit_files_description_gives_its_limit() {
        let limit = format!("at most {}", super::super::files::MAX_EDITS);
        assert!(Tool::EditFile.description().contains(&limit));
    }
}
