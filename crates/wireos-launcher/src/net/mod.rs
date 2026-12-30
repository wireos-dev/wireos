//! The area `net` of the system channel (design decision 35,
//! docs/generative-apps.md): the internet for an app with the
//! permission `net`, which has no network of its own. The service
//! decides what an app may fetch: an `https` URL of a host the app
//! declared, which the user allowed for it in this session, within
//! limits of rate and number. The fetcher, a process of the system's in
//! a sandbox with a network, fetches it, from public addresses only.

mod fetcher;
pub(crate) mod grant;

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

pub use fetcher::FetcherLink;
pub use grant::GrantPanel;

/// The variables that say where the server serves the session's
/// pictures from: the directory the fetcher writes them to, and the path
/// of its URL, as `/session/TOKEN`. Without them a picture cannot be
/// fetched.
pub const SESSION_FILES_VARIABLE: &str = "WIREOS_SESSION_FILES";
pub const SESSION_URL_VARIABLE: &str = "WIREOS_SESSION_URL";

/// Where the server serves the session's pictures from, as the two
/// variables say: a directory, and a path of the form `/session/TOKEN`.
pub fn session_files_from_env() -> Option<(std::path::PathBuf, String)> {
    let dir = std::env::var_os(SESSION_FILES_VARIABLE)?;
    let url = std::env::var(SESSION_URL_VARIABLE).ok()?;
    let token = url.strip_prefix("/session/")?;
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some((dir.into(), url))
}

/// The longest URL an app may ask for.
pub const MAX_URL_LENGTH: usize = 2048;
/// The most fetches of one app at once, and in a minute.
pub const MAX_PENDING_PER_APP: usize = 4;
pub const MAX_PER_MINUTE: usize = 60;
/// The most hosts the user is asked about in a session for one app.
pub const MAX_QUESTIONS_PER_APP: usize = 8;

/// What an app asked to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch {
    pub url: String,
    pub host: String,
    /// `"text"` or `"image"`.
    pub kind: &'static str,
}

/// The `net.fetch` parameters, checked: an `https` URL with a host
/// name, no user name or password, and no port but 443.
pub fn parse_fetch(params: &Map<String, Value>) -> Result<Fetch, String> {
    let url = params
        .get("url")
        .and_then(Value::as_str)
        .ok_or("url is a text")?;
    let kind = match params.get("as").and_then(Value::as_str) {
        Some("text") => "text",
        Some("image") => "image",
        _ => return Err("as is text or image".into()),
    };
    if url.len() > MAX_URL_LENGTH {
        return Err(format!("a URL is at most {MAX_URL_LENGTH} characters"));
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or("only https URLs can be fetched")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err("a URL with a user name or password cannot be fetched".into());
    }
    let host = match authority.split_once(':') {
        Some((host, "443")) => host,
        Some(_) => return Err("only port 443 can be reached".into()),
        None => authority,
    };
    let host = host.to_ascii_lowercase();
    if !crate::generator::host_ok(&host) {
        return Err(format!("{host} is not a host name"));
    }
    if url.chars().any(|c| c.is_control() || c == ' ') {
        return Err("a URL has no spaces or control characters".into());
    }
    Ok(Fetch {
        url: url.to_owned(),
        host,
        kind,
    })
}

/// What the user said of a host for an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant {
    Allowed,
    Refused,
}

/// A fetch that waits: for the user's answer, or for the fetcher.
#[derive(Clone, Debug)]
pub struct Waiting {
    /// The app's entry in the registry.
    pub index: usize,
    /// The id of its request.
    pub id: i64,
    pub fetch: Fetch,
}

/// The service's state of the area: the grants, the questions to ask,
/// and the fetches under way.
#[derive(Default)]
pub struct Net {
    grants: HashMap<(usize, String), Grant>,
    /// Fetches that wait for the user's answer about their host, the
    /// first one's question showing.
    pub asking: VecDeque<Waiting>,
    /// Fetches the fetcher has, by the id it was given.
    pub fetching: HashMap<u64, Waiting>,
    next: u64,
    /// When each app's last fetches were asked for.
    recent: HashMap<usize, VecDeque<Instant>>,
    asked: HashMap<usize, usize>,
}

/// What is to become of a fetch an app asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// Refused, for this reason.
    Refuse(String),
    /// The user is to be asked first.
    Ask,
    /// To the fetcher.
    Fetch,
}

impl Net {
    /// Decides about `fetch` of app `index`, which declared `hosts`, and
    /// counts it unless it is refused. An app that is not in front is
    /// never asked about: the question would be about an app the user
    /// does not see.
    pub fn decide(
        &mut self,
        index: usize,
        hosts: &[String],
        fetch: &Fetch,
        in_front: bool,
        now: Instant,
    ) -> Decision {
        if !hosts.contains(&fetch.host) {
            return Decision::Refuse(format!(
                "{} is not a host this app declared, and cannot be reached",
                fetch.host
            ));
        }
        let pending = self.fetching.values().chain(&self.asking);
        if pending.filter(|waiting| waiting.index == index).count() >= MAX_PENDING_PER_APP {
            return Decision::Refuse(format!("at most {MAX_PENDING_PER_APP} fetches at once"));
        }
        let recent = self.recent.entry(index).or_default();
        while recent
            .front()
            .is_some_and(|at| now.duration_since(*at) > Duration::from_secs(60))
        {
            recent.pop_front();
        }
        if recent.len() >= MAX_PER_MINUTE {
            return Decision::Refuse(format!("at most {MAX_PER_MINUTE} fetches a minute"));
        }
        let decision = match self.grants.get(&(index, fetch.host.clone())) {
            Some(Grant::Refused) => {
                return Decision::Refuse(format!("the user did not allow {}", fetch.host));
            }
            Some(Grant::Allowed) => Decision::Fetch,
            None if !in_front => {
                return Decision::Refuse(format!(
                    "{} is not allowed yet: the user is asked while the app is in front",
                    fetch.host
                ));
            }
            None => {
                let asked = self.asked.entry(index).or_default();
                let queued = self
                    .asking
                    .iter()
                    .any(|waiting| waiting.index == index && waiting.fetch.host == fetch.host);
                if !queued && *asked >= MAX_QUESTIONS_PER_APP {
                    return Decision::Refuse("the user was asked about too many hosts".into());
                }
                if !queued {
                    *asked += 1;
                }
                Decision::Ask
            }
        };
        recent.push_back(now);
        decision
    }

    /// The user's answer about the host of the first question: every
    /// fetch of that app of that host that waited is returned, to be
    /// fetched or refused.
    pub fn answer(&mut self, allowed: bool) -> Vec<Waiting> {
        let Some(first) = self.asking.front().cloned() else {
            return Vec::new();
        };
        let grant = if allowed {
            Grant::Allowed
        } else {
            Grant::Refused
        };
        self.grants
            .insert((first.index, first.fetch.host.clone()), grant);
        let (answered, rest): (Vec<Waiting>, Vec<Waiting>) =
            self.asking.drain(..).partition(|waiting| {
                waiting.index == first.index && waiting.fetch.host == first.fetch.host
            });
        self.asking = rest.into();
        answered
    }

    /// Forgets what app `index` was allowed or refused, but for the hosts
    /// of `kept`, and drops what it waits for: a new version of it
    /// replaced it at its place (design decision 38), which declares
    /// `kept`. A host the old version was answered about stays answered
    /// while the new one still declares it; a host it newly declares is
    /// asked about again, as is one it declares again after a version
    /// that did not.
    pub fn replaced(&mut self, index: usize, kept: &[String]) -> Vec<Waiting> {
        self.grants
            .retain(|(of, host), _| *of != index || kept.contains(host));
        self.asked.remove(&index);
        self.recent.remove(&index);
        self.fetching.retain(|_, waiting| waiting.index != index);
        let (dropped, rest): (Vec<Waiting>, Vec<Waiting>) = self
            .asking
            .drain(..)
            .partition(|waiting| waiting.index == index);
        self.asking = rest.into();
        dropped
    }

    /// The id to give the fetcher for `waiting`, which is kept.
    pub fn start(&mut self, waiting: Waiting) -> u64 {
        self.next += 1;
        self.fetching.insert(self.next, waiting);
        self.next
    }
}

#[cfg(test)]
mod tests;
