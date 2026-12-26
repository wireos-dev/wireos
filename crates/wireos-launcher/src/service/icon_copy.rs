//! The copy of an app's icon that grows into the app's slot as the app
//! opens, and shrinks back onto the icon as it closes.
//!
//! The icon itself is the launcher app's. The copy is drawn from the
//! registry's color and face for the app, at the rectangle the launcher
//! app said the icon's tile has.

use viewwire_sdk::{
    Font, HorizontalAlignment, LayerId, PointerEvent, PointerPhase, Props, Rect, SceneProxy, Text,
    Transition, easing, hex, rect,
};

use super::{CLOSE_MS, ICON_OPACITY, OPEN_MS, ZOOM_EASING};
use crate::registry::{Face, RegisteredApp};

/// The size of an icon's tile on the home screen, which the glyphs of a
/// face are laid out for.
const TILE_SIZE: f32 = 88.0;
const GLYPH_FONT_SIZE: f32 = 0.42 * TILE_SIZE;
/// The size of each of four glyphs on a tile, and the space around the
/// four.
const QUAD_FONT_SIZE: f32 = 0.27 * TILE_SIZE;
const QUAD_INSET: f32 = 0.21 * TILE_SIZE;
/// About the proportion of a tablet's app icons.
const TILE_CORNER_RADIUS: f32 = 0.225 * TILE_SIZE;

/// The layers of a face's glyphs, white, within a square the size of a
/// tile at the origin of the layer they are put in.
fn glyph_layers(ui: &mut SceneProxy, face: Face) -> Vec<LayerId> {
    let mut glyph = |text: &str, size: f32, frame: Rect| {
        ui.create_layer(
            Props::new()
                .frame(frame)
                .text(
                    Text::new(text)
                        .font(Font::new("sans-serif", size).weight(700))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(0xffffff))
                .pointer_transparent(true),
        )
    };
    match face {
        Face::Glyph(text) => vec![glyph(
            text,
            GLYPH_FONT_SIZE,
            rect(0.0, 0.0, TILE_SIZE, TILE_SIZE),
        )],
        Face::Quad(texts) => {
            let cell = (TILE_SIZE - 2.0 * QUAD_INSET) / 2.0;
            let place = |index: usize| {
                let (row, column) = ((index / 2) as f32, (index % 2) as f32);
                rect(
                    QUAD_INSET + column * cell,
                    QUAD_INSET + row * cell,
                    cell,
                    cell,
                )
            };
            (0..4)
                .map(|index| glyph(texts[index], QUAD_FONT_SIZE, place(index)))
                .collect()
        }
    }
}

/// A square the size of a tile in the middle of a layer with frame `of`,
/// where the glyphs keep their size while the copy grows around them.
fn middle(of: Rect) -> Props {
    Props::new().frame(rect(
        (of.width - TILE_SIZE) / 2.0,
        (of.height - TILE_SIZE) / 2.0,
        TILE_SIZE,
        TILE_SIZE,
    ))
}

/// The copy of an icon: a layer in the app's color, hidden unless an app
/// is opening or closing, and in it a layer that holds the glyphs.
pub struct IconCopy {
    copy: LayerId,
    glyphs: LayerId,
    /// The glyphs' layers.
    faces: Vec<LayerId>,
    /// The pointer that is pressing the copy.
    pressed: Option<u32>,
}

impl IconCopy {
    /// The copy, hidden, with no parent yet.
    pub fn new(ui: &mut SceneProxy) -> IconCopy {
        let copy = ui.create_layer(Props::new().opacity(0.0));
        let glyphs = ui.create_layer(Props::new().pointer_transparent(true));
        ui.set_children(copy, &[glyphs]);
        IconCopy {
            copy,
            glyphs,
            faces: Vec::new(),
            pressed: None,
        }
    }

    /// The layer to put on the screen, and that a press on the copy hits.
    pub fn layer(&self) -> LayerId {
        self.copy
    }

    /// Gives the copy the color and the glyphs of `app`'s icon.
    fn draw(&mut self, ui: &mut SceneProxy, app: &RegisteredApp) {
        ui.set(self.copy, Props::new().background_color(hex(app.color)));
        let new = glyph_layers(ui, app.face);
        ui.set_children(self.glyphs, &new);
        for layer in std::mem::replace(&mut self.faces, new) {
            ui.remove(layer);
        }
    }

    /// Grows from `icon`, the tile of `app`'s icon, to `slot`, and is
    /// hidden once the app covers it.
    pub fn grow(&mut self, ui: &mut SceneProxy, app: &RegisteredApp, icon: Rect, slot: Rect) {
        self.draw(ui, app);
        let zoom = Transition::new(OPEN_MS, ZOOM_EASING);
        ui.animate_from(self.glyphs, middle(icon), middle(slot), zoom);
        ui.set(self.copy, Props::new().opacity(ICON_OPACITY));
        ui.animate_from(
            self.copy,
            Props::new().frame(icon).corner_radius(TILE_CORNER_RADIUS),
            Props::new().frame(slot).corner_radius(0.0),
            zoom,
        );
        ui.animate(
            self.copy,
            Props::new().opacity(0.0),
            Transition::new(1, easing::LINEAR).delay(OPEN_MS),
        );
    }

    /// Shrinks from `slot` back onto `icon`. The copy is the icon again
    /// by the time the app is gone, and the icon beneath it looks the
    /// same. It starts from the slot, in case the viewport changed since
    /// the app opened.
    pub fn shrink(&mut self, ui: &mut SceneProxy, app: &RegisteredApp, icon: Rect, slot: Rect) {
        self.draw(ui, app);
        let zoom = Transition::new(CLOSE_MS, ZOOM_EASING);
        ui.animate_from(self.glyphs, middle(slot), middle(icon), zoom);
        ui.set(self.copy, Props::new().opacity(1.0));
        ui.animate_from(
            self.copy,
            Props::new().frame(slot),
            Props::new()
                .frame(icon)
                .corner_radius(TILE_CORNER_RADIUS)
                .opacity(ICON_OPACITY),
            zoom,
        );
    }

    /// Shrinks onto `icon` from where the copy is, when the icon moved
    /// while its app is closing.
    pub fn shrink_to(&mut self, ui: &mut SceneProxy, icon: Rect) {
        let zoom = Transition::new(CLOSE_MS, ZOOM_EASING);
        ui.animate(self.glyphs, middle(icon), zoom);
        ui.animate(self.copy, Props::new().frame(icon), zoom);
    }

    /// Follows a pointer event that is the copy's: one on it, or of a
    /// pointer that went down on it. Returns whether the copy was
    /// tapped: pressed, and released over it. The copy of a closing
    /// app's icon lies over the icon, so a tap there is meant for the
    /// icon.
    pub fn pointer(&mut self, ui: &SceneProxy, event: &PointerEvent) -> bool {
        let over = event
            .layer
            .is_some_and(|layer| ui.is_within(layer, self.copy));
        match event.phase {
            PointerPhase::Down if self.pressed.is_none() && over => {
                self.pressed = Some(event.pointer_id);
                false
            }
            PointerPhase::Up | PointerPhase::Cancel if self.pressed == Some(event.pointer_id) => {
                self.pressed = None;
                event.phase == PointerPhase::Up && over
            }
            _ => false,
        }
    }

    /// Hides the copy, when its app is gone.
    pub fn hide(&mut self, ui: &mut SceneProxy) {
        ui.set(self.copy, Props::new().opacity(0.0));
        for layer in self.faces.drain(..) {
            ui.remove(layer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::APPS;
    use crate::service::testing::{Display, close_to};

    fn screen() -> (Display, SceneProxy, IconCopy) {
        let mut ui = SceneProxy::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
        let copy = IconCopy::new(&mut ui);
        ui.set_children(root, &[copy.layer()]);
        ui.set_root(root);
        let mut display = Display::new();
        display.apply(&mut ui);
        (display, ui, copy)
    }

    const ICON: Rect = Rect {
        x: 61.6,
        y: 61.6,
        width: 88.0,
        height: 88.0,
    };
    const SLOT: Rect = Rect {
        x: 0.0,
        y: 48.0,
        width: 800.0,
        height: 552.0,
    };

    #[test]
    fn the_copy_grows_from_the_icon_to_the_slot_and_is_gone() {
        let (mut display, mut ui, mut copy) = screen();
        let layers = ui.layer_count();
        assert!(display.fills(APPS[0].color).is_empty(), "hidden at first");
        copy.grow(&mut ui, &APPS[0], ICON, SLOT);
        display.apply(&mut ui);
        let fills = display.fills(APPS[0].color);
        assert!(fills.len() == 1 && close_to(fills[0], ICON), "{fills:?}");
        // The calculator's four glyphs are on it, and can be pressed
        // through.
        assert_eq!(display.find_text("\u{f7}").len(), 1);
        let hit = display.hit(ICON.x + 60.0, ICON.y + 60.0);
        assert_eq!(hit, Some(copy.layer()));

        display.now += f64::from(OPEN_MS) / 2.0;
        let growing = display.fills(APPS[0].color)[0];
        assert!(growing[2] > ICON.width && growing[2] < SLOT.width);
        // The glyphs stay in the middle, at their size.
        let (plus, divide) = (display.find_text("+")[0], display.find_text("\u{f7}")[0]);
        let center = (growing[0] + growing[2] / 2.0, growing[1] + growing[3] / 2.0);
        assert!((plus.0 + divide.0 - 2.0 * center.0).abs() < 0.01);
        assert!((divide.0 - plus.0 - (TILE_SIZE - 2.0 * QUAD_INSET) / 2.0).abs() < 0.01);

        display.now += f64::from(OPEN_MS);
        assert!(display.fills(APPS[0].color).is_empty());
        assert_eq!(display.hit(400.0, 300.0).map(LayerId::get), Some(1));
        copy.hide(&mut ui);
        display.apply(&mut ui);
        assert_eq!(ui.layer_count(), layers);
    }

    #[test]
    fn the_copy_shrinks_from_the_slot_onto_the_icon_wherever_it_moved() {
        let (mut display, mut ui, mut copy) = screen();
        copy.grow(&mut ui, &APPS[1], ICON, SLOT);
        display.apply(&mut ui);
        display.now += 1000.0;
        copy.shrink(&mut ui, &APPS[1], ICON, SLOT);
        display.apply(&mut ui);
        let fills = display.fills(APPS[1].color);
        assert!(fills.len() == 1 && close_to(fills[0], SLOT), "{fills:?}");
        assert_eq!(display.find_text("3D").len(), 1, "one face, not two");

        // The icon moves while the copy shrinks.
        let moved = rect(300.0, 200.0, 88.0, 88.0);
        copy.shrink_to(&mut ui, moved);
        display.apply(&mut ui);
        display.now += f64::from(CLOSE_MS);
        let fills = display.fills(APPS[1].color);
        assert!(close_to(fills[0], moved), "{fills:?}");
        assert_eq!(display.hit(310.0, 210.0), Some(copy.layer()));
    }
}
