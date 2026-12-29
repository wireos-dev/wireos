//! The area `net`: an app fetches through the service, which asks the
//! user about each host first, and through the fetcher (design decision
//! 35).

use serde_json::{Value, json};

use super::testing::StandIns;
use super::tests::Harness;
use super::*;
use crate::net::grant::{ALLOW, DONT_ALLOW};
use crate::registry::{Face, Kind, LAUNCHER_APP};

const fn app(program: &'static str, permissions: &'static [Permission]) -> RegisteredApp {
    RegisteredApp {
        name: program,
        face: Face::Glyph("W"),
        color: 0x204060,
        program,
        kind: Kind::Program,
        repository: "",
        folder: None,
        permissions,
        keeps_running: false,
    }
}

static REGISTRY: [RegisteredApp; 2] = [
    app("weather", &[Permission::Net]),
    app("plain", &[Permission::Menu]),
];

const HOST: &str = "api.open-meteo.com";

fn harness() -> Harness {
    let service_start = StandIns::default();
    let mut harness = Harness::of(service_start, &REGISTRY, &LAUNCHER_APP);
    harness.service.networking_declare(0, vec![HOST.to_owned()]);
    harness.events();
    harness
}

fn fetch(url: &str) -> Value {
    json!({"url": url, "as": "text"})
}

/// The error message of each error response among `messages`.
fn errors(messages: &[Value]) -> Vec<String> {
    messages
        .iter()
        .filter_map(|message| message["error"]["message"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn the_user_is_asked_once_and_an_allowed_fetch_goes_to_the_fetcher_and_back() {
    let mut harness = harness();
    harness.open("weather");
    harness.tick();
    let mut weather = harness.start.channel_of("weather");
    weather.ask("net.fetch", fetch("https://api.open-meteo.com/v1/forecast"));
    harness.tick();
    // The service asks, over everything, and nothing is fetched yet.
    assert_eq!(harness.display.find_text("weather wants to reach").len(), 1);
    assert_eq!(harness.display.find_text(HOST).len(), 1);
    assert!(harness.start.fetchers.lock().unwrap().is_empty());
    assert!(weather.received().is_empty());
    // A tap as the question appears does not answer it.
    let allow = harness.display.find_text(ALLOW)[0];
    harness.tap(allow);
    harness.tick();
    assert_eq!(harness.display.find_text(HOST).len(), 1);
    harness.service.networking_age();
    harness.tap(allow);
    harness.tick();
    assert!(harness.display.find_text(HOST).is_empty());
    let (mut fetcher, _, _) = harness.start.fetchers.lock().unwrap().pop().unwrap();
    let asked = fetcher.received();
    assert_eq!(asked[0]["url"], "https://api.open-meteo.com/v1/forecast");
    assert_eq!(asked[0]["as"], "text");
    let answer = json!({"id": asked[0]["id"], "result": {"status": 200, "text": "{}"}});
    fetcher.send(answer.to_string().as_bytes());
    harness.tick();
    let received = weather.received();
    assert_eq!(received[0]["id"], 1);
    assert_eq!(received[0]["result"]["text"], "{}");
    // The next fetch of the host is not asked about.
    weather.ask("net.fetch", fetch("https://api.open-meteo.com/v1/other"));
    harness.tick();
    assert!(harness.display.find_text(HOST).is_empty());
    assert_eq!(fetcher.received().len(), 1);
}

#[test]
fn a_host_not_allowed_or_not_declared_is_refused() {
    let mut harness = harness();
    harness.open("weather");
    harness.tick();
    let mut weather = harness.start.channel_of("weather");
    weather.ask("net.fetch", fetch("https://evil.example.com/steal"));
    weather.ask("net.fetch", fetch("https://127.0.0.1/"));
    weather.ask("net.fetch", fetch("http://api.open-meteo.com/"));
    harness.tick();
    let refused = errors(&weather.received());
    assert_eq!(refused.len(), 3, "{refused:?}");
    assert!(refused[0].contains("not a host this app declared"));
    assert!(harness.display.find_text(DONT_ALLOW).is_empty());
    weather.ask("net.fetch", fetch("https://api.open-meteo.com/"));
    harness.tick();
    harness.service.networking_age();
    let refuse = harness.display.find_text(DONT_ALLOW)[0];
    harness.tap(refuse);
    harness.tick();
    assert_eq!(
        errors(&weather.received()),
        [format!("the user did not allow {HOST}")]
    );
    assert!(harness.start.fetchers.lock().unwrap().is_empty());
}

#[test]
fn an_app_without_the_permission_cannot_fetch() {
    let mut harness = harness();
    harness.open("plain");
    harness.tick();
    let mut plain = harness.start.channel_of("plain");
    plain.ask("net.fetch", fetch("https://api.open-meteo.com/"));
    harness.tick();
    let received = plain.received();
    assert_eq!(received[0]["error"]["code"], -32601);
    assert!(harness.display.find_text(HOST).is_empty());
}

#[test]
fn closing_the_app_refuses_what_waited_for_the_user() {
    let mut harness = harness();
    harness.open("weather");
    harness.tick();
    let mut weather = harness.start.channel_of("weather");
    weather.ask("net.fetch", fetch("https://api.open-meteo.com/"));
    harness.tick();
    assert_eq!(harness.display.find_text(HOST).len(), 1);
    harness.service.close(&mut harness.ui);
    harness.tick();
    assert!(harness.display.find_text(HOST).is_empty());
}
