//! A dimension's text height, arrow size, overall scale and precision set from Properties
//! (`properties.set`) are per-dimension overrides, as in AutoCAD's Properties palette (#1259).

use cadcraft_engine::Session;
use cadcraft_engine::doc::{Dimension, EntityKind};
use cadcraft_engine::render::DimGeometry;
use serde_json::json;

fn dims(s: &Session) -> Vec<(String, Dimension, DimGeometry)> {
    let d = s.doc().unwrap();
    d.model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Dimension(dm) => Some((e.handle.hex(), dm.clone(), cadcraft_engine::render::dimension_in(d, dm))),
            _ => None,
        })
        .collect()
}

#[test]
fn properties_override_one_dimensions_text_height_arrows_scale_and_precision() {
    let mut s = Session::new();
    s.script("dimlinear 0,0 10,0 5,-3\ndimlinear 0,10 20,10 5,13\n").unwrap();
    let before = dims(&s);
    let (h, _, g0) = &before[0];
    let base_height = g0.text_height;
    s.execute("properties.set", &json!({ "handles": [h], "textHeight": 5.0, "arrowSize": 0.0, "dimScale": 2.0, "precision": 3 })).unwrap();
    let after = dims(&s);
    let (_, dm, g) = &after[0];
    assert_eq!(dm.overrides.get("textHeight"), Some(&json!(5.0)));
    assert_eq!(dm.overrides.get("arrowSize"), Some(&json!(0.0)));
    assert_eq!(dm.overrides.get("scale"), Some(&json!(2.0)));
    assert_eq!(dm.overrides.get("decimals"), Some(&json!(3)));
    // The text is drawn 5 × the overall scale high and shows three decimals.
    assert!((g.text_height - 10.0).abs() < 1e-9, "{} (was {base_height})", g.text_height);
    assert_eq!(g.value, "10.000");
    // The other dimension is left alone.
    assert!(after[1].1.overrides.is_empty());
    assert!((after[1].2.text_height - before[1].2.text_height).abs() < 1e-12);
}

#[test]
fn bad_values_change_nothing() {
    let mut s = Session::new();
    s.script("dimlinear 0,0 10,0 5,-3\n").unwrap();
    let h = dims(&s)[0].0.clone();
    for p in [json!({ "textHeight": 0.0 }), json!({ "dimScale": -1.0 }), json!({ "arrowSize": "big" }), json!({ "precision": 9 })] {
        let mut p = p;
        p["handles"] = json!([h]);
        assert!(s.execute("properties.set", &p).is_err(), "{p}");
    }
    assert!(dims(&s)[0].1.overrides.is_empty());
}

/// The Properties palette's Lines & Arrows / Text / Primary Units / Tolerances groups also set
/// per-dimension overrides, coerced and range-checked the same way DIMOVERRIDE validates
/// DimStyle fields (#1259).
#[test]
fn properties_override_the_grouped_dimstyle_fields() {
    let mut s = Session::new();
    s.script("dimlinear 0,0 10,0 5,-3\n").unwrap();
    let h = dims(&s)[0].0.clone();
    s.execute(
        "properties.set",
        &json!({
            "handles": [h],
            "extOffset": 0.5,
            "dimLineColor": "red",
            "textStyle": "Standard",
            "linearUnit": 4,
            "tolerance": true,
            "tolPlus": 0.1,
            "tolMinus": 0.05,
        }),
    )
    .unwrap();
    let dm = dims(&s)[0].1.clone();
    assert_eq!(dm.overrides.get("extOffset"), Some(&json!(0.5)));
    assert_eq!(dm.overrides.get("dimLineColor"), Some(&json!({ "kind": "index", "value": 1 })));
    assert_eq!(dm.overrides.get("linearUnit"), Some(&json!(4)));
    assert_eq!(dm.overrides.get("tolerance"), Some(&json!(true)));
    assert_eq!(dm.overrides.get("tolPlus"), Some(&json!(0.1)));
    assert_eq!(dm.overrides.get("tolMinus"), Some(&json!(0.05)));

    // Out-of-range values for these fields are refused, like the existing explicit ones.
    assert!(s.execute("properties.set", &json!({ "handles": [h], "tickSize": -1.0 })).is_err());
}

/// Fit, Angular Dimensions and Alternate Units group fields are also per-dimension overrides
/// (#1259), on top of the extra Tolerances fields (DIMTDEC/DIMTFAC/DIMTZIN/DIMTOLJ).
#[test]
fn properties_override_fit_angular_alternate_and_tolerance_fields() {
    let mut s = Session::new();
    s.script("dimlinear 0,0 10,0 5,-3\n").unwrap();
    let h = dims(&s)[0].0.clone();
    s.execute(
        "properties.set",
        &json!({
            "handles": [h],
            "fit": 2,
            "textInside": true,
            "suppressOutsideArrows": true,
            "forceLineInside": true,
            "userPositionedText": true,
            "textMove": 1,
            "textVerticalPos": 1.5,
            "angularDecimals": 2,
            "angularUnit": 1,
            "angularZeroSuppression": 3,
            "alt": true,
            "altFactor": 25.4,
            "altDecimals": 2,
            "altPost": "mm",
            "altRound": 0.1,
            "altUnit": 2,
            "altZeroSuppression": 0,
            "tolDecimals": 2,
            "tolScale": 1.5,
            "tolZeroSuppression": 1,
            "tolJust": 1,
        }),
    )
    .unwrap();
    let dm = dims(&s)[0].1.clone();
    assert_eq!(dm.overrides.get("fit"), Some(&json!(2)));
    assert_eq!(dm.overrides.get("textInside"), Some(&json!(true)));
    assert_eq!(dm.overrides.get("suppressOutsideArrows"), Some(&json!(true)));
    assert_eq!(dm.overrides.get("forceLineInside"), Some(&json!(true)));
    assert_eq!(dm.overrides.get("userPositionedText"), Some(&json!(true)));
    assert_eq!(dm.overrides.get("textMove"), Some(&json!(1)));
    assert_eq!(dm.overrides.get("textVerticalPos"), Some(&json!(1.5)));
    assert_eq!(dm.overrides.get("angularDecimals"), Some(&json!(2)));
    assert_eq!(dm.overrides.get("angularUnit"), Some(&json!(1)));
    assert_eq!(dm.overrides.get("angularZeroSuppression"), Some(&json!(3)));
    assert_eq!(dm.overrides.get("alt"), Some(&json!(true)));
    assert_eq!(dm.overrides.get("altFactor"), Some(&json!(25.4)));
    assert_eq!(dm.overrides.get("altDecimals"), Some(&json!(2)));
    assert_eq!(dm.overrides.get("altPost"), Some(&json!("mm")));
    assert_eq!(dm.overrides.get("altRound"), Some(&json!(0.1)));
    assert_eq!(dm.overrides.get("altUnit"), Some(&json!(2)));
    assert_eq!(dm.overrides.get("altZeroSuppression"), Some(&json!(0)));
    assert_eq!(dm.overrides.get("tolDecimals"), Some(&json!(2)));
    assert_eq!(dm.overrides.get("tolScale"), Some(&json!(1.5)));
    assert_eq!(dm.overrides.get("tolZeroSuppression"), Some(&json!(1)));
    assert_eq!(dm.overrides.get("tolJust"), Some(&json!(1)));

    // The renderer actually computes a second, alternate-unit measurement when `alt` is on
    // (crates/render/src/dim.rs `[altFactor×value]` suffix) — not just a stored style flag.
    let (_, _, g) = &dims(&s)[0];
    assert!(g.value.contains('['), "alt units should render a bracketed alternate measurement: {}", g.value);

    // Out of range values for the new fields are refused the same way.
    assert!(s.execute("properties.set", &json!({ "handles": [h], "fit": 4 })).is_err());
    assert!(s.execute("properties.set", &json!({ "handles": [h], "angularZeroSuppression": 4 })).is_err());
    assert!(s.execute("properties.set", &json!({ "handles": [h], "tolJust": 3 })).is_err());
}
