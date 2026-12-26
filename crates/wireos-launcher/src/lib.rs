//! The WireOS launcher service: the one process of each user that is
//! trusted.
//!
//! The service is a ViewWire app. The server starts one process of it for
//! each user and is its display. The service in turn starts the launcher
//! app, which is the home screen, and each app the user opens, each as a
//! process of its own in a sandbox; it is their display, validates what
//! they send, and places what they draw in its own scene graph, under a
//! bar that no app can draw on. It answers what an app asks of the system
//! over the app's system channel.

mod descriptors;
mod process;
mod registry;
mod sandbox;
pub mod service;
pub mod system_channel;

pub use descriptors::{KernelTooOld, Missing, check_kernel, only_standard_descriptors};
pub use process::ProcessLink;
pub use registry::{APPS, BACKGROUND_IMAGE, Face, LAUNCHER_APP, Permission, RegisteredApp};
pub use sandbox::{SANDBOX_VARIABLE, Sandbox};
