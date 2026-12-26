//! The launcher app's slot: the home screen, below everything else.
//!
//! The service starts the launcher app first, like any app, in a sandbox,
//! and never closes it. It is the one app with the permission `apps`, so
//! its system channel is kept here, beside what shows it.
//!
//! A launcher app that ends, or whose system channel closes, is stopped
//! and started again. One that keeps ending is given up on, and a plain
//! message is shown in its place; an app that is open keeps running.

use std::time::{Duration, Instant};

use viewwire_sdk::{
    Embedded, Font, HorizontalAlignment, LayerId, Props, Rect, SceneProxy, Text, hex,
};

use super::start::Start;
use crate::registry::RegisteredApp;
use crate::system_channel::SystemLink;

/// How many times the launcher app is started again within
/// [`RESTART_WINDOW`] before the service gives up on it.
pub const MAX_RESTARTS: usize = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(10);

/// What is shown when the launcher app cannot be kept running.
pub const GIVEN_UP: &str = "The home screen cannot be started.";
const MESSAGE_BACKGROUND: u32 = 0x161a21;
const MESSAGE_COLOR: u32 = 0xc4cad4;

/// The launcher app while it runs.
struct Running {
    app: Embedded,
    system: Option<SystemLink>,
}

/// The launcher app's slot, and the launcher app in it.
pub struct Home {
    slot: LayerId,
    frame: Rect,
    running: Option<Running>,
    /// When the launcher app was started, within the last
    /// [`RESTART_WINDOW`].
    starts: Vec<Instant>,
    /// The message shown once the launcher app is given up on.
    message: Option<LayerId>,
}

impl Home {
    /// The slot, with frame `frame`, the whole viewport, and no parent
    /// yet. Nothing runs in it until [`Home::keep_running`].
    pub fn new(ui: &mut SceneProxy, frame: Rect) -> Home {
        Home {
            slot: ui.create_layer(Props::new().frame(frame)),
            frame,
            running: None,
            starts: Vec::new(),
            message: None,
        }
    }

    /// The layer to put on the screen.
    pub fn layer(&self) -> LayerId {
        self.slot
    }

    /// The launcher app, to pass events and ticks to, if it runs.
    pub fn app(&mut self) -> Option<&mut Embedded> {
        self.running.as_mut().map(|running| &mut running.app)
    }

    /// The launcher app's system channel, if it runs and has one.
    pub fn system(&mut self) -> Option<&mut SystemLink> {
        self.running.as_mut()?.system.as_mut()
    }

    /// Gives the slot a new frame, and the launcher app its viewport.
    pub fn set_frame(&mut self, ui: &mut SceneProxy, frame: Rect) {
        self.frame = frame;
        ui.set(self.slot, Props::new().frame(frame));
        if let Some(message) = self.message {
            ui.set(message, Props::new().frame(frame));
        }
        if let Some(app) = self.app() {
            app.set_frame(ui, frame);
        }
    }

    /// Stops the launcher app if it has ended or its system channel is
    /// closed, whichever end closed it, and starts the app of `entry`
    /// with `start` if none runs, unless it was given up on.
    pub fn keep_running(
        &mut self,
        ui: &mut SceneProxy,
        start: &mut dyn Start,
        entry: &RegisteredApp,
    ) {
        let ended = |running: &Running| {
            let closed = running.system.as_ref().is_some_and(SystemLink::is_closed);
            running.app.finished() || closed
        };
        if let Some(running) = self.running.take_if(|running| ended(running)) {
            eprintln!("{} ended, or closed its system channel", entry.name);
            // Dropping what showed it stops its process.
            running.app.stop(ui);
        }
        while self.running.is_none() && self.message.is_none() {
            let now = Instant::now();
            self.starts
                .retain(|&at| now.duration_since(at) < RESTART_WINDOW);
            if self.starts.len() > MAX_RESTARTS {
                eprintln!("{} is not started again", entry.name);
                self.give_up(ui);
                return;
            }
            self.starts.push(now);
            match start.start(entry) {
                Ok(started) => {
                    let app = Embedded::start(started.app, ui, self.slot, self.frame);
                    let system = started.system;
                    self.running = Some(Running { app, system });
                }
                Err(error) => eprintln!("cannot start {}: {error}", entry.name),
            }
        }
    }

    /// Shows the message in the slot.
    fn give_up(&mut self, ui: &mut SceneProxy) {
        let text = Text::new(GIVEN_UP)
            .font(Font::new("sans-serif", 17.0))
            .align(HorizontalAlignment::Center);
        let message = ui.create_layer(
            Props::new()
                .frame(self.frame)
                .background_color(hex(MESSAGE_BACKGROUND))
                .text(text)
                .text_color(hex(MESSAGE_COLOR)),
        );
        ui.set_children(self.slot, &[message]);
        self.message = Some(message);
    }
}
