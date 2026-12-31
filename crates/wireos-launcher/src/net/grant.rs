//! The question whether an app may reach a host: "‹App› wants to reach
//! api.example.com", Allow or Don't allow. The service draws it, over
//! everything, the bar included, as it draws the demo's notice, so no
//! app can hide it, draw over it, or draw one like it; and it takes
//! every press until it is answered. A tap counts only once the
//! question has shown for [`MIN_SHOWN`], so that a tap meant for the app
//! beneath, as the question appears, does not answer it.

use std::time::{Duration, Instant};

use viewwire_sdk::{
    Font, HorizontalAlignment, LayerId, PointerEvent, PointerPhase, Props, Rect, SceneProxy, Text,
    hex, rect, rgba,
};

/// How long the question shows before a tap answers it: picked, longer
/// than a tap meant for what was under it takes to land.
pub const MIN_SHOWN: Duration = Duration::from_millis(600);
/// What the buttons say.
pub const ALLOW: &str = "Allow";
pub const DONT_ALLOW: &str = "Don\u{2019}t allow";

// The panel's measures, in logical pixels, picked near an alert of iOS's
// dark appearance; nothing was measured for them.
const PANEL_WIDTH: f32 = 380.0;
const PANEL_HEIGHT: f32 = 196.0;
const MARGIN: f32 = 18.0;
/// About 1.4 times [`FONT_SIZE`].
const LINE_HEIGHT: f32 = 24.0;
const BUTTON_HEIGHT: f32 = 40.0;
const GAP: f32 = 12.0;
/// The body text of iOS's Human Interface Guidelines.
const FONT_SIZE: f32 = 17.0;
/// The smaller line under the host.
const NOTE_FONT_SIZE: f32 = 14.0;
const PANEL_RADIUS: f32 = 16.0;
const BUTTON_RADIUS: f32 = 10.0;
/// iOS's dark appearance: the panel, a secondary button, the system blue,
/// the yellow that marks the host, and the secondary label.
const PANEL_COLOR: u32 = 0x1c1c1e;
const REFUSE_COLOR: u32 = 0x3a3a3c;
const ALLOW_COLOR: u32 = 0x0a84ff;
const HOST_COLOR: u32 = 0xffd60a;
const NOTE_COLOR: u32 = 0xa1a1a6;

/// The question's layers, while it shows.
pub struct GrantPanel {
    scrim: LayerId,
    panel: LayerId,
    lines: Vec<LayerId>,
    refuse: LayerId,
    allow: LayerId,
    pressed: Option<(u32, bool)>,
    shown_at: Instant,
}

fn panel_frame((width, height): (f32, f32)) -> Rect {
    let panel_width = PANEL_WIDTH.min(width - 2.0 * MARGIN).max(0.0);
    rect(
        (width - panel_width) / 2.0,
        ((height - PANEL_HEIGHT) / 2.0).max(0.0),
        panel_width,
        PANEL_HEIGHT,
    )
}

fn text_layer(ui: &mut SceneProxy, text: &str, font: Font, color: u32) -> LayerId {
    ui.create_layer(
        Props::new()
            .text(
                Text::new(text)
                    .font(font)
                    .align(HorizontalAlignment::Center),
            )
            .text_color(hex(color)),
    )
}

fn button(ui: &mut SceneProxy, text: &str, background: u32, color: u32) -> LayerId {
    ui.create_layer(
        Props::new()
            .background_color(hex(background))
            .corner_radius(BUTTON_RADIUS)
            .text(
                Text::new(text)
                    .font(Font::new("sans-serif", FONT_SIZE).weight(600))
                    .align(HorizontalAlignment::Center),
            )
            .text_color(hex(color)),
    )
}

impl GrantPanel {
    /// The question whether `app` may reach `host`, for a viewport of
    /// `size`, with no parent yet.
    pub fn new(ui: &mut SceneProxy, size: (f32, f32), app: &str, host: &str) -> GrantPanel {
        let scrim = ui.create_layer(Props::new());
        let panel = ui.create_layer(
            Props::new()
                .background_color(hex(PANEL_COLOR))
                .corner_radius(PANEL_RADIUS),
        );
        let body = Font::new("sans-serif", FONT_SIZE);
        let lines = vec![
            text_layer(
                ui,
                &format!("{app} wants to reach"),
                body.clone().weight(600),
                0xffffff,
            ),
            text_layer(ui, host, Font::new("monospace", FONT_SIZE), HOST_COLOR),
            text_layer(
                ui,
                "for this session, to fetch data or pictures.",
                Font::new("sans-serif", NOTE_FONT_SIZE),
                NOTE_COLOR,
            ),
        ];
        let refuse = button(ui, DONT_ALLOW, REFUSE_COLOR, 0xffffff);
        let allow = button(ui, ALLOW, ALLOW_COLOR, 0xffffff);
        let children: Vec<LayerId> = lines.iter().copied().chain([refuse, allow]).collect();
        ui.set_children(panel, &children);
        ui.set_children(scrim, &[panel]);
        let mut question = GrantPanel {
            scrim,
            panel,
            lines,
            refuse,
            allow,
            pressed: None,
            shown_at: Instant::now(),
        };
        question.resize(ui, size);
        question
    }

    /// The layer to put on the screen, over everything.
    pub fn layer(&self) -> LayerId {
        self.scrim
    }

    /// The buttons' layers, Don't allow and Allow.
    #[cfg(test)]
    pub fn buttons(&self) -> (LayerId, LayerId) {
        (self.refuse, self.allow)
    }

    /// Lets a tap answer it at once, as if it had shown long enough.
    #[cfg(test)]
    pub fn age(&mut self) {
        self.shown_at -= MIN_SHOWN;
    }

    /// Follows a viewport of `size`.
    pub fn resize(&mut self, ui: &mut SceneProxy, (width, height): (f32, f32)) {
        ui.set(
            self.scrim,
            Props::new()
                .frame(rect(0.0, 0.0, width, height))
                .background_color(rgba(0.0, 0.0, 0.0, 0.6)),
        );
        let panel = panel_frame((width, height));
        ui.set(self.panel, Props::new().frame(panel));
        let inner = (panel.width - 2.0 * MARGIN).max(0.0);
        for (index, &line) in self.lines.iter().enumerate() {
            let y = MARGIN + index as f32 * (LINE_HEIGHT + 4.0);
            ui.set(
                line,
                Props::new().frame(rect(MARGIN, y, inner, LINE_HEIGHT)),
            );
        }
        let half = ((inner - GAP) / 2.0).max(0.0);
        let y = panel.height - MARGIN - BUTTON_HEIGHT;
        ui.set(
            self.refuse,
            Props::new().frame(rect(MARGIN, y, half, BUTTON_HEIGHT)),
        );
        ui.set(
            self.allow,
            Props::new().frame(rect(MARGIN + half + GAP, y, half, BUTTON_HEIGHT)),
        );
    }

    /// Takes a pointer event, which is the question's wherever it is,
    /// and returns the answer once a button was tapped: pressed and
    /// released on it, after the question had shown long enough.
    pub fn pointer(&mut self, ui: &SceneProxy, event: &PointerEvent) -> Option<bool> {
        let on = |button: LayerId| event.layer.is_some_and(|layer| ui.is_within(layer, button));
        let target = if on(self.allow) {
            Some(true)
        } else if on(self.refuse) {
            Some(false)
        } else {
            None
        };
        match event.phase {
            PointerPhase::Down => {
                let ready = self.shown_at.elapsed() >= MIN_SHOWN;
                self.pressed = target
                    .filter(|_| ready)
                    .map(|allow| (event.pointer_id, allow));
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                let pressed = self.pressed.take();
                if event.phase == PointerPhase::Up
                    && let Some((pointer, allow)) = pressed
                    && pointer == event.pointer_id
                    && target == Some(allow)
                {
                    return Some(allow);
                }
            }
            _ => {}
        }
        None
    }

    /// Removes the question.
    pub fn remove(self, ui: &mut SceneProxy) {
        ui.remove(self.scrim);
    }
}
