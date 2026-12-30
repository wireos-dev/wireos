//! The system channel: how an app asks the system for something, as
//! `docs/system-channel.md` describes it.
//!
//! The channel carries JSON-RPC 2.0. An app sends requests, the service
//! answers each with one response, and the service sends events, which
//! are notifications. Here are the messages: a request is parsed and
//! checked, and responses and events are built. Nothing here reads or
//! writes.
//!
//! Everything an app sends is untrusted. A message that is not a request
//! is answered with an error and changes nothing.

use serde_json::{Map, Value, json};
use viewwire_sdk::Rect;

use crate::registry::Permission;

pub mod apps;
mod link;
pub mod menu;
mod rate;
pub mod settings;
pub mod system_ui;
pub mod tools;

pub use apps::Apps;
pub use link::{MAX_REQUESTS, REQUESTS_WINDOW, SystemLink};
pub use rate::Rate;

/// The longest message the channel carries, in bytes. An app that sends a
/// longer one is stopped.
pub const MAX_MESSAGE_LENGTH: usize = 64 * 1024;

/// The message is not JSON.
pub const PARSE_ERROR: i32 = -32700;
/// The message is JSON, but not a request.
pub const INVALID_REQUEST: i32 = -32600;
/// There is no such method, or the app has no permission for it. The two
/// are not told apart, so an app cannot learn what exists.
pub const METHOD_NOT_FOUND: i32 = -32601;
/// A parameter is missing, of the wrong type, or out of range.
pub const INVALID_PARAMS: i32 = -32602;
/// The first of the codes for a request the service refuses for a reason
/// of the method's own.
pub const REFUSED: i32 = -32000;
/// A request that is refused because the app made it too often.
pub const TOO_OFTEN: i32 = -32001;

/// What an app is told of a method it may not call, whether or not the
/// method exists.
const NO_SUCH_METHOD: &str = "no such method";

/// What an app is told of a result too long to send.
const TOO_LONG: &str = "the result is longer than a message may be";

/// The largest whole number that every JSON implementation keeps exact,
/// 2^53 - 1: an `id` is at most this far from zero.
const MAX_ID: i64 = (1 << 53) - 1;

/// A request from an app, checked for its form only: whether the method
/// exists and what its parameters must be is the method's area's to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: i64,
    pub method: String,
    /// The parameters by name; empty if the request had none.
    pub params: Map<String, Value>,
}

/// Why a request is not answered with a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: i32,
    pub message: String,
}

impl Failure {
    pub fn new(code: i32, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
        }
    }

    /// The failure of a parameter, which `what` describes.
    pub fn params(what: impl Into<String>) -> Failure {
        Failure::new(INVALID_PARAMS, what)
    }
}

/// The `id` of a message, if it has one that a request may have.
fn id_of(message: &Map<String, Value>) -> Option<i64> {
    let id = message.get("id")?.as_i64()?;
    (-MAX_ID..=MAX_ID).contains(&id).then_some(id)
}

/// Parses one message from an app. An `Err` holds the `id` to answer
/// with, if the message had a usable one, and the failure.
pub fn parse(message: &[u8]) -> Result<Request, (Option<i64>, Failure)> {
    // Also fails for text that is not UTF-8, for numbers no JSON number
    // can be, and for arrays and objects nested too deeply.
    let value: Value = serde_json::from_slice(message)
        .map_err(|_| (None, Failure::new(PARSE_ERROR, "not JSON")))?;
    // A batch is an array, and is not taken.
    let Value::Object(mut message) = value else {
        return Err((None, Failure::new(INVALID_REQUEST, "not a request")));
    };
    let id = id_of(&message);
    let invalid = |what: &str| (id, Failure::new(INVALID_REQUEST, what));
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(invalid("not JSON-RPC 2.0"));
    }
    let Some(Value::String(method)) = message.remove("method") else {
        return Err(invalid("not a request"));
    };
    // A message without an `id` is a notification, which an app does not
    // send.
    let id = id.ok_or_else(|| invalid("the id is not a whole number"))?;
    let params = match message.remove("params") {
        None => Map::new(),
        Some(Value::Object(params)) => params,
        // Parameters by position are not taken.
        Some(_) => return Err((Some(id), Failure::params("params is not an object"))),
    };
    Ok(Request { id, method, params })
}

fn encode(message: Value) -> Vec<u8> {
    // A `Value` is always written: its keys are strings.
    serde_json::to_vec(&message).expect("a JSON value")
}

/// The response to request `id` that carries `result`.
pub fn result(id: i64, result: Value) -> Vec<u8> {
    encode(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// The response that carries `failure`, to request `id`, or to a message
/// whose `id` could not be read.
pub fn error(id: Option<i64>, failure: &Failure) -> Vec<u8> {
    encode(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": failure.code, "message": failure.message},
    }))
}

/// The event `method` with `params`.
pub fn event(method: &str, params: Value) -> Vec<u8> {
    encode(json!({"jsonrpc": "2.0", "method": method, "params": params}))
}

/// What the service is to do for a request that was answered with a
/// result.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Start app `index` of the registry and let it grow out of `icon`,
    /// after removing at once an app that is still closing.
    Open { index: usize, icon: Rect },
    /// The icon of the app in the slot, app `index`, is at `icon` now.
    SetIcon { index: usize, icon: Rect },
    /// The app that asked has this system menu now, in place of the one it had.
    SetMenu(menu::Menu),
    /// The user picked the item `id` of the system menu of the app in front.
    Pick(String),
    /// The user closed the system menu without picking anything.
    Dismiss,
    /// The user typed this prompt under the open app.
    Prompt(String),
    /// The user asked to undo the last change of the open AI-generated
    /// app, which the field under it made.
    Undo,
    /// Settings changed, which the apps they are of, and the Settings
    /// app, are to be told of.
    SettingsChanged(Vec<crate::settings::Change>),
    /// The user gave their own OpenRouter API key for this connection,
    /// or took it back with `None`.
    SetApiKey(Option<crate::agent::ApiKey>),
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
    /// An empty result, and `action`.
    pub fn doing(action: Action) -> Outcome {
        Outcome {
            action: Some(action),
            ..Outcome::of(json!({}))
        }
    }

    /// `result`, and nothing to do.
    pub fn of(result: Value) -> Outcome {
        Outcome {
            result,
            action: None,
            events: Vec::new(),
        }
    }
}

/// The failure of a method that does not exist, or that the app has no
/// permission for: the two are told apart nowhere.
pub fn no_such_method() -> Failure {
    Failure::new(METHOD_NOT_FOUND, NO_SUCH_METHOD)
}

/// What the service does about one message from an app.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// The response to send.
    pub response: Vec<u8>,
    /// What the service is to do, if the request asked for something.
    pub action: Option<Action>,
    /// The events to send after the response, in order.
    pub events: Vec<Vec<u8>>,
}

/// Answers one `message` from an app whose entry in the registry has
/// `permissions`. A method of an area that the app has no permission for
/// is answered like one that does not exist; one of an area it has is
/// answered by `handle`, with the area's permission, the part of the
/// method's name after the area, and the parameters.
pub fn answer(
    permissions: &[Permission],
    message: &[u8],
    handle: impl FnOnce(Permission, &str, &Map<String, Value>) -> Result<Outcome, Failure>,
) -> Answer {
    let failed = |id, failure: &Failure| Answer {
        response: error(id, failure),
        action: None,
        events: Vec::new(),
    };
    let request = match parse(message) {
        Ok(request) => request,
        Err((id, failure)) => return failed(id, &failure),
    };
    let (area, action) = request.method.split_once('.').unwrap_or(("", ""));
    let outcome = match permissions.iter().find(|held| held.area() == area) {
        Some(&permission) => handle(permission, action, &request.params),
        None => Err(no_such_method()),
    };
    match outcome {
        // A result longer than a message may be is not sent: the app
        // would take it for a broken channel. What it asked for is done.
        Ok(outcome) => {
            let mut response = result(request.id, outcome.result);
            if response.len() > MAX_MESSAGE_LENGTH {
                response = error(Some(request.id), &Failure::new(REFUSED, TOO_LONG));
            }
            Answer {
                response,
                action: outcome.action,
                events: outcome.events,
            }
        }
        Err(failure) => failed(Some(request.id), &failure),
    }
}

#[cfg(test)]
mod tests;
