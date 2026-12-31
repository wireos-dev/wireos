//! Tests of what the service does about the launcher app's system
//! channel: what it refuses, and what becomes of a launcher app that
//! ends.

use std::sync::atomic::Ordering;

use serde_json::json;
use viewwire_sdk::SceneGraphApp;

use super::testing::{StandIns, close_to};
use super::tests::{Harness, ICON, events, icon, one, shown};
use super::*;
use crate::registry::{Face, registered};

/// The launcher app's entry as it would be without its permission.
static WITHOUT_PERMISSION: RegisteredApp = RegisteredApp {
    name: "Launcher",
    face: Face::Glyph(""),
    color: 0x161a21,
    program: "launcher",
    kind: crate::registry::Kind::Program,
    repository: "",
    folder: None,
    permissions: &[],
    keeps_running: false,
};

#[test]
fn an_app_without_the_permission_is_refused_as_if_there_were_no_such_method() {
    // It is given a channel all the same, which no app without a
    // permission has: the channel alone permits nothing.
    let start = StandIns::default();
    start.channel_for_all.store(true, Ordering::Relaxed);
    let mut harness = Harness::with(start, &WITHOUT_PERMISSION);
    let open = json!({"id": "calculator", "icon": icon(ICON)});
    let mut refusals = Vec::new();
    for method in [
        "apps.list",
        "apps.open",
        "apps.setIcon",
        "apps.none",
        "none",
    ] {
        let received = harness.ask(method, open.clone());
        assert_eq!(received.len(), 1, "{method}: no event");
        assert_eq!(received[0]["error"]["code"], -32601, "{method}");
        refusals.push(received[0]["error"].clone());
    }
    // What exists and what does not are refused alike.
    assert!(refusals.iter().all(|refusal| *refusal == refusals[0]));
    // Nothing was started, and nothing is drawn for it.
    assert!(harness.start.of("calculator").is_empty());
    assert!(
        harness
            .display
            .fills(registered("calculator").color)
            .is_empty()
    );
    assert!(harness.display.find_text("Calculator").is_empty());
    assert_eq!(harness.service.apps.slot(), None);
}

#[test]
fn an_app_without_the_permission_gets_no_event_of_the_area() {
    let start = StandIns::default();
    start.channel_for_all.store(true, Ordering::Relaxed);
    let mut harness = Harness::with(start, &WITHOUT_PERMISSION);
    // An app is opened, which the app with the channel cannot ask for.
    let params = json!({"id": "calculator", "icon": icon(ICON)});
    let params = params.as_object().unwrap();
    harness.service.apps.handle("open", params).unwrap();
    let calculator = APPS.iter().position(|app| app.program == "calculator");
    harness
        .service
        .open(&mut harness.ui, calculator.unwrap(), ICON);
    harness.display.apply(&mut harness.ui);
    harness.display.now += 1000.0;
    // It closes, is opened again from the copy of its icon, and goes.
    harness.tap((40.0, 20.0));
    harness.display.now += 1000.0;
    harness.tap((105.6, 105.6));
    assert_eq!(harness.start.of("calculator").len(), 2);
    harness.display.now += 1000.0;
    harness.tap((40.0, 20.0));
    harness.end_closing();
    assert_eq!(harness.service.apps.slot(), None);
    assert_eq!(harness.channel.received(), [] as [serde_json::Value; 0]);
    // The channel is there: a request on it is answered.
    assert_eq!(harness.ask("apps.list", json!({})).len(), 1);
}

#[test]
fn the_launcher_app_is_refused_what_is_not_its_area_or_not_a_request() {
    let mut harness = Harness::new();
    let received = harness.ask("storage.read", json!({}));
    assert_eq!(received[0]["error"]["code"], -32601);
    let received = harness.ask("apps.open", json!({"id": "launcher", "icon": icon(ICON)}));
    assert_eq!(
        received[0]["error"]["code"], -32602,
        "not an app a user opens"
    );
    harness.channel.send(b"{\"jsonrpc\": \"2.0\", \"id\": 1");
    harness
        .channel
        .send(b"{\"jsonrpc\": \"2.0\", \"method\": \"apps.list\"}");
    harness.tick();
    let received = harness.channel.received();
    let codes: Vec<_> = received.iter().map(|one| &one["error"]["code"]).collect();
    assert_eq!(codes, [-32700, -32600]);
    assert!(harness.start.of("calculator").is_empty());
    // None of it closed the channel: the next request is answered.
    let received = harness.open("calculator");
    assert_eq!(events(&received), one("apps.opened", "calculator"));
    assert_eq!(harness.start.of("launcher").len(), 1);
}

#[test]
fn an_app_that_cannot_be_started_is_listed_so_and_never_started() {
    let mut harness = Harness::new();
    let why = "Terminal's image is not built: run scripts/make-ports.sh linux-ports/ghostty.";
    let unavailable = ("ghostty", why.to_owned());
    harness.start.unavailable.lock().unwrap().push(unavailable);
    let received = harness.ask("apps.list", json!({}));
    let listed = received[0]["result"]["apps"].as_array().unwrap();
    let terminal = listed.iter().find(|app| app["id"] == "ghostty").unwrap();
    assert_eq!(terminal["unavailable"], why);

    let received = harness.open("ghostty");
    assert_eq!(received[0]["error"]["message"], format!("apps.open: {why}"));
    assert!(events(&received).is_empty());
    assert!(harness.start.of("ghostty").is_empty());
    assert!(
        harness.service.open.is_none(),
        "nothing grows out of its icon"
    );
    // Once it can be, it opens.
    harness.start.unavailable.lock().unwrap().clear();
    let received = harness.open("ghostty");
    assert_eq!(events(&received), one("apps.opened", "ghostty"));
    assert_eq!(harness.start.of("ghostty").len(), 1);
}

#[test]
fn a_launcher_app_whose_message_is_too_long_is_stopped_and_started_again() {
    let mut harness = Harness::new();
    harness.open("calculator");
    let too_long = crate::system_channel::MAX_MESSAGE_LENGTH + 1;
    harness.channel.send(&vec![b' '; too_long]);
    harness.tick();
    assert!(harness.channel.is_stopped());
    assert_eq!(harness.start.of("launcher").len(), 2);
    // The new one fills the screen and is answered; the app that was
    // open still is, and is in the way of another.
    harness.channel = harness.start.channel();
    assert_eq!(harness.app("launcher").log(), ["viewport 800 600"]);
    let listed = harness.ask("apps.list", json!({}));
    assert!(listed[0]["result"]["apps"].is_array());
    // It is told which app is open, and may say where its icon is.
    let open = json!({"id": "calculator", "closing": false});
    assert_eq!(listed[0]["result"]["open"], open);
    let moved = rect(300.0, 200.0, 88.0, 88.0);
    let set = json!({"id": "calculator", "icon": icon(moved)});
    assert_eq!(harness.ask("apps.setIcon", set)[0]["result"], json!({}));
    assert_eq!(harness.open("cards")[0]["error"]["code"], -32000);
    let slot = slot_frame(harness.ui.viewport());
    assert!(close_to(
        harness.display.fills(shown(registered("calculator")))[0],
        slot
    ));
    // It hears what becomes of that app, which shrinks onto the icon.
    harness.tap((40.0, 20.0));
    assert_eq!(harness.events(), one("apps.closing", "calculator"));
    let listed = harness.ask("apps.list", json!({}));
    assert_eq!(listed[0]["result"]["open"]["closing"], true);
    harness.display.now += f64::from(CLOSE_MS);
    assert!(close_to(
        harness.display.fills(registered("calculator").color)[0],
        moved
    ));
}

#[test]
fn a_pass_answers_some_requests_and_leaves_the_rest_for_the_next() {
    let mut harness = Harness::new();
    for _ in 0..2 * MAX_REQUESTS_PER_PASS + 1 {
        harness.channel.ask("apps.list", json!({}));
    }
    for answered in [MAX_REQUESTS_PER_PASS, MAX_REQUESTS_PER_PASS, 1, 0] {
        harness.tick();
        assert_eq!(harness.channel.received().len(), answered);
    }
    assert_eq!(harness.start.of("launcher").len(), 1);
}

#[test]
fn a_launcher_app_that_asks_too_often_is_stopped_and_started_again() {
    use crate::system_channel::{MAX_REQUESTS, REQUESTS_WINDOW};
    let mut harness = Harness::new();
    let started = std::time::Instant::now();
    harness.open("calculator");
    // That was one request. The rest of what a window allows is
    // answered, and the first beyond it is not.
    let mut answered = 1;
    while !harness.channel.is_stopped() {
        answered += harness.ask("apps.list", json!({})).len();
    }
    assert!(started.elapsed() < REQUESTS_WINDOW, "too slow to tell");
    assert_eq!(answered, usize::try_from(MAX_REQUESTS).unwrap());
    // As when it ends: started again, under the app that is open.
    assert_eq!(harness.start.of("launcher").len(), 2);
    assert_eq!(
        harness.display.fills(shown(registered("calculator"))).len(),
        1
    );
}

#[test]
fn an_open_app_keeps_running_when_the_launcher_app_is_given_up_on() {
    let mut harness = Harness::new();
    harness.open("calculator");
    for _ in 0..=MAX_RESTARTS {
        harness.app("launcher").end();
        harness.tick();
    }
    assert_eq!(harness.start.of("launcher").len(), 1 + MAX_RESTARTS);
    assert_eq!(harness.display.find_text(GIVEN_UP).len(), 1);
    // The app is there, takes presses, and closes with Home.
    harness.tap((100.0, 100.0));
    assert_eq!(harness.app("calculator").log().len(), 3);
    assert!(harness.service.tick_interval().is_some());
    harness.tap((40.0, 20.0));
    harness.display.now += 1000.0;
    harness.end_closing();
    assert!(
        harness
            .display
            .fills(shown(registered("calculator")))
            .is_empty()
    );
    assert_eq!(harness.display.find_text(GIVEN_UP), [(400.0, 300.0)]);
    // Nothing is left to wait for, and a press goes nowhere.
    assert_eq!(harness.service.tick_interval(), None);
    harness.tap((100.0, 100.0));
}

/// The orchestrator is a home app with no permission: the service keeps
/// it running and passes it input, and has nothing else to do.
#[test]
fn a_home_app_without_a_system_channel_fills_the_screen_and_nothing_is_polled() {
    use viewwire_sdk::{PointerEvent, PointerPhase, SceneProxy};

    use super::testing::Display;
    use crate::registry::ORCHESTRATOR_APP;

    let start = StandIns::default();
    let mut service = Service::new(start.clone(), &ORCHESTRATOR_APP);
    let (mut ui, mut display) = (SceneProxy::new(), Display::new());
    service.start(&mut ui);
    display.apply(&mut ui);
    let home = start.of("orchestrator").remove(0);
    assert_eq!(home.log(), ["viewport 800 600"]);
    let whole = rect(0.0, 0.0, 800.0, 600.0);
    assert!(close_to(display.fills(shown(&ORCHESTRATOR_APP))[0], whole));
    // No channel was made, so there is none to look at: the service
    // waits for input, and for nothing else.
    assert!(!service.screen().home.has_system());
    assert_eq!(service.tick_interval(), None);
    // The whole screen is the home app's, the place of the bar included.
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        let layer = display.hit(40.0, 20.0);
        let event = PointerEvent::new(phase, 1, 40.0, 20.0, layer);
        service.pointer(&mut ui, &event);
        display.apply(&mut ui);
    }
    assert_eq!(home.log().len(), 3);
    assert_eq!(service.apps.slot(), None);
    assert!(service.open.is_none());
    assert!(display.find_text("\u{2039} Home").is_empty());
    // One that ends is started again at the next call.
    home.end();
    service.tick(&mut ui);
    assert_eq!(start.of("orchestrator").len(), 2);
    assert!(start.of("launcher").is_empty());
}
