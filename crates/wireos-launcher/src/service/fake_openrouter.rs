//! A fake OpenRouter for the tests that start the built agent: an HTTP
//! server on loopback that lists models and streams the completions a
//! test scripts, one for each request, as server-sent events.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

/// One completion: its text, or one tool call with its arguments.
pub enum Scripted {
    Text(&'static str),
    Call(&'static str, Value),
}

pub struct FakeOpenRouter {
    pub url: String,
    /// The bodies of the completions asked for.
    pub asked: Arc<Mutex<Vec<Value>>>,
}

fn stream(script: &Scripted) -> String {
    let delta = match script {
        Scripted::Text(text) => json!({"content": text}),
        Scripted::Call(name, arguments) => json!({"tool_calls": [{
            "index": 0, "id": "call_1", "type": "function",
            "function": {"name": name, "arguments": arguments.to_string()},
        }]}),
    };
    let events = [
        json!({"choices": [{"delta": delta}]}),
        json!({"choices": [{"delta": {}, "finish_reason": "stop"}],
            "usage": {"total_tokens": 620, "cost": 0.002, "prompt_tokens": 500,
                "prompt_tokens_details": {"cached_tokens": 400}}}),
    ];
    let mut body = String::from(": OPENROUTER PROCESSING\n\n");
    for event in events {
        body.push_str(&format!("data: {event}\n\n"));
    }
    body.push_str("data: [DONE]\n\n");
    body
}

fn answer(mut stream_: TcpStream, scripts: &Mutex<Vec<Scripted>>, asked: &Mutex<Vec<Value>>) {
    let mut reader = BufReader::new(stream_.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let path = line.split(' ').nth(1).unwrap_or("").to_owned();
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
            break;
        }
        let lower = header.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let (kind, reply) = if path.ends_with("/models") {
        let models = json!({"data": [{
            "id": "deepseek/deepseek-v4.1-flash",
            "name": "DeepSeek: DeepSeek V4.1 Flash",
            "supported_parameters": ["tools"],
        }, {
            "id": "openai/gpt-6-luna",
            "name": "OpenAI: GPT-6 Luna",
            "supported_parameters": ["tools"],
        }, {
            "id": "anthropic/claude-sonnet-5.6",
            "name": "Anthropic: Claude Sonnet 5.6",
            "supported_parameters": ["tools"],
        }]});
        ("application/json", models.to_string())
    } else {
        asked
            .lock()
            .unwrap()
            .push(serde_json::from_slice(&body).unwrap_or(Value::Null));
        let mut scripts = scripts.lock().unwrap();
        let script = if scripts.is_empty() {
            Scripted::Text("Nothing more.")
        } else {
            scripts.remove(0)
        };
        ("text/event-stream", stream(&script))
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reply.len()
    );
    let _ = stream_.write_all(head.as_bytes());
    let _ = stream_.write_all(reply.as_bytes());
}

impl FakeOpenRouter {
    /// Serves `scripts`, in order, on a port of loopback, until the
    /// test ends.
    pub fn start(scripts: Vec<Scripted>) -> FakeOpenRouter {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/v1", listener.local_addr().unwrap());
        let scripts = Arc::new(Mutex::new(scripts));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(stream, &scripts, &shared);
            }
        });
        FakeOpenRouter { url, asked }
    }
}
