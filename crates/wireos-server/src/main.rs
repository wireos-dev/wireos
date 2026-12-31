//! The WireOS server.
//!
//! Serves the web display's files and, on the same port, a WebSocket at
//! `/ws`. Each WebSocket connection gets a launcher process of its own,
//! which the server only passes messages to and from; see [`relay`]. The
//! launcher's background photo is published elsewhere, and is downloaded,
//! kept in the [`disk_cache`], and served by [`remote_images`]. The
//! display's page is served with the system's title by [`page`].

mod connections;
mod disk_cache;
mod origin;
mod page;
mod relay;
mod remote_images;
mod session_files;
#[cfg(test)]
mod upgrade_tests;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::Router;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use relay::Process;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeader;

use remote_images::{IMAGES, RemoteImages};
use wireos_launcher::{Cgroups, Limits};

const USAGE: &str = "\
Usage: wireos-server [--listen ADDRESS] [--web-dir PATH] [--launcher PATH]
                     [--cache-dir PATH]

  --listen ADDRESS   Address and port to listen on (default 0.0.0.0:8080)
  --web-dir PATH     Directory with ViewWire's web display: index.html and
                     pkg/ (default web)
  --launcher PATH    The launcher's program (default wireos-launcher in
                     the directory of this program)
  --cache-dir PATH   Where the background photo is kept between starts,
                     made if it is not there (default $CACHE_DIRECTORY,
                     which systemd's CacheDirectory= sets); the server
                     does not start without a usable one

Open / for the launcher, which opens the apps.

Each launcher service, and each app it starts, runs in a cgroup of its
own beneath the cgroup this server is started in, which must be
delegated to it, as with

  systemd-run --user --scope -p Delegate=yes wireos-server ...

Each app has limits of memory, tasks, and CPU time there. Without such
a cgroup the server does not start, unless WIREOS_LIMITS=none says to
run apps without limits.";

/// How a launcher service is started for each connection.
struct Launchers {
    program: PathBuf,
    /// The directories of the sessions' fetched pictures.
    files: Option<session_files::SessionFiles>,
    /// Where each gets a cgroup of its own, unless apps run without
    /// limits.
    cgroups: Option<Cgroups>,
    /// The number of the last one started.
    started: AtomicU64,
    /// How many are connected now.
    connections: connections::Connections,
}

struct Config {
    listen: SocketAddr,
    web_dir: PathBuf,
    launcher: PathBuf,
    cache_dir: Option<PathBuf>,
}

impl Config {
    fn from_args() -> Result<Config, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut config = Config {
            listen: SocketAddr::from(([0, 0, 0, 0], 8080)),
            web_dir: PathBuf::from("web"),
            launcher: program.with_file_name("wireos-launcher"),
            // systemd sets it to the CacheDirectory= of the unit.
            cache_dir: std::env::var_os("CACHE_DIRECTORY")
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from),
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value"));
            match arg.as_str() {
                "--listen" => {
                    let value = value()?;
                    config.listen = value
                        .parse()
                        .map_err(|e| format!("invalid address {value}: {e}"))?;
                }
                "--web-dir" => config.web_dir = PathBuf::from(value()?),
                "--launcher" => config.launcher = PathBuf::from(value()?),
                "--cache-dir" => config.cache_dir = Some(PathBuf::from(value()?)),
                "-h" | "--help" => {
                    println!("{USAGE}");
                    std::process::exit(0);
                }
                other => return Err(format!("unknown argument {other}\n\n{USAGE}")),
            }
        }
        Ok(config)
    }
}

#[tokio::main]
async fn main() {
    let config = match Config::from_args() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    // Before listening: on a kernel that cannot start a launcher service
    // as it must be started, say so once and stop.
    if let Err(error) = wireos_launcher::check_kernel() {
        eprintln!("wireos-server: {error}");
        std::process::exit(1);
    }
    // Before anything is started too: without a delegated cgroup, the
    // apps could not be limited, which is said once, here.
    let cgroups = match Limits::from_env().and_then(|limits| match limits {
        Limits::Cgroup => Cgroups::take("server").map(Some),
        Limits::None => Ok(None),
    }) {
        Ok(cgroups) => cgroups,
        Err(error) => {
            eprintln!("wireos-server: {error}");
            std::process::exit(1);
        }
    };
    if cgroups.is_none() {
        let variable = wireos_launcher::LIMITS_VARIABLE;
        let why = match std::env::var_os(variable) {
            Some(_) => format!("as {variable}=none says"),
            None => "since this system has no cgroups".to_owned(),
        };
        eprintln!("warning: apps run without resource limits, {why}");
    }
    if !config.web_dir.join("pkg").is_dir() {
        eprintln!(
            "warning: {} has no pkg/ directory; build ViewWire's web display first",
            config.web_dir.display()
        );
    }

    // During development the display is rebuilt often, so the browser must
    // not serve stale files from its cache. Remote images may be cached.
    let static_files = SetResponseHeader::overriding(
        ServeDir::new(&config.web_dir),
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );
    let parent = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let files = match session_files::SessionFiles::new(&parent) {
        Ok(files) => Some(files),
        Err(error) => {
            eprintln!("warning: apps cannot show pictures they fetch: {error}");
            None
        }
    };
    let cache = match open_cache(config.cache_dir.as_deref()) {
        Ok(cache) => cache,
        Err(error) => {
            eprintln!("cannot start: {error}");
            std::process::exit(1);
        }
    };
    let remote_images = RemoteImages::new(IMAGES, Some(cache));
    remote_images.prefetch(IMAGES);
    let app = Router::new()
        .route("/ws", get(upgrade))
        .with_state(Arc::new(Launchers {
            files: files.clone(),
            program: config.launcher.clone(),
            cgroups,
            started: AtomicU64::new(0),
            connections: connections::Connections::default(),
        }))
        .merge(remote_images.routes(IMAGES))
        .merge(
            files
                .as_ref()
                .map(session_files::SessionFiles::routes)
                .unwrap_or_default(),
        )
        .merge(
            Router::new()
                .route("/", get(page::serve))
                .route("/index.html", get(page::serve))
                .with_state(Arc::new(page::Page::new(
                    &config.web_dir,
                    wireos_launcher::service::demo_from_env(),
                ))),
        )
        .fallback_service(static_files);

    let listener = match tokio::net::TcpListener::bind(config.listen).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cannot listen on {}: {error}", config.listen);
            std::process::exit(1);
        }
    };
    println!(
        "Serving {} on http://{} (WebSocket at /ws)",
        config.web_dir.display(),
        config.listen
    );
    if let Err(error) = axum::serve(listener, app).await {
        eprintln!("server error: {error}");
        std::process::exit(1);
    }
}

/// The cache of the background photo, with what it no longer needs
/// removed. Without one the server does not start: a directory that
/// cannot be used is a mistake to fix, not a state to run in.
fn open_cache(dir: Option<&std::path::Path>) -> Result<disk_cache::DiskCache, String> {
    let dir = dir.ok_or("no cache directory: give --cache-dir, or set CACHE_DIRECTORY")?;
    let cache = disk_cache::DiskCache::open(dir).map_err(|error| {
        format!(
            "the cache directory {} cannot be used: {error}",
            dir.display()
        )
    })?;
    let pinned: Vec<&str> = IMAGES.iter().map(|image| image.sha256).collect();
    for name in cache.remove_stale(&pinned) {
        println!(
            "Removed {name}, which no image needs, from {}",
            dir.display()
        );
    }
    Ok(cache)
}

async fn upgrade(
    State(launchers): State<Arc<Launchers>>,
    headers: HeaderMap,
    socket: WebSocketUpgrade,
) -> Response {
    if !origin::allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    // A launcher for this connection alone, in a cgroup of its own.
    let program = &launchers.program;
    let started = launchers.started.fetch_add(1, Ordering::Relaxed) + 1;
    let cgroup = launchers
        .cgroups
        .as_ref()
        .map(|cgroups| cgroups.create(&format!("launcher-{started}")))
        .transpose();
    // The directory of the pictures its apps fetch, removed when the
    // connection ends.
    let session = launchers
        .files
        .as_ref()
        .and_then(|files| files.create().ok());
    let mut command = Command::new(program);
    if let Some(session) = &session {
        command
            .env(wireos_launcher::net::SESSION_FILES_VARIABLE, &session.dir)
            .env(wireos_launcher::net::SESSION_URL_VARIABLE, session.url());
    }
    match cgroup.and_then(|cgroup| Process::spawn_in(&mut command, cgroup)) {
        Ok(launcher) => {
            let (connection, open) = launchers.connections.open();
            eprintln!(
                "launcher {} started for a display; {}",
                launcher.id(),
                connections::describe(open)
            );
            socket.on_upgrade(|socket| async move {
                relay::run(socket, launcher).await;
                drop(session);
                eprintln!("{}", connections::describe(connection.close()));
            })
        }
        Err(error) => {
            eprintln!("cannot start {}: {error}", program.display());
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_needs_a_cache_directory() {
        assert!(open_cache(None).unwrap_err().contains("--cache-dir"));
    }

    #[test]
    fn a_cache_directory_that_cannot_be_used_is_an_error() {
        let file = std::env::temp_dir().join(format!("wireos-not-a-dir-{}", std::process::id()));
        std::fs::write(&file, b"").unwrap();
        let error = open_cache(Some(&file)).unwrap_err();
        std::fs::remove_file(&file).unwrap();
        assert!(error.contains("cannot be used"), "{error}");
    }
}
