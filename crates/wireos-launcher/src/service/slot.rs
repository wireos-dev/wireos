//! The slot an open app is shown in, below the bar: the app grows out of
//! its icon and fades in over the copy of the icon, and shrinks back and
//! fades out when it closes.

use std::time::Duration;

use viewwire_sdk::{
    Embedded, LayerId, Props, Rect, SceneGraphApp, SceneProxy, Transform, Transition, easing, rect,
};

use super::{CLOSE_MS, OPEN_MS, ZOOM_EASING, fit};

/// An app in its slot. The slot is two layers: one that fades, and in it
/// the one that grows and shrinks, which the app's root goes into.
pub struct AppSlot {
    fade: LayerId,
    zoom: LayerId,
    app: Embedded,
    /// Whether the app has been seen to have ended.
    ended: bool,
}

/// Fades `fade` in and grows `zoom`, which fills it, out of `icon`.
fn grow(ui: &mut SceneProxy, fade: LayerId, zoom: LayerId, frame: Rect, icon: Rect) {
    ui.set(fade, Props::new().opacity(1.0));
    ui.animate_from(
        fade,
        Props::new().opacity(0.0),
        Props::new().opacity(1.0),
        // Fades in over the middle of the growth, picked so that the icon
        // turns into the app on its way rather than at either end.
        Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 6),
    );
    ui.set(zoom, Props::new().transform(Transform::IDENTITY));
    ui.animate_from(
        zoom,
        Props::new().transform(fit(frame, icon)),
        Props::new().transform(Transform::IDENTITY),
        Transition::new(OPEN_MS, ZOOM_EASING),
    );
}

/// The frame of the layer inside one with frame `frame`, which it fills.
fn inside(frame: Rect) -> Rect {
    rect(0.0, 0.0, frame.width, frame.height)
}

impl AppSlot {
    /// Starts `app` in a slot with frame `frame`, growing out of `icon`.
    /// The slot has no parent yet.
    pub fn open(
        ui: &mut SceneProxy,
        app: Box<dyn SceneGraphApp>,
        frame: Rect,
        icon: Rect,
    ) -> AppSlot {
        let fade = ui.create_layer(Props::new().frame(frame));
        let zoom = ui.create_layer(Props::new().frame(inside(frame)));
        ui.set_children(fade, &[zoom]);
        grow(ui, fade, zoom, frame, icon);
        // The app's viewport is the slot's size, and it gets positions
        // in the slot's coordinates.
        let app = Embedded::start(app, ui, zoom, frame);
        AppSlot {
            fade,
            zoom,
            app,
            ended: false,
        }
    }

    /// Grows the slot, with the app it holds, out of `icon` again, for an
    /// app that kept running while it was closed. The slot takes `frame`,
    /// and the app the viewport, which may have changed meanwhile.
    pub fn reopen(&mut self, ui: &mut SceneProxy, frame: Rect, icon: Rect) {
        self.set_frame(ui, frame);
        grow(ui, self.fade, self.zoom, frame, icon);
    }

    /// The layer to put on the screen. A pointer within it is the app's.
    /// Hidden layers are not hit, so once the slot has faded out it does
    /// not catch presses meant for what is below.
    pub fn layer(&self) -> LayerId {
        self.fade
    }

    /// The app, to pass events and ticks to.
    pub fn app(&mut self) -> &mut Embedded {
        &mut self.app
    }

    /// How often the app wants its tick.
    pub fn tick_interval(&self) -> Option<Duration> {
        self.app.tick_interval()
    }

    /// Whether the app has ended by itself.
    pub fn finished(&self) -> bool {
        self.app.finished()
    }

    /// Whether the app has ended by itself since this was last asked.
    pub fn has_ended(&mut self) -> bool {
        let ended = self.app.finished() && !self.ended;
        self.ended |= ended;
        ended
    }

    /// Starts shrinking the slot, whose frame is `frame`, onto `icon`,
    /// and fading it out.
    pub fn close(&mut self, ui: &mut SceneProxy, frame: Rect, icon: Rect) {
        // Gone by half way, picked so that what lands on the icon is the
        // copy of the icon, not the app.
        let fade = Transition::new(CLOSE_MS / 2, easing::EASE_IN);
        ui.animate(self.fade, Props::new().opacity(0.0), fade);
        self.shrink_to(ui, frame, icon);
    }

    /// Shrinks onto `icon` from where the slot is, when the icon or the
    /// slot moved while the app is closing.
    pub fn shrink_to(&mut self, ui: &mut SceneProxy, frame: Rect, icon: Rect) {
        let zoom = Transition::new(CLOSE_MS, ZOOM_EASING);
        ui.animate(self.zoom, Props::new().transform(fit(frame, icon)), zoom);
    }

    /// Gives the slot a new frame, and the app its new viewport.
    pub fn set_frame(&mut self, ui: &mut SceneProxy, frame: Rect) {
        ui.set(self.fade, Props::new().frame(frame));
        ui.set(self.zoom, Props::new().frame(inside(frame)));
        self.app.set_frame(ui, frame);
    }

    /// Stops the app and removes the slot.
    pub fn remove(self, ui: &mut SceneProxy) {
        self.app.stop(ui);
        ui.remove(self.fade);
    }
}

#[cfg(test)]
mod tests {
    use viewwire_sdk::{PointerEvent, PointerPhase};

    use super::*;
    use crate::service::testing::{Display, StandIn, close_to};

    const COLOR: u32 = 0x2a3140;
    const ICON: Rect = Rect {
        x: 61.6,
        y: 61.6,
        width: 88.0,
        height: 88.0,
    };
    const FRAME: Rect = Rect {
        x: 0.0,
        y: 48.0,
        width: 800.0,
        height: 552.0,
    };

    fn open() -> (Display, SceneProxy, AppSlot, StandIn) {
        let mut ui = SceneProxy::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
        ui.set_root(root);
        let app = StandIn::new(COLOR);
        let slot = AppSlot::open(&mut ui, Box::new(app.clone()), FRAME, ICON);
        ui.set_children(root, &[slot.layer()]);
        let mut display = Display::new();
        display.apply(&mut ui);
        (display, ui, slot, app)
    }

    #[test]
    fn an_app_grows_out_of_its_icon_and_fades_in() {
        let (mut display, _ui, _slot, app) = open();
        assert_eq!(app.log(), ["viewport 800 552"]);
        // Not visible at first, and so not hit.
        assert!(display.fills(COLOR).is_empty());
        assert_eq!(display.hit(100.0, 100.0).map(LayerId::get), Some(1));
        display.now += f64::from(OPEN_MS) / 2.0;
        let growing = display.fills(COLOR)[0];
        assert!(growing[2] > ICON.width && growing[2] < FRAME.width);
        display.now += f64::from(OPEN_MS);
        assert!(close_to(display.fills(COLOR)[0], FRAME));
    }

    #[test]
    fn a_closing_app_shrinks_onto_its_icon_and_is_removed() {
        let (mut display, mut ui, mut slot, app) = open();
        display.now += 1000.0;
        // The app gets positions in its own coordinates.
        let layer = display.hit(10.0, 58.0);
        let event = PointerEvent::new(PointerPhase::Down, 1, 10.0, 58.0, layer);
        slot.app().pointer(&mut ui, &event);
        assert_eq!(app.log()[1], "Down 10 10 on itself");

        let wide = rect(0.0, 48.0, 1000.0, 552.0);
        slot.set_frame(&mut ui, wide);
        assert_eq!(app.log()[2], "viewport 1000 552");
        slot.close(&mut ui, wide, ICON);
        let moved = rect(300.0, 200.0, 88.0, 88.0);
        slot.shrink_to(&mut ui, wide, moved);
        display.apply(&mut ui);
        display.now += f64::from(CLOSE_MS) / 4.0;
        assert_eq!(display.fills(COLOR).len(), 1, "still fading");
        display.now += f64::from(CLOSE_MS);
        assert!(display.fills(COLOR).is_empty());
        assert_eq!(display.hit(310.0, 210.0).map(LayerId::get), Some(1));

        assert!(!slot.has_ended());
        app.end();
        assert!(slot.has_ended());
        assert!(!slot.has_ended(), "it is said once");
        slot.remove(&mut ui);
        display.apply(&mut ui);
        assert_eq!((ui.layer_count(), display.scene.layer_count()), (1, 1));
    }

    #[test]
    fn a_closed_slot_grows_out_of_its_icon_again_with_the_same_app() {
        let (mut display, mut ui, mut slot, app) = open();
        display.now += 1000.0;
        slot.close(&mut ui, FRAME, ICON);
        display.apply(&mut ui);
        display.now += 2.0 * f64::from(CLOSE_MS);
        assert!(display.fills(COLOR).is_empty());
        let wide = rect(0.0, 48.0, 1000.0, 552.0);
        slot.reopen(&mut ui, wide, ICON);
        display.apply(&mut ui);
        display.now += f64::from(OPEN_MS) / 2.0;
        let growing = display.fills(COLOR)[0];
        assert!(growing[2] > ICON.width && growing[2] < wide.width);
        display.now += f64::from(OPEN_MS);
        assert!(close_to(display.fills(COLOR)[0], wide));
        // Started once, and told of the new viewport.
        assert_eq!(app.log(), ["viewport 800 552", "viewport 1000 552"]);
    }
}
