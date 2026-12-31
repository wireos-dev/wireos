//! The WireOS launcher service: the one process of each user that is
//! trusted.
//!
//! The service is a ViewWire app. The server starts one process of it for
//! each user and is its display. The service in turn starts the home
//! app, which is the home screen (the launcher app, or the orchestrator
//! if `WIREOS_HOME` names it), and each app the user opens, each as a
//! process of its own in a sandbox; it is their display, validates what
//! they send, and places what they draw in its own scene graph, under a
//! bar that no app can draw on. It answers what an app asks of the system
//! over the app's system channel.

pub mod agent;
mod app_output;
mod descriptors;
#[cfg(all(test, target_os = "linux"))]
mod generated_files_tests;
#[cfg(all(test, target_os = "linux"))]
mod generated_network_tests;
mod generator;
mod image;
mod limits;
#[cfg(all(test, target_os = "linux"))]
mod limits_tests;
pub mod net;
#[cfg(all(test, target_os = "linux"))]
mod privilege_tests;
mod process;
mod registry;
mod runtime_files;
mod sandbox;
mod seccomp;
#[cfg(all(test, target_os = "linux"))]
mod seccomp_tests;
pub mod service;
pub mod settings;
pub mod system_channel;

pub use descriptors::{KernelTooOld, Missing, check_kernel, only_standard_descriptors};
pub use image::{Image, Manifest};
pub use limits::{
    APP_CPU_MAX, APP_MEMORY_BYTES, APP_OPEN_FILES, APP_SWAP_BYTES, APP_TASKS, Cgroup, Cgroups,
    LIMITS_VARIABLE, Limits, Usage, app_rlimits,
};
pub use process::ProcessLink;
pub use registry::Kind;
pub use registry::{
    APPS, BACKGROUND_IMAGE, Face, HOME_APPS, HOME_VARIABLE, LAUNCHER_APP, ORCHESTRATOR_APP,
    Permission, RegisteredApp, SYSTEM_UI_APP, home_app_from_env,
};
pub use sandbox::{IMAGE_HOME_BYTES, SANDBOX_VARIABLE, Sandbox};
