//! Tests of what the service passes on of the display's capabilities and
//! text sizes: the capabilities to every app, and a text's size to the
//! app whose layer it is, and to no other.

use viewwire_sdk::{Capabilities, LayerId, SceneGraphApp, TextSizeEvent, feature};

use super::tests::Harness;

/// On the Home button.
const HOME_BUTTON: (f32, f32) = (40.0, 20.0);
/// Below the bar, in the open app's slot, or on the home app without one.
const MIDDLE: (f32, f32) = (400.0, 300.0);

fn capabilities(features: &[&str]) -> Capabilities {
    Capabilities {
        features: features.iter().map(|&name| name.to_owned()).collect(),
        screen_pixels_per_logical_pixel: 2.0,
        screen_pixels_per_inch: None,
        fonts: Vec::new(),
        shortcut_modifier: Default::default(),
        time_zone: None,
        locale: None,
        first_day_of_week: None,
        hour_cycle: None,
        tap_slop: None,
        touch_tap_slop: None,
    }
}

impl Harness {
    /// The display tells the service it has `features`.
    fn told(&mut self, features: &[&str]) {
        self.ui.set_capabilities(capabilities(features));
        self.service.capabilities_changed(&mut self.ui);
        self.display.apply(&mut self.ui);
    }

    /// The display reports a text of `layer` `width` wide.
    fn text_size(&mut self, layer: LayerId, width: f32) {
        let event = TextSizeEvent {
            layer,
            width,
            height: 18.0,
            baseline: 14.0,
        };
        self.service.text_size(&mut self.ui, &event);
        self.display.apply(&mut self.ui);
    }

    /// The layer the display finds at `MIDDLE`.
    fn middle(&self) -> LayerId {
        let (x, y) = MIDDLE;
        self.display.hit(x, y).expect("an app is there")
    }
}

#[test]
fn every_running_app_hears_the_capabilities_and_one_started_later_sees_them() {
    let mut harness = Harness::new();
    let home = harness.app("launcher");
    harness.told(&[feature::KEYS]);
    assert_eq!(home.log()[1..], ["capabilities keys"]);

    // An app opened afterwards starts with them, and hears a change, as
    // the home app under it does.
    harness.open("calculator");
    let app = harness.app("calculator");
    assert_eq!(app.log()[1..], ["capabilities keys"]);
    harness.told(&[feature::KEYS, feature::TEXT_SIZE_REPORTS]);
    let both = "capabilities keys text-size-reports";
    assert_eq!(app.log()[2..], [both]);
    assert_eq!(home.log()[2..], [both]);
}

#[test]
fn a_text_size_goes_to_the_app_whose_layer_it_is() {
    let mut harness = Harness::new();
    let home = harness.app("launcher");
    let home_layer = harness.middle();
    harness.text_size(home_layer, 120.0);
    assert_eq!(home.log()[1..], ["text size 120 on itself"]);

    harness.open("calculator");
    let app = harness.app("calculator");
    let app_layer = harness.middle();
    assert_ne!(app_layer, home_layer);
    harness.text_size(app_layer, 80.0);
    // The home app's layer is still the home app's, under the open app.
    harness.text_size(home_layer, 60.0);
    assert_eq!(app.log()[1..], ["text size 80 on itself"]);
    assert_eq!(home.log()[2..], ["text size 60 on itself"]);
}

#[test]
fn a_text_size_of_a_layer_of_the_service_or_a_removed_app_is_dropped() {
    let mut harness = Harness::new();
    harness.open("calculator");
    let app = harness.app("calculator");
    let app_layer = harness.middle();
    let bar = harness.service.screen().bar.layer();
    harness.text_size(bar, 50.0);
    assert_eq!(app.log().len(), 1);
    assert_eq!(harness.app("launcher").log().len(), 1);

    // Once closed and removed, its layers are nobody's.
    harness.tap(HOME_BUTTON);
    harness.end_closing();
    harness.text_size(app_layer, 50.0);
    assert_eq!(app.log().len(), 1);
    assert_eq!(harness.app("launcher").log().len(), 1);
}
