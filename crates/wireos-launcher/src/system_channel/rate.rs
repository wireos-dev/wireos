//! How often something may happen: the requests of an app, and the
//! apps it has opened.

use std::time::{Duration, Instant};

/// Counts what happens in windows of time, one after the other, and
/// says when a window has had more than its limit.
pub struct Rate {
    limit: u32,
    window: Duration,
    /// When the window that is counted began.
    began: Option<Instant>,
    count: u32,
}

impl Rate {
    /// At most `limit` in each `window`.
    pub const fn new(limit: u32, window: Duration) -> Rate {
        Rate {
            limit,
            window,
            began: None,
            count: 0,
        }
    }

    /// Counts one more, at `now`, and returns whether its window still
    /// has no more than the limit.
    pub fn allows(&mut self, now: Instant) -> bool {
        let within = |began: Instant| now.saturating_duration_since(began) < self.window;
        if !self.began.is_some_and(within) {
            self.began = Some(now);
            self.count = 0;
        }
        self.count = self.count.saturating_add(1);
        self.count <= self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_allows_its_limit_and_the_next_begins_anew() {
        let mut rate = Rate::new(3, Duration::from_secs(1));
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        assert!(rate.allows(at(0)) && rate.allows(at(500)) && rate.allows(at(999)));
        assert!(!rate.allows(at(999)), "the fourth in one window");
        assert!(!rate.allows(at(999)), "and all after it");
        // The next window begins with the first that comes after.
        assert!(rate.allows(at(1000)));
        assert!(rate.allows(at(1900)) && rate.allows(at(1999)));
        assert!(!rate.allows(at(1999)));
        assert!(rate.allows(at(5000)));
        // A clock that goes back counts as no time passed.
        assert!(rate.allows(at(4000)) && rate.allows(at(4000)));
        assert!(!rate.allows(at(4000)));
    }
}
