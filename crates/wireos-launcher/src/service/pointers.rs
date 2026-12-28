//! Which part of the screen each pointer's events go to.
//!
//! The display says which layer a pointer is over; hit testing is the
//! display's. From that the service knows the part: the bar and the copy
//! of an icon are its own, the system UI's slot and the open app's slot
//! get what is inside them, and everything else goes to the launcher
//! app.
//!
//! A button other than the primary, such as the secondary, holds the
//! pointer down as the primary does: its presses, drags, and release go
//! to the part it went down on. The bar and the copy of an icon answer
//! only the primary button and ignore the others; an app gets them all.

use std::collections::HashMap;

use viewwire_sdk::{PointerEvent, PointerPhase};

/// A part of the screen that takes pointer events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The bar, with the Home button.
    Bar,
    /// The copy of an icon.
    Copy,
    /// The slot of the app opened as this number, so that a press that
    /// began on one app does not end on the next.
    App(u64),
    /// The launcher app's slot.
    Home,
    /// The system UI's slot, while the system menu is open.
    SystemUi,
}

/// A pointer that is down.
#[derive(Clone, Copy)]
struct Down {
    /// The part it went down on.
    target: Target,
    /// Whether the display reports the buttons held, which a display
    /// without pointer buttons does not: then the pointer is up when no
    /// button is held, even if the platform took the release, as a
    /// browser's context menu does.
    reports_buttons: bool,
}

/// Where each pointer's events go.
#[derive(Default)]
pub struct Pointers {
    /// The part each pointer went down on, which gets its events until
    /// it is up, wherever it goes.
    down: HashMap<u32, Down>,
    /// The part each pointer that is not down was last over.
    over: HashMap<u32, Target>,
}

impl Pointers {
    /// The part that `event` goes to, given the part `hit` that its
    /// pointer is over, and the part the pointer left with this event,
    /// if it left one, which is to be told so.
    pub fn route(&mut self, event: &PointerEvent, hit: Target) -> (Target, Option<Target>) {
        let pointer = event.pointer_id;
        match event.phase {
            PointerPhase::Down | PointerPhase::ButtonDown => {
                // A press with no other button held is a new press, even
                // if the release of an earlier one never came.
                let alone = event.buttons & !(1 << event.button) == 0;
                let down = match self.down.get(&pointer) {
                    Some(&down) if !alone => down,
                    _ => Down {
                        target: hit,
                        reports_buttons: event.buttons != 0,
                    },
                };
                self.down.insert(pointer, down);
                (down.target, None)
            }
            PointerPhase::Up | PointerPhase::ButtonUp => {
                let target = self.down.get(&pointer).map_or(hit, |down| down.target);
                // The primary's release ends the press on a display that
                // does not report buttons, as before them.
                if event.buttons == 0 {
                    self.down.remove(&pointer);
                }
                (target, None)
            }
            PointerPhase::Cancel => (
                self.down.remove(&pointer).map_or(hit, |down| down.target),
                None,
            ),
            PointerPhase::Move => match self.down.get(&pointer) {
                Some(down) if !(down.reports_buttons && event.buttons == 0) => (down.target, None),
                _ => {
                    self.down.remove(&pointer);
                    let before = self.over.insert(pointer, hit);
                    (hit, before.filter(|&before| before != hit))
                }
            },
            PointerPhase::Leave => (self.over.remove(&pointer).unwrap_or(hit), None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(phase: PointerPhase, pointer_id: u32) -> PointerEvent {
        let buttons = match phase {
            PointerPhase::Down | PointerPhase::Move => 1,
            _ => 0,
        };
        PointerEvent {
            buttons,
            ..PointerEvent::new(phase, pointer_id, 0.0, 0.0, None)
        }
    }

    fn button(phase: PointerPhase, button: u32, buttons: u32) -> PointerEvent {
        PointerEvent {
            button,
            buttons,
            ..PointerEvent::new(phase, 1, 0.0, 0.0, None)
        }
    }

    #[test]
    fn a_pointer_that_went_down_keeps_its_part_until_it_is_up() {
        use PointerPhase::{Cancel, Down, Move, Up};
        let mut pointers = Pointers::default();
        let (app, home) = (Target::App(1), Target::Home);
        assert_eq!(pointers.route(&event(Down, 1), app), (app, None));
        assert_eq!(pointers.route(&event(Move, 1), home), (app, None));
        // Another finger has a part of its own.
        assert_eq!(
            pointers.route(&event(Down, 2), Target::Bar),
            (Target::Bar, None)
        );
        assert_eq!(pointers.route(&event(Up, 1), home), (app, None));
        assert_eq!(pointers.route(&event(Cancel, 2), home), (Target::Bar, None));
        // Released, they go to what they are over.
        assert_eq!(pointers.route(&event(Move, 1), home), (home, None));
        assert_eq!(pointers.route(&event(Up, 2), home), (home, None));
    }

    #[test]
    fn a_part_is_told_when_a_pointer_that_is_not_down_leaves_it() {
        use PointerPhase::{Leave, Move};
        let mut pointers = Pointers::default();
        let (app, home) = (Target::App(1), Target::Home);
        assert_eq!(pointers.route(&event(Move, 1), app), (app, None));
        assert_eq!(pointers.route(&event(Move, 1), app), (app, None));
        assert_eq!(pointers.route(&event(Move, 1), home), (home, Some(app)));
        // The next app is another part.
        let next = Target::App(2);
        assert_eq!(pointers.route(&event(Move, 1), next), (next, Some(home)));
        // A pointer that leaves the screen leaves the part it was over.
        assert_eq!(pointers.route(&event(Leave, 1), home), (next, None));
        assert_eq!(pointers.route(&event(Move, 1), home), (home, None));
    }

    #[test]
    fn other_buttons_hold_the_pointer_down_until_the_last_is_up() {
        use PointerPhase::{ButtonDown, ButtonUp, Down, Move, Up};
        let mut pointers = Pointers::default();
        let (app, home, bar) = (Target::App(1), Target::Home, Target::Bar);
        // The secondary button goes down on the app and drags.
        assert_eq!(pointers.route(&button(ButtonDown, 2, 4), app), (app, None));
        assert_eq!(pointers.route(&button(Move, 0, 4), home), (app, None));
        // The primary joins it, and goes up first: still the app's.
        assert_eq!(pointers.route(&button(Down, 0, 5), bar), (app, None));
        assert_eq!(pointers.route(&button(Up, 0, 4), bar), (app, None));
        assert_eq!(pointers.route(&button(ButtonUp, 2, 0), bar), (app, None));
        assert_eq!(pointers.route(&button(Move, 0, 0), bar), (bar, None));
    }

    #[test]
    fn a_press_whose_release_never_came_ends_with_the_next() {
        use PointerPhase::{ButtonDown, Down, Move};
        let mut pointers = Pointers::default();
        let (home, bar) = (Target::Home, Target::Bar);
        // A browser's context menu took the release of the secondary button.
        assert_eq!(
            pointers.route(&button(ButtonDown, 2, 4), home),
            (home, None)
        );
        // A move with nothing held shows the press is over.
        assert_eq!(pointers.route(&button(Move, 0, 0), bar), (bar, None));
        assert_eq!(
            pointers.route(&button(ButtonDown, 2, 4), home),
            (home, None)
        );
        // So does a press with nothing else held.
        assert_eq!(pointers.route(&button(Down, 0, 1), bar), (bar, None));
    }
}
