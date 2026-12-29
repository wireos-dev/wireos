//! The agent: a process of the system's, apart from this one, that holds
//! the model's key, asks the model, and calls the open app's tools
//! through this service (design decision 34, `docs/llm-integration.md`).

pub mod config;
mod process;
pub mod prompts;

pub use config::{ApiKey, MODEL_CONFIG_VARIABLE, ModelConfig};
pub use process::AgentLink;
pub use prompts::{Prompts, State};
