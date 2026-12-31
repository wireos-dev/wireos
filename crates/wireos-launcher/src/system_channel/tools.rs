//! The area `tools`: the service as one MCP server for an AI agent, in
//! front of every app that is an MCP server (design decision 30).
//!
//! The agent's requests come here, and here they become the requests the
//! service sends to the apps on their system channels: `tools/list` to
//! every app with the permission `tools`, whose tools are merged into
//! one list, each name prefixed with the app's program and a dot;
//! `server/discover` to the same apps, whose `instructions`, how to use
//! their tools, are passed on (design decision 41); and a `tools/call`
//! to the app the tool's name begins with, under the app's own name for
//! it. The apps' responses come back here, and become the
//! agent's. Nothing here reads, writes, or starts an app: the service
//! does, with what [`Relay`] says.
//!
//! The agent and the apps are untrusted alike. What an app answers is
//! checked for its form, and a response that answers nothing the
//! service asked of that app is the app's fault.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use super::{INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR};

/// The revision of MCP the service speaks, as `wireos/mcp` does.
pub const PROTOCOL_VERSION: &str = "2026-07-28";

/// How long an app has to answer before the agent is answered for it.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(30);

/// How long an app has to answer a call of a tool that asks the user
/// first, which it declares with [`ASKS_USER_KEY`] in the tool's
/// `_meta`: the user reads what is to be done and chooses (design
/// decision 34).
pub const ANSWER_USER_WITHIN: Duration = Duration::from_secs(5 * 60);

/// The key of a tool's `_meta` that says it asks the user before it
/// changes anything, as `wireos/mcp` writes it.
pub const ASKS_USER_KEY: &str = "dev.wireos/asksUser";

/// How many requests that were answered for an app, which did not
/// answer in time, are remembered, so that the app's late answer is
/// dropped and does not stop it.
const MAX_LATE: usize = 256;

/// JSON-RPC's code for an error of the server's own.
pub const INTERNAL_ERROR: i32 = -32603;

/// The longest name of a tool, as MCP allows it.
const MAX_TOOL_NAME: usize = 128;

/// The name the service gives itself, as the server the agent sees.
const SERVER_NAME: &str = "wireos";

const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";

/// How long the agent may keep the list of tools, in milliseconds. An
/// app's tools do not change while it runs, but the apps that run do.
const TOOLS_TTL_MS: u64 = 60 * 1000;

/// An app that is an MCP server: which entry of the registry it is, and
/// the program its tools' names are prefixed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolApp {
    pub index: usize,
    pub program: &'static str,
}

/// A message the service is to send to an app.
#[derive(Clone, Debug, PartialEq)]
pub struct ToApp {
    /// Which entry of the registry the app is: the service starts it if
    /// it does not run.
    pub index: usize,
    pub message: Vec<u8>,
}

/// What became of an agent's request: what to send to the apps, and the
/// response, if it is answered at once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steps {
    pub to_apps: Vec<ToApp>,
    pub response: Option<Vec<u8>>,
}

impl Steps {
    fn respond(response: Vec<u8>) -> Steps {
        Steps {
            to_apps: Vec::new(),
            response: Some(response),
        }
    }
}

/// What an app answered: a result or an error, as JSON-RPC carries them.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Result(Value),
    Error(Value),
}

/// A response an app sent, checked for its form.
#[derive(Clone, Debug, PartialEq)]
pub struct AppResponse {
    pub id: i64,
    pub answer: Answer,
}

/// Whether a message from an app is a response, as an MCP server sends,
/// and not a request. `None` for a request, or for what is neither,
/// which is answered as a request that is not one; `Some(Err)` for what
/// is meant as a response but is not one, which stops the app.
pub fn response_of(message: &[u8]) -> Option<Result<AppResponse, &'static str>> {
    let Ok(Value::Object(mut message)) = serde_json::from_slice::<Value>(message) else {
        return None;
    };
    if message.contains_key("method") || !message.contains_key("id") {
        return None;
    }
    let broken = |why| Some(Err(why));
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return broken("a response is not JSON-RPC 2.0");
    }
    let Some(id) = message.get("id").and_then(Value::as_i64) else {
        return broken("a response's id is no id the service gives");
    };
    let answer = match (message.remove("result"), message.remove("error")) {
        (Some(result), None) => Answer::Result(result),
        (None, Some(error)) => {
            let code = error.get("code").and_then(Value::as_i64);
            let text = error.get("message").and_then(Value::as_str);
            if code.and_then(|code| i32::try_from(code).ok()).is_none() || text.is_none() {
                return broken("a response's error is not one");
            }
            Answer::Error(error)
        }
        _ => return broken("a response has not one of a result and an error"),
    };
    Some(Ok(AppResponse { id, answer }))
}

/// What an agent's request waits for.
enum Waiting {
    /// The tools of the apps that have not answered `tools/list` yet,
    /// and those of the apps that have.
    List { apps: Vec<usize>, tools: Vec<Value> },
    /// The apps that have not answered `server/discover` yet, how many
    /// were asked, and the instructions of those that have answered,
    /// with their entry and program.
    Discover {
        apps: Vec<usize>,
        asked: usize,
        instructions: Vec<(usize, &'static str, String)>,
    },
    /// The answer of the app the tool is of.
    Call,
}

/// An agent's request that waits for apps.
struct Pending {
    /// The agent's `id`, to answer with.
    id: Value,
    waiting: Waiting,
    /// When the agent is answered whatever the apps have said.
    deadline: Instant,
    /// The entry of the app whose user a call of a tool that asks the
    /// user first waits for, while it waits.
    asks_user_in: Option<usize>,
}

/// A request the service sent an app, and which agent's request it is
/// part of.
struct Sent {
    index: usize,
    program: &'static str,
    /// The service's own number for the agent's request.
    request: u64,
}

/// The service's MCP server for the agent, and the requests it has sent
/// the apps.
#[derive(Default)]
pub struct Relay {
    /// The `id` of the next request to an app.
    next_id: i64,
    /// The number of the next agent's request.
    next_request: u64,
    sent: HashMap<i64, Sent>,
    pending: HashMap<u64, Pending>,
    /// The tools that ask the user first, by the app's entry and the
    /// tool's own name, as the apps last listed them.
    asking: HashSet<(usize, String)>,
    /// The requests to apps that were answered for, the newest last.
    late: VecDeque<(usize, i64)>,
}

fn encode(message: &Value) -> Vec<u8> {
    serde_json::to_vec(message).expect("a JSON value")
}

/// The response to the agent's request `id` that carries `result`, with
/// what the server is.
fn complete(id: &Value, mut result: Map<String, Value>) -> Vec<u8> {
    result.insert("resultType".into(), json!("complete"));
    let info = json!({"name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION")});
    result.insert("_meta".into(), json!({SERVER_INFO_KEY: info}));
    encode(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// The error response to the agent's request `id`.
fn error(id: &Value, code: i32, message: &str) -> Vec<u8> {
    encode(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message},
    }))
}

/// Whether `id` is one an agent's request may have: a string, or a
/// whole number that every JSON implementation keeps exact.
fn is_id(id: &Value) -> bool {
    match id {
        Value::String(id) => id.len() <= 256,
        Value::Number(id) => id.as_i64().is_some_and(|id| id.unsigned_abs() < 1 << 53),
        _ => false,
    }
}

impl Relay {
    pub fn new() -> Relay {
        Relay::default()
    }

    /// Whether a request to an app waits for its answer.
    pub fn is_waiting(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Whether app `index` is asking its user before a change: a call of
    /// one of its tools that asks the user first waits for its answer,
    /// and the app shows its question, such as a confirmation dialog.
    pub fn asks_user_in(&self, index: usize) -> bool {
        self.pending
            .values()
            .any(|pending| pending.asks_user_in == Some(index))
    }

    /// Takes one request from the agent, a message in JSON. `apps` are
    /// the apps that are MCP servers. A notification is answered with
    /// nothing; every tool answers at once, so there is nothing to
    /// cancel.
    pub fn request(&mut self, message: &[u8], apps: &[ToolApp], now: Instant) -> Steps {
        let Ok(message) = serde_json::from_slice::<Value>(message) else {
            return Steps::respond(error(&Value::Null, PARSE_ERROR, "not JSON"));
        };
        let Value::Object(mut message) = message else {
            return Steps::respond(error(&Value::Null, INVALID_REQUEST, "not a request"));
        };
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Steps::respond(error(&Value::Null, INVALID_REQUEST, "not JSON-RPC 2.0"));
        }
        let Some(id) = message.remove("id") else {
            return Steps::default();
        };
        if !is_id(&id) {
            return Steps::respond(error(&Value::Null, INVALID_REQUEST, "invalid id"));
        }
        let Some(Value::String(method)) = message.remove("method") else {
            return Steps::respond(error(&id, INVALID_REQUEST, "no method"));
        };
        let params = match message.remove("params") {
            None => Map::new(),
            Some(Value::Object(params)) => params,
            Some(_) => {
                return Steps::respond(error(&id, INVALID_PARAMS, "params must be an object"));
            }
        };
        match method.as_str() {
            "server/discover" => self.discover(id, params, apps, now),
            "tools/list" => self.list(id, params, apps, now),
            "tools/call" => self.call(id, params, apps, now),
            _ => Steps::respond(error(&id, METHOD_NOT_FOUND, "unknown method")),
        }
    }

    /// Starts waiting for the agent's request `id`, and returns its
    /// number.
    fn wait(&mut self, id: Value, waiting: Waiting, deadline: Instant) -> u64 {
        let request = self.next_request;
        self.next_request += 1;
        let pending = Pending {
            id,
            waiting,
            deadline,
            asks_user_in: None,
        };
        self.pending.insert(request, pending);
        request
    }

    /// The request for `method` with `params` to `app`, as part of the
    /// agent's request `request`.
    fn send(
        &mut self,
        app: ToolApp,
        method: &str,
        params: &Map<String, Value>,
        request: u64,
    ) -> ToApp {
        self.next_id += 1;
        let id = self.next_id;
        let sent = Sent {
            index: app.index,
            program: app.program,
            request,
        };
        self.sent.insert(id, sent);
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        ToApp {
            index: app.index,
            message: encode(&message),
        }
    }

    fn list(
        &mut self,
        id: Value,
        params: Map<String, Value>,
        apps: &[ToolApp],
        now: Instant,
    ) -> Steps {
        if params.contains_key("cursor") {
            // Every tool is on the one page, so no cursor was given out.
            return Steps::respond(error(&id, INVALID_PARAMS, "unknown cursor"));
        }
        if apps.is_empty() {
            return Steps::respond(listed(&id, Vec::new()));
        }
        let waiting = Waiting::List {
            apps: apps.iter().map(|app| app.index).collect(),
            tools: Vec::new(),
        };
        let request = self.wait(id, waiting, now + ANSWER_WITHIN);
        let to_apps = apps
            .iter()
            .map(|&app| self.send(app, "tools/list", &params, request))
            .collect();
        Steps {
            to_apps,
            response: None,
        }
    }

    /// Asks every app in `apps` for its instructions, which the agent is
    /// answered with once all have answered or the time is up.
    fn discover(
        &mut self,
        id: Value,
        params: Map<String, Value>,
        apps: &[ToolApp],
        now: Instant,
    ) -> Steps {
        if apps.is_empty() {
            return Steps::respond(discovered(&id, 0, Vec::new()));
        }
        let waiting = Waiting::Discover {
            apps: apps.iter().map(|app| app.index).collect(),
            asked: apps.len(),
            instructions: Vec::new(),
        };
        let request = self.wait(id, waiting, now + ANSWER_WITHIN);
        let to_apps = apps
            .iter()
            .map(|&app| self.send(app, "server/discover", &params, request))
            .collect();
        Steps {
            to_apps,
            response: None,
        }
    }

    fn call(
        &mut self,
        id: Value,
        mut params: Map<String, Value>,
        apps: &[ToolApp],
        now: Instant,
    ) -> Steps {
        let name = params.get("name").and_then(Value::as_str).unwrap_or("");
        let found = name.split_once('.').and_then(|(program, tool)| {
            let app = apps.iter().find(|app| app.program == program)?;
            Some((*app, tool.to_owned()))
        });
        let Some((app, tool)) = found else {
            return Steps::respond(error(&id, INVALID_PARAMS, "unknown tool"));
        };
        let asks_user = self.asking.contains(&(app.index, tool.clone()));
        let within = if asks_user {
            ANSWER_USER_WITHIN
        } else {
            ANSWER_WITHIN
        };
        params.insert("name".into(), Value::String(tool));
        let request = self.wait(id, Waiting::Call, now + within);
        if asks_user && let Some(pending) = self.pending.get_mut(&request) {
            pending.asks_user_in = Some(app.index);
        }
        Steps {
            to_apps: vec![self.send(app, "tools/call", &params, request)],
            response: None,
        }
    }

    /// Takes the response that app `index` sent. Returns the agent's
    /// response, once the agent's request has all it waits for, or an
    /// error if the response answers nothing the service asked of the
    /// app, for which the app is stopped.
    pub fn response(
        &mut self,
        index: usize,
        response: AppResponse,
    ) -> Result<Option<Vec<u8>>, &'static str> {
        let Some(sent) = self.sent.remove(&response.id) else {
            if let Some(at) = self
                .late
                .iter()
                .position(|&late| late == (index, response.id))
            {
                // Answered for already: the user chose too late.
                self.late.remove(at);
                return Ok(None);
            }
            return Err("it answered no request");
        };
        if sent.index != index {
            // Another app's request: it waits still.
            self.sent.insert(response.id, sent);
            return Err("it answered no request");
        }
        // The agent's request is gone if it was answered for the app
        // already.
        let Some(pending) = self.pending.get_mut(&sent.request) else {
            return Ok(None);
        };
        let done = match &mut pending.waiting {
            Waiting::Call => true,
            Waiting::List { apps, tools } => {
                apps.retain(|&waiting| waiting != index);
                match response.answer {
                    Answer::Result(ref result) => {
                        self.asking.retain(|(app, _)| *app != index);
                        self.asking
                            .extend(asking(result).into_iter().map(|tool| (index, tool)));
                        tools.extend(prefixed(sent.program, result));
                    }
                    Answer::Error(_) => eprintln!("{} did not list its tools", sent.program),
                }
                apps.is_empty()
            }
            Waiting::Discover {
                apps, instructions, ..
            } => {
                apps.retain(|&waiting| waiting != index);
                match response.answer {
                    Answer::Result(ref result) => {
                        if let Some(text) = result.get("instructions").and_then(Value::as_str)
                            && !text.trim().is_empty()
                        {
                            instructions.push((index, sent.program, text.to_owned()));
                        }
                    }
                    Answer::Error(_) => {
                        eprintln!("{} did not answer server/discover", sent.program)
                    }
                }
                apps.is_empty()
            }
        };
        if !done {
            return Ok(None);
        }
        let pending = self.pending.remove(&sent.request).expect("found above");
        Ok(Some(match pending.waiting {
            Waiting::Call => match response.answer {
                Answer::Result(result) => {
                    encode(&json!({"jsonrpc": "2.0", "id": pending.id, "result": result}))
                }
                Answer::Error(error) => {
                    encode(&json!({"jsonrpc": "2.0", "id": pending.id, "error": error}))
                }
            },
            Waiting::List { tools, .. } => listed(&pending.id, tools),
            Waiting::Discover {
                asked,
                instructions,
                ..
            } => discovered(&pending.id, asked, instructions),
        }))
    }

    /// The responses to the agent's requests whose apps did not answer
    /// by `now`: a list without the tools of the apps that did not
    /// answer, or an error for a call.
    pub fn expire(&mut self, now: Instant) -> Vec<Vec<u8>> {
        let late: Vec<u64> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.deadline <= now)
            .map(|(&request, _)| request)
            .collect();
        let mut responses = Vec::new();
        for request in late {
            let pending = self.pending.remove(&request).expect("listed above");
            let late = &mut self.late;
            self.sent.retain(|&id, sent| {
                let waits = sent.request == request;
                if waits {
                    late.push_back((sent.index, id));
                    if late.len() > MAX_LATE {
                        late.pop_front();
                    }
                }
                !waits
            });
            responses.push(match pending.waiting {
                Waiting::List { tools, .. } => listed(&pending.id, tools),
                Waiting::Discover {
                    asked,
                    instructions,
                    ..
                } => discovered(&pending.id, asked, instructions),
                Waiting::Call => error(
                    &pending.id,
                    INTERNAL_ERROR,
                    "the app did not answer in time",
                ),
            });
        }
        responses
    }

    /// Forgets the requests sent to app `index`, which has stopped: the
    /// agent's requests that wait for it are answered as if it had not
    /// answered in time.
    pub fn stopped(&mut self, index: usize, now: Instant) -> Vec<Vec<u8>> {
        let requests: Vec<u64> = self
            .sent
            .values()
            .filter(|sent| sent.index == index)
            .map(|sent| sent.request)
            .collect();
        self.sent.retain(|_, sent| sent.index != index);
        let mut responses = Vec::new();
        for request in requests {
            let Some(pending) = self.pending.get_mut(&request) else {
                continue;
            };
            if let Waiting::List { apps, .. } | Waiting::Discover { apps, .. } =
                &mut pending.waiting
            {
                apps.retain(|&waiting| waiting != index);
                if !apps.is_empty() {
                    continue;
                }
            }
            pending.deadline = now;
            responses.extend(self.expire(now));
        }
        responses
    }
}

/// What the service says of its tools when it stands for several apps,
/// or none.
const INSTRUCTIONS: &str =
    "The tools of the apps of WireOS. Each tool's name begins with its app's.";

/// The response to `server/discover`, for `asked` apps, with the
/// `instructions` of those that gave any. For one app, its
/// instructions are passed on as they came, so that the service, scoped
/// to one app, is that app's MCP server to the agent; for several, each
/// app's follow the service's own, under its program.
fn discovered(id: &Value, asked: usize, mut instructions: Vec<(usize, &str, String)>) -> Vec<u8> {
    instructions.sort_by_key(|&(index, _, _)| index);
    let text = if asked == 1 {
        instructions.pop().map(|(_, _, text)| text)
    } else {
        let apps = instructions
            .iter()
            .map(|(_, program, text)| format!("\n\nThe tools of {program}: {text}"));
        Some(
            std::iter::once(INSTRUCTIONS.to_owned())
                .chain(apps)
                .collect(),
        )
    };
    let mut result = json!({
        "supportedVersions": [PROTOCOL_VERSION],
        "capabilities": {"tools": {}},
        "ttlMs": TOOLS_TTL_MS,
        "cacheScope": "private",
    });
    if let Some(text) = text {
        result["instructions"] = Value::String(text);
    }
    let Value::Object(result) = result else {
        unreachable!("an object")
    };
    complete(id, result)
}

/// The response to `tools/list` with `tools`.
fn listed(id: &Value, tools: Vec<Value>) -> Vec<u8> {
    let mut result = Map::new();
    result.insert("tools".into(), Value::Array(tools));
    result.insert("ttlMs".into(), json!(TOOLS_TTL_MS));
    result.insert("cacheScope".into(), json!("private"));
    complete(id, result)
}

/// The names of the tools of a result of `tools/list` that ask the user
/// first.
fn asking(result: &Value) -> Vec<String> {
    let tools = result.get("tools").and_then(Value::as_array);
    tools
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|tool| tool.pointer("/_meta/dev.wireos~1asksUser") == Some(&Value::Bool(true)))
        .filter_map(|tool| tool.get("name").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

/// The tools of a result of `tools/list` from the app `program`, each
/// named with the program and a dot before its own name. A tool that is
/// not an object with a name, or whose name would be too long, is left
/// out.
fn prefixed(program: &str, result: &Value) -> Vec<Value> {
    let tools = result.get("tools").and_then(Value::as_array);
    let tools = tools.map(Vec::as_slice).unwrap_or_default();
    let mut named = Vec::new();
    for tool in tools {
        let Some(mut tool) = tool.as_object().cloned() else {
            continue;
        };
        let Some(name) = tool.get("name").and_then(Value::as_str) else {
            continue;
        };
        let name = format!("{program}.{name}");
        if name.len() > MAX_TOOL_NAME {
            eprintln!("a tool of {program} has a name too long");
            continue;
        }
        tool.insert("name".into(), Value::String(name));
        named.push(Value::Object(tool));
    }
    named
}

#[cfg(test)]
mod tests;
