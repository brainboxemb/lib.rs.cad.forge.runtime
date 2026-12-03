//! Experimental reusable Wasmtime host for the shared Forge runtime.
#[cfg(feature="staged-abi")]
#[path="../../../src/staged_box.rs"]
pub mod staged_box;
#[cfg(feature="staged-abi")]
pub mod staging;
