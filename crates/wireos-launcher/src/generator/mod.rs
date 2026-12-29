//! Apps that a model writes from what the user describes in the field
//! of the home screen (design decision 35, `docs/generative-apps.md`).
//!
//! The model writes TypeScript with the tools of [`tools`]; the service
//! keeps the files ([`files`]), builds them in a sandbox with no network
//! ([`build`]), and tries the app on a screen no one sees ([`trial`]),
//! and the model reads what came of it. When it is done, the app is
//! added to the registry for this session, with no permission but
//! [`Permission::Net`], and runs like any app, in its sandbox, on Bun
//! without a JIT.
//!
//! Everything the model writes is untrusted, and so is the app: it is
//! built and run by the same rules as any app, never in this process.

mod build;
mod files;
mod log;
pub mod tools;
mod trial;

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub use build::{Build, Step, StepResult};
pub use files::Files;
pub use log::AppLog;
pub use trial::{Action, Report, Trial};

use crate::registry::{Face, Kind, Permission, RegisteredApp};
use crate::sandbox::BuildStep;
use crate::service::Start;
use tools::Tool;

/// The most apps one session may generate.
pub const MAX_APPS: usize = 12;

/// The most hosts an app may declare.
pub const MAX_HOSTS: usize = 8;

/// The longest name of a generated app, in characters.
pub const MAX_NAME_CHARS: usize = 20;

/// The permissions of every generated app: the network through the
/// system, and nothing else.
pub const PERMISSIONS: &[Permission] = &[Permission::Net];

/// What the repository of a generated app is said to be.
pub const GENERATED: &str = "generated";

/// What the model asked to put on the home screen, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppSpec {
    pub name: String,
    pub icon: String,
    pub color: u32,
    pub hosts: Vec<String>,
}

/// Whether `c` may be in a name or an icon: no control, no format
/// character such as a direction override, and nothing a font has no
/// glyph for.
fn shown_char(c: char) -> bool {
    !c.is_control()
        && !matches!(c,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
            | '\u{feff}' | '\u{fff0}'..='\u{ffff}' | '\u{e000}'..='\u{f8ff}')
}

/// Whether `host` is a host's name that a generated app may declare:
/// letters, digits, hyphens, and dots, with at least one dot, and not
/// an address.
pub fn host_ok(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && !labels
            .last()
            .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_digit()))
}

/// The relative luminance of `color`, from 0 to 1.
fn luminance(color: u32) -> f64 {
    let channel = |shift: u32| {
        let value = f64::from((color >> shift) & 0xff) / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

impl AppSpec {
    /// The spec of `args`, the arguments of `finish`, or why it cannot be
    /// taken. `taken` are the names of the registry, which no generated
    /// app may have, so that none passes for another.
    pub fn parse(args: &Value, taken: &[&str]) -> Result<AppSpec, String> {
        let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("").trim();
        let name = text("name");
        let chars = name.chars().count();
        if chars == 0 || chars > MAX_NAME_CHARS || !name.chars().all(shown_char) {
            return Err(format!(
                "the name is 1 to {MAX_NAME_CHARS} characters, with no control characters"
            ));
        }
        let lower = name.to_lowercase();
        let reserved = [
            "settings",
            "system",
            "system ui",
            "launcher",
            "home",
            "wireos",
        ];
        if reserved.contains(&lower.as_str())
            || taken.iter().any(|other| other.to_lowercase() == lower)
        {
            return Err(format!(
                "{name} is the name of an app the system has, or of the system: choose another"
            ));
        }
        let icon = text("icon");
        let icon_chars = icon.chars().count();
        // An emoji is drawn in its own colors, a blot on a tinted icon.
        let emoji = icon
            .chars()
            .any(|c| matches!(c, '\u{1f000}'..='\u{1faff}' | '\u{2600}'..='\u{27bf}' | '\u{fe0f}'));
        if icon_chars == 0 || icon_chars > 2 || !icon.chars().all(shown_char) || emoji {
            return Err(
                "the icon is 1 or 2 characters: a letter, digit, or symbol, no emoji".into(),
            );
        }
        let color = text("color");
        let color = color
            .strip_prefix('#')
            .filter(|hex| hex.len() == 6)
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .ok_or("the color is #rrggbb")?;
        if luminance(color) > 0.45 {
            return Err(format!(
                "#{color:06x} is too light for the white icon text: choose a darker color"
            ));
        }
        let hosts = match args.get("hosts") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(hosts)) if hosts.len() <= MAX_HOSTS => hosts
                .iter()
                .map(|host| {
                    let host = host.as_str().unwrap_or("").to_ascii_lowercase();
                    if host_ok(&host) {
                        Ok(host)
                    } else {
                        Err(format!(
                            "{host:?} is not a host's name, such as api.example.com"
                        ))
                    }
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(format!("hosts is a list of at most {MAX_HOSTS} names")),
        };
        Ok(AppSpec {
            name: name.to_owned(),
            icon: icon.to_owned(),
            color,
            hosts,
        })
    }

    /// The registry's entry for the app, whose ID is `program` and
    /// whose bundle is `bundle`. Its texts live as long as the service,
    /// which a registry entry does: a session makes at most
    /// [`MAX_APPS`].
    pub fn entry(&self, program: String, bundle: &Path) -> RegisteredApp {
        let leak = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
        RegisteredApp {
            name: leak(self.name.clone()),
            face: Face::Glyph(leak(self.icon.clone())),
            color: self.color,
            program: leak(program),
            kind: Kind::Generated {
                bundle: leak(bundle.to_string_lossy().into_owned()),
            },
            repository: GENERATED,
            folder: None,
            permissions: PERMISSIONS,
            // Its data is in memory, as Notes' is (design decision 27).
            keeps_running: true,
        }
    }
}

/// A directory of the generator's own for one service, which only its
/// user can enter, removed with it.
pub struct WorkDir {
    path: PathBuf,
}

impl WorkDir {
    pub fn new() -> io::Result<WorkDir> {
        use std::os::unix::fs::DirBuilderExt;
        use std::sync::atomic::{AtomicU64, Ordering};
        static MADE: AtomicU64 = AtomicU64::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let nonce = random_hex()?;
        let name = format!("wireos-generator-{}-{made}-{nonce}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        for dir in ["src", "out", "apps"] {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(path.join(dir))?;
        }
        Ok(WorkDir { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// 16 random bytes, in hexadecimal.
pub fn random_hex() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// What a call of a tool came to.
pub enum Reply {
    /// Its result, now.
    Now(Value),
    /// Its result comes later, from [`Generator::poll`].
    Later,
    /// The app is to go on the home screen, from `bundle`, in place of
    /// the app at `replaces` in the registry if there is one; the
    /// service answers the call once it has.
    Finish {
        spec: AppSpec,
        bundle: PathBuf,
        replaces: Option<usize>,
    },
}

/// What is being done for a call that is answered later.
enum Running {
    Building {
        build: Build,
        actions: Vec<Action>,
    },
    Trying {
        trial: Box<Trial>,
        steps: Vec<StepResult>,
    },
}

/// The generator of one service: the files of the app being written,
/// and the build or the trial that runs.
pub struct Generator {
    work: WorkDir,
    files: Files,
    /// Counts the changes to the files.
    revision: u64,
    /// The revision that was last built and tried, if the app ran.
    tried: Option<u64>,
    running: Option<Running>,
    /// The registry's index of the app this conversation made, which
    /// `finish` replaces.
    current: Option<usize>,
    /// How many apps were made.
    made: usize,
    /// The size of the screen the app is tried on: the open app's.
    size: (f32, f32),
    /// Where the build writes its bundle, which a trial runs: the same
    /// path for every build, so made `'static` once.
    trial_bundle: &'static str,
}

impl Generator {
    pub fn new() -> io::Result<Generator> {
        let work = WorkDir::new()?;
        let bundle = work.path().join("out").join("app.js");
        let trial_bundle = Box::leak(bundle.to_string_lossy().into_owned().into_boxed_str());
        Ok(Generator {
            trial_bundle,
            work,
            files: Files::new(),
            revision: 0,
            tried: None,
            running: None,
            current: None,
            made: 0,
            size: (800.0, 552.0),
        })
    }

    /// Tries apps on a screen of `size`.
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    /// Whether a build or a trial runs.
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Calls `tool` with `args`.
    pub fn call(
        &mut self,
        start: &mut dyn Start,
        tool: Tool,
        args: &Value,
        taken: &[&str],
    ) -> Reply {
        let text = |key: &str| args.get(key).and_then(Value::as_str);
        let done = |result: Result<String, String>| match result {
            Ok(text) => Reply::Now(tools::result(&text, false)),
            Err(why) => Reply::Now(tools::result(&why, true)),
        };
        if self.running.is_some() {
            return done(Err("a build runs: wait for its result".to_owned()));
        }
        match tool {
            Tool::WriteFile => done(match (text("path"), text("content")) {
                (Some(path), Some(content)) => {
                    let written = self.files.write(path, content);
                    self.changed(written)
                        .map(|()| format!("wrote {path}, {} bytes", content.len()))
                }
                _ => Err("write_file takes a path and a content".to_owned()),
            }),
            Tool::EditFile => done(match (text("path"), text("old_text"), text("new_text")) {
                (Some(path), Some(old), Some(new)) => {
                    let edited = self.files.replace(path, old, new);
                    self.changed(edited).map(|()| format!("edited {path}"))
                }
                _ => Err("edit_file takes a path, an old_text, and a new_text".to_owned()),
            }),
            Tool::ReadFile => done(match text("path") {
                Some(path) => self.files.read(path).map(str::to_owned),
                None => Err("read_file takes a path".to_owned()),
            }),
            Tool::DeleteFile => done(match text("path") {
                Some(path) => {
                    let deleted = self.files.delete(path);
                    self.changed(deleted).map(|()| format!("deleted {path}"))
                }
                None => Err("delete_file takes a path".to_owned()),
            }),
            Tool::ListFiles => {
                let list: Vec<String> = (self.files.list().into_iter())
                    .map(|(path, size)| format!("{path} {size} bytes"))
                    .collect();
                done(Ok(if list.is_empty() {
                    "no files yet".to_owned()
                } else {
                    list.join("\n")
                }))
            }
            Tool::StartNewApp => {
                self.files = Files::new();
                self.revision += 1;
                self.tried = None;
                self.current = None;
                done(Ok(
                    "the files are gone; the next finish makes a new app".to_owned()
                ))
            }
            Tool::BuildAndTry => match Action::list(args.get("actions")) {
                Ok(actions) => match self.build(start, actions) {
                    Ok(()) => Reply::Later,
                    Err(why) => done(Err(why)),
                },
                Err(why) => done(Err(why)),
            },
            Tool::Finish => {
                if self.tried != Some(self.revision) {
                    return done(Err(
                        "the files changed since they were last built and tried, or the app did \
                         not run: call build_and_try first"
                            .to_owned(),
                    ));
                }
                if self.current.is_none() && self.made >= MAX_APPS {
                    return done(Err(format!("a session makes at most {MAX_APPS} apps")));
                }
                match AppSpec::parse(args, taken) {
                    Ok(spec) => match self.keep_bundle() {
                        Ok(bundle) => Reply::Finish {
                            spec,
                            bundle,
                            replaces: self.current,
                        },
                        Err(error) => done(Err(format!("the app cannot be kept: {error}"))),
                    },
                    Err(why) => done(Err(why)),
                }
            }
        }
    }

    /// The service put the app on the home screen, at `index` of the
    /// registry.
    pub fn finished(&mut self, index: usize) {
        if self.current.is_none() {
            self.made += 1;
        }
        self.current = Some(index);
    }

    /// The ID of the next app: `generated-N`.
    pub fn next_program(&self) -> String {
        format!("generated-{}", self.made + 1)
    }

    fn changed(&mut self, result: Result<(), String>) -> Result<(), String> {
        if result.is_ok() {
            self.revision += 1;
        }
        result
    }

    /// The bundle that was tried, copied where it stays for as long as
    /// the service: a later build does not change an app on the screen.
    fn keep_bundle(&mut self) -> io::Result<PathBuf> {
        let kept =
            self.work
                .path()
                .join("apps")
                .join(format!("{}-{}.js", self.made + 1, self.revision));
        std::fs::copy(self.bundle(), &kept)?;
        Ok(kept)
    }

    fn bundle(&self) -> PathBuf {
        self.work.path().join("out").join("app.js")
    }

    fn build(&mut self, start: &mut dyn Start, actions: Vec<Action>) -> Result<(), String> {
        if self.files.read(files::ENTRY).is_err() {
            return Err(format!(
                "there is no {}: the build starts there",
                files::ENTRY
            ));
        }
        let src = self.work.path().join("src");
        let out = self.work.path().join("out");
        let prepare = || -> io::Result<()> {
            self.files.write_into(&src)?;
            let _ = std::fs::remove_file(self.bundle());
            Ok(())
        };
        prepare().map_err(|error| format!("the files cannot be written: {error}"))?;
        let steps = [BuildStep::TypeCheck, BuildStep::Bundle]
            .into_iter()
            .map(|step| start.build_step(&src, &out, step))
            .collect::<io::Result<Vec<Step>>>()
            .map_err(|error| format!("the app cannot be built here: {error}"))?;
        self.tried = None;
        self.running = Some(Running::Building {
            build: Build::start(steps, self.bundle()),
            actions,
        });
        Ok(())
    }

    /// Goes on with what runs; returns the result of the call that
    /// asked for it once it is done.
    pub fn poll(&mut self, start: &mut dyn Start) -> Option<Value> {
        match self.running.take()? {
            Running::Building { build, actions } => {
                let Some(built) = build.poll() else {
                    self.running = Some(Running::Building { build, actions });
                    return None;
                };
                let Some(bundle) = built.bundle.clone() else {
                    return Some(tools::result(&steps_text(&built.steps), true));
                };
                match self.start_trial(start, &bundle, actions) {
                    Ok(trial) => {
                        self.running = Some(Running::Trying {
                            trial: Box::new(trial),
                            steps: built.steps,
                        });
                        None
                    }
                    Err(error) => Some(tools::result(
                        &format!(
                            "{}\nThe app could not be started: {error}",
                            steps_text(&built.steps)
                        ),
                        true,
                    )),
                }
            }
            Running::Trying { mut trial, steps } => {
                let Some(report) = trial.poll() else {
                    self.running = Some(Running::Trying { trial, steps });
                    return None;
                };
                trial.stop();
                if report.running {
                    self.tried = Some(self.revision);
                }
                Some(tools::result(
                    &report_text(&steps, &report),
                    !report.running,
                ))
            }
        }
    }

    fn start_trial(
        &self,
        start: &mut dyn Start,
        bundle: &Path,
        actions: Vec<Action>,
    ) -> io::Result<Trial> {
        let entry = RegisteredApp {
            name: "Trial",
            face: Face::Glyph("T"),
            color: 0,
            program: "generated-trial",
            kind: Kind::Generated {
                bundle: self.trial_bundle,
            },
            repository: GENERATED,
            folder: None,
            permissions: PERMISSIONS,
            keeps_running: false,
        };
        debug_assert_eq!(Path::new(self.trial_bundle), bundle);
        let started = start.start(&entry)?;
        Ok(Trial::start(
            started.app,
            started.system,
            started.log,
            self.size,
            actions,
        ))
    }
}

fn steps_text(steps: &[StepResult]) -> String {
    let mut text = String::new();
    for step in steps {
        let verdict = if step.ok { "succeeded" } else { "failed" };
        text.push_str(&format!("{} {verdict}.\n", step.name));
        if !step.ok || !step.output.trim().is_empty() && step.name == "tsc" {
            text.push_str(step.output.trim_end());
            text.push('\n');
        }
    }
    text
}

fn report_text(steps: &[StepResult], report: &Report) -> String {
    let mut text = steps_text(steps);
    if report.running {
        text.push_str("The app started and ran.\n");
    } else {
        text.push_str("The app ended by itself, or was stopped: it must keep running.\n");
    }
    if report.log.trim().is_empty() {
        text.push_str("It wrote nothing to its standard error.\n\n");
    } else {
        text.push_str(&format!(
            "Its standard error:\n{}\n\n",
            report.log.trim_end()
        ));
    }
    text.push_str(&report.text);
    text
}

/// The result of `tools/call` that the service gives once the app is on
/// the home screen.
pub fn finished_result(spec: &AppSpec, replaced: bool) -> Value {
    let verb = if replaced { "replaced" } else { "put" };
    tools::result(
        &format!(
            "{} is {verb} on the home screen. Tell the user in one short sentence, and stop.",
            spec.name
        ),
        false,
    )
}

/// The JSON-RPC response to request `id` with `result`.
pub fn response(id: &Value, result: Value) -> Vec<u8> {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
        .to_string()
        .into_bytes()
}

#[cfg(test)]
mod tests;
