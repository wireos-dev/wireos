//! The prompt field under the open app, and the agent behind it
//! (design decision 34).
//!
//! The system UI draws the field in a strip at the bottom of its slot,
//! which the open app's slot leaves free, and says what the user typed
//! with `systemUi.prompt`; the service sends it to the agent with the
//! app it is for, which is the open app and no other. The agent's MCP
//! requests name their prompt, and are answered with that prompt's
//! app's tools alone. What the agent says of its work is shown in the
//! field's conversation.

use serde_json::{Value, json};
use viewwire_sdk::SceneProxy;

use super::generate::{GENERATOR_APP_NAME, GENERATOR_COLOR};
use super::{GENERATOR, HOME_PROMPT_HEIGHT, PROMPT_HEIGHT, PROMPT_KEY, Service};
use crate::agent::ApiKey;
use crate::generator::Field;
use crate::generator::tools::PREFIX as GENERATOR_ID;
use crate::settings::{MODEL, SYSTEM, system_declaration};
use crate::system_channel::{INVALID_PARAMS, system_ui};

/// How many of the agent's messages are taken in one pass: picked, as
/// [`super::MAX_REQUESTS_PER_PASS`] was, so that a chatty agent does not
/// keep the service from the apps.
const MAX_AGENT_MESSAGES_PER_PASS: usize = 64;

impl Service {
    /// The model to ask, for a prompt under an app and for one that
    /// writes an app alike: the system's setting, read as each prompt is
    /// sent, unless the variable of experiments names another (design
    /// decision 36); none without a key.
    pub(super) fn model_to_ask(&self) -> Option<String> {
        let config = self.agent_config()?;
        Some(config.model.unwrap_or_else(|| self.chosen_model()))
    }

    /// The model the user chose in the Settings app, or the
    /// declaration's default where the settings have no system's, or
    /// where a public demo does not offer the one chosen.
    fn chosen_model(&self) -> String {
        let declared = || {
            system_declaration()
                .setting(MODEL)
                .map(|s| s.default.clone())
        };
        let chosen = self.settings.value(SYSTEM, MODEL);
        let chosen = chosen.filter(|value| {
            value
                .as_str()
                .is_some_and(|model| self.key_state().allows(model))
        });
        let value = chosen.or_else(declared);
        value
            .as_ref()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }

    /// Takes the user's own OpenRouter API key, which the Settings app
    /// gave, or takes it back with `None`. The agent holds the key it
    /// was started with, so it is stopped, and the next prompt starts
    /// one with the key there is now; the prompts it worked on fail,
    /// and the conversations it kept are gone. The key is never logged.
    pub(super) fn set_own_key(&mut self, key: Option<ApiKey>) {
        if key.is_none() && self.own_key.is_none() {
            return;
        }
        if key.is_some() {
            eprintln!("the user's own OpenRouter API key is used for this connection");
        } else if self.model.is_some() {
            eprintln!("the user took back their own OpenRouter API key: the server's is used");
        } else {
            eprintln!("the user took back their own OpenRouter API key: there is none");
        }
        self.own_key = key;
        if let Some(mut agent) = self.agent.take() {
            agent.close("the OpenRouter API key changed");
        }
        self.prompts
            .fail_all("The OpenRouter API key changed: send the prompt again.");
        // A model that a demo does not offer on the server's key is the
        // choice no more.
        let chosen = self.settings.value(SYSTEM, MODEL);
        let model = chosen.as_ref().and_then(Value::as_str).unwrap_or_default();
        if !self.key_state().allows(model) {
            match self.settings.reset(SYSTEM, MODEL) {
                Ok(change) => self.settings_changed(&change.into_iter().collect::<Vec<_>>()),
                Err(error) => eprintln!("settings: {error}"),
            }
        }
    }

    /// Sends `text`, which the user typed under the open app, to the
    /// agent, which is started first if it does not run.
    pub(super) fn send_prompt(&mut self, ui: &mut SceneProxy, text: &str) {
        let Some(index) = self.prompt_app() else {
            return;
        };
        let (Some(config), Some(model)) = (self.agent_config(), self.model_to_ask()) else {
            return;
        };
        let field = self.field_of(index);
        if field.is_some() && self.generator().is_none() {
            return;
        }
        // A change starts from the files of the version that runs.
        if let Some(Field::Change(index)) = field
            && !self
                .generator
                .as_mut()
                .is_some_and(|g| g.begin_change(index))
        {
            return;
        }
        let Ok(prompt) = self.prompts.begin(index, text) else {
            return;
        };
        if field.is_some() {
            self.generated = false;
        }
        if self.agent.as_mut().is_none_or(|agent| agent.is_closed()) {
            self.agent = None;
            match self.start.start_agent(&config) {
                Ok(agent) => self.agent = Some(agent),
                Err(error) => {
                    eprintln!("cannot start the agent: {error}");
                    let why = format!("The agent cannot be started: {error}");
                    self.prompts.finish(prompt, Err(why));
                    return;
                }
            }
        }
        let mut params = if index == GENERATOR {
            json!({
                "prompt": prompt,
                "kind": "generate",
                "app": {"id": GENERATOR_ID, "name": GENERATOR_APP_NAME},
                "text": text,
                "model": model,
            })
        } else if let Some(Field::Change(index)) = field {
            let entry = &self.registry[index];
            let hosts = (self.generator.as_ref())
                .and_then(|g| g.running_version(index))
                .map(|version| version.spec.hosts.clone());
            let icon = match entry.face {
                crate::registry::Face::Glyph(glyph) => glyph,
                _ => "",
            };
            json!({
                "prompt": prompt,
                "kind": "change",
                "app": {"id": GENERATOR_ID, "name": entry.name},
                "change": {
                    "program": entry.program,
                    "icon": icon,
                    "color": format!("#{:06x}", entry.color),
                    "hosts": hosts.unwrap_or_default(),
                },
                "text": text,
                "model": model,
            })
        } else {
            let entry = &self.registry[index];
            json!({
                "prompt": prompt,
                "app": {"id": entry.program, "name": entry.name},
                "text": text,
                "model": model,
            })
        };
        if let Some(zone) = ui.capabilities().and_then(|c| c.time_zone.clone()) {
            params["timeZone"] = json!(zone);
        }
        let request =
            json!({"jsonrpc": "2.0", "id": prompt, "method": "agent.prompt", "params": params});
        if let Some(agent) = &mut self.agent {
            agent.send(request.to_string().as_bytes());
        }
    }

    /// Takes what the agent sent, and sends it the responses to its MCP
    /// requests. An agent that ended fails the prompts it worked on, and
    /// is started again with the next.
    pub(super) fn pump_agent(&mut self, ui: &mut SceneProxy) {
        if self.agent.is_none() {
            return;
        }
        for _ in 0..MAX_AGENT_MESSAGES_PER_PASS {
            let Some(message) = self.agent.as_mut().and_then(|agent| agent.receive()) else {
                break;
            };
            self.take_from_agent(ui, &message);
        }
        let responses = self.mcp_responses();
        let Some(agent) = &mut self.agent else {
            return;
        };
        for response in responses {
            agent.send(&response);
        }
        if agent.is_closed() {
            self.agent = None;
            self.prompts.fail_all("The agent stopped.");
        }
    }

    /// Takes one message of the agent: an MCP request, the progress of
    /// a prompt, or the answer to one.
    fn take_from_agent(&mut self, ui: &mut SceneProxy, message: &[u8]) {
        let Ok(Value::Object(mut message)) = serde_json::from_slice::<Value>(message) else {
            self.stop_agent("it sent what is not JSON-RPC");
            return;
        };
        let has_id = message.contains_key("id");
        match message.get("method").and_then(Value::as_str) {
            Some("agent.progress") if !has_id => {
                if let Some(params) = message.get("params") {
                    self.prompts.progress(params);
                }
            }
            Some(_) if has_id => {
                // MCP, for the app of the prompt that `_meta` names.
                let prompt = message
                    .get("params")
                    .and_then(|params| params.get("_meta"))
                    .and_then(|meta| meta.get(PROMPT_KEY))
                    .and_then(Value::as_u64);
                let Some(index) = prompt.and_then(|prompt| self.prompts.app_of(prompt)) else {
                    let refusal = json!({
                        "jsonrpc": "2.0",
                        "id": message.get("id"),
                        "error": {"code": INVALID_PARAMS, "message": "no prompt runs that the request names"},
                    });
                    self.mcp_responses.push(refusal.to_string().into_bytes());
                    return;
                };
                if let Some(meta) = message
                    .get_mut("params")
                    .and_then(|params| params.get_mut("_meta"))
                    .and_then(Value::as_object_mut)
                {
                    meta.remove(PROMPT_KEY);
                }
                // The generator's tools, which are the service's own, for
                // the home screen's field and the one under an
                // AI-generated app.
                if let Some(field) = self.field_of(index) {
                    self.generator_mcp(ui, field, message);
                    return;
                }
                let forwarded = Value::Object(message).to_string();
                self.mcp_of(ui, forwarded.as_bytes(), Some(index));
            }
            Some(_) => {}
            None => {
                let Some(prompt) = message.get("id").and_then(Value::as_u64) else {
                    return;
                };
                let of = self.prompts.app_of(prompt);
                let field = of.and_then(|index| self.field_of(index));
                match (message.get("result"), message.get("error")) {
                    (Some(result), None) => {
                        self.prompts.finish(prompt, Ok(result));
                        // The model stopped without an app, and asks
                        // nothing: another model may do better, which
                        // the user chooses; it is never chosen for them.
                        let asks = result.get("asks") == Some(&Value::Bool(true));
                        if let (Some(field), Some(index)) = (field, of)
                            && !self.generated
                            && !asks
                        {
                            let hint = match field {
                                Field::Home => self.other_model_hint().to_owned(),
                                // The old version runs on, which the user
                                // is to know.
                                Field::Change(_) => format!(
                                    "{} is unchanged. {}",
                                    self.registry[index].name,
                                    self.other_model_hint()
                                ),
                            };
                            self.prompts.hint(index, &hint);
                        }
                    }
                    (None, Some(error)) => {
                        let why = error.get("message").and_then(Value::as_str);
                        let why = why.unwrap_or("The agent failed.").to_owned();
                        self.prompts.finish(prompt, Err(why));
                    }
                    _ => self.stop_agent("it sent a response that is not one"),
                }
            }
        }
    }

    /// What the conversation says after an app was not written: where
    /// another model is chosen, or, on a demo on the server's key, that
    /// the user's own key lets them choose one.
    fn other_model_hint(&self) -> &'static str {
        let state = self.key_state();
        if state.demo && !state.own {
            "Another model may do better: give your own OpenRouter API key in Settings \u{203a} System to choose one."
        } else {
            "Another model may do better: choose one in Settings \u{203a} System."
        }
    }

    fn stop_agent(&mut self, why: &str) {
        if let Some(mut agent) = self.agent.take() {
            eprintln!("agent stopped: {why}");
            agent.close(why);
        }
        self.prompts.fail_all("The agent stopped.");
    }

    /// Tells the system UI of the prompt field, if what it shows
    /// changed, and shows its slot while it has the field or the system
    /// menu to show.
    pub(super) fn update_prompt(&mut self, ui: &mut SceneProxy) {
        let index = self.prompt_app();
        let registry = self.registry;
        let model = self.model_to_ask();
        let shown = index.map(|index| self.prompts.shown(index));
        let revision = self.prompts.revision();
        // While a tool that asks the user first waits for the answer, the
        // app shows its question, which the conversation must not cover.
        let app_asks = index.is_some_and(|index| self.relay.asks_user_in(index));
        // Under an AI-generated app the field changes the app.
        let changes = index.is_some_and(|index| {
            index != GENERATOR && matches!(self.field_of(index), Some(Field::Change(_)))
        });
        let can_undo = changes && self.can_undo_change();
        let screen = self.screen.as_mut().expect("started");
        let has_system = screen.system_ui.has_system();
        let told = (
            revision,
            screen.system_ui.generation(),
            index,
            model.clone().unwrap_or_default(),
            app_asks,
            can_undo,
        );
        // No field to take away from a system UI that shows none: one
        // that was told nothing yet, or of no field last.
        let shows_none = self
            .prompt_told
            .as_ref()
            .is_none_or(|before| before.1 != told.1 || before.2.is_none());
        if index.is_none() && shows_none {
            self.prompt_told = Some(told.clone());
        }
        if has_system && self.prompt_told.as_ref() != Some(&told) {
            // Without a key the field is shown all the same, and says
            // that the key is missing: a field that is not there reads
            // as no such feature.
            let missing = model.is_none();
            let model = model.unwrap_or_default();
            let event = match (index, shown) {
                (Some(GENERATOR), Some(mut shown)) => {
                    shown["place"] = json!("home");
                    shown["keyMissing"] = json!(missing);
                    system_ui::prompt_changed(Some((
                        "New app",
                        GENERATOR_COLOR,
                        &model,
                        HOME_PROMPT_HEIGHT,
                        shown,
                    )))
                }
                (Some(index), Some(mut shown)) => {
                    let entry = &registry[index];
                    shown["keyMissing"] = json!(missing);
                    if changes {
                        shown["place"] = json!("change");
                        shown["canUndo"] = json!(can_undo);
                    }
                    if app_asks {
                        shown["appAsks"] = json!(true);
                    }
                    system_ui::prompt_changed(Some((
                        entry.name,
                        entry.color,
                        &model,
                        PROMPT_HEIGHT,
                        shown,
                    )))
                }
                _ => system_ui::prompt_changed(None),
            };
            if let Some(link) = screen.system_ui.system() {
                link.send(&event);
            }
            self.prompt_told = Some(told);
        }
        let visible = self.menu_shown.is_some() || (index.is_some() && has_system);
        if visible != self.system_ui_shown {
            screen.system_ui.show(ui, visible);
            self.system_ui_shown = visible;
        }
    }
}
