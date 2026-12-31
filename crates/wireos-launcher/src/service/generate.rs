//! The home screen's field that generates apps, and the generator
//! behind it (design decision 35, `docs/generative-apps.md`).
//!
//! With no app open, the system UI draws a field at the bottom of the
//! home screen; what the user types there goes to the agent as a prompt
//! of the kind `generate`, for the app [`super::GENERATOR`]. The agent's MCP
//! requests for it are answered here, with the generator's tools, and
//! never reach an app. When the model finishes, the app joins the
//! registry, for this session, and the launcher app is told to list the
//! apps again.

use serde_json::{Map, Value, json};
use viewwire_sdk::SceneProxy;

use super::{GENERATOR, PROMPT_HEIGHT, Service, slot_frame};
use crate::agent::prompts::State;
use crate::generator::{self, Field, Generator, Reply, tools};
use crate::registry::{Kind, Permission, RegisteredApp};
use crate::system_channel::INVALID_PARAMS;

/// What the agent is told the prompt's app is.
pub const GENERATOR_APP_NAME: &str = "the home screen";

/// The color of the home screen's field, where an app's would be.
pub const GENERATOR_COLOR: u32 = 0x7c5cff;

impl Service {
    /// Whether the home screen has the field that generates apps: apps
    /// can be built and run here. Without a key the field says so.
    pub(super) fn can_generate(&self) -> bool {
        self.start.can_generate()
    }

    /// The generator, made on the first prompt that needs it.
    pub(super) fn generator(&mut self) -> Option<&mut Generator> {
        if self.generator.is_none() && !self.generator_failed {
            match Generator::new() {
                Ok(generator) => self.generator = Some(generator),
                Err(error) => {
                    eprintln!("no generator of apps: {error}");
                    self.generator_failed = true;
                }
            }
        }
        self.generator.as_mut()
    }

    /// The field of the generator that a conversation of app `index`
    /// is in: the home screen's, at [`GENERATOR`], or the one under an
    /// AI-generated app, which changes it (design decision 38); none
    /// for any other app.
    pub(super) fn field_of(&self, index: usize) -> Option<Field> {
        if index == GENERATOR {
            return Some(Field::Home);
        }
        let entry = self.registry.get(index)?;
        matches!(entry.kind, Kind::Generated { .. }).then_some(Field::Change(index))
    }

    /// Whether the agent works on a prompt of the generator's in a field
    /// other than `field`: one build and trial runs at a time, so one
    /// such prompt does.
    pub(super) fn generator_busy_besides(&self, field: Field) -> bool {
        self.prompts
            .running_apps()
            .any(|index| self.field_of(index).is_some_and(|other| other != field))
    }

    /// Answers the agent's MCP request `message` for a prompt in the
    /// generator's `field`: its tools, and what calling one comes to.
    pub(super) fn generator_mcp(
        &mut self,
        ui: &mut SceneProxy,
        field: Field,
        message: Map<String, Value>,
    ) {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let reply = match message.get("method").and_then(Value::as_str) {
            Some("tools/list") => Reply::Now(tools::list()),
            Some("tools/call") => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match tools::Tool::named(name) {
                    None => Reply::Now(tools::result(&format!("there is no tool {name}"), true)),
                    Some(tool) => {
                        // Tried at the size the app will have: under the
                        // bar, above the field that changes it.
                        let size = slot_frame(ui.viewport());
                        let size = (size.width, (size.height - PROMPT_HEIGHT).max(0.0));
                        let replaces = self.generator.as_ref().and_then(|g| g.replaces(field));
                        // No AI-generated app may have the name of
                        // another app, but the one it replaces keeps its
                        // own.
                        let taken: Vec<&str> = (self.registry.iter().enumerate())
                            .filter(|(index, _)| Some(*index) != replaces)
                            .map(|(_, app)| app.name)
                            .collect();
                        let start = &mut *self.start;
                        match self.generator.as_mut() {
                            Some(generator) => {
                                generator.set_size(size);
                                generator.call(start, field, tool, &args, &taken)
                            }
                            None => Reply::Now(tools::result("no app can be generated", true)),
                        }
                    }
                }
            }
            _ => {
                let refusal = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": INVALID_PARAMS, "message": "the generator answers tools/list and tools/call"},
                });
                self.mcp_responses.push(refusal.to_string().into_bytes());
                return;
            }
        };
        match reply {
            Reply::Now(result) => self.mcp_responses.push(generator::response(&id, result)),
            Reply::Later => self.generator_waiting = Some(id),
            Reply::Finish {
                spec,
                bundle,
                replaces,
            } => {
                let program = match (replaces, &self.generator) {
                    (Some(index), _) => self.registry[index].program.to_owned(),
                    (None, Some(generator)) => generator.next_program(),
                    (None, None) => return,
                };
                let entry = spec.entry(program, &bundle);
                let index = self.put_generated(ui, entry, replaces);
                self.declare_hosts(index, spec.hosts.clone());
                eprintln!(
                    "generated app {} is on the home screen{}",
                    spec.name,
                    if replaces.is_some() {
                        ", in place of the last"
                    } else {
                        ""
                    }
                );
                let result = generator::finished_result(&spec, replaces.is_some());
                if let Some(generator) = &mut self.generator {
                    generator.finished(field, index, spec, bundle);
                }
                self.generated = true;
                self.mcp_responses.push(generator::response(&id, result));
            }
        }
    }

    /// Goes on with the generator's build or trial, and answers the call
    /// that waits for it once it is done.
    pub(super) fn pump_generator(&mut self, _ui: &mut SceneProxy) {
        let start = &mut *self.start;
        let Some(generator) = self.generator.as_mut() else {
            return;
        };
        if let Some(result) = generator.poll(start)
            && let Some(id) = self.generator_waiting.take()
        {
            self.mcp_responses.push(generator::response(&id, result));
        }
    }

    /// Whether the open app is an AI-generated one with a version before
    /// the one that runs, which the user may go back to.
    pub(super) fn can_undo_change(&self) -> bool {
        let Some(open) = self.open.as_ref().filter(|open| open.closes_at.is_none()) else {
            return false;
        };
        self.field_of(open.index).is_some()
            && self.prompts.state(open.index) != State::Working
            && (self.generator.as_ref()).is_some_and(|g| g.can_undo(open.index))
    }

    /// Puts the version of the open AI-generated app before the one
    /// that runs in its place, as a change would, and says so in its
    /// field's conversation.
    pub(super) fn undo_change(&mut self, ui: &mut SceneProxy) {
        if !self.can_undo_change() {
            return;
        }
        let Some(index) = self.open.as_ref().map(|open| open.index) else {
            return;
        };
        let Some(version) = self.generator.as_mut().and_then(|g| g.undo(index)) else {
            return;
        };
        let program = self.registry[index].program.to_owned();
        let entry = version.spec.entry(program, &version.bundle);
        self.put_generated(ui, entry, Some(index));
        self.declare_hosts(index, version.spec.hosts.clone());
        eprintln!(
            "generated app {} is back at its version before",
            version.spec.name
        );
        self.prompts.note(
            index,
            "Undo the last change",
            &format!("{} is back as it was before.", version.spec.name),
        );
    }

    /// Puts `entry` in the registry, at `replaces` or after the rest, and
    /// tells the launcher app; returns its index. An app it replaces
    /// that is open starts again in its slot, as the new version; one
    /// that is kept running is stopped, so that the new one starts when
    /// it is opened next.
    fn put_generated(
        &mut self,
        ui: &mut SceneProxy,
        entry: RegisteredApp,
        replaces: Option<usize>,
    ) -> usize {
        let mut apps: Vec<RegisteredApp> = self.registry.iter().map(copy_entry).collect();
        let index = match replaces {
            Some(index) if index < apps.len() => {
                apps[index] = entry;
                index
            }
            _ => {
                apps.push(entry);
                apps.len() - 1
            }
        };
        // The registry lives as long as the service: a session makes a
        // few apps at most, so the few copies of it are kept.
        let registry: &'static [RegisteredApp] = Box::leak(apps.into_boxed_slice());
        self.registry = registry;
        if replaces.is_some() {
            if let Some(at) = self.kept.iter().position(|kept| kept.index == index) {
                let gone = self.kept.remove(at);
                gone.slot.remove(ui);
                self.stopped(index);
            }
            let open = self.open.as_ref();
            if open.is_some_and(|open| open.index == index && open.closes_at.is_none()) {
                self.restart_open(ui);
            } else if open.is_some_and(|open| open.index == index) {
                self.close(ui);
            }
        }
        let event = self.apps.set_registry(registry, index);
        self.send_event(Permission::Apps, &event);
        index
    }
}

/// A copy of an entry of the registry, whose texts are `'static`.
fn copy_entry(app: &RegisteredApp) -> RegisteredApp {
    RegisteredApp {
        name: app.name,
        face: app.face,
        color: app.color,
        program: app.program,
        kind: app.kind,
        repository: app.repository,
        folder: app.folder,
        permissions: app.permissions,
        keeps_running: app.keeps_running,
        hosts: app.hosts,
    }
}
