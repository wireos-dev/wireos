//! The launcher service's screen, written with layers.
//!
//! The service draws what no app may draw on, bottom to top:
//!
//! 1. The launcher app's slot, the whole viewport. The launcher app is
//!    the home screen; the service starts it first and never closes it.
//! 2. The copy of an app's icon, which grows with an opening app and
//!    shrinks with a closing one, so that the icon's color fills the
//!    space while the app fades in or out.
//! 3. The slot of the app that is open, below the bar.
//! 4. The bar, with the app's name and the Home button.
//!
//! The launcher app asks for an app over the system channel, and says
//! where the app's icon is; see `docs/system-channel.md`.

use viewwire_sdk::{CubicBezier, Rect, Transform, rect};

mod bar;
mod home;
mod icon_copy;
mod slot;
mod start;
#[cfg(test)]
mod testing;

pub use bar::Bar;
pub use home::{GIVEN_UP, Home, MAX_RESTARTS};
pub use icon_copy::IconCopy;
pub use slot::AppSlot;
pub use start::{Nothing, Processes, Start, Started};

/// The height of the bar above an open app.
pub const BAR_HEIGHT: f32 = 48.0;
/// How long an app takes to grow out of its icon, and to shrink back
/// into it. The launcher app moves the home screen in the same time.
pub const OPEN_MS: u32 = 420;
pub const CLOSE_MS: u32 = 360;
/// Fast at first and settling gently, like something thrown into place.
const ZOOM_EASING: CubicBezier = CubicBezier {
    x1: 0.2,
    y1: 0.9,
    x2: 0.3,
    y2: 1.0,
};
/// Opacity of an icon on the home screen, which the copy of one has when
/// it lies over it.
const ICON_OPACITY: f32 = 0.8;
/// Opacity of a pressed button, as a fraction of its usual opacity.
const PRESSED_OPACITY: f32 = 0.6;

/// Where apps run: below the bar, in a viewport `width` by `height`.
pub fn slot_frame((width, height): (f32, f32)) -> Rect {
    rect(0.0, BAR_HEIGHT, width, (height - BAR_HEIGHT).max(0.0))
}

/// The transform that shrinks a layer with frame `from` onto `to`.
pub fn fit(from: Rect, to: Rect) -> Transform {
    // Displays reject infinite scales, so an empty slot is treated as tiny.
    let (width, height) = (from.width.max(1.0), from.height.max(1.0));
    Transform::new()
        .scale(to.width / width, to.height / height)
        .translate(
            to.x + to.width / 2.0 - (from.x + width / 2.0),
            to.y + to.height / 2.0 - (from.y + height / 2.0),
            0.0,
        )
}

#[cfg(test)]
mod tests {
    use viewwire_sdk::{Props, SceneProxy};

    use super::testing::Display;
    use super::*;

    #[test]
    fn fit_shrinks_one_rectangle_onto_another() {
        let mut ui = SceneProxy::new();
        let from = rect(0.0, 48.0, 800.0, 552.0);
        let to = rect(61.6, 61.6, 88.0, 88.0);
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
        let layer = ui.create_layer(Props::new().frame(from).transform(fit(from, to)));
        ui.set_children(root, &[layer]);
        ui.set_root(root);
        let mut display = Display::new();
        display.apply(&mut ui);
        let hit = |x, y| display.hit(x, y) == Some(layer);
        assert!(hit(to.x + 1.0, to.y + 1.0));
        assert!(hit(to.x + to.width - 1.0, to.y + to.height - 1.0));
        assert!(!hit(to.x - 1.0, to.y + 1.0));
        assert!(!hit(to.x + to.width + 1.0, to.y + to.height - 1.0));
    }
}
