//! Tests of where wheels and the buttons other than the primary go:
//! wheels to the app in front, over a layer of its own, and other
//! buttons where a press goes, which the bar ignores.

use viewwire_sdk::{DeltaMode, LayerId, PointerEvent, PointerPhase, SceneGraphApp, WheelEvent};

use super::tests::Harness;

/// On the Home button.
const HOME_BUTTON: (f32, f32) = (40.0, 20.0);
/// Somewhere in the open app's slot, away from the bar.
const IN_THE_APP: (f32, f32) = (400.0, 300.0);

impl Harness {
    /// Turns the wheel by `lines` over `layer`, at `at`.
    pub(super) fn wheel(&mut self, layer: LayerId, (x, y): (f32, f32), lines: f32) {
        let event = WheelEvent {
            layer,
            x,
            y,
            delta_x: 0.0,
            delta_y: lines,
            delta_mode: DeltaMode::Line,
            shift: false,
            control: false,
            alt: false,
            meta: false,
        };
        self.service.wheel(&mut self.ui, &event);
        self.display.apply(&mut self.ui);
    }

    /// Presses or releases `button` at `at`, with `buttons` held after.
    fn button(&mut self, phase: PointerPhase, button: u32, buttons: u32, (x, y): (f32, f32)) {
        let event = PointerEvent {
            button,
            buttons,
            ..PointerEvent::new(phase, 1, x, y, self.display.hit(x, y))
        };
        self.service.pointer(&mut self.ui, &event);
        self.display.apply(&mut self.ui);
    }

    /// The layer the display finds at `at`.
    fn layer_at(&self, (x, y): (f32, f32)) -> LayerId {
        self.display.hit(x, y).expect("a layer")
    }
}

#[test]
fn a_wheel_over_the_open_app_is_its_own_in_its_coordinates() {
    let mut harness = Harness::new();
    let home = harness.app("launcher");
    let home_layer = harness.layer_at(IN_THE_APP);
    harness.wheel(home_layer, IN_THE_APP, 3.0);
    assert_eq!(home.log()[1..], ["wheel 400 300 by 3 on itself"]);

    harness.open("list");
    let list = harness.app("list");
    let layer = harness.layer_at(IN_THE_APP);
    harness.wheel(layer, IN_THE_APP, -2.0);
    assert_eq!(list.log()[1..], ["wheel 400 252 by -2 on itself"]);
    // One that names the covered home app's layer, or the bar, is
    // nobody's.
    harness.wheel(home_layer, IN_THE_APP, 1.0);
    let bar = harness.layer_at(HOME_BUTTON);
    harness.wheel(bar, HOME_BUTTON, 1.0);
    assert_eq!(home.log().len(), 2);
    assert_eq!(list.log().len(), 2);
}

#[test]
fn a_closing_app_gets_no_wheel() {
    let mut harness = Harness::new();
    harness.open("list");
    let list = harness.app("list");
    let layer = harness.layer_at(IN_THE_APP);
    harness.tap(HOME_BUTTON);
    harness.wheel(layer, IN_THE_APP, 1.0);
    assert_eq!(list.log().len(), 1);
}

#[test]
fn other_buttons_go_to_the_app_they_press_and_the_bar_ignores_them() {
    use PointerPhase::{ButtonDown, ButtonUp, Move};
    let mut harness = Harness::new();
    harness.open("list");
    let list = harness.app("list");
    // The secondary button, dragged off the app onto the bar, is still
    // the app's.
    harness.button(ButtonDown, 2, 4, IN_THE_APP);
    harness.button(Move, 0, 4, HOME_BUTTON);
    harness.button(ButtonUp, 2, 0, HOME_BUTTON);
    assert_eq!(
        list.log()[1..],
        [
            "ButtonDown 400 252 on itself",
            "Move 40 -28 on another",
            "ButtonUp 40 -28 on another"
        ]
    );
    // On the Home button it presses nothing.
    harness.button(ButtonDown, 2, 4, HOME_BUTTON);
    harness.button(ButtonUp, 2, 0, HOME_BUTTON);
    assert!(harness.events().is_empty(), "Home was not tapped");
    assert!(harness.service.open.is_some());
}
