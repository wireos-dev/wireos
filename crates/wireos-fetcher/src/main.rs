//! The WireOS fetcher, `wireos-fetcher`: fetches for the apps that have
//! the permission `net` (design decision 35, docs/generative-apps.md),
//! which have no network of their own. The launcher service starts it in
//! a sandbox with a network and decides what may be fetched, which host
//! each app may reach; this process sees only URLs, and checks that each
//! is HTTPS on port 443 of a host with public addresses only.
//!
//! Its standard input is a socket that carries JSON framed as the system
//! channel is, a length of 4 bytes, little-endian, then the message:
//!
//! - `{"id": 1, "url": "https://...", "as": "text"}` is answered with
//!   `{"id": 1, "result": {"status": 200, "text": "...", "type": "..."}}`;
//! - `{"id": 2, "url": "https://...", "as": "image"}` with
//!   `{"id": 2, "result": {"path": "PREFIX/1.png", "width": 512,
//!   "height": 512}}`, the picture re-encoded as PNG in `--images DIR`;
//! - a failure with `{"id": 3, "error": "why"}`.
//!
//!     wireos-fetcher --images DIR --prefix /session/TOKEN

mod address;
mod fetch;

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{Value, json};

use fetch::{MAX_IMAGE_BYTES, MAX_TEXT_BYTES, Policy};

/// The longest message, as on the system channel.
const MAX_MESSAGE_LENGTH: usize = 64 * 1024;
/// The most fetches at once; the launcher service keeps each app to
/// fewer.
const MAX_BUSY: usize = 16;
/// The most pictures a session keeps.
const MAX_PICTURES: u64 = 256;

struct Fetcher {
    images: Option<PathBuf>,
    prefix: String,
    policy: Policy,
    pictures: AtomicU64,
    busy: AtomicUsize,
    out: Mutex<io::Stdout>,
}

fn main() {
    let mut images = None;
    let mut prefix = String::new();
    let mut policy = Policy::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--images" => images = args.next().map(PathBuf::from),
            "--prefix" => prefix = args.next().unwrap_or_default(),
            // For tests, which serve on the loopback over HTTP.
            "--loopback" => policy.loopback = true,
            _ => {
                eprintln!("usage: wireos-fetcher [--images DIR --prefix PATH]");
                std::process::exit(2);
            }
        }
    }
    let fetcher = Arc::new(Fetcher {
        images,
        prefix,
        policy,
        pictures: AtomicU64::new(0),
        busy: AtomicUsize::new(0),
        out: Mutex::new(io::stdout()),
    });
    let mut input = io::stdin().lock();
    loop {
        let mut length = [0; 4];
        if input.read_exact(&mut length).is_err() {
            return;
        }
        let length = u32::from_le_bytes(length) as usize;
        if length > MAX_MESSAGE_LENGTH {
            eprintln!("fetcher: a message of {length} bytes is too long");
            return;
        }
        let mut message = vec![0; length];
        if input.read_exact(&mut message).is_err() {
            return;
        }
        let Ok(request) = serde_json::from_slice::<Value>(&message) else {
            eprintln!("fetcher: a message is not JSON");
            return;
        };
        let id = request["id"].clone();
        if fetcher.busy.fetch_add(1, Ordering::SeqCst) >= MAX_BUSY {
            fetcher.busy.fetch_sub(1, Ordering::SeqCst);
            fetcher.send(&json!({"id": id, "error": "too many fetches at once"}));
            continue;
        }
        let fetcher = Arc::clone(&fetcher);
        thread::spawn(move || {
            let answer = match fetcher.answer(&request) {
                Ok(result) => json!({"id": id, "result": result}),
                Err(error) => json!({"id": id, "error": error}),
            };
            fetcher.send(&answer);
            fetcher.busy.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

impl Fetcher {
    fn send(&self, message: &Value) {
        let text = message.to_string();
        let mut out = self
            .out
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let length = (text.len() as u32).to_le_bytes();
        let _ = out.write_all(&length);
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }

    fn answer(&self, request: &Value) -> Result<Value, String> {
        let url = request["url"].as_str().ok_or("no URL")?;
        match request["as"].as_str() {
            Some("text") => {
                let body = fetch::fetch(url, MAX_TEXT_BYTES, self.policy)?;
                if body.status >= 400 {
                    return Err(format!("the server answered {}", body.status));
                }
                Ok(json!({
                    "status": body.status,
                    "text": String::from_utf8_lossy(&body.bytes),
                    "type": body.content_type,
                }))
            }
            Some("image") => {
                let images = self
                    .images
                    .as_ref()
                    .ok_or("pictures cannot be shown here")?;
                let body = fetch::fetch(url, MAX_IMAGE_BYTES, self.policy)?;
                if body.status >= 400 {
                    return Err(format!("the server answered {}", body.status));
                }
                let picture = fetch::picture(&body.bytes)?;
                let number = self.pictures.fetch_add(1, Ordering::SeqCst) + 1;
                if number > MAX_PICTURES {
                    return Err(format!("at most {MAX_PICTURES} pictures a session"));
                }
                let name = format!("{number}.png");
                let partial = images.join(format!(".{name}"));
                std::fs::write(&partial, &picture.png)
                    .and_then(|()| std::fs::rename(&partial, images.join(&name)))
                    .map_err(|error| format!("the picture cannot be kept: {error}"))?;
                Ok(json!({
                    "path": format!("{}/{name}", self.prefix),
                    "width": picture.width,
                    "height": picture.height,
                }))
            }
            _ => Err("as is text or image".into()),
        }
    }
}
