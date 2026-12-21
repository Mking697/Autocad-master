//! CENTERMARK/CENTERLINE associativity (the F19 prerequisite in `docs/gaps.md`) persists
//! across a DXF save/load: the `CenterAssoc` record travels as `CADCRAFT` xdata on the `Line`
//! entity it belongs to, keyed by that line's handle, so a reloaded drawing keeps following its
//! source circle/arc or source lines exactly as it did before the round trip.

use cadcraft_doc::{CenterAssoc, CenterAssocKind, CenterAxis, Circle, Common, Drawing, EntityKind, Handle, Line, Space};
use cadcraft_geom::Vec2;
use cadcraft_io::{read_dxf, write_dxf};

fn circle_with_mark() -> (Drawing, Handle, Handle, Handle) {
    let mut d = Drawing::new_imperial();
    let c = d.add(&Space::Model, Common::default(), EntityKind::Circle(Circle { center: Vec2::ZERO.to3(0.0), radius: 2.0 })).unwrap();
    let center_lt = || Common { linetype: "CENTER".into(), ..Common::default() };
    let h1 =
        d.add(&Space::Model, center_lt(), EntityKind::Line(Line { a: Vec2::new(-2.12, 0.0).to3(0.0), b: Vec2::new(2.12, 0.0).to3(0.0) })).unwrap();
    d.center_assoc.insert(h1, CenterAssoc { kind: CenterAssocKind::Mark, sources: vec![c], axis: Some(CenterAxis::X), ext: 0.12 });
    let h2 =
        d.add(&Space::Model, center_lt(), EntityKind::Line(Line { a: Vec2::new(0.0, -2.12).to3(0.0), b: Vec2::new(0.0, 2.12).to3(0.0) })).unwrap();
    d.center_assoc.insert(h2, CenterAssoc { kind: CenterAssocKind::Mark, sources: vec![c], axis: Some(CenterAxis::Y), ext: 0.12 });
    (d, c, h1, h2)
}

#[test]
fn centermark_assoc_survives_dxf_round_trip() {
    let (d, c, h1, h2) = circle_with_mark();
    assert_eq!(d.center_assoc.len(), 2);
    let text = write_dxf(&d);
    let back = read_dxf(text.as_bytes()).unwrap();
    assert_eq!(back.center_assoc.len(), 2);
    let ca1 = back.center_assoc.get(&h1).expect("arm 1 associativity kept its handle");
    assert_eq!(ca1.kind, CenterAssocKind::Mark);
    assert_eq!(ca1.sources, vec![c]);
    assert_eq!(ca1.axis, Some(CenterAxis::X));
    assert!((ca1.ext - 0.12).abs() < 1e-9);
    let ca2 = back.center_assoc.get(&h2).expect("arm 2 associativity kept its handle");
    assert_eq!(ca2.axis, Some(CenterAxis::Y));
    // The plain LINE geometry itself (what other DXF readers see) is unaffected.
    let EntityKind::Line(l1) = &back.entity(h1).unwrap().kind else { unreachable!() };
    assert!((l1.a.x + 2.12).abs() < 1e-9 && (l1.b.x - 2.12).abs() < 1e-9);
}

#[test]
fn centerline_assoc_survives_dxf_round_trip() {
    let mut d = Drawing::new_imperial();
    let l1 = d
        .add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec2::new(0.0, 0.0).to3(0.0), b: Vec2::new(10.0, 0.0).to3(0.0) }))
        .unwrap();
    let l2 = d
        .add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec2::new(10.0, 4.0).to3(0.0), b: Vec2::new(0.0, 4.0).to3(0.0) }))
        .unwrap();
    let cl = d
        .add(
            &Space::Model,
            Common { linetype: "CENTER".into(), ..Common::default() },
            EntityKind::Line(Line { a: Vec2::new(-0.12, 2.0).to3(0.0), b: Vec2::new(10.12, 2.0).to3(0.0) }),
        )
        .unwrap();
    d.center_assoc.insert(cl, CenterAssoc { kind: CenterAssocKind::Line, sources: vec![l1, l2], axis: None, ext: 0.12 });
    let text = write_dxf(&d);
    let back = read_dxf(text.as_bytes()).unwrap();
    let ca = back.center_assoc.get(&cl).expect("center line kept its associativity");
    assert_eq!(ca.kind, CenterAssocKind::Line);
    assert_eq!(ca.sources, vec![l1, l2]);
    assert!((ca.ext - 0.12).abs() < 1e-9);
}

/// A line with malformed CENTERASSOC xdata (truncated / wrong field count) reads as a plain
/// line instead of panicking or producing a half-formed association.
#[test]
fn malformed_center_assoc_xdata_does_not_panic() {
    let mut text = write_dxf(&circle_with_mark().0);
    // Corrupt every "CENTERASSOC" marker so the reader must fall back gracefully.
    text = text.replace("CENTERASSOC", "CENTERASSOC_X");
    let back = read_dxf(text.as_bytes()).unwrap();
    assert!(back.center_assoc.is_empty());
    assert!(back.model.iter().any(|e| matches!(e.kind, EntityKind::Line(_))));
}
