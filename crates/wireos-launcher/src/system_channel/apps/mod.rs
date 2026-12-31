//! The area `apps` of the system channel, for the launcher app: listing
//! the apps of the registry, and opening one.
//!
//! This is the area's state and nothing else: which app is open, what a
//! request is answered with, and what the service is to do about it.
//! Nothing here starts a process or draws.

use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use viewwire_sdk::{Rect, rect};

use super::{
    Action, Failure, INVALID_PARAMS, Outcome, REFUSED, Rate, TOO_OFTEN, event, no_such_method,
};
use crate::registry::{Face, RegisteredApp};

/// How far from zero an icon's `x` and `y` may be, and how large its
/// `width` and `height`, in logical pixels.
pub const MAX_ICON_EXTENT: f64 = 100_000.0;
/// The smallest `width` and `height` of an icon.
pub const MIN_ICON_SIZE: f64 = 1.0;

/// How many apps may be opened by request in each [`OPENS_WINDOW`]: each
/// is a process started. More than a user's taps come to; `apps.open`
/// is refused beyond it.
pub const MAX_OPENS: u32 = 30;
pub const OPENS_WINDOW: Duration = Duration::from_secs(10);

/// The area's state: the registry, and the app in the slot.
pub struct Apps {
    registry: &'static [RegisteredApp],
    /// The app in the slot, and whether it is shrinking back into its
    /// icon.
    slot: Option<(usize, bool)>,
    /// How often an app was opened by request.
    opens: Rate,
}

impl Apps {
    /// The area for the apps of `registry`, none of them open.
    pub fn new(registry: &'static [RegisteredApp]) -> Apps {
        Apps {
            registry,
            slot: None,
            opens: Rate::new(MAX_OPENS, OPENS_WINDOW),
        }
    }

    /// The app in the slot, as its index in the registry, and whether it
    /// is closing.
    pub fn slot(&self) -> Option<(usize, bool)> {
        self.slot
    }

    /// Answers the request for `action`, the part of the method's name
    /// after `apps.`, as if every app could be started.
    pub fn handle(
        &mut self,
        action: &str,
        params: &Map<String, Value>,
    ) -> Result<Outcome, Failure> {
        self.handle_with(action, params, &|_| None)
    }

    /// Answers the request for `action`, where `unavailable` says why an
    /// app cannot be started, if it cannot: the list says so of it, and
    /// opening it is refused with that.
    pub fn handle_with(
        &mut self,
        action: &str,
        params: &Map<String, Value>,
        unavailable: &dyn Fn(&RegisteredApp) -> Option<String>,
    ) -> Result<Outcome, Failure> {
        match action {
            "list" => {
                let mut result = json!({"apps": self.list(unavailable)});
                // For a launcher app that is started while an app is
                // open: the events of that app's opening went to the
                // one before it.
                if let Some((index, closing)) = self.slot {
                    let id = self.registry[index].program;
                    result["open"] = json!({"id": id, "closing": closing});
                }
                Ok(Outcome::of(result))
            }
            "open" => self.open(params, unavailable),
            "setIcon" => self.set_icon(params),
            _ => Err(no_such_method()),
        }
    }

    fn list(&self, unavailable: &dyn Fn(&RegisteredApp) -> Option<String>) -> Vec<Value> {
        self.registry
            .iter()
            .map(|app| {
                let face: Vec<&str> = match &app.face {
                    Face::Glyph(text) => vec![text],
                    Face::Quad(texts) => texts.to_vec(),
                    Face::Trio(texts) => texts.to_vec(),
                };
                let mut listed = json!({
                    "id": app.program,
                    "name": app.name,
                    "color": format!("#{:06x}", app.color),
                    "face": face,
                });
                if let Some(folder) = app.folder {
                    listed["folder"] = folder.into();
                }
                if let Some(why) = unavailable(app) {
                    listed["unavailable"] = why.into();
                }
                listed
            })
            .collect()
    }

    fn open(
        &mut self,
        params: &Map<String, Value>,
        unavailable: &dyn Fn(&RegisteredApp) -> Option<String>,
    ) -> Result<Outcome, Failure> {
        let (index, icon) = self.app_and_icon(params)?;
        if let Some(why) = unavailable(&self.registry[index]) {
            return Err(Failure::new(REFUSED, format!("apps.open: {why}")));
        }
        let mut events = Vec::new();
        match self.slot {
            // What was asked for is so already: the user opened the app
            // again from the copy of its icon, and the launcher app asked
            // before it heard. Nothing is started; the icon is where the
            // launcher app says.
            Some((open, false)) if open == index => {
                return Ok(Outcome::doing(Action::SetIcon { index, icon }));
            }
            Some((_, false)) => {
                return Err(Failure::new(REFUSED, "apps.open: another app is open"));
            }
            // The slot holds one app: one that is still closing goes.
            Some((closing, true)) => events.push(self.event("apps.closed", closing)),
            None => {}
        }
        if !self.opens.allows(Instant::now()) {
            return Err(Failure::new(TOO_OFTEN, "apps.open: asked too often"));
        }
        self.slot = Some((index, false));
        events.push(self.event("apps.opened", index));
        Ok(Outcome {
            result: json!({}),
            action: Some(Action::Open { index, icon }),
            events,
        })
    }

    fn set_icon(&mut self, params: &Map<String, Value>) -> Result<Outcome, Failure> {
        let (index, icon) = self.app_and_icon(params)?;
        if self.slot.map(|(open, _)| open) != Some(index) {
            return Err(Failure::new(REFUSED, "apps.setIcon: the app is not open"));
        }
        Ok(Outcome::doing(Action::SetIcon { index, icon }))
    }

    /// The parameters `id`, as an index of the registry, and `icon`.
    fn app_and_icon(&self, params: &Map<String, Value>) -> Result<(usize, Rect), Failure> {
        let Some(Value::String(id)) = params.get("id") else {
            return Err(Failure::params("id is not a string"));
        };
        let index = self
            .registry
            .iter()
            .position(|app| app.program == id)
            .ok_or_else(|| Failure::new(INVALID_PARAMS, "id names no app"))?;
        let Some(Value::Object(icon)) = params.get("icon") else {
            return Err(Failure::params("icon is not a rectangle"));
        };
        let side = |name: &str, least: f64| {
            let value = icon.get(name).and_then(Value::as_f64);
            // A JSON number is finite, and so is its `f32`, being small.
            value
                .filter(|value| (least..=MAX_ICON_EXTENT).contains(value))
                .map(|value| value as f32)
                .ok_or_else(|| Failure::params(format!("icon.{name} is not a number in range")))
        };
        let icon = rect(
            side("x", -MAX_ICON_EXTENT)?,
            side("y", -MAX_ICON_EXTENT)?,
            side("width", MIN_ICON_SIZE)?,
            side("height", MIN_ICON_SIZE)?,
        );
        Ok((index, icon))
    }

    fn event(&self, method: &str, index: usize) -> Vec<u8> {
        event(method, json!({"id": self.registry[index].program}))
    }

    /// The registry is `registry` now, which holds every app the one
    /// before did, at the same place, and more or other apps after: an
    /// app a model generated (design decision 35). Returns the event
    /// `apps.changed`, which tells the launcher app to list the apps
    /// again, naming the app at `index`, which is new or was replaced.
    pub fn set_registry(&mut self, registry: &'static [RegisteredApp], index: usize) -> Vec<u8> {
        debug_assert!(registry.len() >= self.registry.len());
        self.registry = registry;
        self.event("apps.changed", index)
    }

    /// The open app has started to shrink back into its icon, because
    /// the user pressed Home or the app ended by itself. Returns the
    /// event to send, unless no app is open.
    pub fn closing(&mut self) -> Option<Vec<u8>> {
        let (index, false) = self.slot? else {
            return None;
        };
        self.slot = Some((index, true));
        Some(self.event("apps.closing", index))
    }

    /// The closing app grows out of its icon again, because the user
    /// pressed the copy of the icon that still lay over it. Returns the
    /// event to send, unless no app is closing.
    pub fn reopened(&mut self) -> Option<Vec<u8>> {
        let (index, true) = self.slot? else {
            return None;
        };
        self.slot = Some((index, false));
        Some(self.event("apps.opened", index))
    }

    /// The closing app is gone. Returns the event to send, unless no app
    /// is closing.
    pub fn closed(&mut self) -> Option<Vec<u8>> {
        let (index, true) = self.slot? else {
            return None;
        };
        self.slot = None;
        Some(self.event("apps.closed", index))
    }
}

#[cfg(test)]
mod tests;
