//! Apps that run as processes of their own.
//!
//! The launcher starts an app as a child process, with one end of a
//! connected pair of Unix domain sockets as the child's standard input, and
//! speaks the ViewWire protocol with it over the other end. The child runs
//! `viewwire_sdk::serve`; here a [`ProcessLink`] gives a
//! [`RemoteApp`](viewwire_sdk::RemoteApp) the child's messages.
//!
//! A child is not trusted. The display rejects a whole transaction for one
//! invalid value, and the child's operations travel in the launcher's own
//! transactions, so each message is first applied to a scene kept here for
//! the purpose, with the display's own code. A child that sends something
//! the display would reject is stopped.

use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

use prost::Message;
use viewwire_display::Scene;
use viewwire_protocol::v1::{AppToDisplay, app_to_display};

use viewwire_sdk::stream::{Frames, frame};
use viewwire_sdk::{Link, RemoteError};

use crate::system_channel::SystemLink;

/// How many bytes may wait for a child that is not reading before it is
/// stopped.
const MAX_PENDING: usize = 4 * 1024 * 1024;

/// A child process and the socket to it. Dropping it stops the child.
pub struct ProcessLink {
    child: Child,
    stream: UnixStream,
    frames: Frames,
    /// Bytes the socket has not taken yet.
    pending: Vec<u8>,
    closed: bool,
    checker: Checker,
}

/// Decides whether a display would accept what an app sends, by applying
/// it to a scene nobody sees.
struct Checker {
    scene: Scene,
    started: Instant,
}

impl Checker {
    fn new() -> Checker {
        Checker {
            scene: Scene::new(),
            started: Instant::now(),
        }
    }

    fn check(&mut self, message: &[u8]) -> Result<(), String> {
        let message = AppToDisplay::decode(message).map_err(|error| error.to_string())?;
        let Some(app_to_display::Body::Transaction(transaction)) = message.body else {
            return Ok(());
        };
        let now = self.started.elapsed().as_secs_f64() * 1000.0;
        self.scene
            .apply(&transaction, now)
            .map_err(|error| format!("invalid transaction: {error}"))
    }
}

impl ProcessLink {
    /// Starts `command` with a socket as its standard input.
    pub fn spawn(command: &mut Command) -> io::Result<ProcessLink> {
        // Both ends are closed on exec, so a child gets only its own
        // socket, as its standard input, and none of its siblings'.
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let child = command.stdin(Stdio::from(OwnedFd::from(theirs))).spawn()?;
        Ok(ProcessLink {
            child,
            stream: ours,
            frames: Frames::new(),
            pending: Vec::new(),
            closed: false,
            checker: Checker::new(),
        })
    }

    /// Starts `command` like [`ProcessLink::spawn`], with a second socket
    /// as the child's descriptor 3: its system channel, whose other end
    /// is returned too. The child's standard output goes where its
    /// standard error does.
    ///
    /// A child started with [`ProcessLink::spawn`] has no descriptor 3.
    pub fn spawn_with_system_channel(command: &Command) -> io::Result<(ProcessLink, SystemLink)> {
        let (ours, theirs) = UnixStream::pair()?;
        let (system_ours, system_theirs) = UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let system = SystemLink::new(system_ours, ours.try_clone()?)?;
        // The standard library can give a child the descriptors 0, 1,
        // and 2 only. So the socket is handed over as standard output,
        // and a shell makes it descriptor 3 and puts standard output
        // back on standard error before it becomes the program, with
        // `exec`: no process is added, and no code runs between `fork`
        // and `exec`, which would be unsafe. The program and its
        // arguments are passed as arguments, not as part of the script.
        let mut shell = Command::new("/bin/sh");
        shell
            .args(["-c", r#"exec "$@" 3<&1 1>&2"#, "sh"])
            .arg(command.get_program())
            .args(command.get_args())
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .stdout(Stdio::from(OwnedFd::from(system_theirs)));
        let child = shell.spawn()?;
        let link = ProcessLink {
            child,
            stream: ours,
            frames: Frames::new(),
            pending: Vec::new(),
            closed: false,
            checker: Checker::new(),
        };
        Ok((link, system))
    }

    /// Stops the child, if it still runs.
    fn close(&mut self, why: &str) {
        if self.closed {
            return;
        }
        self.closed = true;
        eprintln!("app process {} stopped: {why}", self.child.id());
        // Fails if the child has exited already, which is as good.
        let _ = self.child.kill();
        // Collects the child, so that it does not stay as a zombie.
        let _ = self.child.wait();
    }

    /// Writes as much of what is pending as the socket takes now.
    fn flush(&mut self) {
        while !self.closed && !self.pending.is_empty() {
            match self.stream.write(&self.pending) {
                Ok(0) => self.close("its socket takes no more"),
                Ok(len) => {
                    self.pending.drain(..len);
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => self.close(&error.to_string()),
            }
        }
        if self.pending.len() > MAX_PENDING {
            self.close("it does not read its messages");
        }
    }

    /// Reads what the child has written so far.
    fn fill(&mut self) {
        let mut buffer = [0; 16 * 1024];
        while !self.closed {
            match self.stream.read(&mut buffer) {
                Ok(0) => self.close("it closed its socket"),
                Ok(len) => self.frames.push(&buffer[..len]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => self.close(&error.to_string()),
            }
        }
    }
}

impl Link for ProcessLink {
    fn send(&mut self, message: Vec<u8>) {
        if self.closed {
            return;
        }
        match frame(&message) {
            Ok(bytes) => self.pending.extend(bytes),
            Err(error) => self.close(&error.to_string()),
        }
        self.flush();
    }

    fn receive(&mut self) -> Option<Vec<u8>> {
        self.flush();
        loop {
            if self.closed {
                return None;
            }
            match self.frames.next_message() {
                Ok(Some(message)) => {
                    if let Err(why) = self.checker.check(&message) {
                        self.close(&why);
                        return None;
                    }
                    return Some(message);
                }
                Ok(None) => {}
                Err(error) => {
                    self.close(&error.to_string());
                    return None;
                }
            }
            let before = self.frames.pending_len();
            self.fill();
            if self.frames.pending_len() == before {
                return None;
            }
        }
    }

    fn is_closed(&self) -> bool {
        self.closed
    }

    fn failed(&mut self, error: &RemoteError) {
        self.close(&error.to_string());
    }
}

impl Drop for ProcessLink {
    fn drop(&mut self) {
        self.close("its app was closed");
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// Waits for `link` to have a message or to close.
    fn wait(link: &mut ProcessLink) -> Option<Vec<u8>> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(message) = link.receive() {
                return Some(message);
            }
            if link.is_closed() {
                return None;
            }
            assert!(Instant::now() < deadline, "the child said nothing");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A child that writes back whatever it reads from its socket.
    fn echo() -> ProcessLink {
        ProcessLink::spawn(Command::new("sh").args(["-c", "cat <&0 >&0"])).unwrap()
    }

    /// A message that sets layer 1's text and opacity `times` times.
    fn message(opacity: f32, times: usize) -> Vec<u8> {
        use viewwire_protocol::v1::{
            LayerProperties, Operation, SetLayer, Text, Transaction, operation::Kind,
        };
        let set = Operation {
            kind: Some(Kind::SetLayer(SetLayer {
                id: 1,
                properties: Some(LayerProperties {
                    opacity: Some(opacity),
                    text: Some(Text {
                        content: "x".repeat(4000),
                        ..Text::default()
                    }),
                    ..LayerProperties::default()
                }),
                children: None,
            })),
        };
        let body = app_to_display::Body::Transaction(Transaction {
            operations: vec![set; times],
        });
        AppToDisplay { body: Some(body) }.encode_to_vec()
    }

    #[test]
    fn messages_travel_to_a_child_and_back() {
        let mut link = echo();
        link.send(message(1.0, 1));
        // Larger than the socket's buffer, so it is sent in pieces.
        let large = message(0.5, 300);
        assert!(large.len() > 1024 * 1024);
        link.send(large.clone());
        assert_eq!(wait(&mut link).unwrap(), message(1.0, 1));
        assert_eq!(wait(&mut link).unwrap(), large);
        assert_eq!(link.receive(), None);
        assert!(!link.is_closed());
    }

    /// Needs bubblewrap, like the tests in `sandbox`.
    #[cfg(target_os = "linux")]
    #[test]
    fn messages_travel_to_a_child_in_a_sandbox_and_back() {
        use crate::sandbox::Sandbox;
        let mut command = Sandbox::Bubblewrap
            .command(std::path::Path::new("/bin/sh"))
            .unwrap();
        let mut link = ProcessLink::spawn(command.args(["-c", "cat <&0 >&0"])).unwrap();
        drop(command);
        let large = message(0.5, 300);
        link.send(large.clone());
        assert_eq!(wait(&mut link).unwrap(), large);
        drop(link);
    }

    #[test]
    fn a_child_that_sends_what_the_display_would_reject_is_stopped() {
        let mut link = echo();
        link.send(message(1.0, 1));
        link.send(message(f32::NAN, 1));
        link.send(message(1.0, 1));
        assert!(wait(&mut link).is_some());
        // Neither the invalid message nor anything after it is passed on.
        assert_eq!(wait(&mut link), None);
        assert!(link.is_closed());

        let mut link = echo();
        link.send(b"not a message".to_vec());
        assert_eq!(wait(&mut link), None);
        assert!(link.is_closed());
    }

    #[test]
    fn a_child_that_exits_closes_the_link() {
        let mut link = ProcessLink::spawn(&mut Command::new("true")).unwrap();
        assert_eq!(wait(&mut link), None);
        assert!(link.is_closed());
        // Nothing happens to what is sent afterwards.
        link.send(b"late".to_vec());
        assert_eq!(link.receive(), None);
    }

    #[test]
    fn dropping_the_link_stops_the_child() {
        let link = echo();
        let pid = link.child.id();
        drop(link);
        // The child was collected, so its process is gone.
        let exists = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!exists);
    }

    #[test]
    fn a_child_that_does_not_read_is_stopped() {
        let mut link = ProcessLink::spawn(Command::new("sleep").arg("60")).unwrap();
        for _ in 0..6 {
            link.send(vec![0; 1024 * 1024]);
        }
        assert!(link.is_closed());
    }
}

/// A child's system channel, its descriptor 3.
#[cfg(test)]
mod system_channel_tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::sandbox::Sandbox;
    use crate::system_channel::MAX_MESSAGE_LENGTH;

    /// Runs `script` with `sh`, in a sandbox or not, with a system
    /// channel.
    fn start(sandbox: Sandbox, script: &str) -> (ProcessLink, SystemLink) {
        let mut command = sandbox.command(Path::new("/bin/sh")).unwrap();
        command.args(["-c", script]);
        ProcessLink::spawn_with_system_channel(&command).unwrap()
    }

    /// Waits until `done` says so.
    fn wait_until(mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < deadline, "the child did not do it");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Waits for a message on the system channel.
    fn wait(system: &mut SystemLink) -> Vec<u8> {
        let mut message = None;
        wait_until(|| {
            message = system.receive();
            message.is_some() || system.is_closed()
        });
        message.expect("the channel closed")
    }

    /// Waits for the child to be stopped.
    fn wait_stopped(link: &mut ProcessLink) {
        wait_until(|| link.receive().is_none() && link.is_closed());
    }

    /// A child that reads a request and answers it, then sends back
    /// whatever else it reads.
    const ANSWERS: &str = r#"
        head -c 4 <&3 >/dev/null
        request=$(head -c 9 <&3)
        printf '\023\000\000\000answer to %s' "$request" >&3
        cat <&3 >&3"#;

    #[test]
    fn a_child_reads_a_request_on_descriptor_3_and_answers() {
        let sandboxes = if cfg!(target_os = "linux") {
            vec![Sandbox::None, Sandbox::Bubblewrap]
        } else {
            vec![Sandbox::None]
        };
        for sandbox in sandboxes {
            let (mut link, mut system) = start(sandbox, ANSWERS);
            system.send(b"{\"id\": 1}");
            assert_eq!(wait(&mut system), b"answer to {\"id\": 1}");
            // The longest message, which arrives in pieces.
            let longest = vec![b'x'; MAX_MESSAGE_LENGTH];
            system.send(&longest);
            assert_eq!(wait(&mut system), longest);
            assert_eq!(system.receive(), None);
            // Nothing of it went over the ViewWire stream.
            assert_eq!(link.receive(), None);
            assert!(!link.is_closed() && !system.is_closed(), "{sandbox:?}");
        }
    }

    #[test]
    fn a_child_has_the_viewwire_stream_and_its_standard_error_beside_the_channel() {
        // Standard input is still the socket, and standard output is
        // standard error, not the channel.
        let script = "[ /proc/self/fd/1 -ef /proc/self/fd/2 ] && cat <&0 >&0";
        let (mut link, mut system) = start(Sandbox::None, script);
        link.send(Vec::new());
        wait_until(|| link.receive().is_some());
        assert_eq!(system.receive(), None);
        assert!(!link.is_closed() && !system.is_closed());
    }

    /// Whether a child started without a system channel has a descriptor
    /// 3: it waits if it has, and ends at once if it has not.
    fn has_no_descriptor_3(sandbox: Sandbox) {
        let mut command = sandbox.command(Path::new("/bin/sh")).unwrap();
        command.args(["-c", "if [ -e /proc/self/fd/3 ]; then exec sleep 60; fi"]);
        let mut link = ProcessLink::spawn(&mut command).unwrap();
        drop(command);
        wait_stopped(&mut link);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_child_without_a_system_channel_has_no_descriptor_3() {
        has_no_descriptor_3(Sandbox::None);
        has_no_descriptor_3(Sandbox::Bubblewrap);
        // With one, it has: the same script waits, and is stopped here.
        let script =
            r"if [ -e /proc/self/fd/3 ]; then printf '\001\000\000\000y' >&3; exec sleep 60; fi";
        let (_link, mut system) = start(Sandbox::Bubblewrap, script);
        assert_eq!(wait(&mut system), b"y");
    }

    #[test]
    fn a_child_that_sends_a_message_that_is_too_long_is_stopped() {
        // A length of 64 KiB and one byte.
        let script = r"printf '\001\000\001\000' >&3; exec sleep 60";
        let (mut link, mut system) = start(Sandbox::None, script);
        wait_until(|| system.receive().is_some() || system.is_closed());
        assert!(system.is_closed());
        wait_stopped(&mut link);
    }
}
