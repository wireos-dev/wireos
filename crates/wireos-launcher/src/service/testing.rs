//! What the service's tests look at the screen with: a display's scene,
//! as the display itself keeps it.

use viewwire_display::{DrawCommand, Scene};
use viewwire_sdk::{LayerId, Rect, SceneProxy, hex};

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
