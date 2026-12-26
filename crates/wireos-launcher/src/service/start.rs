//! Starting the programs of the registry.

use std::io;
use std::path::PathBuf;

use viewwire_sdk::{RemoteApp, SceneGraphApp};

use crate::process::ProcessLink;
use crate::registry::{RegisteredApp, apps_dir};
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
    sandbox: Sandbox,
}

impl Processes {
    /// Starts the programs in `dir` in `sandbox`.
    pub fn new(dir: PathBuf, sandbox: Sandbox) -> Processes {
        Processes { dir, sandbox }
    }

    /// Starts the programs in `WIREOS_APPS_DIR`, or else in the directory
    /// of this program, in the sandbox that `WIREOS_SANDBOX` names.
    pub fn from_env() -> io::Result<Processes> {
        Ok(Processes::new(apps_dir()?, Sandbox::from_env()?))
    }
}

impl Start for Processes {
    /// An app whose entry has no permission gets no system channel: its
    /// descriptor 3 is closed.
    fn start(&mut self, entry: &RegisteredApp) -> io::Result<Started> {
        let mut command = self.sandbox.command(&self.dir.join(entry.program))?;
        let explain = |error| self.sandbox.explain(error);
        if entry.permissions.is_empty() {
            let link = ProcessLink::spawn(&mut command).map_err(explain)?;
            return Ok(Started {
                app: Box::new(RemoteApp::new(link)),
                system: None,
            });
        }
        let (link, system) = ProcessLink::spawn_with_system_channel(&command).map_err(explain)?;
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
