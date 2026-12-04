//! MPOLYGON (F13): a hatch-boundary entity distinct from HATCH but documented to share its
//! boundary-path encoding (Autodesk's published "HATCH (DXF)" page: "The following group codes
//! apply to hatch and MPolygon entities"), with groups 70/71 repurposed (version / solid-fill
//! flag instead of HATCH's solid-fill flag / associativity). Imported as a Hatch so it isn't
//! silently dropped; AutoCAD's own ObjectARX reference describes AcDbMPolygon as wrapping an
//! internal AcDbHatch, so this isn't a lossy shortcut for the visible geometry and fill.

use cadcraft_doc::EntityKind;
use cadcraft_io::read_dxf;

/// A minimal MPOLYGON: one polyline-boundary loop (a 10x10 square), solid fill (group 71 = 1
/// for MPolygon, unlike HATCH where 71 is the associativity flag).
const SQUARE_SOLID: &str = concat!(
    "0\nSECTION\n2\nENTITIES\n",
    "0\nMPOLYGON\n8\n0\n70\n1\n71\n1\n91\n1\n",
    "92\n3\n72\n0\n73\n1\n93\n4\n",
    "10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n",
    "97\n0\n",
    "0\nENDSEC\n0\nEOF\n",
);

fn first(text: &str) -> EntityKind {
    let d = read_dxf(text.as_bytes()).expect("read");
    d.model.iter().next().expect("one entity").kind.clone()
}

#[test]
fn mpolygon_is_read_as_a_solid_hatch_not_dropped() {
    let EntityKind::Hatch(h) = first(SQUARE_SOLID) else { panic!("MPOLYGON should import as a Hatch") };
    assert!(h.solid, "group 71 is MPolygon's solid-fill flag, not HATCH's associativity");
    assert!(!h.associative, "MPolygon has no associativity of its own");
    assert_eq!(h.loops.len(), 1);
    assert_eq!(h.loops[0].vertices.len(), 4);
}

#[test]
fn mpolygon_pattern_fill_reads_its_own_pattern_name_and_scale() {
    let text = concat!(
        "0\nSECTION\n2\nENTITIES\n",
        "0\nMPOLYGON\n8\n0\n2\nANSI31\n70\n1\n71\n0\n41\n2.5\n52\n45\n91\n1\n",
        "92\n3\n72\n0\n73\n1\n93\n4\n",
        "10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n",
        "97\n0\n",
        "0\nENDSEC\n0\nEOF\n",
    );
    let EntityKind::Hatch(h) = first(text) else { panic!("MPOLYGON should import as a Hatch") };
    assert!(!h.solid, "group 71 = 0: no solid fill");
    assert_eq!(h.pattern, "ANSI31");
    assert!((h.scale - 2.5).abs() < 1e-9);
    assert!((h.angle.to_degrees() - 45.0).abs() < 1e-9);
}

#[test]
fn hostile_mpolygon_with_no_boundary_data_does_not_panic() {
    // No 91 tag at all, and a 91 claiming far more loops than the file holds: both must be
    // skipped, never panic (never-crash).
    for text in [
        "0\nSECTION\n2\nENTITIES\n0\nMPOLYGON\n8\n0\n70\n1\n71\n1\n0\nENDSEC\n0\nEOF\n",
        "0\nSECTION\n2\nENTITIES\n0\nMPOLYGON\n8\n0\n91\n999999999\n92\n2\n93\n99999\n0\nENDSEC\n0\nEOF\n",
    ] {
        let d = read_dxf(text.as_bytes()).expect("a malformed MPOLYGON must not fail the whole read");
        assert!(d.model.iter().next().is_none(), "no boundary data: the entity is dropped, not fabricated");
    }
}
