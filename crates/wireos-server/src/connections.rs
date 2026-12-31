//! How many displays are connected, for the log: each connection is
//! counted while its launcher service runs, and the count is said when
//! one starts and when one ends.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The number of connections open, shared by every connection.
#[derive(Default)]
pub struct Connections {
    open: Arc<AtomicUsize>,
}

/// One connection, counted until it is closed or dropped, whichever
/// comes first: a connection whose upgrade to a WebSocket fails is
/// dropped without running.
pub struct Open {
    open: Arc<AtomicUsize>,
    closed: bool,
}

impl Connections {
    /// Counts a new connection, and returns it with the number now open.
    pub fn open(&self) -> (Open, usize) {
        let now = self.open.fetch_add(1, Ordering::Relaxed) + 1;
        let open = Open {
            open: Arc::clone(&self.open),
            closed: false,
        };
        (open, now)
    }
}

impl Open {
    /// Stops counting the connection, and returns the number still open.
    pub fn close(mut self) -> usize {
        self.closed = true;
        self.open.fetch_sub(1, Ordering::Relaxed) - 1
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        if !self.closed {
            self.open.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// "1 connection open", "2 connections open".
pub fn describe(open: usize) -> String {
    let noun = if open == 1 {
        "connection"
    } else {
        "connections"
    };
    format!("{open} {noun} open")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_is_counted_until_it_is_closed() {
        let connections = Connections::default();
        let (first, now) = connections.open();
        assert_eq!(now, 1);
        let (second, now) = connections.open();
        assert_eq!(now, 2);
        assert_eq!(first.close(), 1);
        assert_eq!(second.close(), 0);
    }

    #[test]
    fn a_connection_dropped_without_closing_is_no_longer_counted() {
        let connections = Connections::default();
        let (first, _) = connections.open();
        drop(first);
        let (second, now) = connections.open();
        assert_eq!(now, 1);
        assert_eq!(second.close(), 0);
    }

    #[test]
    fn the_count_reads_as_english() {
        assert_eq!(describe(0), "0 connections open");
        assert_eq!(describe(1), "1 connection open");
        assert_eq!(describe(2), "2 connections open");
    }
}
