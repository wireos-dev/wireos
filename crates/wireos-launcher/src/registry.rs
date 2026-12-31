//! The registry of apps: what the system can start, and what each app
//! may ask of it.
//!
//! The registry is compiled into the launcher service for now. An app is
//! known by its repository, from which `scripts/make-world.sh` builds its
//! program, or its container image, at the revision `world.lock` names;
//! changing the registry while the system runs is planned.

/// The Andromeda galaxy behind the home screen, which the display
/// downloads from the server. The launcher app names it, in
/// `apps/launcher/src/launcher.ts`; the server serves it under the name
/// here. A test sees that the two agree.
pub const BACKGROUND_IMAGE: &str = "/images/andromeda.jpg";

/// What an icon shows on its tile.
#[derive(Clone, Copy)]
pub enum Face {
    /// One glyph, large.
    Glyph(&'static str),
    /// Four glyphs, in two rows of two.
    Quad([&'static str; 4]),
    /// Three glyphs: one large, low on the left, and two small at the
    /// right, above and below, as of gears that mesh.
    Trio([&'static str; 3]),
}

/// What an app is started from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A program in the directory of apps, which runs on the machine's
    /// own libraries.
    Program,
    /// A container image in the directory of images, with a root file
    /// system of its own: a port of existing software. It is named as
    /// a port is named outside its repository, `REPOSITORY/NAME`, such
    /// as `linux-ports/st`, which is also where its image is in the
    /// directory of images.
    Image { port: &'static str },
    /// An app that a model wrote from the user's description, for this
    /// session only (design decision 35): `bundle` is the JavaScript
    /// that the generator built, which runs on the generator's Bun,
    /// without a JIT.
    Generated { bundle: &'static str },
}

/// An app in the registry: what is shown for it and where it comes from.
pub struct RegisteredApp {
    pub name: &'static str,
    /// What the icon shows.
    pub face: Face,
    pub color: u32,
    /// What the app is known by, and for an app that is a program, the
    /// file name of the program in the directory of apps.
    pub program: &'static str,
    pub kind: Kind,
    /// The git repository the program is built from.
    pub repository: &'static str,
    /// The folder the app's icon is kept in, if it is not on the home
    /// screen itself.
    pub folder: Option<&'static str>,
    /// What the app may ask the system for. An app without permissions
    /// has no system channel.
    pub permissions: &'static [Permission],
    /// Whether the app keeps running when it is closed, hidden, until the
    /// launcher service ends, and is shown again when it is opened: for
    /// an app that keeps its data in memory, which would otherwise be
    /// lost (design decision 27).
    pub keeps_running: bool,
    /// The hosts an app with [`Permission::Net`] may fetch from, each of
    /// which the user is asked about once in a session. An AI-generated
    /// app declares its own when it is finished, and has none here.
    pub hosts: &'static [&'static str],
}

impl RegisteredApp {
    /// The app's ID, which its settings are kept under: its program, or
    /// for the image of a port, the port, as `linux-ports/ghostty`.
    pub fn id(&self) -> &'static str {
        match self.kind {
            Kind::Program | Kind::Generated { .. } => self.program,
            Kind::Image { port } => port,
        }
    }
}

/// An area of the system channel that an app's entry lets it use: the
/// app may call the area's methods, and gets its events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// Listing the apps and opening one, for the launcher app.
    Apps,
    /// Setting the app's system menu, which the system UI draws, and hearing
    /// which item the user picked.
    Menu,
    /// Drawing the system menu of the app in front and saying what the user
    /// picked from it, for the system UI alone.
    SystemUi,
    /// Being an MCP server: answering the requests for its tools that the
    /// service sends, for an AI agent (design decision 30). The area has
    /// no method an app calls.
    Tools,
    /// Reading and setting the app's own settings, and hearing when one
    /// changes (design decision 31).
    Settings,
    /// Reading and setting every app's settings, for the Settings app
    /// alone. Its area is `settings` too: no app has both.
    SettingsEditor,
    /// Fetching from the internet through the system, which asks the
    /// user once for each host (design decision 35): for an app a model
    /// generated, which has no network of its own, and for a built-in
    /// app that names its hosts in its entry, such as Weather.
    Net,
}

impl Permission {
    /// The area's name, which its methods' names begin with.
    pub fn area(self) -> &'static str {
        match self {
            Permission::Apps => "apps",
            Permission::Menu => "menu",
            Permission::SystemUi => "systemUi",
            Permission::Tools => "tools",
            Permission::Settings | Permission::SettingsEditor => "settings",
            Permission::Net => "net",
        }
    }
}

const WIREOS: &str = "https://github.com/wireos-dev/wireos";
const BUILTIN_APPS: &str = "https://github.com/wireos-dev/builtin-apps";
const DEMO_APPS: &str = "https://github.com/wireos-dev/demo-apps";
const LINUX_PORTS: &str = "https://github.com/wireos-dev/linux-ports";

/// The launcher app's entry in the registry: the home screen with the
/// grid of icons, which the launcher service starts first and never
/// closes unless [`HOME_VARIABLE`] names another home app. It is not among [`APPS`],
/// since a user does not open it, and it is built from this repository,
/// not from one that `world.lock` names.
pub const LAUNCHER_APP: RegisteredApp = RegisteredApp {
    name: "Launcher",
    face: Face::Glyph(""),
    color: 0x161a21,
    program: "launcher",
    kind: Kind::Program,
    repository: WIREOS,
    folder: None,
    permissions: &[Permission::Apps],
    keeps_running: false,
    hosts: &[],
};

/// The orchestrator's entry in the registry: the home screen that is
/// started when [`HOME_VARIABLE`] names it. It is an experiment in UX
/// whose cards show fake data: it opens no app, so it has no permission
/// and no system channel.
pub const ORCHESTRATOR_APP: RegisteredApp = RegisteredApp {
    name: "Orchestrator",
    face: Face::Glyph(""),
    color: 0x0d1017,
    program: "orchestrator",
    kind: Kind::Program,
    repository: WIREOS,
    folder: None,
    permissions: &[],
    keeps_running: false,
    hosts: &[],
};

/// The system UI's entry in the registry: the app that draws what the
/// system shows over every app, today the system menu of the app in front. The
/// launcher service starts it with the home app, in a slot above every
/// other, which it shows only while the system menu is open, and never closes
/// it. It is built from this repository, and a user does not open it.
pub const SYSTEM_UI_APP: RegisteredApp = RegisteredApp {
    name: "System UI",
    face: Face::Glyph(""),
    color: 0x000000,
    program: "system-ui",
    kind: Kind::Program,
    repository: WIREOS,
    folder: None,
    permissions: &[Permission::SystemUi],
    keeps_running: false,
    hosts: &[],
};

/// The home apps: each can be the home screen, and one of them is, for
/// as long as the launcher service runs. The first is the default.
pub const HOME_APPS: &[&RegisteredApp] = &[&LAUNCHER_APP, &ORCHESTRATOR_APP];

/// The environment variable that names the home app to start, by its
/// program.
pub const HOME_VARIABLE: &str = "WIREOS_HOME";

/// The home app [`HOME_VARIABLE`] names, or the default without the
/// variable.
pub fn home_app_from_env() -> std::io::Result<&'static RegisteredApp> {
    home_app_named(std::env::var_os(HOME_VARIABLE).as_deref())
}

fn home_app_named(name: Option<&std::ffi::OsStr>) -> std::io::Result<&'static RegisteredApp> {
    let Some(name) = name else {
        return Ok(HOME_APPS[0]);
    };
    let named = |app: &&&RegisteredApp| name.to_str() == Some(app.program);
    HOME_APPS.iter().find(named).copied().ok_or_else(|| {
        let programs: Vec<&str> = HOME_APPS.iter().map(|app| app.program).collect();
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{HOME_VARIABLE} must be {}", programs.join(" or ")),
        )
    })
}

/// The registry of the apps a user can open.
///
/// A face is text in one color, which the launcher app tints: an emoji,
/// drawn in its own colors elsewhere, would be a blot here. A color is
/// one that white text reads on, and no two icons on the home screen
/// share a hue; none is a full red, which reads as an alarm.
pub const APPS: &[RegisteredApp] = &[
    // Its events are in memory, in SQLite, until there is storage for
    // each user: closing it must not lose them (design decision 27).
    RegisteredApp {
        name: "Calendar",
        face: Face::Glyph("31"),
        color: 0x2f6fde,
        program: "calendar",
        kind: Kind::Program,
        repository: BUILTIN_APPS,
        folder: None,
        // An AI agent reaches its events through its tools.
        permissions: &[Permission::Tools, Permission::Settings],
        keeps_running: true,
        hosts: &[],
    },
    // Its reminders are in memory too, and its alarms go off only while
    // it runs.
    RegisteredApp {
        name: "Reminders",
        face: Face::Glyph("\u{2713}"),
        color: 0x2e9e5b,
        program: "reminders",
        kind: Kind::Program,
        repository: BUILTIN_APPS,
        folder: None,
        permissions: &[Permission::Tools, Permission::Settings],
        keeps_running: true,
        hosts: &[],
    },
    // Its notes are Markdown files, in memory as well.
    RegisteredApp {
        name: "Notes",
        face: Face::Glyph("\u{270e}"),
        color: 0xe0a400,
        program: "notes",
        kind: Kind::Program,
        repository: BUILTIN_APPS,
        folder: None,
        // Its system menu formats the note and makes folders, and an AI
        // agent reaches its notes through its tools.
        permissions: &[Permission::Menu, Permission::Tools, Permission::Settings],
        keeps_running: true,
        hosts: &[],
    },
    // World clocks, alarms, a stopwatch, and a timer, in memory; its
    // alarms and timer go off only while it runs, which ends with the
    // connection until user sessions outlive it.
    RegisteredApp {
        name: "Clock",
        face: Face::Glyph("\u{25f7}"),
        color: 0xa34fc9,
        program: "clock",
        kind: Kind::Program,
        repository: BUILTIN_APPS,
        folder: None,
        permissions: &[Permission::Tools, Permission::Settings],
        keeps_running: true,
        hosts: &[],
    },
    // Forecasts from Open-Meteo, which it fetches through the fetcher,
    // as an AI-generated app does, from its two hosts alone.
    RegisteredApp {
        name: "Weather",
        face: Face::Glyph("\u{2600}\u{fe0e}"),
        color: 0x0f9d8a,
        program: "weather",
        kind: Kind::Program,
        repository: BUILTIN_APPS,
        folder: None,
        permissions: &[Permission::Tools, Permission::Settings, Permission::Net],
        keeps_running: true,
        hosts: &["api.open-meteo.com", "geocoding-api.open-meteo.com"],
    },
    RegisteredApp {
        name: "Calculator",
        face: Face::Quad(["+", "\u{2212}", "\u{d7}", "\u{f7}"]),
        color: 0xff9f0a,
        program: "calculator",
        kind: Kind::Program,
        repository: BUILTIN_APPS,
        folder: Some(UTILITIES),
        permissions: &[],
        keeps_running: false,
        hosts: &[],
    },
    // The port of Ghostty's terminal core, libghostty-vt, under a front
    // end of layers, with a shell in its sandbox. The port of st stays
    // in linux-ports, as the reference, and is not registered.
    RegisteredApp {
        name: "Terminal",
        face: Face::Glyph(">_"),
        color: 0x3b4252,
        program: "ghostty",
        kind: Kind::Image {
            port: "linux-ports/ghostty",
        },
        repository: LINUX_PORTS,
        folder: Some(UTILITIES),
        // Its system menu sets the font size and the theme, which are
        // its settings too.
        permissions: &[Permission::Menu, Permission::Settings],
        // Its shell, and what it printed, are there when it is opened
        // again; `exit` ends it.
        keeps_running: true,
        hosts: &[],
    },
    RegisteredApp {
        name: "Cards",
        face: Face::Glyph("3D"),
        color: 0x3d5a80,
        program: "cards",
        kind: Kind::Program,
        repository: DEMO_APPS,
        folder: Some(FOLDER_NAME),
        permissions: &[],
        keeps_running: false,
        hosts: &[],
    },
    RegisteredApp {
        name: "Controls",
        face: Face::Glyph("\u{2261}"),
        color: 0x5e5ce6,
        program: "controls",
        kind: Kind::Program,
        repository: DEMO_APPS,
        folder: Some(FOLDER_NAME),
        permissions: &[],
        keeps_running: false,
        hosts: &[],
    },
    RegisteredApp {
        name: "List",
        face: Face::Glyph("\u{2195}"),
        color: 0x30a2c7,
        program: "list",
        kind: Kind::Program,
        repository: DEMO_APPS,
        folder: Some(FOLDER_NAME),
        permissions: &[],
        keeps_running: false,
        hosts: &[],
    },
    // Every app's settings, and the system's, which it alone may read
    // and set (design decision 31). It is built from this repository, and its icon is
    // the last on the home screen.
    RegisteredApp {
        name: "Settings",
        face: Face::Trio(["\u{2699}\u{fe0e}"; 3]),
        color: 0x636366,
        program: "settings",
        kind: Kind::Program,
        repository: WIREOS,
        folder: None,
        permissions: &[Permission::SettingsEditor],
        keeps_running: false,
        hosts: &[],
    },
];

/// The folder the utilities are kept in.
const UTILITIES: &str = "Utilities";

/// The folder the demos are kept in.
const FOLDER_NAME: &str = "Demo";

/// The entry of the app `program`, for tests that need a certain app
/// wherever the registry puts it.
#[cfg(test)]
pub(crate) fn registered(program: &str) -> &'static RegisteredApp {
    let found = APPS.iter().find(|app| app.program == program);
    found.unwrap_or_else(|| panic!("{program} is not registered"))
}

/// The port the Terminal is started from, which the tests that need an
/// image with a shell use: `linux-ports/ghostty`.
#[cfg(test)]
pub(crate) fn terminal_port() -> &'static str {
    let terminal = APPS.iter().find(|app| app.name == "Terminal");
    match terminal.map(|app| app.kind) {
        Some(Kind::Image { port }) => port,
        _ => unreachable!("the Terminal is the image of a port"),
    }
}

/// The directory the apps' programs are in: `WIREOS_APPS_DIR`, or else the
/// directory of this program.
pub(crate) fn apps_dir() -> std::io::Result<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("WIREOS_APPS_DIR") {
        return Ok(dir.into());
    }
    let program = std::env::current_exe()?;
    Ok(program.parent().unwrap_or(&program).to_owned())
}

/// The directory the apps' images are in: `WIREOS_IMAGES_DIR`, or else
/// `images` beside `apps_dir`, the directory of apps, as
/// `scripts/make-world.sh` builds them: `out/images` beside `out/bin`.
pub(crate) fn images_dir(apps_dir: &std::path::Path) -> std::path::PathBuf {
    match std::env::var_os("WIREOS_IMAGES_DIR") {
        Some(dir) => dir.into(),
        None => images_beside(apps_dir),
    }
}

/// `settings` beside the directory `apps_dir`, where the repositories
/// of apps put their declarations: `out/settings` beside `out/bin`.
pub(crate) fn settings_beside(apps_dir: &std::path::Path) -> std::path::PathBuf {
    apps_dir.join("..").join("settings")
}

/// The generator's kit (design decision 35): `WIREOS_GENERATOR_DIR`, or
/// else `generator` beside `apps_dir`, as `scripts/make-world.sh` builds
/// it: `out/generator` beside `out/bin`.
pub(crate) fn generator_dir(apps_dir: &std::path::Path) -> std::path::PathBuf {
    match std::env::var_os("WIREOS_GENERATOR_DIR") {
        Some(dir) => dir.into(),
        None => generator_beside(apps_dir),
    }
}

/// `generator` beside the directory `apps_dir`.
pub(crate) fn generator_beside(apps_dir: &std::path::Path) -> std::path::PathBuf {
    apps_dir.join("..").join("generator")
}

/// `images` beside the directory `apps_dir`.
pub(crate) fn images_beside(apps_dir: &std::path::Path) -> std::path::PathBuf {
    apps_dir.join("..").join("images")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The revision `world.lock` names for `repository`.
    fn locked(repository: &str) -> Option<&'static str> {
        let lock = include_str!("../../../world.lock");
        let mut lines = lock.lines().filter(|line| !line.starts_with('#'));
        let line = lines.find(|line| line.split(' ').next() == Some(repository))?;
        line.split(' ').nth(1)
    }

    #[test]
    fn every_app_in_the_registry_names_a_program_and_a_repository_with_a_locked_revision() {
        for (index, app) in APPS.iter().enumerate() {
            assert!(!app.program.is_empty() && !app.program.contains('/'));
            assert!(app.repository.starts_with("https://github.com/wireos-dev/"));
            let twice = |other: &RegisteredApp| other.program == app.program;
            assert!(!APPS[..index].iter().any(twice), "{}", app.program);
            // An app of this repository is built from the commit it is
            // in, which no lock names.
            if app.repository == WIREOS {
                assert_eq!(locked(app.repository), None);
                continue;
            }
            // A full commit ID, so that what is built cannot change under it.
            let revision = locked(app.repository).expect(app.repository);
            assert_eq!(revision.len(), 40, "{}", app.name);
            assert!(revision.bytes().all(|byte| byte.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn the_registry_says_which_apps_are_in_the_folder_and_what_each_may_ask() {
        let in_folder = |name| -> Vec<&str> {
            let apps = APPS.iter().filter(|app| app.folder == Some(name));
            apps.map(|app| app.program).collect()
        };
        assert_eq!(in_folder(UTILITIES), ["calculator", "ghostty"]);
        assert_eq!(in_folder(FOLDER_NAME), ["cards", "controls", "list"]);
        let folders = [Some(UTILITIES), Some(FOLDER_NAME), None];
        assert!(APPS.iter().all(|app| folders.contains(&app.folder)));
        // No app a user opens has a system channel but the Terminal and
        // Notes, which have a system menu, and the apps with tools and
        // settings, of which Weather fetches; none may open an app or
        // draw the system menu.
        for app in APPS {
            let expected: &[Permission] = match app.program {
                "ghostty" => &[Permission::Menu, Permission::Settings],
                "notes" => &[Permission::Menu, Permission::Tools, Permission::Settings],
                "calendar" | "reminders" | "clock" => &[Permission::Tools, Permission::Settings],
                "weather" => &[Permission::Tools, Permission::Settings, Permission::Net],
                "settings" => &[Permission::SettingsEditor],
                _ => &[],
            };
            assert_eq!(app.permissions, expected, "{}", app.name);
        }
    }

    #[test]
    fn weather_reaches_the_hosts_its_program_fetches_from() {
        // Weather names its hosts in weather/src/weather.ts of
        // builtin-apps, checked out under world/apps.
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../world/apps/builtin-apps/weather/src/weather.ts");
        let Ok(source) = std::fs::read_to_string(&source) else {
            eprintln!("skipped: {} is not checked out", source.display());
            return;
        };
        let host = |name: &str| -> String {
            let line = source
                .lines()
                .find(|line| line.starts_with(&format!("export const {name} = ")))
                .unwrap_or_else(|| panic!("{name} is not in weather.ts"));
            line.split('"').nth(1).unwrap().to_owned()
        };
        let weather = registered("weather");
        assert_eq!(
            weather.hosts,
            [host("FORECAST_HOST"), host("GEOCODING_HOST")]
        );
        // No other app of the registry names a host.
        for app in APPS.iter().filter(|app| app.program != "weather") {
            assert!(app.hosts.is_empty(), "{}", app.name);
        }
    }

    #[test]
    fn an_app_is_known_by_its_program_or_by_its_port() {
        assert_eq!(registered("notes").id(), "notes");
        assert_eq!(registered("ghostty").id(), "linux-ports/ghostty");
        assert_eq!(Permission::Settings.area(), "settings");
        assert_eq!(Permission::SettingsEditor.area(), "settings");
        // The Settings app alone reads and sets every app's settings.
        let editors: Vec<&str> = APPS
            .iter()
            .chain(HOME_APPS.iter().copied())
            .chain([&SYSTEM_UI_APP])
            .filter(|app| app.permissions.contains(&Permission::SettingsEditor))
            .map(|app| app.program)
            .collect();
        assert_eq!(editors, ["settings"]);
        assert_eq!(
            registered("settings").repository,
            env!("CARGO_PKG_REPOSITORY")
        );
        // No app has both, which are of one area.
        let all = APPS
            .iter()
            .chain(HOME_APPS.iter().copied())
            .chain([&SYSTEM_UI_APP]);
        for app in all {
            let both = [Permission::Settings, Permission::SettingsEditor];
            assert!(
                !both.iter().all(|held| app.permissions.contains(held)),
                "{}",
                app.name
            );
        }
    }

    #[test]
    fn an_mcp_server_keeps_running_and_its_program_names_its_tools() {
        for app in APPS {
            if app.permissions.contains(&Permission::Tools) {
                // An app started for a tool is kept, and its tools'
                // names begin with its program and a dot.
                assert!(app.keeps_running, "{}", app.name);
                assert!(!app.program.contains('.'), "{}", app.name);
            }
        }
    }

    #[test]
    fn the_terminal_is_the_one_app_that_comes_as_an_image() {
        let port = |app: &RegisteredApp| match app.kind {
            Kind::Image { port } => Some(port),
            Kind::Program | Kind::Generated { .. } => None,
        };
        let ports: Vec<&str> = APPS.iter().filter_map(port).collect();
        assert_eq!(ports, ["linux-ports/ghostty"]);
        assert_eq!(terminal_port(), "linux-ports/ghostty");
        let terminal = APPS.iter().find(|app| app.program == "ghostty").unwrap();
        assert_eq!(terminal.name, "Terminal");
        // A port is named for its repository, never by its name alone.
        for app in APPS {
            if let Some(port) = port(app) {
                let (repository, name) = port.split_once('/').expect(port);
                assert_eq!(
                    app.repository,
                    format!("https://github.com/wireos-dev/{repository}")
                );
                assert!(repository.ends_with("-ports") && name == app.program);
            }
        }
        // A shell is given no way to ask the system for anything but to
        // set the Terminal's system menu and its own settings; the
        // descriptor is closed on exec, so the shell does not have it.
        assert_eq!(
            terminal.permissions,
            [Permission::Menu, Permission::Settings]
        );
        assert_eq!(terminal.folder, Some(UTILITIES));
        // The home apps are programs of this repository.
        assert!(HOME_APPS.iter().all(|app| app.kind == Kind::Program));
    }

    #[test]
    fn the_launcher_app_is_in_the_registry_but_not_among_the_apps_a_user_opens() {
        assert_eq!(LAUNCHER_APP.program, "launcher");
        assert_eq!(LAUNCHER_APP.permissions, [Permission::Apps]);
        assert_eq!(Permission::Apps.area(), "apps");
        assert!(APPS.iter().all(|app| app.program != LAUNCHER_APP.program));
        // It is built from this repository, which no lock names.
        assert_eq!(LAUNCHER_APP.repository, env!("CARGO_PKG_REPOSITORY"));
        assert_eq!(locked(LAUNCHER_APP.repository), None);
    }

    #[test]
    fn the_system_ui_alone_has_its_permission_and_a_user_does_not_open_it() {
        assert_eq!(SYSTEM_UI_APP.permissions, [Permission::SystemUi]);
        assert_eq!(Permission::SystemUi.area(), "systemUi");
        assert_eq!(Permission::Menu.area(), "menu");
        let others = APPS.iter().chain(HOME_APPS.iter().copied());
        for app in others {
            assert!(!app.permissions.contains(&Permission::SystemUi));
            assert_ne!(app.program, SYSTEM_UI_APP.program);
        }
        assert_eq!(SYSTEM_UI_APP.kind, Kind::Program);
        assert_eq!(SYSTEM_UI_APP.repository, env!("CARGO_PKG_REPOSITORY"));
    }

    #[test]
    fn the_launcher_app_is_the_default_home_app_and_the_orchestrator_has_no_permission() {
        assert_eq!(home_app_named(None).unwrap().program, "launcher");
        assert!(ORCHESTRATOR_APP.permissions.is_empty());
        assert_eq!(ORCHESTRATOR_APP.repository, env!("CARGO_PKG_REPOSITORY"));
        let programs: Vec<&str> = HOME_APPS.iter().map(|app| app.program).collect();
        assert_eq!(programs, ["launcher", "orchestrator"]);
        // A user opens neither.
        let opened = |home: &&RegisteredApp| APPS.iter().any(|app| app.program == home.program);
        assert!(!HOME_APPS.iter().any(opened));
    }

    #[test]
    fn the_home_variable_names_a_home_app_and_nothing_else() {
        use std::ffi::OsStr;
        let named = |name: &str| home_app_named(Some(OsStr::new(name)));
        assert_eq!(named("launcher").unwrap().program, "launcher");
        assert_eq!(named("orchestrator").unwrap().program, "orchestrator");
        // An app a user opens is not a home screen, and nothing is guessed.
        for other in ["calculator", "Launcher", ""] {
            let error = named(other).err().expect(other);
            assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
            assert_eq!(
                error.to_string(),
                "WIREOS_HOME must be launcher or orchestrator"
            );
        }
    }

    /// The launcher app names the picture, and the server, which takes
    /// the name from here, serves it.
    #[test]
    fn the_launcher_app_names_the_background_image_that_the_server_serves() {
        let launcher_app = include_str!("../../../apps/launcher/src/launcher.ts");
        let named = format!("export const BACKGROUND_IMAGE = \"{BACKGROUND_IMAGE}\";");
        assert!(launcher_app.contains(&named), "{named}");
    }

    #[test]
    fn the_workspace_pins_the_revision_of_viewwire_that_the_lock_names() {
        let repository = "https://github.com/wireos-dev/viewwire";
        let revision = locked(repository).expect("ViewWire is in world.lock");
        let pinned = format!("git = \"{repository}\", rev = \"{revision}\"");
        let manifest = include_str!("../../../Cargo.toml");
        let uses: Vec<&str> = manifest
            .lines()
            .filter(|line| line.contains(repository))
            .collect();
        assert!(!uses.is_empty());
        for line in uses {
            assert!(line.contains(&pinned), "run scripts/bump-world.sh: {line}");
        }
    }
}
