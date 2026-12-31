//! What an app writes to its standard output and standard error, on its
//! way to the log.
//!
//! An app is not trusted, and neither is a shell that runs in one, as
//! the Terminal's does. Passed to the log as it is, what it writes
//! could look like the server's own lines, fill the log, or carry
//! escape sequences that a terminal showing the log acts on. So each
//! line is read here, by a thread of its own, and passed on marked with
//! the app's name, its control characters made visible, cut at
//! [`MAX_LINE_BYTES`], and no more than [`LINES_PER_PERIOD`] of them in
//! each [`PERIOD`], with one line that says how many were dropped.
//! The log stays the administrator's.

use std::io::{self, BufRead, BufReader, PipeWriter, Read, Write};
use std::time::{Duration, Instant};

/// The longest line of an app that is logged, in bytes; the rest of a
/// longer line is dropped. Picked: longer than any message the apps
/// write, a backtrace's frame or a path included, and short enough that
/// a few lines fit on the screen of whoever reads the log. journald
/// itself splits a line only past 48 KiB (`LineMax=` in
/// journald.conf(5)), far beyond what a person reads.
pub const MAX_LINE_BYTES: usize = 1024;

/// How many lines of one app are logged in each [`PERIOD`]; the rest are
/// counted, and their number logged in one line. Picked so that what an
/// app writes when it starts, or when it fails with a backtrace of a few
/// dozen lines, is logged whole, while an app that writes without end
/// adds no more than 10 lines a second to the log.
pub const LINES_PER_PERIOD: usize = 100;

/// The period over which [`LINES_PER_PERIOD`] are logged. Picked: long
/// enough for a burst such as a backtrace to fit in one, and short
/// enough that the note of what was dropped comes soon after.
pub const PERIOD: Duration = Duration::from_secs(10);

/// Characters other than the control characters (Unicode's category
/// Cc, which [`char::is_control`] tells) that are made visible too: the
/// bidirectional formatting characters, which reorder what is shown
/// after them (CVE-2021-42574, "Trojan Source"), and the line and
/// paragraph separators, which some viewers break a line at.
const INVISIBLE: [char; 13] = [
    '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}',
    '\u{2067}', '\u{2068}', '\u{2069}', '\u{2028}', '\u{2029}',
];

/// `text` with every control character, an escape included, and every
/// character of [`INVISIBLE`] written as an escape, as `\u{1b}`: what a
/// terminal or a viewer would act on is shown instead.
pub fn visible(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() || INVISIBLE.contains(&c) {
            shown.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
        } else {
            shown.push(c);
        }
    }
    shown
}

/// Calls `each` with every line `reader` gives until it ends, without
/// its newline, and whether it was cut: a line longer than
/// [`MAX_LINE_BYTES`] is given its first bytes only, and the rest is
/// read and dropped. A read that fails ends it, as the end does.
pub fn each_line(reader: impl Read, mut each: impl FnMut(&[u8], bool)) {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::with_capacity(MAX_LINE_BYTES);
    loop {
        line.clear();
        let limit = MAX_LINE_BYTES as u64 + 1;
        match reader.by_ref().take(limit).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if line.last() == Some(&b'\n') {
            line.pop();
            each(&line, false);
        } else if line.len() <= MAX_LINE_BYTES {
            // The last line, with no newline.
            each(&line, false);
        } else {
            line.truncate(MAX_LINE_BYTES);
            skip_line(&mut reader);
            each(&line, true);
        }
    }
}

/// Reads and drops what is left of a line, its newline included.
fn skip_line(reader: &mut impl BufRead) {
    loop {
        let Ok(buffer) = reader.fill_buf() else {
            return;
        };
        if buffer.is_empty() {
            return;
        }
        match buffer.iter().position(|&byte| byte == b'\n') {
            Some(at) => {
                reader.consume(at + 1);
                return;
            }
            None => {
                let all = buffer.len();
                reader.consume(all);
            }
        }
    }
}

/// Makes the lines of one app what the log is given: marked, visible,
/// and no more than [`LINES_PER_PERIOD`] in a [`PERIOD`].
pub struct Limiter {
    /// What the log calls the app, as `app Notes`, made visible.
    name: String,
    /// When the current period began, once a line came.
    began: Option<Instant>,
    /// How many lines were logged in the current period.
    logged: usize,
    /// How many lines were dropped in the current period.
    dropped: u64,
}

impl Limiter {
    pub fn new(name: &str) -> Limiter {
        Limiter {
            name: visible(name),
            began: None,
            logged: 0,
            dropped: 0,
        }
    }

    /// What the log is given for `line`, which came at `now`: the line,
    /// or nothing if too many came in this period, after the note of
    /// what was dropped in the one before.
    pub fn line(&mut self, now: Instant, line: &[u8], cut: bool) -> Vec<String> {
        let mut out = Vec::new();
        if self
            .began
            .is_none_or(|began| now.duration_since(began) >= PERIOD)
        {
            out.extend(self.finish());
            self.began = Some(now);
            self.logged = 0;
        }
        if self.logged < LINES_PER_PERIOD {
            self.logged += 1;
            let text = visible(&String::from_utf8_lossy(line));
            let cut = if cut {
                format!(" (cut at {MAX_LINE_BYTES} bytes)")
            } else {
                String::new()
            };
            out.push(format!("{} wrote: {text}{cut}", self.name));
        } else {
            self.dropped += 1;
        }
        out
    }

    /// The note of the lines dropped since the last one, if any were:
    /// for when the period ends, or the app's output does.
    pub fn finish(&mut self) -> Option<String> {
        let dropped = std::mem::take(&mut self.dropped);
        (dropped > 0).then(|| {
            format!(
                "{} wrote {dropped} more lines, which were not logged: at most \
                 {LINES_PER_PERIOD} are in {} seconds",
                self.name,
                PERIOD.as_secs()
            )
        })
    }
}

/// A pipe to give an app as its standard output and standard error,
/// whose lines go to this process's standard error through a
/// [`Limiter`] for `name`, read by a thread of its own until every
/// process that holds it has closed it.
pub fn capture(name: &str) -> io::Result<PipeWriter> {
    capture_into(name, io::stderr)
}

/// Like [`capture`], with the lines going to what `sink` gives, each
/// written whole with one call.
pub fn capture_into<W: Write>(
    name: &str,
    sink: impl Fn() -> W + Send + 'static,
) -> io::Result<PipeWriter> {
    let (reader, writer) = io::pipe()?;
    let mut limiter = Limiter::new(name);
    std::thread::Builder::new()
        .name("app output".to_owned())
        .spawn(move || {
            let write = |line: String| {
                // Nothing is to be done where the log cannot be written.
                let _ = sink().write_all(format!("{line}\n").as_bytes());
            };
            each_line(reader, |line, cut| {
                limiter
                    .line(Instant::now(), line, cut)
                    .into_iter()
                    .for_each(write);
            });
            limiter.finish().into_iter().for_each(write);
        })?;
    Ok(writer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex};

    /// What a test's sink was given.
    #[derive(Clone, Default)]
    struct Written(Arc<Mutex<Vec<u8>>>);

    impl Write for Written {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Runs `script` in `sh` with its output captured for `app Test`, and
    /// returns what the log was given once it holds `until`.
    fn logged_until(script: &str, until: &str) -> String {
        let written = Written::default();
        let sink = written.clone();
        let writer = capture_into("app Test", move || sink.clone()).unwrap();
        let mut child = Command::new("sh")
            .args(["-c", script])
            .stdin(Stdio::null())
            .stdout(writer.try_clone().unwrap())
            .stderr(writer)
            .spawn()
            .unwrap();
        child.wait().unwrap();
        // The thread writes the last line once the pipe has ended.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let text = String::from_utf8(written.0.lock().unwrap().clone()).unwrap();
            if text.contains(until) || Instant::now() > deadline {
                return text;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Like [`logged_until`], until the script's last line, `end`.
    fn logged(script: &str) -> String {
        logged_until(script, "app Test wrote: end")
    }

    #[test]
    fn a_line_that_forges_one_of_the_servers_is_marked_with_the_app() {
        let text = logged("echo 'app Notes (process 1) stopped: forged' >&2; echo end");
        assert_eq!(
            text,
            "app Test wrote: app Notes (process 1) stopped: forged\napp Test wrote: end\n"
        );
    }

    #[test]
    fn escape_sequences_and_control_characters_are_made_visible() {
        let text = logged(r"printf 'a\033]0;title\007b\033[2Jc\rd\tf\n'; echo end");
        assert!(
            text.starts_with(r"app Test wrote: a\u{1b}]0;title\u{7}b\u{1b}[2Jc\u{d}d\u{9}f"),
            "{text}"
        );
        assert!(!text.contains('\u{1b}') && !text.contains('\r'), "{text}");
        assert_eq!(visible("a\u{202E}b\u{2028}c é"), r"a\u{202e}b\u{2028}c é");
    }

    #[test]
    fn a_long_line_is_cut() {
        let text = logged("head -c 100000 /dev/zero | tr '\\0' x; echo; echo end");
        let first = text.lines().next().unwrap();
        let expected = format!(
            "app Test wrote: {} (cut at {MAX_LINE_BYTES} bytes)",
            "x".repeat(MAX_LINE_BYTES)
        );
        assert_eq!(first, expected);
        assert_eq!(text.lines().nth(1), Some("app Test wrote: end"));
    }

    #[test]
    fn lines_up_to_the_most_are_not_cut() {
        let line = "y".repeat(MAX_LINE_BYTES);
        let mut lines = Vec::new();
        each_line(format!("{line}\nlast").as_bytes(), |line, cut| {
            lines.push((String::from_utf8(line.to_vec()).unwrap(), cut));
        });
        assert_eq!(lines, [(line, false), ("last".to_owned(), false)]);
    }

    #[test]
    fn a_flood_is_limited_with_one_note_of_what_was_dropped() {
        let text = logged_until(
            "i=0; while [ $i -lt 5000 ]; do echo line $i; i=$((i+1)); done; echo end",
            "more lines",
        );
        let lines: Vec<&str> = text.lines().collect();
        // The script writes far faster than one period: so the first
        // lines are logged, the rest dropped, and the end is noted.
        assert_eq!(lines.len(), LINES_PER_PERIOD + 1, "{text}");
        assert_eq!(lines[0], "app Test wrote: line 0");
        assert_eq!(
            lines[LINES_PER_PERIOD - 1],
            format!("app Test wrote: line {}", LINES_PER_PERIOD - 1)
        );
        let dropped = 5001 - LINES_PER_PERIOD;
        assert!(
            lines[LINES_PER_PERIOD].starts_with(&format!("app Test wrote {dropped} more lines")),
            "{text}"
        );
    }

    #[test]
    fn the_note_of_what_was_dropped_comes_when_the_next_period_begins() {
        let mut limiter = Limiter::new("app Test");
        let start = Instant::now();
        for _ in 0..LINES_PER_PERIOD + 7 {
            limiter.line(start, b"x", false);
        }
        let next = limiter.line(start + PERIOD, b"again", false);
        assert_eq!(next.len(), 2, "{next:?}");
        assert!(
            next[0].starts_with("app Test wrote 7 more lines"),
            "{next:?}"
        );
        assert_eq!(next[1], "app Test wrote: again");
        assert_eq!(limiter.finish(), None);
    }

    #[test]
    fn the_name_of_the_app_is_made_visible_too() {
        let mut limiter = Limiter::new("app \u{1b}[31mRed");
        let out = limiter.line(Instant::now(), b"x", false);
        assert_eq!(out, [r"app \u{1b}[31mRed wrote: x"]);
    }
}
