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

/// What the notice says.
pub const DEMO_TEXT: &str = "Demo version: all app data will be lost once you close the web page.";

const PANEL_COLOR: u32 = 0xffffff;
const TEXT_COLOR: u32 = 0x1c1c1e;
const BUTTON_COLOR: u32 = 0x007aff;
const BUTTON_TEXT_COLOR: u32 = 0xffffff;
const PANEL_WIDTH: f32 = 360.0;
const PANEL_HEIGHT: f32 = 168.0;
const MARGIN: f32 = 16.0;
const BUTTON_WIDTH: f32 = 120.0;
const BUTTON_HEIGHT: f32 = 40.0;
const FONT_SIZE: f32 = 17.0;

/// Whether the environment says the system runs as a public demo.
pub fn demo_from_env() -> bool {
    std::env::var(DEMO_VARIABLE).is_ok_and(|value| value == "1")
}

/// The notice's layers, while it shows.
pub struct Notice {
    scrim: LayerId,
    panel: LayerId,
    text: LayerId,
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
                .corner_radius(14.0),
        );
        let text = ui.create_layer(
            Props::new()
                .text(
                    Text::new(DEMO_TEXT)
                        .font(Font::new("sans-serif", FONT_SIZE))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(TEXT_COLOR)),
        );
        let button = ui.create_layer(
            Props::new()
                .background_color(hex(BUTTON_COLOR))
                .corner_radius(8.0)
                .text(
                    Text::new("OK")
                        .font(Font::new("sans-serif", FONT_SIZE).weight(600))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(BUTTON_TEXT_COLOR)),
        );
        ui.set_children(panel, &[text, button]);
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
                .background_color(rgba(0.0, 0.0, 0.0, 0.55)),
        );
        let panel = panel_frame((width, height));
        ui.set(self.panel, Props::new().frame(panel));
        let inner = panel.width - 2.0 * MARGIN;
        ui.set(
            self.text,
            Props::new().frame(rect(MARGIN, MARGIN, inner.max(0.0), 80.0)),
        );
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
