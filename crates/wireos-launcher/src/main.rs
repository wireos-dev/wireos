//! Runs the launcher for the server at the other end of standard input.

use wireos_launcher::{APPS, Launcher};

const USAGE: &str = "\
Usage: wireos-launcher [--list-apps]

Without arguments, runs the launcher for the host that passed a Unix domain
socket as standard input, as wireos-server does.

  --list-apps   Print the program, repository, and revision of each app in
                the registry, one app per line, and exit

Apps are started from the directory in WIREOS_APPS_DIR, or the one this
program is in.";

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--list-apps") => {
            for app in APPS {
                println!("{} {} {}", app.program, app.repository, app.revision);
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
