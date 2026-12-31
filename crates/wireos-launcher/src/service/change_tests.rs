//! The field under an AI-generated app, which changes it (design
//! decision 38): a prompt there goes to the agent as a change of that
//! app, its calls are the generator's, and the new version takes the
//! old one's place, open, or the old one runs on.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::testing::{Channel, Display, StandIns};
use super::tests::Harness;
use super::*;
use crate::registry::{Face, Kind, LAUNCHER_APP};

static REGISTRY: [RegisteredApp; 1] = [RegisteredApp {
    name: "calendar",
    face: Face::Glyph("C"),
    color: 0x204060,
    program: "calendar",
    kind: Kind::Program,
    repository: "",
    folder: None,
    permissions: &[Permission::Tools],
    keeps_running: true,
    hosts: &[],
}];

struct Changing {
    harness: Harness,
    system_ui: Channel,
    agent: Option<Channel>,
    /// What the system UI received that was not looked at yet.
    received: Vec<Value>,
    calls: i64,
}

impl Changing {
    fn new() -> Changing {
        let start = StandIns::default();
        start.generating.store(true, Ordering::Relaxed);
        let model = crate::agent::ModelConfig::parse("api_key = \"sk-or-v1-fake\"").unwrap();
        let mut service = Service::of(start.clone(), &REGISTRY, &LAUNCHER_APP).model(Some(model));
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
        Changing {
            harness,
            system_ui,
            agent: None,
            received: Vec::new(),
            calls: 0,
        }
    }

    /// Sends `text` as the system UI does, and returns the prompt the
    /// agent got.
    fn prompt(&mut self, text: &str) -> Value {
        self.system_ui.ask("systemUi.prompt", json!({"text": text}));
        self.harness.tick();
        self.received.extend(self.system_ui.received());
        if self.agent.is_none() {
            self.agent = Some(self.harness.start.agent());
        }
        let asked = self.agent_received();
        let prompt = asked.into_iter().rfind(|m| m["method"] == "agent.prompt");
        prompt.expect("a prompt")
    }

    fn agent_received(&mut self) -> Vec<Value> {
        self.harness.tick();
        self.agent.as_mut().unwrap().received()
    }

    /// Calls the generator's `tool` with `args` for prompt `prompt`, as
    /// the agent does, and returns its result once it comes.
    fn call(&mut self, prompt: &Value, tool: &str, args: Value) -> Value {
        self.calls += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.calls, "method": "tools/call",
            "params": {"name": format!("generator.{tool}"), "arguments": args,
                "_meta": {PROMPT_KEY: prompt["id"]}}});
        self.agent
            .as_mut()
            .unwrap()
            .send(request.to_string().as_bytes());
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let id = self.calls;
            if let Some(response) = self.agent_received().into_iter().find(|m| m["id"] == id) {
                return response["result"].clone();
            }
            assert!(Instant::now() < deadline, "{tool} was not answered");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Writes `content` as the entry for `prompt`, builds and tries it,
    /// and finishes it as `name`.
    fn make(&mut self, prompt: &Value, content: &str, name: &str, hosts: Value) -> Value {
        let file = json!({"path": "src/main.ts", "content": content});
        self.call(prompt, "write_file", file);
        let tried = self.call(prompt, "build_and_try", json!({}));
        assert_eq!(tried["isError"], false, "{tried}");
        let spec = json!({"name": name, "icon": "T", "color": "#203040", "hosts": hosts});
        self.call(prompt, "finish", spec)
    }

    /// Answers `prompt` with `text`, as the agent does.
    fn answer(&mut self, prompt: &Value, text: &str) {
        let done = json!({"jsonrpc": "2.0", "id": prompt["id"], "result": {
            "text": text, "asks": false, "done": [], "model": "GPT-6 Luna",
            "tokens": 10, "cost": 0.001, "requests": 1}});
        self.agent
            .as_mut()
            .unwrap()
            .send(done.to_string().as_bytes());
        self.harness.tick();
    }

    /// What the system UI was last told of the prompt field.
    fn told(&mut self) -> Value {
        self.harness.tick();
        let mut received = std::mem::take(&mut self.received);
        received.extend(self.system_ui.received());
        let told = received
            .iter()
            .rfind(|message| message["method"] == "systemUi.promptChanged");
        told.expect("told")["params"]["prompt"].clone()
    }

    fn bundle_of(&self, index: usize) -> String {
        match self.harness.service.registry[index].kind {
            Kind::Generated { bundle } => std::fs::read_to_string(bundle).unwrap(),
            _ => panic!("not generated"),
        }
    }
}

#[test]
fn the_field_under_an_ai_generated_app_changes_it_in_place_and_a_change_can_be_undone() {
    let mut changing = Changing::new();
    let home = changing.prompt("a counter");
    assert_eq!(home["params"]["kind"], "generate");
    changing.make(&home, "v1", "Counter", json!(["a.example.com"]));
    changing.answer(&home, "Counter is on the home screen.");
    assert_eq!(changing.harness.service.registry[1].name, "Counter");

    // Opened, it has the field that changes it, which nothing can undo
    // yet; the app is shorter by the field.
    changing.harness.open("generated-1");
    let told = changing.told();
    assert_eq!(told["place"], "change");
    assert_eq!(told["canUndo"], false);
    assert_eq!(told["app"]["name"], "Counter");
    assert_eq!(
        changing.harness.app("generated-1").log()[0],
        "viewport 800 488"
    );

    // A change is a prompt of the kind change, of this app, which
    // starts from its files.
    let change = changing.prompt("make the background yellow");
    let params = &change["params"];
    assert_eq!(params["kind"], "change");
    assert_eq!(params["app"], json!({"id": "generator", "name": "Counter"}));
    assert_eq!(
        params["change"],
        json!({"program": "generated-1", "icon": "T", "color": "#203040",
            "hosts": ["a.example.com"]})
    );
    let listed = changing.call(&change, "list_files", json!({}));
    assert_eq!(listed["content"][0]["text"], "src/main.ts 2 bytes");
    // No new app from here.
    let refused = changing.call(&change, "start_new_app", json!({}));
    assert_eq!(refused["isError"], true);
    let started = changing.harness.start.of("generated-1").len();
    let finished = changing.make(&change, "v2", "Counter", json!(["a.example.com"]));
    let said = finished["content"][0]["text"].as_str().unwrap();
    assert!(said.contains("new version of Counter runs"), "{said}");
    changing.answer(&change, "The background is yellow.");

    // The new version is in the old one's place, open, started anew.
    let service = &changing.harness.service;
    assert_eq!(service.registry.len(), 2);
    assert_eq!(service.registry[1].program, "generated-1");
    let open = service.open.as_ref().unwrap();
    assert!(open.index == 1 && open.closes_at.is_none());
    assert_eq!(changing.harness.start.of("generated-1").len(), started + 1);
    assert_eq!(changing.bundle_of(1), "v2");
    let told = changing.told();
    assert_eq!(told["canUndo"], true);
    assert_eq!(told["exchanges"][0]["prompt"], "make the background yellow");

    // Undone: the version before is back, open, and the conversation
    // says so.
    changing.system_ui.ask("systemUi.undo", json!({}));
    changing.harness.tick();
    assert_eq!(changing.bundle_of(1), "v1");
    assert_eq!(changing.harness.start.of("generated-1").len(), started + 2);
    let told = changing.told();
    assert_eq!(told["canUndo"], false);
    let last = told["exchanges"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["prompt"], "Undo the last change");
    assert_eq!(last["reply"], "Counter is back as it was before.");
}

#[test]
fn a_change_that_is_not_finished_leaves_the_old_version_running_and_says_so() {
    let mut changing = Changing::new();
    let home = changing.prompt("a counter");
    changing.make(&home, "v1", "Counter", json!([]));
    changing.answer(&home, "Done.");
    changing.harness.open("generated-1");
    let started = changing.harness.start.of("generated-1").len();
    let change = changing.prompt("make it a clock");
    let file = json!({"path": "src/main.ts", "content": "broken"});
    changing.call(&change, "write_file", file);
    changing.answer(&change, "Stopped after 40 rounds with the model.");
    assert_eq!(changing.bundle_of(1), "v1");
    assert_eq!(changing.harness.start.of("generated-1").len(), started);
    let told = changing.told();
    let hint = told["exchanges"][0]["hint"].as_str().unwrap();
    assert!(hint.starts_with("Counter is unchanged."), "{hint}");
    assert!(hint.contains("Settings \u{203a} System"), "{hint}");
    assert_eq!(told["canUndo"], false);
    // The next change starts from what runs, not from what was left.
    let again = changing.prompt("make it blue");
    let read = changing.call(&again, "read_file", json!({"path": "src/main.ts"}));
    assert_eq!(read["content"][0]["text"], "v1");
}

#[test]
fn an_app_is_not_changed_while_another_is_being_written() {
    let mut changing = Changing::new();
    let home = changing.prompt("a counter");
    changing.make(&home, "v1", "Counter", json!([]));
    changing.answer(&home, "Done.");
    // The home screen's field writes another app, and the user opens
    // the first meanwhile: one build and trial runs at a time.
    let writing = changing.prompt("a timer");
    changing.harness.open("generated-1");
    changing.told();
    let id = changing
        .system_ui
        .ask("systemUi.prompt", json!({"text": "make it yellow"}));
    changing.harness.tick();
    let received = changing.system_ui.received();
    let response = received.iter().find(|m| m["id"] == id).unwrap();
    let message = response["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("another app is being written"),
        "{message}"
    );
    changing.answer(&writing, "Stopped.");
    changing.prompt("make it yellow");
}
