//! The area `apps` of the system channel, for the launcher app: listing
//! the apps of the registry, and opening one.
//!
//! This is the area's state and nothing else: which app is open, what a
//! request is answered with, and what the service is to do about it.
//! Nothing here starts a process or draws.

use serde_json::{Map, Value, json};
use viewwire_sdk::Rect;

use super::{Failure, METHOD_NOT_FOUND};
use crate::launcher::{Face, RegisteredApp};

/// What the service is to do for a request that was answered with a
/// result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Start app `index` of the registry and let it grow out of `icon`,
    /// after removing at once an app that is still closing.
    Open { index: usize, icon: Rect },
    /// The icon of the app in the slot, app `index`, is at `icon` now.
    SetIcon { index: usize, icon: Rect },
}

/// A request answered with a result.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub result: Value,
    pub action: Option<Action>,
    /// The events to send after the response, in order.
    pub events: Vec<Vec<u8>>,
}

impl Outcome {
    fn of(result: Value) -> Outcome {
        Outcome {
            result,
            action: None,
            events: Vec::new(),
        }
    }
}

/// The area's state: the registry, and the app in the slot.
pub struct Apps {
    registry: &'static [RegisteredApp],
    /// The app in the slot, and whether it is shrinking back into its
    /// icon.
    slot: Option<(usize, bool)>,
}

impl Apps {
    /// The area for the apps of `registry`, none of them open.
    pub fn new(registry: &'static [RegisteredApp]) -> Apps {
        Apps {
            registry,
            slot: None,
        }
    }

    /// The app in the slot, as its index in the registry, and whether it
    /// is closing.
    pub fn slot(&self) -> Option<(usize, bool)> {
        self.slot
    }

    /// Answers the request for `action`, the part of the method's name
    /// after `apps.`.
    pub fn handle(
        &mut self,
        action: &str,
        _params: &Map<String, Value>,
    ) -> Result<Outcome, Failure> {
        match action {
            "list" => Ok(Outcome::of(json!({"apps": self.list()}))),
            _ => Err(Failure::new(METHOD_NOT_FOUND, super::NO_SUCH_METHOD)),
        }
    }

    fn list(&self) -> Vec<Value> {
        self.registry
            .iter()
            .map(|app| {
                let face: Vec<&str> = match &app.face {
                    Face::Glyph(text) => vec![text],
                    Face::Quad(texts) => texts.to_vec(),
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
                listed
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
