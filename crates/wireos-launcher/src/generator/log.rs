//! What a generated app writes to its standard error: kept, its last
//! part only, for the model to read when it tries the app, and passed
//! to the log only so far, so that an app that writes without end does
//! not fill it. What is logged is marked and limited as any app's is
//! (see `app_output`).

use std::io::PipeWriter;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::app_output::{Limiter, each_line, visible};

/// How many bytes of what the app wrote are kept: the last ones.
pub const KEPT_BYTES: usize = 8 * 1024;

/// How many lines of each app go to the log.
pub const LOGGED_LINES: usize = 100;

/// What an app wrote, as it writes it.
#[derive(Clone, Default)]
pub struct AppLog {
    kept: Arc<Mutex<String>>,
}

impl AppLog {
    /// A log, and the standard error to start the app with, read by a
    /// thread of its own until the app closes it. Its lines go to the
    /// log after `name`, as far as [`LOGGED_LINES`].
    pub fn capture(name: &str) -> std::io::Result<(AppLog, PipeWriter)> {
        let (reader, writer) = std::io::pipe()?;
        let log = AppLog::default();
        let kept = log.kept.clone();
        let mut limiter = Limiter::new(name);
        let name = visible(name);
        std::thread::spawn(move || {
            let mut logged = 0;
            each_line(reader, |line, cut| {
                if logged < LOGGED_LINES {
                    logged += 1;
                    for line in limiter.line(Instant::now(), line, cut) {
                        eprintln!("{line}");
                    }
                    if logged == LOGGED_LINES {
                        eprintln!("{name}: (more is not logged)");
                    }
                }
                let text = visible(&String::from_utf8_lossy(line));
                let Ok(mut kept) = kept.lock() else { return };
                kept.push_str(text.trim_end());
                kept.push('\n');
                if kept.len() > KEPT_BYTES {
                    let mut from = kept.len() - KEPT_BYTES;
                    while !kept.is_char_boundary(from) {
                        from += 1;
                    }
                    kept.drain(..from);
                }
            });
            if let Some(note) = limiter.finish() {
                eprintln!("{note}");
            }
        });
        Ok((log, writer))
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
