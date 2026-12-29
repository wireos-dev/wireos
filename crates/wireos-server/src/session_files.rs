//! The pictures an app fetched through the system (design decision 35),
//! served on this origin, since a display downloads pictures only from
//! the origin its session came from (ViewWire's design decision 9). Each connection
//! has a directory of its own, named by a random token, which the
//! launcher service's fetcher writes PNG files to and which is removed
//! when the connection ends. Only a name such as `12.png` is served, of
//! a session that runs, and only a regular file that is a PNG.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

/// The largest file served: a re-encoded picture of 4096 by 4096.
const MAX_FILE: u64 = 80 << 20;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The directories of the sessions that run, by token.
#[derive(Clone)]
pub struct SessionFiles {
    root: PathBuf,
    sessions: Arc<Mutex<HashMap<String, PathBuf>>>,
}

/// One connection's directory, removed when this is dropped.
pub struct Session {
    files: SessionFiles,
    token: String,
    pub dir: PathBuf,
}

impl Session {
    /// The path the session's files are served at.
    pub fn url(&self) -> String {
        format!("/session/{}", self.token)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.files.lock().remove(&self.token);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn random_token() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

impl SessionFiles {
    /// Keeps the sessions' directories in a new directory under `parent`,
    /// which only this user can enter.
    pub fn new(parent: &Path) -> io::Result<SessionFiles> {
        let root = parent.join(format!("wireos-sessions-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        Ok(SessionFiles {
            root,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, PathBuf>> {
        self.sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A directory for a new connection.
    pub fn create(&self) -> io::Result<Session> {
        let token = random_token()?;
        let dir = self.root.join(&token);
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        self.lock().insert(token.clone(), dir.clone());
        Ok(Session {
            files: self.clone(),
            token,
            dir,
        })
    }

    pub fn routes(&self) -> Router {
        Router::new()
            .route("/session/{token}/{name}", get(serve))
            .with_state(self.clone())
    }

    /// The bytes of `name` in the session of `token`, if it is served.
    fn read(&self, token: &str, name: &str) -> Option<Vec<u8>> {
        let digits = name.strip_suffix(".png")?;
        if digits.is_empty() || digits.len() > 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let dir = self.lock().get(token)?.clone();
        let mut file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(dir.join(name))
            .ok()?;
        let metadata = file.metadata().ok()?;
        if !metadata.is_file() || metadata.len() > MAX_FILE {
            return None;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        bytes.starts_with(PNG_MAGIC).then_some(bytes)
    }
}

async fn serve(
    State(files): State<SessionFiles>,
    UrlPath((token, name)): UrlPath<(String, String)>,
) -> Response {
    let read = tokio::task::spawn_blocking(move || files.read(&token, &name)).await;
    match read {
        Ok(Some(bytes)) => (
            [
                (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
                (
                    header::X_CONTENT_TYPE_OPTIONS,
                    HeaderValue::from_static("nosniff"),
                ),
            ],
            bytes,
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> (SessionFiles, PathBuf) {
        let parent =
            std::env::temp_dir().join(format!("wireos-session-test-{}", random_token().unwrap()));
        fs::create_dir(&parent).unwrap();
        (SessionFiles::new(&parent).unwrap(), parent)
    }

    #[test]
    fn a_png_of_a_running_session_is_served_and_nothing_else() {
        let (files, parent) = files();
        let session = files.create().unwrap();
        let token = session.url().trim_start_matches("/session/").to_owned();
        fs::write(session.dir.join("1.png"), b"\x89PNG\r\n\x1a\nrest").unwrap();
        fs::write(session.dir.join("2.png"), b"<html>").unwrap();
        fs::write(session.dir.join("notes.txt"), b"x").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", session.dir.join("3.png")).unwrap();
        assert!(files.read(&token, "1.png").is_some());
        for name in ["2.png", "notes.txt", "3.png", "../1.png", "1.PNG", ".1.png"] {
            assert!(files.read(&token, name).is_none(), "{name}");
        }
        assert!(files.read("0123", "1.png").is_none());
        // When the connection ends, its pictures go.
        let dir = session.dir.clone();
        drop(session);
        assert!(!dir.exists());
        assert!(files.read(&token, "1.png").is_none());
        fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn tokens_are_long_and_differ() {
        let (files, parent) = files();
        let one = files.create().unwrap();
        let two = files.create().unwrap();
        assert_ne!(one.url(), two.url());
        assert_eq!(one.url().len(), "/session/".len() + 32);
        drop((one, two));
        fs::remove_dir_all(parent).unwrap();
    }
}
