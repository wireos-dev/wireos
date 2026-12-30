//! The service with the real launcher app, in a process of its own and
//! in the sandbox. It runs only where the world was built, by
//! `scripts/make-world.sh`: without `out/bin/launcher` it is skipped.

use std::path::Path;
use std::time::{Duration, Instant};

use viewwire_sdk::{
    KeyEvent, KeyPhase, LayerId, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy,
};

use super::testing::Display;
use super::*;
use crate::registry::{LAUNCHER_APP, RegisteredApp, SYSTEM_UI_APP, registered};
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
    let mut service = Service::new(start, &LAUNCHER_APP);
    let (mut ui, mut display) = (SceneProxy::new(), Display::new());
    service.start(&mut ui);
    // The launcher app asks for the apps over its system channel, and
    // draws no icon before it is answered: the names it shows are the
    // registry's.
    let deadline = Instant::now() + Duration::from_secs(30);
    let on_home = APPS.iter().find(|app| app.folder.is_none()).unwrap();
    while display.find_text(on_home.name).is_empty() {
        assert!(Instant::now() < deadline, "the launcher app drew no icon");
        std::thread::sleep(POLL_INTERVAL);
        service.tick(&mut ui);
        display.apply(&mut ui);
    }
    // An app in a folder is not on the home screen; its folder is.
    assert!(display.find_text(registered("cards").name).is_empty());
    assert_eq!(
        display.find_text(registered("cards").folder.unwrap()).len(),
        1
    );
    // It was started once, and is still running.
    let screen = service.screen();
    assert!(screen.home.has_system() && screen.home.app().is_some());
    assert!(display.find_text(GIVEN_UP).is_empty());
}

/// The orchestrator as it was built, in the sandbox, with no system
/// channel: it draws its cards, and a press on a minimized one reaches
/// it through the service.
#[cfg(target_os = "linux")]
#[test]
fn the_built_orchestrator_draws_its_cards_and_takes_a_press() {
    use crate::registry::ORCHESTRATOR_APP;
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/bin");
    if !built.join(ORCHESTRATOR_APP.program).exists() {
        eprintln!("skipped: {} is not built", ORCHESTRATOR_APP.program);
        return;
    }
    let mut live = Live {
        service: Service::new(
            Processes::new(built, Sandbox::Bubblewrap),
            &ORCHESTRATOR_APP,
        ),
        ui: SceneProxy::new(),
        display: Display::new(),
        started: Instant::now(),
    };
    live.service.start(&mut live.ui);
    live.until("the cards are drawn", |live| live.drawn("Email") == 1);
    // The maximized card shows its content, and a minimized one does not.
    assert_eq!(live.drawn("Battery aging in cold climates"), 1);
    assert_eq!(live.drawn("Monitoring 2 inboxes"), 0);
    let screen = live.service.screen();
    assert!(!screen.home.has_system() && screen.home.app().is_some());
    assert!(live.service.open.is_none());
    assert_eq!(live.drawn("\u{2039} Home"), 0);

    let email = live.display.find_text("Email")[0];
    live.tap(email);
    live.until("the tapped card is maximized", |live| {
        live.drawn("Monitoring 2 inboxes") == 1 && live.drawn("Battery aging in cold climates") == 0
    });
    assert_eq!(live.drawn("Email"), 1);
    assert!(live.display.find_text(GIVEN_UP).is_empty());
}

/// The service with the programs that were built, on a display whose
/// time is the clock's.
#[cfg(target_os = "linux")]
struct Live {
    service: Service,
    ui: SceneProxy,
    display: Display,
    started: Instant,
}

#[cfg(target_os = "linux")]
impl Live {
    /// `None`, with a note, where one of `programs` is not built.
    fn start(programs: &[&str]) -> Option<Live> {
        Live::start_with(programs, |processes| processes)
    }

    /// Like [`Live::start`], with what `limit` makes of the service's
    /// way to start apps.
    fn start_with(programs: &[&str], limit: impl FnOnce(Processes) -> Processes) -> Option<Live> {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/bin");
        if let Some(missing) = programs.iter().find(|name| !built.join(name).exists()) {
            eprintln!("skipped: {missing} is not built");
            return None;
        }
        let processes = limit(Processes::new(built, Sandbox::Bubblewrap));
        let mut live = Live {
            service: Service::new(processes, &LAUNCHER_APP),
            ui: SceneProxy::new(),
            display: Display::new(),
            started: Instant::now(),
        };
        live.service.start(&mut live.ui);
        Some(live)
    }

    /// Shows what the service changed, at the time it is now.
    fn show(&mut self) {
        self.display.now = self.started.elapsed().as_secs_f64() * 1000.0;
        self.display.apply(&mut self.ui);
    }

    /// Lets the service and its apps run until `done`, which `what`
    /// describes.
    fn until(&mut self, what: &str, done: impl Fn(&Live) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < deadline, "never: {what}");
            std::thread::sleep(POLL_INTERVAL);
            self.service.tick(&mut self.ui);
            self.show();
        }
    }

    /// Presses and releases at a point, over the layer the display
    /// finds there.
    fn tap(&mut self, (x, y): (f32, f32)) {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let layer = self.display.hit(x, y);
            assert!(layer.is_some(), "nothing is at {x} {y}");
            let event = PointerEvent::new(phase, 1, x, y, layer);
            self.service.pointer(&mut self.ui, &event);
            self.show();
        }
    }

    /// Taps the icon of `app`, in its folder if it is in one, which is
    /// opened first, and returns where the icon was.
    fn tap_icon(&mut self, app: &RegisteredApp) -> (f32, f32) {
        if let Some(folder) = app.folder {
            // Its name is drawn twice while it is open: on its tile and over
            // its panel.
            self.until("the folder is drawn", |live| live.drawn(folder) >= 1);
            if self.drawn(app.name) == 0 {
                let at = self.display.find_text(folder)[0];
                self.tap(at);
            }
        }
        self.until("the icon is drawn", |live| live.drawn(app.name) == 1);
        // An icon in a folder moves while the folder opens: it is tapped
        // where it has come to rest.
        let mut icon = self.display.find_text(app.name)[0];
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            self.service.tick(&mut self.ui);
            self.show();
            let now = self.display.find_text(app.name)[0];
            if now == icon {
                break;
            }
            icon = now;
        }
        self.tap(icon);
        icon
    }

    fn drawn(&self, text: &str) -> usize {
        self.display.find_text(text).len()
    }

    /// The layer that has the keyboard focus on the display, if it is
    /// in the open app's slot.
    fn focus_of_the_open_app(&self) -> Option<LayerId> {
        let focused = LayerId::from_wire(self.display.scene.keyboard_focus()?)?;
        let slot = self.service.open.as_ref()?.slot.layer();
        self.ui.is_within(focused, slot).then_some(focused)
    }

    /// Reports the key `key`, which enters `text`, going down and up
    /// while `layer` has the focus.
    fn press(&mut self, layer: LayerId, key: &str, text: &str) {
        for phase in [KeyPhase::Down, KeyPhase::Up] {
            let event = KeyEvent {
                phase,
                layer,
                code: String::new(),
                key: key.to_owned(),
                shift: false,
                control: false,
                alt: false,
                meta: false,
                repeat: false,
                text: if phase == KeyPhase::Down {
                    text.to_owned()
                } else {
                    String::new()
                },
            };
            self.service.key(&mut self.ui, &event);
            self.show();
        }
    }

    /// Types `line` and Enter.
    fn type_line(&mut self, layer: LayerId, line: &str) {
        for character in line.chars() {
            let key = character.to_string();
            self.press(layer, &key, &key);
        }
        self.press(layer, "Enter", "");
    }
}

/// The Terminal's port from its image, in the sandbox of an image: it asks
/// for the keyboard focus and is given it, what is typed reaches the
/// shell in its sandbox, and what the shell prints is drawn. Skipped
/// where the image is not built.
#[cfg(target_os = "linux")]
#[test]
fn the_terminal_from_its_image_takes_the_focus_and_runs_what_is_typed() {
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/images");
    let port = crate::registry::terminal_port();
    if !images.join(port).join("manifest.toml").exists() {
        eprintln!("skipped: the image of {port} is not built");
        return;
    }
    let Some(mut live) = Live::start(&[LAUNCHER_APP.program]) else {
        return;
    };
    let terminal = APPS.iter().find(|app| app.name == "Terminal").unwrap();
    live.until("the icons are drawn", |live| live.drawn("Utilities") == 1);
    // The launcher app asks for no focus, so no key is reported yet.
    assert_eq!(live.display.scene.keyboard_focus(), None);
    live.tap_icon(terminal);
    live.until("the terminal has the focus", |live| {
        live.focus_of_the_open_app().is_some()
    });
    let focused = live.focus_of_the_open_app().unwrap();
    live.until("the shell shows its prompt", |live| {
        live.display.draws_text_with("app@wireos")
    });

    // The shell does the arithmetic, so what is looked for is its
    // output and not the echo of what was typed.
    live.type_line(focused, "echo $((6*7))-$(id -un)-$(uname -n)");
    live.until("the shell printed the line", |live| {
        live.display.draws_text_with("42-app-wireos")
    });

    // Home closes it, and it loses the focus at once: a key that is
    // still on its way is dropped.
    let home_button = (40.0, 20.0);
    live.until("the bar has faded in", |live| {
        let on_bar = live.display.hit(home_button.0, home_button.1);
        on_bar == live.service.screen.as_ref().map(|screen| screen.bar.home())
    });
    live.tap(home_button);
    assert_eq!(live.display.scene.keyboard_focus(), None);
    live.type_line(focused, "echo $((7*7))-late");
    live.until("the home screen is back", |live| {
        live.service.open.is_none() && live.drawn("‹ Home") == 0
    });
    assert!(!live.display.draws_text_with("49-late"));
    assert_eq!(live.display.scene.keyboard_focus(), None);

    // It is kept running: opened again, it is the same shell, with
    // what it printed, and the key that came late never reached it.
    assert!(live.service.kept_running(terminal.program));
    live.tap_icon(terminal);
    live.until("the terminal has the focus again", |live| {
        live.focus_of_the_open_app().is_some()
    });
    let focused = live.focus_of_the_open_app().unwrap();
    live.until("the shell's earlier line is drawn", |live| {
        live.display.draws_text_with("42-app-wireos")
    });
    assert!(!live.display.draws_text_with("49-late"));
    live.type_line(focused, "echo $((8*8))-again");
    live.until("the same shell printed the line", |live| {
        live.display.draws_text_with("64-again")
    });

    // `exit` ends the shell, and with it the Terminal, which is then
    // not kept: opened again, it is a new shell.
    live.type_line(focused, "exit");
    live.until("the home screen is back", |live| {
        live.service.open.is_none() && live.drawn("‹ Home") == 0
    });
    live.until("the Terminal is not kept", |live| {
        !live.service.kept_running(terminal.program)
    });
    assert!(live.display.find_text(GIVEN_UP).is_empty());
}

/// The Terminal's system menu, with nothing standing in: the port sets it
/// over its system channel, from inside the sandbox of its image; the
/// built system UI draws it when the menu button is tapped, and has the
/// keys while it is open; a tap on an item reaches the port, which
/// changes its font size and sends its system menu again. Skipped where the
/// image or the system UI is not built.
#[cfg(target_os = "linux")]
#[test]
fn the_terminal_s_menu_is_drawn_by_the_built_system_ui_and_a_pick_reaches_the_terminal() {
    const MENU_BUTTON: &str = "\u{2022}\u{2022}\u{2022}";
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/images");
    let port = crate::registry::terminal_port();
    if !images.join(port).join("manifest.toml").exists() {
        eprintln!("skipped: the image of {port} is not built");
        return;
    }
    let Some(mut live) = Live::start(&[LAUNCHER_APP.program, SYSTEM_UI_APP.program]) else {
        return;
    };
    let terminal = APPS.iter().find(|app| app.name == "Terminal").unwrap();
    live.tap_icon(terminal);
    live.until("the shell shows its prompt and the menu button", |live| {
        live.focus_of_the_open_app().is_some()
            && live.display.draws_text_with("app@wireos")
            && live.drawn(MENU_BUTTON) == 1
    });
    let button = live.display.find_text(MENU_BUTTON)[0];
    live.until("the bar has faded in", |live| {
        let on_bar = live.display.hit(button.0, button.1);
        on_bar == live.service.screen.as_ref().map(|screen| screen.bar.menu())
    });

    live.tap(button);
    live.until("the system UI draws the Terminal's menu", |live| {
        live.drawn("Font Size: 15") == 1 && live.drawn("Larger") == 1
    });
    // The font size alone: the themes are chosen in the Settings app.
    assert!(!live.display.draws_text_with("Theme"));
    // The keys go to the system menu, not to the shell.
    assert_eq!(live.focus_of_the_open_app(), None);
    let larger = live.display.find_text("Larger")[0];
    live.until("the panel has entered", |live| {
        live.display.hit(larger.0, larger.1).is_some()
    });
    live.tap(larger);
    live.until("the menu is closed and the keys are back", |live| {
        live.drawn("Larger") == 0 && live.focus_of_the_open_app().is_some()
    });

    // The Terminal took the pick, and its system menu says so.
    live.tap(button);
    live.until("the menu says the new size", |live| {
        live.drawn("Font Size: 16") == 1
    });
    // A tap outside the panel closes it, and picks nothing.
    live.tap((40.0, 300.0));
    live.until("the menu is closed", |live| {
        live.drawn("Font Size: 16") == 0
    });
    assert!(live.focus_of_the_open_app().is_some());
    assert!(live.display.find_text(GIVEN_UP).is_empty());
}

/// The Terminal with its limits, as `wireos-server` starts it: a command
/// that takes more memory than the limit gets the whole app killed, and
/// the service closes it as any app that exits, and shows the home
/// screen. Skipped where the image is not built, or where there is no
/// user manager to give the test a delegated cgroup.
#[cfg(target_os = "linux")]
#[test]
fn the_terminal_is_closed_when_a_command_takes_more_than_its_memory() {
    use crate::limits::{APP_MEMORY_BYTES, Cgroups, testing::in_delegated_scope};
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/images");
    let port = crate::registry::terminal_port();
    if !images.join(port).join("manifest.toml").exists() {
        eprintln!("skipped: the image of {port} is not built");
        return;
    }
    let name = "service::process_tests::\
        the_terminal_is_closed_when_a_command_takes_more_than_its_memory";
    if !in_delegated_scope(name) {
        return;
    }
    let cgroups = Cgroups::take("test").unwrap();
    let Some(mut live) = Live::start_with(&[LAUNCHER_APP.program], |processes| {
        processes.limited(cgroups)
    }) else {
        return;
    };
    let terminal = APPS.iter().find(|app| app.name == "Terminal").unwrap();
    live.tap_icon(terminal);
    live.until("the shell shows its prompt", |live| {
        live.focus_of_the_open_app().is_some() && live.display.draws_text_with("app@wireos")
    });
    let focused = live.focus_of_the_open_app().unwrap();
    // `tail` keeps a line until it ends, and `/dev/zero` has none.
    let bytes = 2 * APP_MEMORY_BYTES;
    live.type_line(focused, &format!("head -c {bytes} /dev/zero | tail"));
    live.until("the home screen is back", |live| {
        live.service.open.is_none() && live.drawn("‹ Home") == 0
    });
    // The home app, in a cgroup of its own, runs on.
    live.until("the folder is drawn again", |live| {
        live.drawn(terminal.folder.unwrap()) >= 1
    });
    assert!(live.service.screen().home.has_system());
    assert!(live.display.find_text(GIVEN_UP).is_empty());
}

/// The whole of opening an app, with nothing standing in: the launcher
/// app draws an icon, a press on it reaches the launcher app through
/// the service, the launcher app asks for the app over its system
/// channel, and the service starts the app and draws its bar.
#[cfg(target_os = "linux")]
#[test]
fn a_press_on_an_icon_of_the_built_launcher_app_opens_the_app_and_home_closes_it() {
    let Some(mut live) = Live::start(&[LAUNCHER_APP.program, registered("calculator").program])
    else {
        return;
    };
    let calculator = registered("calculator");
    let (name, folder) = (calculator.name, calculator.folder.unwrap());
    live.until("the folder is drawn", |live| live.drawn(folder) == 1);
    assert_eq!(live.drawn("‹ Home"), 0);
    let at = live.display.find_text(folder)[0];
    live.tap_icon(calculator);
    let index = APPS.iter().position(|app| app.program == "calculator");

    // The app's slot, below the bar, with the calculator's keys in it,
    // and the bar with the app's name and the Home button.
    let home_button = (40.0, 20.0);
    live.until("the app is shown under the bar", |live| {
        let on_bar = live.display.hit(home_button.0, home_button.1);
        let key = live.display.find_text("7");
        key.len() == 1
            && key[0].1 > BAR_HEIGHT
            && on_bar == live.service.screen.as_ref().map(|screen| screen.bar.home())
    });
    assert_eq!(live.service.apps.slot(), Some((index.unwrap(), false)));
    assert!(live.display.find_text(name).contains(&(400.0, 24.0)));
    assert_eq!(live.drawn("‹ Home"), 1);

    live.tap(home_button);
    assert_eq!(live.service.apps.slot(), Some((index.unwrap(), true)));
    live.until("the home screen is back", |live| {
        live.service.open.is_none() && live.drawn("7") == 0 && live.drawn("‹ Home") == 0
    });
    assert_eq!(live.service.apps.slot(), None);
    // The icons are there again, and can be pressed: nothing covers them.
    live.until("the folders are drawn again", |live| {
        live.drawn(folder) >= 1 && live.drawn(registered("cards").folder.unwrap()) == 1
    });
    let found = live.display.hit(at.0, at.1);
    let screen = live.service.screen();
    assert!(found.is_some_and(|layer| live.ui.is_within(layer, screen.home.layer())));
    assert!(screen.home.has_system() && live.display.find_text(GIVEN_UP).is_empty());
}

#[cfg(target_os = "linux")]
impl Live {
    /// Sends the agent's request `id` for `method` with `params`, and
    /// returns the response, when it comes.
    fn mcp(&mut self, id: u32, method: &str, params: serde_json::Value) -> serde_json::Value {
        self.send_mcp(id, method, params);
        self.mcp_answer(method, |_| {})
    }

    /// Sends the agent's request `id` for `method` with `params`.
    fn send_mcp(&mut self, id: u32, method: &str, params: serde_json::Value) {
        let meta = serde_json::json!({
            "io.modelcontextprotocol/protocolVersion": tools::PROTOCOL_VERSION,
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let mut params = params;
        params["_meta"] = meta;
        let request =
            serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.service
            .mcp(&mut self.ui, request.to_string().as_bytes());
    }

    /// The response to the agent's request for `method`, when it comes;
    /// `meanwhile` is done on each pass until then, as a user would.
    fn mcp_answer(
        &mut self,
        method: &str,
        mut meanwhile: impl FnMut(&mut Live),
    ) -> serde_json::Value {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(response) = self.service.mcp_responses().pop() {
                return serde_json::from_slice(&response).unwrap();
            }
            assert!(Instant::now() < deadline, "no answer to {method}");
            std::thread::sleep(POLL_INTERVAL);
            self.service.tick(&mut self.ui);
            self.show();
            meanwhile(self);
        }
    }
}

#[test]
fn an_agent_makes_an_event_in_the_built_calendar_which_shows_it_when_opened() {
    let calendar = registered("calendar");
    let Some(mut live) = Live::start(&[LAUNCHER_APP.program, calendar.program]) else {
        return;
    };
    let listed = live.mcp(1, "tools/list", serde_json::json!({}));
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(names.contains(&"calendar.create_event"), "{names:?}");
    // Started for the list, hidden.
    assert!(live.service.kept_running("calendar"));
    assert!(live.service.open.is_none());

    let today = live.mcp(
        2,
        "tools/call",
        serde_json::json!({"name": "calendar.list_events", "arguments": {"from": "2000-01-01", "to": "2000-01-02"}}),
    );
    assert_eq!(
        today["result"]["structuredContent"]["events"],
        serde_json::json!([])
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let day = now / 86_400;
    // Noon in UTC of today, as a civil date from days since the epoch.
    let (year, month, date) = civil(day as i64);
    let start = format!("{year:04}-{month:02}-{date:02}T12:00:00Z");
    // The calendar asks the user before it makes the event, on its
    // screen: it is opened, and the user taps Add.
    live.tap_icon(calendar);
    live.send_mcp(
        3,
        "tools/call",
        serde_json::json!({"name": "calendar.create_event", "arguments": {"title": "Lunch", "start": start}}),
    );
    let made = live.mcp_answer("tools/call", |live| {
        if live.display.draws_text_with("Add this event?") {
            let add = live.display.find_text("Add");
            if let Some(&at) = add.first() {
                live.tap(at);
            }
        }
    });
    assert_eq!(made["result"]["isError"], false, "{made}");
    // A day of the month shows as much of a title as fits.
    live.until("the event is drawn", |live| {
        live.display.draws_text_with("Lunch")
    });
    assert_eq!(
        live.service.apps.slot().map(|(_, closing)| closing),
        Some(false)
    );
}

/// The year, month, and day of `days` since 1970-01-01, after Howard
/// Hinnant's `civil_from_days`.
#[cfg(target_os = "linux")]
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// The built Reminders reads the user's setting over its system channel,
/// with the declaration its repository put in `out/settings`, and follows
/// a change the Settings app makes while it runs.
#[cfg(target_os = "linux")]
#[test]
fn the_built_reminders_reads_the_users_setting_and_follows_a_change() {
    let reminders = registered("reminders");
    let Some(mut live) = Live::start(&[LAUNCHER_APP.program, reminders.program]) else {
        return;
    };
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/bin");
    let declarations = Processes::new(built, Sandbox::Bubblewrap).declarations(APPS);
    if !declarations.iter().any(|found| found.app == "reminders") {
        eprintln!("skipped: the declaration of reminders is not built");
        return;
    }
    live.service.settings = Settings::in_memory(declarations);
    live.service
        .settings
        .set("reminders", "showCompleted", &serde_json::json!(true))
        .unwrap();
    live.tap_icon(reminders);
    live.until("the button says completed reminders are shown", |live| {
        live.drawn("Hide Completed") == 1
    });
    let change = live
        .service
        .settings
        .set("reminders", "showCompleted", &serde_json::json!(false))
        .unwrap()
        .expect("a change");
    live.service.settings_changed(&[change]);
    live.until("the button says they are hidden", |live| {
        live.drawn("Show Completed") == 1
    });
}

/// The Terminal's settings, with nothing standing in: the port starts
/// with what the user set, which the service wrote to the file its
/// adapter names and bound into the sandbox; a pick of the font size in
/// its system menu sets the user's setting; and a theme the Settings app
/// picks while it runs reaches it as an event and recolors it. Skipped where the image or the system
/// UI is not built.
#[cfg(target_os = "linux")]
#[test]
fn the_terminal_starts_with_the_users_settings_and_keeps_them_in_step() {
    const MENU_BUTTON: &str = "\u{2022}\u{2022}\u{2022}";
    let port = crate::registry::terminal_port();
    let Some(mut live) = Live::start(&[LAUNCHER_APP.program, SYSTEM_UI_APP.program]) else {
        return;
    };
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/bin");
    let declarations = Processes::new(built, Sandbox::Bubblewrap).declarations(APPS);
    if !declarations.iter().any(|found| found.app == port) {
        eprintln!("skipped: the image of {port} and its declaration are not built");
        return;
    }
    live.service.settings = Settings::in_memory(declarations);
    let settings = |live: &Live| live.service.settings.values(port).unwrap();
    live.service
        .settings
        .set(port, "fontSize", &serde_json::json!(18))
        .unwrap();
    let terminal = APPS.iter().find(|app| app.name == "Terminal").unwrap();
    live.tap_icon(terminal);
    live.until("the shell shows its prompt and the menu button", |live| {
        live.display.draws_text_with("app@wireos") && live.drawn(MENU_BUTTON) == 1
    });
    let button = live.display.find_text(MENU_BUTTON)[0];
    live.until("the bar has faded in", |live| {
        let on_bar = live.display.hit(button.0, button.1);
        on_bar == live.service.screen.as_ref().map(|screen| screen.bar.menu())
    });
    live.tap(button);
    live.until("the menu says the size the user set", |live| {
        live.drawn("Font Size: 18") == 1
    });
    let larger = live.display.find_text("Larger")[0];
    live.until("the panel has entered", |live| {
        live.display.hit(larger.0, larger.1).is_some()
    });
    live.tap(larger);
    live.until("the pick set the user's setting", |live| {
        settings(live)["fontSize"] == 19
    });
    assert_eq!(settings(&live)["theme"], "");

    // The menu has no theme: the Settings app picks one, and the
    // Terminal is drawn in its colors, Dracula's background.
    assert_eq!(live.drawn("Theme"), 0);
    assert!(live.display.fills(0x282a36).is_empty());
    let change = live
        .service
        .settings
        .set(port, "theme", &serde_json::json!("Dracula"))
        .unwrap()
        .expect("a change");
    live.service.settings_changed(&[change]);
    live.until("the menu is closed", |live| live.drawn("Larger") == 0);
    live.until("the terminal is drawn in the theme's colors", |live| {
        !live.display.fills(0x282a36).is_empty()
    });
    live.tap(button);
    live.until("the menu says the size, and no theme", |live| {
        live.drawn("Font Size: 19") == 1
    });
    assert!(!live.display.draws_text_with("Theme"));
    assert!(live.display.find_text(GIVEN_UP).is_empty());
}

/// What the Terminal shows when its settings change, with nothing
/// standing in: the launcher app, the system UI, the Settings app, and
/// the port from its image.
#[cfg(target_os = "linux")]
mod terminal_settings {
    use super::*;

    const MENU_BUTTON: &str = "\u{2022}\u{2022}\u{2022}";
    /// The background of Ghostty's theme Man Page, in its card in the
    /// Settings app and in the Terminal.
    const MAN_PAGE: u32 = 0xfef49c;

    /// The service with the user's settings in memory, and the Terminal's
    /// entry; `None`, with a note, where something is not built.
    fn start() -> Option<(Live, &'static RegisteredApp)> {
        let port = crate::registry::terminal_port();
        let programs = [
            LAUNCHER_APP.program,
            SYSTEM_UI_APP.program,
            registered("settings").program,
        ];
        let mut live = Live::start(&programs)?;
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/bin");
        let declarations = Processes::new(built, Sandbox::Bubblewrap).declarations(APPS);
        if !declarations.iter().any(|found| found.app == port) {
            eprintln!("skipped: the image of {port} and its declaration are not built");
            return None;
        }
        live.service.settings = Settings::in_memory(declarations);
        let terminal = APPS.iter().find(|app| app.name == "Terminal").unwrap();
        Some((live, terminal))
    }

    impl Live {
        /// Opens the Terminal from Home and waits for its prompt.
        fn open_terminal(&mut self, terminal: &RegisteredApp) {
            self.tap_icon(terminal);
            self.until("the shell shows its prompt", |live| {
                live.display.draws_text_with("app@wireos")
            });
        }

        /// Waits for the open app to have grown into its slot, under the
        /// bar.
        fn until_opened(&mut self) {
            self.until("the bar has faded in", |live| {
                let on_bar = live.display.hit(40.0, 20.0);
                on_bar == live.service.screen.as_ref().map(|screen| screen.bar.home())
            });
        }

        /// Taps Home and waits for the home screen.
        fn go_home(&mut self) {
            self.until_opened();
            self.tap((40.0, 20.0));
            self.until("the home screen is back", |live| {
                live.service.open.is_none() && live.drawn("\u{2039} Home") == 0
            });
        }

        /// Where `text` is drawn in the open app once it has come to rest:
        /// the same in two looks a tenth of a second apart. A page that
        /// slides in, or a busy machine, would have a tap land where the
        /// text was before it moved.
        fn at_rest_in_the_open_app(&mut self, text: &str) -> (f32, f32) {
            let slot = self.service.open.as_ref().unwrap().slot.layer();
            let mut last = None;
            let deadline = Instant::now() + Duration::from_secs(30);
            loop {
                let found = (self.display.find_text(text).into_iter()).find(|&(x, y)| {
                    let layer = self.display.hit(x, y);
                    layer.is_some_and(|layer| self.ui.is_within(layer, slot))
                });
                if let Some(at) = found
                    && found == last
                {
                    return at;
                }
                assert!(Instant::now() < deadline, "never: {text} at rest");
                last = found;
                std::thread::sleep(Duration::from_millis(100));
                self.service.tick(&mut self.ui);
                self.show();
            }
        }

        /// Opens the Settings app at the Terminal's page from Home, where
        /// the folder of the Terminal may be open.
        fn open_terminal_settings(&mut self) {
            if self.drawn("Terminal") > 0 {
                // A tap outside the folder's panel closes it.
                let corner = (5.0, self.ui.viewport().1 - 5.0);
                self.tap(corner);
                self.until("the folder is closed", |live| live.drawn("Terminal") == 0);
            }
            self.tap_icon(registered("settings"));
            self.until_opened();
            self.until("the Settings app lists the Terminal", |live| {
                live.drawn("Terminal") == 1
            });
            let row = self.at_rest_in_the_open_app("Terminal");
            self.tap(row);
            self.until("the Terminal's settings are drawn", |live| {
                live.drawn("Man Page") == 1 && live.drawn("Font Size") == 1
            });
        }

        /// In the Settings app, picks Man Page and makes the font a size
        /// larger, and waits for both to be the user's settings.
        fn pick_man_page_and_a_larger_font(&mut self) {
            let port = crate::registry::terminal_port();
            let card = self.at_rest_in_the_open_app("Man Page");
            self.tap((card.0, card.1 - 60.0));
            let larger = self.at_rest_in_the_open_app("+");
            self.tap(larger);
            self.until("the picks are the user's settings", |live| {
                let values = live.service.settings.values(port).unwrap();
                values["theme"] == "Man Page" && values["fontSize"] == 16
            });
        }

        /// Asserts that the Terminal, in front, is drawn in Man Page's
        /// colors and that its system menu says the larger font.
        fn until_the_terminal_follows(&mut self) {
            self.until_opened();
            self.until("the terminal is drawn in Man Page's colors", |live| {
                !live.display.fills(MAN_PAGE).is_empty()
            });
            let button = self.display.find_text(MENU_BUTTON)[0];
            self.tap(button);
            self.until("its menu says the larger font", |live| {
                live.drawn("Font Size: 16") == 1
            });
            assert!(self.display.find_text(GIVEN_UP).is_empty());
        }
    }

    /// The owner's path: the Terminal is opened, Home keeps it running,
    /// the Settings app changes its theme and its font size, and opened
    /// again it shows both.
    #[test]
    fn the_terminal_kept_at_home_follows_what_the_settings_app_sets() {
        let Some((mut live, terminal)) = start() else {
            return;
        };
        live.open_terminal(terminal);
        assert!(live.display.fills(MAN_PAGE).is_empty());
        live.go_home();
        assert!(live.service.kept_running(terminal.program));
        live.open_terminal_settings();
        live.pick_man_page_and_a_larger_font();
        live.go_home();
        live.tap_icon(terminal);
        live.until_the_terminal_follows();
    }

    /// A Terminal that has ended is started again with what the Settings
    /// app set meanwhile, from the file it is given as it starts.
    #[test]
    fn the_terminal_started_again_has_what_the_settings_app_set() {
        let Some((mut live, terminal)) = start() else {
            return;
        };
        live.open_terminal(terminal);
        let focused = live.focus_of_the_open_app().unwrap();
        live.type_line(focused, "exit");
        live.until("the Terminal has ended and is not kept", |live| {
            live.service.open.is_none() && !live.service.kept_running(terminal.program)
        });
        live.open_terminal_settings();
        live.pick_man_page_and_a_larger_font();
        live.go_home();
        live.open_terminal(terminal);
        live.until_the_terminal_follows();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_prompt_under_the_built_calendar_makes_an_event_through_the_built_agent_once_the_user_agrees() {
    use super::fake_openrouter::{FakeOpenRouter, Scripted};
    let calendar = registered("calendar");
    let programs = [
        LAUNCHER_APP.program,
        SYSTEM_UI_APP.program,
        calendar.program,
        "agent",
    ];
    let Some(mut live) = Live::start(&programs) else {
        return;
    };
    let start = "2030-01-04T12:00:00Z";
    let fake = FakeOpenRouter::start(vec![
        Scripted::Call(
            "create_event",
            serde_json::json!({"title": "Lunch with Amy", "start": start}),
        ),
        Scripted::Text("Created 'Lunch with Amy'."),
    ]);
    let config = format!("api_key = \"sk-or-v1-fake\"\nbase_url = \"{}\"", fake.url);
    live.service.model = Some(crate::agent::ModelConfig::parse(&config).unwrap());
    live.tap_icon(calendar);
    // The calendar's, not the home screen's field that generates apps,
    // where the generator's kit is built.
    live.until("the field is shown", |live| {
        live.service
            .prompt_app()
            .is_some_and(|index| index != GENERATOR)
            && live.service.system_ui_shown
    });
    live.service
        .send_prompt(&mut live.ui, "Lunch with Amy at noon on Jan 4, 2030");
    // The calendar shows what is to be made, and the user agrees. A
    // calendar built before it asked makes the event at once.
    live.until("the calendar asks, or has answered", |live| {
        live.display.draws_text_with("Add this event?")
            || live.display.draws_text_with("Created 'Lunch with Amy'.")
    });
    if let Some(&add) = live.display.find_text("Add").first() {
        live.tap(add);
    }
    // With what the two requests cost, and the share read from the cache.
    live.until("the answer and its cost are drawn under the app", |live| {
        live.display.draws_text_with("Created 'Lunch with Amy'.")
            && live
                .display
                .draws_text_with("1,240 tokens \u{b7} 80% cached \u{b7} $0.0040")
    });
    let asked = fake.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    // The model the system's setting names, which the file does not.
    assert_eq!(asked[0]["model"], "deepseek/deepseek-v4.1-flash");
    // The model saw the calendar's tools alone, without its name.
    let tools: Vec<&str> = asked[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["function"]["name"].as_str())
        .collect();
    assert!(tools.contains(&"create_event"), "{tools:?}");
    let last = asked[1]["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["role"], "tool");
    assert!(last["content"].as_str().unwrap().contains("Lunch with Amy"));
}
