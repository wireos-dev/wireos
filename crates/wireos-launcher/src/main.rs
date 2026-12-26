//! Runs the launcher for the server at the other end of standard input.

use wireos_launcher::{APPS, LAUNCHER_APP, Launcher};

const USAGE: &str = "\
Usage: wireos-launcher [--list-apps]

Without arguments, runs the launcher for the host that passed a Unix domain
socket as standard input, as wireos-server does.

  --list-apps   Print the program and the repository of each app in the
                registry, the launcher app included, one app per line,
                and exit

Apps are started from the directory in WIREOS_APPS_DIR, or the one this
program is in. Each is started in a sandbox made by bubblewrap (bwrap),
which must be installed; WIREOS_SANDBOX=none starts apps without one, and
is the default where there is no bubblewrap, on systems other than Linux.";

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--list-apps") => {
            for app in APPS.iter().chain([&LAUNCHER_APP]) {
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
    if let Err(error) = viewwire_sdk::serve::serve_on_stdin(Launcher::with_processes()) {
        eprintln!("wireos-launcher: {error}");
        std::process::exit(1);
    }
}
