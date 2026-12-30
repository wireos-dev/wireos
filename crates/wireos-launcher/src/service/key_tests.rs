//! Tests of where keys and the keyboard focus go: to the app in front,
//! and to no other.

use std::sync::atomic::Ordering;

use viewwire_protocol::v1::{Operation, SetKeyboardFocus, Transaction, operation::Kind};
use viewwire_sdk::{KeyEvent, KeyPhase, LayerId, SceneGraphApp};

use super::testing::StandIns;
use super::tests::Harness;
use crate::registry::LAUNCHER_APP;

/// On the Home button.
const HOME_BUTTON: (f32, f32) = (40.0, 20.0);

/// A service whose apps ask for the keyboard focus when they start, or
/// do not.
fn harness(asking: bool) -> Harness {
    let start = StandIns::default();
    start.asking_focus.store(asking, Ordering::Relaxed);
    Harness::with(start, &LAUNCHER_APP)
}

impl Harness {
    /// The layer that has the keyboard focus on the display.
    fn focus(&self) -> Option<LayerId> {
        let focused = self.display.scene.keyboard_focus();
        // The service knows what it told the display.
        assert_eq!(focused, self.ui.keyboard_focus().map(LayerId::get));
        focused.and_then(LayerId::from_wire)
    }

    /// Reports the key `key` going down while `layer` has the focus.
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
        self.service.key(&mut self.ui, &event);
        self.display.apply(&mut self.ui);
    }

    /// Whether `layer` is in the open app's slot.
    fn in_slot(&self, layer: LayerId) -> bool {
        let open = self.service.open.as_ref().expect("an app is open");
        self.ui.is_within(layer, open.slot.layer())
    }
}

#[test]
fn an_open_app_that_asks_gets_the_focus_and_the_keys() {
    let mut harness = harness(true);
    harness.open("calculator");
    let focused = harness.focus().expect("the open app asked");
    assert!(harness.in_slot(focused));
    harness.key(focused, "a");
    assert_eq!(harness.app("calculator").log()[1..], ["Down a"]);
    // The app gives the focus up, and the display is told.
    harness.key(focused, "unfocus");
    assert_eq!(harness.focus(), None);
}

#[test]
fn an_apps_request_for_the_focus_reaches_the_display_without_a_change() {
    let mut harness = harness(true);
    harness.open("calculator");
    let focused = harness.focus().expect("the open app asked");
    // The display takes the focus to a press, as a web display does from
    // a text field, and the app asks for it back before the service hears
    // of it: the service believes the layer focused still.
    let blur = Transaction {
        operations: vec![Operation {
            kind: Some(Kind::SetKeyboardFocus(SetKeyboardFocus { layer_id: 0 })),
        }],
    };
    harness.display.scene.apply(&blur, 0.0).expect("applied");
    harness.key(focused, "focus");
    assert_eq!(harness.display.scene.keyboard_focus(), Some(focused.get()));
}

#[test]
fn an_app_that_does_not_ask_gets_no_focus() {
    let mut harness = harness(false);
    assert_eq!(harness.focus(), None);
    harness.open("calculator");
    assert_eq!(harness.focus(), None);
}

#[test]
fn the_home_app_has_the_focus_only_while_no_app_is_open() {
    let mut harness = harness(true);
    let home = harness.app("launcher");
    let home_layer = harness.focus().expect("the home app asked");
    let screen = harness.service.screen();
    assert!(harness.ui.is_within(home_layer, screen.home.layer()));
    harness.key(home_layer, "a");
    assert_eq!(home.log()[1..], ["Down a"]);

    harness.open("calculator");
    let focused = harness.focus().expect("the open app asked");
    assert!(focused != home_layer && harness.in_slot(focused));
    // A key that names the home app's layer, as one that was on its way
    // when the focus moved does, is dropped: the home app is not in
    // front, and the layer is not the open app's.
    harness.key(home_layer, "b");
    assert_eq!(home.log().len(), 2);
    assert_eq!(harness.app("calculator").log().len(), 1);

    // The app is closed and removed: the home app has the focus again.
    harness.tap(HOME_BUTTON);
    harness.end_closing();
    assert_eq!(harness.focus(), Some(home_layer));
    harness.key(home_layer, "c");
    assert_eq!(home.log()[2..], ["Down c"]);
}

#[test]
fn a_closing_app_loses_the_focus_and_gets_no_key() {
    let mut harness = harness(true);
    harness.open("calculator");
    let app = harness.app("calculator");
    let focused = harness.focus().expect("the open app asked");
    harness.tap(HOME_BUTTON);
    // At once, not when its animation ends; and the home app, still
    // covered by it, does not have the focus yet.
    assert_eq!(harness.focus(), None);
    harness.key(focused, "a");
    assert_eq!(app.log().len(), 1);
    assert_eq!(harness.app("launcher").log().len(), 1);

    // An app that ends by itself closes the same way.
    harness.end_closing();
    harness.open("calculator");
    let focused = harness.focus().expect("the open app asked");
    harness.app("calculator").end();
    harness.tick();
    assert_eq!(harness.focus(), None);
    harness.key(focused, "b");
    assert_eq!(harness.app("calculator").log().len(), 1);
}

#[test]
fn a_key_that_names_a_layer_of_the_service_is_dropped() {
    let mut harness = harness(true);
    harness.open("calculator");
    let bar = harness.service.screen().bar.layer();
    harness.key(bar, "a");
    assert_eq!(harness.app("calculator").log().len(), 1);
    assert_eq!(harness.app("launcher").log().len(), 1);
}
