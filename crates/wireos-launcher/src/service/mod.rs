//! The launcher service's screen, written with layers.
//!
//! The service draws what no app may draw on, bottom to top:
//!
//! 1. The home app's slot, the whole viewport. The home app is the home
//!    screen, the launcher app or the orchestrator, whichever
//!    `WIREOS_HOME` names; the service starts it first and never closes
//!    it.
//! 2. The copy of an app's icon, which grows with an opening app and
//!    shrinks with a closing one, so that the icon's color fills the
//!    space while the app fades in or out.
//! 3. The slot of the app that is open, below the bar.
//! 4. The bar, with the app's name, the Home button, and the menu button
//!    of an app that has a system menu.
//! 5. The system UI's slot, the whole viewport, which is shown only
//!    while the system menu of the app in front is open. The system UI draws
//!    the system menu; the service decides when it shows, so that no app can
//!    draw over the system menu or open it.
//!
//! The launcher app asks for an app over the system channel, and says
//! where the app's icon is; see `docs/system-channel.md`. The
//! orchestrator has no system channel: with it as the home app nothing
//! is asked, no event is sent, and the copy, the slot, and the bar are
//! never used.
//!
//! An app with the permission `menu` sets its system menu over its system
//! channel. The service keeps it, shows the menu button for it, and
//! passes it to the system UI when the button is tapped; the system UI
//! says which item the user picked, and the service checks that it is an
//! item of that system menu before it tells the app. The system UI never talks
//! to an app.
//!
//! Keys go to the app in front and to no other: the system UI while the
//! system menu is open, else the open app, or the home app while none is
//! open. An app only asks for the keyboard focus; the service gives it to
//! the app in front, and takes it from an app as soon as it starts closing.
//! Wheels go where keys go, and only over a layer of that app's that asked
//! for them.
//!
//! Every app sees the display's capabilities: an app's process is sent
//! them when it starts, and every running app when they change. The size
//! of a text goes to the app whose layer it is, and to no other, as a
//! gesture does.

use std::cell::Cell;
use std::time::{Duration, Instant};

use viewwire_sdk::{
    CubicBezier, Embedded, GestureEvent, KeyEvent, KeyPhase, LayerId, PointerEvent, PointerPhase,
    Props, Rect, SceneGraphApp, SceneProxy, ShortcutModifier, TextFieldEvent, TextSizeEvent,
    Transform, WheelEvent, rect,
};

use crate::agent::{AgentLink, ApiKey, ModelConfig, Prompts, State};
use crate::generator::Generator;
use crate::registry::{APPS, Permission, RegisteredApp, SYSTEM_UI_APP};
use crate::settings::{Change, Settings, system_declaration};
use crate::system_channel::menu::{self, Menu};
use crate::system_channel::tools::{self, Relay, ToolApp};
use crate::system_channel::{
    Action, Apps, SystemLink, answer, no_such_method, settings, system_ui,
};
use bar::{Tapped, menu_button_frame};
use notice::Notice;
pub use notice::demo_from_env;
use pointers::{Pointers, Target};

mod bar;
mod capabilities_log;
#[cfg(test)]
mod fake_openrouter;
mod generate;
mod icon_copy;
mod net;
mod notice;
mod pointers;
mod prompt;
mod resident;
mod slot;
mod start;
#[cfg(test)]
mod testing;

pub use bar::Bar;
pub use icon_copy::IconCopy;
pub use resident::{GIVEN_UP, MAX_RESTARTS, Resident};
pub use slot::AppSlot;
pub use start::{GivenFile, Nothing, Processes, Start, Started};

/// The height of the bar above an open app, in logical pixels: picked a
/// little above Apple's least tap target of 44 points, for its buttons.
pub const BAR_HEIGHT: f32 = 48.0;
/// How long an app takes to grow out of its icon, and to shrink back
/// into it. The launcher app moves the home screen in the same time.
/// Picked for the feel, near iOS's opening of an app, a little under
/// half a second, and closing a little faster than opening, as there.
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
/// it lies over it: the launcher app's `ICON_OPACITY`.
const ICON_OPACITY: f32 = 0.8;
/// Opacity of a pressed button, as a fraction of its usual opacity: the
/// launcher app's `PRESSED_OPACITY`.
const PRESSED_OPACITY: f32 = 0.6;

/// The height of the prompt field's strip under an app that has tools,
/// while a model is set: the system UI draws it, and the app's slot is
/// shorter by it (design decision 34). It is the system UI's strip, in
/// `apps/system-ui/src/prompt.ts`: its `FIELD_HEIGHT` of 36, the line of
/// 16 above it, and margins of 4 above and 8 below.
pub const PROMPT_HEIGHT: f32 = 64.0;

/// The height of the home screen's field that generates apps, and the
/// space under it, at the bottom of the system UI's viewport (design
/// decision 35): the system UI's `PILL_HEIGHT` of 48, the line of its
/// status under it, and margins; picked.
pub const HOME_PROMPT_HEIGHT: f32 = 96.0;

/// What stands for the home screen's field among the indexes of the
/// registry, where a conversation is kept by its app: no app is there.
pub const GENERATOR: usize = usize::MAX;

/// The key of an MCP request's `_meta` that names the prompt the agent
/// asks for, which scopes it to that prompt's app.
pub const PROMPT_KEY: &str = "dev.wireos/prompt";

/// Where apps run: below the bar, in a viewport `width` by `height`.
pub fn slot_frame((width, height): (f32, f32)) -> Rect {
    rect(0.0, BAR_HEIGHT, width, (height - BAR_HEIGHT).max(0.0))
}

/// The modifier of the shortcuts of the display's platform: Control if it
/// did not say.
fn shortcut_modifier(ui: &SceneProxy) -> ShortcutModifier {
    ui.capabilities()
        .map(|capabilities| capabilities.shortcut_modifier)
        .unwrap_or_default()
}

/// The menu button, in the coordinates of the system UI's slot, which
/// is below the bar: what the system menu is placed under.
fn menu_anchor(width: f32) -> Rect {
    let button = menu_button_frame(width);
    rect(button.x, button.y - BAR_HEIGHT, button.width, button.height)
}

/// The transform that shrinks a layer with frame `from` onto `to`.
pub fn fit(from: Rect, to: Rect) -> Transform {
    // Displays reject infinite scales, so an empty slot is treated as one
    // logical pixel wide and high.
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

/// How many requests of each app are answered in one pass. The
/// rest wait for the next, a few milliseconds later, so that an app that
/// keeps sending does not keep the service from its apps and its input.
/// Picked, not measured: well above what an app sends in a frame.
pub const MAX_REQUESTS_PER_PASS: usize = 32;

/// The service's own layers.
struct Screen {
    root: LayerId,
    home: Resident,
    copy: IconCopy,
    bar: Bar,
    system_ui: Resident,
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
    /// Its system channel, if its entry has a permission.
    system: Option<SystemLink>,
    /// Its system menu, if it set one that is not empty.
    menu: Option<Menu>,
    /// The system menu it had when it began to close, which it has again if it
    /// is kept.
    kept_menu: Option<Menu>,
}

/// An app that keeps running while it is closed (design decision 27):
/// its slot, hidden and out of the screen's layers, with what it had.
struct Kept {
    index: usize,
    slot: AppSlot,
    system: Option<SystemLink>,
    /// The system menu it had set, which it has again when it is opened.
    menu: Option<Menu>,
}

/// The system menu of the open app, while the system UI shows it.
struct MenuShown {
    /// The system UI that was told: one started since knows nothing of
    /// it.
    generation: usize,
    /// Whether the system menu or its button changed since the system UI was
    /// last told.
    changed: bool,
}

/// An app whose system channel a request came on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asker {
    Home,
    Open,
    SystemUi,
    /// The kept app at this place in the list.
    Kept(usize),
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
    /// The system UI's entry.
    system_ui_app: &'static RegisteredApp,
    /// Which app is open, as the launcher app is told.
    apps: Apps,
    /// The layers, once started.
    screen: Option<Screen>,
    open: Option<Open>,
    /// The apps that were closed but keep running, hidden.
    kept: Vec<Kept>,
    /// How many apps have been opened.
    openings: u64,
    pointers: Pointers,
    /// Whether the system menu is open, and what the system UI was told of it.
    menu_shown: Option<MenuShown>,
    /// The service as one MCP server for an agent, in front of the apps
    /// that are MCP servers.
    relay: Relay,
    /// The responses to the agent's requests that it has not taken yet.
    mcp_responses: Vec<Vec<u8>>,
    /// Whether the system runs as a public demo, which shows a notice
    /// that nothing is kept as it starts.
    demo: bool,
    /// The notice over everything, the demo's or why an app cannot
    /// open, until the user taps OK.
    notice: Option<Notice>,
    /// The user's settings, and every app's declaration.
    settings: Settings,
    /// The model's settings from the server's key file, if it has one.
    model: Option<ModelConfig>,
    /// The user's own OpenRouter API key, which the Settings app gave
    /// for this connection: kept here, in memory, and never written
    /// anywhere, never logged, and never sent to an app or the display.
    own_key: Option<ApiKey>,
    /// The agent, once a prompt was sent.
    agent: Option<AgentLink>,
    /// The conversations under the apps, and the prompts the agent
    /// works on.
    prompts: Prompts,
    /// What the system UI was last told of the prompt field: the
    /// revision of the prompts, the system UI's generation, the app
    /// the field was under, the model it named, whether that app was
    /// asking its user, and whether a change of it could be undone.
    prompt_told: Option<(u64, usize, Option<usize>, String, bool, bool)>,
    /// Whether the system UI's slot is shown.
    system_ui_shown: bool,
    /// The generator of apps, once a prompt asked for one.
    generator: Option<Generator>,
    /// Whether it could not be made, which is said once.
    generator_failed: bool,
    /// Whether the prompt that writes an app finished one.
    generated: bool,
    /// The ID of the agent's call of the generator that waits for its
    /// build or trial.
    generator_waiting: Option<serde_json::Value>,
    /// The area `net`: the hosts allowed, the question, the fetcher.
    networking: net::Networking,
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
            system_ui_app: &SYSTEM_UI_APP,
            apps: Apps::new(registry),
            screen: None,
            open: None,
            kept: Vec::new(),
            openings: 0,
            pointers: Pointers::default(),
            menu_shown: None,
            relay: Relay::new(),
            mcp_responses: Vec::new(),
            demo: false,
            notice: None,
            settings: Settings::in_memory(vec![system_declaration()]),
            model: None,
            own_key: None,
            agent: None,
            prompts: Prompts::new(),
            prompt_told: None,
            system_ui_shown: false,
            generator: None,
            generator_failed: false,
            generated: false,
            generator_waiting: None,
            networking: net::Networking::default(),
        }
    }

    /// The service with the model of `model`, the server's key file, if
    /// there is one.
    pub fn model(mut self, model: Option<ModelConfig>) -> Service {
        self.model = model;
        self
    }

    /// What the agent is started with: the user's own key, if they gave
    /// one, else the server's; none without either.
    fn agent_config(&self) -> Option<ModelConfig> {
        match &self.own_key {
            Some(key) => Some(ModelConfig::with_key(self.model.as_ref(), key)),
            None => self.model.clone(),
        }
    }

    /// Whether there is a key to ask the model with.
    fn has_key(&self) -> bool {
        self.own_key.is_some() || self.model.is_some()
    }

    /// What the Settings app is told of the key, and what decides the
    /// models that may be chosen.
    fn key_state(&self) -> settings::KeyState {
        settings::KeyState {
            own: self.own_key.is_some(),
            server: self.model.is_some(),
            demo: self.demo,
        }
    }

    /// Whether app `index` has a prompt field under it when it is open:
    /// an app with tools does, and an AI-generated app, whose field
    /// changes it, where apps can be generated (design decision 38);
    /// without a key the field says so.
    fn prompted(&self, index: usize) -> bool {
        let entry = &self.registry[index];
        entry.permissions.contains(&Permission::Tools)
            || matches!(entry.kind, crate::registry::Kind::Generated { .. }) && self.can_generate()
    }

    /// The frame of app `index` in the slot: below the bar, and above
    /// the prompt field if it has one.
    fn app_frame(&self, viewport: (f32, f32), index: usize) -> Rect {
        let frame = slot_frame(viewport);
        if !self.prompted(index) {
            return frame;
        }
        let height = (frame.height - PROMPT_HEIGHT).max(0.0);
        rect(frame.x, frame.y, frame.width, height)
    }

    /// The open app, if it is not closing and has a prompt field; or
    /// with no app open, [`GENERATOR`], the home screen's field that
    /// generates apps, if apps can be generated.
    fn prompt_app(&self) -> Option<usize> {
        let Some(open) = &self.open else {
            return self.can_generate().then_some(GENERATOR);
        };
        if open.closes_at.is_some() {
            return None;
        }
        self.prompted(open.index).then_some(open.index)
    }

    /// The service as a public demo runs it, if `demo`: it shows, as it
    /// starts, that nothing is kept.
    pub fn demo(mut self, demo: bool) -> Service {
        self.demo = demo;
        self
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
        let screen = self.screen.as_ref().expect("started");
        let below = [screen.home.layer(), screen.copy.layer()];
        let layers: Vec<LayerId> = below
            .into_iter()
            .chain(slot)
            .chain([screen.bar.layer(), screen.system_ui.layer()])
            .chain(self.notice.as_ref().map(Notice::layer))
            .chain(self.networking.layer())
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
            self.put_away(ui, closing);
        }
        let frame = self.app_frame(ui.viewport(), index);
        let entry = &self.registry[index];
        let (slot, system, menu) = match self.kept.iter().position(|kept| kept.index == index) {
            Some(at) => {
                let Kept {
                    mut slot,
                    system,
                    menu,
                    ..
                } = self.kept.remove(at);
                slot.reopen(ui, frame, icon);
                (slot, system, menu)
            }
            None => {
                let files = self.given_files(entry);
                let (app, system) = match self.start.start_with(entry, &files) {
                    Ok(started) => (started.app, started.system),
                    Err(error) => {
                        eprintln!("cannot start {}: {error}", entry.name);
                        (Box::new(Nothing) as Box<dyn SceneGraphApp>, None)
                    }
                };
                (AppSlot::open(ui, app, frame, icon), system, None)
            }
        };
        let screen = self.screen();
        screen.copy.grow(ui, entry, icon, frame);
        screen.bar.show(ui, entry.name);
        screen.bar.show_menu(ui, menu.is_some());
        self.openings += 1;
        self.open = Some(Open {
            index,
            icon,
            slot,
            opening: self.openings,
            closes_at: None,
            system,
            menu,
            kept_menu: None,
        });
        self.arrange(ui);
    }

    /// Starts the open app again in its slot, from its entry as the
    /// registry has it now: a new version of it took its place. The old
    /// process is stopped, and the new one fades in where it was.
    fn restart_open(&mut self, ui: &mut SceneProxy) {
        let Some(old) = self.open.take() else {
            return;
        };
        let index = old.index;
        old.slot.remove(ui);
        self.stopped(index);
        let frame = self.app_frame(ui.viewport(), index);
        let entry = &self.registry[index];
        let files = self.given_files(entry);
        let (app, system) = match self.start.start_with(entry, &files) {
            Ok(started) => (started.app, started.system),
            Err(error) => {
                eprintln!("cannot start {}: {error}", entry.name);
                (Box::new(Nothing) as Box<dyn SceneGraphApp>, None)
            }
        };
        // Grown from its own frame: it fades in, and does not move.
        let slot = AppSlot::open(ui, app, frame, frame);
        let screen = self.screen();
        screen.bar.show(ui, entry.name);
        screen.bar.show_menu(ui, false);
        self.open = Some(Open {
            index,
            icon: old.icon,
            slot,
            opening: old.opening,
            closes_at: None,
            system,
            menu: None,
            kept_menu: None,
        });
        self.close_menu(ui);
        self.arrange(ui);
    }

    /// Takes a closed app off the screen: an app whose entry keeps it
    /// running is kept, hidden, with its system menu, unless it has ended, and
    /// any other is stopped.
    fn put_away(&mut self, ui: &mut SceneProxy, mut closed: Open) {
        let ended = closed.slot.finished();
        if self.registry[closed.index].keeps_running && !ended {
            self.kept.push(Kept {
                index: closed.index,
                slot: closed.slot,
                system: closed.system,
                menu: closed.kept_menu.take(),
            });
        } else {
            closed.slot.remove(ui);
            self.stopped(closed.index);
        }
    }

    /// Answers for app `index`, which has stopped, what the agent waits
    /// for from it.
    fn stopped(&mut self, index: usize) {
        let responses = self.relay.stopped(index, Instant::now());
        self.mcp_responses.extend(responses);
    }

    /// Takes a request from an AI agent, a message of MCP in JSON: the
    /// service answers it, or sends it on to the apps that are MCP
    /// servers, starting those that do not run, hidden. The responses
    /// are taken with [`Service::mcp_responses`].
    pub fn mcp(&mut self, ui: &mut SceneProxy, message: &[u8]) {
        self.mcp_of(ui, message, None);
    }

    /// Takes a request from the agent, as [`Service::mcp`] does, but for
    /// app `only`'s tools alone, if it names one: the app of the prompt
    /// the request is for.
    fn mcp_of(&mut self, ui: &mut SceneProxy, message: &[u8], only: Option<usize>) {
        let apps: Vec<ToolApp> = (self.registry.iter().enumerate())
            .filter(|(index, _)| only.is_none_or(|only| only == *index))
            .filter(|(_, entry)| entry.permissions.contains(&Permission::Tools))
            .map(|(index, entry)| ToolApp {
                index,
                program: entry.program,
            })
            .collect();
        let steps = self.relay.request(message, &apps, Instant::now());
        self.mcp_responses.extend(steps.response);
        for to in steps.to_apps {
            match self.tool_link(ui, to.index) {
                Some(link) => link.send(&to.message),
                None => self.stopped(to.index),
            }
        }
    }

    /// The responses to the agent's requests since this was last called,
    /// in the order they were made.
    pub fn mcp_responses(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.mcp_responses)
    }

    /// The system channel of app `index`, which is started, hidden and
    /// kept, if it does not run. `None` if it cannot be started or has
    /// no channel.
    fn tool_link(&mut self, ui: &mut SceneProxy, index: usize) -> Option<&mut SystemLink> {
        if self.open.as_ref().is_some_and(|open| open.index == index) {
            return self.open.as_mut()?.system.as_mut();
        }
        if let Some(at) = self.kept.iter().position(|kept| kept.index == index) {
            return self.kept[at].system.as_mut();
        }
        let entry = &self.registry[index];
        let files = self.given_files(entry);
        let started = match self.start.start_with(entry, &files) {
            Ok(started) => started,
            Err(error) => {
                eprintln!("cannot start {}: {error}", entry.name);
                return None;
            }
        };
        let frame = slot_frame(ui.viewport());
        let middle = rect(
            frame.x + frame.width / 2.0,
            frame.y + frame.height / 2.0,
            0.0,
            0.0,
        );
        self.kept.push(Kept {
            index,
            slot: AppSlot::open(ui, started.app, frame, middle),
            system: started.system,
            menu: None,
        });
        self.kept.last_mut()?.system.as_mut()
    }

    /// Whether the app whose program is `program` is kept running,
    /// hidden.
    #[cfg(test)]
    pub(crate) fn kept_running(&self, program: &str) -> bool {
        let registry = self.registry;
        let is = |kept: &Kept| registry[kept.index].program == program;
        self.kept.iter().any(is)
    }

    /// Stops the kept apps that have ended by themselves.
    fn drop_ended(&mut self, ui: &mut SceneProxy) {
        let (ended, kept) = std::mem::take(&mut self.kept)
            .into_iter()
            .partition(|kept| kept.slot.finished());
        self.kept = kept;
        for gone in ended {
            gone.slot.remove(ui);
            self.stopped(gone.index);
        }
    }

    /// Starts shrinking the open app back into its icon, if one is open,
    /// and tells the launcher app.
    fn close(&mut self, ui: &mut SceneProxy) {
        let Some(event) = self.apps.closing() else {
            return;
        };
        let Some(index) = self.open.as_ref().map(|open| open.index) else {
            return;
        };
        let frame = self.app_frame(ui.viewport(), index);
        let entry = self.registry;
        let (Some(open), Some(screen)) = (&mut self.open, &mut self.screen) else {
            return;
        };
        open.slot.close(ui, frame, open.icon);
        open.closes_at = Some(Instant::now() + Duration::from_millis(CLOSE_MS.into()));
        // A closing app has no menu: it is not in front. One that is kept
        // has it again when it opens.
        open.kept_menu = open.menu.take();
        screen.copy.shrink(ui, &entry[open.index], open.icon, frame);
        screen.bar.hide(ui);
        self.close_menu(ui);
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
            self.put_away(ui, open);
        }
        self.screen().copy.hide(ui);
        self.arrange(ui);
        self.send_event(Permission::Apps, &event);
    }

    /// The icon of the app in the slot is at `icon` now: a closing app
    /// shrinks onto it there.
    fn set_icon(&mut self, ui: &mut SceneProxy, icon: Rect) {
        let Some(index) = self.open.as_ref().map(|open| open.index) else {
            return;
        };
        let frame = self.app_frame(ui.viewport(), index);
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
            _ if within(screen.system_ui.layer()) => Target::SystemUi,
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
            Target::Bar => match screen.bar.pointer(ui, event) {
                Tapped::Home => self.close(ui),
                // The bar is never covered by the menu: its button
                // closes the system menu as it opened it.
                Tapped::Menu if self.menu_shown.is_some() => self.close_menu(ui),
                Tapped::Menu => self.open_menu(ui),
                Tapped::Nothing => {}
            },
            Target::SystemUi => {
                if let Some(app) = screen.system_ui.app() {
                    app.pointer(ui, event);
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

    /// The system channel of `asker`, if it runs and has one.
    fn link(&mut self, asker: Asker) -> Option<&mut SystemLink> {
        match asker {
            Asker::Home => self.screen.as_mut()?.home.system(),
            Asker::SystemUi => self.screen.as_mut()?.system_ui.system(),
            // A closing app is not listened to: it is not in front, and
            // it is about to be stopped.
            Asker::Open => self
                .open
                .as_mut()
                .filter(|open| open.closes_at.is_none())?
                .system
                .as_mut(),
            Asker::Kept(at) => self.kept.get_mut(at)?.system.as_mut(),
        }
    }

    /// Which entry of the registry `asker` is, if it is one of the apps
    /// the user opens.
    fn index_of(&self, asker: Asker) -> Option<usize> {
        match asker {
            Asker::Home | Asker::SystemUi => None,
            Asker::Open => self.open.as_ref().map(|open| open.index),
            Asker::Kept(at) => self.kept.get(at).map(|kept| kept.index),
        }
    }

    /// The permissions of `asker`'s entry.
    fn permissions(&self, asker: Asker) -> &'static [Permission] {
        match asker {
            Asker::Home => self.launcher_app.permissions,
            Asker::SystemUi => self.system_ui_app.permissions,
            Asker::Open => match &self.open {
                Some(open) => self.registry[open.index].permissions,
                None => &[],
            },
            Asker::Kept(at) => match self.kept.get(at) {
                Some(kept) => self.registry[kept.index].permissions,
                None => &[],
            },
        }
    }

    /// Answers the requests that have arrived from the home app, the
    /// open app, and the system UI, at most [`MAX_REQUESTS_PER_PASS`]
    /// of each, and does what they asked for.
    fn answer_requests(&mut self, ui: &mut SceneProxy) {
        for asker in [Asker::Home, Asker::Open, Asker::SystemUi] {
            self.answer_requests_of(ui, asker);
        }
        for at in 0..self.kept.len() {
            self.answer_requests_of(ui, Asker::Kept(at));
        }
        let late = self.relay.expire(Instant::now());
        self.mcp_responses.extend(late);
    }

    /// Answers the requests of `asker`, at most [`MAX_REQUESTS_PER_PASS`].
    fn answer_requests_of(&mut self, ui: &mut SceneProxy, asker: Asker) {
        for _ in 0..MAX_REQUESTS_PER_PASS {
            let Some(request) = self.link(asker).and_then(SystemLink::receive) else {
                break;
            };
            self.answer_one(ui, asker, &request);
        }
    }

    /// Answers one request of `asker`, and does what it asked for.
    fn answer_one(&mut self, ui: &mut SceneProxy, asker: Asker, request: &[u8]) {
        if let Some(response) = tools::response_of(request) {
            self.take_response(asker, response);
            return;
        }
        if net::can_fetch(self.permissions(asker)) && self.net_request(asker, request) {
            return;
        }
        let prompt = match self.prompt_app() {
            None => Err("no prompt field is shown"),
            Some(_) if !self.has_key() => Err("there is no OpenRouter API key"),
            Some(index) if self.prompts.state(index) == State::Working => {
                Err("a prompt in this app is not done yet")
            }
            Some(index)
                if self
                    .field_of(index)
                    .is_some_and(|field| self.generator_busy_besides(field)) =>
            {
                Err("another app is being written: wait until it is done")
            }
            Some(_) => Ok(()),
        };
        let permissions = self.permissions(asker);
        let registry = self.registry;
        let entry = self.entry_of(asker);
        let key = self.key_state();
        let settings = &mut self.settings;
        let apps = &mut self.apps;
        let start = &*self.start;
        // The app the home app asked to open that cannot be started,
        // and why, which the service shows: the home app is only told.
        let refused: Cell<Option<(&'static str, String)>> = Cell::new(None);
        let shown = self.menu_shown.is_some();
        let menu = self.open.as_ref().and_then(|open| open.menu.as_ref());
        let menu = menu.filter(|_| shown);
        let answer = answer(
            permissions,
            request,
            |permission, action, params| match permission {
                Permission::Apps => {
                    let unavailable = |entry: &RegisteredApp| {
                        let why = start.unavailable(entry);
                        if let Some(why) = why.as_ref().filter(|_| action == "open") {
                            refused.set(Some((entry.name, why.clone())));
                        }
                        why
                    };
                    apps.handle_with(action, params, &unavailable)
                }
                Permission::Menu => menu::handle(action, params),
                Permission::SystemUi => system_ui::handle(action, params, menu, prompt),
                Permission::Tools => Err(no_such_method()),
                // Answered before, by the service itself: see `net`.
                Permission::Net => Err(no_such_method()),
                Permission::Settings | Permission::SettingsEditor => {
                    settings::handle(permission, action, params, settings, entry, registry, key)
                }
            },
        );
        if let Some(link) = self.link(asker) {
            link.send(&answer.response);
        }
        if let (Asker::Home, Some((name, why))) = (asker, refused.take()) {
            self.show_cannot_open(ui, name, &why);
        }
        // Only the area `apps` has events that answer a request.
        for event in &answer.events {
            self.send_event(Permission::Apps, event);
        }
        match answer.action {
            Some(Action::Open { index, icon }) => self.open(ui, index, icon),
            Some(Action::SetIcon { icon, .. }) => self.set_icon(ui, icon),
            // The system menu of an app that is open: no home app has the
            // permission yet, and the system menu of one would be dropped.
            Some(Action::SetMenu(menu)) if asker == Asker::Open => self.set_menu(ui, menu),
            // A kept app has it when it is opened.
            Some(Action::SetMenu(menu)) => {
                if let Asker::Kept(at) = asker {
                    self.kept[at].menu = (!menu.is_empty()).then_some(menu);
                }
            }
            Some(Action::Pick(id)) => self.pick(ui, &id),
            Some(Action::Dismiss) => self.close_menu(ui),
            Some(Action::Prompt(text)) if asker == Asker::SystemUi => self.send_prompt(ui, &text),
            Some(Action::Prompt(_)) => {}
            Some(Action::Undo) if asker == Asker::SystemUi => self.undo_change(ui),
            Some(Action::Undo) => {}
            Some(Action::SettingsChanged(changes)) => self.settings_changed(&changes),
            Some(Action::SetApiKey(key)) => self.set_own_key(key),
            None => {}
        }
    }

    /// Tells of `changes` each app they are of that runs and may hear
    /// them, and the Settings app if it runs.
    fn settings_changed(&mut self, changes: &[Change]) {
        let registry = self.registry;
        let links = self
            .open
            .iter_mut()
            .map(|open| (open.index, open.system.as_mut()))
            .chain(
                self.kept
                    .iter_mut()
                    .map(|kept| (kept.index, kept.system.as_mut())),
            );
        for (index, link) in links {
            let entry = &registry[index];
            let Some(link) = link else { continue };
            for change in changes {
                if entry.permissions.contains(&Permission::SettingsEditor) {
                    link.send(&settings::changed_for_event(
                        &change.app,
                        &change.key,
                        &change.value,
                    ));
                } else if entry.permissions.contains(&Permission::Settings)
                    && entry.id() == change.app
                {
                    link.send(&settings::changed_event(&change.key, &change.value));
                }
            }
        }
    }

    /// The files `entry` is given as it starts: its settings file, if it
    /// is a port with an adapter, with the values it reads now.
    fn given_files(&self, entry: &RegisteredApp) -> Vec<GivenFile> {
        let Some(declaration) = self.settings.declaration(entry.id()) else {
            return Vec::new();
        };
        let (Some(adapter), Some(values)) =
            (&declaration.adapter, self.settings.values(entry.id()))
        else {
            return Vec::new();
        };
        vec![GivenFile {
            inside: adapter.file.clone(),
            contents: crate::settings::adapter::contents(adapter, &values),
        }]
    }

    /// The entry of `asker` among the apps the user opens, if it is one.
    fn entry_of(&self, asker: Asker) -> Option<&'static RegisteredApp> {
        let registry = self.registry;
        self.index_of(asker).map(|index| &registry[index])
    }

    /// The settings of the user, and the declarations of the apps.
    pub fn settings(mut self, settings: Settings) -> Service {
        self.settings = settings;
        self
    }

    /// Shows that the app `name` cannot open, for `why`, over
    /// everything, unless a notice shows already.
    fn show_cannot_open(&mut self, ui: &mut SceneProxy, name: &str, why: &str) {
        if self.notice.is_none() {
            let size = ui.viewport();
            self.notice = Some(Notice::cannot_open(ui, size, name, why));
            self.arrange(ui);
        }
    }

    /// Removes the notice.
    fn dismiss_notice(&mut self, ui: &mut SceneProxy) {
        if let Some(notice) = self.notice.take() {
            notice.remove(ui);
            self.arrange(ui);
        }
    }

    /// Takes a response from `asker`, to a request the service sent it
    /// for the agent. One that answers nothing it was asked, or that is
    /// not one, stops it.
    fn take_response(&mut self, asker: Asker, response: Result<tools::AppResponse, &str>) {
        let taken = response.and_then(|response| {
            let index = self.index_of(asker).ok_or("it answered no request")?;
            self.relay.response(index, response)
        });
        match taken {
            Ok(response) => self.mcp_responses.extend(response),
            Err(why) => {
                if let Some(link) = self.link(asker) {
                    link.close(why);
                }
            }
        }
    }

    /// The open app has `menu` now, in place of the one it had: the menu
    /// button shows if it is not empty, and a system menu that is open shows
    /// the new one, or closes if there is none.
    fn set_menu(&mut self, ui: &mut SceneProxy, menu: Menu) {
        let menu = (!menu.is_empty()).then_some(menu);
        let has = menu.is_some();
        let (Some(open), Some(screen)) = (&mut self.open, &mut self.screen) else {
            return;
        };
        open.menu = menu;
        screen.bar.show_menu(ui, has);
        match &mut self.menu_shown {
            Some(shown) if has => shown.changed = true,
            Some(_) => self.close_menu(ui),
            None => {}
        }
    }

    /// Opens the system menu of the open app, which the user asked for with the
    /// menu button: the system UI is shown, and told what to draw. Not
    /// without a system menu, or a system UI to draw it.
    fn open_menu(&mut self, ui: &mut SceneProxy) {
        if self.menu_shown.is_some() {
            return;
        }
        // What the system UI asked while no system menu was open is answered
        // first, so that it cannot close the system menu that opens now.
        self.answer_requests_of(ui, Asker::SystemUi);
        let width = ui.viewport().0;
        let (Some(open), Some(screen)) = (&self.open, &mut self.screen) else {
            return;
        };
        // A closing app has no system menu, nor does one that never set one.
        let Some(menu) = open.menu.as_ref() else {
            return;
        };
        let entry = &self.registry[open.index];
        let event = system_ui::opened(&system_ui::Opened {
            app: entry.name,
            color: entry.color,
            menu,
            anchor: menu_anchor(width),
            modifier: shortcut_modifier(ui),
        });
        let generation = screen.system_ui.generation();
        let Some(link) = screen.system_ui.system() else {
            return;
        };
        link.send(&event);
        self.menu_shown = Some(MenuShown {
            generation,
            changed: false,
        });
    }

    /// Closes the system menu, if it is open, and tells the system UI.
    fn close_menu(&mut self, _ui: &mut SceneProxy) {
        if self.menu_shown.take().is_none() {
            return;
        }
        let screen = self.screen.as_mut().expect("started");
        if let Some(link) = screen.system_ui.system() {
            link.send(&system_ui::closed());
        }
    }

    /// The user picked item `id` of the open system menu, which the system UI
    /// asked for and the service checked: the app is told, and the system menu
    /// closes.
    fn pick(&mut self, ui: &mut SceneProxy, id: &str) {
        if let Some(link) = self.link(Asker::Open) {
            link.send(&menu::picked(id));
        }
        self.close_menu(ui);
    }

    /// Whether `event` is a shortcut of an item of the system menu of the open
    /// app, which is in front with its system menu closed and has the focus on
    /// the layer the event names. Its down picks the item, if it can be
    /// picked, as a tap in the system menu does; neither its down nor its up
    /// reaches the app, as a key of the system menu would not. The modifier is
    /// the one of the display's platform.
    fn shortcut(&mut self, ui: &mut SceneProxy, event: &KeyEvent) -> bool {
        if self.menu_shown.is_some() {
            return false;
        }
        let modifier = shortcut_modifier(ui);
        let Some(open) = self.open.as_mut().filter(|open| open.closes_at.is_none()) else {
            return false;
        };
        if open.slot.app().keyboard_focus(ui) != Some(event.layer) {
            return false;
        }
        let Some(item) = open
            .menu
            .as_ref()
            .and_then(|menu| menu.shortcut(event, modifier))
        else {
            return false;
        };
        if event.phase == KeyPhase::Down && item.enabled {
            let picked = menu::picked(&item.id);
            if let Some(link) = self.link(Asker::Open) {
                link.send(&picked);
            }
        }
        true
    }

    /// Keeps what the system UI was told of the system menu true: a system UI
    /// started since is not shown, and one that is shown is told of a
    /// new system menu, once for all that changed since it was last told.
    fn update_menu(&mut self, ui: &mut SceneProxy) {
        let Some(shown) = &self.menu_shown else {
            return;
        };
        let width = ui.viewport().0;
        let screen = self.screen.as_mut().expect("started");
        let current =
            screen.system_ui.has_system() && screen.system_ui.generation() == shown.generation;
        let menu = self.open.as_ref().and_then(|open| open.menu.as_ref());
        match menu {
            Some(_) if !current => {
                // A new process, which was told nothing: no system menu shows.
                self.menu_shown = None;
            }
            Some(menu) if shown.changed => {
                let event = system_ui::changed(menu, menu_anchor(width), shortcut_modifier(ui));
                if let Some(link) = screen.system_ui.system() {
                    link.send(&event);
                }
                self.menu_shown = Some(MenuShown {
                    generation: shown.generation,
                    changed: false,
                });
            }
            Some(_) => {}
            None => self.close_menu(ui),
        }
    }

    /// The app in front, which the user types into: the system UI while
    /// the system menu is open, else the open app, or with none open the home
    /// app. An app that is closing is not in
    /// front, and neither is the home app under it, which is covered
    /// until the closing app is removed.
    fn front(&mut self, ui: &SceneProxy) -> Option<&mut Embedded> {
        if self.menu_shown.is_some() {
            return self.screen.as_mut()?.system_ui.app();
        }
        // The prompt field, while it has the focus: the user tapped it.
        if self.prompt_app().is_some()
            && self
                .screen
                .as_mut()?
                .system_ui
                .app()
                .is_some_and(|app| app.keyboard_focus(ui).is_some())
        {
            return self.screen.as_mut()?.system_ui.app();
        }
        match &mut self.open {
            Some(open) if open.closes_at.is_some() => None,
            Some(open) => Some(open.slot.app()),
            None => self.screen.as_mut()?.home.app(),
        }
    }

    /// Starts the system UI and the launcher app if they do not run, or
    /// have ended.
    fn keep_home_running(&mut self, ui: &mut SceneProxy) {
        let start = &mut *self.start;
        let screen = self.screen.as_mut().expect("started");
        screen.system_ui.keep_running(ui, start, self.system_ui_app);
        screen.home.keep_running(ui, start, self.launcher_app);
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
        self.drop_ended(ui);
        let closes_at = self.open.as_ref().and_then(|open| open.closes_at);
        if closes_at.is_some_and(|at| Instant::now() >= at) {
            self.closed(ui);
        }
        self.update_menu(ui);
        self.pump_generator(ui);
        self.pump_agent(ui);
        self.pump_net(ui);
        self.update_prompt(ui);
        let (wanted, requested) = self.front(ui).map_or((None, false), |app| {
            (app.keyboard_focus(ui), app.take_focus_request())
        });
        // An app's own request reaches the display even if the service
        // believes the field focused: the display may have taken the focus
        // to a press that the app answered before the blur came.
        if requested {
            ui.set_keyboard_focus_again(wanted);
        } else {
            ui.set_keyboard_focus(wanted);
        }
    }
}

impl SceneGraphApp for Service {
    fn start(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        let whole = rect(0.0, 0.0, width, height);
        let root = ui.create_layer(Props::new().frame(whole));
        let home = Resident::home(ui, whole, self.launcher_app.color);
        let copy = IconCopy::new(ui);
        let bar = Bar::new(ui, width);
        let system_ui = Resident::system_ui(ui, slot_frame((width, height)));
        ui.set_root(root);
        if self.demo {
            self.notice = Some(Notice::demo(ui, (width, height)));
        }
        self.screen = Some(Screen {
            root,
            home,
            copy,
            bar,
            system_ui,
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
        screen.system_ui.set_frame(ui, frame);
        screen.bar.resize(ui, width);
        if let Some(notice) = &mut self.notice {
            notice.resize(ui, (width, height));
        }
        self.networking.resize(ui, (width, height));
        // The menu button moved with the bar's end.
        if let Some(shown) = &mut self.menu_shown {
            shown.changed = true;
        }
        let app_frame = self
            .open
            .as_ref()
            .map(|open| self.app_frame((width, height), open.index));
        if let (Some(open), Some(frame)) = (&mut self.open, app_frame) {
            open.slot.set_frame(ui, frame);
            if open.closes_at.is_some() {
                // It shrinks from where the slot is now.
                open.slot.shrink_to(ui, frame, open.icon);
            }
        }
        self.settle(ui);
    }

    /// They are written to the server's log, and every running app is
    /// told, the home app, the system UI, and the open one, even one that
    /// is closing; an app started later is sent them as it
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
        if let Some(app) = self.screen().system_ui.app() {
            app.capabilities_changed(ui);
        }
        if let Some(open) = &mut self.open {
            open.slot.app().capabilities_changed(ui);
        }
        for kept in &mut self.kept {
            kept.slot.app().capabilities_changed(ui);
        }
        // A system menu that is open shows the shortcuts with the modifier.
        if let Some(shown) = &mut self.menu_shown {
            shown.changed = true;
        }
        self.settle(ui);
    }

    fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        // The notice takes every press while it shows.
        if let Some(notice) = &mut self.notice {
            if notice.pointer(ui, event) {
                self.dismiss_notice(ui);
            }
            self.settle(ui);
            return;
        }
        // So does the question whether an app may reach a host.
        if self.networking.asking() {
            self.grant_pointer(ui, event);
            self.settle(ui);
            return;
        }
        let hit = self.target(ui, event.layer);
        let (target, left) = self.pointers.route(event, hit);
        if let Some(left) = left {
            // An app is told when a pointer that hovered over it is
            // gone, as it is when one leaves the screen.
            let leave = PointerEvent {
                phase: PointerPhase::Leave,
                button: viewwire_sdk::button::PRIMARY,
                layer: None,
                ..*event
            };
            self.deliver(ui, left, &leave);
        }
        self.deliver(ui, target, event);
        self.settle(ui);
    }

    fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) {
        let system_ui = self.screen().system_ui.app();
        let taken = system_ui.is_some_and(|app| app.gesture(ui, event))
            || self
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
    /// lost the focus. A shortcut of the open app's system menu is not: it
    /// picks its item instead.
    fn key(&mut self, ui: &mut SceneProxy, event: &KeyEvent) {
        if self.notice.is_some() {
            // Return or Escape dismisses it; no other key reaches an app.
            let dismisses = matches!(event.key.as_str(), "Enter" | "Escape");
            if dismisses && event.phase == viewwire_sdk::KeyPhase::Down {
                self.dismiss_notice(ui);
            }
            self.settle(ui);
            return;
        }
        if self.networking.asking() {
            self.grant_key(ui, event);
            self.settle(ui);
            return;
        }
        if !self.shortcut(ui, event)
            && let Some(app) = self.front(ui)
        {
            app.key(ui, event);
        }
        self.settle(ui);
    }

    /// A wheel is the app's in front, as a key is, if the layer that
    /// asked for it is that app's: the system UI's while the system menu is
    /// open, else the open app's, or the home app's with no app open.
    /// The service's own layers ask for none.
    fn wheel(&mut self, ui: &mut SceneProxy, event: &WheelEvent) {
        if self.notice.is_none()
            && !self.networking.asking()
            && let Some(app) = self.front(ui)
        {
            app.wheel(ui, event);
        }
        self.settle(ui);
    }

    /// A text's size is the app's whose layer it is: `Embedded` passes
    /// it on only for one of the app's own layers.
    fn text_size(&mut self, ui: &mut SceneProxy, event: &TextSizeEvent) {
        let system_ui = self.screen().system_ui.app();
        let taken = system_ui.is_some_and(|app| app.text_size(ui, event))
            || self
                .open
                .as_mut()
                .is_some_and(|open| open.slot.app().text_size(ui, event))
            || self
                .kept
                .iter_mut()
                .any(|kept| kept.slot.app().text_size(ui, event));
        if !taken && let Some(app) = self.screen().home.app() {
            app.text_size(ui, event);
        }
        self.settle(ui);
    }

    /// A text field's event is the app's whose field it is: `Embedded`
    /// passes it on only for one of the app's own layers. A field takes
    /// the keyboard focus on the display, which the app is then said to
    /// ask for, so the app in front keeps it; a hidden app's field is
    /// not given it.
    fn text_field(&mut self, ui: &mut SceneProxy, event: &TextFieldEvent) {
        let system_ui = self.screen().system_ui.app();
        let taken = system_ui.is_some_and(|app| app.text_field(ui, event))
            || self
                .open
                .as_mut()
                .is_some_and(|open| open.slot.app().text_field(ui, event))
            || self
                .kept
                .iter_mut()
                .any(|kept| kept.slot.app().text_field(ui, event));
        if !taken && let Some(app) = self.screen().home.app() {
            app.text_field(ui, event);
        }
        self.settle(ui);
    }

    fn tick_interval(&self) -> Option<Duration> {
        let screen = self.screen.as_ref()?;
        // The system UI asks for something only while the system menu shows:
        // otherwise what it sends is answered with the next event.
        let shown = self.menu_shown.is_some() && screen.system_ui.has_system();
        let waiting = screen.home.has_system()
            || shown
            || self.open.is_some()
            || self.relay.is_waiting()
            || self.agent.is_some()
            || self.generator.as_ref().is_some_and(Generator::is_running)
            || self.kept.iter().any(|kept| kept.system.is_some());
        [
            screen.home.tick_interval(),
            screen.system_ui.tick_interval(),
            self.open
                .as_ref()
                .and_then(|open| open.slot.tick_interval()),
            self.kept
                .iter()
                .filter_map(|kept| kept.slot.tick_interval())
                .min(),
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
        if let Some(app) = self.screen().system_ui.app() {
            app.tick(ui);
        }
        if let Some(open) = &mut self.open {
            open.slot.app().tick(ui);
        }
        for kept in &mut self.kept {
            kept.slot.app().tick(ui);
        }
        self.settle(ui);
    }
}

#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod channel_tests;
#[cfg(test)]
mod keep_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod net_tests;
#[cfg(test)]
mod notice_tests;
#[cfg(test)]
mod process_tests;
#[cfg(test)]
mod prompt_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tools_tests;
#[cfg(test)]
mod wheel_tests;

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
