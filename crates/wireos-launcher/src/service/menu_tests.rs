//! Tests of the system menu of the app in front: what the service takes from an
//! app, what it passes to the system UI and when, what it takes from the
//! system UI, and where pointers and keys go while the system menu is open.

use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use viewwire_sdk::{Capabilities, KeyEvent, KeyPhase, LayerId, SceneGraphApp, ShortcutModifier};

use crate::registry::SYSTEM_UI_APP;

use super::testing::{Channel, StandIns};
use super::tests::{Harness, shown};

/// The menu button, at the right end of the bar of an 800 wide screen.
const MENU_BUTTON: (f32, f32) = (780.0, 20.0);
/// Somewhere in the open app's slot, away from the bar.
const IN_THE_APP: (f32, f32) = (400.0, 300.0);

fn terminal_menu() -> Value {
    json!({"items": [
        {"label": "Font Size", "items": [
            {"id": "font.larger", "label": "Larger"},
            {"id": "font.default", "label": "Default", "enabled": false},
        ]},
        {"label": "Theme", "radio": true, "items": [
            {"id": "theme.ghostty", "label": "Ghostty", "checked": true},
            {"id": "theme.dracula", "label": "Dracula"},
        ]},
    ]})
}

/// A service with the Terminal open, and the ends of the system
/// channels of the Terminal and of the system UI.
struct Menus {
    harness: Harness,
    app: Channel,
    system_ui: Channel,
}

impl Menus {
    fn new() -> Menus {
        Menus::with(StandIns::default())
    }

    fn with(start: StandIns) -> Menus {
        let mut harness = Harness::with(start, &crate::registry::LAUNCHER_APP);
        let system_ui = harness.start.channel_of("system-ui");
        harness.open("ghostty");
        harness.events();
        let app = harness.start.channel_of("ghostty");
        Menus {
            harness,
            app,
            system_ui,
        }
    }

    /// Sends `method` with `params` from the Terminal, and returns what
    /// it got back.
    fn app_asks(&mut self, method: &str, params: Value) -> Vec<Value> {
        self.app.ask(method, params);
        self.harness.tick();
        self.app.received()
    }

    /// Sends `method` with `params` from the system UI, and returns what
    /// it got back.
    fn system_ui_asks(&mut self, method: &str, params: Value) -> Vec<Value> {
        self.system_ui.ask(method, params);
        self.harness.tick();
        self.system_ui.received()
    }

    fn menu_button_shows(&self) -> bool {
        let button = self.harness.service.screen.as_ref().unwrap().bar.menu();
        self.harness.display.hit(MENU_BUTTON.0, MENU_BUTTON.1) == Some(button)
    }

    /// Whether the system UI's slot is drawn: its stand-in fills it.
    fn system_ui_shows(&self) -> bool {
        !self.harness.display.fills(shown(&SYSTEM_UI_APP)).is_empty()
    }

    /// Sets the Terminal's system menu and opens it, and returns what the
    /// system UI was sent.
    fn open_menu(&mut self) -> Vec<Value> {
        let answered = self.app_asks("menu.set", terminal_menu());
        assert_eq!(
            answered,
            [json!({"jsonrpc": "2.0", "id": answered[0]["id"], "result": {}})]
        );
        self.harness.tap(MENU_BUTTON);
        self.system_ui.received()
    }
}

fn methods(messages: &[Value]) -> Vec<&str> {
    messages
        .iter()
        .map(|message| message["method"].as_str().unwrap_or("response"))
        .collect()
}

fn error(messages: &[Value]) -> i64 {
    assert_eq!(messages.len(), 1, "{messages:?}");
    messages[0]["error"]["code"].as_i64().expect("an error")
}

#[test]
fn an_apps_menu_is_drawn_by_the_system_ui_when_its_button_is_tapped() {
    let mut menus = Menus::new();
    // Nothing shows before the app has a system menu, and the system UI has
    // been told nothing.
    assert!(!menus.menu_button_shows() && !menus.system_ui_shows());
    menus.harness.tap(MENU_BUTTON);
    assert!(menus.system_ui.received().is_empty());

    let received = menus.open_menu();
    assert_eq!(methods(&received), ["systemUi.menuOpened"]);
    let params = &received[0]["params"];
    // The name and the color are the registry's, not the app's.
    assert_eq!(
        params["app"],
        json!({"name": "Terminal", "color": "#3b4252"})
    );
    assert_eq!(params["items"][1]["items"][0]["checked"], true);
    assert_eq!(params["items"][0]["items"][1]["enabled"], false);
    assert_eq!(
        params["anchor"],
        json!({"x": 736.0, "y": -48.0, "width": 64.0, "height": 48.0})
    );
    // The system UI's slot is above the open app, and below the bar,
    // which it never covers: its anchor is in the slot's coordinates.
    assert!(menus.system_ui_shows());
    let screen = menus.harness.service.screen.as_ref().unwrap();
    let hit = menus
        .harness
        .display
        .hit(IN_THE_APP.0, IN_THE_APP.1)
        .unwrap();
    assert!(menus.harness.ui.is_within(hit, screen.system_ui.layer()));
    let hit = menus.harness.display.hit(40.0, 20.0).unwrap();
    assert!(menus.harness.ui.is_within(hit, screen.bar.home()));
    // Opened again, nothing more is sent; the button closes it.
    menus.harness.service.open_menu(&mut menus.harness.ui);
    assert!(menus.system_ui.received().is_empty());
    menus.harness.tap(MENU_BUTTON);
    assert_eq!(
        methods(&menus.system_ui.received()),
        ["systemUi.menuClosed"]
    );
    assert!(!menus.system_ui_shows());
}

#[test]
fn home_stays_reachable_while_the_menu_is_open() {
    let mut menus = Menus::new();
    menus.open_menu();
    menus.harness.tap((40.0, 20.0));
    assert_eq!(
        methods(&menus.system_ui.received()),
        ["systemUi.menuClosed"]
    );
    assert!(!menus.system_ui_shows());
    assert!(menus.harness.service.open.as_ref().unwrap().menu.is_none());
}

#[test]
fn a_picked_item_is_checked_by_the_service_and_told_to_the_app_alone() {
    let mut menus = Menus::new();
    menus.open_menu();
    // Not an item, one that cannot be picked, a heading: refused, and
    // the app hears nothing.
    for id in ["theme.solarized", "font.default", "Theme"] {
        assert_eq!(
            error(&menus.system_ui_asks("systemUi.pick", json!({"id": id}))),
            -32001
        );
    }
    assert_eq!(
        error(&menus.system_ui_asks("systemUi.pick", json!({"id": 3}))),
        -32602
    );
    assert!(menus.app.received().is_empty());
    assert!(menus.system_ui_shows());

    let received = menus.system_ui_asks("systemUi.pick", json!({"id": "theme.dracula"}));
    assert_eq!(methods(&received), ["response", "systemUi.menuClosed"]);
    assert_eq!(
        menus.app.received(),
        [json!({"jsonrpc": "2.0", "method": "menu.picked", "params": {"id": "theme.dracula"}})]
    );
    assert!(!menus.system_ui_shows());
    // With the system menu closed, nothing can be picked.
    let received = menus.system_ui_asks("systemUi.pick", json!({"id": "font.larger"}));
    assert_eq!(error(&received), -32000);
    assert!(menus.app.received().is_empty());
    // The system menu stays the app's: its button still shows.
    assert!(menus.menu_button_shows());
}

#[test]
fn the_system_ui_may_close_the_menu_and_a_late_request_does_not_close_the_next() {
    let mut menus = Menus::new();
    menus.open_menu();
    let received = menus.system_ui_asks("systemUi.dismiss", json!({}));
    assert_eq!(methods(&received), ["response", "systemUi.menuClosed"]);
    assert!(!menus.system_ui_shows() && menus.app.received().is_empty());
    // A dismissal sent while no system menu is open is answered before the
    // next opens, and leaves it open.
    menus.system_ui.ask("systemUi.dismiss", json!({}));
    menus.harness.tap(MENU_BUTTON);
    assert_eq!(
        methods(&menus.system_ui.received()),
        ["response", "systemUi.menuOpened"]
    );
    menus.harness.tick();
    assert!(menus.system_ui_shows());
}

#[test]
fn a_menu_that_changes_while_it_is_open_is_sent_again_once_for_a_pass() {
    let mut menus = Menus::new();
    menus.open_menu();
    for checked in ["theme.dracula", "theme.ghostty", "theme.dracula"] {
        let mut menu = terminal_menu();
        menu["items"][1]["items"][0]["checked"] = json!(checked == "theme.ghostty");
        menu["items"][1]["items"][1]["checked"] = json!(checked == "theme.dracula");
        menus.app.ask("menu.set", menu);
    }
    menus.harness.tick();
    let received = menus.system_ui.received();
    assert_eq!(methods(&received), ["systemUi.menuChanged"]);
    assert_eq!(
        received[0]["params"]["items"][1]["items"][1]["checked"],
        true
    );
    // The viewport changes: the button moved, which the system UI is told.
    menus.harness.ui.set_viewport(1000.0, 600.0);
    menus
        .harness
        .service
        .viewport_changed(&mut menus.harness.ui);
    let received = menus.system_ui.received();
    assert_eq!(methods(&received), ["systemUi.menuChanged"]);
    assert_eq!(received[0]["params"]["anchor"]["x"], 936.0);
    // Nothing changed since: nothing more is sent.
    menus.harness.tick();
    assert!(menus.system_ui.received().is_empty());
}

#[test]
fn an_empty_menu_is_no_menu_and_closes_the_one_that_is_open() {
    let mut menus = Menus::new();
    menus.open_menu();
    menus.app_asks("menu.set", json!({"items": []}));
    assert_eq!(
        methods(&menus.system_ui.received()),
        ["systemUi.menuClosed"]
    );
    assert!(!menus.system_ui_shows() && !menus.menu_button_shows());
}

#[test]
fn a_menu_that_is_not_one_is_refused_and_the_menu_before_it_stays() {
    let mut menus = Menus::new();
    menus.app_asks("menu.set", terminal_menu());
    let too_many: Vec<Value> = (0..65)
        .map(|n| json!({"id": format!("i{n}"), "label": "x"}))
        .collect();
    for params in [
        json!({"items": too_many}),
        json!({"items": [{"id": "x", "label": "a\u{202e}b"}]}),
        json!({"items": [{"id": "x"}]}),
        json!({}),
    ] {
        assert_eq!(error(&menus.app_asks("menu.set", params)), -32602);
    }
    assert!(menus.menu_button_shows());
    menus.harness.tap(MENU_BUTTON);
    let received = menus.system_ui.received();
    assert_eq!(received[0]["params"]["items"][0]["label"], "Font Size");
}

#[test]
fn only_an_app_with_the_permission_has_a_menu_and_the_system_ui_alone_draws_it() {
    let start = StandIns::default();
    start.channel_for_all.store(true, Ordering::Relaxed);
    let mut harness = Harness::with(start, &crate::registry::LAUNCHER_APP);
    let mut system_ui = harness.start.channel_of("system-ui");
    // The launcher app has no permission for either area.
    for method in ["menu.set", "systemUi.pick", "systemUi.dismiss"] {
        assert_eq!(error(&harness.ask(method, terminal_menu())), -32601);
    }
    // Nor has the calculator, given a channel all the same.
    harness.open("calculator");
    let mut calculator = harness.start.channel_of("calculator");
    calculator.ask("menu.set", terminal_menu());
    calculator.ask("systemUi.pick", json!({"id": "font.larger"}));
    harness.tick();
    let received = calculator.received();
    assert_eq!(received.len(), 2);
    assert!(received.iter().all(|one| one["error"]["code"] == -32601));
    // And the system UI may not set a system menu.
    system_ui.ask("menu.set", terminal_menu());
    harness.tick();
    assert_eq!(error(&system_ui.received()), -32601);
    let button = harness.service.screen.as_ref().unwrap().bar.menu();
    assert_ne!(
        harness.display.hit(MENU_BUTTON.0, MENU_BUTTON.1),
        Some(button)
    );
}

#[test]
fn an_app_that_closes_takes_its_menu_with_it() {
    let mut menus = Menus::new();
    menus.open_menu();
    menus.harness.app("ghostty").end();
    menus.harness.tick();
    assert_eq!(
        methods(&menus.system_ui.received()),
        ["systemUi.menuClosed"]
    );
    assert!(!menus.system_ui_shows());
    menus.harness.end_closing();
    // The app opens again with no system menu, until it sets one.
    menus.harness.open("ghostty");
    assert!(!menus.menu_button_shows());
    menus.app = menus.harness.start.channel_of("ghostty");
    menus.app_asks("menu.set", terminal_menu());
    assert!(menus.menu_button_shows());
    // Home closes it, and its system menu goes at once.
    menus.harness.tap((40.0, 20.0));
    assert!(menus.harness.service.open.as_ref().unwrap().menu.is_none());
    menus.harness.service.open_menu(&mut menus.harness.ui);
    assert!(menus.system_ui.received().is_empty());
}

#[test]
fn a_system_ui_started_again_was_told_nothing_and_shows_nothing() {
    let mut menus = Menus::new();
    menus.open_menu();
    menus.harness.app("system-ui").end();
    menus.harness.tick();
    assert_eq!(menus.harness.start.of("system-ui").len(), 2);
    assert!(!menus.system_ui_shows());
    // The new one is told when the system menu opens again.
    menus.system_ui = menus.harness.start.channel_of("system-ui");
    menus.harness.tap(MENU_BUTTON);
    assert_eq!(
        methods(&menus.system_ui.received()),
        ["systemUi.menuOpened"]
    );
}

impl Menus {
    fn key(&mut self, layer: LayerId, key: &str) {
        let event = KeyEvent {
            phase: KeyPhase::Down,
            layer,
            code: String::new(),
            key: key.to_owned(),
            shift: false,
            control: false,
            alt: false,
            meta: false,
            repeat: false,
            text: String::new(),
        };
        self.harness.service.key(&mut self.harness.ui, &event);
        self.harness.display.apply(&mut self.harness.ui);
    }

    fn focus(&self) -> Option<LayerId> {
        self.harness
            .display
            .scene
            .keyboard_focus()
            .and_then(LayerId::from_wire)
    }
}

#[test]
fn while_the_menu_is_open_the_system_ui_has_the_pointer_and_the_keys() {
    let start = StandIns::default();
    start.asking_focus.store(true, Ordering::Relaxed);
    let mut menus = Menus::with(start);
    let terminal = menus.harness.app("ghostty");
    let system_ui = menus.harness.app("system-ui");
    let app_layer = menus.focus().expect("the Terminal asked");
    menus.open_menu();
    let menu_layer = menus.focus().expect("the system UI asked");
    assert_ne!(menu_layer, app_layer);
    // A key goes to the system UI, and one that names the Terminal's
    // layer goes nowhere.
    menus.key(menu_layer, "ArrowDown");
    menus.key(app_layer, "a");
    assert_eq!(system_ui.log().last().unwrap(), "Down ArrowDown");
    assert!(!terminal.log().iter().any(|line| line.starts_with("Down")));
    // A press over the app is the system UI's.
    menus.harness.tap(IN_THE_APP);
    assert!(
        system_ui
            .log()
            .iter()
            .any(|line| line.starts_with("Up 400 252"))
    );
    assert!(!terminal.log().iter().any(|line| line.starts_with("Up")));

    // Closed, the Terminal has them again.
    menus.system_ui_asks("systemUi.dismiss", json!({}));
    assert_eq!(menus.focus(), Some(app_layer));
    menus.key(app_layer, "b");
    assert_eq!(terminal.log().last().unwrap(), "Down b");
    menus.harness.tap(IN_THE_APP);
    assert!(terminal.log().last().unwrap().starts_with("Up"));
}

#[test]
fn while_the_menu_is_open_the_system_ui_has_the_wheel() {
    let mut menus = Menus::new();
    let terminal = menus.harness.app("ghostty");
    let system_ui = menus.harness.app("system-ui");
    let app_layer = menus.harness.display.hit(IN_THE_APP.0, IN_THE_APP.1);
    menus.open_menu();
    let menu_layer = menus.harness.display.hit(IN_THE_APP.0, IN_THE_APP.1);
    assert_ne!(menu_layer, app_layer);
    menus.harness.wheel(menu_layer.unwrap(), IN_THE_APP, 2.0);
    // One that names the Terminal's layer goes nowhere.
    menus.harness.wheel(app_layer.unwrap(), IN_THE_APP, 3.0);
    assert_eq!(
        system_ui.log().last().unwrap(),
        "wheel 400 252 by 2 on itself"
    );
    assert!(!terminal.log().iter().any(|line| line.starts_with("wheel")));

    menus.system_ui_asks("systemUi.dismiss", json!({}));
    menus.harness.wheel(app_layer.unwrap(), IN_THE_APP, 3.0);
    assert_eq!(
        terminal.log().last().unwrap(),
        "wheel 400 252 by 3 on itself"
    );
}

/// The Terminal's system menu with its shortcuts for the font size.
fn menu_with_shortcuts() -> Value {
    json!({"items": [
        {"label": "Font Size", "items": [
            {"id": "font.larger", "label": "Larger", "shortcuts": ["=", "+"]},
            {"id": "font.smaller", "label": "Smaller", "shortcuts": ["-"]},
            {"id": "font.default", "label": "Default", "enabled": false, "shortcuts": ["0"]},
        ]},
    ]})
}

/// The modifiers held with a key.
#[derive(Clone, Copy, Default)]
struct Held {
    control: bool,
    meta: bool,
    alt: bool,
}

const CONTROL: Held = Held {
    control: true,
    meta: false,
    alt: false,
};
const META: Held = Held {
    control: false,
    meta: true,
    alt: false,
};

impl Menus {
    /// A service with the Terminal open, its system menu set, and the focus on
    /// the layer it asked for, which is returned.
    fn with_shortcuts() -> (Menus, LayerId) {
        let start = StandIns::default();
        start.asking_focus.store(true, Ordering::Relaxed);
        let mut menus = Menus::with(start);
        menus.app_asks("menu.set", menu_with_shortcuts());
        let layer = menus.focus().expect("the Terminal asked");
        (menus, layer)
    }

    /// The display says that its platform makes shortcuts with `modifier`.
    fn shortcuts_with(&mut self, modifier: ShortcutModifier) {
        let capabilities = Capabilities {
            features: Vec::new(),
            screen_pixels_per_logical_pixel: 2.0,
            screen_pixels_per_inch: None,
            fonts: Vec::new(),
            shortcut_modifier: modifier,
            time_zone: None,
            locale: None,
            first_day_of_week: None,
            hour_cycle: None,
            tap_slop: None,
            touch_tap_slop: None,
        };
        self.harness.ui.set_capabilities(capabilities);
        self.harness
            .service
            .capabilities_changed(&mut self.harness.ui);
        self.harness.display.apply(&mut self.harness.ui);
    }

    /// `key` goes down and up on `layer` with `held`, and the items
    /// that the Terminal was told were picked are returned.
    fn press(&mut self, layer: LayerId, key: &str, held: Held) -> Vec<String> {
        for phase in [KeyPhase::Down, KeyPhase::Up] {
            let event = KeyEvent {
                phase,
                layer,
                code: String::new(),
                key: key.to_owned(),
                shift: false,
                control: held.control,
                alt: held.alt,
                meta: held.meta,
                repeat: false,
                text: String::new(),
            };
            self.harness.service.key(&mut self.harness.ui, &event);
            self.harness.display.apply(&mut self.harness.ui);
        }
        self.harness.tick();
        self.app
            .received()
            .iter()
            .filter(|message| message["method"] == "menu.picked")
            .map(|message| message["params"]["id"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[test]
fn a_shortcut_with_control_picks_its_item_and_does_not_reach_the_app() {
    let (mut menus, layer) = Menus::with_shortcuts();
    let terminal = menus.harness.app("ghostty");
    // A display that does not say has Control, as one on Linux says.
    assert_eq!(menus.press(layer, "=", CONTROL), ["font.larger"]);
    assert_eq!(menus.press(layer, "+", CONTROL), ["font.larger"]);
    assert_eq!(menus.press(layer, "-", CONTROL), ["font.smaller"]);
    // An item that cannot be picked is not, but takes its key still.
    assert!(menus.press(layer, "0", CONTROL).is_empty());
    assert!(terminal.log().iter().all(|line| !line.starts_with("Down")));
    assert!(terminal.log().iter().all(|line| !line.starts_with("Up")));
    // With Meta, with Alt too, or a key that is no shortcut, the key is
    // the app's.
    assert!(menus.press(layer, "=", META).is_empty());
    assert_eq!(terminal.log().last().unwrap(), "Up =");
    let control_alt = Held {
        alt: true,
        ..CONTROL
    };
    assert!(menus.press(layer, "-", control_alt).is_empty());
    assert_eq!(terminal.log().last().unwrap(), "Up -");
    assert!(menus.press(layer, "c", CONTROL).is_empty());
    assert_eq!(terminal.log().last().unwrap(), "Up c");
}

#[test]
fn on_a_mac_a_shortcut_is_made_with_command_and_control_is_the_apps() {
    let (mut menus, layer) = Menus::with_shortcuts();
    let terminal = menus.harness.app("ghostty");
    menus.shortcuts_with(ShortcutModifier::Meta);
    assert_eq!(menus.press(layer, "=", META), ["font.larger"]);
    assert!(terminal.log().iter().all(|line| !line.starts_with("Down")));
    // Ctrl+- is the shell's ^_ on a Mac.
    assert!(menus.press(layer, "-", CONTROL).is_empty());
    assert_eq!(terminal.log().last().unwrap(), "Up -");
    // Command with Control is neither.
    let both = Held {
        control: true,
        ..META
    };
    assert!(menus.press(layer, "=", both).is_empty());
    assert_eq!(terminal.log().last().unwrap(), "Up =");
}

#[test]
fn while_the_menu_is_open_a_shortcut_is_the_system_uis_key() {
    let (mut menus, layer) = Menus::with_shortcuts();
    let system_ui = menus.harness.app("system-ui");
    menus.harness.tap(MENU_BUTTON);
    let menu_layer = menus.focus().expect("the system UI asked");
    assert!(menus.press(menu_layer, "=", CONTROL).is_empty());
    assert_eq!(system_ui.log().last().unwrap(), "Up =");
    // One that names the Terminal's layer picks nothing either.
    assert!(menus.press(layer, "=", CONTROL).is_empty());
}

#[test]
fn the_system_ui_is_told_the_modifier_and_told_again_when_it_changes() {
    let (mut menus, _) = Menus::with_shortcuts();
    menus.shortcuts_with(ShortcutModifier::Meta);
    menus.harness.tap(MENU_BUTTON);
    let opened = menus.system_ui.received();
    assert_eq!(methods(&opened), ["systemUi.menuOpened"]);
    assert_eq!(opened[0]["params"]["shortcutModifier"], "meta");
    let larger = &opened[0]["params"]["items"][0]["items"][0];
    assert_eq!(larger["shortcuts"], json!(["=", "+"]));
    menus.shortcuts_with(ShortcutModifier::Control);
    menus.harness.tick();
    let changed = menus.system_ui.received();
    assert_eq!(methods(&changed), ["systemUi.menuChanged"]);
    assert_eq!(changed[0]["params"]["shortcutModifier"], "control");
}
