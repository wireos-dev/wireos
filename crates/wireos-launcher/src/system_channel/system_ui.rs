//! The area `systemUi` of the system channel, for the system UI: the app
//! that draws what the system shows over the apps, today the system menu of the
//! app in front.
//!
//! The service opens and closes the system menu and says so with events; the
//! system UI draws it, and says what the user picked, or that the user
//! closed it. What it may pick is an item of the system menu that is open and
//! nothing else: the service checks, and only then tells the app.

use serde_json::{Map, Value, json};
use viewwire_sdk::ShortcutModifier;

use super::menu::{MAX_ID_LENGTH, Menu};
use super::{Action, Failure, Outcome, REFUSED, event, no_such_method};

/// `systemUi.pick` when the system menu has no item of that `id` that can be
/// picked.
pub const NO_SUCH_ITEM: i32 = -32001;

/// The longest prompt the user may type, in characters.
pub const MAX_PROMPT_CHARS: usize = crate::agent::prompts::MAX_PROMPT_CHARS;

/// Answers the request for `action`, the part of the method's name after
/// `systemUi.`, while `menu` is the system menu that is open, if one is.
/// `prompt` says whether a prompt may be sent now, or why not.
pub fn handle(
    action: &str,
    params: &Map<String, Value>,
    menu: Option<&Menu>,
    prompt: Result<(), &str>,
) -> Result<Outcome, Failure> {
    match action {
        "prompt" => {
            let Some(Value::String(text)) = params.get("text") else {
                return Err(Failure::params("text is not a string"));
            };
            let length = text.chars().count();
            if params.len() != 1 || text.trim().is_empty() || length > MAX_PROMPT_CHARS {
                return Err(Failure::params(format!(
                    "prompt takes a text of 1 to {MAX_PROMPT_CHARS} characters and nothing else"
                )));
            }
            prompt.map_err(|why| Failure::new(REFUSED, format!("systemUi.prompt: {why}")))?;
            Ok(Outcome::doing(Action::Prompt(text.trim().to_owned())))
        }
        "pick" => {
            let Some(Value::String(id)) = params.get("id") else {
                return Err(Failure::params("id is not a string"));
            };
            if params.len() != 1 || id.len() > MAX_ID_LENGTH {
                return Err(Failure::params("pick takes an id and nothing else"));
            }
            let Some(menu) = menu else {
                return Err(Failure::new(REFUSED, "systemUi.pick: no menu is open"));
            };
            if !menu.can_pick(id) {
                return Err(Failure::new(
                    NO_SUCH_ITEM,
                    "systemUi.pick: the menu has no such item that can be picked",
                ));
            }
            Ok(Outcome::doing(Action::Pick(id.clone())))
        }
        // Whether there is a change to undo is the service's to know:
        // with none, it does nothing.
        "undo" if params.is_empty() => Ok(Outcome::doing(Action::Undo)),
        "undo" => Err(Failure::params("undo takes no parameters")),
        "dismiss" if params.is_empty() => Ok(Outcome::doing(Action::Dismiss)),
        "dismiss" => Err(Failure::params("dismiss takes no parameters")),
        _ => Err(no_such_method()),
    }
}

/// Where the system menu is opened from, and what it is opened for, as the
/// event that opens it says.
pub struct Opened<'a> {
    /// The name of the app in front, as its entry in the registry has it.
    pub app: &'a str,
    /// Its color, as `0xrrggbb`.
    pub color: u32,
    pub menu: &'a Menu,
    /// The menu button, in the coordinates of the system UI's viewport,
    /// which is the whole screen.
    pub anchor: viewwire_sdk::Rect,
    /// The modifier of the display's platform, which the system menu shows
    /// with the shortcuts.
    pub modifier: ShortcutModifier,
}

/// The modifier of the shortcuts, as the events name it.
fn modifier(modifier: ShortcutModifier) -> &'static str {
    match modifier {
        ShortcutModifier::Control => "control",
        ShortcutModifier::Meta => "meta",
    }
}

fn rectangle(at: viewwire_sdk::Rect) -> Value {
    json!({"x": at.x, "y": at.y, "width": at.width, "height": at.height})
}

/// `systemUi.menuOpened`: the user pressed the menu button.
pub fn opened(opened: &Opened) -> Vec<u8> {
    event(
        "systemUi.menuOpened",
        json!({
            "app": {"name": opened.app, "color": format!("#{:06x}", opened.color)},
            "items": opened.menu.to_json(),
            "anchor": rectangle(opened.anchor),
            "shortcutModifier": modifier(opened.modifier),
        }),
    )
}

/// `systemUi.menuChanged`: the system menu that is open has new items, its
/// button moved, or the display's modifier changed.
pub fn changed(menu: &Menu, anchor: viewwire_sdk::Rect, shortcuts: ShortcutModifier) -> Vec<u8> {
    event(
        "systemUi.menuChanged",
        json!({
            "items": menu.to_json(),
            "anchor": rectangle(anchor),
            "shortcutModifier": modifier(shortcuts),
        }),
    )
}

/// `systemUi.promptChanged`: the prompt field under the open app, with
/// what `shown` says of its conversation, or `None` when no field is
/// shown. `app` is the open app's name and color, `model` the model's
/// ID, and `height` the height of the field's strip at the bottom of
/// the system UI's viewport, which the app's slot leaves free.
pub fn prompt_changed(prompt: Option<(&str, u32, &str, f32, Value)>) -> Vec<u8> {
    let params = match prompt {
        None => json!({"prompt": null}),
        Some((app, color, model, height, mut shown)) => {
            shown["app"] = json!({"name": app, "color": format!("#{color:06x}")});
            shown["model"] = json!(model);
            shown["height"] = json!(height);
            json!({"prompt": shown})
        }
    };
    event("systemUi.promptChanged", params)
}

/// `systemUi.menuClosed`: the system menu is closed, whoever closed it.
pub fn closed() -> Vec<u8> {
    event("systemUi.menuClosed", json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system_channel::{INVALID_PARAMS, METHOD_NOT_FOUND};

    fn menu() -> Menu {
        let params = json!({"items": [
            {"id": "a", "label": "A"},
            {"id": "off", "label": "Off", "enabled": false},
        ]});
        Menu::parse(params.as_object().unwrap()).unwrap()
    }

    fn code(action: &str, params: Value, menu: Option<&Menu>) -> i32 {
        handle(action, params.as_object().unwrap(), menu, Ok(()))
            .unwrap_err()
            .code
    }

    #[test]
    fn an_item_of_the_menu_that_is_open_can_be_picked_and_nothing_else() {
        let menu = menu();
        let picked = handle(
            "pick",
            json!({"id": "a"}).as_object().unwrap(),
            Some(&menu),
            Ok(()),
        );
        assert_eq!(picked.unwrap().action, Some(Action::Pick("a".into())));
        assert_eq!(code("pick", json!({"id": "a"}), None), REFUSED);
        assert_eq!(
            code("pick", json!({"id": "off"}), Some(&menu)),
            NO_SUCH_ITEM
        );
        assert_eq!(code("pick", json!({"id": "b"}), Some(&menu)), NO_SUCH_ITEM);
        for params in [
            json!({}),
            json!({"id": 1}),
            json!({"id": "a", "more": 1}),
            json!({"id": "a".repeat(65)}),
        ] {
            assert_eq!(code("pick", params, Some(&menu)), INVALID_PARAMS);
        }
    }

    #[test]
    fn the_menu_can_be_dismissed_whether_or_not_it_is_open() {
        let dismissed = handle("dismiss", &Map::new(), None, Ok(())).unwrap();
        assert_eq!(dismissed.action, Some(Action::Dismiss));
        assert_eq!(code("dismiss", json!({"x": 1}), None), INVALID_PARAMS);
        assert_eq!(code("open", json!({}), None), METHOD_NOT_FOUND);
    }

    #[test]
    fn an_undo_takes_nothing_and_the_service_decides_whether_there_is_one() {
        let undone = handle("undo", &Map::new(), None, Err("no field")).unwrap();
        assert_eq!(undone.action, Some(Action::Undo));
        assert_eq!(code("undo", json!({"version": 1}), None), INVALID_PARAMS);
    }

    #[test]
    fn a_prompt_is_taken_when_the_service_can_send_it() {
        let ask = |text: Value, prompt| {
            handle(
                "prompt",
                json!({"text": text}).as_object().unwrap(),
                None,
                prompt,
            )
        };
        assert_eq!(
            ask(json!(" Lunch at noon "), Ok(())).unwrap().action,
            Some(Action::Prompt("Lunch at noon".into()))
        );
        assert_eq!(ask(json!("x"), Err("busy")).unwrap_err().code, REFUSED);
        for text in [
            json!(""),
            json!("  "),
            json!(1),
            json!("x".repeat(MAX_PROMPT_CHARS + 1)),
        ] {
            assert_eq!(ask(text, Ok(())).unwrap_err().code, INVALID_PARAMS);
        }
    }

    #[test]
    fn the_prompt_event_says_the_app_the_model_and_the_conversation() {
        let shown = json!({"state": "idle", "exchanges": []});
        let event: Value = serde_json::from_slice(&prompt_changed(Some((
            "Calendar", 0xff3b30, "a/b", 64.0, shown,
        ))))
        .unwrap();
        assert_eq!(event["method"], "systemUi.promptChanged");
        let prompt = &event["params"]["prompt"];
        assert_eq!(
            prompt["app"],
            json!({"name": "Calendar", "color": "#ff3b30"})
        );
        assert_eq!(prompt["model"], "a/b");
        assert_eq!(prompt["height"], 64.0);
        assert_eq!(prompt["state"], "idle");
        let hidden: Value = serde_json::from_slice(&prompt_changed(None)).unwrap();
        assert_eq!(hidden["params"], json!({"prompt": null}));
    }

    #[test]
    fn the_events_say_what_the_menu_is_and_where_its_button_is() {
        let menu = menu();
        let anchor = viewwire_sdk::rect(736.0, 0.0, 64.0, 48.0);
        let opened = Opened {
            app: "Terminal",
            color: 0x3b4252,
            menu: &menu,
            anchor,
            modifier: ShortcutModifier::Meta,
        };
        let event: Value = serde_json::from_slice(&super::opened(&opened)).unwrap();
        assert_eq!(event["method"], "systemUi.menuOpened");
        assert_eq!(
            event["params"]["app"],
            json!({"name": "Terminal", "color": "#3b4252"})
        );
        assert_eq!(event["params"]["items"], menu.to_json());
        assert_eq!(event["params"]["anchor"]["x"], 736.0);
        assert_eq!(event["params"]["shortcutModifier"], "meta");
        let control = ShortcutModifier::Control;
        let event: Value = serde_json::from_slice(&changed(&menu, anchor, control)).unwrap();
        assert_eq!(event["method"], "systemUi.menuChanged");
        assert_eq!(event["params"]["shortcutModifier"], "control");
        let event: Value = serde_json::from_slice(&closed()).unwrap();
        assert_eq!(event["params"], json!({}));
    }
}
