//! The area `net`, as the service answers it (design decision 35): it
//! decides whether an app may fetch a URL, asks the user about a host
//! with a question it draws itself, and passes what may be fetched to
//! the fetcher, whose answers it passes back to the app.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use viewwire_sdk::{KeyEvent, PointerEvent, SceneProxy};

use super::{Asker, Service};
use crate::net::{Decision, FetcherLink, GrantPanel, Net, Waiting, parse_fetch};
use crate::registry::Permission;
use crate::system_channel::{self, Failure, REFUSED, SystemLink};

/// What the service keeps of the area.
#[derive(Default)]
pub(super) struct Networking {
    net: Net,
    fetcher: Option<FetcherLink>,
    /// Whether the fetcher could not be started, which is said once.
    failed: bool,
    panel: Option<GrantPanel>,
    /// Where the session's pictures go, and the path they are served
    /// at, if the server serves them.
    session: Option<(PathBuf, String)>,
    /// The hosts each AI-generated app declared, by its index. A built-in
    /// app's are in its entry in the registry.
    declared: HashMap<usize, Vec<String>>,
}

impl Networking {
    /// The question's layer, while it shows.
    pub(super) fn layer(&self) -> Option<viewwire_sdk::LayerId> {
        self.panel.as_ref().map(GrantPanel::layer)
    }

    /// Whether the question shows, and takes every press.
    pub(super) fn asking(&self) -> bool {
        self.panel.is_some()
    }

    pub(super) fn resize(&mut self, ui: &mut SceneProxy, size: (f32, f32)) {
        if let Some(panel) = &mut self.panel {
            panel.resize(ui, size);
        }
    }
}

impl Service {
    /// Serves the session's pictures from `dir`, at the path `url`.
    pub fn session_files(mut self, dir: PathBuf, url: String) -> Service {
        self.networking.session = Some((dir, url));
        self
    }

    /// Records the hosts that generated app `index` declared, and drops
    /// what an app at its place before was allowed or refused but for
    /// those hosts, which a new version of it keeps (design decision
    /// 38).
    pub(super) fn declare_hosts(&mut self, index: usize, hosts: Vec<String>) {
        let dropped = self.networking.net.replaced(index, &hosts);
        self.networking.declared.insert(index, hosts);
        for waiting in dropped {
            self.refuse_fetch(&waiting, "the app was replaced");
        }
    }

    /// Answers `request` of `asker` if it is a fetch, which `asker` has
    /// the permission for; returns whether it was one.
    pub(super) fn net_request(&mut self, asker: Asker, request: &[u8]) -> bool {
        let Ok(parsed) = system_channel::parse(request) else {
            return false;
        };
        if parsed.method != "net.fetch" {
            return false;
        }
        let Some(index) = self.index_of(asker) else {
            return false;
        };
        let refuse = |service: &mut Service, why: String| {
            if let Some(link) = service.link(asker) {
                link.send(&system_channel::error(
                    Some(parsed.id),
                    &Failure::new(REFUSED, why),
                ));
            }
        };
        let fetch = match parse_fetch(&parsed.params) {
            Ok(fetch) => fetch,
            Err(why) => {
                refuse(self, why);
                return true;
            }
        };
        if fetch.kind == "image" && self.networking.session.is_none() {
            refuse(self, "pictures cannot be shown here".into());
            return true;
        }
        let in_front = asker == Asker::Open && self.menu_shown.is_none();
        // An AI-generated app's hosts are those it declared; a built-in
        // app's are in its entry.
        let hosts = match self.networking.declared.get(&index) {
            Some(declared) => declared.clone(),
            None => self.registry[index]
                .hosts
                .iter()
                .map(|host| (*host).to_owned())
                .collect(),
        };
        let waiting = Waiting {
            index,
            id: parsed.id,
            fetch,
        };
        match self
            .networking
            .net
            .decide(index, &hosts, &waiting.fetch, in_front, Instant::now())
        {
            Decision::Refuse(why) => refuse(self, why),
            Decision::Ask => self.networking.net.asking.push_back(waiting),
            Decision::Fetch => self.start_fetch(waiting),
        }
        true
    }

    /// Passes `waiting` to the fetcher, which is started if it is not.
    fn start_fetch(&mut self, waiting: Waiting) {
        if self
            .networking
            .fetcher
            .as_mut()
            .is_none_or(FetcherLink::is_closed)
        {
            self.networking.fetcher = None;
            let session = self.networking.session.clone();
            let started = self.start.start_fetcher(
                session.as_ref().map(|(dir, _)| dir.as_path()),
                session.as_ref().map_or("", |(_, url)| url.as_str()),
            );
            match started {
                Ok(fetcher) => self.networking.fetcher = Some(fetcher),
                Err(error) => {
                    if !self.networking.failed {
                        eprintln!("no fetcher: {error}");
                        self.networking.failed = true;
                    }
                    self.refuse_fetch(&waiting, "the internet cannot be reached here");
                    return;
                }
            }
        }
        let url = waiting.fetch.url.clone();
        let kind = waiting.fetch.kind;
        let id = self.networking.net.start(waiting);
        if let Some(fetcher) = &mut self.networking.fetcher {
            fetcher.fetch(id, &url, kind);
        }
    }

    /// The system channel of the app at `index`, if it runs.
    fn link_of(&mut self, index: usize) -> Option<&mut SystemLink> {
        if let Some(open) = self.open.as_mut().filter(|open| open.index == index) {
            return open.system.as_mut();
        }
        let kept = self.kept.iter_mut().find(|kept| kept.index == index)?;
        kept.system.as_mut()
    }

    fn refuse_fetch(&mut self, waiting: &Waiting, why: &str) {
        let failure = Failure::new(REFUSED, why);
        if let Some(link) = self.link_of(waiting.index) {
            link.send(&system_channel::error(Some(waiting.id), &failure));
        }
    }

    /// Passes the fetcher's answers to the apps, and shows the question
    /// about the first host that waits for one, or removes it.
    pub(super) fn pump_net(&mut self, ui: &mut SceneProxy) {
        while let Some((id, outcome)) = self
            .networking
            .fetcher
            .as_mut()
            .and_then(FetcherLink::receive)
        {
            let Some(waiting) = self.networking.net.fetching.remove(&id) else {
                continue;
            };
            match outcome {
                Ok(result) => {
                    if let Some(link) = self.link_of(waiting.index) {
                        link.send(&system_channel::result(waiting.id, result));
                    }
                }
                Err(why) => self.refuse_fetch(&waiting, &why),
            }
        }
        if self
            .networking
            .fetcher
            .as_mut()
            .is_some_and(FetcherLink::is_closed)
        {
            self.networking.fetcher = None;
            let lost: Vec<Waiting> = self
                .networking
                .net
                .fetching
                .drain()
                .map(|(_, w)| w)
                .collect();
            for waiting in lost {
                self.refuse_fetch(&waiting, "the fetcher ended");
            }
        }
        // A question is about the app in front: one that is not any
        // more is refused what it waited for.
        let open = self
            .open
            .as_ref()
            .filter(|open| open.closes_at.is_none())
            .map(|open| open.index);
        while let Some(first) = self.networking.net.asking.front()
            && Some(first.index) != open
        {
            let first = first.clone();
            self.networking.net.asking.pop_front();
            self.refuse_fetch(&first, "the app was closed before the user answered");
        }
        let wanted = self.networking.net.asking.front().cloned();
        match (&self.networking.panel, wanted) {
            (None, Some(first)) => {
                let name = self.registry[first.index].name;
                let panel = GrantPanel::new(ui, ui.viewport(), name, &first.fetch.host);
                self.networking.panel = Some(panel);
                self.arrange(ui);
            }
            (Some(_), None) => {
                if let Some(panel) = self.networking.panel.take() {
                    panel.remove(ui);
                }
                self.arrange(ui);
            }
            _ => {}
        }
    }

    /// Takes a pointer event while the question shows.
    pub(super) fn grant_pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        let answer = self
            .networking
            .panel
            .as_mut()
            .and_then(|panel| panel.pointer(ui, event));
        if let Some(allowed) = answer {
            self.answer_grant(ui, allowed);
        }
    }

    /// Takes a key while the question shows: Escape is Don't allow, and
    /// no key reaches an app.
    pub(super) fn grant_key(&mut self, ui: &mut SceneProxy, event: &KeyEvent) {
        if event.key == "Escape" && event.phase == viewwire_sdk::KeyPhase::Down {
            self.answer_grant(ui, false);
        }
    }

    fn answer_grant(&mut self, ui: &mut SceneProxy, allowed: bool) {
        if let Some(panel) = self.networking.panel.take() {
            panel.remove(ui);
        }
        let host = self
            .networking
            .net
            .asking
            .front()
            .map(|w| w.fetch.host.clone());
        if let Some(host) = host {
            eprintln!(
                "the user {} {host} for an app",
                if allowed { "allowed" } else { "did not allow" }
            );
        }
        for waiting in self.networking.net.answer(allowed) {
            if allowed {
                self.start_fetch(waiting);
            } else {
                let why = format!("the user did not allow {}", waiting.fetch.host);
                self.refuse_fetch(&waiting, &why);
            }
        }
        self.arrange(ui);
    }
}

/// Whether `permissions` let an app fetch.
pub(super) fn can_fetch(permissions: &[Permission]) -> bool {
    permissions.contains(&Permission::Net)
}

#[cfg(test)]
impl Service {
    /// Declares `hosts` for app `index`, as finishing a generated app does.
    pub(super) fn networking_declare(&mut self, index: usize, hosts: Vec<String>) {
        self.declare_hosts(index, hosts);
    }

    /// Lets a tap answer the question that shows at once.
    pub(super) fn networking_age(&mut self) {
        if let Some(panel) = &mut self.networking.panel {
            panel.age();
        }
    }
}
