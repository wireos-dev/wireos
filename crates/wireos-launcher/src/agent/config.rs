//! The settings of the model: one TOML file with the OpenRouter key,
//! `api_key`, and where OpenRouter is, `base_url`, if not at its own
//! address (design decision 34). Which model to ask is not here but a
//! setting of the system's, which the user chooses in the Settings app
//! (design decision 36); a `model` or `generator_model` line left in an
//! older file is ignored, and the log says so.
//!
//! The file is the one [`MODEL_CONFIG_VARIABLE`] names: a checkout's
//! `.config/openrouter.toml`, which `start-world.sh` names, or the copy
//! that systemd puts in the service's credentials directory. It is
//! refused unless this process's user owns it and no one else can read
//! or write it; the system then runs without a model. Nothing here says
//! the key: not an error, not the log, not `Debug`.

use std::fs::File;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The variable that names the file.
pub const MODEL_CONFIG_VARIABLE: &str = "WIREOS_MODEL_CONFIG";

/// The variable that turns the agent's trace on, with `1`: each request
/// to the model and its response, and each call of a tool and its
/// result, in the log. For development only: the trace holds the
/// user's prompts and the apps' data.
pub const TRACE_VARIABLE: &str = "WIREOS_AGENT_TRACE";

/// The variable that turns off, with `0`, the nudge to write: a round of
/// writing an app that has reasoned past two thirds of its cap with
/// nothing written is ended there, and the model told to write. It is on
/// by default, the owner decided on 2026-12-31, after it took a third
/// fewer rounds and less time with no app lost
/// (docs/experiments/write-nudge.md); `0` is for comparing without it.
pub const WRITE_NUDGE_VARIABLE: &str = "WIREOS_AGENT_WRITE_NUDGE";

/// The variable that names the model to ask, for the field under an app
/// and for writing apps alike, in place of the system's setting: for
/// experiments, such as a run of the agent's CUJs or of generated apps
/// with a model that is not yet among the setting's choices.
pub const OPENROUTER_MODEL_VARIABLE: &str = "WIREOS_OPENROUTER_MODEL";

/// The keys an older file had, which are read no more: the model is
/// chosen in the Settings app.
const IGNORED_KEYS: [&str; 2] = ["model", "generator_model"];

/// The longest file that is read: one of three keys is a few hundred
/// bytes.
const MAX_LENGTH: u64 = 16 * 1024;

/// The longest key and model ID that are taken.
const MAX_KEY_LENGTH: usize = 512;
const MAX_MODEL_LENGTH: usize = 128;

/// The OpenRouter key: kept, passed to the agent, and never shown.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// `text` as a key, if it is one: 1 to 512 printable ASCII bytes,
    /// with no space. Why it is not never quotes it.
    pub fn new(text: &str) -> Result<ApiKey, String> {
        let text = text.trim();
        if text.is_empty()
            || text.len() > MAX_KEY_LENGTH
            || !text.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(
                "not an API key: 1 to 512 printable ASCII characters, with no space".to_owned(),
            );
        }
        Ok(ApiKey(text.to_owned()))
    }

    /// The key itself, to pass to the agent and nowhere else.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ApiKey({} bytes)", self.0.len())
    }
}

/// What the file says, and the variables of experiments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelConfig {
    pub api_key: ApiKey,
    /// Where OpenRouter's API is, if not at `https://openrouter.ai/api/v1`:
    /// for a test's fake server, or another server of the same API.
    pub base_url: Option<String>,
    /// Whether the agent writes its trace to the log: from
    /// [`TRACE_VARIABLE`], not from the file.
    pub trace: bool,
    /// Whether the agent ends a long round of writing an app and tells
    /// the model to write: from [`WRITE_NUDGE_VARIABLE`].
    pub write_nudge: bool,
    /// The model to ask in place of the system's setting, OpenRouter's
    /// ID such as `anthropic/claude-sonnet-5.6`: from
    /// [`OPENROUTER_MODEL_VARIABLE`].
    pub model: Option<String>,
    /// The keys of [`IGNORED_KEYS`] that the file has.
    pub ignored: Vec<&'static str>,
}

impl ModelConfig {
    /// The settings in the file [`MODEL_CONFIG_VARIABLE`] names, if it
    /// names one that may be used. Why there is no model is written to
    /// the log.
    pub fn from_env() -> Option<ModelConfig> {
        let Some(path) = std::env::var_os(MODEL_CONFIG_VARIABLE) else {
            eprintln!(
                "no OpenRouter API key: {MODEL_CONFIG_VARIABLE} is not set, so the prompt \
                 field and AI-generated apps are off"
            );
            return None;
        };
        let path = Path::new(&path);
        match ModelConfig::read(path) {
            Ok(mut config) => {
                eprintln!("the key of the model from {}", path.display());
                for key in &config.ignored {
                    eprintln!("{}", ignored_note(key, path));
                }
                config.model = model_from(OPENROUTER_MODEL_VARIABLE);
                if let Some(model) = &config.model {
                    eprintln!(
                        "{OPENROUTER_MODEL_VARIABLE}: model {model}, in place of the setting"
                    );
                }
                config.trace = std::env::var_os(TRACE_VARIABLE).is_some_and(|value| value == "1");
                if config.trace {
                    eprintln!(
                        "{TRACE_VARIABLE}=1: the agent writes the prompts, the model's \
                         answers, and what the tools return to the log"
                    );
                }
                config.write_nudge =
                    !std::env::var_os(WRITE_NUDGE_VARIABLE).is_some_and(|value| value == "0");
                if !config.write_nudge {
                    eprintln!(
                        "{WRITE_NUDGE_VARIABLE}=0: a long round of writing an app is not \
                         ended to tell the model to write"
                    );
                }
                Some(config)
            }
            Err(why) => {
                eprintln!(
                    "no OpenRouter API key: {}: {why}, so the prompt field and \
                     AI-generated apps are off",
                    path.display()
                );
                None
            }
        }
    }

    /// Reads the file at `path`, which this process's user must own
    /// and which must be readable by that user alone.
    pub fn read(path: &Path) -> Result<ModelConfig, String> {
        let file = File::open(path).map_err(|error| error.to_string())?;
        // The file that was opened, not the path, which could change.
        let metadata = file.metadata().map_err(|error| error.to_string())?;
        if !metadata.is_file() {
            return Err("not a regular file".to_owned());
        }
        // A credential that systemd passed, with LoadCredential=, is
        // private to the service already: systemd keeps it in a
        // directory of the service's own that only it can read, owned by
        // root and given to the service's user with an ACL, which the mode
        // would show as readable by the group.
        if !credential(path, std::env::var_os("CREDENTIALS_DIRECTORY").as_deref()) {
            // SAFETY: `geteuid` takes nothing and cannot fail.
            let me = unsafe { libc::geteuid() };
            private(metadata.uid(), metadata.mode(), me)?;
        }
        if metadata.len() > MAX_LENGTH {
            return Err("too long".to_owned());
        }
        let mut text = String::new();
        file.take(MAX_LENGTH)
            .read_to_string(&mut text)
            .map_err(|_| "not UTF-8".to_owned())?;
        ModelConfig::parse(&text)
    }

    /// The settings that `text`, the file's TOML, says. An error never
    /// quotes the file, which holds the key.
    pub fn parse(text: &str) -> Result<ModelConfig, String> {
        let table: toml::Table = text.parse().map_err(|error: toml::de::Error| {
            let line = error
                .span()
                .map(|span| text[..span.start.min(text.len())].lines().count().max(1));
            match line {
                Some(line) => format!("not TOML, at line {line}"),
                None => "not TOML".to_owned(),
            }
        })?;
        if let Some(key) = table.keys().find(|key| {
            !matches!(key.as_str(), "api_key" | "base_url") && !IGNORED_KEYS.contains(&key.as_str())
        }) {
            return Err(format!("unknown key {key}: api_key and base_url are known"));
        }
        let ignored = IGNORED_KEYS
            .into_iter()
            .filter(|key| table.contains_key(*key))
            .collect();
        let text_of = |key: &str| match table.get(key) {
            None => Ok(None),
            Some(toml::Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(format!("{key} is not a string")),
        };
        let api_key = text_of("api_key")?.ok_or("no api_key in it")?;
        if api_key.trim() != api_key {
            return Err("api_key is not a key".to_owned());
        }
        let api_key = ApiKey::new(&api_key).map_err(|_| "api_key is not a key".to_owned())?;
        let base_url = text_of("base_url")?;
        if let Some(url) = &base_url {
            let scheme_ok = url.starts_with("https://") || url.starts_with("http://");
            if !scheme_ok || url.len() > 256 || !url.bytes().all(|byte| byte.is_ascii_graphic()) {
                return Err("base_url is not an http or https URL".to_owned());
            }
        }
        Ok(ModelConfig {
            api_key,
            base_url,
            trace: false,
            write_nudge: true,
            model: None,
            ignored,
        })
    }
}

impl ModelConfig {
    /// The settings that the agent of a connection starts with when the
    /// user gave their own key, `key`: the server's, `server`, with the
    /// key replaced, so that `base_url` and the variables of experiments
    /// still hold; or the key alone, on a server that has none.
    pub fn with_key(server: Option<&ModelConfig>, key: &ApiKey) -> ModelConfig {
        match server {
            Some(server) => ModelConfig {
                api_key: key.clone(),
                ..server.clone()
            },
            None => ModelConfig {
                api_key: key.clone(),
                base_url: None,
                trace: false,
                write_nudge: true,
                model: None,
                ignored: Vec::new(),
            },
        }
    }
}

/// What the log says of `key`, in the file at `path`, which is ignored.
fn ignored_note(key: &str, path: &Path) -> String {
    format!(
        "{key} in {} is ignored: the model is chosen in the Settings app, under System",
        path.display()
    )
}

/// The model's ID that the variable `name` holds, if it holds one; one
/// that is not an ID is said in the log, and ignored.
fn model_from(name: &str) -> Option<String> {
    let value = std::env::var_os(name)?;
    let model = value.to_str().filter(|model| model_ok(model));
    if model.is_none() {
        eprintln!("{name} is not a model's ID: ignored");
    }
    model.map(str::to_owned)
}

/// Whether `model` is a model's ID as OpenRouter writes them.
fn model_ok(model: &str) -> bool {
    let byte_ok = |byte: u8| byte.is_ascii_alphanumeric() || b"._:/-~".contains(&byte);
    !model.is_empty() && model.len() <= MAX_MODEL_LENGTH && model.bytes().all(byte_ok)
}

/// Whether a file owned by `owner`, with `mode`, may hold the key for
/// the user `me`: it must be that user's, and no one else may read or
/// write it, as with mode 600 or 400.
/// Whether `path` is a file in `credentials`, the directory where
/// systemd put the service's credentials.
fn credential(path: &Path, credentials: Option<&std::ffi::OsStr>) -> bool {
    credentials.is_some_and(|directory| {
        !directory.is_empty() && path.parent() == Some(Path::new(directory))
    })
}

fn private(owner: u32, mode: u32, me: u32) -> Result<(), String> {
    if owner != me {
        return Err(format!("owned by the user {owner}, not by this one, {me}"));
    }
    if mode & 0o077 != 0 {
        return Err(format!(
            "others can read it, mode {:o}: make it chmod 600",
            mode & 0o777
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const KEY: &str = "sk-or-v1-test-0123456789";

    fn written(test: &str, text: &str, mode: u32) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("wireos-model-{}-{test}.toml", std::process::id()));
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    #[test]
    fn a_private_file_gives_the_key() {
        let text = format!("# mine\napi_key = \"{KEY}\"\n");
        let path = written("private", &text, 0o600);
        let config = ModelConfig::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(config.api_key.expose(), KEY);
        assert_eq!(config.base_url, None);
        assert_eq!(config.model, None);
        assert!(config.ignored.is_empty());
        // The nudge to write is on unless WIREOS_AGENT_WRITE_NUDGE=0.
        assert!(config.write_nudge);
    }

    #[test]
    fn a_file_others_can_read_is_refused() {
        let text = format!("api_key = \"{KEY}\"\n");
        for mode in [0o644, 0o640, 0o604, 0o620] {
            let path = written(&format!("open-{mode:o}"), &text, mode);
            let error = ModelConfig::read(&path).unwrap_err();
            std::fs::remove_file(&path).unwrap();
            assert!(error.contains("others can read it"), "{error}");
            assert!(!error.contains(KEY));
        }
        let path = written("read-only", &text, 0o400);
        assert!(ModelConfig::read(&path).is_ok());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_file_of_another_user_is_refused() {
        assert!(private(1000, 0o100600, 1000).is_ok());
        let error = private(0, 0o100600, 1000).unwrap_err();
        assert!(error.contains("owned by the user 0"), "{error}");
        assert!(private(1000, 0o100660, 1000).is_err());
    }

    #[test]
    fn what_is_not_a_file_of_settings_is_refused_without_quoting_it() {
        let cases = [
            (format!("api_key = \"{KEY}"), "not TOML, at line 1"),
            (
                format!("base_url = \"http://x\"\napi_key = {KEY}"),
                "not TOML, at line 2",
            ),
            ("model = \"a/b\"".to_owned(), "no api_key in it"),
            (format!("api_key = \"{KEY} x\""), "api_key is not a key"),
            (format!("api_key = \"{KEY}\"\nkey = 1"), "unknown key key"),
            (
                format!("api_key = \"{KEY}\"\nbase_url = \"file:///\""),
                "base_url is not",
            ),
        ];
        for (text, expected) in cases {
            let error = ModelConfig::parse(&text).unwrap_err();
            assert!(error.contains(expected), "{text:?}: {error}");
            assert!(!error.contains(KEY), "{error}");
        }
    }

    #[test]
    fn the_key_is_not_shown_in_debug() {
        let text = format!("api_key = \"{KEY}\"\nbase_url = \"http://127.0.0.1:9/api/v1\"");
        let config = ModelConfig::parse(&text).unwrap();
        assert_eq!(
            config.base_url.as_deref(),
            Some("http://127.0.0.1:9/api/v1")
        );
        let shown = format!("{config:?}");
        assert!(!shown.contains(KEY), "{shown}");
        assert!(shown.contains("ApiKey(24 bytes)"), "{shown}");
    }

    #[test]
    fn a_credential_of_systemd_is_taken_as_private() {
        let directory = std::ffi::OsStr::new("/run/credentials/wireos.service");
        let file = Path::new("/run/credentials/wireos.service/openrouter.toml");
        assert!(credential(file, Some(directory)));
        assert!(!credential(
            Path::new("/tmp/openrouter.toml"),
            Some(directory)
        ));
        assert!(!credential(
            Path::new("/run/credentials/wireos.service/a/openrouter.toml"),
            Some(directory)
        ));
        assert!(!credential(file, None));
        assert!(!credential(
            Path::new("openrouter.toml"),
            Some(std::ffi::OsStr::new(""))
        ));
    }

    #[test]
    fn a_model_left_in_an_older_file_is_ignored_and_said() {
        let text = format!(
            "api_key = \"{KEY}\"\nmodel = \"deepseek/deepseek-v4.1-flash-1214\"\n\
             generator_model = 1\n"
        );
        let config = ModelConfig::parse(&text).unwrap();
        assert_eq!(config.ignored, ["model", "generator_model"]);
        assert_eq!(config.model, None);
        let note = ignored_note("model", Path::new("/a/openrouter.toml"));
        assert_eq!(
            note,
            "model in /a/openrouter.toml is ignored: \
             the model is chosen in the Settings app, under System"
        );
    }

    #[test]
    fn a_users_key_is_checked_and_replaces_the_servers_alone() {
        assert!(ApiKey::new("").is_err());
        assert!(ApiKey::new("sk or").is_err());
        assert!(ApiKey::new(&"k".repeat(513)).is_err());
        let error = ApiKey::new("sk-é").unwrap_err();
        assert!(!error.contains("sk-"), "{error}");
        let mine = ApiKey::new(" sk-or-v1-mine\n").unwrap();
        assert_eq!(mine.expose(), "sk-or-v1-mine");
        let server = ModelConfig {
            trace: true,
            write_nudge: true,
            ..ModelConfig::parse(&format!(
                "api_key = \"{KEY}\"\nbase_url = \"http://127.0.0.1:9/api/v1\""
            ))
            .unwrap()
        };
        let config = ModelConfig::with_key(Some(&server), &mine);
        assert_eq!(config.api_key.expose(), "sk-or-v1-mine");
        assert_eq!(config.base_url, server.base_url);
        assert!(config.trace);
        assert!(config.write_nudge);
        let alone = ModelConfig::with_key(None, &mine);
        assert_eq!(alone.api_key, mine);
        assert_eq!(alone.base_url, None);
    }

    #[test]
    fn a_missing_file_is_said() {
        let error = ModelConfig::read(Path::new("/nonexistent/openrouter.toml")).unwrap_err();
        assert!(error.contains("No such file"), "{error}");
    }
}
