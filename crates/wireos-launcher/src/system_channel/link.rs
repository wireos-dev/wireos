//! The service's end of an app's system channel: a socket whose other
//! end is the app's descriptor 3.
//!
//! Each message is preceded by its length in bytes as a 32-bit
//! little-endian integer, as on the ViewWire stream. Nothing here blocks.
//! An app that sends a message longer than the channel carries, or that
//! does not read what it is sent, is stopped, as on the ViewWire stream,
//! and so is one that sends requests too often.

use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use super::{MAX_MESSAGE_LENGTH, Rate};

/// How many requests an app may send in each [`REQUESTS_WINDOW`]. An app
/// that sends more is stopped. The launcher app sends one when it
/// starts, one for each app the user opens, and one each time the
/// viewport changes while an app is open.
pub const MAX_REQUESTS: u32 = 1000;
pub const REQUESTS_WINDOW: Duration = Duration::from_secs(1);

/// How many bytes may wait for an app that is not reading before it is
/// stopped: a few of the longest messages, since events are small and
/// an app gets one response for each request.
const MAX_PENDING: usize = 4 * MAX_MESSAGE_LENGTH;

/// The bytes of the length before each message.
const PREFIX_LENGTH: usize = 4;

/// The service's end of one app's system channel.
pub struct SystemLink {
    stream: UnixStream,
    /// The app's ViewWire socket, once more, to stop the app with:
    /// shutting it down ends the app's
    /// [`ProcessLink`](crate::process::ProcessLink), which stops the
    /// process.
    viewwire: UnixStream,
    /// Bytes read that are not a whole message yet.
    received: Vec<u8>,
    /// Bytes the socket has not taken yet.
    pending: Vec<u8>,
    /// How often the app has sent a request.
    requests: Rate,
    closed: bool,
}

impl SystemLink {
    /// A link over `stream`, for the app whose ViewWire socket `viewwire`
    /// is another handle of.
    pub fn new(stream: UnixStream, viewwire: UnixStream) -> std::io::Result<SystemLink> {
        stream.set_nonblocking(true)?;
        Ok(SystemLink {
            stream,
            viewwire,
            received: Vec::new(),
            pending: Vec::new(),
            requests: Rate::new(MAX_REQUESTS, REQUESTS_WINDOW),
            closed: false,
        })
    }

    /// Whether the channel is closed, and the app stopped or about to be.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Closes the channel and stops the app.
    pub fn close(&mut self, why: &str) {
        if self.closed {
            return;
        }
        self.closed = true;
        eprintln!("app stopped over its system channel: {why}");
        // Either fails only if the socket is closed already.
        let _ = self.stream.shutdown(Shutdown::Both);
        let _ = self.viewwire.shutdown(Shutdown::Both);
    }

    /// Sends a response or an event to the app. A closed link drops it.
    pub fn send(&mut self, message: &[u8]) {
        if self.closed {
            return;
        }
        if message.len() > MAX_MESSAGE_LENGTH {
            self.close("a message to it is too long");
            return;
        }
        let length = u32::try_from(message.len()).expect("checked above");
        self.pending.extend(length.to_le_bytes());
        self.pending.extend(message);
        self.flush();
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
            self.close("it does not read its system channel");
        }
    }

    /// The next whole message among the bytes read, if there is one.
    fn next_message(&mut self) -> Option<Vec<u8>> {
        let prefix = self.received.first_chunk::<PREFIX_LENGTH>()?;
        let length = u32::from_le_bytes(*prefix) as usize;
        // Checked before any more of the message is read or kept.
        if length > MAX_MESSAGE_LENGTH {
            self.close("it sent a message that is too long");
            return None;
        }
        let end = PREFIX_LENGTH + length;
        if self.received.len() < end {
            return None;
        }
        if !self.requests.allows(Instant::now()) {
            self.close("it sends requests too often");
            return None;
        }
        let message = self.received[PREFIX_LENGTH..end].to_vec();
        self.received.drain(..end);
        Some(message)
    }

    /// The next request from the app, as the bytes of its JSON, if one
    /// has arrived.
    pub fn receive(&mut self) -> Option<Vec<u8>> {
        self.flush();
        let mut buffer = [0; 16 * 1024];
        loop {
            if self.closed {
                return None;
            }
            if let Some(message) = self.next_message() {
                return Some(message);
            }
            if self.closed {
                return None;
            }
            // At most one message and a buffer are ever kept.
            match self.stream.read(&mut buffer) {
                Ok(0) => self.close("it closed its system channel"),
                Ok(len) => self.received.extend(&buffer[..len]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return None,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => self.close(&error.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link, the app's end of its channel, and the app's end of its
    /// ViewWire socket.
    fn link() -> (SystemLink, UnixStream, UnixStream) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (viewwire_ours, viewwire_theirs) = UnixStream::pair().unwrap();
        let link = SystemLink::new(ours, viewwire_ours).unwrap();
        (link, theirs, viewwire_theirs)
    }

    /// Whether the other end of `socket` was shut down, as it is to stop
    /// an app.
    fn is_shut_down(mut socket: &UnixStream) -> bool {
        socket.set_nonblocking(true).unwrap();
        matches!(socket.read(&mut [0; 1]), Ok(0))
    }

    #[test]
    fn messages_are_framed_both_ways() {
        let (mut link, mut app, viewwire) = link();
        link.send(b"{}");
        let mut sent = [0; 6];
        app.read_exact(&mut sent).unwrap();
        assert_eq!(&sent, b"\x02\0\0\0{}");

        // Two messages arrive in pieces that are not theirs.
        assert_eq!(link.receive(), None);
        app.write_all(b"\x03\0\0").unwrap();
        assert_eq!(link.receive(), None);
        app.write_all(b"\0one\x03\0\0\0tw").unwrap();
        assert_eq!(link.receive().unwrap(), b"one");
        assert_eq!(link.receive(), None);
        app.write_all(b"o\0\0\0\0").unwrap();
        assert_eq!(link.receive().unwrap(), b"two");
        assert_eq!(link.receive().unwrap(), b"");
        assert_eq!(link.receive(), None);
        assert!(!link.is_closed() && !is_shut_down(&viewwire));
    }

    #[test]
    fn the_longest_message_is_taken_and_a_longer_one_stops_the_app() {
        let (mut link, mut app, viewwire) = link();
        let longest = u32::try_from(MAX_MESSAGE_LENGTH).unwrap();
        app.write_all(&longest.to_le_bytes()).unwrap();
        app.write_all(&vec![b'x'; MAX_MESSAGE_LENGTH]).unwrap();
        assert_eq!(link.receive().unwrap().len(), MAX_MESSAGE_LENGTH);
        // The length alone is enough: nothing of the message is kept.
        app.write_all(&(longest + 1).to_le_bytes()).unwrap();
        assert_eq!(link.receive(), None);
        assert!(link.is_closed() && is_shut_down(&viewwire));
        assert!(is_shut_down(&app));
    }

    #[test]
    fn an_app_that_sends_requests_too_often_is_stopped() {
        let (mut link, mut app, viewwire) = link();
        let limit = usize::try_from(MAX_REQUESTS).unwrap();
        // All of them arrive within one window, and one more.
        app.write_all(&b"\x02\0\0\0{}".repeat(limit + 1)).unwrap();
        let started = Instant::now();
        let taken = std::iter::from_fn(|| link.receive()).count();
        assert!(started.elapsed() < REQUESTS_WINDOW, "too slow to tell");
        assert_eq!(taken, limit);
        assert!(link.is_closed() && is_shut_down(&viewwire));
    }

    #[test]
    fn an_app_that_does_not_read_is_stopped() {
        let (mut link, app, viewwire) = link();
        // More than the socket and the link together keep.
        for _ in 0..16 {
            link.send(&vec![b'x'; MAX_MESSAGE_LENGTH]);
        }
        assert!(link.is_closed() && is_shut_down(&viewwire));
        // Nothing happens to what is sent afterwards.
        link.send(b"late");
        assert_eq!(link.receive(), None);
        drop(app);
    }

    /// As on the ViewWire stream: the kernel closes a descriptor that an
    /// app attaches to a request, and the request is read.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_descriptor_an_app_sends_is_not_kept() {
        use crate::descriptors::testing::{send_with_descriptor, write_end_is_held};
        let (mut link, app, viewwire) = link();
        let pipe = send_with_descriptor(&app, b"\x02\0\0\0{}");
        assert_eq!(link.receive().unwrap(), b"{}");
        assert!(!link.is_closed() && !is_shut_down(&viewwire));
        assert!(!write_end_is_held(&pipe), "the service kept the descriptor");
    }

    #[test]
    fn an_app_that_closes_its_channel_is_stopped() {
        let (mut link, app, viewwire) = link();
        drop(app);
        assert_eq!(link.receive(), None);
        assert!(link.is_closed() && is_shut_down(&viewwire));
    }

    #[test]
    fn a_message_too_long_to_send_closes_the_channel() {
        let (mut link, _app, viewwire) = link();
        link.send(&vec![b'x'; MAX_MESSAGE_LENGTH + 1]);
        assert!(link.is_closed() && is_shut_down(&viewwire));
    }
}
