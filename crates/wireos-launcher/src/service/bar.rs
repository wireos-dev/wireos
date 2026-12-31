//! The bar across the top of the screen while an app is open, with the app's
//! name, the Home button, and, for an app that has a system menu, the menu
//! button. No app can draw on it. The system menu itself is the system UI's to
//! draw; the service opens it when the menu button is tapped.

use viewwire_sdk::{
    Font, HorizontalAlignment, LayerId, PointerEvent, PointerPhase, Props, Rect, SceneProxy, Text,
    Transition, easing, hex, rect,
};

use super::{BAR_HEIGHT, CLOSE_MS, OPEN_MS, PRESSED_OPACITY};

/// The bar's ground, near black, and its text, the light gray of the
/// system UI's `TEXT_COLOR`: picked.
const BAR_COLOR: u32 = 0x0d1015;
const BAR_TEXT_COLOR: u32 = 0xe6e9ef;
/// The Home button, at the left end of the bar, in logical pixels: room
/// for "‹ Home" at [`FONT_SIZE`], picked with a margin for a finger.
const HOME_BUTTON_WIDTH: f32 = 112.0;
/// The menu button, at the right end of the bar: picked wider than
/// Apple's least tap target of 44 points.
pub const MENU_BUTTON_WIDTH: f32 = 64.0;
const MENU_BUTTON_TEXT: &str = "\u{2022}\u{2022}\u{2022}";
/// The size of the bar's text: 17, the body text of iOS's Human Interface
/// Guidelines.
const FONT_SIZE: f32 = 17.0;

/// What a pointer event on the bar did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tapped {
    Nothing,
    Home,
    Menu,
}

/// Where the menu button is in a viewport `width` wide.
pub fn menu_button_frame(width: f32) -> Rect {
    rect(
        (width - MENU_BUTTON_WIDTH).max(0.0),
        0.0,
        MENU_BUTTON_WIDTH,
        BAR_HEIGHT,
    )
}

/// The bar's layers. It is hidden until an app opens, and a hidden layer
/// is not hit, so it takes no presses then.
pub struct Bar {
    bar: LayerId,
    title: LayerId,
    home: LayerId,
    /// The menu button, hidden unless the app has a system menu.
    menu: LayerId,
    menu_shown: bool,
    /// The pointer that is pressing a button, and which button.
    pressed: Option<(u32, Tapped)>,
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
        let menu = ui.create_layer(
            Props::new()
                .frame(menu_button_frame(width))
                .text(
                    Text::new(MENU_BUTTON_TEXT)
                        .font(Font::new("sans-serif", FONT_SIZE))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(BAR_TEXT_COLOR))
                .opacity(0.0),
        );
        ui.set_children(bar, &[title, home, menu]);
        Bar {
            bar,
            title,
            home,
            menu,
            menu_shown: false,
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

    /// The menu button's layer.
    pub fn menu(&self) -> LayerId {
        self.menu
    }

    /// Shows the menu button, for an app that has a system menu, or hides it. A
    /// hidden button is not hit.
    pub fn show_menu(&mut self, ui: &mut SceneProxy, shown: bool) {
        self.menu_shown = shown;
        let opacity = if shown { 1.0 } else { 0.0 };
        ui.set(self.menu, Props::new().opacity(opacity));
    }

    /// Fades the bar in, with `name` on it, as an app opens.
    pub fn show(&mut self, ui: &mut SceneProxy, name: &str) {
        let title = Text::new(name)
            .font(Font::new("sans-serif", FONT_SIZE).weight(600))
            .align(HorizontalAlignment::Center);
        ui.set(self.title, Props::new().text(title));
        // In the middle of the app's growth, picked so that the bar comes
        // in once the app is large enough to be its bar's.
        let fade = Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 3);
        ui.animate(self.bar, Props::new().opacity(1.0), fade);
    }

    /// Fades the bar out, as the app closes. It keeps the app's name.
    pub fn hide(&mut self, ui: &mut SceneProxy) {
        // In the first third of the app's shrinking, picked so that the
        // bar is gone before the app is small.
        let fade = Transition::new(CLOSE_MS / 3, easing::EASE_IN);
        ui.animate(self.bar, Props::new().opacity(0.0), fade);
    }

    /// Follows a viewport that is `width` wide now.
    pub fn resize(&mut self, ui: &mut SceneProxy, width: f32) {
        let frame = rect(0.0, 0.0, width, BAR_HEIGHT);
        ui.set(self.bar, Props::new().frame(frame));
        ui.set(self.title, Props::new().frame(frame));
        ui.set(self.menu, Props::new().frame(menu_button_frame(width)));
    }

    /// The button a pointer event is over, if any.
    fn button(&self, ui: &SceneProxy, event: &PointerEvent) -> Tapped {
        let over = |button| event.layer.is_some_and(|layer| ui.is_within(layer, button));
        if over(self.home) {
            Tapped::Home
        } else if over(self.menu) {
            Tapped::Menu
        } else {
            Tapped::Nothing
        }
    }

    fn layer_of(&self, button: Tapped) -> Option<LayerId> {
        match button {
            Tapped::Home => Some(self.home),
            Tapped::Menu => Some(self.menu),
            Tapped::Nothing => None,
        }
    }

    /// Follows a pointer event that is the bar's: one on it, or of a
    /// pointer that went down on it. Returns which button was tapped:
    /// pressed, and released over it.
    pub fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) -> Tapped {
        let over = self.button(ui, event);
        match event.phase {
            PointerPhase::Down if self.pressed.is_none() && over != Tapped::Nothing => {
                self.pressed = Some((event.pointer_id, over));
                if let Some(layer) = self.layer_of(over) {
                    ui.set(layer, Props::new().opacity(PRESSED_OPACITY));
                }
                Tapped::Nothing
            }
            PointerPhase::Up | PointerPhase::Cancel
                if self
                    .pressed
                    .is_some_and(|(pointer, _)| pointer == event.pointer_id) =>
            {
                let (_, pressed) = self.pressed.take().expect("pressed");
                if let Some(layer) = self.layer_of(pressed) {
                    // A button that was hidden meanwhile stays so.
                    let shown = pressed == Tapped::Home || self.menu_shown;
                    ui.set(layer, Props::new().opacity(if shown { 1.0 } else { 0.0 }));
                }
                if event.phase == PointerPhase::Up && over == pressed {
                    pressed
                } else {
                    Tapped::Nothing
                }
            }
            _ => Tapped::Nothing,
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
    ) -> Tapped {
        let event = PointerEvent::new(phase, 1, x, 20.0, display.hit(x, 20.0));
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
        let mut send = |phase, x| send(&display, &mut ui, &mut bar, phase, x);
        assert_eq!(send(Down, 40.0), Tapped::Nothing);
        assert_eq!(send(Up, 40.0), Tapped::Home);
        // Released elsewhere, cancelled, or pressed elsewhere: no tap.
        for (pressed, released, phase) in
            [(40.0, 400.0, Up), (40.0, 40.0, Cancel), (400.0, 40.0, Up)]
        {
            assert_eq!(send(Down, pressed), Tapped::Nothing);
            assert_eq!(send(phase, released), Tapped::Nothing);
        }
        // The menu button is hidden, and not hit: a press there is the
        // bar's, and taps nothing.
        assert_eq!(send(Down, 780.0), Tapped::Nothing);
        assert_eq!(send(Up, 780.0), Tapped::Nothing);
    }

    #[test]
    fn the_menu_button_shows_at_the_right_end_for_an_app_with_a_menu() {
        let (mut display, mut ui, mut bar) = screen();
        bar.show(&mut ui, "Terminal");
        display.apply(&mut ui);
        display.now += 1000.0;
        assert!(display.find_text(MENU_BUTTON_TEXT).is_empty());
        bar.show_menu(&mut ui, true);
        display.apply(&mut ui);
        assert_eq!(display.find_text(MENU_BUTTON_TEXT), [(768.0, 24.0)]);
        assert_eq!(display.hit(780.0, 20.0), Some(bar.menu()));
        use PointerPhase::{Down, Up};
        assert_eq!(
            send(&display, &mut ui, &mut bar, Down, 780.0),
            Tapped::Nothing
        );
        // Released over Home, it taps neither.
        assert_eq!(send(&display, &mut ui, &mut bar, Up, 40.0), Tapped::Nothing);
        assert_eq!(
            send(&display, &mut ui, &mut bar, Down, 780.0),
            Tapped::Nothing
        );
        assert_eq!(send(&display, &mut ui, &mut bar, Up, 780.0), Tapped::Menu);
        // It follows the end of the bar, and goes with the system menu.
        bar.resize(&mut ui, 1000.0);
        display.apply(&mut ui);
        assert_eq!(display.find_text(MENU_BUTTON_TEXT), [(968.0, 24.0)]);
        assert_eq!(
            menu_button_frame(1000.0),
            rect(936.0, 0.0, 64.0, BAR_HEIGHT)
        );
        bar.show_menu(&mut ui, false);
        display.apply(&mut ui);
        assert!(display.find_text(MENU_BUTTON_TEXT).is_empty());
        assert_ne!(display.hit(980.0, 20.0), Some(bar.menu()));
    }
}
