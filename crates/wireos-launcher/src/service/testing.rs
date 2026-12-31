//! What the service's tests look at the screen with: a display's scene,
//! as the display itself keeps it.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use viewwire_display::{DrawCommand, Scene};
use viewwire_sdk::{
    GestureEvent, KeyEvent, LayerId, PointerEvent, Props, Rect, SceneGraphApp, SceneProxy,
    TextFieldEvent, TextSizeEvent, WheelEvent, hex, rect,
};

use super::start::{GivenFile, Start, Started};
use crate::registry::RegisteredApp;
use crate::system_channel::SystemLink;

/// A display that shows what a [`SceneProxy`] collected.
pub struct Display {
    pub scene: Scene,
    /// The display's time, in milliseconds.
    pub now: f64,
}

impl Display {
    pub fn new() -> Display {
        Display {
            scene: Scene::new(),
            now: 0.0,
        }
    }

    /// Applies the changes made to `ui`, without letting time pass.
    pub fn apply(&mut self, ui: &mut SceneProxy) {
        if let Some(transaction) = ui.take_transaction() {
            self.scene
                .apply(&transaction, self.now)
                .expect("display rejected transaction");
        }
    }

    fn drawn(&self) -> Vec<DrawCommand> {
        let mut out = Vec::new();
        self.scene.draw(self.now, &mut out);
        DrawCommand::flatten_offscreen(&out)
    }

    /// The screen rectangles of the fills drawn in `color` now.
    pub fn fills(&self, color: u32) -> Vec<[f32; 4]> {
        let color = hex(color);
        let fill = |command: &DrawCommand| match command {
            DrawCommand::Fill { quad, color: c, .. }
                if (c.red, c.green, c.blue) == (color.red, color.green, color.blue) =>
            {
                let corner = |x, y| {
                    let [x, y, _, w] = quad.transform.project(x, y);
                    (x / w, y / w)
                };
                let (x0, y0) = corner(0.0, 0.0);
                let (x1, y1) = corner(quad.width, quad.height);
                Some([x0, y0, x1 - x0, y1 - y0])
            }
            _ => None,
        };
        self.drawn().iter().filter_map(fill).collect()
    }

    /// The radius of the corners of each fill drawn in `color` now.
    pub fn corner_radii(&self, color: u32) -> Vec<f32> {
        let color = hex(color);
        let radius = |command: &DrawCommand| match command {
            DrawCommand::Fill { quad, color: c, .. }
                if (c.red, c.green, c.blue) == (color.red, color.green, color.blue) =>
            {
                Some(quad.corner_radius)
            }
            _ => None,
        };
        self.drawn().iter().filter_map(radius).collect()
    }

    /// The centers on the screen of the drawn text with `content`.
    pub fn find_text(&self, content: &str) -> Vec<(f32, f32)> {
        let text = |command: &DrawCommand| match command {
            DrawCommand::Text { quad, text, .. } if text.content == content => {
                let [x, y, _, w] = quad.transform.project(quad.width / 2.0, quad.height / 2.0);
                Some((x / w, y / w))
            }
            _ => None,
        };
        self.drawn().iter().filter_map(text).collect()
    }

    /// Whether a text is drawn now that has `part` in it.
    pub fn draws_text_with(&self, part: &str) -> bool {
        let has = |command: &DrawCommand| match command {
            DrawCommand::Text { text, .. } => text.content.contains(part),
            _ => false,
        };
        self.drawn().iter().any(has)
    }

    /// The layer a pointer at (`x`, `y`) is over now.
    pub fn hit(&self, x: f32, y: f32) -> Option<LayerId> {
        self.scene
            .hit_test(x, y, self.now)
            .and_then(LayerId::from_wire)
    }
}

/// Whether a drawn rectangle is `b`, up to rounding.
pub fn close_to(a: [f32; 4], b: Rect) -> bool {
    let b = [b.x, b.y, b.width, b.height];
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
}

/// What runs in place of an app in the service's tests: a layer in one
/// color that fills its viewport. Its clones share what it saw, so a
/// test keeps one to ask.
#[derive(Clone)]
pub struct StandIn {
    color: u32,
    root: Option<LayerId>,
    log: Arc<Mutex<Vec<String>>>,
    ended: Arc<AtomicBool>,
    /// Whether it asks for the keyboard focus, for its root, when it
    /// starts.
    asks_focus: bool,
}

impl StandIn {
    pub fn new(color: u32) -> StandIn {
        StandIn {
            color,
            root: None,
            log: Arc::default(),
            ended: Arc::default(),
            asks_focus: false,
        }
    }

    /// The same, asking for the keyboard focus when it starts.
    pub fn asking_focus(mut self) -> StandIn {
        self.asks_focus = true;
        self
    }

    /// The viewports and the pointer events the app saw, in order.
    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// How many handles of the app there are, this one included: the
    /// service holds one from when it starts the app until it stops it,
    /// and [`StandIns`] one of every app it started.
    pub fn handles(&self) -> usize {
        Arc::strong_count(&self.log)
    }

    /// Ends the app, as a process that exits does.
    pub fn end(&self) {
        self.ended.store(true, Ordering::Relaxed);
    }

    fn fill(&self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        let frame = rect(0.0, 0.0, width, height);
        ui.set(self.root.expect("started"), Props::new().frame(frame));
        let mut log = self.log.lock().unwrap();
        log.push(format!("viewport {width} {height}"));
    }
}

impl SceneGraphApp for StandIn {
    fn start(&mut self, ui: &mut SceneProxy) {
        let root = ui.create_layer(Props::new().background_color(hex(self.color)));
        ui.set_root(root);
        self.root = Some(root);
        self.fill(ui);
        if self.asks_focus {
            ui.set_keyboard_focus(Some(root));
        }
        if ui.capabilities().is_some() {
            self.capabilities_changed(ui);
        }
    }

    fn capabilities_changed(&mut self, ui: &mut SceneProxy) {
        let features = ui.capabilities().map(|told| told.features.join(" "));
        let mut log = self.log.lock().unwrap();
        log.push(format!("capabilities {}", features.unwrap_or_default()));
    }

    fn text_field(&mut self, _ui: &mut SceneProxy, event: &TextFieldEvent) {
        let mut log = self.log.lock().unwrap();
        log.push(format!("text field {:?}", event.kind));
    }

    fn text_size(&mut self, _ui: &mut SceneProxy, event: &TextSizeEvent) {
        let on = if Some(event.layer) == self.root {
            "itself"
        } else {
            "another"
        };
        let mut log = self.log.lock().unwrap();
        log.push(format!("text size {} on {on}", event.width));
    }

    fn viewport_changed(&mut self, ui: &mut SceneProxy) {
        self.fill(ui);
    }

    fn pointer(&mut self, _ui: &mut SceneProxy, event: &PointerEvent) {
        let PointerEvent { phase, x, y, .. } = *event;
        let on = match event.layer {
            layer if layer == self.root => "itself",
            Some(_) => "another",
            None => "nothing",
        };
        let mut log = self.log.lock().unwrap();
        log.push(format!("{phase:?} {x} {y} on {on}"));
    }

    fn wheel(&mut self, _ui: &mut SceneProxy, event: &WheelEvent) {
        let WheelEvent { x, y, delta_y, .. } = *event;
        let on = if Some(event.layer) == self.root {
            "itself"
        } else {
            "another"
        };
        let mut log = self.log.lock().unwrap();
        log.push(format!("wheel {x} {y} by {delta_y} on {on}"));
    }

    /// A key named `unfocus` gives the focus up, and one named `focus`
    /// asks for it again.
    fn key(&mut self, ui: &mut SceneProxy, event: &KeyEvent) {
        let mut log = self.log.lock().unwrap();
        log.push(format!("{:?} {}", event.phase, event.key));
        match event.key.as_str() {
            "unfocus" => ui.set_keyboard_focus(None),
            "focus" => ui.set_keyboard_focus(self.root),
            _ => {}
        }
    }

    fn gesture(&mut self, _ui: &mut SceneProxy, event: &GestureEvent) {
        let mut log = self.log.lock().unwrap();
        log.push(format!("gesture {}", event.value));
    }

    fn finished(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }
}

/// The app's end of a stand-in's system channel: what the launcher app
/// would hold as its descriptor 3.
pub struct Channel {
    stream: UnixStream,
    /// The app's end of what stands in for its ViewWire socket.
    viewwire: UnixStream,
    received: Vec<u8>,
    requests: i64,
}

impl Channel {
    /// Sends the request for `method` with `params`, as the launcher app
    /// would, and returns its `id`.
    pub fn ask(&mut self, method: &str, params: Value) -> i64 {
        self.requests += 1;
        let request =
            json!({"jsonrpc": "2.0", "id": self.requests, "method": method, "params": params});
        self.send(request.to_string().as_bytes());
        self.requests
    }

    /// Sends `message` as it is, with its length before it.
    pub fn send(&mut self, message: &[u8]) {
        let length = u32::try_from(message.len()).unwrap();
        self.stream.write_all(&length.to_le_bytes()).unwrap();
        self.stream.write_all(message).unwrap();
    }

    /// The responses and the events that have arrived, in order.
    pub fn received(&mut self) -> Vec<Value> {
        self.stream.set_nonblocking(true).unwrap();
        let mut buffer = [0; 4096];
        while let Ok(len @ 1..) = self.stream.read(&mut buffer) {
            self.received.extend(&buffer[..len]);
        }
        let mut messages = Vec::new();
        while let Some(prefix) = self.received.first_chunk::<4>() {
            let end = 4 + u32::from_le_bytes(*prefix) as usize;
            if self.received.len() < end {
                break;
            }
            messages.push(serde_json::from_slice(&self.received[4..end]).unwrap());
            self.received.drain(..end);
        }
        messages
    }

    /// Whether the service stopped the app: it shut the app's ViewWire
    /// socket down.
    pub fn is_stopped(&mut self) -> bool {
        self.viewwire.set_nonblocking(true).unwrap();
        matches!(self.viewwire.read(&mut [0; 1]), Ok(0))
    }
}

/// The fetcher's end of a channel to a fetcher, the directory of
/// pictures it was given, and the path they are served at.
pub type Fetcher = (Channel, Option<std::path::PathBuf>, String);

/// The program of an app that was started, and the files it was given.
pub type Given = (&'static str, Vec<GivenFile>);

/// Starts a [`StandIn`] in place of each app, with a system channel for
/// one whose entry has a permission. Its clones share what was started,
/// so a test keeps one to ask.
#[derive(Clone, Default)]
pub struct StandIns {
    /// The program of each app started, and its stand-in.
    started: Arc<Mutex<Vec<(&'static str, StandIn)>>>,
    /// The app's end of each system channel, in the order they were
    /// made, with the program of the app.
    channels: Arc<Mutex<Vec<(&'static str, Channel)>>>,
    /// Whether starting fails.
    pub failing: Arc<AtomicBool>,
    /// Whether an app gets a system channel whatever its entry says, to
    /// see that the channel alone permits nothing.
    pub channel_for_all: Arc<AtomicBool>,
    /// Whether an app that is started asks for the keyboard focus.
    pub asking_focus: Arc<AtomicBool>,
    /// The files each app was given as it started, with its program.
    pub given: Arc<Mutex<Vec<Given>>>,
    /// The agent's end of each channel to an agent that was started, in
    /// order.
    pub agents: Arc<Mutex<Vec<Channel>>>,
    /// The fetcher's end of each channel to a fetcher that was started,
    /// with the directory and path of pictures it was given.
    pub fetchers: Arc<Mutex<Vec<Fetcher>>>,
    /// Whether apps can be generated, so that the home screen has its
    /// field.
    pub generating: Arc<AtomicBool>,
    /// The programs of the apps that cannot be started, as of an image
    /// that is not built, each with why.
    pub unavailable: Arc<Mutex<Vec<(&'static str, String)>>>,
}

impl StandIns {
    /// Takes the agent's end of the channel to the agent started last.
    pub fn agent(&self) -> Channel {
        self.agents.lock().unwrap().pop().expect("an agent")
    }

    /// The stand-ins started for `program`, in order.
    pub fn of(&self, program: &str) -> Vec<StandIn> {
        let started = self.started.lock().unwrap();
        let of = started.iter().filter(|(name, _)| *name == program);
        of.map(|(_, app)| app.clone()).collect()
    }

    /// Takes the app's end of the system channel made last for an app
    /// other than the system UI: the launcher app's, in most tests.
    pub fn channel(&self) -> Channel {
        let mut channels = self.channels.lock().unwrap();
        let last = channels
            .iter()
            .rposition(|(program, _)| *program != "system-ui");
        channels.remove(last.expect("a channel")).1
    }

    /// Takes the app's end of the system channel made last for the app
    /// `program`.
    pub fn channel_of(&self, program: &str) -> Channel {
        let mut channels = self.channels.lock().unwrap();
        let last = channels.iter().rposition(|(made, _)| *made == program);
        channels.remove(last.expect("a channel")).1
    }
}

impl Start for StandIns {
    fn unavailable(&self, entry: &RegisteredApp) -> Option<String> {
        let unavailable = self.unavailable.lock().unwrap();
        let found = unavailable
            .iter()
            .find(|(program, _)| *program == entry.program);
        found.map(|(_, why)| why.clone())
    }

    fn can_generate(&self) -> bool {
        self.generating.load(Ordering::Relaxed)
    }

    /// Builds as if `tsc` passed and `bun build` bundled `main.ts` as
    /// it is, so that a bundle holds the text of the entry.
    fn build_step(
        &mut self,
        src: &std::path::Path,
        out: &std::path::Path,
        step: crate::sandbox::BuildStep,
    ) -> io::Result<crate::generator::Step> {
        use crate::sandbox::BuildStep;
        let mut command = std::process::Command::new("sh");
        let (name, script) = match step {
            BuildStep::TypeCheck => ("tsc", format!("test -f {}/main.ts", src.display())),
            BuildStep::Bundle => (
                "bun build",
                format!("cp {}/main.ts {}/app.js", src.display(), out.display()),
            ),
        };
        command.args(["-c", &script]);
        Ok(crate::generator::Step {
            name,
            command,
            cgroup: None,
        })
    }

    fn start_fetcher(
        &mut self,
        images: Option<&std::path::Path>,
        prefix: &str,
    ) -> io::Result<crate::net::FetcherLink> {
        if self.failing.load(Ordering::Relaxed) {
            return Err(io::Error::other("no such program"));
        }
        let (ours, theirs) = UnixStream::pair()?;
        let (_, viewwire) = UnixStream::pair()?;
        let channel = Channel {
            stream: theirs,
            viewwire,
            received: Vec::new(),
            requests: 0,
        };
        self.fetchers.lock().unwrap().push((
            channel,
            images.map(std::path::Path::to_path_buf),
            prefix.to_owned(),
        ));
        crate::net::FetcherLink::over(ours)
    }

    fn start_agent(
        &mut self,
        config: &crate::agent::ModelConfig,
    ) -> io::Result<crate::agent::AgentLink> {
        if self.failing.load(Ordering::Relaxed) {
            return Err(io::Error::other("no such program"));
        }
        let (ours, theirs) = UnixStream::pair()?;
        let (_, viewwire) = UnixStream::pair()?;
        self.agents.lock().unwrap().push(Channel {
            stream: theirs,
            viewwire,
            received: Vec::new(),
            requests: 0,
        });
        crate::agent::AgentLink::over(ours, config)
    }

    fn start_with(&mut self, entry: &RegisteredApp, files: &[GivenFile]) -> io::Result<Started> {
        self.given
            .lock()
            .unwrap()
            .push((entry.program, files.to_vec()));
        self.start(entry)
    }

    fn start(&mut self, entry: &RegisteredApp) -> io::Result<Started> {
        if self.failing.load(Ordering::Relaxed) {
            return Err(io::Error::other("no such program"));
        }
        // Not the color of the app's icon, so that the two can be told
        // apart on the screen.
        let mut app = StandIn::new(!entry.color & 0xff_ffff);
        if self.asking_focus.load(Ordering::Relaxed) {
            app = app.asking_focus();
        }
        self.started
            .lock()
            .unwrap()
            .push((entry.program, app.clone()));
        let with_channel = self.channel_for_all.load(Ordering::Relaxed);
        let system = if entry.permissions.is_empty() && !with_channel {
            None
        } else {
            let (ours, theirs) = UnixStream::pair()?;
            let (viewwire_ours, viewwire_theirs) = UnixStream::pair()?;
            self.channels.lock().unwrap().push((
                entry.program,
                Channel {
                    stream: theirs,
                    viewwire: viewwire_theirs,
                    received: Vec::new(),
                    requests: 0,
                },
            ));
            Some(SystemLink::new(ours, viewwire_ours)?)
        };
        Ok(Started {
            app: Box::new(app),
            system,
            log: None,
        })
    }
}
