//! One launcher process for each display that connects.
//!
//! The server does not run the launcher itself. For each WebSocket it
//! starts a launcher as a child process, with one end of a connected pair
//! of Unix domain sockets as the child's standard input, and passes
//! messages between the two without looking into them. Users are thereby
//! kept apart by the operating system: no process holds the state of two.
//! There is no login yet, so every connection counts as another user.

use std::io;
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use viewwire_sdk::stream::{Frames, frame};
use wireos_launcher::Cgroup;

/// How long a message may wait for the display to take it before the
/// session ends, so that a display that stops reading does not hold its
/// launcher forever.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a child may take to exit after its socket closed before it is
/// killed.
const EXIT_TIMEOUT: Duration = Duration::from_secs(2);

/// A child process speaking the protocol on its standard input.
pub struct Process {
    child: Child,
    stream: UnixStream,
    frames: Frames,
    /// The cgroup the child was started in. Everything left in it, the
    /// apps of the launcher service included, is killed once the child
    /// is gone.
    cgroup: Option<Cgroup>,
}

impl Process {
    /// Starts `command` with a socket as its standard input. The child
    /// has the descriptors 0, 1, and 2 and no other, whatever the server
    /// holds or was started with. Call it inside the Tokio runtime.
    #[cfg(test)]
    pub fn spawn(command: &mut Command) -> io::Result<Process> {
        Process::spawn_in(command, None)
    }

    /// Starts `command` like [`Process::spawn`], in `cgroup` if there is
    /// one, which goes with the process.
    pub fn spawn_in(command: &mut Command, cgroup: Option<Cgroup>) -> io::Result<Process> {
        let (ours, theirs) = std::os::unix::net::UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let stream = UnixStream::from_std(ours)?;
        if let Some(cgroup) = &cgroup {
            cgroup.place(command);
        }
        let child = wireos_launcher::only_standard_descriptors(command)
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .spawn()?;
        Ok(Process {
            child,
            stream,
            frames: Frames::new(),
            cgroup,
        })
    }

    /// Sends one message to the child.
    pub async fn send(&mut self, message: &[u8]) -> io::Result<()> {
        let bytes = frame(message).map_err(io::Error::other)?;
        self.stream.write_all(&bytes).await
    }

    /// The child's next message, or `None` once it has closed its socket.
    /// If the future is dropped before it is ready, no message is lost.
    pub async fn receive(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut buffer = [0; 16 * 1024];
        loop {
            if let Some(message) = self.frames.next_message().map_err(io::Error::other)? {
                return Ok(Some(message));
            }
            // Reading is all that waits here, and it either completes or
            // has taken nothing from the socket.
            let len = self.stream.read(&mut buffer).await?;
            if len == 0 {
                return Ok(None);
            }
            self.frames.push(&buffer[..len]);
        }
    }

    /// The child's process ID.
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Closes the socket, which tells the child to exit, and kills it if
    /// it has not within [`EXIT_TIMEOUT`]. Returns once the child is gone,
    /// with whether it had to be killed.
    pub async fn stop(self) -> bool {
        let Process {
            mut child,
            stream,
            cgroup,
            ..
        } = self;
        drop(stream);
        let reap = move || {
            // Dropping the cgroup at the end kills what is left in it.
            let _cgroup = cgroup;
            let deadline = std::time::Instant::now() + EXIT_TIMEOUT;
            while let Ok(None) = child.try_wait() {
                if std::time::Instant::now() >= deadline {
                    // Fails if the child has just exited, which is as good.
                    let _ = child.kill();
                    let _ = child.wait();
                    return true;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            false
        };
        tokio::task::spawn_blocking(reap).await.unwrap_or(false)
    }
}

/// Passes messages between a display and the launcher process started for
/// it, until either goes away.
pub async fn run(mut socket: WebSocket, mut launcher: Process) {
    let why = loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    if let Err(error) = launcher.send(&bytes).await {
                        break format!("it could not be sent to: {error}");
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => {
                    break "the display went away".to_owned();
                }
                Some(Ok(Message::Text(_) | Message::Ping(_) | Message::Pong(_))) => {}
            },
            message = launcher.receive() => match message {
                Ok(Some(bytes)) => {
                    let send = socket.send(Message::Binary(bytes.into()));
                    match tokio::time::timeout(SEND_TIMEOUT, send).await {
                        Ok(Ok(())) => {}
                        _ => break "the display did not take what it was sent".to_owned(),
                    }
                }
                Ok(None) => break "it exited".to_owned(),
                Err(error) => break format!("it could not be read from: {error}"),
            },
        }
    };
    let id = launcher.child.id();
    let killed = launcher.stop().await;
    let how = if killed { "killed" } else { "ended" };
    eprintln!("launcher {id} {how}: {why}");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A child that writes back whatever it reads from its socket.
    fn echo() -> Process {
        Process::spawn(Command::new("sh").args(["-c", "cat <&0 >&0"])).unwrap()
    }

    /// Whether process `pid` exists, on any Unix: `kill -0` sends no
    /// signal and only says whether the process is there.
    fn exists(pid: u32) -> bool {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    }

    #[tokio::test]
    async fn messages_travel_to_a_child_and_back() {
        let mut process = echo();
        let large = vec![7; 1024 * 1024];
        process.send(b"first").await.unwrap();
        assert_eq!(process.receive().await.unwrap().unwrap(), b"first");
        // Larger than the socket's buffer: the child must read while this
        // side still writes, so the two run together.
        let pid = process.child.id();
        let (mut reader, mut writer) = process.stream.into_split();
        let bytes = frame(&large).unwrap();
        let write = async { writer.write_all(&bytes).await.unwrap() };
        let read = async {
            let mut back = vec![0; bytes.len()];
            reader.read_exact(&mut back).await.unwrap();
            back
        };
        let ((), back) = tokio::join!(write, read);
        assert_eq!(back, bytes);
        assert!(exists(pid));
    }

    #[tokio::test]
    async fn a_child_that_exits_ends_its_messages() {
        let mut process = Process::spawn(&mut Command::new("true")).unwrap();
        assert_eq!(process.receive().await.unwrap(), None);
    }

    #[tokio::test]
    async fn stopping_closes_the_socket_and_waits_for_the_child() {
        // `cat` exits when its input closes.
        let process = echo();
        let pid = process.id();
        assert!(!process.stop().await, "it ended by itself");
        assert!(!exists(pid));

        // A child that ignores its input is killed.
        let process = Process::spawn(Command::new("sleep").arg("60")).unwrap();
        let pid = process.id();
        assert!(process.stop().await, "it was killed");
        assert!(!exists(pid));
    }

    /// The test process is started once more by a shell that leaves
    /// descriptors 3, 4, and 9 open, as a service manager may for the
    /// server. The child answers only if it has none of them.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_child_gets_no_descriptor_the_server_was_started_with() {
        const VARIABLE: &str = "WIREOS_TEST_INHERITED";
        if std::env::var_os(VARIABLE).is_none() {
            let name = "relay::tests::a_child_gets_no_descriptor_the_server_was_started_with";
            let status = Command::new("sh")
                .args(["-c", r#"exec "$@" 3</dev/null 4</dev/null 9</dev/null"#])
                .arg("sh")
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(VARIABLE, "1")
                .status()
                .unwrap();
            assert!(status.success(), "it failed with descriptors open");
            return;
        }
        assert!(std::path::Path::new("/proc/self/fd/9").exists());
        // Finding the names opens the directory, which is closed again
        // by the time each is looked for.
        let script = r#"open=; for fd in /proc/self/fd/*; do
            [ -e "$fd" ] && open="$open ${fd##*/}"; done
            [ "$open" = " 0 1 2" ] || { echo "it has$open" >&2; exit 1; }
            printf '\002\000\000\000ok' >&0; exec cat"#;
        let mut process = Process::spawn(Command::new("sh").args(["-c", script])).unwrap();
        assert_eq!(process.receive().await.unwrap().unwrap(), b"ok");
        process.stop().await;
    }

    /// The test process is started once more in a transient scope of the
    /// user's systemd manager, with its cgroup delegated, as the server
    /// is run. Skipped where there is no user manager.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn stopping_kills_what_the_child_left_in_its_cgroup() {
        const VARIABLE: &str = "WIREOS_TEST_DELEGATED";
        if std::env::var_os(VARIABLE).is_none() {
            let scope = || {
                let mut command = Command::new("systemd-run");
                command.args([
                    "--user",
                    "--scope",
                    "--quiet",
                    "--collect",
                    "-p",
                    "Delegate=yes",
                ]);
                command
            };
            let probed = scope()
                .arg("true")
                .stderr(std::process::Stdio::null())
                .status();
            if !probed.is_ok_and(|status| status.success()) {
                eprintln!("skipped: systemd-run cannot make a delegated scope");
                return;
            }
            let name = "relay::tests::stopping_kills_what_the_child_left_in_its_cgroup";
            let status = scope()
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(VARIABLE, "1")
                .status()
                .unwrap();
            assert!(status.success(), "it failed in a delegated scope");
            return;
        }
        let cgroups = wireos_launcher::Cgroups::take("server").unwrap();
        let cgroup = cgroups.create("launcher-1").unwrap();
        let dir = cgroup.dir().to_owned();
        // A process in a session of its own, whose parent has exited.
        let script = "sh -c 'setsid sleep 300 </dev/null >/dev/null 2>&1 &'; exec cat";
        let mut command = Command::new("sh");
        let process = Process::spawn_in(command.args(["-c", script]), Some(cgroup)).unwrap();
        let procs = || std::fs::read_to_string(dir.join("cgroup.procs")).unwrap_or_default();
        while procs().lines().count() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let started: Vec<u32> = procs().lines().map(|pid| pid.parse().unwrap()).collect();
        process.stop().await;
        assert!(!dir.exists());
        assert!(!started.iter().any(|pid| exists(*pid)), "{started:?}");
    }
}
