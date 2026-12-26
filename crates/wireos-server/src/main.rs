//! The WireOS server.
//!
//! Serves the web display's files and, on the same port, a WebSocket at
//! `/ws`. Each WebSocket connection gets a launcher process of its own,
//! which the server only passes messages to and from; see [`relay`]. The
//! launcher's background photo is published elsewhere, and is downloaded
//! and served by [`remote_images`].

mod origin;
mod relay;
mod remote_images;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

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

const USAGE: &str = "\
Usage: wireos-server [--listen ADDRESS] [--web-dir PATH] [--launcher PATH]

  --listen ADDRESS   Address and port to listen on (default 0.0.0.0:8080)
  --web-dir PATH     Directory with ViewWire's web display: index.html and
                     pkg/ (default web)
  --launcher PATH    The launcher's program (default wireos-launcher in
                     the directory of this program)

Open / for the launcher, which opens the apps.";

struct Config {
    listen: SocketAddr,
    web_dir: PathBuf,
    launcher: PathBuf,
}

impl Config {
    fn from_args() -> Result<Config, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut config = Config {
            listen: SocketAddr::from(([0, 0, 0, 0], 8080)),
            web_dir: PathBuf::from("web"),
            launcher: program.with_file_name("wireos-launcher"),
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
    let remote_images = RemoteImages::new(IMAGES);
    remote_images.prefetch(IMAGES);
    let app = Router::new()
        .route("/ws", get(upgrade))
        .with_state(Arc::new(config.launcher.clone()))
        .merge(remote_images.routes(IMAGES))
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

async fn upgrade(
    State(launcher): State<Arc<PathBuf>>,
    headers: HeaderMap,
    socket: WebSocketUpgrade,
) -> Response {
    if !origin::allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    // A launcher for this connection alone.
    match Process::spawn(&mut Command::new(&*launcher)) {
        Ok(launcher) => socket.on_upgrade(|socket| relay::run(socket, launcher)),
        Err(error) => {
            eprintln!("cannot start {}: {error}", launcher.display());
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}
