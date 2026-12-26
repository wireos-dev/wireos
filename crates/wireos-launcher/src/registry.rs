//! The registry of apps: what the system can start, and what each app
//! may ask of it.
//!
//! The registry is compiled into the launcher service for now. An app is
//! known by its repository, from which `scripts/make-world.sh` builds its
//! program at the revision `world.lock` names; changing the registry
//! while the system runs is planned.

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
}

/// An app in the registry: what is shown for it and where it comes from.
pub struct RegisteredApp {
    pub name: &'static str,
    /// What the icon shows.
    pub face: Face,
    pub color: u32,
    /// The file name of the app's program, in the directory of apps.
    pub program: &'static str,
    /// The git repository the program is built from.
    pub repository: &'static str,
    /// The folder the app's icon is kept in, if it is not on the home
    /// screen itself.
    pub folder: Option<&'static str>,
    /// What the app may ask the system for. An app without permissions
    /// has no system channel.
    pub permissions: &'static [Permission],
}

/// An area of the system channel that an app's entry lets it use: the
/// app may call the area's methods, and gets its events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// Listing the apps and opening one, for the launcher app.
    Apps,
}

impl Permission {
    /// The area's name, which its methods' names begin with.
    pub fn area(self) -> &'static str {
        match self {
            Permission::Apps => "apps",
        }
    }
}

const WIREOS: &str = "https://github.com/wireos-dev/wireos";
const BUILTIN_APPS: &str = "https://github.com/wireos-dev/builtin-apps";
const DEMO_APPS: &str = "https://github.com/wireos-dev/demo-apps";

/// The launcher app's entry in the registry: the home screen, which the
/// launcher service starts first and never closes. It is not among
/// [`APPS`], since a user does not open it, and it is built from this
/// repository, not from one that `world.lock` names.
pub const LAUNCHER_APP: RegisteredApp = RegisteredApp {
    name: "Launcher",
    face: Face::Glyph(""),
    color: 0x161a21,
    program: "launcher",
    repository: WIREOS,
    folder: None,
    permissions: &[Permission::Apps],
};

/// The registry of the apps a user can open.
pub const APPS: &[RegisteredApp] = &[
    RegisteredApp {
        name: "Calculator",
        face: Face::Quad(["+", "\u{2212}", "\u{d7}", "\u{f7}"]),
        color: 0xff9f0a,
        program: "calculator",
        repository: BUILTIN_APPS,
        folder: None,
        permissions: &[],
    },
    RegisteredApp {
        name: "Cards",
        face: Face::Glyph("3D"),
        color: 0x3d5a80,
        program: "cards",
        repository: DEMO_APPS,
        folder: Some(FOLDER_NAME),
        permissions: &[],
    },
    RegisteredApp {
        name: "Controls",
        face: Face::Glyph("\u{2261}"),
        color: 0x5e5ce6,
        program: "controls",
        repository: DEMO_APPS,
        folder: Some(FOLDER_NAME),
        permissions: &[],
    },
    RegisteredApp {
        name: "List",
        face: Face::Glyph("\u{2195}"),
        color: 0x30a2c7,
        program: "list",
        repository: DEMO_APPS,
        folder: Some(FOLDER_NAME),
        permissions: &[],
    },
];

/// The folder the demos are kept in.
const FOLDER_NAME: &str = "Demo";

/// The directory the apps' programs are in: `WIREOS_APPS_DIR`, or else the
/// directory of this program.
pub(crate) fn apps_dir() -> std::io::Result<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("WIREOS_APPS_DIR") {
        return Ok(dir.into());
    }
    let program = std::env::current_exe()?;
    Ok(program.parent().unwrap_or(&program).to_owned())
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
            // A full commit ID, so that what is built cannot change under it.
            let revision = locked(app.repository).expect(app.repository);
            assert_eq!(revision.len(), 40, "{}", app.name);
            assert!(revision.bytes().all(|byte| byte.is_ascii_hexdigit()));
            let twice = |other: &RegisteredApp| other.program == app.program;
            assert!(!APPS[..index].iter().any(twice), "{}", app.program);
        }
    }

    #[test]
    fn the_registry_says_which_apps_are_in_the_folder_and_what_each_may_ask() {
        let in_folder: Vec<usize> = (0..APPS.len())
            .filter(|&index| APPS[index].folder == Some(FOLDER_NAME))
            .collect();
        assert_eq!(in_folder, [1, 2, 3]);
        assert!(
            APPS.iter()
                .all(|app| app.folder.is_none_or(|folder| folder == FOLDER_NAME))
        );
        // No app a user opens has a system channel.
        assert!(APPS.iter().all(|app| app.permissions.is_empty()));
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
