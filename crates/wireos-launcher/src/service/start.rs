//! Starting the programs of the registry.

use std::io;
use std::path::PathBuf;
use std::process::Command;

use viewwire_sdk::{RemoteApp, SceneGraphApp};

use crate::image::Image;
use crate::limits::{Cgroups, Limits};
use crate::process::ProcessLink;
use crate::registry::{Kind, RegisteredApp, apps_dir, images_beside, images_dir};
use crate::sandbox::Sandbox;
use crate::system_channel::SystemLink;

/// An app that was started.
pub struct Started {
    /// What shows the app here.
    pub app: Box<dyn SceneGraphApp>,
    /// The service's end of the app's system channel, if the app's entry
    /// in the registry has a permission.
    pub system: Option<SystemLink>,
}

/// How the service starts an app. Tests start stand-ins.
pub trait Start: Send {
    /// Starts the app of `entry`.
    fn start(&mut self, entry: &RegisteredApp) -> io::Result<Started>;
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
}

impl Processes {
    /// Starts the programs in `dir`, and the images in `images` beside
    /// it, in `sandbox`, without limits.
    pub fn new(dir: PathBuf, sandbox: Sandbox) -> Processes {
        let images = images_beside(&dir);
        Processes {
            dir,
            images,
            sandbox,
            cgroups: None,
            started: 0,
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
            dir,
            sandbox: Sandbox::from_env()?,
            cgroups,
            started: 0,
        })
    }

    /// The command that starts the app of `entry` in the sandbox. An
    /// image whose manifest is not as expected starts nothing.
    fn command(&self, entry: &RegisteredApp) -> io::Result<Command> {
        match entry.kind {
            Kind::Program => self.sandbox.command(&self.dir.join(entry.program)),
            Kind::Image { port } => {
                let image = Image::find(&self.images, port)?;
                self.sandbox.image_command(&image)
            }
        }
    }
}

impl Start for Processes {
    /// An app whose entry has no permission gets no system channel: its
    /// descriptor 3 is closed.
    fn start(&mut self, entry: &RegisteredApp) -> io::Result<Started> {
        let mut command = self.command(entry)?;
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
            let link = ProcessLink::spawn_in(&mut command, cgroup).map_err(explain)?;
            let link = started(link);
            return Ok(Started {
                app: Box::new(RemoteApp::new(link)),
                system: None,
            });
        }
        let (link, system) =
            ProcessLink::spawn_with_system_channel_in(&command, cgroup).map_err(explain)?;
        let link = started(link);
        Ok(Started {
            app: Box::new(RemoteApp::new(link)),
            system: Some(system),
        })
    }
}

/// What is shown for an app that could not be started.
pub struct Nothing;

impl SceneGraphApp for Nothing {
    fn start(&mut self, _ui: &mut viewwire_sdk::SceneProxy) {}
}
