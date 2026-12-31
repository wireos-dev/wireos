//! Apps that keep running when they are closed (design decision 27).

use serde_json::json;

use super::testing::StandIns;
use super::tests::{Harness, shown};
use super::*;
use crate::registry::{Face, Kind, LAUNCHER_APP};

const HOME_BUTTON: (f32, f32) = (40.0, 20.0);
const MENU_BUTTON: (f32, f32) = (780.0, 20.0);

const fn app(program: &'static str, keeps_running: bool) -> RegisteredApp {
    RegisteredApp {
        name: program,
        face: Face::Glyph("K"),
        color: 0x204060,
        program,
        kind: Kind::Program,
        repository: "",
        folder: None,
        permissions: &[Permission::Menu],
        keeps_running,
        hosts: &[],
    }
}

/// An app that is kept, and one that is not.
static REGISTRY: [RegisteredApp; 2] = [app("notes", true), app("terminal", false)];

fn harness() -> Harness {
    let mut harness = Harness::of(StandIns::default(), &REGISTRY, &LAUNCHER_APP);
    harness.events();
    harness
}

/// Closes the open app with Home, and lets it shrink away.
fn close(harness: &mut Harness) {
    harness.tap(HOME_BUTTON);
    harness.display.now += 1000.0;
    harness.end_closing();
    harness.events();
}

#[test]
fn a_kept_app_is_hidden_when_closed_and_the_same_process_opens_again() {
    let mut harness = harness();
    harness.open("notes");
    let notes = harness.app("notes");
    let color = shown(&REGISTRY[0]);
    close(&mut harness);
    assert!(harness.display.fills(color).is_empty(), "hidden");
    assert_eq!(harness.service.kept.len(), 1);

    assert_eq!(
        harness.open("notes")[1..],
        [json!({"jsonrpc": "2.0", "method": "apps.opened", "params": {"id": "notes"}})]
    );
    assert_eq!(harness.start.of("notes").len(), 1, "started once");
    assert!(!harness.display.fills(color).is_empty(), "shown again");
    assert!(harness.service.kept.is_empty());
    // It was not started again: it saw its viewport once, as it
    // started, since the slot's size did not change.
    let viewports = notes
        .log()
        .iter()
        .filter(|line| line.starts_with("viewport"))
        .count();
    assert_eq!(viewports, 1);
}

#[test]
fn an_app_that_is_not_kept_is_started_again() {
    let mut harness = harness();
    harness.open("terminal");
    close(&mut harness);
    assert!(harness.service.kept.is_empty());
    harness.open("terminal");
    assert_eq!(harness.start.of("terminal").len(), 2);
}

#[test]
fn a_hidden_app_hears_no_key_and_has_its_menu_again() {
    let mut harness = harness();
    harness.open("notes");
    let mut channel = harness.start.channel_of("notes");
    channel.ask(
        "menu.set",
        json!({"items": [{"id": "new", "label": "New Note"}]}),
    );
    harness.tick();
    channel.received();
    close(&mut harness);
    let notes = harness.app("notes");
    let before = notes.log().len();
    let event = viewwire_sdk::KeyEvent {
        phase: viewwire_sdk::KeyPhase::Down,
        layer: LayerId::from_wire(1).unwrap(),
        code: "KeyA".into(),
        key: "a".into(),
        shift: false,
        control: false,
        alt: false,
        meta: false,
        repeat: false,
        text: "a".into(),
    };
    harness.service.key(&mut harness.ui, &event);
    assert_eq!(notes.log().len(), before, "no key while hidden");

    harness.open("notes");
    let button = harness.service.screen.as_ref().unwrap().bar.menu();
    assert_eq!(
        harness.display.hit(MENU_BUTTON.0, MENU_BUTTON.1),
        Some(button)
    );
}

#[test]
fn a_kept_app_that_ends_is_stopped_and_started_anew() {
    let mut harness = harness();
    harness.open("notes");
    close(&mut harness);
    harness.app("notes").end();
    harness.tick();
    assert!(harness.service.kept.is_empty());
    assert_eq!(harness.events(), Vec::<(String, String)>::new());
    harness.open("notes");
    assert_eq!(harness.start.of("notes").len(), 2);
}

/// Each app is stopped when the service ends, a kept one too: dropping
/// it drops its process link, which kills the process, collects it, so
/// that no zombie is left, and kills what is left in its cgroup.
#[test]
fn kept_apps_are_stopped_with_the_service() {
    let mut harness = harness();
    harness.open("notes");
    close(&mut harness);
    harness.open("terminal");
    let (notes, terminal) = (harness.app("notes"), harness.app("terminal"));
    // This handle, the stand-ins', and the service's.
    assert_eq!((notes.handles(), terminal.handles()), (3, 3));
    drop(harness);
    assert_eq!(notes.handles(), 1, "the kept app is stopped");
    assert_eq!(terminal.handles(), 1, "the open app is stopped");
}

#[test]
fn an_app_that_is_not_kept_is_let_go_when_it_has_closed() {
    let mut harness = harness();
    harness.open("terminal");
    let terminal = harness.app("terminal");
    assert_eq!(terminal.handles(), 3);
    close(&mut harness);
    assert_eq!(terminal.handles(), 2, "only the stand-ins' and this");
}

/// The event of a field on `layer`.
fn field_event(layer: LayerId, kind: viewwire_sdk::TextFieldEventKind) -> TextFieldEvent {
    TextFieldEvent {
        layer,
        kind,
        value: "lunch".into(),
        revision: 0,
        selection: (5, 5),
    }
}

#[test]
fn a_text_field_s_event_goes_to_the_app_whose_field_it_is() {
    use viewwire_sdk::TextFieldEventKind::{Blur, Change};
    let mut harness = harness();
    harness.open("notes");
    let notes = harness.app("notes");
    let field = harness.display.hit(400.0, 300.0).expect("the app is drawn");
    harness
        .service
        .text_field(&mut harness.ui, &field_event(field, Change));
    assert_eq!(notes.log().last().unwrap(), "text field Change");
    let home = harness.app("launcher");
    assert!(!home.log().iter().any(|line| line.starts_with("text field")));
    // A kept app hears a field it had lose the focus.
    close(&mut harness);
    harness
        .service
        .text_field(&mut harness.ui, &field_event(field, Blur));
    assert_eq!(notes.log().last().unwrap(), "text field Blur");
}
