//! The bar across the top of the screen while an app is open, with the
//! app's name and the Home button. No app can draw on it.

use viewwire_sdk::{
    Font, HorizontalAlignment, LayerId, Props, SceneProxy, Text, Transition, easing, hex, rect,
};

use super::{BAR_HEIGHT, CLOSE_MS, OPEN_MS};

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
        Bar { bar, title, home }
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
}
