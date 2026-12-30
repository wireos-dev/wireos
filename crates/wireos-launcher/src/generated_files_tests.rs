//! What of the machine's files a generated app sees, tried from inside
//! the very sandbox it gets, [`Sandbox::generated_command`], on the
//! kit's Bun with the JIT off: its runtime's interpreter and libraries,
//! and nothing else of `/usr` (design decision 37). And that a bundle
//! still runs there: it formats dates in time zones and talks over its
//! standard input, the socket to the launcher.
//!
//! Skipped, with a note, unless `make-world.sh` built the generator's kit
//! in `out/generator` and bubblewrap is installed.

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;

use crate::sandbox::Sandbox;

/// What the hand-written bundle reports: every file it can see outside
/// `/app`, `/proc`, and `/dev`, with its mode, as `path mode`; then the
/// programs looked for; then dates; and it greets the launcher.
const BUNDLE: &str = r#"
const fs = require("node:fs");
const files = [];
const walk = (dir) => {
  for (const name of fs.readdirSync(dir)) {
    const path = dir === "/" ? `/${name}` : `${dir}/${name}`;
    if (["/app", "/proc", "/dev"].includes(path)) continue;
    const stat = fs.lstatSync(path);
    if (stat.isDirectory()) walk(path);
    else files.push(`${path} ${(stat.mode & 0o7777).toString(8)} ${stat.isSymbolicLink() ? "link" : "file"}`);
  }
};
walk("/");
const programs = ["/bin/sh", "/bin/bash", "/usr/bin/env", "/usr/bin/python3", "/usr/bin/perl",
  "/usr/bin/curl", "/usr/bin/sudo", "/usr/bin/su", "/usr/bin/mount", "/usr/bin/unshare"];
const date = new Date(Date.UTC(2026, 0, 2, 3, 4, 5));
console.log(JSON.stringify({
  files,
  programs: programs.filter((path) => fs.existsSync(path)),
  taipei: new Intl.DateTimeFormat("en-US", { timeZone: "Asia/Taipei", hour: "numeric", hour12: false }).format(date),
  newYork: date.toLocaleDateString("en-US", { timeZone: "America/New_York" }),
  zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
}));
fs.writeSync(0, "hello, launcher\n");
"#;

struct Report {
    said: serde_json::Value,
    greeting: String,
    runtime: PathBuf,
}

/// The bundle's report, run once for all the tests, or `None` where it
/// cannot run.
fn report() -> Option<&'static Report> {
    static REPORT: OnceLock<Option<Report>> = OnceLock::new();
    REPORT
        .get_or_init(|| {
            let bun = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/generator/bin/bun");
            if !bun.is_file() || !Path::new("/usr/bin/bwrap").exists() {
                eprintln!("skipped: no generator kit in out/generator, or no bubblewrap");
                return None;
            }
            let dir =
                std::env::temp_dir().join(format!("wireos-files-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let bundle = dir.join("app.js");
            std::fs::write(&bundle, BUNDLE).unwrap();
            let (mut ours, theirs) = UnixStream::pair().unwrap();
            let output = Sandbox::Bubblewrap
                .generated_command(&bun, &bundle)
                .unwrap()
                .stdin(Stdio::from(std::os::fd::OwnedFd::from(theirs)))
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success(),
                "{said} {}",
                String::from_utf8_lossy(&output.stderr)
            );
            ours.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut greeting = String::new();
            ours.read_to_string(&mut greeting).unwrap();
            Some(Report {
                said: serde_json::from_str(said.trim()).unwrap(),
                greeting,
                runtime: bun.canonicalize().unwrap(),
            })
        })
        .as_ref()
}

#[test]
fn it_sees_only_the_runtimes_libraries_and_the_loaders_cache() {
    let Some(report) = report() else {
        return;
    };
    let mut expected: Vec<String> = crate::runtime_files::needed(&report.runtime)
        .unwrap()
        .iter()
        .map(|file| file.display().to_string())
        .collect();
    if Path::new("/etc/ld.so.cache").exists() {
        expected.push("/etc/ld.so.cache".to_owned());
    }
    expected.sort();
    let mut seen: Vec<String> = report.said["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap().split(' ').next().unwrap().to_owned())
        .collect();
    seen.sort();
    assert_eq!(seen, expected);
}

#[test]
fn it_has_no_shell_no_interpreter_and_no_other_program() {
    let Some(report) = report() else {
        return;
    };
    assert_eq!(report.said["programs"], serde_json::json!([]));
}

#[test]
fn it_has_no_setuid_or_setgid_file_and_no_symbolic_link() {
    let Some(report) = report() else {
        return;
    };
    for line in report.said["files"].as_array().unwrap() {
        let line = line.as_str().unwrap();
        let mut parts = line.split(' ').skip(1);
        let mode = u32::from_str_radix(parts.next().unwrap(), 8).unwrap();
        assert_eq!(mode & 0o6000, 0, "{line}");
        assert_eq!(parts.next(), Some("file"), "{line}");
    }
}

#[test]
fn it_formats_dates_in_time_zones() {
    let Some(report) = report() else {
        return;
    };
    // 03:04 UTC is 11 in Taipei, and still the 1st in New York.
    assert_eq!(report.said["taipei"], "11");
    assert_eq!(report.said["newYork"], "1/1/2026");
    assert_eq!(report.said["zone"], "UTC");
}

#[test]
fn it_talks_to_the_launcher_over_its_standard_input() {
    let Some(report) = report() else {
        return;
    };
    assert_eq!(report.greeting, "hello, launcher\n");
}
