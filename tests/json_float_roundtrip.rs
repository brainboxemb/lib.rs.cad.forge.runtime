//! Generic JSON transport regression, independent of CAD models.

#[test]
fn decimal_json_decoding_matches_correctly_rounded_binary64() {
    for decimal in [
        "-14.981562499999999",
        "14.981562499999999",
        "0.10000000000000002",
        "1.0000000000000002",
        "2.2250738585072014e-308",
        "2.225073858507201e-308",
        "5e-324",
        "-5e-324",
        "1.7976931348623157e308",
        "-1.7976931348623157e308",
        "-0.0",
    ] {
        let expected = decimal.parse::<f64>().unwrap();
        let actual: serde_json::Value = serde_json::from_str(decimal).unwrap();
        assert_eq!(
            actual.as_f64().unwrap().to_bits(),
            expected.to_bits(),
            "decimal {decimal}"
        );
    }
    let observed: serde_json::Value =
        serde_json::from_str("-14.981562499999999").unwrap();
    assert_eq!(observed.as_f64().unwrap().to_bits(), 0xc02d_f68f_5c28_f5c2);
}

#[test]
fn finite_json_serialization_preserves_binary64_bits() {
    for value in [
        0.0_f64,
        -0.0,
        0.1,
        1.0,
        -14.981562499999999,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        f64::from_bits(f64::MIN_POSITIVE.to_bits() - 1),
        f64::from_bits(f64::MIN_POSITIVE.to_bits() + 1),
        f64::MAX,
        -f64::MAX,
        f64::from_bits(0xc02d_f68f_5c28_f5c1),
        f64::from_bits(0xc02d_f68f_5c28_f5c2),
        f64::from_bits(0xc02d_f68f_5c28_f5c3),
    ] {
        let wire = serde_json::to_string(&value).unwrap();
        let decoded: serde_json::Value = serde_json::from_str(&wire).unwrap();
        assert_eq!(decoded.as_f64().unwrap().to_bits(), value.to_bits(), "{wire}");
    }
}
