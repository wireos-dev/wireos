//! The WireOS launcher: one user's home screen.
//!
//! A launcher is a ViewWire app. The server starts one process of it for
//! each user and is its display; the launcher in turn starts each app the
//! user opens as a process of its own, is that app's display, and places
//! what the app draws in its own scene graph.

mod launcher;
mod process;
mod sandbox;
pub mod system_channel;

pub use launcher::{APPS, BACKGROUND_IMAGE, LAUNCHER_APP, Launcher, Permission, RegisteredApp};
pub use process::ProcessLink;
pub use sandbox::{SANDBOX_VARIABLE, Sandbox};
