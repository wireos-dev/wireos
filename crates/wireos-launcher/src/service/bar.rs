//! The bar across the top of the screen while an app is open, with the
//! app's name and the Home button. No app can draw on it.

use viewwire_sdk::{
    Font, HorizontalAlignment, LayerId, PointerEvent, PointerPhase, Props, SceneProxy, Text,
    Transition, easing, hex, rect,
};

use super::{BAR_HEIGHT, CLOSE_MS, OPEN_MS, PRESSED_OPACITY};

const BAR_COLOR: u32 = 0x0d1015;
const BAR_TEXT_COLOR: u32 = 0xe6e9ef;
const HOME_BUTTON_WIDTH: f32 = 112.0;
const FONT_SIZE: f32 = 17.0;

/// The bar's layers. It is hidden until an app opens, and a hidden layer
/// is not hit, so it takes no presses then.
pub struct Bar {
    bar: LayerId,
    title: LayerId,
    home: LayerId,
    /// The pointer that is pressing the Home button.
    pressed: Option<u32>,
}

impl Bar {
    /// The bar, hidden, for a viewport `width` wide, with no parent yet.
    pub fn new(ui: &mut SceneProxy, width: f32) -> Bar {
        let bar = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, width, BAR_HEIGHT))
                .background_color(hex(BAR_COLOR))
                .opacity(0.0),
        );
        let title = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, width, BAR_HEIGHT))
                .text_color(hex(BAR_TEXT_COLOR)),
        );
        let home = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, HOME_BUTTON_WIDTH, BAR_HEIGHT))
                .text(
                    Text::new("‹ Home")
                        .font(Font::new("sans-serif", FONT_SIZE))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(BAR_TEXT_COLOR)),
        );
        ui.set_children(bar, &[title, home]);
        Bar {
            bar,
            title,
            home,
            pressed: None,
        }
    }

    /// The layer to put on the screen. A pointer on it or within it is
    /// the bar's.
    pub fn layer(&self) -> LayerId {
        self.bar
    }

    /// The Home button's layer.
    pub fn home(&self) -> LayerId {
        self.home
    }

    /// Fades the bar in, with `name` on it, as an app opens.
    pub fn show(&mut self, ui: &mut SceneProxy, name: &str) {
        let title = Text::new(name)
            .font(Font::new("sans-serif", FONT_SIZE).weight(600))
            .align(HorizontalAlignment::Center);
        ui.set(self.title, Props::new().text(title));
        let fade = Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 3);
        ui.animate(self.bar, Props::new().opacity(1.0), fade);
    }

    /// Fades the bar out, as the app closes. It keeps the app's name.
    pub fn hide(&mut self, ui: &mut SceneProxy) {
        let fade = Transition::new(CLOSE_MS / 3, easing::EASE_IN);
        ui.animate(self.bar, Props::new().opacity(0.0), fade);
    }

    /// Follows a viewport that is `width` wide now.
    pub fn resize(&mut self, ui: &mut SceneProxy, width: f32) {
        let frame = rect(0.0, 0.0, width, BAR_HEIGHT);
        ui.set(self.bar, Props::new().frame(frame));
        ui.set(self.title, Props::new().frame(frame));
    }

    /// Follows a pointer event that is the bar's: one on it, or of a
    /// pointer that went down on it. Returns whether the Home button was
    /// tapped: pressed, and released over it.
    pub fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) -> bool {
        let over = event
            .layer
            .is_some_and(|layer| ui.is_within(layer, self.home));
        match event.phase {
            PointerPhase::Down if self.pressed.is_none() && over => {
                self.pressed = Some(event.pointer_id);
                ui.set(self.home, Props::new().opacity(PRESSED_OPACITY));
                false
            }
            PointerPhase::Up | PointerPhase::Cancel if self.pressed == Some(event.pointer_id) => {
                self.pressed = None;
                ui.set(self.home, Props::new().opacity(1.0));
                event.phase == PointerPhase::Up && over
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::testing::{Display, close_to};

    fn screen() -> (Display, SceneProxy, Bar) {
        let mut ui = SceneProxy::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
        let bar = Bar::new(&mut ui, 800.0);
        ui.set_children(root, &[bar.layer()]);
        ui.set_root(root);
        let mut display = Display::new();
        display.apply(&mut ui);
        (display, ui, bar)
    }

    /// Sends `phase` of pointer 1 at (`x`, `y`) to the bar.
    fn send(
        display: &Display,
        ui: &mut SceneProxy,
        bar: &mut Bar,
        phase: PointerPhase,
        x: f32,
    ) -> bool {
        let event = PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y: 20.0,
            layer: display.hit(x, 20.0),
        };
        bar.pointer(ui, &event)
    }

    #[test]
    fn the_bar_is_hidden_until_it_is_shown_with_an_apps_name() {
        let (mut display, mut ui, mut bar) = screen();
        assert!(display.find_text("‹ Home").is_empty());
        assert_eq!(display.hit(40.0, 20.0).map(LayerId::get), Some(1));

        bar.show(&mut ui, "Calculator");
        display.apply(&mut ui);
        display.now += f64::from(OPEN_MS);
        let fills = display.fills(BAR_COLOR);
        assert!(close_to(fills[0], rect(0.0, 0.0, 800.0, BAR_HEIGHT)));
        assert_eq!(display.find_text("Calculator"), [(400.0, 24.0)]);
        assert_eq!(display.find_text("‹ Home"), [(56.0, 24.0)]);
        assert_eq!(display.hit(40.0, 20.0), Some(bar.home()));

        bar.resize(&mut ui, 1000.0);
        bar.hide(&mut ui);
        display.apply(&mut ui);
        // It keeps the name while it fades.
        assert_eq!(display.find_text("Calculator"), [(500.0, 24.0)]);
        display.now += f64::from(CLOSE_MS);
        assert!(display.find_text("Calculator").is_empty());
        assert_eq!(display.hit(40.0, 20.0).map(LayerId::get), Some(1));
    }

    #[test]
    fn home_is_tapped_when_pressed_and_released_over_the_button() {
        let (mut display, mut ui, mut bar) = screen();
        bar.show(&mut ui, "Cards");
        display.apply(&mut ui);
        display.now += 1000.0;
        use PointerPhase::{Cancel, Down, Up};
        assert!(!send(&display, &mut ui, &mut bar, Down, 40.0));
        assert!(send(&display, &mut ui, &mut bar, Up, 40.0));
        // Released elsewhere, cancelled, or pressed elsewhere: no tap.
        assert!(!send(&display, &mut ui, &mut bar, Down, 40.0));
        assert!(!send(&display, &mut ui, &mut bar, Up, 400.0));
        assert!(!send(&display, &mut ui, &mut bar, Down, 40.0));
        assert!(!send(&display, &mut ui, &mut bar, Cancel, 40.0));
        assert!(!send(&display, &mut ui, &mut bar, Down, 400.0));
        assert!(!send(&display, &mut ui, &mut bar, Up, 40.0));
        display.apply(&mut ui);
    }
}
