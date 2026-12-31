//! Tests of the service's MCP server for the agent.

use serde_json::{Value, json};

use super::*;

const CALENDAR: ToolApp = ToolApp {
    index: 3,
    program: "calendar",
};
const NOTES: ToolApp = ToolApp {
    index: 5,
    program: "notes",
};

fn meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

fn ask(relay: &mut Relay, id: Value, method: &str, params: Value, now: Instant) -> Steps {
    let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    relay.request(message.to_string().as_bytes(), &[CALENDAR, NOTES], now)
}

fn parsed(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn answer(id: &Value, result: Value) -> AppResponse {
    AppResponse {
        id: id.as_i64().unwrap(),
        answer: Answer::Result(result),
    }
}

fn discover_with(apps: &[ToolApp], relay: &mut Relay, now: Instant) -> Steps {
    let message = json!({"jsonrpc": "2.0", "id": "a", "method": "server/discover", "params": {"_meta": meta()}});
    relay.request(message.to_string().as_bytes(), apps, now)
}

#[test]
fn discover_without_apps_is_answered_by_the_service() {
    let mut relay = Relay::new();
    let steps = discover_with(&[], &mut relay, Instant::now());
    assert!(steps.to_apps.is_empty());
    let response = parsed(&steps.response.unwrap());
    assert_eq!(response["id"], "a");
    assert_eq!(
        response["result"]["supportedVersions"],
        json!([PROTOCOL_VERSION])
    );
    assert_eq!(response["result"]["instructions"], INSTRUCTIONS);
    assert_eq!(
        response["result"]["_meta"][SERVER_INFO_KEY]["name"],
        "wireos"
    );
}

#[test]
fn the_instructions_of_the_one_app_in_scope_are_passed_on_as_they_came() {
    let mut relay = Relay::new();
    let steps = discover_with(&[CALENDAR], &mut relay, Instant::now());
    assert!(steps.response.is_none());
    let [to] = steps.to_apps.as_slice() else {
        panic!("one message");
    };
    assert_eq!(to.index, 3);
    let sent = parsed(&to.message);
    assert_eq!(sent["method"], "server/discover");
    assert_eq!(sent["params"]["_meta"], meta());
    let result = json!({"instructions": "Look the day up first.", "capabilities": {}});
    let response = parsed(
        &relay
            .response(3, answer(&sent["id"], result))
            .unwrap()
            .unwrap(),
    );
    assert_eq!(response["id"], "a");
    assert_eq!(response["result"]["instructions"], "Look the day up first.");
    // The service's own, not the app's.
    assert_eq!(response["result"]["capabilities"], json!({"tools": {}}));
    assert_eq!(
        response["result"]["_meta"][SERVER_INFO_KEY]["name"],
        "wireos"
    );
    assert!(!relay.is_waiting());
}

#[test]
fn an_app_without_instructions_gives_none() {
    let mut relay = Relay::new();
    let steps = discover_with(&[CALENDAR], &mut relay, Instant::now());
    let sent = parsed(&steps.to_apps[0].message);
    let result = json!({"instructions": 42});
    let response = parsed(
        &relay
            .response(3, answer(&sent["id"], result))
            .unwrap()
            .unwrap(),
    );
    assert!(response["result"].get("instructions").is_none());
}

#[test]
fn the_instructions_of_several_apps_follow_the_services_under_their_programs() {
    let mut relay = Relay::new();
    let now = Instant::now();
    let steps = discover_with(&[CALENDAR, NOTES], &mut relay, now);
    let sent: Vec<Value> = steps.to_apps.iter().map(|to| parsed(&to.message)).collect();
    let notes = json!({"instructions": "Read long notes in parts."});
    assert_eq!(relay.response(5, answer(&sent[1]["id"], notes)), Ok(None));
    let calendar = json!({"instructions": "Look the day up first."});
    let response = parsed(
        &relay
            .response(3, answer(&sent[0]["id"], calendar))
            .unwrap()
            .unwrap(),
    );
    assert_eq!(
        response["result"]["instructions"],
        format!(
            "{INSTRUCTIONS}\n\nThe tools of calendar: Look the day up first.\n\nThe tools of notes: Read long notes in parts."
        )
    );
}

#[test]
fn discover_is_answered_without_an_app_that_does_not_answer() {
    let mut relay = Relay::new();
    let now = Instant::now();
    let steps = discover_with(&[CALENDAR, NOTES], &mut relay, now);
    let sent = parsed(&steps.to_apps[1].message);
    let notes = json!({"instructions": "Read long notes in parts."});
    assert_eq!(relay.response(5, answer(&sent["id"], notes)), Ok(None));
    let responses = relay.expire(now + ANSWER_WITHIN);
    let response = parsed(&responses[0]);
    assert_eq!(
        response["result"]["instructions"],
        format!("{INSTRUCTIONS}\n\nThe tools of notes: Read long notes in parts.")
    );
    assert!(relay.stopped(3, now).is_empty());
}

#[test]
fn the_tools_of_every_app_are_merged_under_their_programs() {
    let mut relay = Relay::new();
    let now = Instant::now();
    let steps = ask(
        &mut relay,
        json!(1),
        "tools/list",
        json!({"_meta": meta()}),
        now,
    );
    assert!(steps.response.is_none());
    let sent: Vec<Value> = steps.to_apps.iter().map(|to| parsed(&to.message)).collect();
    assert_eq!(
        steps.to_apps.iter().map(|to| to.index).collect::<Vec<_>>(),
        [3, 5]
    );
    assert!(sent.iter().all(|message| message["method"] == "tools/list"));
    assert_eq!(sent[0]["params"]["_meta"], meta());
    assert_ne!(sent[0]["id"], sent[1]["id"]);

    let tool =
        |name: &str| json!({"name": name, "description": "", "inputSchema": {"type": "object"}});
    let notes = json!({"tools": [tool("find"), "not a tool", {"description": "no name"}, tool(&"x".repeat(124))]});
    assert_eq!(relay.response(5, answer(&sent[1]["id"], notes)), Ok(None));
    let calendar = json!({"tools": [tool("create_event"), tool("list_events")]});
    let response = relay
        .response(3, answer(&sent[0]["id"], calendar))
        .unwrap()
        .unwrap();
    let response = parsed(&response);
    assert_eq!(response["id"], 1);
    let names: Vec<&str> = response["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "notes.find",
            "calendar.create_event",
            "calendar.list_events"
        ]
    );
    assert!(!relay.is_waiting());
}

#[test]
fn a_call_goes_to_its_app_under_its_own_name_and_comes_back() {
    let mut relay = Relay::new();
    let params =
        json!({"name": "calendar.create_event", "arguments": {"title": "Lunch"}, "_meta": meta()});
    let steps = ask(&mut relay, json!("x"), "tools/call", params, Instant::now());
    let [to] = steps.to_apps.as_slice() else {
        panic!("one message");
    };
    assert_eq!(to.index, 3);
    let sent = parsed(&to.message);
    assert_eq!(sent["params"]["name"], "create_event");
    assert_eq!(sent["params"]["arguments"], json!({"title": "Lunch"}));
    // Another app cannot answer it.
    let result = json!({"content": [], "isError": false});
    assert!(
        relay
            .response(5, answer(&sent["id"], result.clone()))
            .is_err()
    );
    let response = parsed(
        &relay
            .response(3, answer(&sent["id"], result.clone()))
            .unwrap()
            .unwrap(),
    );
    assert_eq!(
        response,
        json!({"jsonrpc": "2.0", "id": "x", "result": result})
    );
    // Nor can it answer twice.
    assert!(relay.response(3, answer(&sent["id"], json!({}))).is_err());
}

#[test]
fn an_app_s_error_reaches_the_agent() {
    let mut relay = Relay::new();
    let params = json!({"name": "notes.find", "_meta": meta()});
    let steps = ask(&mut relay, json!(2), "tools/call", params, Instant::now());
    let id = parsed(&steps.to_apps[0].message)["id"].as_i64().unwrap();
    let error = json!({"code": -32602, "message": "unknown tool"});
    let answer = Answer::Error(error.clone());
    let response = relay
        .response(5, AppResponse { id, answer })
        .unwrap()
        .unwrap();
    assert_eq!(parsed(&response)["error"], error);
}

#[test]
fn what_is_not_a_request_or_names_no_app_is_refused() {
    let mut relay = Relay::new();
    let now = Instant::now();
    let refused = |relay: &mut Relay, message: &str| {
        let steps = relay.request(message.as_bytes(), &[CALENDAR], now);
        assert!(steps.to_apps.is_empty(), "{message}");
        parsed(&steps.response.unwrap())["error"]["code"]
            .as_i64()
            .unwrap()
    };
    assert_eq!(refused(&mut relay, "{"), -32700);
    assert_eq!(refused(&mut relay, "[]"), -32600);
    assert_eq!(
        refused(&mut relay, r#"{"id": 1, "method": "tools/list"}"#),
        -32600
    );
    assert_eq!(
        refused(
            &mut relay,
            r#"{"jsonrpc": "2.0", "id": 1.5, "method": "tools/list"}"#
        ),
        -32600
    );
    assert_eq!(
        refused(&mut relay, r#"{"jsonrpc": "2.0", "id": 1}"#),
        -32600
    );
    assert_eq!(
        refused(
            &mut relay,
            r#"{"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": []}"#
        ),
        -32602
    );
    assert_eq!(
        refused(
            &mut relay,
            r#"{"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"cursor": "a"}}"#
        ),
        -32602
    );
    assert_eq!(
        refused(
            &mut relay,
            r#"{"jsonrpc": "2.0", "id": 1, "method": "nothing"}"#
        ),
        -32601
    );
    for name in ["create_event", "notes.find", "calendar", ".x", ""] {
        let message =
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name}});
        assert_eq!(refused(&mut relay, &message.to_string()), -32602, "{name}");
    }
    // A notification is answered with nothing.
    let steps = relay.request(
        br#"{"jsonrpc": "2.0", "method": "notifications/cancelled"}"#,
        &[CALENDAR],
        now,
    );
    assert_eq!(steps, Steps::default());
    assert!(!relay.is_waiting());
}

#[test]
fn an_app_that_does_not_answer_in_time_is_answered_for() {
    let mut relay = Relay::new();
    let now = Instant::now();
    let list = ask(&mut relay, json!(1), "tools/list", json!({}), now);
    let call = ask(
        &mut relay,
        json!(2),
        "tools/call",
        json!({"name": "notes.find"}),
        now,
    );
    let calendar = parsed(&list.to_apps[0].message)["id"].clone();
    let tools = json!({"tools": [{"name": "a"}]});
    assert_eq!(relay.response(3, answer(&calendar, tools)), Ok(None));
    assert!(relay.expire(now + ANSWER_WITHIN / 2).is_empty());
    let mut late: Vec<Value> = relay
        .expire(now + ANSWER_WITHIN)
        .iter()
        .map(|r| parsed(r))
        .collect();
    late.sort_by_key(|response| response["id"].as_i64());
    assert_eq!(late[0]["result"]["tools"], json!([{"name": "calendar.a"}]));
    assert_eq!(late[1]["error"]["code"], INTERNAL_ERROR);
    assert!(!relay.is_waiting());
    // An answer that comes later is dropped, once; another app's, or
    // a second, is no answer to anything.
    let call_id = parsed(&call.to_apps[0].message)["id"].clone();
    assert!(relay.response(3, answer(&call_id, json!({}))).is_err());
    assert_eq!(relay.response(5, answer(&call_id, json!({}))), Ok(None));
    assert!(relay.response(5, answer(&call_id, json!({}))).is_err());
}

#[test]
fn a_call_of_a_tool_that_asks_the_user_is_given_minutes() {
    let mut relay = Relay::new();
    let now = Instant::now();
    let list = ask(&mut relay, json!(1), "tools/list", json!({}), now);
    let tools = json!({"tools": [
        {"name": "create_event", "_meta": {ASKS_USER_KEY: true}},
        {"name": "list_events"},
    ]});
    for to in &list.to_apps {
        let id = parsed(&to.message)["id"].clone();
        let _ = relay.response(to.index, answer(&id, tools.clone()));
    }
    let call = |relay: &mut Relay, id: i64, name: &str| {
        let params = json!({"name": name});
        ask(relay, json!(id), "tools/call", params, now);
    };
    call(&mut relay, 3, "calendar.list_events");
    // A tool that only reads asks no one.
    assert!(!relay.asks_user_in(CALENDAR.index));
    call(&mut relay, 2, "calendar.create_event");
    // While the call waits, the calendar asks its user, and no other app.
    assert!(relay.asks_user_in(CALENDAR.index));
    assert!(!relay.asks_user_in(NOTES.index));
    let expired = |relay: &mut Relay, at| -> Vec<Value> {
        relay
            .expire(at)
            .iter()
            .map(|r| parsed(r)["id"].clone())
            .collect()
    };
    assert_eq!(expired(&mut relay, now + ANSWER_WITHIN), [json!(3)]);
    assert!(expired(&mut relay, now + ANSWER_USER_WITHIN / 2).is_empty());
    assert_eq!(expired(&mut relay, now + ANSWER_USER_WITHIN), [json!(2)]);
    assert!(!relay.asks_user_in(CALENDAR.index));
}

#[test]
fn an_app_asks_its_user_until_the_call_is_answered() {
    let mut relay = Relay::new();
    let now = Instant::now();
    let list = ask(&mut relay, json!(1), "tools/list", json!({}), now);
    let tools = json!({"tools": [{"name": "add_folder", "_meta": {ASKS_USER_KEY: true}}]});
    for to in &list.to_apps {
        let id = parsed(&to.message)["id"].clone();
        let _ = relay.response(to.index, answer(&id, tools.clone()));
    }
    let call = ask(
        &mut relay,
        json!(2),
        "tools/call",
        json!({"name": "notes.add_folder"}),
        now,
    );
    assert!(relay.asks_user_in(NOTES.index));
    let id = parsed(&call.to_apps[0].message)["id"].clone();
    let response = relay.response(NOTES.index, answer(&id, json!({"content": []})));
    assert!(response.unwrap().is_some());
    assert!(!relay.asks_user_in(NOTES.index));
}

#[test]
fn an_app_that_stops_is_answered_for_at_once() {
    let mut relay = Relay::new();
    let now = Instant::now();
    ask(&mut relay, json!(1), "tools/list", json!({}), now);
    ask(
        &mut relay,
        json!(2),
        "tools/call",
        json!({"name": "notes.find"}),
        now,
    );
    let responses: Vec<Value> = relay.stopped(5, now).iter().map(|r| parsed(r)).collect();
    // The call is answered; the list waits for the calendar still.
    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["id"], 2);
    assert!(relay.is_waiting());
    let responses = relay.stopped(3, now);
    assert_eq!(parsed(&responses[0])["result"]["tools"], json!([]));
    assert!(!relay.is_waiting());
}

#[test]
fn a_response_is_told_from_a_request_and_checked() {
    assert_eq!(
        response_of(br#"{"jsonrpc": "2.0", "id": 1, "method": "apps.list"}"#),
        None
    );
    assert_eq!(response_of(br#"{"jsonrpc": "2.0", "method": "x"}"#), None);
    assert_eq!(response_of(b"not JSON"), None);
    assert_eq!(
        response_of(br#"{"jsonrpc": "2.0", "id": 4, "result": {}}"#),
        Some(Ok(AppResponse {
            id: 4,
            answer: Answer::Result(json!({}))
        }))
    );
    for broken in [
        r#"{"id": 4, "result": {}}"#,
        r#"{"jsonrpc": "2.0", "id": "4", "result": {}}"#,
        r#"{"jsonrpc": "2.0", "id": 4}"#,
        r#"{"jsonrpc": "2.0", "id": 4, "result": {}, "error": {"code": 1, "message": ""}}"#,
        r#"{"jsonrpc": "2.0", "id": 4, "error": {"code": 1.5, "message": ""}}"#,
        r#"{"jsonrpc": "2.0", "id": 4, "error": {"code": 1}}"#,
    ] {
        assert!(
            matches!(response_of(broken.as_bytes()), Some(Err(_))),
            "{broken}"
        );
    }
}
