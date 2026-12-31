//! The slot of an app that the service starts first and never closes: a
//! resident app. There are two.
//!
//! - The home app's slot: the home screen, below everything else. The
//!   home app is the launcher app or the orchestrator, whichever
//!   `WIREOS_HOME` names; what is said of the launcher app here holds
//!   for either. The launcher app has the permission `apps`, so its
//!   system channel is kept here, beside what shows it; the
//!   orchestrator has no permission and so no channel.
//! - The system UI's slot, above everything else, which is hidden but
//!   while the system menu of the app in front is open. The system UI has the
//!   permission `systemUi`.
//!
//! Each is started like any app, in a sandbox. One that ends, or whose
//! system channel closes, is stopped and started again. One that keeps
//! ending is given up on: for the home app a plain message is shown in
//! its place, for the system UI nothing; an app that is open keeps
//! running.

use std::time::{Duration, Instant};

use viewwire_sdk::{
    Embedded, Font, HorizontalAlignment, LayerId, Props, Rect, SceneProxy, Text, hex,
};

use super::start::Start;
use crate::registry::RegisteredApp;
use crate::system_channel::SystemLink;

/// How many times a resident app is started again within
/// [`RESTART_WINDOW`] before the service gives up on it.
/// Both picked: enough to ride out a crash or two, and few enough that an
/// app that fails at once is given up on within seconds, not looped.
pub const MAX_RESTARTS: usize = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(10);

/// What is shown when the home app cannot be kept running.
pub const GIVEN_UP: &str = "The home screen cannot be started.";
/// The launcher app's light gray of a label.
const MESSAGE_COLOR: u32 = 0xc4cad4;
/// The size of that message: 17, the body text of iOS's Human Interface
/// Guidelines, as the bar's.
const MESSAGE_FONT_SIZE: f32 = 17.0;

/// The app while it runs.
struct Running {
    app: Embedded,
    system: Option<SystemLink>,
}

/// A resident app's slot, and the app in it.
pub struct Resident {
    slot: LayerId,
    frame: Rect,
    running: Option<Running>,
    /// When the app was started, within the last [`RESTART_WINDOW`].
    starts: Vec<Instant>,
    /// How many times the app was started.
    generation: usize,
    /// What is shown once the app is given up on, if anything.
    given_up: Option<&'static str>,
    /// Whether the app was given up on.
    gave_up: bool,
    /// The layer of the message, once it is shown.
    message: Option<LayerId>,
}

impl Resident {
    /// The home app's slot, with frame `frame`, the whole viewport, and
    /// no parent yet. Nothing runs in it until
    /// [`Resident::keep_running`]. It is
    /// filled with `color`, the color of the launcher app's entry, so
    /// that the screen is not blank while the launcher app starts.
    pub fn home(ui: &mut SceneProxy, frame: Rect, color: u32) -> Resident {
        let filled = Props::new().frame(frame).background_color(hex(color));
        Resident {
            slot: ui.create_layer(filled),
            frame,
            running: None,
            starts: Vec::new(),
            generation: 0,
            given_up: Some(GIVEN_UP),
            gave_up: false,
            message: None,
        }
    }

    /// The system UI's slot, with frame `frame`, the whole viewport, and
    /// no parent yet: empty, and hidden until [`Resident::show`]. A
    /// system UI that cannot be kept running is given up on with no
    /// message: there is then no system menu.
    pub fn system_ui(ui: &mut SceneProxy, frame: Rect) -> Resident {
        Resident {
            // Presses pass through what the system UI leaves empty, as
            // above the prompt field, to the app under it.
            slot: ui.create_layer(
                Props::new()
                    .frame(frame)
                    .opacity(0.0)
                    .pointer_transparent(true),
            ),
            frame,
            running: None,
            starts: Vec::new(),
            generation: 0,
            given_up: None,
            gave_up: false,
            message: None,
        }
    }

    /// Shows the slot, or hides it: a hidden layer is not drawn and not
    /// hit, so what is in it takes no press.
    pub fn show(&mut self, ui: &mut SceneProxy, shown: bool) {
        let opacity = if shown { 1.0 } else { 0.0 };
        ui.set(self.slot, Props::new().opacity(opacity));
    }

    /// How many times the app was started: a new number is a new
    /// process, which knows nothing of what the last one was told.
    pub fn generation(&self) -> usize {
        self.generation
    }

    /// The layer to put on the screen.
    pub fn layer(&self) -> LayerId {
        self.slot
    }

    /// The app, to pass events and ticks to, if it runs.
    pub fn app(&mut self) -> Option<&mut Embedded> {
        self.running.as_mut().map(|running| &mut running.app)
    }

    /// The app's system channel, if it runs and has one.
    pub fn system(&mut self) -> Option<&mut SystemLink> {
        self.running.as_mut()?.system.as_mut()
    }

    /// Whether the app runs and has a system channel, which is
    /// to be looked at for requests.
    pub fn has_system(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.system.is_some())
    }

    /// How often the app wants its tick, if it runs.
    pub fn tick_interval(&self) -> Option<Duration> {
        self.running.as_ref()?.app.tick_interval()
    }

    /// Gives the slot a new frame, and the app its viewport.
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

    /// Stops the app if it has ended or its system channel is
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
        while self.running.is_none() && !self.gave_up {
            let now = Instant::now();
            self.starts
                .retain(|&at| now.duration_since(at) < RESTART_WINDOW);
            if self.starts.len() > MAX_RESTARTS {
                eprintln!("{} is not started again", entry.name);
                self.give_up(ui);
                return;
            }
            self.starts.push(now);
            self.generation += 1;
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

    /// Shows the message in the slot, on the slot's color, if there is
    /// one.
    fn give_up(&mut self, ui: &mut SceneProxy) {
        self.gave_up = true;
        let Some(given_up) = self.given_up else {
            return;
        };
        let text = Text::new(given_up)
            .font(Font::new("sans-serif", MESSAGE_FONT_SIZE))
            .align(HorizontalAlignment::Center);
        let message = ui.create_layer(
            Props::new()
                .frame(self.frame)
                .text(text)
                .text_color(hex(MESSAGE_COLOR)),
        );
        ui.set_children(self.slot, &[message]);
        self.message = Some(message);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use viewwire_sdk::rect;

    use super::*;
    use crate::registry::LAUNCHER_APP;
    use crate::service::testing::{Display, StandIns};

    const FRAME: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    };

    struct Screen {
        display: Display,
        ui: SceneProxy,
        home: Resident,
        start: StandIns,
    }

    impl Screen {
        fn new() -> Screen {
            let mut ui = SceneProxy::new();
            let home = Resident::home(&mut ui, FRAME, LAUNCHER_APP.color);
            ui.set_root(home.layer());
            let (display, start) = (Display::new(), StandIns::default());
            let mut screen = Screen {
                display,
                ui,
                home,
                start,
            };
            screen.keep_running();
            screen
        }

        fn keep_running(&mut self) {
            self.home
                .keep_running(&mut self.ui, &mut self.start, &LAUNCHER_APP);
            self.display.apply(&mut self.ui);
        }

        /// How many times the launcher app was started.
        fn starts(&self) -> usize {
            self.start.of("launcher").len()
        }
    }

    #[test]
    fn the_launcher_app_runs_in_the_whole_viewport_with_a_system_channel() {
        let mut screen = Screen::new();
        let app = screen.start.of("launcher").remove(0);
        assert_eq!(app.log(), ["viewport 800 600"]);
        assert!(screen.home.system().is_some());
        screen
            .home
            .set_frame(&mut screen.ui, rect(0.0, 0.0, 1000.0, 700.0));
        assert_eq!(app.log()[1], "viewport 1000 700");
        // Nothing happens to one that runs.
        screen.keep_running();
        assert_eq!(screen.starts(), 1);
    }

    #[test]
    fn a_launcher_app_that_ends_or_closes_its_channel_is_started_again() {
        let mut screen = Screen::new();
        let layers = screen.ui.layer_count();
        screen.start.of("launcher")[0].end();
        screen.keep_running();
        assert_eq!(screen.starts(), 2);
        assert_eq!(screen.display.scene.layer_count(), layers, "one app's");

        // The new one closes its end of the channel.
        drop(screen.start.channel());
        assert_eq!(screen.home.system().unwrap().receive(), None);
        screen.keep_running();
        assert_eq!(screen.starts(), 3);
        // The service closes the channel: the app is stopped, and not
        // left running beside the next.
        let mut channel = screen.start.channel();
        let too_long = vec![b'x'; crate::system_channel::MAX_MESSAGE_LENGTH + 1];
        screen.home.system().unwrap().send(&too_long);
        assert!(channel.is_stopped());
        screen.keep_running();
        assert_eq!(screen.starts(), 4);
        assert_eq!(screen.display.scene.layer_count(), layers);
    }

    #[test]
    fn a_home_app_without_a_permission_has_no_channel_and_is_started_again_when_it_ends() {
        use crate::registry::ORCHESTRATOR_APP;
        let mut ui = SceneProxy::new();
        let mut home = Resident::home(&mut ui, FRAME, ORCHESTRATOR_APP.color);
        ui.set_root(home.layer());
        let mut start = StandIns::default();
        home.keep_running(&mut ui, &mut start, &ORCHESTRATOR_APP);
        assert!(home.app().is_some());
        assert!(home.system().is_none() && !home.has_system());
        // No closed channel is mistaken for its end.
        home.keep_running(&mut ui, &mut start, &ORCHESTRATOR_APP);
        assert_eq!(start.of("orchestrator").len(), 1);
        start.of("orchestrator")[0].end();
        home.keep_running(&mut ui, &mut start, &ORCHESTRATOR_APP);
        assert_eq!(start.of("orchestrator").len(), 2);
        assert!(start.of("launcher").is_empty());
        // One that keeps ending is given up on, as the launcher app is.
        for _ in 0..=MAX_RESTARTS {
            start.of("orchestrator").last().unwrap().end();
            home.keep_running(&mut ui, &mut start, &ORCHESTRATOR_APP);
        }
        assert_eq!(start.of("orchestrator").len(), 1 + MAX_RESTARTS);
        assert!(home.gave_up && home.app().is_none());
    }

    #[test]
    fn a_launcher_app_that_keeps_ending_is_given_up_on() {
        let mut screen = Screen::new();
        for _ in 0..MAX_RESTARTS {
            screen.start.of("launcher").last().unwrap().end();
            screen.keep_running();
        }
        assert_eq!(screen.starts(), 1 + MAX_RESTARTS);
        assert!(screen.display.find_text(GIVEN_UP).is_empty());
        screen.start.of("launcher").last().unwrap().end();
        screen.keep_running();
        assert_eq!(screen.starts(), 1 + MAX_RESTARTS, "not started again");
        assert_eq!(screen.display.find_text(GIVEN_UP), [(400.0, 300.0)]);
        assert!(screen.home.app().is_none() && screen.home.system().is_none());
        // The message follows the viewport, and stays.
        screen
            .home
            .set_frame(&mut screen.ui, rect(0.0, 0.0, 1000.0, 700.0));
        screen.keep_running();
        assert_eq!(screen.display.find_text(GIVEN_UP), [(500.0, 350.0)]);
    }

    #[test]
    fn a_launcher_app_that_cannot_be_started_is_given_up_on() {
        let mut ui = SceneProxy::new();
        let mut home = Resident::home(&mut ui, FRAME, LAUNCHER_APP.color);
        ui.set_root(home.layer());
        let mut start = StandIns::default();
        start.failing.store(true, Ordering::Relaxed);
        home.keep_running(&mut ui, &mut start, &LAUNCHER_APP);
        assert!(home.gave_up && home.app().is_none());
        // The slot has the launcher app's color, whatever is in it.
        let mut display = Display::new();
        display.apply(&mut ui);
        let filled = display.fills(LAUNCHER_APP.color);
        assert_eq!(filled, [[0.0, 0.0, FRAME.width, FRAME.height]]);
        assert_eq!(home.starts.len(), 1 + MAX_RESTARTS);
    }
}
