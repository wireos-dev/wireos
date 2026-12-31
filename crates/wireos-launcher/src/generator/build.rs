//! A generated app's build: the TypeScript compiler checks its sources,
//! and Bun bundles them, each in a sandbox with no network, in a thread
//! of its own so that the service goes on drawing meanwhile.
//!
//! What either says is the model's to read, and only so much of it is
//! kept; a step that runs too long is stopped.

use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use crate::descriptors::only_standard_descriptors;
use crate::limits::{Cgroup, app_rlimits};

/// How long a step may run before it is stopped.
pub const STEP_TIMEOUT: Duration = Duration::from_secs(90);

/// The most of what a step prints that is kept, in bytes.
pub const MAX_OUTPUT: usize = 12 * 1024;

/// A step of the build, ready to run: its command, in the cgroup it is
/// limited in, if there is one.
pub struct Step {
    pub name: &'static str,
    pub command: Command,
    pub cgroup: Option<Cgroup>,
}

/// How a step ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepResult {
    pub name: &'static str,
    pub ok: bool,
    /// What it printed, on its standard output and error, cut.
    pub output: String,
}

/// What came of the build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// Each step that ran, in order: the build stops at the first that
    /// fails.
    pub steps: Vec<StepResult>,
    /// The bundle, if every step succeeded and it was written.
    pub bundle: Option<PathBuf>,
}

/// A build that runs.
pub struct Build {
    done: Receiver<Built>,
}

impl Build {
    /// Runs `steps` one after the other, in a thread; the bundle is
    /// expected at `bundle` once they all succeed.
    pub fn start(steps: Vec<Step>, bundle: PathBuf) -> Build {
        let (send, done) = mpsc::channel();
        std::thread::spawn(move || {
            let mut results = Vec::new();
            let mut ok = true;
            for step in steps {
                let result = run(step);
                ok = result.ok;
                results.push(result);
                if !ok {
                    break;
                }
            }
            // Not a symbolic link, which would be followed on this side of
            // the sandbox, to a file of the machine's, when the bundle is
            // tried, copied, and bound into the app's sandbox.
            let regular = fs::symlink_metadata(&bundle).is_ok_and(|meta| meta.is_file());
            let bundle = (ok && regular).then_some(bundle);
            let _ = send.send(Built {
                steps: results,
                bundle,
            });
        });
        Build { done }
    }

    /// What came of it, once it is done.
    pub fn poll(&self) -> Option<Built> {
        match self.done.try_recv() {
            Ok(built) => Some(built),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Built {
                steps: vec![StepResult {
                    name: "build",
                    ok: false,
                    output: "the build stopped".to_owned(),
                }],
                bundle: None,
            }),
        }
    }
}

/// Keeps at most [`MAX_OUTPUT`] bytes of `bytes`, at a character's
/// boundary, saying that the rest was cut.
pub fn cut_output(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    if text.len() <= MAX_OUTPUT {
        return text.into_owned();
    }
    let mut end = MAX_OUTPUT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… ({} more bytes)", &text[..end], text.len() - end)
}

fn run(mut step: Step) -> StepResult {
    let name = step.name;
    let failed = |output: String| StepResult {
        name,
        ok: false,
        output,
    };
    let (reader, writer) = match std::io::pipe() {
        Ok(pipe) => pipe,
        Err(error) => return failed(error.to_string()),
    };
    let writer_too = match writer.try_clone() {
        Ok(writer) => writer,
        Err(error) => return failed(error.to_string()),
    };
    if let Some(cgroup) = &step.cgroup {
        cgroup.place(&mut step.command);
    }
    let spawned = only_standard_descriptors(app_rlimits(&mut step.command))
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(writer_too)
        .spawn();
    // The command holds the pipe's other end too, until it is dropped.
    drop(step.command);
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return failed(format!("{name} could not start: {error}")),
    };
    // Read in a thread of its own, so that a step that prints more than
    // the pipe holds does not wait on it while it is timed here.
    // The rest is read and dropped, so that the step does not wait.
    let mut reader = reader;
    let reading = std::thread::spawn(move || {
        let mut output = Vec::new();
        let mut chunk = [0; 8192];
        while let Ok(read) = reader.read(&mut chunk) {
            if read == 0 {
                break;
            }
            let room = (4 * MAX_OUTPUT).saturating_sub(output.len());
            output.extend_from_slice(&chunk[..read.min(room)]);
        }
        output
    });
    let deadline = Instant::now() + STEP_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    // What the step left in its cgroup is killed with it.
    drop(step.cgroup);
    let output = cut_output(&reading.join().unwrap_or_default());
    match status {
        Some(status) => StepResult {
            name,
            ok: status.success(),
            output,
        },
        None => failed(format!(
            "{output}\n{name} was stopped after {} seconds",
            STEP_TIMEOUT.as_secs()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(name: &'static str, script: &str) -> Step {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        Step {
            name,
            command,
            cgroup: None,
        }
    }

    fn wait(build: &Build) -> Built {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if let Some(built) = build.poll() {
                return built;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the build did not end");
    }

    #[test]
    fn the_steps_run_in_order_until_one_fails() {
        let dir = std::env::temp_dir().join(format!("wireos-build-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bundle = dir.join("app.js");
        let _ = std::fs::remove_file(&bundle);
        let build = Build::start(
            vec![
                shell("check", "echo checked; echo warned >&2"),
                shell("bundle", &format!("echo bundled > {}", bundle.display())),
            ],
            bundle.clone(),
        );
        let built = wait(&build);
        assert_eq!(built.steps.len(), 2);
        assert!(built.steps.iter().all(|step| step.ok));
        assert!(built.steps[0].output.contains("checked"));
        assert!(built.steps[0].output.contains("warned"));
        assert_eq!(built.bundle.as_deref(), Some(bundle.as_path()));

        let build = Build::start(
            vec![
                shell("check", "echo 'main.ts(1,1): error'; exit 2"),
                shell("bundle", "echo never"),
            ],
            bundle.clone(),
        );
        let built = wait(&build);
        assert_eq!(built.steps.len(), 1);
        assert!(!built.steps[0].ok);
        assert!(built.steps[0].output.contains("error"));
        assert_eq!(built.bundle, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The build's sandbox writes the directory of the bundle; if code
    /// ever ran there, it must still not be able to name a file outside.
    #[test]
    fn a_bundle_that_is_a_link_or_not_a_file_is_no_bundle() {
        let dir = std::env::temp_dir().join(format!("wireos-build-link-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bundle = dir.join("app.js");
        for script in [
            format!("ln -sf /etc/passwd {}", bundle.display()),
            format!("mkfifo {}", bundle.display()),
            format!("mkdir {}", bundle.display()),
        ] {
            let _ = std::fs::remove_file(&bundle);
            let _ = std::fs::remove_dir(&bundle);
            let built = wait(&Build::start(
                vec![shell("bundle", &script)],
                bundle.clone(),
            ));
            assert!(built.steps[0].ok, "{script}");
            assert_eq!(built.bundle, None, "{script}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_a_step_prints_is_cut() {
        let build = Build::start(
            vec![shell(
                "check",
                "yes 'a long line of output' | head -c 1000000",
            )],
            PathBuf::from("/nonexistent"),
        );
        let built = wait(&build);
        let output = &built.steps[0].output;
        assert!(output.len() < MAX_OUTPUT + 100, "{}", output.len());
        assert!(output.contains("more bytes"));
    }
}
