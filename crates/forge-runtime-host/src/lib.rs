//! Reusable Wasmtime host for the shared Forge runtime.
#[cfg(feature="execution")]
#[path="../../../src/staged_contract.rs"]
mod staged_contract;
#[cfg(feature="staged-abi")]
#[path="../../../src/staged_length.rs"]
mod staged_length;
#[cfg(feature="staged-abi")]
#[path="../../../src/staged_box.rs"]
pub mod staged_box;
#[cfg(feature="staged-abi")]
#[path="../../../src/staged_parameters.rs"]
pub mod staged_parameters;
#[cfg(feature="staged-abi")]
#[path="../../../src/staged_holes.rs"]
pub mod staged_holes;
#[cfg(feature="staged-abi")]
pub mod staging;
#[cfg(feature="execution")]
pub mod named_callback;
#[cfg(feature="execution")]
#[path="../../../src/transport_limits.rs"]
mod transport_limits;
#[cfg(feature="execution")]
mod host_core;
#[cfg(feature="execution")]
mod consumer;
#[cfg(feature="execution")]
pub use consumer::*;
#[cfg(feature="staged-abi")]
pub mod named_policy;

mod source_input;
mod validation_service;
pub use validation_service::{ValidationMode,validate_source,validate_project};
#[doc(hidden)]
pub mod policy;
pub use source_input::{SourceValidator,ValidationError,ValidationResult};
#[cfg(feature="qualification")]
#[doc(hidden)]
pub use source_input::run as qualify_source_input;

#[cfg(feature="qualification")]
#[doc(hidden)]
pub fn checkpoint(path:&std::path::Path,evidence:&serde_json::Value)->Result<(),String>{
    // Retain the last complete report even if the outer process deadline kills the host.
    let temporary=path.with_extension("checkpoint");
    std::fs::write(&temporary,serde_json::to_vec_pretty(evidence).map_err(policy::string)?).map_err(policy::string)?;
    std::fs::rename(temporary,path).map_err(policy::string)
}


#[path="../../../src/project_source.rs"]
pub mod project_source;

#[cfg(feature="project-preprocessor")]
pub mod project_preprocessor;
