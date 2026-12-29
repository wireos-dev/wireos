//! The notice a public demo shows as it starts.

use viewwire_sdk::{KeyEvent, KeyPhase, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy};

use super::notice::DEMO_LINES;

const DEMO_TEXT: &str = DEMO_LINES[0];
use super::testing::{Display, StandIns};
use super::*;
use crate::registry::LAUNCHER_APP;

fn started(demo: bool) -> (Service, SceneProxy, Display, StandIns) {
    let start = StandIns::default();
    let mut service = Service::of(start.clone(), APPS, &LAUNCHER_APP).demo(demo);
    let mut ui = SceneProxy::new();
    service.start(&mut ui);
    let mut display = Display::new();
    display.apply(&mut ui);
    (service, ui, display, start)
}

fn tap(service: &mut Service, ui: &mut SceneProxy, display: &mut Display, (x, y): (f32, f32)) {
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        let event = PointerEvent::new(phase, 1, x, y, display.hit(x, y));
        service.pointer(ui, &event);
        display.apply(ui);
    }
}

fn key(service: &mut Service, ui: &mut SceneProxy, name: &str) {
    let event = KeyEvent {
        phase: KeyPhase::Down,
        layer: LayerId::from_wire(1).unwrap(),
        code: name.into(),
        key: name.into(),
        shift: false,
        control: false,
        alt: false,
        meta: false,
        repeat: false,
        text: String::new(),
    };
    service.key(ui, &event);
}

/// Where the notice's OK button is on the screen.
fn ok(service: &Service, display: &Display) -> (f32, f32) {
    let found = display.find_text("OK");
    assert_eq!(found.len(), 1, "one OK");
    let button = service.notice.as_ref().unwrap().button();
    assert_eq!(display.hit(found[0].0, found[0].1), Some(button));
    found[0]
}

#[test]
fn a_demo_shows_that_nothing_is_kept_over_everything_until_ok() {
    let (mut service, mut ui, mut display, start) = started(true);
    assert_eq!(display.find_text(DEMO_TEXT).len(), 1);
    // A press anywhere else is the notice's: the launcher app hears none.
    let launcher = start.of("launcher").pop().unwrap();
    let before = launcher.log().len();
    tap(&mut service, &mut ui, &mut display, (40.0, 40.0));
    key(&mut service, &mut ui, "a");
    assert_eq!(
        launcher.log().len(),
        before,
        "nothing reached the launcher app"
    );
    assert_eq!(display.find_text(DEMO_TEXT).len(), 1);

    let at = ok(&service, &display);
    tap(&mut service, &mut ui, &mut display, at);
    assert!(display.find_text(DEMO_TEXT).is_empty());
    assert!(service.notice.is_none());
    // Presses reach the launcher app again.
    tap(&mut service, &mut ui, &mut display, (40.0, 40.0));
    assert!(launcher.log().len() > before);
}

#[test]
fn a_press_that_leaves_ok_before_it_ends_does_not_dismiss_it() {
    let (mut service, mut ui, mut display, _) = started(true);
    let at = ok(&service, &display);
    let down = PointerEvent::new(PointerPhase::Down, 1, at.0, at.1, display.hit(at.0, at.1));
    service.pointer(&mut ui, &down);
    let up = PointerEvent::new(PointerPhase::Up, 1, 5.0, 5.0, display.hit(5.0, 5.0));
    service.pointer(&mut ui, &up);
    display.apply(&mut ui);
    assert_eq!(display.find_text(DEMO_TEXT).len(), 1);
}

#[test]
fn escape_or_return_dismisses_it() {
    for name in ["Escape", "Enter"] {
        let (mut service, mut ui, mut display, _) = started(true);
        key(&mut service, &mut ui, name);
        display.apply(&mut ui);
        assert!(display.find_text(DEMO_TEXT).is_empty(), "{name}");
    }
}

#[test]
fn it_follows_the_viewport_and_is_not_shown_without_a_demo() {
    let (mut service, mut ui, mut display, _) = started(true);
    ui.set_viewport(320.0, 480.0);
    service.viewport_changed(&mut ui);
    display.apply(&mut ui);
    let at = ok(&service, &display);
    assert!(at.0 > 0.0 && at.0 < 320.0 && at.1 < 480.0);

    let (_, _, display, _) = started(false);
    assert!(display.find_text(DEMO_TEXT).is_empty());
}
