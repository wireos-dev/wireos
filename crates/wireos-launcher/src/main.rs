//! Runs the launcher service for the server at the other end of standard
//! input.

use viewwire_sdk::SceneGraphApp;
use wireos_launcher::agent::ModelConfig;
use wireos_launcher::service::{Processes, Service, Start, demo_from_env};
use wireos_launcher::settings::Settings;
use wireos_launcher::{APPS, HOME_APPS, Kind, SYSTEM_UI_APP, home_app_from_env};

const USAGE: &str = "\
Usage: wireos-launcher [--list-apps]

Without arguments, runs the launcher service for the host that passed a
Unix domain socket as standard input, as wireos-server does. The service
starts the home app, which is the home screen, and each app the user
opens.

  --list-apps   Print the name, the repository, and the kind of each
                app in the registry, the home apps and the system UI
                included, one app per line, and exit. The kind is program, for a program
                of that name in the directory of apps, or image, for a
                container image in the directory of images; after
                image comes the port it is the image of, as
                REPOSITORY/NAME, which is its place in that directory

The home app is the one WIREOS_HOME names: launcher, the default, the
grid of icons that opens the apps, or orchestrator, whose cards show
fake data and open no app.

WIREOS_MODEL_CONFIG names the file of the model's settings, TOML with
the OpenRouter key, api_key: an app with tools then has a prompt field
under it, which an agent, started from the program agent in the
directory of apps, answers. The file must be this user's, and readable
by this user alone; otherwise there is no model. Which model is asked
is a setting of the system's, chosen in the Settings app. For
experiments, WIREOS_OPENROUTER_MODEL names another, as OpenRouter's ID,
for the prompt field under an app and for writing apps alike.

WIREOS_DEMO=1 says the system runs as a public demo: as it starts, it
shows that no app's data is kept once the page is closed.

Apps are started from the directory in WIREOS_APPS_DIR, or the one this
program is in. An app that comes as a container image is started from
the directory in WIREOS_IMAGES_DIR, or from images beside the directory
of apps. Each is started in a sandbox made by bubblewrap (bwrap),
which must be installed; WIREOS_SANDBOX=none starts apps without one, and
is the default where there is no bubblewrap, on systems other than Linux.
An app in a container image cannot be started without a sandbox.

Each app runs in a cgroup of its own, with limits of memory, tasks, and
CPU time, beneath the cgroup this program is started in, which must be
delegated to it; wireos-server makes one for each launcher service.
Without such a cgroup this program does not start, unless
WIREOS_LIMITS=none says to run apps without limits.";

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--list-apps") => {
            let system = [&SYSTEM_UI_APP];
            for app in APPS.iter().chain(HOME_APPS.iter().copied()).chain(system) {
                let (program, repository) = (app.program, app.repository);
                match app.kind {
                    Kind::Program => println!("{program} {repository} program"),
                    Kind::Image { port } => println!("{program} {repository} image {port}"),
                    // None is compiled in: a model writes them as the
                    // system runs.
                    Kind::Generated { .. } => {}
                }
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
        // Kept in memory, for as long as the connection, until users log
        // in and have a file of their own.
        let settings = Settings::in_memory(start.declarations(APPS));
        let mut service = Service::new(start, home_app)
            .demo(demo_from_env())
            .settings(settings)
            .model(ModelConfig::from_env());
        if let Some((dir, url)) = wireos_launcher::net::session_files_from_env() {
            service = service.session_files(dir, url);
        }
        let service: Box<dyn SceneGraphApp> = Box::new(service);
        viewwire_sdk::serve::serve_on_stdin(service)
    });
    if let Err(error) = served {
        eprintln!("wireos-launcher: {error}");
        std::process::exit(1);
    }
}
