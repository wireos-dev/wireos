//! The notice a public demo shows as it starts: that nothing is kept.
//! The service draws it over everything, the bar included, so no app can
//! hide it or draw one like it, and it takes every press until the user
//! taps OK.

use viewwire_sdk::{
    Font, HorizontalAlignment, LayerId, PointerEvent, PointerPhase, Props, Rect, SceneProxy, Text,
    hex, rect, rgba,
};

/// The variable that says the system runs as a public demo, as
/// `start-world.sh --demo` and `install-world.sh --demo` set it.
pub const DEMO_VARIABLE: &str = "WIREOS_DEMO";

/// What the notice says: "Demo version: all app data will be lost once
/// you close the web page.", in lines, since a text layer does not wrap.
pub const DEMO_TITLE: &str = "Demo version";
pub const DEMO_LINES: [&str; 2] = ["All app data will be lost", "once you close the web page."];
/// The height of a line of the notice: about 1.4 times [`FONT_SIZE`].
const LINE_HEIGHT: f32 = 24.0;

/// An alert of iOS's: white, its label color, and its system blue.
const PANEL_COLOR: u32 = 0xffffff;
const TEXT_COLOR: u32 = 0x1c1c1e;
const BUTTON_COLOR: u32 = 0x007aff;
const BUTTON_TEXT_COLOR: u32 = 0xffffff;
/// The panel, in logical pixels: picked to hold the title, the two lines,
/// and the button with [`MARGIN`] around them. In a viewport too narrow
/// for it and the margins, it is narrower.
const PANEL_WIDTH: f32 = 360.0;
const PANEL_HEIGHT: f32 = 168.0;
/// The space around the panel's contents, and at least between the panel
/// and the edges of the viewport: picked.
const MARGIN: f32 = 16.0;
/// The OK button: picked.
const BUTTON_WIDTH: f32 = 120.0;
const BUTTON_HEIGHT: f32 = 40.0;
/// The body text of iOS's Human Interface Guidelines.
const FONT_SIZE: f32 = 17.0;
/// The panel's corners, about those of iOS's alert, and the button's:
/// picked.
const PANEL_RADIUS: f32 = 14.0;
const BUTTON_RADIUS: f32 = 8.0;
/// The dimming of everything behind the notice: darker than the system
/// menu's, since nothing behind the notice can be used until it is gone.
/// Picked.
const SCRIM_ALPHA: f32 = 0.55;
/// The space above the title, beyond [`MARGIN`], and between the title
/// and the lines under it: picked.
const TITLE_TOP: f32 = 4.0;
const TITLE_GAP: f32 = 8.0;

/// Whether the environment says the system runs as a public demo.
pub fn demo_from_env() -> bool {
    std::env::var(DEMO_VARIABLE).is_ok_and(|value| value == "1")
}

/// The notice's layers, while it shows.
pub struct Notice {
    scrim: LayerId,
    panel: LayerId,
    /// The title, then each line.
    text: Vec<LayerId>,
    button: LayerId,
    /// The pointer that went down on OK.
    pressed: Option<u32>,
}

/// The panel's frame in a viewport of `size`: centered, and no wider than
/// the viewport leaves room for.
fn panel_frame((width, height): (f32, f32)) -> Rect {
    let panel_width = PANEL_WIDTH.min(width - 2.0 * MARGIN).max(0.0);
    rect(
        (width - panel_width) / 2.0,
        ((height - PANEL_HEIGHT) / 2.0).max(0.0),
        panel_width,
        PANEL_HEIGHT,
    )
}

impl Notice {
    /// The notice for a viewport of `size`, with no parent yet.
    pub fn new(ui: &mut SceneProxy, size: (f32, f32)) -> Notice {
        let scrim = ui.create_layer(Props::new());
        let panel = ui.create_layer(
            Props::new()
                .background_color(hex(PANEL_COLOR))
                .corner_radius(PANEL_RADIUS),
        );
        let title = Font::new("sans-serif", FONT_SIZE).weight(600);
        let body = Font::new("sans-serif", FONT_SIZE);
        let lines = [(DEMO_TITLE, title)]
            .into_iter()
            .chain(DEMO_LINES.map(|line| (line, body.clone())));
        let text: Vec<LayerId> = lines
            .map(|(line, font)| {
                ui.create_layer(
                    Props::new()
                        .text(
                            Text::new(line)
                                .font(font)
                                .align(HorizontalAlignment::Center),
                        )
                        .text_color(hex(TEXT_COLOR)),
                )
            })
            .collect();
        let button = ui.create_layer(
            Props::new()
                .background_color(hex(BUTTON_COLOR))
                .corner_radius(BUTTON_RADIUS)
                .text(
                    Text::new("OK")
                        .font(Font::new("sans-serif", FONT_SIZE).weight(600))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(BUTTON_TEXT_COLOR)),
        );
        let children: Vec<LayerId> = text.iter().copied().chain([button]).collect();
        ui.set_children(panel, &children);
        ui.set_children(scrim, &[panel]);
        let mut notice = Notice {
            scrim,
            panel,
            text,
            button,
            pressed: None,
        };
        notice.resize(ui, size);
        notice
    }

    /// The layer to put on the screen, over everything.
    pub fn layer(&self) -> LayerId {
        self.scrim
    }

    /// The OK button's layer.
    #[cfg(test)]
    pub fn button(&self) -> LayerId {
        self.button
    }

    /// Follows a viewport of `size`.
    pub fn resize(&mut self, ui: &mut SceneProxy, (width, height): (f32, f32)) {
        let scrim = rect(0.0, 0.0, width, height);
        ui.set(
            self.scrim,
            Props::new()
                .frame(scrim)
                .background_color(rgba(0.0, 0.0, 0.0, SCRIM_ALPHA)),
        );
        let panel = panel_frame((width, height));
        ui.set(self.panel, Props::new().frame(panel));
        let inner = panel.width - 2.0 * MARGIN;
        for (index, &line) in self.text.iter().enumerate() {
            let gap = if index == 0 { 0.0 } else { TITLE_GAP };
            let y = MARGIN + TITLE_TOP + index as f32 * LINE_HEIGHT + gap;
            ui.set(
                line,
                Props::new().frame(rect(MARGIN, y, inner.max(0.0), LINE_HEIGHT)),
            );
        }
        ui.set(
            self.button,
            Props::new().frame(rect(
                (panel.width - BUTTON_WIDTH) / 2.0,
                panel.height - MARGIN - BUTTON_HEIGHT,
                BUTTON_WIDTH,
                BUTTON_HEIGHT,
            )),
        );
    }

    /// Takes a pointer event, which is the notice's wherever it is, and
    /// returns whether OK was tapped: pressed and released on it.
    pub fn pointer(&mut self, ui: &SceneProxy, event: &PointerEvent) -> bool {
        let on_button = event
            .layer
            .is_some_and(|layer| ui.is_within(layer, self.button));
        match event.phase {
            PointerPhase::Down if on_button => self.pressed = Some(event.pointer_id),
            PointerPhase::Up | PointerPhase::Cancel => {
                let was = self.pressed.take() == Some(event.pointer_id);
                return was && on_button && event.phase == PointerPhase::Up;
            }
            _ => {}
        }
        false
    }

    /// Removes the notice.
    pub fn remove(self, ui: &mut SceneProxy) {
        ui.remove(self.scrim);
    }
}
