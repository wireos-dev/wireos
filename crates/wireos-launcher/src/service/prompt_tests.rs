//! The prompt field under an app with tools, and the agent behind it
//! (design decision 34).

use serde_json::{Value, json};

use super::testing::{Channel, Display, StandIns};
use super::tests::Harness;
use super::*;
use crate::registry::{Face, Kind, LAUNCHER_APP};
use crate::settings::{Declaration, MODEL, SYSTEM, Settings, system_declaration};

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

static REGISTRY: [RegisteredApp; 3] = [
    app("calendar", &[Permission::Tools]),
    app("notes", &[Permission::Tools]),
    app("terminal", &[Permission::Menu]),
];

const KEY: &str = "sk-or-v1-fake";

fn model() -> ModelConfig {
    let text = format!("api_key = \"{KEY}\"");
    ModelConfig::parse(&text).unwrap()
}

struct Prompting {
    harness: Harness,
    system_ui: Channel,
    /// What the system UI received and no test looked at yet.
    received: Vec<Value>,
}

impl Prompting {
    fn new(model: Option<ModelConfig>) -> Prompting {
        Prompting::with(model, Settings::in_memory(vec![system_declaration()]))
    }

    fn with(model: Option<ModelConfig>, settings: Settings) -> Prompting {
        let start = StandIns::default();
        let mut service = Service::of(start.clone(), &REGISTRY, &LAUNCHER_APP)
            .model(model)
            .settings(settings);
        let mut ui = SceneProxy::new();
        service.start(&mut ui);
        let mut display = Display::new();
        display.apply(&mut ui);
        let channel = start.channel();
        let system_ui = start.channel_of("system-ui");
        let mut harness = Harness {
            service,
            ui,
            display,
            start,
            channel,
        };
        harness.events();
        Prompting {
            harness,
            system_ui,
            received: Vec::new(),
        }
    }

    /// What the system UI was last told of the prompt field, if it was
    /// told anything since this was last asked.
    fn told(&mut self) -> Option<Value> {
        self.harness.tick();
        let mut received = std::mem::take(&mut self.received);
        received.extend(self.system_ui.received());
        let mut told = received
            .iter()
            .filter(|message| message["method"] == "systemUi.promptChanged");
        told.next_back()
            .map(|event| event["params"]["prompt"].clone())
    }

    /// Sends `text` as the system UI does, and returns its response.
    fn prompt(&mut self, text: &str) -> Value {
        self.system_ui.ask("systemUi.prompt", json!({"text": text}));
        self.harness.tick();
        let received = self.system_ui.received();
        let (responses, events): (Vec<Value>, Vec<Value>) = received
            .into_iter()
            .partition(|message| message.get("id").is_some());
        self.received.extend(events);
        responses.into_iter().next().expect("a response")
    }

    fn system_ui_shows(&self) -> bool {
        let screen = self.harness.service.screen.as_ref().unwrap();
        self.harness.service.system_ui_shown && screen.system_ui.has_system()
    }
}

/// The messages that have arrived on `channel`, after a tick.
fn arrived(harness: &mut Harness, channel: &mut Channel) -> Vec<Value> {
    harness.tick();
    channel.received()
}

#[test]
fn an_app_with_tools_has_the_field_under_it_and_is_shorter_by_it() {
    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("calendar");
    let told = prompting.told().expect("told");
    assert_eq!(told["app"]["name"], "calendar");
    assert_eq!(told["model"], "deepseek/deepseek-v4.1-flash");
    assert_eq!(told["height"], f64::from(PROMPT_HEIGHT));
    assert_eq!(told["state"], "idle");
    assert!(prompting.system_ui_shows());
    let viewport = format!("viewport 800 {}", 600.0 - BAR_HEIGHT - PROMPT_HEIGHT);
    assert_eq!(prompting.harness.app("calendar").log(), [viewport]);
    // The key is the service's and the agent's, never the system UI's.
    assert!(!told.to_string().contains(KEY));

    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("terminal");
    // A system UI that showed no field is told of none.
    assert_eq!(prompting.told(), None);
    assert!(!prompting.system_ui_shows());
    assert_eq!(
        prompting.harness.app("terminal").log(),
        ["viewport 800 552"]
    );
}

#[test]
fn without_a_key_the_field_is_shown_and_says_so_and_takes_no_prompt() {
    let mut prompting = Prompting::new(None);
    prompting.harness.open("calendar");
    let told = prompting.told().expect("told");
    assert_eq!(told["keyMissing"], true);
    assert_eq!(told["model"], "");
    assert!(prompting.system_ui_shows());
    let viewport = format!("viewport 800 {}", 600.0 - BAR_HEIGHT - PROMPT_HEIGHT);
    assert_eq!(prompting.harness.app("calendar").log(), [viewport]);
    let response = prompting.prompt("Lunch");
    assert_eq!(response["error"]["code"], -32000);
    assert!(prompting.harness.start.agents.lock().unwrap().is_empty());
}

/// Gives the user's own key as the Settings app does, or takes it back.
fn give_key(prompting: &mut Prompting, key: Option<&str>) {
    let key = key.map(|key| crate::agent::ApiKey::new(key).unwrap());
    prompting.harness.service.set_own_key(key);
}

#[test]
fn the_users_own_key_is_the_agents_and_a_new_one_starts_it_again() {
    let mine = "sk-or-v1-mine";
    // On a server with no key of its own, the user's turns the field on.
    let mut prompting = Prompting::new(None);
    prompting.harness.open("calendar");
    assert_eq!(prompting.told().unwrap()["keyMissing"], true);
    give_key(&mut prompting, Some(mine));
    let told = prompting.told().unwrap();
    assert_eq!(told["keyMissing"], false);
    assert_eq!(told["model"], "deepseek/deepseek-v4.1-flash");
    assert!(!told.to_string().contains(mine));
    prompting.prompt("Lunch");
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(first[0]["params"]["apiKey"], mine);

    // Another key stops the agent, fails its prompt, and the next
    // prompt starts one with the new key.
    give_key(&mut prompting, Some("sk-or-v1-other"));
    let told = prompting.told().unwrap();
    assert_eq!(told["exchanges"][0]["failed"], true);
    assert!(
        told["exchanges"][0]["reply"]
            .as_str()
            .unwrap()
            .contains("key changed")
    );
    assert!(arrived(&mut prompting.harness, &mut agent).is_empty());
    prompting.prompt("Again");
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(first[0]["params"]["apiKey"], "sk-or-v1-other");

    // Taken back, on a server with a key: the server's is used again.
    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("calendar");
    give_key(&mut prompting, Some(mine));
    give_key(&mut prompting, None);
    prompting.prompt("Lunch");
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(first[0]["params"]["apiKey"], KEY);
}

#[test]
fn a_demo_asks_the_cheapest_model_on_the_servers_key_whatever_is_stored() {
    let start = StandIns::default();
    let service = Service::of(start, &REGISTRY, &LAUNCHER_APP)
        .model(Some(model()))
        .demo(true);
    let mut prompting = Prompting::new(None);
    prompting.harness.service = service;
    let opus = json!("anthropic/claude-opus-5.6");
    let service = &mut prompting.harness.service;
    // As if chosen with the user's own key, which was then taken back.
    service.settings.set(SYSTEM, MODEL, &opus).unwrap();
    assert_eq!(
        service.model_to_ask().as_deref(),
        Some("deepseek/deepseek-v4.1-flash")
    );
    service.set_own_key(Some(crate::agent::ApiKey::new("sk-or-v1-mine").unwrap()));
    assert_eq!(service.model_to_ask().as_deref(), opus.as_str());
    // Taken back: the choice the demo does not offer is forgotten.
    service.set_own_key(None);
    assert_eq!(
        service.model_to_ask().as_deref(),
        Some("deepseek/deepseek-v4.1-flash")
    );
    assert!(!service.settings.is_set(SYSTEM, MODEL));
}

#[test]
fn a_prompt_reaches_the_agent_with_its_app_and_the_agent_only_that_apps_tools() {
    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("calendar");
    let mut calendar = prompting.harness.start.channel_of("calendar");
    assert_eq!(prompting.prompt("Lunch with Amy")["result"], json!({}));
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(first[0]["method"], "agent.start");
    assert_eq!(first[0]["params"]["apiKey"], KEY);
    // The model is named with each prompt, not once as the agent starts.
    assert!(first[0]["params"].get("model").is_none());
    assert_eq!(first[1]["method"], "agent.prompt");
    assert_eq!(first[1]["params"]["model"], "deepseek/deepseek-v4.1-flash");
    let prompt = first[1]["params"]["prompt"].as_u64().unwrap();
    assert_eq!(first[1]["id"], prompt);
    assert_eq!(
        first[1]["params"]["app"],
        json!({"id": "calendar", "name": "calendar"})
    );
    assert_eq!(first[1]["params"]["text"], "Lunch with Amy");
    assert_eq!(prompting.told().unwrap()["state"], "working");
    // A second prompt in the app waits for the first.
    assert_eq!(prompting.prompt("again")["error"]["code"], -32000);

    // The agent lists the tools of its prompt's app: the calendar's.
    let meta = json!({PROMPT_KEY: prompt, "io.modelcontextprotocol/clientCapabilities": {}});
    let list =
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {"_meta": meta}});
    agent.send(list.to_string().as_bytes());
    let asked = arrived(&mut prompting.harness, &mut calendar);
    assert_eq!(asked[0]["method"], "tools/list");
    assert!(asked[0]["params"]["_meta"].get(PROMPT_KEY).is_none());
    assert!(prompting.harness.start.of("notes").is_empty());
    let tools = json!({"tools": [{"name": "create_event"}]});
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": tools});
    calendar.send(answer.to_string().as_bytes());
    let listed = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(listed[0]["id"], 7);
    assert_eq!(
        listed[0]["result"]["tools"][0]["name"],
        "calendar.create_event"
    );

    // Another app's tool is no tool of this prompt's.
    let call = json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call",
        "params": {"name": "notes.delete", "_meta": meta}});
    agent.send(call.to_string().as_bytes());
    let refused = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(refused[0]["id"], 8);
    assert_eq!(refused[0]["error"]["code"], -32602);
    // And a request that names no prompt that runs is refused.
    let stray = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/list", "params": {}});
    agent.send(stray.to_string().as_bytes());
    assert_eq!(
        arrived(&mut prompting.harness, &mut agent)[0]["error"]["code"],
        -32602
    );

    // What the agent says of its work is shown, and then its answer.
    let progress = json!({"jsonrpc": "2.0", "method": "agent.progress",
        "params": {"prompt": prompt, "text": "Creating", "doing": "Create an event"}});
    agent.send(progress.to_string().as_bytes());
    let told = prompting.told().unwrap();
    assert_eq!(told["exchanges"][0]["prompt"], "Lunch with Amy");
    assert_eq!(told["exchanges"][0]["reply"], "Creating");
    assert_eq!(told["exchanges"][0]["doing"], "Create an event");
    let result = json!({"text": "Which day?", "asks": true, "done": [],
        "model": "Claude Sonnet 5.6", "tokens": 1240, "cost": 0.004, "requests": 1});
    let done = json!({"jsonrpc": "2.0", "id": prompt, "result": result});
    agent.send(done.to_string().as_bytes());
    let told = prompting.told().unwrap();
    assert_eq!(told["state"], "asking");
    assert_eq!(told["exchanges"][0]["reply"], "Which day?");
    assert_eq!(told["usage"]["tokens"], 1240);
    assert_eq!(told["total"]["cost"], 0.004);

    // The reply goes on in the same agent.
    assert_eq!(prompting.prompt("Friday")["result"], json!({}));
    let next = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(next[0]["params"]["text"], "Friday");
    assert_eq!(prompting.harness.start.agents.lock().unwrap().len(), 0);
}

#[test]
fn the_system_ui_is_told_while_the_app_asks_its_user() {
    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("notes");
    let mut notes = prompting.harness.start.channel_of("notes");
    prompting.prompt("Add a folder");
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    let prompt = first[1]["params"]["prompt"].as_u64().unwrap();
    assert!(prompting.told().unwrap().get("appAsks").is_none());
    let meta = json!({PROMPT_KEY: prompt, "io.modelcontextprotocol/clientCapabilities": {}});
    let list =
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {"_meta": meta}});
    agent.send(list.to_string().as_bytes());
    let asked = arrived(&mut prompting.harness, &mut notes);
    let tools = json!({"tools": [{"name": "add_folder", "_meta": {tools::ASKS_USER_KEY: true}}]});
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": tools});
    notes.send(answer.to_string().as_bytes());
    arrived(&mut prompting.harness, &mut agent);

    // While the call waits for the user's answer in Notes, the system UI
    // knows, and collapses the conversation off the app's question.
    let call = json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call",
        "params": {"name": "notes.add_folder", "_meta": meta}});
    agent.send(call.to_string().as_bytes());
    let asked = arrived(&mut prompting.harness, &mut notes);
    assert_eq!(asked[0]["method"], "tools/call");
    assert_eq!(prompting.told().unwrap()["appAsks"], true);
    // Answered, it is told so.
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": {"content": []}});
    notes.send(answer.to_string().as_bytes());
    arrived(&mut prompting.harness, &mut agent);
    assert!(prompting.told().unwrap().get("appAsks").is_none());
}

#[test]
fn a_prompt_is_given_the_instructions_of_its_app_alone() {
    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("calendar");
    let mut calendar = prompting.harness.start.channel_of("calendar");
    prompting.prompt("Lunch");
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    let prompt = first[1]["params"]["prompt"].as_u64().unwrap();
    let meta = json!({PROMPT_KEY: prompt, "io.modelcontextprotocol/clientCapabilities": {}});
    let discover =
        json!({"jsonrpc": "2.0", "id": 7, "method": "server/discover", "params": {"_meta": meta}});
    agent.send(discover.to_string().as_bytes());
    let asked = arrived(&mut prompting.harness, &mut calendar);
    assert_eq!(asked[0]["method"], "server/discover");
    assert!(asked[0]["params"]["_meta"].get(PROMPT_KEY).is_none());
    // No other app is asked, or started to be.
    assert!(prompting.harness.start.of("notes").is_empty());
    let result = json!({"instructions": "Look the day up first."});
    let answer = json!({"jsonrpc": "2.0", "id": asked[0]["id"], "result": result});
    calendar.send(answer.to_string().as_bytes());
    let discovered = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(discovered[0]["id"], 7);
    assert_eq!(
        discovered[0]["result"]["instructions"],
        "Look the day up first."
    );
}

#[test]
fn an_agent_that_stops_fails_its_prompts_and_is_started_again() {
    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("calendar");
    prompting.prompt("Lunch");
    drop(prompting.harness.start.agent());
    let told = prompting.told().unwrap();
    assert_eq!(told["state"], "idle");
    assert_eq!(told["exchanges"][0]["failed"], true);
    assert_eq!(told["exchanges"][0]["reply"], "The agent stopped.");
    assert_eq!(prompting.prompt("Again")["result"], json!({}));
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(first[0]["method"], "agent.start");
}

#[test]
fn an_agent_that_cannot_be_started_fails_the_prompt_with_why() {
    let mut prompting = Prompting::new(Some(model()));
    prompting.harness.open("calendar");
    let _ = prompting.told();
    prompting
        .harness
        .start
        .failing
        .store(true, std::sync::atomic::Ordering::Relaxed);
    prompting.prompt("Lunch");
    let told = prompting.told().unwrap();
    assert_eq!(told["exchanges"][0]["failed"], true);
    let why = told["exchanges"][0]["reply"].as_str().unwrap();
    assert!(why.starts_with("The agent cannot be started"), "{why}");
}

/// The system's declaration with a second model to choose, as it will
/// have once an experiment finds one good enough.
fn two_models() -> Settings {
    let system = json!({"app": "system", "settings": [{
        "key": "model", "title": "Model", "type": "string",
        "enum": ["openai/gpt-6-luna", "anthropic/claude-sonnet-5.6"],
        "enumTitles": ["GPT-6 Luna", "Claude Sonnet 5.6"],
        "default": "openai/gpt-6-luna",
    }]});
    let declaration = Declaration::parse(&system.to_string(), SYSTEM).unwrap();
    Settings::in_memory(vec![declaration])
}

#[test]
fn the_next_prompt_asks_the_model_the_setting_names_now_in_the_same_agent() {
    let mut prompting = Prompting::with(Some(model()), two_models());
    prompting.harness.open("calendar");
    assert_eq!(prompting.told().unwrap()["model"], "openai/gpt-6-luna");
    prompting.prompt("Lunch");
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(first[1]["params"]["model"], "openai/gpt-6-luna");
    let prompt = &first[1]["id"];
    let result = json!({"text": "Done.", "asks": false, "done": [],
        "model": "GPT-6 Luna", "tokens": 10, "cost": 0.0, "requests": 1});
    let done = json!({"jsonrpc": "2.0", "id": prompt, "result": result});
    agent.send(done.to_string().as_bytes());
    let _ = prompting.told();

    // The user chooses another model in the Settings app.
    let sonnet = json!("anthropic/claude-sonnet-5.6");
    let service = &mut prompting.harness.service;
    service.settings.set(SYSTEM, MODEL, &sonnet).unwrap();
    // The field names it at once, and the next prompt asks it, of the
    // agent that runs: it is not started again.
    assert_eq!(prompting.told().unwrap()["model"], sonnet);
    prompting.prompt("Friday");
    let next = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(next[0]["method"], "agent.prompt");
    assert_eq!(next[0]["params"]["model"], sonnet);
    assert!(prompting.harness.start.agents.lock().unwrap().is_empty());
}

#[test]
fn a_variable_of_experiments_names_the_model_in_place_of_the_setting() {
    let experiment = "deepseek/deepseek-v4.1-flash-1214";
    let config = ModelConfig {
        model: Some(experiment.to_owned()),
        ..model()
    };
    let mut prompting = Prompting::with(Some(config), two_models());
    prompting.harness.open("calendar");
    assert_eq!(prompting.told().unwrap()["model"], experiment);
    prompting.prompt("Lunch");
    let mut agent = prompting.harness.start.agent();
    let first = arrived(&mut prompting.harness, &mut agent);
    assert_eq!(first[1]["params"]["model"], experiment);
    // Without it, the setting names the model.
    let prompting = Prompting::with(Some(model()), two_models());
    let service = &prompting.harness.service;
    assert_eq!(service.model_to_ask().as_deref(), Some("openai/gpt-6-luna"));
}

/// Answers the prompt the agent got last with `result`.
fn answer(prompting: &mut Prompting, agent: &mut Channel, result: Value) {
    let asked = arrived(&mut prompting.harness, agent);
    let prompt = asked.last().unwrap()["id"].clone();
    let done = json!({"jsonrpc": "2.0", "id": prompt, "result": result});
    agent.send(done.to_string().as_bytes());
}

#[test]
fn an_app_not_written_is_followed_by_a_hint_at_another_model() {
    let start = StandIns::default();
    start
        .generating
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let mut service = Service::of(start.clone(), &REGISTRY, &LAUNCHER_APP).model(Some(model()));
    let mut ui = SceneProxy::new();
    service.start(&mut ui);
    let mut display = Display::new();
    display.apply(&mut ui);
    let channel = start.channel();
    let system_ui = start.channel_of("system-ui");
    let mut harness = Harness {
        service,
        ui,
        display,
        start,
        channel,
    };
    harness.events();
    let mut prompting = Prompting {
        harness,
        system_ui,
        received: Vec::new(),
    };
    let told = prompting.told().expect("the home screen's field");
    assert_eq!(told["place"], "home");
    assert_eq!(told["keyMissing"], false);
    prompting.prompt("a tip calculator");
    let mut agent = prompting.harness.start.agent();
    let stopped = json!({"text": "Stopped after 40 rounds with the model.", "asks": false,
        "done": [], "model": "GPT-6 Luna", "tokens": 10, "cost": 0.0, "requests": 40});
    answer(&mut prompting, &mut agent, stopped);
    let told = prompting.told().unwrap();
    let hint = told["exchanges"][0]["hint"].as_str().unwrap();
    assert!(hint.contains("Settings \u{203a} System"), "{hint}");
    // Only a hint: the prompt is not sent again, to this or another model.
    assert!(arrived(&mut prompting.harness, &mut agent).is_empty());

    // A question of the model is no failure.
    prompting.prompt("a calculator");
    let asks = json!({"text": "Which currency?", "asks": true, "done": [],
        "model": "GPT-6 Luna", "tokens": 10, "cost": 0.0, "requests": 1});
    answer(&mut prompting, &mut agent, asks);
    let told = prompting.told().unwrap();
    assert!(told["exchanges"][1].get("hint").is_none());
}
