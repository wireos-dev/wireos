//! Starting the programs of the registry.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use viewwire_sdk::{RemoteApp, SceneGraphApp};

use crate::agent::{AgentLink, ModelConfig};
use crate::app_output;
use crate::generator::{AppLog, Step};
use crate::image::Image;
use crate::limits::{Cgroups, Limits};
use crate::net::FetcherLink;
use crate::process::ProcessLink;
use crate::registry::{
    Kind, RegisteredApp, apps_dir, generator_beside, generator_dir, images_beside, images_dir,
    settings_beside,
};
use crate::sandbox::{BuildStep, Sandbox};
use crate::seccomp::Profile;
use crate::settings::{self, Declaration, load};
use crate::system_channel::SystemLink;

/// The fetcher's program, in the directory of the programs.
pub const FETCHER_PROGRAM: &str = "wireos-fetcher";

/// The agent's program, in the directory of the programs.
pub const AGENT_PROGRAM: &str = "agent";

/// The Bun that a generated app runs on, in the generator's kit.
pub const GENERATED_RUNTIME: &str = "bin/bun";

/// An app that was started.
pub struct Started {
    /// What shows the app here.
    pub app: Box<dyn SceneGraphApp>,
    /// The service's end of the app's system channel, if the app's entry
    /// in the registry has a permission.
    pub system: Option<SystemLink>,
    /// What the app writes to its standard error, if it is kept: for an
    /// app a model generated.
    pub log: Option<AppLog>,
}

/// A file that an app is given in its sandbox, read-only: a port's
/// settings, as its adapter writes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenFile {
    /// Its path in the sandbox.
    pub inside: String,
    pub contents: String,
}

/// How the service starts an app. Tests start stand-ins.
pub trait Start: Send {
    /// Starts the app of `entry`.
    fn start(&mut self, entry: &RegisteredApp) -> io::Result<Started>;

    /// Starts the app of `entry`, giving it `files`.
    fn start_with(&mut self, entry: &RegisteredApp, files: &[GivenFile]) -> io::Result<Started> {
        let _ = files;
        self.start(entry)
    }

    /// The declarations of the settings of the apps of `registry`, and of
    /// the system, as the apps came: none, unless the apps are files.
    fn declarations(&self, registry: &[RegisteredApp]) -> Vec<Declaration> {
        let _ = registry;
        vec![settings::system_declaration()]
    }

    /// Starts the agent, and tells it the key and the model of `config`:
    /// none, unless the programs are files.
    fn start_agent(&mut self, config: &ModelConfig) -> io::Result<AgentLink> {
        let _ = config;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no agent is started here",
        ))
    }

    /// Starts the fetcher, which writes the pictures it fetches to
    /// `images`, served at the path `prefix` (design decision 35).
    fn start_fetcher(&mut self, images: Option<&Path>, prefix: &str) -> io::Result<FetcherLink> {
        let _ = (images, prefix);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no fetcher is started here",
        ))
    }

    /// Whether apps can be generated here: whether the generator's kit
    /// is there, and apps run in a sandbox.
    fn can_generate(&self) -> bool {
        false
    }

    /// The command of `step` of a generated app's build, of the sources
    /// in `src`, into `out`, in a sandbox and a cgroup with an app's
    /// limits: none, unless the programs are files.
    fn build_step(&mut self, src: &Path, out: &Path, step: BuildStep) -> io::Result<Step> {
        let _ = (src, out, step);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no app is built here",
        ))
    }
}

/// Starts each app as a process of its own, in a sandbox.
pub struct Processes {
    /// The directory the apps' programs are in.
    dir: PathBuf,
    /// The directory the apps' images are in.
    images: PathBuf,
    sandbox: Sandbox,
    /// Where each app gets a cgroup with its limits, unless apps run
    /// without limits.
    cgroups: Option<Cgroups>,
    /// The number of the next app's cgroup.
    started: u64,
    /// The directory of the apps' declarations of their settings.
    settings: PathBuf,
    /// Where the files given to apps are written, once one is.
    given: Option<GivenDir>,
    /// The generator's kit: its Bun and compiler, and the libraries a
    /// generated app is built with.
    generator: PathBuf,
    /// Whether apps can be generated, once it was looked at.
    can_generate: std::cell::OnceCell<bool>,
}

/// A directory of this value's own, which only its user can enter, for
/// the files given to apps, and the seccomp filters that bubblewrap
/// reads. It is removed with the value.
struct GivenDir {
    path: PathBuf,
    /// How many files were written.
    written: u64,
    /// The file of the filter of the ports, once it is written.
    filter: Option<PathBuf>,
}

impl GivenDir {
    fn new() -> io::Result<GivenDir> {
        use std::os::unix::fs::DirBuilderExt;
        use std::sync::atomic::{AtomicU64, Ordering};
        // Each has a number of its own in the process: the tests start
        // several services in one.
        static MADE: AtomicU64 = AtomicU64::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("wireos-launcher-{}-{made}", std::process::id());
        let path = std::env::temp_dir().join(name);
        // One left by an earlier process of the same ID.
        if path.exists() {
            std::fs::remove_dir_all(&path)?;
        }
        std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(GivenDir {
            path,
            written: 0,
            filter: None,
        })
    }

    /// Writes `file` under a name of its own, which the app keeps open
    /// for as long as it runs, however often another is written.
    fn write(&mut self, file: &GivenFile) -> io::Result<PathBuf> {
        use std::os::unix::fs::OpenOptionsExt;
        self.written += 1;
        let path = self.path.join(format!("{}.conf", self.written));
        let mut written = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o400)
            .open(&path)?;
        std::io::Write::write_all(&mut written, file.contents.as_bytes())?;
        Ok(path)
    }
}

impl GivenDir {
    /// The file of `profile`'s filter, written the first time it is
    /// asked for: it is the same for every app.
    fn filter(&mut self, profile: Profile) -> io::Result<PathBuf> {
        let Profile::Port = profile;
        match &self.filter {
            Some(path) => Ok(path.clone()),
            None => Ok(self.filter.insert(profile.write(&self.path)?).clone()),
        }
    }
}

impl Drop for GivenDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

impl Processes {
    /// Starts the programs in `dir`, and the images in `images` beside
    /// it, in `sandbox`, without limits.
    pub fn new(dir: PathBuf, sandbox: Sandbox) -> Processes {
        let images = images_beside(&dir);
        Processes {
            settings: settings_beside(&dir),
            generator: generator_beside(&dir),
            can_generate: std::cell::OnceCell::new(),
            dir,
            images,
            sandbox,
            cgroups: None,
            started: 0,
            given: None,
        }
    }

    /// Starts each app in a cgroup of its own in `cgroups`, with the
    /// limits of an app.
    pub fn limited(mut self, cgroups: Cgroups) -> Processes {
        self.cgroups = Some(cgroups);
        self
    }

    /// Starts the programs in `WIREOS_APPS_DIR`, or else in the directory
    /// of this program, and the images in `WIREOS_IMAGES_DIR`, or else in
    /// `images` beside that directory, in the sandbox that
    /// `WIREOS_SANDBOX` names, with the limits that `WIREOS_LIMITS`
    /// names. With limits, this process moves itself into the child
    /// `service` of the cgroup it was started in, and fails if that
    /// cgroup is not delegated to it.
    pub fn from_env() -> io::Result<Processes> {
        let dir = apps_dir()?;
        let cgroups = match Limits::from_env()? {
            Limits::Cgroup => Some(Cgroups::take("service")?),
            Limits::None => None,
        };
        Ok(Processes {
            images: images_dir(&dir),
            settings: settings_beside(&dir),
            generator: generator_dir(&dir),
            can_generate: std::cell::OnceCell::new(),
            dir,
            sandbox: Sandbox::from_env()?,
            cgroups,
            started: 0,
            given: None,
        })
    }

    /// The command that starts the app of `entry` in the sandbox. An
    /// image whose manifest is not as expected starts nothing.
    fn command(&mut self, entry: &RegisteredApp, files: &[GivenFile]) -> io::Result<Command> {
        match entry.kind {
            Kind::Program => self.sandbox.command(&self.dir.join(entry.program)),
            Kind::Generated { bundle } => self
                .sandbox
                .generated_command(&self.generator.join(GENERATED_RUNTIME), Path::new(bundle)),
            Kind::Image { port } => {
                let image = Image::find(&self.images, port)?;
                let given = match &mut self.given {
                    Some(given) => given,
                    None => self.given.insert(GivenDir::new()?),
                };
                let mut bound = Vec::with_capacity(files.len());
                for file in files {
                    bound.push((given.write(file)?, file.inside.clone()));
                }
                let filter = given.filter(Profile::Port)?;
                self.sandbox.image_command(&image, &bound, &filter)
            }
        }
    }
}

impl Start for Processes {
    fn start(&mut self, entry: &RegisteredApp) -> io::Result<Started> {
        self.start_with(entry, &[])
    }

    /// The declarations in the directory of settings beside the directory
    /// of apps, and in the images. One that is malformed is said in the
    /// log, and its app has none.
    fn declarations(&self, registry: &[RegisteredApp]) -> Vec<Declaration> {
        let mut declarations = vec![settings::system_declaration()];
        for entry in registry {
            let read = match entry.kind {
                Kind::Program => {
                    let path = self.settings.join(format!("{}.json", entry.program));
                    load::program(&path, entry.id())
                }
                // A generated app declares no settings.
                Kind::Generated { .. } => Ok(None),
                // An image that is not built has no settings, and does
                // not start; it is said when it is opened.
                Kind::Image { port } => match Image::find(&self.images, port) {
                    Ok(image) => load::image(&image.rootfs, entry.id()),
                    Err(_) => Ok(None),
                },
            };
            declarations.extend(load::logged(read));
        }
        declarations
    }

    /// The agent, `agent` in the directory of the programs, in a sandbox
    /// with the network, and in a cgroup with an app's limits.
    fn start_agent(&mut self, config: &ModelConfig) -> io::Result<AgentLink> {
        let mut command = self.sandbox.agent_command(&self.dir.join(AGENT_PROGRAM))?;
        let cgroup = match &self.cgroups {
            Some(cgroups) => {
                self.started += 1;
                Some(cgroups.create_app(&format!("agent-{}", self.started))?)
            }
            None => None,
        };
        AgentLink::spawn(&mut command, cgroup, config).map_err(|error| self.sandbox.explain(error))
    }

    /// The fetcher, `wireos-fetcher` in the directory of the programs,
    /// in a sandbox with a network, in a cgroup with an app's limits.
    fn start_fetcher(&mut self, images: Option<&Path>, prefix: &str) -> io::Result<FetcherLink> {
        let mut command =
            self.sandbox
                .fetcher_command(&self.dir.join(FETCHER_PROGRAM), images, prefix)?;
        let cgroup = match &self.cgroups {
            Some(cgroups) => {
                self.started += 1;
                Some(cgroups.create_app(&format!("fetcher-{}", self.started))?)
            }
            None => None,
        };
        FetcherLink::spawn(&mut command, cgroup).map_err(|error| self.sandbox.explain(error))
    }

    /// Asked on every frame, and so looked at once.
    fn can_generate(&self) -> bool {
        *self.can_generate.get_or_init(|| {
            self.sandbox == Sandbox::Bubblewrap
                && self.generator.join(GENERATED_RUNTIME).is_file()
                && self.generator.join("bin/tsc").is_file()
        })
    }

    /// The step in bubblewrap, with no network, in a cgroup with an
    /// app's limits.
    fn build_step(&mut self, src: &Path, out: &Path, step: BuildStep) -> io::Result<Step> {
        let command = self
            .sandbox
            .build_command(&self.generator, src, out, step)?;
        let cgroup = match &self.cgroups {
            Some(cgroups) => {
                self.started += 1;
                Some(cgroups.create_app(&format!("build-{}", self.started))?)
            }
            None => None,
        };
        let name = match step {
            BuildStep::TypeCheck => "tsc",
            BuildStep::Bundle => "bun build",
        };
        Ok(Step {
            name,
            command,
            cgroup,
        })
    }

    /// An app whose entry has no permission gets no system channel: its
    /// descriptor 3 is closed.
    fn start_with(&mut self, entry: &RegisteredApp, files: &[GivenFile]) -> io::Result<Started> {
        let mut command = self.command(entry, files)?;
        let cgroup = match &self.cgroups {
            Some(cgroups) => {
                self.started += 1;
                Some(cgroups.create_app(&format!("app-{}", self.started))?)
            }
            None => None,
        };
        let explain = |error| self.sandbox.explain(error);
        let how = match self.sandbox {
            Sandbox::Bubblewrap => "in bubblewrap",
            Sandbox::None => "without a sandbox",
        };
        let limits = if cgroup.is_some() {
            "with limits"
        } else {
            "without limits"
        };
        let name = format!("app {}", entry.name);
        let started = |link: ProcessLink| {
            eprintln!("{name} (process {}) started {how}, {limits}", link.id());
            link.named(&name)
        };
        if entry.permissions.is_empty() {
            // What the app writes goes to the log marked and limited, and
            // never as it is: see `app_output`.
            let output = app_output::capture(&name)?;
            command.stdout(output.try_clone()?).stderr(output);
            let link = ProcessLink::spawn_in(&mut command, cgroup).map_err(explain)?;
            let link = started(link);
            return Ok(Started {
                app: Box::new(RemoteApp::new(link)),
                system: None,
                log: None,
            });
        }
        // What a generated app writes is kept for the model to read, and
        // is not all passed to the log. What any app writes goes to the
        // log marked and limited, and never as it is: see `app_output`.
        let (log, stderr) = match entry.kind {
            Kind::Generated { .. } => {
                let (log, stderr) = AppLog::capture(&name)?;
                (Some(log), stderr)
            }
            _ => (None, app_output::capture(&name)?),
        };
        let (link, system) = ProcessLink::spawn_with_system_channel_logged_in(
            &command,
            cgroup,
            Some(Stdio::from(stderr)),
        )
        .map_err(explain)?;
        let link = started(link);
        Ok(Started {
            app: Box::new(RemoteApp::new(link)),
            system: Some(system),
            log,
        })
    }
}

/// What is shown for an app that could not be started.
pub struct Nothing;

impl SceneGraphApp for Nothing {
    fn start(&mut self, _ui: &mut viewwire_sdk::SceneProxy) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two services in one process, as in the tests, each keep their
    /// files: one that ends does not take the other's.
    #[test]
    fn each_has_a_directory_of_its_own_for_the_files_given_to_apps() {
        let file = GivenFile {
            inside: "/etc/app.conf".to_owned(),
            contents: "size = 15\n".to_owned(),
        };
        let mut first = GivenDir::new().unwrap();
        let mut second = GivenDir::new().unwrap();
        assert_ne!(first.path, second.path);
        let kept = first.write(&file).unwrap();
        second.write(&file).unwrap();
        let gone = second.path.clone();
        drop(second);
        assert!(!gone.exists());
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "size = 15\n");
    }
}
