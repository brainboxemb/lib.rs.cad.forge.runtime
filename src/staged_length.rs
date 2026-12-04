//! Shared confirmed length declarations and direct reference resolution. No geometry.
use crate::staged_contract::{Failure,MAX_REQUEST,MAX_DIM,strict_object};
use serde_json::{Map,Value};
use std::collections::BTreeMap;

pub(crate) const MAX_PARAMETERS: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct LengthDeclaration { name: String, value: f64 }

impl LengthDeclaration {
    pub fn name(&self) -> &str { &self.name }
    pub fn value(&self) -> f64 { self.value }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Length { Literal(f64), Reference(String) }

/// One transaction's confirmed literal lengths. The owner must manage pending
/// commands and fatal failures; this helper does not implement a transaction.
#[derive(Default)]
pub struct ParameterTable { confirmed: BTreeMap<String, f64> }

impl ParameterTable {
    pub fn len(&self) -> usize { self.confirmed.len() }
    pub fn is_empty(&self) -> bool { self.confirmed.is_empty() }

    pub fn prepare(&self, raw: &[u8]) -> Result<LengthDeclaration, Failure> {
        let p = request(raw)?;
        if p.len() != 3 || p.get("unit").and_then(Value::as_str) != Some("mm") {
            return Err(Failure::Policy);
        }
        let name = p.get("name").and_then(Value::as_str)
            .filter(|s| valid_name(s)).ok_or(Failure::Policy)?;
        let value = p.get("expression").and_then(Value::as_f64)
            .filter(|n| valid_dim(*n)).ok_or(Failure::Policy)?;
        self.available(name)?;
        Ok(LengthDeclaration { name: name.into(), value })
    }

    /// Insert only after an exact normalized native reply.
    pub fn confirm(&mut self, d: LengthDeclaration, raw: &[u8]) -> Result<(), Failure> {
        self.available(&d.name)?;
        if raw.len() > MAX_REQUEST { return Err(Failure::Quota); }
        let p = strict_object(raw).ok_or(Failure::Host)?;
        if p.len() != 4 || p.get("name").and_then(Value::as_str) != Some(d.name.as_str())
            || p.get("unit").and_then(Value::as_str) != Some("mm")
            || !close(p.get("value").and_then(Value::as_f64), d.value)
            || !close(p.get("display_value").and_then(Value::as_f64), d.value) {
            return Err(Failure::Host);
        }
        self.confirmed.insert(d.name, d.value);
        Ok(())
    }

        fn available(&self, name: &str) -> Result<(), Failure> {
        if self.confirmed.contains_key(name) { return Err(Failure::Policy); }
        if self.confirmed.len() >= MAX_PARAMETERS { return Err(Failure::Quota); }
        Ok(())
    }

    pub(crate) fn resolve(&self, v: &Value) -> Result<(Length, f64), Failure> {
        if let Some(n) = v.as_f64().filter(|n| valid_dim(*n)) {
            return Ok((Length::Literal(n), n));
        }
        let name = v.as_str().filter(|s| valid_name(s)).ok_or(Failure::Policy)?;
        let n = *self.confirmed.get(name).ok_or(Failure::Policy)?;
        Ok((Length::Reference(name.into()), n))
    }
}

pub(crate) fn request(raw: &[u8]) -> Result<Map<String, Value>, Failure> {
    if raw.len() > MAX_REQUEST { return Err(Failure::Quota); }
    strict_object(raw).ok_or(Failure::Policy)
}

fn valid_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 64
        && bytes.next().is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn valid_dim(n: f64) -> bool { n.is_finite() && n > 0.0 && n <= MAX_DIM }

fn close(observed: Option<f64>, expected: f64) -> bool {
    observed.is_some_and(|n| n.is_finite()
        && (n - expected).abs() <= 1e-9_f64.max(expected.abs() * 1e-10))
}

