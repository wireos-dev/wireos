//! The notice a public demo shows as it starts.

use viewwire_sdk::{KeyEvent, KeyPhase, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy};

use super::notice::{DEMO_LINES, wrap};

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

#[test]
fn the_demo_notice_is_laid_out_as_it_was() {
    // Pinned as they were before the notice took other texts: in an 800
    // by 600 viewport, the 168-pixel panel is at y 216, the title's line
    // at 236, the first line at 268, and OK at 328, each 24 or 40 high.
    let (_, _, display, _) = started(true);
    let centers = [
        (super::notice::DEMO_TITLE, 248.0),
        (DEMO_LINES[0], 280.0),
        (DEMO_LINES[1], 304.0),
        ("OK", 348.0),
    ];
    for (text, y) in centers {
        assert_eq!(display.find_text(text), [(400.0, y)], "{text}");
    }
}

/// Why the Terminal cannot open, as the service says it.
const WHY: &str = "Terminal's image is not built: run scripts/make-ports.sh linux-ports/ghostty.";

#[test]
fn an_app_that_cannot_open_is_said_so_by_the_service_over_the_system_ui() {
    let mut harness = super::tests::Harness::new();
    harness
        .start
        .unavailable
        .lock()
        .unwrap()
        .push(("ghostty", WHY.to_owned()));
    // The system UI's slot shows, as it does with the home screen's
    // prompt field in it.
    let screen = harness.service.screen.as_mut().unwrap();
    screen.system_ui.show(&mut harness.ui, true);
    let system_ui = screen.system_ui.layer();
    harness.display.apply(&mut harness.ui);
    let (x, y) = (400.0, 300.0);
    let under = harness.display.hit(x, y).unwrap();
    assert!(
        harness.ui.is_within(under, system_ui),
        "the system UI is on top"
    );

    // The home app is still refused, with why, and can list again.
    let received = harness.open("ghostty");
    assert_eq!(received[0]["error"]["message"], format!("apps.open: {WHY}"));
    assert!(harness.start.of("ghostty").is_empty());
    assert_eq!(harness.display.find_text("Terminal cannot open").len(), 1);
    let lines = wrap(WHY, 360.0 - 2.0 * 16.0, 17.0);
    assert!(lines.len() > 1, "{lines:?}");
    assert_eq!(lines.join(" "), WHY);
    for line in &lines {
        assert_eq!(harness.display.find_text(line).len(), 1, "{line}");
    }
    // It is above the system UI's slot, which draws the prompt field.
    let notice = harness.service.notice.as_ref().unwrap().layer();
    let over = harness.display.hit(x, y).unwrap();
    assert!(harness.ui.is_within(over, notice));
    assert!(!harness.ui.is_within(over, system_ui));

    let at = ok(&harness.service, &harness.display);
    harness.tap(at);
    assert!(harness.service.notice.is_none());
    assert!(harness.display.find_text("Terminal cannot open").is_empty());
    let under = harness.display.hit(x, y).unwrap();
    assert!(harness.ui.is_within(under, system_ui));
}

#[test]
fn an_open_refused_for_another_reason_shows_nothing() {
    let mut harness = super::tests::Harness::new();
    harness.open("calculator");
    let received = harness.open("notes");
    assert!(received[0]["error"]["message"].is_string());
    assert!(harness.service.notice.is_none());
}

#[test]
fn the_notice_is_wrapped_again_for_a_narrower_viewport() {
    let mut harness = super::tests::Harness::new();
    harness
        .start
        .unavailable
        .lock()
        .unwrap()
        .push(("ghostty", WHY.to_owned()));
    harness.open("ghostty");
    harness.ui.set_viewport(240.0, 480.0);
    harness.service.viewport_changed(&mut harness.ui);
    harness.display.apply(&mut harness.ui);
    let lines = wrap(WHY, 240.0 - 4.0 * 16.0, 17.0);
    assert!(lines.len() > wrap(WHY, 328.0, 17.0).len());
    for line in &lines {
        let found = harness.display.find_text(line);
        assert_eq!(found.len(), 1, "{line}");
        assert!(found[0].0 > 0.0 && found[0].0 < 240.0);
    }
    assert!(ok(&harness.service, &harness.display).1 < 480.0);
}

#[test]
fn lines_are_broken_between_words_and_a_long_word_is_kept_whole() {
    // At 10 pixels a character is estimated 5.5 wide: 6 fit in 33.
    assert_eq!(wrap("ab cd ef", 33.0, 10.0), ["ab cd", "ef"]);
    assert_eq!(wrap("abcdefghij k", 33.0, 10.0), ["abcdefghij", "k"]);
    assert!(wrap("  ", 33.0, 10.0).is_empty());
}
