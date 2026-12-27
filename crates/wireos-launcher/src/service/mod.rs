//! The launcher service's screen, written with layers.
//!
//! The service draws what no app may draw on, bottom to top:
//!
//! 1. The home app's slot, the whole viewport. The home app is the home
//!    screen, the orchestrator or the launcher app, whichever
//!    `WIREOS_HOME` names; the service starts it first and never closes
//!    it.
//! 2. The copy of an app's icon, which grows with an opening app and
//!    shrinks with a closing one, so that the icon's color fills the
//!    space while the app fades in or out.
//! 3. The slot of the app that is open, below the bar.
//! 4. The bar, with the app's name and the Home button.
//!
//! The launcher app asks for an app over the system channel, and says
//! where the app's icon is; see `docs/system-channel.md`. The
//! orchestrator has no system channel: with it as the home app nothing
//! is asked, no event is sent, and the copy, the slot, and the bar are
//! never used.
//!
//! Keys go to the app in front and to no other: the open app, or the
//! home app while none is open. An app only asks for the keyboard focus;
//! the service gives it to the app in front, and takes it from an app as
//! soon as it starts closing.
//!
//! Every app sees the display's capabilities: an app's process is sent
//! them when it starts, and every running app when they change. The size
//! of a text goes to the app whose layer it is, and to no other, as a
//! gesture does.

use std::time::{Duration, Instant};

use viewwire_sdk::{
    CubicBezier, Embedded, GestureEvent, KeyEvent, LayerId, PointerEvent, PointerPhase, Props,
    Rect, SceneGraphApp, SceneProxy, TextSizeEvent, Transform, rect,
};

use crate::registry::{APPS, Permission, RegisteredApp};
use crate::system_channel::{Action, Apps, answer};
use pointers::{Pointers, Target};

mod bar;
mod capabilities_log;
mod home;
mod icon_copy;
mod pointers;
mod slot;
mod start;
#[cfg(test)]
mod testing;

pub use bar::Bar;
pub use home::{GIVEN_UP, Home, MAX_RESTARTS};
pub use icon_copy::IconCopy;
pub use slot::AppSlot;
pub use start::{Nothing, Processes, Start, Started};

/// The height of the bar above an open app.
pub const BAR_HEIGHT: f32 = 48.0;
/// How long an app takes to grow out of its icon, and to shrink back
/// into it. The launcher app moves the home screen in the same time.
pub const OPEN_MS: u32 = 420;
pub const CLOSE_MS: u32 = 360;
/// Fast at first and settling gently, like something thrown into place.
const ZOOM_EASING: CubicBezier = CubicBezier {
    x1: 0.2,
    y1: 0.9,
    x2: 0.3,
    y2: 1.0,
};
/// Opacity of an icon on the home screen, which the copy of one has when
/// it lies over it.
const ICON_OPACITY: f32 = 0.8;
/// Opacity of a pressed button, as a fraction of its usual opacity.
const PRESSED_OPACITY: f32 = 0.6;

/// Where apps run: below the bar, in a viewport `width` by `height`.
pub fn slot_frame((width, height): (f32, f32)) -> Rect {
    rect(0.0, BAR_HEIGHT, width, (height - BAR_HEIGHT).max(0.0))
}

/// The transform that shrinks a layer with frame `from` onto `to`.
pub fn fit(from: Rect, to: Rect) -> Transform {
    // Displays reject infinite scales, so an empty slot is treated as tiny.
    let (width, height) = (from.width.max(1.0), from.height.max(1.0));
    Transform::new()
        .scale(to.width / width, to.height / height)
        .translate(
            to.x + to.width / 2.0 - (from.x + width / 2.0),
            to.y + to.height / 2.0 - (from.y + height / 2.0),
            0.0,
        )
}

/// How often the service looks for requests on the system channel, and
/// whether a closing app is gone: as often as a remote app's messages
/// are looked for.
const POLL_INTERVAL: Duration = Duration::from_millis(8);

/// How many requests of the launcher app are answered in one pass. The
/// rest wait for the next, a few milliseconds later, so that an app that
/// keeps sending does not keep the service from its apps and its input.
pub const MAX_REQUESTS_PER_PASS: usize = 32;

/// The service's own layers.
struct Screen {
    root: LayerId,
    home: Home,
    copy: IconCopy,
    bar: Bar,
}

/// The app in the slot.
struct Open {
    /// Which entry of the registry it is.
    index: usize,
    /// Where its icon is, as the launcher app said.
    icon: Rect,
    slot: AppSlot,
    /// How many apps had been opened when it opened, counting it.
    opening: u64,
    /// When it is removed, if it is shrinking back into its icon. The
    /// display does not report finished animations, so this is the
    /// service's own estimate.
    closes_at: Option<Instant>,
}

/// The launcher service's screen, as a ViewWire app: to the server it is
/// the one app of its user, and to the launcher app and to each app it
/// starts, it is the display.
pub struct Service {
    start: Box<dyn Start>,
    /// The apps a user can open.
    registry: &'static [RegisteredApp],
    /// The launcher app's entry.
    launcher_app: &'static RegisteredApp,
    /// Which app is open, as the launcher app is told.
    apps: Apps,
    /// The layers, once started.
    screen: Option<Screen>,
    open: Option<Open>,
    /// How many apps have been opened.
    openings: u64,
    pointers: Pointers,
}

impl Service {
    /// A service that starts `home_app`, which is the home screen, and
    /// the apps of the registry with `start`.
    pub fn new(start: impl Start + 'static, home_app: &'static RegisteredApp) -> Service {
        Service::of(start, APPS, home_app)
    }

    /// A service for the apps of `registry`, whose home screen is the app
    /// of `launcher_app`.
    pub fn of(
        start: impl Start + 'static,
        registry: &'static [RegisteredApp],
        launcher_app: &'static RegisteredApp,
    ) -> Service {
        Service {
            start: Box::new(start),
            registry,
            launcher_app,
            apps: Apps::new(registry),
            screen: None,
            open: None,
            openings: 0,
            pointers: Pointers::default(),
        }
    }

    /// Lets a closing app be removed now, as if its animation had ended.
    #[cfg(test)]
    fn finish_closing(&mut self) {
        if let Some(at) = self.open.as_mut().and_then(|open| open.closes_at.as_mut()) {
            *at = Instant::now();
        }
    }

    fn screen(&mut self) -> &mut Screen {
        self.screen.as_mut().expect("started")
    }

    /// Puts the service's layers on the screen, with the open app's slot
    /// between the copy of its icon and the bar.
    fn arrange(&mut self, ui: &mut SceneProxy) {
        let slot = self.open.as_ref().map(|open| open.slot.layer());
        let screen = self.screen();
        let below = [screen.home.layer(), screen.copy.layer()];
        let layers: Vec<LayerId> = below
            .into_iter()
            .chain(slot)
            .chain([screen.bar.layer()])
            .collect();
        ui.set_children(screen.root, &layers);
    }

    /// Sends `response` to the launcher app, which asked.
    fn respond(&mut self, response: &[u8]) {
        if let Some(system) = self.screen().home.system() {
            system.send(response);
        }
    }

    /// Sends `event`, of the area `permission` is for, to the launcher
    /// app if its entry has that permission: an app gets the events of
    /// the areas it has, and no others. Every event is sent here.
    fn send_event(&mut self, permission: Permission, event: &[u8]) {
        if self.launcher_app.permissions.contains(&permission) {
            self.respond(event);
        }
    }

    /// Starts app `index` of the registry in the slot, growing out of
    /// `icon`. An app still in the slot, which is closing, goes at once:
    /// the slot holds one app.
    fn open(&mut self, ui: &mut SceneProxy, index: usize, icon: Rect) {
        if let Some(closing) = self.open.take() {
            closing.slot.remove(ui);
        }
        let entry = &self.registry[index];
        let app = match self.start.start(entry) {
            // No app a user can open has a permission yet, so the system
            // channel of one is not looked at: only the launcher app's.
            Ok(started) => started.app,
            Err(error) => {
                eprintln!("cannot start {}: {error}", entry.name);
                Box::new(Nothing)
            }
        };
        let frame = slot_frame(ui.viewport());
        let slot = AppSlot::open(ui, app, frame, icon);
        let screen = self.screen();
        screen.copy.grow(ui, entry, icon, frame);
        screen.bar.show(ui, entry.name);
        self.openings += 1;
        self.open = Some(Open {
            index,
            icon,
            slot,
            opening: self.openings,
            closes_at: None,
        });
        self.arrange(ui);
    }

    /// Starts shrinking the open app back into its icon, if one is open,
    /// and tells the launcher app.
    fn close(&mut self, ui: &mut SceneProxy) {
        let Some(event) = self.apps.closing() else {
            return;
        };
        let frame = slot_frame(ui.viewport());
        let entry = self.registry;
        let (Some(open), Some(screen)) = (&mut self.open, &mut self.screen) else {
            return;
        };
        open.slot.close(ui, frame, open.icon);
        open.closes_at = Some(Instant::now() + Duration::from_millis(CLOSE_MS.into()));
        screen.copy.shrink(ui, &entry[open.index], open.icon, frame);
        screen.bar.hide(ui);
        self.send_event(Permission::Apps, &event);
    }

    /// Opens the closing app again, out of its icon, and tells the
    /// launcher app: the user pressed the copy of the icon, which lies
    /// over the icon until the app is removed.
    fn reopen(&mut self, ui: &mut SceneProxy) {
        let Some(event) = self.apps.reopened() else {
            return;
        };
        self.send_event(Permission::Apps, &event);
        if let Some((index, icon)) = self.open.as_ref().map(|open| (open.index, open.icon)) {
            self.open(ui, index, icon);
        }
    }

    /// Removes the closing app, which has shrunk back into its icon, and
    /// tells the launcher app.
    fn closed(&mut self, ui: &mut SceneProxy) {
        let Some(event) = self.apps.closed() else {
            return;
        };
        if let Some(open) = self.open.take() {
            open.slot.remove(ui);
        }
        self.screen().copy.hide(ui);
        self.arrange(ui);
        self.send_event(Permission::Apps, &event);
    }

    /// The icon of the app in the slot is at `icon` now: a closing app
    /// shrinks onto it there.
    fn set_icon(&mut self, ui: &mut SceneProxy, icon: Rect) {
        let frame = slot_frame(ui.viewport());
        let (Some(open), Some(screen)) = (&mut self.open, &mut self.screen) else {
            return;
        };
        open.icon = icon;
        if open.closes_at.is_some() {
            open.slot.shrink_to(ui, frame, icon);
            screen.copy.shrink_to(ui, icon);
        }
    }

    /// The part of the screen that `layer`, which the display found
    /// under a pointer, belongs to. What is not the service's own or the
    /// open app's is the launcher app's.
    fn target(&self, ui: &SceneProxy, layer: Option<LayerId>) -> Target {
        let (Some(layer), Some(screen)) = (layer, &self.screen) else {
            return Target::Home;
        };
        let within = |part: LayerId| ui.is_within(layer, part);
        match &self.open {
            _ if within(screen.bar.layer()) => Target::Bar,
            _ if within(screen.copy.layer()) => Target::Copy,
            Some(open) if within(open.slot.layer()) => Target::App(open.opening),
            _ => Target::Home,
        }
    }

    /// Passes `event` to the part `target`.
    fn deliver(&mut self, ui: &mut SceneProxy, target: Target, event: &PointerEvent) {
        let screen = self.screen.as_mut().expect("started");
        match target {
            Target::Bar => {
                if screen.bar.pointer(ui, event) {
                    self.close(ui);
                }
            }
            Target::Copy => {
                if screen.copy.pointer(ui, event) {
                    self.reopen(ui);
                }
            }
            Target::App(opening) => {
                if let Some(open) = self.open.as_mut().filter(|open| open.opening == opening) {
                    open.slot.app().pointer(ui, event);
                }
            }
            Target::Home => {
                if let Some(app) = screen.home.app() {
                    app.pointer(ui, event);
                }
            }
        }
    }

    /// Answers the requests that have arrived from the launcher app, at
    /// most [`MAX_REQUESTS_PER_PASS`] of them, and does what they asked
    /// for.
    fn answer_requests(&mut self, ui: &mut SceneProxy) {
        let permissions = self.launcher_app.permissions;
        for _ in 0..MAX_REQUESTS_PER_PASS {
            let Some(system) = self.screen().home.system() else {
                return;
            };
            let Some(request) = system.receive() else {
                return;
            };
            let apps = &mut self.apps;
            let answer = answer(permissions, &request, |_, action, params| {
                apps.handle(action, params)
            });
            self.respond(&answer.response);
            // Only the area `apps` has events.
            for event in &answer.events {
                self.send_event(Permission::Apps, event);
            }
            match answer.action {
                Some(Action::Open { index, icon }) => self.open(ui, index, icon),
                Some(Action::SetIcon { icon, .. }) => self.set_icon(ui, icon),
                // The other areas are not answered on this channel.
                _ => {}
            }
        }
    }

    /// The app in front, which the user types into: the open app, or
    /// with none open the home app. An app that is closing is not in
    /// front, and neither is the home app under it, which is covered
    /// until the closing app is removed.
    fn front(&mut self) -> Option<&mut Embedded> {
        match &mut self.open {
            Some(open) if open.closes_at.is_some() => None,
            Some(open) => Some(open.slot.app()),
            None => self.screen.as_mut()?.home.app(),
        }
    }

    /// Starts the launcher app if it does not run, or has ended.
    fn keep_home_running(&mut self, ui: &mut SceneProxy) {
        let (start, entry) = (&mut *self.start, self.launcher_app);
        let screen = self.screen.as_mut().expect("started");
        screen.home.keep_running(ui, start, entry);
    }

    /// What every call ends with, so that nothing waits for input: keeps
    /// the launcher app running, answers its requests, and closes an app
    /// that ended or removes one that has closed. Then the keyboard focus
    /// is where the app in front asks for it, or nowhere: the display
    /// sends keys only while a layer has it.
    fn settle(&mut self, ui: &mut SceneProxy) {
        self.keep_home_running(ui);
        self.answer_requests(ui);
        // A request can be what closes the channel.
        self.keep_home_running(ui);
        if self.open.as_mut().is_some_and(|open| open.slot.has_ended()) {
            // An app whose process exits closes like Home.
            self.close(ui);
        }
        let closes_at = self.open.as_ref().and_then(|open| open.closes_at);
        if closes_at.is_some_and(|at| Instant::now() >= at) {
            self.closed(ui);
        }
        let wanted = self.front().and_then(|app| app.keyboard_focus(ui));
        ui.set_keyboard_focus(wanted);
    }
}

impl SceneGraphApp for Service {
    fn start(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        let whole = rect(0.0, 0.0, width, height);
        let root = ui.create_layer(Props::new().frame(whole));
        let home = Home::new(ui, whole, self.launcher_app.color);
        let copy = IconCopy::new(ui);
        let bar = Bar::new(ui, width);
        ui.set_root(root);
        self.screen = Some(Screen {
            root,
            home,
            copy,
            bar,
        });
        self.arrange(ui);
        self.settle(ui);
    }

    fn viewport_changed(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        let whole = rect(0.0, 0.0, width, height);
        let frame = slot_frame((width, height));
        let screen = self.screen.as_mut().expect("started");
        ui.set(screen.root, Props::new().frame(whole));
        screen.home.set_frame(ui, whole);
        screen.bar.resize(ui, width);
        if let Some(open) = &mut self.open {
            open.slot.set_frame(ui, frame);
            if open.closes_at.is_some() {
                // It shrinks from where the slot is now.
                open.slot.shrink_to(ui, frame, open.icon);
            }
        }
        self.settle(ui);
    }

    /// They are written to the server's log, and every running app is
    /// told, the home app and the open one, even one that is closing; an app started later is sent them as it
    /// starts, by the `RemoteApp` that stands in for it.
    fn capabilities_changed(&mut self, ui: &mut SceneProxy) {
        if let Some(capabilities) = ui.capabilities() {
            eprintln!(
                "launcher service {}: display: {}",
                std::process::id(),
                capabilities_log::describe(capabilities)
            );
        }
        if let Some(app) = self.screen().home.app() {
            app.capabilities_changed(ui);
        }
        if let Some(open) = &mut self.open {
            open.slot.app().capabilities_changed(ui);
        }
        self.settle(ui);
    }

    fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        let hit = self.target(ui, event.layer);
        let (target, left) = self.pointers.route(event, hit);
        if let Some(left) = left {
            // An app is told when a pointer that hovered over it is
            // gone, as it is when one leaves the screen.
            let leave = PointerEvent {
                phase: PointerPhase::Leave,
                layer: None,
                ..*event
            };
            self.deliver(ui, left, &leave);
        }
        self.deliver(ui, target, event);
        self.settle(ui);
    }

    fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) {
        let taken = self
            .open
            .as_mut()
            .is_some_and(|open| open.slot.app().gesture(ui, event));
        if !taken && let Some(app) = self.screen().home.app() {
            app.gesture(ui, event);
        }
        self.settle(ui);
    }

    /// A key is the app's in front, if the layer it names is that app's:
    /// the display may still name the layer of an app that has just
    /// lost the focus.
    fn key(&mut self, ui: &mut SceneProxy, event: &KeyEvent) {
        if let Some(app) = self.front() {
            app.key(ui, event);
        }
        self.settle(ui);
    }

    /// A text's size is the app's whose layer it is: `Embedded` passes
    /// it on only for one of the app's own layers.
    fn text_size(&mut self, ui: &mut SceneProxy, event: &TextSizeEvent) {
        let taken = self
            .open
            .as_mut()
            .is_some_and(|open| open.slot.app().text_size(ui, event));
        if !taken && let Some(app) = self.screen().home.app() {
            app.text_size(ui, event);
        }
        self.settle(ui);
    }

    fn tick_interval(&self) -> Option<Duration> {
        let screen = self.screen.as_ref()?;
        let waiting = screen.home.has_system() || self.open.is_some();
        [
            screen.home.tick_interval(),
            self.open
                .as_ref()
                .and_then(|open| open.slot.tick_interval()),
            waiting.then_some(POLL_INTERVAL),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn tick(&mut self, ui: &mut SceneProxy) {
        if let Some(app) = self.screen().home.app() {
            app.tick(ui);
        }
        if let Some(open) = &mut self.open {
            open.slot.app().tick(ui);
        }
        self.settle(ui);
    }
}

#[cfg(test)]
mod channel_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod process_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod fit_tests {
    use viewwire_sdk::{Props, SceneProxy};

    use super::testing::Display;
    use super::*;

    #[test]
    fn fit_shrinks_one_rectangle_onto_another() {
        let mut ui = SceneProxy::new();
        let from = rect(0.0, 48.0, 800.0, 552.0);
        let to = rect(61.6, 61.6, 88.0, 88.0);
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
        let layer = ui.create_layer(Props::new().frame(from).transform(fit(from, to)));
        ui.set_children(root, &[layer]);
        ui.set_root(root);
        let mut display = Display::new();
        display.apply(&mut ui);
        let hit = |x, y| display.hit(x, y) == Some(layer);
        assert!(hit(to.x + 1.0, to.y + 1.0));
        assert!(hit(to.x + to.width - 1.0, to.y + to.height - 1.0));
        assert!(!hit(to.x - 1.0, to.y + 1.0));
        assert!(!hit(to.x + to.width + 1.0, to.y + to.height - 1.0));
    }
}
