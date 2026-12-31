//! The WebSocket at `/ws` end to end, over TCP: a launcher service for each
//! connection, which a script stands in for, the messages passed both
//! ways, the session's pictures, and what is left once either side goes.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{self, Message, client::IntoClientRequest};

use super::*;
use crate::disk_cache::tests::TempDir;

/// How long a test waits for what takes milliseconds, such as a process
/// to exit: generous, so that a loaded machine does not fail it.
const PATIENCE: Duration = Duration::from_secs(10);

/// A launcher that writes its process ID and the session's directory to
/// `out`, then runs `then`, in `dir`.
fn launcher(dir: &Path, then: &str) -> (PathBuf, PathBuf) {
    let out = dir.join("launcher.out");
    let program = dir.join("launcher.sh");
    let files = wireos_launcher::net::SESSION_FILES_VARIABLE;
    let script = format!(
        "#!/bin/sh\necho $$ \"${files}\" > {out}.tmp && mv {out}.tmp {out}\n{then}\n",
        out = out.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    (program, out)
}

/// A server of `/ws` alone that starts `program` for each connection, and
/// its address.
async fn serve(program: PathBuf, parent: &Path) -> SocketAddr {
    let app = Router::new()
        .route("/ws", get(upgrade))
        .with_state(Arc::new(Launchers {
            program,
            files: Some(session_files::SessionFiles::new(parent).unwrap()),
            cgroups: None,
            started: AtomicU64::new(0),
            connections: connections::Connections::default(),
        }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

type Socket = tokio_tungstenite::WebSocketStream<TcpStream>;

async fn connect(address: SocketAddr, origin: Option<&str>) -> Result<Socket, tungstenite::Error> {
    let mut request = format!("ws://{address}/ws").into_client_request().unwrap();
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert(header::ORIGIN, origin.parse().unwrap());
    }
    let stream = TcpStream::connect(address).await.unwrap();
    tokio_tungstenite::client_async(request, stream)
        .await
        .map(|(socket, _)| socket)
}

/// Waits until `done` holds, and fails if it does not within [`PATIENCE`].
async fn eventually(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The process ID and the session's directory the launcher wrote.
async fn started(out: &Path) -> (u32, PathBuf) {
    eventually("the launcher started", || out.exists()).await;
    let text = fs::read_to_string(out).unwrap();
    let (pid, dir) = text.trim_end().split_once(' ').unwrap();
    (pid.parse().unwrap(), PathBuf::from(dir))
}

fn running(pid: u32) -> bool {
    // A zombie has exited; only its entry is left until it is reaped.
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| !stat.rsplit(") ").next().unwrap_or("").starts_with('Z'))
}

#[tokio::test]
async fn messages_pass_both_ways_and_closing_ends_the_launcher_and_its_pictures() {
    let temp = TempDir::new();
    // Writes back what it reads, which the relay frames and unframes.
    let (program, out) = launcher(&temp.0, "exec cat <&0 >&0");
    let address = serve(program, &temp.0).await;
    let mut socket = connect(address, None).await.unwrap();
    let (pid, session) = started(&out).await;
    assert!(session.is_dir(), "{}", session.display());

    for message in [&b"hello"[..], &[0; 70_000], b""] {
        socket
            .send(Message::binary(message.to_vec()))
            .await
            .unwrap();
        let echoed = socket.next().await.unwrap().unwrap();
        assert_eq!(echoed.into_data().as_ref(), message);
    }
    // Text is not part of the protocol, and is not passed on.
    socket.send(Message::text("ignored")).await.unwrap();
    socket.send(Message::binary(&b"after"[..])).await.unwrap();
    let echoed = socket.next().await.unwrap().unwrap();
    assert_eq!(echoed.into_data().as_ref(), b"after");

    socket.close(None).await.unwrap();
    eventually("the launcher was stopped", || !running(pid)).await;
    eventually("the session's pictures were removed", || !session.exists()).await;
}

#[tokio::test]
async fn a_launcher_that_exits_closes_the_websocket() {
    let temp = TempDir::new();
    let (program, out) = launcher(&temp.0, "exit 0");
    let address = serve(program, &temp.0).await;
    let mut socket = connect(address, None).await.unwrap();
    let (_, session) = started(&out).await;
    let end = tokio::time::timeout(PATIENCE, async {
        while let Some(Ok(message)) = socket.next().await {
            if message.is_close() {
                break;
            }
        }
    });
    end.await.expect("the WebSocket closed");
    eventually("the session's pictures were removed", || !session.exists()).await;
}

#[tokio::test]
async fn another_sites_page_is_refused_before_a_launcher_starts() {
    let temp = TempDir::new();
    let (program, out) = launcher(&temp.0, "exec cat <&0 >&0");
    let address = serve(program, &temp.0).await;
    for origin in ["https://attacker.example", "null"] {
        match connect(address, Some(origin)).await {
            Err(tungstenite::Error::Http(response)) => {
                assert_eq!(response.status(), StatusCode::FORBIDDEN, "{origin}");
            }
            other => panic!("{origin}: {other:?}"),
        }
    }
    assert!(!out.exists(), "no launcher was started");
    // The page of the server itself is let through.
    let own = format!("http://{address}");
    let socket = connect(address, Some(&own)).await.unwrap();
    started(&out).await;
    drop(socket);
}

#[tokio::test]
async fn a_launcher_that_cannot_start_is_a_service_unavailable() {
    let temp = TempDir::new();
    let address = serve(temp.0.join("no-such-launcher"), &temp.0).await;
    match connect(address, None).await {
        Err(tungstenite::Error::Http(response)) => {
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        }
        other => panic!("{other:?}"),
    }
}
