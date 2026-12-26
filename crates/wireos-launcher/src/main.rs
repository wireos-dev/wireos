//! Runs the launcher service for the server at the other end of standard
//! input.

use viewwire_sdk::SceneGraphApp;
use wireos_launcher::service::{Processes, Service};
use wireos_launcher::{APPS, HOME_APPS, home_app_from_env};

const USAGE: &str = "\
Usage: wireos-launcher [--list-apps]

Without arguments, runs the launcher service for the host that passed a
Unix domain socket as standard input, as wireos-server does. The service
starts the home app, which is the home screen, and each app the user
opens.

  --list-apps   Print the program and the repository of each app in the
                registry, the home apps included, one app per line, and
                exit

The home app is the one WIREOS_HOME names: orchestrator, the default,
whose cards show made-up data and open no app, or launcher, the grid of
icons that opens the apps.

Apps are started from the directory in WIREOS_APPS_DIR, or the one this
program is in. Each is started in a sandbox made by bubblewrap (bwrap),
which must be installed; WIREOS_SANDBOX=none starts apps without one, and
is the default where there is no bubblewrap, on systems other than Linux.";

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--list-apps") => {
            for app in APPS.iter().chain(HOME_APPS.iter().copied()) {
                println!("{} {}", app.program, app.repository);
            }
            return;
        }
        Some("-h" | "--help") => {
            println!("{USAGE}");
            return;
        }
        Some(other) => {
            eprintln!("unknown argument {other}\n\n{USAGE}");
            std::process::exit(2);
        }
    }
    // Before anything is started: on a kernel that cannot start a program
    // as it must be started, say so once and stop.
    if let Err(error) = wireos_launcher::check_kernel() {
        eprintln!("wireos-launcher: {error}");
        std::process::exit(1);
    }
    let served = home_app_from_env().and_then(|home_app| {
        let start = Processes::from_env()?;
        let service: Box<dyn SceneGraphApp> = Box::new(Service::new(start, home_app));
        viewwire_sdk::serve::serve_on_stdin(service)
    });
    if let Err(error) = served {
        eprintln!("wireos-launcher: {error}");
        std::process::exit(1);
    }
}
