//! Shared runtime contract. No UI, WIT, MCP, filesystem or process orchestration.
mod contract;
pub use contract::{Host, HostError, Request, RuntimeError, MAX_SOURCE_BYTES};

#[cfg(feature = "interpreter")]
mod interpreter;
#[cfg(feature = "interpreter")]
pub use interpreter::{compile, execute};

mod staged_contract;
mod staged_length;
pub mod staged_box;

pub mod staged_parameters;

pub mod staged_holes;

#[cfg(test)]
mod project_source;
