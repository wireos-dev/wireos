//! Tests of settings in the service: an app reads and sets its own, it
//! hears of changes the Settings app makes, and a port is given its
//! settings file as it starts.

use serde_json::{Value, json};

use super::testing::{Channel, StandIns};
use super::tests::Harness;
use super::*;
use crate::registry::{Face, Kind, LAUNCHER_APP};
use crate::settings::Declaration;

/// Notes, which keeps running, the Terminal, and the Settings app.
static APPS_WITH_SETTINGS: [RegisteredApp; 3] = [
    RegisteredApp {
        name: "Notes",
        face: Face::Glyph("N"),
        color: 0xe0a400,
        program: "notes",
        kind: Kind::Program,
        repository: "",
        folder: None,
        permissions: &[Permission::Settings],
        keeps_running: true,
        hosts: &[],
    },
    RegisteredApp {
        name: "Terminal",
        face: Face::Glyph(">_"),
        color: 0x3b4252,
        program: "ghostty",
        kind: Kind::Image {
            port: "linux-ports/ghostty",
        },
        repository: "",
        folder: None,
        permissions: &[Permission::Settings],
        keeps_running: false,
        hosts: &[],
    },
    RegisteredApp {
        name: "Settings",
        face: Face::Glyph("S"),
        color: 0x636366,
        program: "settings",
        kind: Kind::Program,
        repository: "",
        folder: None,
        permissions: &[Permission::SettingsEditor],
        keeps_running: false,
        hosts: &[],
    },
];

fn declarations() -> Vec<Declaration> {
    let notes = json!({"app": "notes", "settings": [
        {"key": "fontSize", "title": "Text Size", "type": "integer", "minimum": 12, "maximum": 28, "default": 16},
    ]});
    let terminal = json!({"app": "linux-ports/ghostty", "settings": [
        {"key": "fontSize", "title": "Font Size", "type": "integer", "minimum": 8, "maximum": 32, "default": 15},
    ], "adapter": {"file": "/home/app/.config/ghostty/config", "format": "key-value",
                   "names": {"fontSize": "font-size"}}});
    vec![
        Declaration::parse(&notes.to_string(), "notes").unwrap(),
        Declaration::parse(&terminal.to_string(), "linux-ports/ghostty").unwrap(),
    ]
}

fn harness() -> Harness {
    let mut harness = Harness::of(StandIns::default(), &APPS_WITH_SETTINGS, &LAUNCHER_APP);
    let settings = Settings::in_memory(declarations());
    harness.service.settings = settings;
    harness
}

/// Sends `method` with `params` on `channel`, and returns what came back.
fn asks(harness: &mut Harness, channel: &mut Channel, method: &str, params: Value) -> Vec<Value> {
    channel.ask(method, params);
    harness.tick();
    channel.received()
}

#[test]
fn an_app_reads_and_sets_its_settings_and_hears_its_own_change() {
    let mut harness = harness();
    harness.open("notes");
    let mut notes = harness.start.channel_of("notes");
    let received = asks(&mut harness, &mut notes, "settings.get", json!({}));
    assert_eq!(received[0]["result"], json!({"values": {"fontSize": 16}}));
    let received = asks(
        &mut harness,
        &mut notes,
        "settings.set",
        json!({"key": "fontSize", "value": 20}),
    );
    assert_eq!(received.len(), 2);
    assert_eq!(received[0]["result"], json!({}));
    assert_eq!(received[1]["method"], "settings.changed");
    assert_eq!(
        received[1]["params"],
        json!({"key": "fontSize", "value": 20})
    );
    // The launcher app hears nothing of it.
    assert_eq!(harness.events(), []);
}

#[test]
fn a_kept_app_hears_what_the_settings_app_changes_and_no_other_app_does() {
    let mut harness = harness();
    harness.open("notes");
    let mut notes = harness.start.channel_of("notes");
    harness.tap((40.0, 20.0));
    harness.end_closing();
    assert!(harness.service.kept_running("notes"));
    harness.open("settings");
    let mut settings = harness.start.channel_of("settings");
    let received = asks(
        &mut harness,
        &mut settings,
        "settings.setFor",
        json!({"app": "notes", "key": "fontSize", "value": 24}),
    );
    assert_eq!(received[0]["result"], json!({}));
    assert_eq!(
        received[1]["params"],
        json!({"app": "notes", "key": "fontSize", "value": 24})
    );
    let heard = notes.received();
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0]["params"], json!({"key": "fontSize", "value": 24}));
    // Restoring the defaults is heard too.
    asks(
        &mut harness,
        &mut settings,
        "settings.resetApp",
        json!({"app": "notes"}),
    );
    assert_eq!(
        notes.received()[0]["params"],
        json!({"key": "fontSize", "value": 16})
    );
}

#[test]
fn a_port_is_given_its_settings_file_with_the_users_values_as_it_starts() {
    let mut harness = harness();
    harness
        .service
        .settings
        .set("linux-ports/ghostty", "fontSize", &json!(18))
        .unwrap();
    harness.open("ghostty");
    let given = harness.start.given.lock().unwrap().clone();
    let (_, files) = given
        .iter()
        .find(|(program, _)| *program == "ghostty")
        .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].inside, "/home/app/.config/ghostty/config");
    assert!(
        files[0].contents.ends_with("\nfont-size = 18\n"),
        "{}",
        files[0].contents
    );
    // An app without an adapter is given nothing.
    harness.tap((40.0, 20.0));
    harness.end_closing();
    harness.open("notes");
    let given = harness.start.given.lock().unwrap().clone();
    let (_, files) = given
        .iter()
        .find(|(program, _)| *program == "notes")
        .unwrap();
    assert!(files.is_empty());
}
