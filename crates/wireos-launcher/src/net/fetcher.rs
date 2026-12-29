//! The fetcher's process, `wireos-fetcher`, and the channel to it: its
//! standard input, a socket that carries JSON framed as the system
//! channel is. It is started on the first fetch of a session, in a
//! sandbox with a network, and is given nothing but the directory the
//! session's pictures go to: no key, no setting, nothing of an app's.

use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};

use serde_json::{Value, json};

use crate::descriptors::only_standard_descriptors;
use crate::limits::{Cgroup, app_rlimits};
use crate::system_channel::SystemLink;

/// The fetcher's process and the channel to it. Dropping it stops the
/// process.
pub struct FetcherLink {
    link: SystemLink,
    child: Option<Child>,
    _cgroup: Option<Cgroup>,
}

impl FetcherLink {
    /// Starts `command`, in `cgroup` if there is one, with a socket as
    /// its standard input.
    pub fn spawn(command: &mut Command, cgroup: Option<Cgroup>) -> io::Result<FetcherLink> {
        let (ours, theirs) = UnixStream::pair()?;
        if let Some(cgroup) = &cgroup {
            cgroup.place(command);
        }
        let child = only_standard_descriptors(app_rlimits(command))
            .stdin(Stdio::from(OwnedFd::from(theirs.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(theirs)))
            .stderr(Stdio::from(io::stderr().as_fd().try_clone_to_owned()?))
            .spawn()?;
        eprintln!("fetcher (process {}) started", child.id());
        Ok(FetcherLink {
            link: SystemLink::new(ours.try_clone()?, ours)?,
            child: Some(child),
            _cgroup: cgroup,
        })
    }

    /// A channel over `stream` to a fetcher that a test runs.
    #[cfg(test)]
    pub fn over(stream: UnixStream) -> io::Result<FetcherLink> {
        Ok(FetcherLink {
            link: SystemLink::new(stream.try_clone()?, stream)?,
            child: None,
            _cgroup: None,
        })
    }

    /// Asks for `url`, as `kind`, under `id`.
    pub fn fetch(&mut self, id: u64, url: &str, kind: &str) {
        let message = json!({"id": id, "url": url, "as": kind});
        self.link.send(message.to_string().as_bytes());
    }

    /// The next answer, its id and its result or error, if one came.
    pub fn receive(&mut self) -> Option<(u64, Result<Value, String>)> {
        loop {
            let message = self.link.receive()?;
            let Ok(answer) = serde_json::from_slice::<Value>(&message) else {
                continue;
            };
            let Some(id) = answer["id"].as_u64() else {
                continue;
            };
            let outcome = match answer.get("result") {
                Some(result) => Ok(result.clone()),
                None => Err(answer["error"].as_str().unwrap_or("failed").to_owned()),
            };
            return Some((id, outcome));
        }
    }

    /// Whether the fetcher has ended.
    pub fn is_closed(&mut self) -> bool {
        if let Some(child) = &mut self.child
            && matches!(child.try_wait(), Ok(Some(_)) | Err(_))
        {
            self.link.close("the fetcher ended");
        }
        self.link.is_closed()
    }
}

impl Drop for FetcherLink {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
