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
    GestureEvent, GesturePhase, LayerId, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy,
    TextFieldEvent, TextFieldEventKind,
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

/// How far apart, in logical pixels, the points are that a tap which
/// changed nothing is hit-tested at, along its row and column, to find
/// how far the layer that took it reaches. Picked: the report gives
/// whole pixels, and 2 keeps a screen of 1000 by 1000 to 1000 tests.
const SCAN_STEP: f32 = 2.0;
/// The most texts that a report of such a tap names as covered by the
/// layer that took it, and the most characters of each. Picked to keep
/// the line short; one or two are enough to recognize the place.
const COVERED_TEXTS: usize = 3;
const COVERED_CHARS: usize = 30;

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
    /// Press at a point, or the middle of the text drawn that is
    /// `from`, move to another point, and release there, as a finger
    /// drags.
    Drag { from: Start, to: (f32, f32) },
    /// Let the time pass.
    Wait(u64),
}

/// Where a drag starts.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// The middle of the text drawn that is this, or else that holds it.
    Text(String),
    At(f32, f32),
}

/// How many moves a drag of the trial makes on the way, evenly spaced:
/// enough that a widget which follows each move, or counts a slop
/// before it drags, sees a path rather than a jump. Picked.
const DRAG_STEPS: u16 = 12;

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
                Some("drag") => {
                    let number = |key: &str| item.get(key).and_then(Value::as_f64);
                    let to = match (number("to_x"), number("to_y")) {
                        (Some(x), Some(y)) => (x as f32, y as f32),
                        _ => return Err("a drag needs to_x and to_y".to_owned()),
                    };
                    let from = match (text(item, "text"), number("x"), number("y")) {
                        (Some(text), _, _) if !text.is_empty() => Start::Text(text),
                        (_, Some(x), Some(y)) => Start::At(x as f32, y as f32),
                        _ => return Err("a drag starts at a text, or x and y".to_owned()),
                    };
                    Ok(Action::Drag { from, to })
                }
                _ => Err("an action's kind is tap, type, drag, or wait".to_owned()),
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
            Action::Drag { from, to } => {
                let start = match from {
                    Start::Text(text) => format!("{text:?}"),
                    Start::At(x, y) => format!("{x:.0},{y:.0}"),
                };
                format!("dragging from {start} to {:.0},{:.0}", to.0, to.1)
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
    /// The screen as it was described before the action being taken.
    before: String,
    /// The last tap, if it is not yet known whether it changed the
    /// screen: the screen before it, and what to say if it did not.
    tapped: Option<(String, String)>,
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
            before: String::new(),
            tapped: None,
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
        if let Some((before, missed)) = self.tapped.take()
            && before == described
        {
            self.problems.push(missed);
        }
        self.seen
            .push(format!("The screen {}:\n{described}", self.last));
        self.before = described;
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
        let hit = self.scene.hit_test(x, y, now);
        let missed = self.what_took(&format!("the tap at {x:.0},{y:.0}"), x, y, hit);
        self.tapped = Some((std::mem::take(&mut self.before), missed));
        let layer = hit.and_then(LayerId::from_wire);
        self.pointer += 1;
        for (phase, on_display) in [
            (PointerPhase::Down, viewwire_display::PointerPhase::Down),
            (PointerPhase::Up, viewwire_display::PointerPhase::Up),
        ] {
            // As a display does: the scene follows the press first, which
            // flips a toggle or moves another gesture value by itself,
            // and the app hears the press and then what it moved.
            self.scene
                .pointer(on_display, self.pointer, hit, (x, y), self.now_ms());
            let event = PointerEvent::new(phase, self.pointer, x, y, layer);
            self.app.pointer(&mut self.ui, &event);
            self.send_gestures();
        }
        // A finger leaves after it is lifted: no hover look stays.
        self.scene.pointer(
            viewwire_display::PointerPhase::Leave,
            self.pointer,
            None,
            (x, y),
            self.now_ms(),
        );
    }

    /// Drags from `from` to `to`: presses, moves there in
    /// [`DRAG_STEPS`] steps, and releases, as a display passes a finger's
    /// events, the scene first.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        let now = self.now_ms();
        let hit = self.scene.hit_test(from.0, from.1, now);
        let what = format!(
            "the drag from {:.0},{:.0} to {:.0},{:.0}",
            from.0, from.1, to.0, to.1
        );
        let missed = self.what_took(&what, from.0, from.1, hit);
        self.tapped = Some((std::mem::take(&mut self.before), missed));
        self.pointer += 1;
        let steps = f32::from(DRAG_STEPS);
        let path = (1..=DRAG_STEPS).map(|step| {
            let along = f32::from(step) / steps;
            (
                from.0 + (to.0 - from.0) * along,
                from.1 + (to.1 - from.1) * along,
            )
        });
        let events = std::iter::once((PointerPhase::Down, from))
            .chain(path.map(|at| (PointerPhase::Move, at)))
            .chain(std::iter::once((PointerPhase::Up, to)));
        for (phase, (x, y)) in events {
            let now = self.now_ms();
            let over = self.scene.hit_test(x, y, now);
            let on_display = match phase {
                PointerPhase::Down => viewwire_display::PointerPhase::Down,
                PointerPhase::Move => viewwire_display::PointerPhase::Move,
                _ => viewwire_display::PointerPhase::Up,
            };
            self.scene
                .pointer(on_display, self.pointer, over, (x, y), now);
            let layer = over.and_then(LayerId::from_wire);
            let event = PointerEvent::new(phase, self.pointer, x, y, layer);
            self.app.pointer(&mut self.ui, &event);
            self.send_gestures();
            self.apply();
        }
        self.scene.pointer(
            viewwire_display::PointerPhase::Leave,
            self.pointer,
            None,
            to,
            self.now_ms(),
        );
    }

    /// Tells the app of the gesture values that taps and drags moved.
    fn send_gestures(&mut self) {
        for moved in self.scene.take_gesture_events() {
            let Some(layer) = LayerId::from_wire(moved.layer) else {
                continue;
            };
            let phase = match moved.phase {
                viewwire_display::GesturePhase::Began => GesturePhase::Began,
                viewwire_display::GesturePhase::Changed => GesturePhase::Changed,
                viewwire_display::GesturePhase::Ended => GesturePhase::Ended,
            };
            let event = GestureEvent {
                phase,
                layer,
                value: moved.value,
                span: moved.span,
            };
            self.app.gesture(&mut self.ui, &event);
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
            Action::Drag { from, to } => {
                let start = match from {
                    Start::At(x, y) => Some((x, y)),
                    Start::Text(text) => {
                        let found = self.find_text(&text);
                        if found.is_none() {
                            self.problems
                                .push(format!("no text {text:?} was drawn to drag"));
                        }
                        found
                    }
                };
                if let Some(start) = start {
                    self.drag(start, to);
                }
            }
            Action::Wait(_) => {}
        }
    }

    /// What to say of `what`, a tap or a drag that pressed at `x`, `y`,
    /// which went to the layer `hit`,
    /// if it changes nothing on the screen: which layer took it, as far
    /// as it takes presses along the tap's row and column, and the texts
    /// whose presses it takes, so that a layer drawn over others, which
    /// takes their presses, is found at once.
    fn what_took(&self, what: &str, x: f32, y: f32, hit: Option<u32>) -> String {
        let tap = format!("{what} changed nothing on the screen");
        let (width, height) = self.ui.viewport();
        if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
            return format!("{tap}: it is outside the {width:.0}x{height:.0} screen");
        }
        let Some(hit) = hit else {
            return format!("{tap}: no layer is there");
        };
        let now = self.now_ms();
        let takes = |x: f32, y: f32| self.scene.hit_test(x, y, now) == Some(hit);
        // How far from (x, y) the layer still takes presses, stepping
        // by (dx, dy) to the screen's edge.
        let reach = |dx: f32, dy: f32| {
            let (mut far_x, mut far_y) = (x, y);
            loop {
                let (next_x, next_y) = (far_x + dx, far_y + dy);
                let inside = (0.0..width).contains(&next_x) && (0.0..height).contains(&next_y);
                if !inside || !takes(next_x, next_y) {
                    return (far_x, far_y);
                }
                (far_x, far_y) = (next_x, next_y);
            }
        };
        let (left, _) = reach(-SCAN_STEP, 0.0);
        let (right, _) = reach(SCAN_STEP, 0.0);
        let (_, top) = reach(0.0, -SCAN_STEP);
        let (_, bottom) = reach(0.0, SCAN_STEP);
        // The far points are the last ones that hit; the layer reaches
        // up to the next step.
        let right = (right + SCAN_STEP).min(width);
        let bottom = (bottom + SCAN_STEP).min(height);
        let whole = left <= 0.0 && top <= 0.0 && right >= width && bottom >= height;
        let mut text = format!(
            "{tap}: it went to a layer that takes presses from {left:.0},{top:.0} to \
             {right:.0},{bottom:.0}{}",
            if whole { ", the whole screen" } else { "" }
        );
        let covered: Vec<String> = (self.drawn().iter())
            .filter_map(|command| match command {
                DrawCommand::Text { quad, text, .. } if !text.content.is_empty() => {
                    let [cx, cy, _, w] =
                        quad.transform.project(quad.width / 2.0, quad.height / 2.0);
                    let (cx, cy) = (cx / w, cy / w);
                    let near = (cx - x).abs() < 0.5 && (cy - y).abs() < 0.5;
                    (!near && takes(cx, cy)).then(|| {
                        let content: String = text.content.chars().take(COVERED_CHARS).collect();
                        format!("{content:?}")
                    })
                }
                _ => None,
            })
            .collect();
        if !covered.is_empty() {
            let named: Vec<&str> = covered
                .iter()
                .take(COVERED_TEXTS)
                .map(String::as_str)
                .collect();
            let more = covered.len().saturating_sub(COVERED_TEXTS);
            let _ = write!(
                text,
                ", and the presses on the texts {}{}: if it is drawn over them, make it \
                 pointerTransparent or smaller",
                named.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            );
        }
        text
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

#[cfg(test)]
mod tests {
    use super::*;
    use viewwire_sdk::{GestureValue, Props, Text, Transform, hex, rect};

    /// An app with a button, "Add", that counts its taps in "Count N",
    /// and, if `covered`, a clear layer over the whole screen that takes
    /// every press, as a model's app had.
    struct Adding {
        covered: bool,
        add: Option<LayerId>,
        count: Option<LayerId>,
        taps: u32,
    }

    impl SceneGraphApp for Adding {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            let screen = rect(0.0, 0.0, width, height);
            let root = ui.create_layer(Props::new().frame(screen).background_color(hex(0x101418)));
            let add = ui.create_layer(
                Props::new()
                    .frame(rect(10.0, 10.0, 100.0, 40.0))
                    .text(Text::new("Add")),
            );
            let count = ui.create_layer(
                Props::new()
                    .frame(rect(10.0, 60.0, 200.0, 40.0))
                    .text(Text::new("Count 0")),
            );
            let mut children = vec![add, count];
            if self.covered {
                children.push(ui.create_layer(Props::new().frame(screen)));
            }
            ui.set_children(root, &children);
            ui.set_root(root);
            (self.add, self.count) = (Some(add), Some(count));
        }

        fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
            if event.phase == PointerPhase::Up && event.layer == self.add {
                self.taps += 1;
                let text = Text::new(&format!("Count {}", self.taps));
                ui.set(self.count.expect("started"), Props::new().text(text));
            }
        }
    }

    /// An app with a switch as ViewWire's Toggle makes it: a gesture
    /// value with snap points at 0 and 1 that a tap moves to the next,
    /// which the display flips by itself and tells the app of.
    struct Switching {
        label: Option<LayerId>,
    }

    impl SceneGraphApp for Switching {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, width, height)));
            let switch = ui.create_layer(Props::new().frame(rect(10.0, 10.0, 52.0, 32.0)));
            let label = ui.create_layer(
                Props::new()
                    .frame(rect(10.0, 60.0, 100.0, 40.0))
                    .text(Text::new("Off")),
            );
            ui.set_children(root, &[switch, label]);
            ui.set_root(root);
            let value = GestureValue::horizontal(0.0, 52.0, 0.0)
                .relative()
                .snap_points(&[0.0, 1.0])
                .tap_to_next_snap_point();
            ui.set_gesture_value(switch, value);
            self.label = Some(label);
        }

        fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) {
            if event.phase == GesturePhase::Ended {
                let text = Text::new(if event.value > 0.5 { "On" } else { "Off" });
                ui.set(self.label.expect("started"), Props::new().text(text));
            }
        }
    }

    /// An app with a card, "Card", that two paired gesture values move
    /// on the screen, as ViewWire's Draggable makes it, and that says
    /// "Dropped" once a drag ends.
    struct Dragging {
        label: Option<LayerId>,
    }

    impl SceneGraphApp for Dragging {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            let whole = || Props::new().frame(rect(0.0, 0.0, width, height));
            let board = ui.create_layer(whole());
            let across_x = ui.create_layer(whole().pointer_transparent(true));
            let across_y = ui.create_layer(whole().pointer_transparent(true));
            let card = ui.create_layer(
                Props::new()
                    .frame(rect(0.0, 0.0, 100.0, 60.0))
                    .text(Text::new("Card")),
            );
            let label = ui.create_layer(
                Props::new()
                    .frame(rect(0.0, 300.0, 100.0, 40.0))
                    .text(Text::new("Resting")),
            );
            ui.set_children(board, &[across_x, label]);
            ui.set_children(across_x, &[across_y]);
            ui.set_children(across_y, &[card]);
            ui.set_root(board);
            let moved =
                |x: f32, y: f32| Props::new().transform(Transform::new().translate(x, y, 0.0));
            let (range_x, range_y) = (width - 100.0, height - 60.0);
            let along_x = GestureValue::horizontal(0.0, range_x, 0.0)
                .relative()
                .paired()
                .bind(across_x, moved(0.0, 0.0), moved(range_x, 0.0));
            let along_y = GestureValue::vertical(0.0, range_y, 0.0)
                .relative()
                .paired()
                .bind(across_y, moved(0.0, 0.0), moved(0.0, range_y));
            ui.set_gesture_value(board, along_x);
            ui.set_gesture_value(across_x, along_y);
            self.label = Some(label);
        }

        fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) {
            if event.phase == GesturePhase::Ended {
                let text = Text::new("Dropped");
                ui.set(self.label.expect("started"), Props::new().text(text));
            }
        }
    }

    #[test]
    fn a_drag_moves_paired_gesture_values_as_on_a_display() {
        let report = run(
            Box::new(Dragging { label: None }),
            vec![Action::Drag {
                from: Start::Text("Card".into()),
                to: (250.0, 130.0),
            }],
        );
        let screens: Vec<&str> = report.text.split("The screen ").skip(1).collect();
        assert_eq!(screens.len(), 2, "{}", report.text);
        assert!(
            screens[0].contains("text \"Card\" 0,0 100x60"),
            "{}",
            screens[0]
        );
        assert!(
            screens[1].starts_with("after dragging from \"Card\" to 250,130"),
            "{}",
            screens[1]
        );
        // The card's middle went from 50,30 to 250,130.
        assert!(
            screens[1].contains("text \"Card\" 200,100 100x60"),
            "{}",
            screens[1]
        );
        assert!(screens[1].contains("text \"Dropped\""), "{}", screens[1]);
        assert!(!report.text.contains("Problem"), "{}", report.text);
    }

    #[test]
    fn a_drag_that_changes_nothing_is_said_so() {
        let report = tried(
            false,
            vec![Action::Drag {
                from: Start::At(400.0, 300.0),
                to: (500.0, 350.0),
            }],
        );
        assert!(
            report.text.contains(
                "Problem: the drag from 400,300 to 500,350 changed nothing on the screen"
            ),
            "{}",
            report.text
        );
    }

    #[test]
    fn a_drag_is_read_from_a_start_and_an_end() {
        let list = json!([
            {"kind": "drag", "text": "Card", "to_x": 10, "to_y": 20},
            {"kind": "drag", "x": 1, "y": 2, "to_x": 3, "to_y": 4},
        ]);
        assert_eq!(
            Action::list(Some(&list)),
            Ok(vec![
                Action::Drag {
                    from: Start::Text("Card".into()),
                    to: (10.0, 20.0)
                },
                Action::Drag {
                    from: Start::At(1.0, 2.0),
                    to: (3.0, 4.0)
                },
            ])
        );
        let endless = json!([{"kind": "drag", "x": 1, "y": 2}]);
        assert_eq!(
            Action::list(Some(&endless)),
            Err("a drag needs to_x and to_y".to_owned())
        );
    }

    fn run(app: Box<dyn SceneGraphApp>, actions: Vec<Action>) -> Report {
        let mut trial = Trial::start(app, None, None, (700.0, 413.0), actions);
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(report) = trial.poll() {
                return report;
            }
            assert!(Instant::now() < deadline, "the trial did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn tried(covered: bool, actions: Vec<Action>) -> Report {
        let app = Adding {
            covered,
            add: None,
            count: None,
            taps: 0,
        };
        run(Box::new(app), actions)
    }

    #[test]
    fn a_tap_moves_a_gesture_value_as_on_a_display() {
        let report = run(
            Box::new(Switching { label: None }),
            vec![Action::TapAt(36.0, 26.0), Action::TapAt(36.0, 26.0)],
        );
        let screens: Vec<&str> = report.text.split("The screen ").skip(1).collect();
        assert_eq!(screens.len(), 3, "{}", report.text);
        for (screen, shown) in screens.iter().zip(["Off", "On", "Off"]) {
            assert!(screen.contains(&format!("text {shown:?}")), "{screen}");
        }
        assert!(!report.text.contains("Problem"), "{}", report.text);
    }

    #[test]
    fn a_tap_that_changes_nothing_says_which_layer_took_it() {
        let report = tried(
            true,
            vec![Action::TapText("Add".into()), Action::TapAt(650.0, 400.0)],
        );
        let problems: Vec<&str> = (report.text.lines())
            .filter_map(|line| line.strip_prefix("Problem: "))
            .collect();
        assert_eq!(problems.len(), 2, "{}", report.text);
        assert_eq!(
            problems[0],
            "the tap at 60,30 changed nothing on the screen: it went to a layer that takes \
             presses from 0,0 to 700,413, the whole screen, and the presses on the texts \
             \"Count 0\": if it is drawn over them, make it pointerTransparent or smaller"
        );
        assert!(
            problems[1].starts_with("the tap at 650,400 changed nothing"),
            "{}",
            problems[1]
        );
        assert!(!report.text.contains("Count 1"), "{}", report.text);
    }

    #[test]
    fn a_tap_that_changes_the_screen_or_hits_nothing_is_said_so() {
        let report = tried(
            false,
            vec![
                Action::TapText("Add".into()),
                Action::TapAt(400.0, 300.0),
                Action::TapAt(-5.0, 10.0),
            ],
        );
        assert!(report.text.contains("Count 1"), "{}", report.text);
        assert!(!report.text.contains("tap at 60,30"), "{}", report.text);
        // A tap on the background changes nothing, and no text is
        // covered: each label takes its own presses.
        assert!(
            report.text.contains(
                "Problem: the tap at 400,300 changed nothing on the screen: it went to a layer \
                 that takes presses from 0,0 to 700,413, the whole screen\n"
            ),
            "{}",
            report.text
        );
        assert!(
            report.text.contains(
                "Problem: the tap at -5,10 changed nothing on the screen: it is outside the \
                 700x413 screen"
            ),
            "{}",
            report.text
        );
    }
}
