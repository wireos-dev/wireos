//! The agent's process, and the channel to it: its standard input, a
//! socket that carries JSON-RPC framed as the system channel is.
//!
//! The first message is `agent.start`, with the key: the key reaches the
//! agent there and nowhere else, not in its environment, its arguments,
//! or a file. The model is not in it: each `agent.prompt` names the
//! model to ask, so that a change of the setting takes effect with the
//! next prompt. What the agent writes to its standard output goes to its
//! standard error, the log.

use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};

use serde_json::json;

use super::config::ModelConfig;
use crate::descriptors::only_standard_descriptors;
use crate::limits::{Cgroup, app_rlimits};
use crate::system_channel::SystemLink;

/// The agent's process, if this end started one, and the channel to it.
/// Dropping it stops the process.
pub struct AgentLink {
    link: SystemLink,
    child: Option<Child>,
    /// The cgroup the agent runs in, with an app's limits.
    _cgroup: Option<Cgroup>,
}

impl AgentLink {
    /// Starts `command`, in `cgroup` if there is one, with a socket as
    /// its standard input, and tells it the key of `config`.
    pub fn spawn(
        command: &mut Command,
        cgroup: Option<Cgroup>,
        config: &ModelConfig,
    ) -> io::Result<AgentLink> {
        let (ours, theirs) = UnixStream::pair()?;
        if let Some(cgroup) = &cgroup {
            cgroup.place(command);
        }
        let stdout = Stdio::from(io::stderr().as_fd().try_clone_to_owned()?);
        let child = only_standard_descriptors(app_rlimits(command))
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .stdout(stdout)
            .spawn()?;
        eprintln!("agent (process {}) started", child.id());
        let mut agent = AgentLink {
            link: SystemLink::new(ours.try_clone()?, ours)?,
            child: Some(child),
            _cgroup: cgroup,
        };
        agent.start(config);
        Ok(agent)
    }

    /// A channel over `stream` to an agent that some other code runs,
    /// as a test's, which is told the key of `config`.
    pub fn over(stream: UnixStream, config: &ModelConfig) -> io::Result<AgentLink> {
        let mut agent = AgentLink {
            link: SystemLink::new(stream.try_clone()?, stream)?,
            child: None,
            _cgroup: None,
        };
        agent.start(config);
        Ok(agent)
    }

    fn start(&mut self, config: &ModelConfig) {
        let mut params = json!({"apiKey": config.api_key.expose()});
        if let Some(url) = &config.base_url {
            params["baseUrl"] = json!(url);
        }
        if config.trace {
            params["trace"] = json!(true);
        }
        if config.write_nudge {
            params["writeNudge"] = json!(true);
        }
        let message = json!({"jsonrpc": "2.0", "method": "agent.start", "params": params});
        self.link.send(message.to_string().as_bytes());
    }

    /// Sends a message to the agent.
    pub fn send(&mut self, message: &[u8]) {
        self.link.send(message);
    }

    /// The next message from the agent, if one has arrived.
    pub fn receive(&mut self) -> Option<Vec<u8>> {
        self.link.receive()
    }

    /// Whether the channel is closed: the agent has ended, or is to be
    /// stopped.
    pub fn is_closed(&mut self) -> bool {
        if let Some(child) = &mut self.child
            && matches!(child.try_wait(), Ok(Some(_)) | Err(_))
        {
            self.link.close("the agent ended");
        }
        self.link.is_closed()
    }

    /// Closes the channel and stops the agent.
    pub fn close(&mut self, why: &str) {
        self.link.close(why);
        self.stop();
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for AgentLink {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use serde_json::Value;

    use super::*;

    fn config() -> ModelConfig {
        ModelConfig::parse("api_key = \"sk-test\"\nmodel = \"a/b\"\nbase_url = \"http://x\"")
            .unwrap()
    }

    fn wait(agent: &mut AgentLink) -> Option<Value> {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if let Some(message) = agent.receive() {
                return Some(serde_json::from_slice(&message).unwrap());
            }
            if agent.is_closed() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[test]
    fn the_key_is_the_first_message_on_standard_input_without_the_model() {
        // A child that sends back what it reads.
        let mut command = Command::new("sh");
        command.args(["-c", "exec cat >&0"]);
        let mut agent = AgentLink::spawn(&mut command, None, &config()).unwrap();
        let start = wait(&mut agent).unwrap();
        assert_eq!(start["method"], "agent.start");
        assert_eq!(
            start["params"],
            json!({"apiKey": "sk-test", "baseUrl": "http://x", "writeNudge": true})
        );
        agent.send(br#"{"jsonrpc":"2.0","method":"x"}"#);
        assert_eq!(wait(&mut agent).unwrap()["method"], "x");
    }

    #[test]
    fn tracing_is_said_in_agent_start_only_when_it_is_on() {
        let mut command = Command::new("sh");
        command.args(["-c", "exec cat >&0"]);
        let traced = ModelConfig {
            trace: true,
            ..config()
        };
        let mut agent = AgentLink::spawn(&mut command, None, &traced).unwrap();
        let start = wait(&mut agent).unwrap();
        assert_eq!(start["params"]["trace"], true);
    }

    #[test]
    fn the_nudge_to_write_is_said_in_agent_start_only_when_it_is_on() {
        let mut command = Command::new("sh");
        command.args(["-c", "exec cat >&0"]);
        let plain_config = ModelConfig {
            write_nudge: false,
            ..config()
        };
        let mut plain = AgentLink::spawn(&mut command, None, &plain_config).unwrap();
        let start = wait(&mut plain).unwrap();
        assert!(start["params"].get("writeNudge").is_none());
        // On unless the variable turned it off.
        let nudged = config();
        assert!(nudged.write_nudge);
        let mut command = Command::new("sh");
        command.args(["-c", "exec cat >&0"]);
        let mut agent = AgentLink::spawn(&mut command, None, &nudged).unwrap();
        let start = wait(&mut agent).unwrap();
        assert_eq!(start["params"]["writeNudge"], true);
    }

    #[test]
    fn an_agent_that_ends_closes_the_channel() {
        let mut command = Command::new("true");
        let mut agent = AgentLink::spawn(&mut command, None, &config()).unwrap();
        assert!(wait(&mut agent).is_none());
        assert!(agent.is_closed());
    }
}
