//! What a generated app writes to its standard error: kept, its last
//! part only, for the model to read when it tries the app, and passed
//! to the log only so far, so that an app that writes without end does
//! not fill it.

use std::io::{BufRead, BufReader, Read};
use std::process::Stdio;
use std::sync::{Arc, Mutex};

/// How many bytes of what the app wrote are kept: the last ones.
pub const KEPT_BYTES: usize = 8 * 1024;

/// How many lines of each app go to the log.
pub const LOGGED_LINES: usize = 100;

/// The longest line that is kept or logged, in bytes.
const MAX_LINE: usize = 1024;

/// What an app wrote, as it writes it.
#[derive(Clone, Default)]
pub struct AppLog {
    kept: Arc<Mutex<String>>,
}

impl AppLog {
    /// A log, and the standard error to start the app with, read by a
    /// thread of its own until the app closes it. Its lines go to the
    /// log after `name`, as far as [`LOGGED_LINES`].
    pub fn capture(name: &str) -> std::io::Result<(AppLog, Stdio)> {
        let (reader, writer) = std::io::pipe()?;
        let log = AppLog::default();
        let kept = log.kept.clone();
        let name = name.to_owned();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(reader);
            let mut line = Vec::new();
            let mut logged = 0;
            loop {
                line.clear();
                match reader.by_ref().take(64 * 1024).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let text = String::from_utf8_lossy(&line[..line.len().min(MAX_LINE)]);
                let text = text.trim_end();
                if logged < LOGGED_LINES {
                    logged += 1;
                    eprintln!("{name}: {text}");
                    if logged == LOGGED_LINES {
                        eprintln!("{name}: (more is not logged)");
                    }
                }
                let Ok(mut kept) = kept.lock() else { break };
                kept.push_str(text);
                kept.push('\n');
                if kept.len() > KEPT_BYTES {
                    let mut from = kept.len() - KEPT_BYTES;
                    while !kept.is_char_boundary(from) {
                        from += 1;
                    }
                    kept.drain(..from);
                }
            }
        });
        Ok((log, Stdio::from(writer)))
    }

    /// What the app wrote so far, its last [`KEPT_BYTES`].
    pub fn text(&self) -> String {
        self.kept
            .lock()
            .map(|kept| kept.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn the_last_of_what_an_app_writes_is_kept() {
        let (log, stderr) = AppLog::capture("test app").unwrap();
        let mut child = std::process::Command::new("sh")
            .args(["-c", "echo first >&2; i=0; while [ $i -lt 2000 ]; do echo line $i >&2; i=$((i+1)); done; echo last >&2"])
            .stderr(stderr)
            .spawn()
            .unwrap();
        child.wait().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !log.text().ends_with("last\n") && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        let text = log.text();
        assert!(text.ends_with("line 1999\nlast\n"), "{text}");
        assert!(!text.contains("first"));
        assert!(text.len() <= KEPT_BYTES);
    }
}
