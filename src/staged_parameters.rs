//! Legacy typed Box decoding; shared length declarations live in staged_length.
use crate::staged_box::BoxSpec;
use crate::staged_contract::{Failure,MAX_COORD};
#[cfg(test)]
use crate::staged_contract::MAX_REQUEST;
use crate::staged_length::request;
pub use crate::staged_length::{LengthDeclaration,Length,ParameterTable};
pub(crate) use crate::staged_length::MAX_PARAMETERS;
use serde_json::Value;

/// Retain symbolic identity separately from the independently evaluated geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct ParametricBox {
    pub dimensions: [Length; 3],
    pub center: [f64; 3],
    pub expected: BoxSpec,
}

impl ParameterTable {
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

}

fn triple(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    if a.len() != 3 { return None; }
    let xyz = [a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?];
    xyz.iter().all(|n| n.is_finite()).then_some(xyz)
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
