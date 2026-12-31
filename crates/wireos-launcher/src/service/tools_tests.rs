//! The service as one MCP server for an agent, in front of the apps that
//! are MCP servers (design decision 30).

use serde_json::{Value, json};

use super::testing::StandIns;
use super::tests::Harness;
use super::*;
use crate::registry::{Face, Kind, LAUNCHER_APP};

const fn app(program: &'static str, permissions: &'static [Permission]) -> RegisteredApp {
    RegisteredApp {
        name: program,
        face: Face::Glyph("T"),
        color: 0x204060,
        program,
        kind: Kind::Program,
        repository: "",
        folder: None,
        permissions,
        keeps_running: true,
        hosts: &[],
    }
}

/// Two apps that are MCP servers, and one that is not.
static REGISTRY: [RegisteredApp; 3] = [
    app("calendar", &[Permission::Menu, Permission::Tools]),
    app("notes", &[Permission::Tools]),
    app("terminal", &[Permission::Menu]),
];

fn harness() -> Harness {
    let mut harness = Harness::of(StandIns::default(), &REGISTRY, &LAUNCHER_APP);
    harness.events();
    harness
}

fn meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": tools::PROTOCOL_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

/// Sends the agent's request, and returns the responses it has.
fn ask(harness: &mut Harness, id: u32, method: &str, params: Value) -> Vec<Value> {
    let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    harness
        .service
        .mcp(&mut harness.ui, request.to_string().as_bytes());
    responses(harness)
}

/// The responses the agent has, after the service looked at its apps.
fn responses(harness: &mut Harness) -> Vec<Value> {
    harness.tick();
    let responses = harness.service.mcp_responses();
    responses
        .iter()
        .map(|response| serde_json::from_slice(response).unwrap())
        .collect()
}

fn tool(name: &str) -> Value {
    json!({"name": name, "description": name, "inputSchema": {"type": "object"}})
}

#[test]
fn listing_starts_the_apps_hidden_and_merges_their_tools() {
    let mut harness = harness();
    assert!(ask(&mut harness, 1, "tools/list", json!({"_meta": meta()})).is_empty());
    // Both were started, kept, and shown nowhere.
    assert_eq!(harness.start.of("calendar").len(), 1);
    assert_eq!(harness.start.of("notes").len(), 1);
    assert!(harness.start.of("terminal").is_empty());
    assert!(harness.service.kept_running("calendar"));
    assert!(
        harness
            .display
            .fills(super::tests::shown(&REGISTRY[0]))
            .is_empty()
    );

    let mut calendar = harness.start.channel_of("calendar");
    let mut notes = harness.start.channel_of("notes");
    let asked = calendar.received();
    assert_eq!(asked[0]["method"], "tools/list");
    assert_eq!(asked[0]["params"]["_meta"], meta());
    let tools = json!({"tools": [tool("create_event")]});
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": tools});
    calendar.send(answer.to_string().as_bytes());
    assert!(responses(&mut harness).is_empty(), "notes has not answered");

    let asked = notes.received();
    let tools = json!({"tools": [tool("find")]});
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": tools});
    notes.send(answer.to_string().as_bytes());
    let responses = responses(&mut harness);
    let names: Vec<&Value> = responses[0]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| &tool["name"])
        .collect();
    assert_eq!(names, ["calendar.create_event", "notes.find"]);
    assert_eq!(responses[0]["id"], 1);
}

#[test]
fn a_call_reaches_the_open_app_and_the_same_process_later() {
    let mut harness = harness();
    harness.open("calendar");
    let mut calendar = harness.start.channel_of("calendar");
    let params =
        json!({"name": "calendar.create_event", "arguments": {"title": "Lunch"}, "_meta": meta()});
    ask(&mut harness, 7, "tools/call", params.clone());
    let asked = calendar.received();
    assert_eq!(asked[0]["params"]["name"], "create_event");
    let result = json!({"content": [{"type": "text", "text": "{}"}], "isError": false});
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": result});
    calendar.send(answer.to_string().as_bytes());
    assert_eq!(
        responses(&mut harness),
        [json!({"jsonrpc": "2.0", "id": 7, "result": result})]
    );
    // Closed, it is kept, and still answers.
    harness.tap((40.0, 20.0));
    harness.display.now += 1000.0;
    harness.end_closing();
    ask(&mut harness, 8, "tools/call", params);
    let asked = calendar.received();
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": result});
    calendar.send(answer.to_string().as_bytes());
    assert_eq!(responses(&mut harness)[0]["id"], 8);
    assert_eq!(harness.start.of("calendar").len(), 1, "started once");
}

#[test]
fn an_app_started_for_a_tool_opens_as_the_same_process_with_its_menu() {
    let mut harness = harness();
    let params = json!({"name": "calendar.list_events", "_meta": meta()});
    ask(&mut harness, 1, "tools/call", params);
    let mut calendar = harness.start.channel_of("calendar");
    // Hidden, it sets its system menu, which it has when opened.
    calendar.ask(
        "menu.set",
        json!({"items": [{"id": "today", "label": "Today"}]}),
    );
    harness.tick();
    let received = calendar.received();
    assert!(
        received
            .iter()
            .any(|message| message["result"] == json!({}))
    );
    harness.open("calendar");
    assert_eq!(harness.start.of("calendar").len(), 1);
    assert!(harness.service.open.as_ref().unwrap().menu.is_some());
}

#[test]
fn a_response_to_nothing_stops_the_app_and_the_agent_is_answered_for_it() {
    let mut harness = harness();
    let params = json!({"name": "notes.find", "_meta": meta()});
    ask(&mut harness, 3, "tools/call", params);
    let mut notes = harness.start.channel_of("notes");
    let answer = json!({"jsonrpc": "2.0", "id": 999, "result": {}});
    notes.send(answer.to_string().as_bytes());
    harness.tick();
    assert!(notes.is_stopped());
    // The stand-in ends with its socket, and the call is answered.
    harness.app("notes").end();
    let responses = responses(&mut harness);
    assert_eq!(responses[0]["id"], 3);
    assert_eq!(responses[0]["error"]["code"], tools::INTERNAL_ERROR);
}

#[test]
fn an_app_that_is_not_an_mcp_server_is_stopped_by_a_response() {
    let mut harness = harness();
    harness.open("terminal");
    let mut terminal = harness.start.channel_of("terminal");
    terminal.send(br#"{"jsonrpc": "2.0", "id": 1, "result": {}}"#);
    harness.tick();
    assert!(terminal.is_stopped());
    // And a tool of it is no tool.
    let params = json!({"name": "terminal.run", "_meta": meta()});
    let responses = ask(&mut harness, 1, "tools/call", params);
    assert_eq!(responses[0]["error"]["code"], -32602);
}

#[test]
fn an_app_cannot_call_the_area_tools() {
    let mut harness = harness();
    harness.open("calendar");
    let mut calendar = harness.start.channel_of("calendar");
    calendar.ask("tools.list", json!({}));
    harness.tick();
    assert_eq!(calendar.received()[0]["error"]["code"], -32601);
}

#[test]
fn discover_asks_the_apps_for_their_instructions() {
    let mut harness = harness();
    assert!(ask(&mut harness, 1, "server/discover", json!({"_meta": meta()})).is_empty());
    for (program, text) in [("calendar", "Look the day up."), ("notes", "")] {
        let mut app = harness.start.channel_of(program);
        let asked = app.received();
        assert_eq!(asked[0]["method"], "server/discover");
        let result = json!({"instructions": text});
        let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": result});
        app.send(answer.to_string().as_bytes());
    }
    let responses = responses(&mut harness);
    let instructions = responses[0]["result"]["instructions"].as_str().unwrap();
    assert!(instructions.ends_with("\n\nThe tools of calendar: Look the day up."));
    assert!(!instructions.contains("notes"), "{instructions}");
}
