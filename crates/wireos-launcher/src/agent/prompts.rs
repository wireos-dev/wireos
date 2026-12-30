//! The prompts of one connection: the conversation of each app, as the
//! system UI shows it under the app, the prompts the agent works on,
//! and what they cost.
//!
//! The agent keeps the conversation it sends the model; this is what
//! the user sees of it: each prompt and the model's reply, what was
//! done, and the cost. Nothing here is the model's but text, and the
//! system UI shows it as the model's, never as the system's.

use std::collections::{HashMap, VecDeque};

use serde_json::{Value, json};

/// How many exchanges of an app's conversation are shown, at most.
pub const MAX_EXCHANGES: usize = 20;

/// The most text of all the exchanges of an app that is sent to the
/// system UI, in bytes, so that the event stays far within a message.
const MAX_SHOWN: usize = 24 * 1024;

/// The longest reply, doing, or prompt that is kept, in bytes.
const MAX_TEXT: usize = 4096;

/// The longest prompt the user may type, in characters.
pub const MAX_PROMPT_CHARS: usize = 2000;

/// One prompt and what came of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exchange {
    pub prompt: String,
    /// The model's words so far.
    pub reply: String,
    /// What is being done now, while the agent works.
    pub doing: Option<String>,
    /// How far the agent is, while it works.
    pub working: Option<Working>,
    /// The titles of the tools that changed something.
    pub done: Vec<String>,
    /// Whether the prompt failed; the reply then says why.
    pub failed: bool,
    /// What the system adds after the reply, such as that another model
    /// may do better.
    pub hint: Option<String>,
}

/// How far the agent is with a prompt, as it says once a second: the
/// tokens so far, of which some may be estimated, and the time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Working {
    pub tokens: u64,
    pub approximate: bool,
    pub seconds: u64,
}

/// Where an app's conversation stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    /// The agent works on a prompt.
    Working,
    /// The model asked the user something and waits for a reply.
    Asking,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Working => "working",
            State::Asking => "asking",
        }
    }
}

/// What the last prompt of an app cost, as OpenRouter reported it.
#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    /// The model's name, as OpenRouter gives it.
    pub model: String,
    pub tokens: u64,
    /// In US dollars.
    pub cost: f64,
    /// The tokens of the prompts sent, summed over the requests, and of
    /// those, how many the provider read from its cache.
    pub prompt_tokens: u64,
    pub cached_tokens: u64,
    /// How many times the model was asked.
    pub requests: u64,
}

#[derive(Default)]
struct Conversation {
    exchanges: VecDeque<Exchange>,
    asking: bool,
    /// The prompt the agent works on, if one.
    running: Option<u64>,
    usage: Option<Usage>,
}

/// The prompts of one connection.
#[derive(Default)]
pub struct Prompts {
    next: u64,
    conversations: HashMap<usize, Conversation>,
    /// The app of each prompt the agent works on.
    running: HashMap<u64, usize>,
    total_cost: f64,
    total_requests: u64,
    /// Counts every change, so that the system UI is told of each once.
    revision: u64,
}

fn cut(text: &str, longest: usize) -> String {
    if text.len() <= longest {
        return text.to_owned();
    }
    let mut end = longest;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

impl Prompts {
    pub fn new() -> Prompts {
        Prompts::default()
    }

    /// A number that changes with every change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the agent works on a prompt.
    pub fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// The app that prompt `prompt` is for, while the agent works on it.
    pub fn app_of(&self, prompt: u64) -> Option<usize> {
        self.running.get(&prompt).copied()
    }

    /// The apps whose prompts the agent works on.
    pub fn running_apps(&self) -> impl Iterator<Item = usize> + '_ {
        self.running.values().copied()
    }

    /// Adds an exchange to app `index`'s conversation that the system
    /// did of itself, without the agent, such as undoing a change: what
    /// the user did, as its prompt, and what came of it.
    pub fn note(&mut self, index: usize, did: &str, reply: &str) {
        let conversation = self.conversations.entry(index).or_default();
        if conversation.running.is_some() {
            return;
        }
        conversation.asking = false;
        conversation.exchanges.push_back(Exchange {
            prompt: cut(did, MAX_TEXT),
            reply: cut(reply, MAX_TEXT),
            ..Exchange::default()
        });
        while conversation.exchanges.len() > MAX_EXCHANGES {
            conversation.exchanges.pop_front();
        }
        self.revision += 1;
    }

    /// Starts a prompt of `text` in app `index`, and returns its number.
    /// Refused while the app has a prompt that the agent works on.
    pub fn begin(&mut self, index: usize, text: &str) -> Result<u64, &'static str> {
        let conversation = self.conversations.entry(index).or_default();
        if conversation.running.is_some() {
            return Err("a prompt in this app is not done yet");
        }
        self.next += 1;
        let prompt = self.next;
        conversation.running = Some(prompt);
        conversation.asking = false;
        conversation.exchanges.push_back(Exchange {
            prompt: cut(text, MAX_TEXT),
            ..Exchange::default()
        });
        while conversation.exchanges.len() > MAX_EXCHANGES {
            conversation.exchanges.pop_front();
        }
        self.running.insert(prompt, index);
        self.revision += 1;
        Ok(prompt)
    }

    fn exchange(&mut self, prompt: u64) -> Option<&mut Exchange> {
        let index = self.running.get(&prompt)?;
        self.conversations.get_mut(index)?.exchanges.back_mut()
    }

    /// The agent's `agent.progress` for a prompt: the model's words so
    /// far, and what is being done.
    pub fn progress(&mut self, params: &Value) {
        let Some(prompt) = params.get("prompt").and_then(Value::as_u64) else {
            return;
        };
        let text = params.get("text").and_then(Value::as_str);
        let doing = params.get("doing").and_then(Value::as_str);
        let Some(exchange) = self.exchange(prompt) else {
            return;
        };
        if let Some(text) = text {
            exchange.reply = cut(text, MAX_TEXT);
        }
        exchange.doing = doing.map(|doing| cut(doing, 200));
        let count = |key: &str| params.get(key).and_then(Value::as_u64);
        if let (Some(tokens), Some(seconds)) = (count("tokens"), count("seconds")) {
            exchange.working = Some(Working {
                tokens,
                approximate: params.get("approximate") == Some(&Value::Bool(true)),
                seconds,
            });
        }
        self.revision += 1;
    }

    /// The agent's answer to prompt `prompt`: its result, or why it
    /// failed.
    pub fn finish(&mut self, prompt: u64, answer: Result<&Value, String>) {
        let Some(index) = self.running.remove(&prompt) else {
            return;
        };
        let Some(conversation) = self.conversations.get_mut(&index) else {
            return;
        };
        conversation.running = None;
        let Some(exchange) = conversation.exchanges.back_mut() else {
            return;
        };
        exchange.doing = None;
        exchange.working = None;
        match answer {
            Ok(result) => {
                let text = result.get("text").and_then(Value::as_str).unwrap_or("");
                exchange.reply = cut(text, MAX_TEXT);
                exchange.done = (result.get("done").and_then(Value::as_array))
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Value::as_str)
                    .take(16)
                    .map(|done| cut(done, 200))
                    .collect();
                conversation.asking = result.get("asks") == Some(&Value::Bool(true));
                let number = |key: &str| result.get(key).and_then(Value::as_f64).unwrap_or(0.0);
                let usage = Usage {
                    model: cut(
                        result.get("model").and_then(Value::as_str).unwrap_or(""),
                        100,
                    ),
                    tokens: number("tokens").max(0.0) as u64,
                    cost: number("cost").max(0.0),
                    prompt_tokens: number("promptTokens").max(0.0) as u64,
                    cached_tokens: number("cachedTokens").max(0.0) as u64,
                    requests: number("requests").max(0.0) as u64,
                };
                self.total_cost += usage.cost;
                self.total_requests += usage.requests;
                // What a prompt cost, for the operator who pays for the
                // key; never what it said.
                eprintln!(
                    "prompt {prompt}: {} requests to {}, {} tokens ({} of {} prompt tokens cached), ${:.4}; ${:.4} in all",
                    usage.requests,
                    usage.model,
                    usage.tokens,
                    usage.cached_tokens,
                    usage.prompt_tokens,
                    usage.cost,
                    self.total_cost
                );
                conversation.usage = Some(usage);
            }
            Err(why) => {
                exchange.reply = cut(&why, MAX_TEXT);
                exchange.failed = true;
                conversation.asking = false;
            }
        }
        self.revision += 1;
    }

    /// Adds `hint` after the last exchange of app `index`.
    pub fn hint(&mut self, index: usize, hint: &str) {
        let exchange = self
            .conversations
            .get_mut(&index)
            .and_then(|conversation| conversation.exchanges.back_mut());
        if let Some(exchange) = exchange {
            exchange.hint = Some(cut(hint, 400));
            self.revision += 1;
        }
    }

    /// Every prompt the agent works on fails, for `why`: it stopped.
    pub fn fail_all(&mut self, why: &str) {
        let prompts: Vec<u64> = self.running.keys().copied().collect();
        for prompt in prompts {
            self.finish(prompt, Err(why.to_owned()));
        }
    }

    /// Where app `index`'s conversation stands.
    pub fn state(&self, index: usize) -> State {
        match self.conversations.get(&index) {
            Some(conversation) if conversation.running.is_some() => State::Working,
            Some(conversation) if conversation.asking => State::Asking,
            _ => State::Idle,
        }
    }

    /// What the system UI shows under app `index`: its conversation,
    /// the newest last, its state, what its last prompt cost, and the
    /// connection's total.
    pub fn shown(&self, index: usize) -> Value {
        let conversation = self.conversations.get(&index);
        let mut exchanges = Vec::new();
        let mut size = 0;
        for exchange in conversation
            .map(|conversation| conversation.exchanges.iter().rev())
            .into_iter()
            .flatten()
        {
            size += exchange.prompt.len() + exchange.reply.len();
            if size > MAX_SHOWN && !exchanges.is_empty() {
                break;
            }
            let mut shown = json!({
                "prompt": exchange.prompt,
                "reply": exchange.reply,
                "done": exchange.done,
                "failed": exchange.failed,
            });
            if let Some(doing) = &exchange.doing {
                shown["doing"] = json!(doing);
            }
            if let Some(working) = &exchange.working {
                shown["working"] = json!({
                    "tokens": working.tokens,
                    "approximate": working.approximate,
                    "seconds": working.seconds,
                });
            }
            if let Some(hint) = &exchange.hint {
                shown["hint"] = json!(hint);
            }
            exchanges.push(shown);
        }
        exchanges.reverse();
        let usage = conversation.and_then(|conversation| conversation.usage.as_ref());
        json!({
            "state": self.state(index).name(),
            "exchanges": exchanges,
            "usage": usage.map(|usage| json!({
                "model": usage.model,
                "tokens": usage.tokens,
                "cost": usage.cost,
                "promptTokens": usage.prompt_tokens,
                "cachedTokens": usage.cached_tokens,
                "requests": usage.requests,
            })),
            "total": {"cost": self.total_cost, "requests": self.total_requests},
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_shows_its_progress_and_then_its_answer_and_cost() {
        let mut prompts = Prompts::new();
        let prompt = prompts.begin(3, "Lunch with Amy on Friday").unwrap();
        assert_eq!(prompts.state(3), State::Working);
        assert_eq!(prompts.app_of(prompt), Some(3));
        let before = prompts.revision();
        prompts.progress(&json!({"prompt": prompt, "text": "Let me", "doing": "Create an event"}));
        assert!(prompts.revision() > before);
        let shown = prompts.shown(3);
        assert_eq!(shown["state"], "working");
        assert_eq!(shown["exchanges"][0]["reply"], "Let me");
        assert_eq!(shown["exchanges"][0]["doing"], "Create an event");
        // Without the agent's count, no count is shown.
        assert!(shown["exchanges"][0].get("working").is_none());
        // The agent's tick: the tokens and the time so far.
        prompts.progress(&json!({
            "prompt": prompt, "text": "Let me", "doing": "Create an event",
            "tokens": 12345, "approximate": true, "seconds": 42,
        }));
        let shown = prompts.shown(3);
        assert_eq!(
            shown["exchanges"][0]["working"],
            json!({"tokens": 12345, "approximate": true, "seconds": 42})
        );
        assert_eq!(shown["exchanges"][0]["doing"], "Create an event");
        let answer = json!({
            "text": "Created 'Lunch'.", "asks": false, "done": ["Create an event"],
            "model": "Claude Sonnet 5.6", "tokens": 1240, "cost": 0.004, "requests": 2,
            "promptTokens": 1000, "cachedTokens": 720,
        });
        prompts.finish(prompt, Ok(&answer));
        let shown = prompts.shown(3);
        assert_eq!(shown["state"], "idle");
        assert_eq!(shown["exchanges"][0]["reply"], "Created 'Lunch'.");
        assert_eq!(shown["exchanges"][0]["done"], json!(["Create an event"]));
        assert!(shown["exchanges"][0].get("doing").is_none());
        assert!(shown["exchanges"][0].get("working").is_none());
        assert_eq!(shown["usage"]["tokens"], 1240);
        assert_eq!(shown["usage"]["promptTokens"], 1000);
        assert_eq!(shown["usage"]["cachedTokens"], 720);
        assert_eq!(shown["total"]["requests"], 2);
        assert_eq!(prompts.app_of(prompt), None);
    }

    #[test]
    fn an_app_has_one_prompt_at_a_time_and_its_own_conversation() {
        let mut prompts = Prompts::new();
        let first = prompts.begin(3, "a").unwrap();
        assert!(prompts.begin(3, "b").is_err());
        let _other = prompts.begin(5, "c").unwrap();
        prompts.finish(
            first,
            Ok(&json!({"text": "Which day?", "asks": true, "cost": 0.5, "requests": 1})),
        );
        assert_eq!(prompts.state(3), State::Asking);
        assert_eq!(prompts.state(5), State::Working);
        prompts.begin(3, "Friday").unwrap();
        let shown = prompts.shown(3);
        let texts: Vec<&str> = shown["exchanges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|exchange| exchange["prompt"].as_str().unwrap())
            .collect();
        assert_eq!(texts, ["a", "Friday"]);
        prompts.fail_all("the agent stopped");
        let shown = prompts.shown(5);
        assert_eq!(shown["exchanges"][0]["failed"], true);
        assert_eq!(shown["exchanges"][0]["reply"], "the agent stopped");
        assert!(!prompts.is_running());
        // The total is the connection's.
        assert_eq!(prompts.shown(5)["total"]["cost"], 0.5);
    }

    #[test]
    fn old_exchanges_go_and_what_is_shown_stays_small() {
        let mut prompts = Prompts::new();
        for at in 0..MAX_EXCHANGES + 5 {
            let prompt = prompts.begin(1, &format!("prompt {at}")).unwrap();
            let long = "x".repeat(5000);
            prompts.finish(prompt, Ok(&json!({"text": long})));
        }
        let shown = prompts.shown(1);
        let exchanges = shown["exchanges"].as_array().unwrap();
        assert!(exchanges.len() < MAX_EXCHANGES);
        assert_eq!(
            exchanges.last().unwrap()["prompt"],
            format!("prompt {}", MAX_EXCHANGES + 4)
        );
        assert_eq!(exchanges[0]["reply"].as_str().unwrap().len(), MAX_TEXT);
        assert!(shown.to_string().len() < 40 * 1024);
    }

    #[test]
    fn a_note_is_an_exchange_of_the_systems_while_no_prompt_runs() {
        let mut prompts = Prompts::new();
        let prompt = prompts.begin(4, "make it yellow").unwrap();
        assert_eq!(prompts.running_apps().collect::<Vec<_>>(), [4]);
        prompts.note(4, "Undo", "not while a prompt runs");
        prompts.finish(prompt, Ok(&json!({"text": "Done.", "asks": true})));
        let before = prompts.revision();
        prompts.note(4, "Undo the last change", "Tips is back as it was before.");
        assert!(prompts.revision() > before);
        assert_eq!(prompts.state(4), State::Idle);
        let shown = prompts.shown(4);
        let exchanges = shown["exchanges"].as_array().unwrap();
        assert_eq!(exchanges.len(), 2);
        assert_eq!(exchanges[1]["prompt"], "Undo the last change");
        assert_eq!(exchanges[1]["reply"], "Tips is back as it was before.");
        assert_eq!(exchanges[1]["failed"], false);
    }

    #[test]
    fn a_hint_ends_the_last_exchange() {
        let mut prompts = Prompts::new();
        prompts.hint(1, "nothing to add it to");
        assert_eq!(prompts.revision(), 0);
        let prompt = prompts.begin(1, "a tip calculator").unwrap();
        prompts.finish(prompt, Ok(&json!({"text": "Stopped."})));
        prompts.hint(1, "Another model may do better.");
        let shown = prompts.shown(1);
        assert_eq!(
            shown["exchanges"][0]["hint"],
            "Another model may do better."
        );
        // The next prompt has none of its own.
        prompts.begin(1, "again").unwrap();
        assert!(prompts.shown(1)["exchanges"][1].get("hint").is_none());
    }

    #[test]
    fn what_names_no_prompt_that_runs_changes_nothing() {
        let mut prompts = Prompts::new();
        prompts.progress(&json!({"prompt": 9, "text": "x"}));
        prompts.finish(9, Ok(&json!({})));
        assert_eq!(prompts.revision(), 0);
        assert_eq!(prompts.shown(1)["exchanges"], json!([]));
    }
}
