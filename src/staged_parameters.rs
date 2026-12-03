//! Preparatory typed length contract. No CAD execution or publication authority.
use crate::staged_box::{BoxSpec, Failure, strict_object};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

const MAX_REQUEST: usize = 4096;
const MAX_PARAMETERS: usize = 16;
const MAX_DIM: f64 = 1000.0;
const MAX_COORD: f64 = 10000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct LengthDeclaration { name: String, value: f64 }

impl LengthDeclaration {
    pub fn name(&self) -> &str { &self.name }
    pub fn value(&self) -> f64 { self.value }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Length { Literal(f64), Reference(String) }

/// Retain symbolic identity separately from the independently evaluated geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct ParametricBox {
    pub dimensions: [Length; 3],
    pub center: [f64; 3],
    pub expected: BoxSpec,
}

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

    /// Step0077 symbolic Box: direct declared lengths and literal center only.
    pub fn decode_box(&self, raw: &[u8]) -> Result<ParametricBox, Failure> {
        let p = request(raw)?;
        if p.len() != 6 || p.get("operation").and_then(Value::as_str) != Some("new") {
            return Err(Failure::Policy);
        }
        let name = p.get("body_name").and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 64
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
            .ok_or(Failure::Policy)?;
        let center = p.get("center").and_then(triple).ok_or(Failure::Policy)?;
        let (length, x) = self.resolve(p.get("length").ok_or(Failure::Policy)?)?;
        let (width, y) = self.resolve(p.get("width").ok_or(Failure::Policy)?)?;
        let (height, z) = self.resolve(p.get("height").ok_or(Failure::Policy)?)?;
        let sizes = [x, y, z];
        let corner = std::array::from_fn(|i| center[i] - sizes[i] / 2.0);
        if (0..3).any(|i| center[i].abs() > MAX_COORD
            || corner[i].abs() > MAX_COORD || (corner[i] + sizes[i]).abs() > MAX_COORD) {
            return Err(Failure::Policy);
        }
        Ok(ParametricBox { dimensions: [length, width, height], center,
            expected: BoxSpec { length:x, width:y, height:z, corner, body_name:name.into() } })
    }

    fn available(&self, name: &str) -> Result<(), Failure> {
        if self.confirmed.contains_key(name) { return Err(Failure::Policy); }
        if self.confirmed.len() >= MAX_PARAMETERS { return Err(Failure::Quota); }
        Ok(())
    }

    fn resolve(&self, v: &Value) -> Result<(Length, f64), Failure> {
        if let Some(n) = v.as_f64().filter(|n| valid_dim(*n)) {
            return Ok((Length::Literal(n), n));
        }
        let name = v.as_str().filter(|s| valid_name(s)).ok_or(Failure::Policy)?;
        let n = *self.confirmed.get(name).ok_or(Failure::Policy)?;
        Ok((Length::Reference(name.into()), n))
    }
}

fn request(raw: &[u8]) -> Result<Map<String, Value>, Failure> {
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

fn triple(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    if a.len() != 3 { return None; }
    let xyz = [a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?];
    xyz.iter().all(|n| n.is_finite()).then_some(xyz)
}

fn close(observed: Option<f64>, expected: f64) -> bool {
    observed.is_some_and(|n| n.is_finite()
        && (n - expected).abs() <= 1e-9_f64.max(expected.abs() * 1e-10))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const DECL: &[u8] = br#"{"name":"width_mm","expression":60,"unit":"mm"}"#;
    const ACK: &[u8] = br#"{"name":"width_mm","unit":"mm","value":60,"display_value":60}"#;
    const BOX: &[u8] = br#"{"length":"width_mm","width":40,"height":10,"center":[0,0,0],"operation":"new","body_name":"Body"}"#;

    #[test]
    fn exact_ack_and_direct_reference() {
        let mut table = ParameterTable::default();
        let d = table.prepare(DECL).unwrap();
        assert_eq!((d.name(),d.value()),("width_mm",60.0));
        assert_eq!(table.decode_box(BOX).unwrap_err(),Failure::Policy);
        table.confirm(d,ACK).unwrap();
        let model = table.decode_box(BOX).unwrap();
        assert_eq!(model.dimensions,[Length::Reference("width_mm".into()),Length::Literal(40.0),Length::Literal(10.0)]);
        assert_eq!(model.expected,BoxSpec{length:60.,width:40.,height:10.,corner:[-30.,-20.,-5.],body_name:"Body".into()});
        assert_eq!(table.prepare(DECL).unwrap_err(),Failure::Policy);
    }

    #[test]
    fn malformed_declarations_and_wrong_ack_never_confirm() {
        let mut table=ParameterTable::default();
        for raw in [
            br#"{"name":"x","name":"x","expression":10,"unit":"mm"}"#.as_slice(),
            br#"{"name":"x","expression":10,"unit":"mm","extra":0}"#,
            br#"{"name":"../x","expression":10,"unit":"mm"}"#,
            br#"{"name":"1x","expression":10,"unit":"mm"}"#,
            br#"{"name":"x","expression":"10","unit":"mm"}"#,
            br#"{"name":"x","expression":"width_mm * 2","unit":"mm"}"#,
            br#"{"name":"x","expression":true,"unit":"mm"}"#,
            br#"{"name":"x","expression":0,"unit":"mm"}"#,
            br#"{"name":"x","expression":-1,"unit":"mm"}"#,
            br#"{"name":"x","expression":1001,"unit":"mm"}"#,
            br#"{"name":"x","expression":1e999,"unit":"mm"}"#,
            br#"{"name":"x","expression":10,"unit":"deg"}"#,
        ] {
            assert_eq!(table.prepare(raw).unwrap_err(),Failure::Policy);
        }
        assert_eq!(table.prepare(&vec![b'x';MAX_REQUEST+1]).unwrap_err(),Failure::Quota);
        for raw in [
            br#"{"name":"other","unit":"mm","value":60,"display_value":60}"#.as_slice(),
            br#"{"name":"width_mm","unit":"cm","value":60,"display_value":60}"#,
            br#"{"name":"width_mm","unit":"mm","value":59,"display_value":60}"#,
            br#"{"name":"width_mm","unit":"mm","value":60,"display_value":59}"#,
            br#"{"name":"width_mm","unit":"mm","value":60,"value":60,"display_value":60}"#,
            br#"{"name":"width_mm","unit":"mm","value":60,"display_value":60,"extra":0}"#,
            br#"{}"#,
        ] {
            let d=table.prepare(DECL).unwrap();
            assert_eq!(table.confirm(d,raw),Err(Failure::Host));
            assert!(table.is_empty());
        }
    }

    #[test]
    fn rejects_non_direct_expressions_and_invalid_geometry() {
        let mut table=ParameterTable::default();
        let d=table.prepare(DECL).unwrap();
        table.confirm(d,ACK).unwrap();
        let baseline:Value=serde_json::from_slice(BOX).unwrap();
        for (field,value) in [
            ("length",json!("width_mm * 2")),("length",json!("other_mm")),
            ("width",json!(0)),("height",json!(1001)),("height",json!(true)),
            ("center",json!([10000,0,0])),("center",json!(["width_mm",0,0])),
            ("center",json!([0,0])),("operation",json!("cut")),("body_name",json!("../B")),
        ] {
            let mut invalid=baseline.clone();
            invalid[field]=value;
            assert_eq!(table.decode_box(&serde_json::to_vec(&invalid).unwrap()).unwrap_err(),Failure::Policy);
        }
        let mut extra=baseline;
        extra["corner"]=json!([0,0,0]);
        assert_eq!(table.decode_box(&serde_json::to_vec(&extra).unwrap()).unwrap_err(),Failure::Policy);
        assert_eq!(table.len(),1);
    }

    #[test]
    fn quota_and_duplicate_confirmation() {
        let mut table=ParameterTable::default();
        let d=table.prepare(DECL).unwrap();
        table.confirm(d.clone(),ACK).unwrap();
        assert_eq!(table.confirm(d,ACK),Err(Failure::Policy));
        for i in 1..MAX_PARAMETERS {
            let name=format!("p{i}");
            let raw=serde_json::to_vec(&json!({"name":name,"expression":10,"unit":"mm"})).unwrap();
            let ack=serde_json::to_vec(&json!({"name":name,"unit":"mm","value":10,"display_value":10})).unwrap();
            let d=table.prepare(&raw).unwrap();
            table.confirm(d,&ack).unwrap();
        }
        assert_eq!(table.len(),MAX_PARAMETERS);
        assert_eq!(table.prepare(br#"{"name":"overflow","expression":10,"unit":"mm"}"#).unwrap_err(),Failure::Quota);
    }
}
