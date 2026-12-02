//! Transport-neutral runtime input and host callback.
use serde_json::Value;

pub const MAX_SOURCE_BYTES: usize = 64 * 1024;

#[derive(Debug)]
pub struct Request<'a> {
    pub source: &'a str,
    pub filename: &'a str,
}

impl Request<'_> {
    pub fn validate(&self) -> Result<(), RuntimeError> {
        if self.source.trim().is_empty() || self.source.len() > MAX_SOURCE_BYTES {
            return Err(RuntimeError("Source must contain 1–65536 UTF-8 bytes".into()));
        }
        if self.filename.is_empty() || self.filename.len() > 1024 || self.filename.contains('\0') {
            return Err(RuntimeError("Invalid source identity".into()));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct RuntimeError(pub String);

/// Preserve the host's authoritative permission denial separately from command failure.
#[derive(Debug)]
pub enum HostError {
    PermissionDenied(String),
    CommandFailed(String),
}

/// Consumers authorize calls and own transaction boundaries; this is not a permission grant.
pub trait Host {
    fn call(&self, command: &str, params: Value) -> Result<Value, HostError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_identity_and_size() {
        let request = Request { source: "Box(1,2,3)", filename: "document://test/model.py" };
        assert!(request.validate().is_ok());
        assert!(Request { source: "", ..request }.validate().is_err());
        assert!(Request { filename: "", ..request }.validate().is_err());
        assert!(Request { source: &"é".repeat(MAX_SOURCE_BYTES), ..request }.validate().is_err());
    }
}
