//! The service with the real launcher app, in a process of its own and
//! in the sandbox. It runs only where the world was built, by
//! `scripts/make-world.sh`: without `out/bin/launcher` it is skipped.

use std::path::Path;
use std::time::{Duration, Instant};

use viewwire_sdk::{SceneGraphApp, SceneProxy};

use super::testing::Display;
use super::*;
use crate::sandbox::Sandbox;

#[cfg(target_os = "linux")]
#[test]
fn the_built_launcher_app_draws_the_icons_of_the_apps_it_is_told() {
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/bin");
    if !built.join(LAUNCHER_APP.program).exists() {
        eprintln!("skipped: {} is not built", LAUNCHER_APP.program);
        return;
    }
    let start = Processes::new(built, Sandbox::Bubblewrap);
    let mut service = Service::new(start);
    let (mut ui, mut display) = (SceneProxy::new(), Display::new());
    service.start(&mut ui);
    // The launcher app asks for the apps over its system channel, and
    // draws no icon before it is answered: the names it shows are the
    // registry's.
    let deadline = Instant::now() + Duration::from_secs(30);
    while display.find_text(APPS[0].name).is_empty() {
        assert!(Instant::now() < deadline, "the launcher app drew no icon");
        std::thread::sleep(POLL_INTERVAL);
        service.tick(&mut ui);
        display.apply(&mut ui);
    }
    // An app in a folder is not on the home screen; its folder is.
    assert!(display.find_text(APPS[1].name).is_empty());
    assert_eq!(display.find_text(APPS[1].folder.unwrap()).len(), 1);
    // It was started once, and is still running.
    let screen = service.screen();
    assert!(screen.home.has_system() && screen.home.app().is_some());
    assert!(display.find_text(GIVEN_UP).is_empty());
}
