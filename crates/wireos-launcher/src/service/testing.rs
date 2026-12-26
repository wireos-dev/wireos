//! What the service's tests look at the screen with: a display's scene,
//! as the display itself keeps it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use viewwire_display::{DrawCommand, Scene};
use viewwire_sdk::{LayerId, PointerEvent, Props, Rect, SceneGraphApp, SceneProxy, hex, rect};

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
}

impl StandIn {
    pub fn new(color: u32) -> StandIn {
        StandIn {
            color,
            root: None,
            log: Arc::default(),
            ended: Arc::default(),
        }
    }

    /// The viewports and the pointer events the app saw, in order.
    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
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

    fn finished(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }
}
