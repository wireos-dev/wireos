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

/// What the launcher app draws on an icon's tile, as fractions of the
/// tile's size, which the copy is drawn by: the size of one glyph, the
/// size of each of four and the space around the four, and the corners'
/// radius, about the 22.5% of iOS's and iPadOS's app icons. The glyphs'
/// measures were picked for the look; see `apps/launcher/src/icon.ts`
/// and `layout.ts`, which these must equal.
const GLYPH_FONT_SIZE: f32 = 0.42;
const QUAD_FONT_SIZE: f32 = 0.27;
const QUAD_INSET: f32 = 0.21;
/// The glyphs of a trio, each as its center and its font's size, in
/// fractions of the tile's size; the same as the launcher app's.
pub const TRIO: [(f32, f32, f32); 3] = [(0.42, 0.56, 0.6), (0.71, 0.33, 0.32), (0.72, 0.73, 0.26)];
const TILE_CORNER_RADIUS: f32 = 0.225;
/// How long the copy takes to vanish once the app covers it: a
/// millisecond, the shortest a transition can be given in, so that it is
/// hidden at once, after [`OPEN_MS`].
const HIDE_MS: u32 = 1;

/// The size of the tile that is the rectangle `icon`, which the launcher
/// app sent: a tile is square.
fn tile_size(icon: Rect) -> f32 {
    icon.width.min(icon.height)
}

/// The layers of a face's glyphs, white, within a square the size of a
/// tile, `size`, at the origin of the layer they are put in.
fn glyph_layers(ui: &mut SceneProxy, face: Face, size: f32) -> Vec<LayerId> {
    let mut glyph = |text: &str, font_size: f32, frame: Rect| {
        ui.create_layer(
            Props::new()
                .frame(frame)
                .text(
                    Text::new(text)
                        .font(Font::new("sans-serif", font_size).weight(700))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(0xffffff))
                .pointer_transparent(true),
        )
    };
    match face {
        Face::Glyph(text) => vec![glyph(
            text,
            GLYPH_FONT_SIZE * size,
            rect(0.0, 0.0, size, size),
        )],
        Face::Quad(texts) => {
            let inset = QUAD_INSET * size;
            let cell = (size - 2.0 * inset) / 2.0;
            let place = |index: usize| {
                let (row, column) = ((index / 2) as f32, (index % 2) as f32);
                rect(inset + column * cell, inset + row * cell, cell, cell)
            };
            (0..4)
                .map(|index| glyph(texts[index], QUAD_FONT_SIZE * size, place(index)))
                .collect()
        }
        Face::Trio(texts) => texts
            .iter()
            .zip(TRIO)
            .map(|(text, (x, y, font))| {
                // A square twice the font's size, centered on the glyph's
                // center, which the text is centered in.
                let side = 2.0 * font * size;
                let frame = rect(x * size - side / 2.0, y * size - side / 2.0, side, side);
                glyph(text, font * size, frame)
            })
            .collect(),
    }
}

/// A square the size of a tile, `size`, in the middle of a layer with
/// frame `of`, where the glyphs keep their size while the copy grows
/// around them.
fn middle(of: Rect, size: f32) -> Props {
    Props::new().frame(rect(
        (of.width - size) / 2.0,
        (of.height - size) / 2.0,
        size,
        size,
    ))
}

/// The copy of an icon: a layer in the app's color, hidden unless an app
/// is opening or closing, and in it a layer that holds the glyphs.
pub struct IconCopy {
    copy: LayerId,
    glyphs: LayerId,
    /// The glyphs' layers.
    faces: Vec<LayerId>,
    /// The face that is drawn, and the size of the tile it is drawn for.
    drawn: Option<(Face, f32)>,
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
            drawn: None,
            pressed: None,
        }
    }

    /// The layer to put on the screen, and that a press on the copy hits.
    pub fn layer(&self) -> LayerId {
        self.copy
    }

    /// Gives the copy the color and the glyphs of `app`'s icon, for a
    /// tile of `size`.
    fn draw(&mut self, ui: &mut SceneProxy, app: &RegisteredApp, size: f32) {
        ui.set(self.copy, Props::new().background_color(hex(app.color)));
        self.draw_face(ui, app.face, size);
    }

    fn draw_face(&mut self, ui: &mut SceneProxy, face: Face, size: f32) {
        let new = glyph_layers(ui, face, size);
        ui.set_children(self.glyphs, &new);
        for layer in std::mem::replace(&mut self.faces, new) {
            ui.remove(layer);
        }
        self.drawn = Some((face, size));
    }

    /// Grows from `icon`, the tile of `app`'s icon, to `slot`, and is
    /// hidden once the app covers it.
    pub fn grow(&mut self, ui: &mut SceneProxy, app: &RegisteredApp, icon: Rect, slot: Rect) {
        let size = tile_size(icon);
        self.draw(ui, app, size);
        let zoom = Transition::new(OPEN_MS, ZOOM_EASING);
        ui.animate_from(self.glyphs, middle(icon, size), middle(slot, size), zoom);
        ui.set(self.copy, Props::new().opacity(ICON_OPACITY));
        ui.animate_from(
            self.copy,
            Props::new()
                .frame(icon)
                .corner_radius(TILE_CORNER_RADIUS * size),
            Props::new().frame(slot).corner_radius(0.0),
            zoom,
        );
        ui.animate(
            self.copy,
            Props::new().opacity(0.0),
            Transition::new(HIDE_MS, easing::LINEAR).delay(OPEN_MS),
        );
    }

    /// Shrinks from `slot` back onto `icon`. The copy is the icon again
    /// by the time the app is gone, and the icon beneath it looks the
    /// same. It starts from the slot, in case the viewport changed since
    /// the app opened.
    pub fn shrink(&mut self, ui: &mut SceneProxy, app: &RegisteredApp, icon: Rect, slot: Rect) {
        let size = tile_size(icon);
        self.draw(ui, app, size);
        let zoom = Transition::new(CLOSE_MS, ZOOM_EASING);
        ui.animate_from(self.glyphs, middle(slot, size), middle(icon, size), zoom);
        ui.set(self.copy, Props::new().opacity(1.0));
        ui.animate_from(
            self.copy,
            Props::new().frame(slot),
            Props::new()
                .frame(icon)
                .corner_radius(TILE_CORNER_RADIUS * size)
                .opacity(ICON_OPACITY),
            zoom,
        );
    }

    /// Shrinks onto `icon` from where the copy is, when the icon moved
    /// while its app is closing. If the icon has another size now, the
    /// glyphs and the corners have it at once.
    pub fn shrink_to(&mut self, ui: &mut SceneProxy, icon: Rect) {
        let size = tile_size(icon);
        if let Some((face, drawn)) = self.drawn
            && drawn != size
        {
            self.draw_face(ui, face, size);
        }
        let zoom = Transition::new(CLOSE_MS, ZOOM_EASING);
        ui.animate(self.glyphs, middle(icon, size), zoom);
        let onto = Props::new()
            .frame(icon)
            .corner_radius(TILE_CORNER_RADIUS * size);
        ui.animate(self.copy, onto, zoom);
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
        self.drawn = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::registered;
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
        assert!(
            display.fills(registered("calculator").color).is_empty(),
            "hidden at first"
        );
        copy.grow(&mut ui, registered("calculator"), ICON, SLOT);
        display.apply(&mut ui);
        let fills = display.fills(registered("calculator").color);
        assert!(fills.len() == 1 && close_to(fills[0], ICON), "{fills:?}");
        // The calculator's four glyphs are on it, and can be pressed
        // through.
        assert_eq!(display.find_text("\u{f7}").len(), 1);
        let hit = display.hit(ICON.x + 60.0, ICON.y + 60.0);
        assert_eq!(hit, Some(copy.layer()));

        display.now += f64::from(OPEN_MS) / 2.0;
        let growing = display.fills(registered("calculator").color)[0];
        assert!(growing[2] > ICON.width && growing[2] < SLOT.width);
        // The glyphs stay in the middle, at their size.
        let (plus, divide) = (display.find_text("+")[0], display.find_text("\u{f7}")[0]);
        let center = (growing[0] + growing[2] / 2.0, growing[1] + growing[3] / 2.0);
        assert!((plus.0 + divide.0 - 2.0 * center.0).abs() < 0.01);
        assert!((divide.0 - plus.0 - spacing(ICON)).abs() < 0.01);

        display.now += f64::from(OPEN_MS);
        assert!(display.fills(registered("calculator").color).is_empty());
        assert_eq!(display.hit(400.0, 300.0).map(LayerId::get), Some(1));
        copy.hide(&mut ui);
        display.apply(&mut ui);
        assert_eq!(ui.layer_count(), layers);
    }

    /// How far apart the centers of two glyphs of four are on the tile
    /// `icon`.
    fn spacing(icon: Rect) -> f32 {
        (icon.width - 2.0 * QUAD_INSET * icon.width) / 2.0
    }

    /// The radius of the corners the copy of the calculator's icon is
    /// drawn with now.
    fn radius(display: &Display) -> f32 {
        display.corner_radii(registered("calculator").color)[0]
    }

    #[test]
    fn the_glyphs_and_the_corners_have_the_size_of_the_icon_that_was_sent() {
        let (mut display, mut ui, mut copy) = screen();
        let small = rect(100.0, 100.0, 44.0, 44.0);
        copy.grow(&mut ui, registered("calculator"), small, SLOT);
        display.apply(&mut ui);
        let (plus, divide) = (display.find_text("+")[0], display.find_text("\u{f7}")[0]);
        // Half of what they are on a tile of 88, and in its middle.
        assert!((divide.0 - plus.0 - spacing(ICON) / 2.0).abs() < 0.01);
        assert!((plus.0 + divide.0 - 2.0 * 122.0).abs() < 0.01);
        assert!((radius(&display) - 0.225 * 44.0).abs() < 0.01);

        // The screen grows while the app closes, and the icon with it.
        display.now += 1000.0;
        copy.shrink(&mut ui, registered("calculator"), small, SLOT);
        let large = rect(300.0, 200.0, 176.0, 176.0);
        copy.shrink_to(&mut ui, large);
        display.apply(&mut ui);
        display.now += f64::from(CLOSE_MS);
        assert_eq!(display.find_text("+").len(), 1, "one face, not two");
        let (plus, divide) = (display.find_text("+")[0], display.find_text("\u{f7}")[0]);
        assert!((divide.0 - plus.0 - spacing(ICON) * 2.0).abs() < 0.01);
        assert!((plus.0 + divide.0 - 2.0 * 388.0).abs() < 0.01);
        assert!((radius(&display) - 0.225 * 176.0).abs() < 0.01);
    }

    #[test]
    fn a_trio_has_its_large_glyph_and_two_small_where_the_launcher_app_has_them() {
        let (mut display, mut ui, mut copy) = screen();
        copy.grow(&mut ui, registered("settings"), ICON, SLOT);
        display.apply(&mut ui);
        let gears = display.find_text("\u{2699}\u{fe0e}");
        assert_eq!(gears.len(), 3);
        for (found, (x, y, _)) in gears.iter().zip(TRIO) {
            assert!(
                (found.0 - (ICON.x + x * ICON.width)).abs() < 0.01,
                "{found:?}"
            );
            assert!(
                (found.1 - (ICON.y + y * ICON.height)).abs() < 0.01,
                "{found:?}"
            );
        }
        // The launcher app draws its icon with the same numbers.
        let launcher = include_str!("../../../../apps/launcher/src/icon.ts");
        for (x, y, font) in TRIO {
            let row = format!("[{x}, {y}, {font}]");
            assert!(launcher.contains(&row), "{row} is not in icon.ts");
        }
    }

    #[test]
    fn the_copy_shrinks_from_the_slot_onto_the_icon_wherever_it_moved() {
        let (mut display, mut ui, mut copy) = screen();
        copy.grow(&mut ui, registered("cards"), ICON, SLOT);
        display.apply(&mut ui);
        display.now += 1000.0;
        copy.shrink(&mut ui, registered("cards"), ICON, SLOT);
        display.apply(&mut ui);
        let fills = display.fills(registered("cards").color);
        assert!(fills.len() == 1 && close_to(fills[0], SLOT), "{fills:?}");
        assert_eq!(display.find_text("3D").len(), 1, "one face, not two");

        // The icon moves while the copy shrinks.
        let moved = rect(300.0, 200.0, 88.0, 88.0);
        copy.shrink_to(&mut ui, moved);
        display.apply(&mut ui);
        display.now += f64::from(CLOSE_MS);
        let fills = display.fills(registered("cards").color);
        assert!(close_to(fills[0], moved), "{fills:?}");
        assert_eq!(display.hit(310.0, 210.0), Some(copy.layer()));
    }
}
