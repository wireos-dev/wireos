//! Trying a generated app before the user sees it: the app is started
//! as any app is, in its sandbox, but shown on a display that no one
//! sees, a scene kept here; the model's taps and typing are made on it,
//! and what it drew is described in words, with what the app wrote to
//! its standard error, for the model to read.
//!
//! The app's process is untrusted as any app's is; what it drew is text
//! for the model and nothing else. While it is tried it reaches no
//! network: no user is there to allow a host.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use viewwire_display::{DrawCommand, Scene};
use viewwire_sdk::{
    LayerId, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy, TextFieldEvent,
    TextFieldEventKind,
};

use super::log::AppLog;
use crate::system_channel::SystemLink;

/// How long the app is given to draw after it starts, and after each
/// action that does not say how long to wait.
pub const SETTLE: Duration = Duration::from_millis(1500);
pub const AFTER_ACTION: Duration = Duration::from_millis(700);

/// The most actions of one trial, and the longest wait.
pub const MAX_ACTIONS: usize = 12;
pub const MAX_WAIT_MS: u64 = 10_000;

/// The most lines of a description of the screen.
pub const MAX_LINES: usize = 160;

/// What the model asks to do to the app as it is tried.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Tap the middle of the text drawn that is `text`, or else that
    /// holds it.
    TapText(String),
    /// Tap at a point.
    TapAt(f32, f32),
    /// Type `text` into the text field whose placeholder is `field`, or
    /// the first if it is empty, and press Enter if `submit`.
    Type {
        field: String,
        text: String,
        submit: bool,
    },
    /// Let the time pass.
    Wait(u64),
}

impl Action {
    /// The actions of `value`, the model's list, or why it cannot be
    /// taken.
    pub fn list(value: Option<&Value>) -> Result<Vec<Action>, String> {
        let Some(value) = value else {
            return Ok(Vec::new());
        };
        let items = value.as_array().ok_or("actions is not a list")?;
        if items.len() > MAX_ACTIONS {
            return Err(format!("at most {MAX_ACTIONS} actions"));
        }
        let text = |item: &Value, key: &str| -> Option<String> {
            let text = item.get(key)?.as_str()?;
            (text.len() <= 1000).then(|| text.to_owned())
        };
        items
            .iter()
            .map(|item| match item.get("kind").and_then(Value::as_str) {
                Some("tap") => match (text(item, "text"), item.get("x"), item.get("y")) {
                    (Some(text), _, _) if !text.is_empty() => Ok(Action::TapText(text)),
                    (_, Some(x), Some(y)) => {
                        let (Some(x), Some(y)) = (x.as_f64(), y.as_f64()) else {
                            return Err("x and y are numbers".to_owned());
                        };
                        Ok(Action::TapAt(x as f32, y as f32))
                    }
                    _ => Err("a tap names a text, or x and y".to_owned()),
                },
                Some("type") => Ok(Action::Type {
                    field: text(item, "field").unwrap_or_default(),
                    text: text(item, "text").ok_or("type needs a text")?,
                    submit: item.get("submit") == Some(&Value::Bool(true)),
                }),
                Some("wait") => {
                    let ms = item
                        .get("ms")
                        .and_then(Value::as_u64)
                        .ok_or("wait needs ms")?;
                    Ok(Action::Wait(ms.min(MAX_WAIT_MS)))
                }
                _ => Err("an action's kind is tap, type, or wait".to_owned()),
            })
            .collect()
    }

    fn describe(&self) -> String {
        match self {
            Action::TapText(text) => format!("tapping {text:?}"),
            Action::TapAt(x, y) => format!("tapping at {x:.0},{y:.0}"),
            Action::Type { text, submit, .. } => {
                format!("typing {text:?}{}", if *submit { " and Enter" } else { "" })
            }
            Action::Wait(ms) => format!("waiting {ms} ms"),
        }
    }
}

/// An app being tried.
pub struct Trial {
    ui: SceneProxy,
    scene: Scene,
    app: Box<dyn SceneGraphApp>,
    system: Option<SystemLink>,
    log: Option<AppLog>,
    started: Instant,
    actions: VecDeque<Action>,
    /// When the next action is taken, or the trial ends.
    next_at: Instant,
    /// What the last action was, to say in the next description.
    last: String,
    /// The descriptions of the screen so far.
    seen: Vec<String>,
    /// Problems with the actions, such as a text that is not drawn.
    problems: Vec<String>,
    pointer: u32,
}

/// What came of a trial.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Whether the app was still running at the end.
    pub running: bool,
    /// What the app wrote to its standard error.
    pub log: String,
    pub text: String,
}

impl Trial {
    /// Starts trying `app`, in a viewport of `size`, with `actions`.
    pub fn start(
        mut app: Box<dyn SceneGraphApp>,
        system: Option<SystemLink>,
        log: Option<AppLog>,
        size: (f32, f32),
        actions: Vec<Action>,
    ) -> Trial {
        let mut ui = SceneProxy::new();
        ui.set_viewport(size.0, size.1);
        app.start(&mut ui);
        let now = Instant::now();
        let mut trial = Trial {
            ui,
            scene: Scene::new(),
            app,
            system,
            log,
            started: now,
            actions: actions.into(),
            next_at: now + SETTLE,
            last: "after it started".to_owned(),
            seen: Vec::new(),
            problems: Vec::new(),
            pointer: 0,
        };
        trial.apply();
        trial
    }

    fn now_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    fn apply(&mut self) {
        if let Some(transaction) = self.ui.take_transaction() {
            let now = self.now_ms();
            // The app's link checked it already: it was applied to a
            // scene as this one.
            let _ = self.scene.apply(&transaction, now);
        }
    }

    /// Lets the app run; returns the report once the trial is over.
    pub fn poll(&mut self) -> Option<Report> {
        self.app.tick(&mut self.ui);
        self.answer_requests();
        self.apply();
        if self.app.finished() {
            return Some(self.report(false));
        }
        if Instant::now() < self.next_at {
            return None;
        }
        let described = self.describe();
        self.seen
            .push(format!("The screen {}:\n{described}", self.last));
        let Some(action) = self.actions.pop_front() else {
            return Some(self.report(true));
        };
        self.last = format!("after {}", action.describe());
        let wait = match &action {
            Action::Wait(ms) => Duration::from_millis(*ms),
            _ => AFTER_ACTION,
        };
        self.act(action);
        self.apply();
        self.next_at = Instant::now() + wait;
        None
    }

    /// Answers what the app asks of the system while it is tried: no
    /// host may be reached, since no user can allow one.
    fn answer_requests(&mut self) {
        let Some(link) = &mut self.system else {
            return;
        };
        for _ in 0..32 {
            let Some(request) = link.receive() else { break };
            let Ok(request) = serde_json::from_slice::<Value>(&request) else {
                continue;
            };
            let Some(id) = request.get("id") else {
                continue;
            };
            let response = json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": crate::system_channel::REFUSED,
                    "message": "no network while the app is tried: the user is asked to allow \
                                each host when they open it",
                },
            });
            link.send(response.to_string().as_bytes());
        }
    }

    fn tap(&mut self, x: f32, y: f32) {
        let now = self.now_ms();
        let layer = self.scene.hit_test(x, y, now).and_then(LayerId::from_wire);
        self.pointer += 1;
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let event = PointerEvent::new(phase, self.pointer, x, y, layer);
            self.app.pointer(&mut self.ui, &event);
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::TapAt(x, y) => self.tap(x, y),
            Action::TapText(text) => match self.find_text(&text) {
                Some((x, y)) => self.tap(x, y),
                None => self
                    .problems
                    .push(format!("no text {text:?} was drawn to tap")),
            },
            Action::Type {
                field,
                text,
                submit,
            } => {
                let now = self.now_ms();
                let fields = self.scene.text_fields(now);
                let found = fields
                    .iter()
                    .find(|placed| field.is_empty() || placed.field.placeholder == field);
                let Some(placed) = found else {
                    self.problems
                        .push(format!("no text field {field:?} is shown to type into"));
                    return;
                };
                let Some(layer) = LayerId::from_wire(placed.id) else {
                    return;
                };
                let revision = placed.field.revision;
                let chars = text.chars().count() as u32;
                let mut kinds = vec![TextFieldEventKind::Focus, TextFieldEventKind::Change];
                if submit {
                    kinds.push(TextFieldEventKind::Submit);
                }
                for kind in kinds {
                    let event = TextFieldEvent {
                        layer,
                        kind,
                        value: text.clone(),
                        revision,
                        selection: (chars, chars),
                    };
                    self.app.text_field(&mut self.ui, &event);
                }
            }
            Action::Wait(_) => {}
        }
    }

    /// The middle of the drawn text that is `text`, or else of the first
    /// that holds it.
    fn find_text(&self, text: &str) -> Option<(f32, f32)> {
        let drawn = self.drawn();
        let middle = |command: &DrawCommand| match command {
            DrawCommand::Text { quad, text: t, .. } => {
                let [x, y, _, w] = quad.transform.project(quad.width / 2.0, quad.height / 2.0);
                Some((t.content.clone(), (x / w, y / w)))
            }
            _ => None,
        };
        let texts: Vec<(String, (f32, f32))> = drawn.iter().filter_map(middle).collect();
        (texts.iter().find(|(content, _)| content == text))
            .or_else(|| texts.iter().find(|(content, _)| content.contains(text)))
            .map(|(_, at)| *at)
    }

    fn drawn(&self) -> Vec<DrawCommand> {
        let mut commands = Vec::new();
        self.scene.draw(self.now_ms(), &mut commands);
        DrawCommand::flatten_offscreen(&commands)
    }

    /// What is on the screen now, in words: a line for each box, text,
    /// picture, and text field, in the order they are drawn.
    fn describe(&self) -> String {
        let (width, height) = self.ui.viewport();
        let mut lines = Vec::new();
        let rect = |quad: &viewwire_display::Quad| {
            let corner = |x, y| {
                let [x, y, _, w] = quad.transform.project(x, y);
                (x / w, y / w)
            };
            let (x0, y0) = corner(0.0, 0.0);
            let (x1, y1) = corner(quad.width, quad.height);
            (x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs())
        };
        let shown = |(x, y, w, h): (f32, f32, f32, f32)| {
            w >= 1.0 && h >= 1.0 && x < width && y < height && x + w > 0.0 && y + h > 0.0
        };
        let color = |c: &viewwire_display::Color| {
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let mut text = format!(
                "#{:02x}{:02x}{:02x}",
                byte(c.red),
                byte(c.green),
                byte(c.blue)
            );
            if c.alpha < 0.99 {
                let _ = write!(text, " at {:.0}%", c.alpha * 100.0);
            }
            text
        };
        let at = |(x, y, w, h): (f32, f32, f32, f32)| format!("{x:.0},{y:.0} {w:.0}x{h:.0}");
        for command in self.drawn() {
            match &command {
                DrawCommand::Fill { quad, color: c, .. } if c.alpha > 0.02 => {
                    let r = rect(quad);
                    if shown(r) {
                        let round = if quad.corner_radius > 0.5 {
                            format!(" round {:.0}", quad.corner_radius)
                        } else {
                            String::new()
                        };
                        lines.push(format!("box {} {}{round}", at(r), color(c)));
                    }
                }
                DrawCommand::Gradient { quad, .. } => {
                    let r = rect(quad);
                    if shown(r) {
                        lines.push(format!("gradient {}", at(r)));
                    }
                }
                DrawCommand::Image { quad, url, .. } => {
                    let r = rect(quad);
                    if shown(r) {
                        lines.push(format!("picture {} {url}", at(r)));
                    }
                }
                DrawCommand::Text {
                    quad,
                    text,
                    color: c,
                    ..
                } => {
                    let r = rect(quad);
                    if shown(r) && !text.content.is_empty() {
                        let content: String = text.content.chars().take(120).collect();
                        lines.push(format!(
                            "text {content:?} {} size {:.0} {}",
                            at(r),
                            text.font.size,
                            color(c)
                        ));
                    } else if !shown(r) && !text.content.is_empty() {
                        let content: String = text.content.chars().take(40).collect();
                        lines.push(format!("text {content:?} off the screen at {}", at(r)));
                    }
                }
                _ => {}
            }
        }
        for field in self.scene.text_fields(self.now_ms()) {
            let [x, y, _, w] = field.transform.project(0.0, 0.0);
            lines.push(format!(
                "text field {:.0},{:.0} {:.0}x{:.0} placeholder {:?} text {:?}",
                x / w,
                y / w,
                field.width,
                field.height,
                field.field.placeholder,
                field.field.value.chars().take(80).collect::<String>()
            ));
        }
        let total = lines.len();
        if total == 0 {
            return format!("nothing is drawn on the {width:.0}x{height:.0} screen");
        }
        if total > MAX_LINES {
            lines.truncate(MAX_LINES);
            lines.push(format!("… and {} more", total - MAX_LINES));
        }
        format!(
            "{width:.0}x{height:.0}, back to front:\n{}",
            lines.join("\n")
        )
    }

    fn report(&mut self, running: bool) -> Report {
        if !running {
            let described = self.describe();
            self.seen.push(format!(
                "The screen when the app ended, {}:\n{described}",
                self.last
            ));
        }
        let mut text = String::new();
        // The last screen whole, and the ones before it as far as they
        // fit.
        let count = self.seen.len();
        for (at, seen) in self.seen.iter().enumerate() {
            if at + 1 < count && seen.len() > 2000 {
                let cut: String = seen.chars().take(2000).collect();
                let _ = writeln!(text, "{cut}\n…\n");
            } else {
                let _ = writeln!(text, "{seen}\n");
            }
        }
        for problem in &self.problems {
            let _ = writeln!(text, "Problem: {problem}");
        }
        Report {
            running,
            log: self.log.as_ref().map(AppLog::text).unwrap_or_default(),
            text,
        }
    }

    /// Stops the app.
    pub fn stop(self) {
        drop(self);
    }
}
