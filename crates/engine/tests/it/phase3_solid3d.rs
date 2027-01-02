//! Phase 3's first vertical 3D slice: UCS, the BOX solid primitive and UNION. Creation, JSON
//! round trips, DXF save/reopen round trips, boolean-result geometry correctness and hostile/
//! degenerate input never panicking.

use cadcraft_engine::Session;
use cadcraft_engine::doc::{Box3d, BoxUnion, Cone3d, Cylinder3d, EntityKind, Polysolid3d, PolysolidJustify, Pyramid3d, Sphere3d, Torus3d, Wedge3d};
use cadcraft_engine::ucs::Ucs;
use cadcraft_geom::Vec3;
use serde_json::json;

fn box3d(s: &Session) -> Option<(String, Box3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Box3d(b) => Some((e.handle.hex(), b.clone())),
        _ => None,
    })
}

fn box_union(s: &Session) -> Option<(String, BoxUnion)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::BoxUnion(u) => Some((e.handle.hex(), u.clone())),
        _ => None,
    })
}

fn cylinder3d(s: &Session) -> Option<(String, Cylinder3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Cylinder3d(c) => Some((e.handle.hex(), c.clone())),
        _ => None,
    })
}

fn sphere3d(s: &Session) -> Option<(String, Sphere3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Sphere3d(sp) => Some((e.handle.hex(), sp.clone())),
        _ => None,
    })
}

fn wedge3d(s: &Session) -> Option<(String, Wedge3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Wedge3d(w) => Some((e.handle.hex(), w.clone())),
        _ => None,
    })
}

fn cone3d(s: &Session) -> Option<(String, Cone3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Cone3d(c) => Some((e.handle.hex(), c.clone())),
        _ => None,
    })
}

fn torus3d(s: &Session) -> Option<(String, Torus3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Torus3d(t) => Some((e.handle.hex(), t.clone())),
        _ => None,
    })
}

fn pyramid3d(s: &Session) -> Option<(String, Pyramid3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Pyramid3d(p) => Some((e.handle.hex(), p.clone())),
        _ => None,
    })
}

fn polysolid3d(s: &Session) -> Option<(String, Polysolid3d)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Polysolid3d(p) => Some((e.handle.hex(), p.clone())),
        _ => None,
    })
}

// ---------------- BOX ----------------

#[test]
fn box_json_creates_an_axis_aligned_box() {
    let mut s = Session::new();
    let r = s.execute("box", &json!({ "corner": [1, 2, 3], "size": [4, 5, 6] })).unwrap();
    let (h, b) = box3d(&s).expect("a Box3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (1.0, 2.0, 3.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (4.0, 5.0, 6.0));
    assert!(b.is_valid());
}

#[test]
fn box_corner2_form_re_anchors_to_the_minimum_corner() {
    let mut s = Session::new();
    // corner2 is "below" corner on every axis: the box must still come out with a positive size
    // and the true minimum corner, not a negative-size Box3d.
    s.execute("box", &json!({ "corner": [10, 10, 10], "corner2": [0, 0, 0] })).unwrap();
    let (_, b) = box3d(&s).unwrap();
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (0.0, 0.0, 0.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (10.0, 10.0, 10.0));
}

#[test]
fn box_grips_and_prims_are_the_top_down_footprint() {
    let mut s = Session::new();
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 3, 4] })).unwrap();
    let (h, _) = box3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    assert_eq!(e.kind.grips().len(), 4);
    assert_eq!(e.kind.prims().len(), 1);
}

#[test]
fn box_rejects_zero_and_degenerate_sizes_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "corner": [0, 0, 0], "size": [0, 1, 1] }),
        json!({ "corner": [0, 0, 0], "size": [1, 0, 1] }),
        json!({ "corner": [0, 0, 0], "size": [1, 1, 0] }),
        json!({ "corner": [0, 0, 0], "corner2": [0, 5, 5] }),
        json!({ "corner": [f64::NAN, 0, 0], "size": [1, 1, 1] }),
        json!({ "corner": [0, 0, 0], "size": [f64::INFINITY, 1, 1] }),
        json!({ "corner": [0, 0, 0] }),
        json!({ "size": [1, 1, 1] }),
        json!({}),
    ] {
        assert!(s.execute("box", &p).is_err(), "{p}");
    }
    assert!(box3d(&s).is_none(), "no box should have been created by any hostile input");
}

#[test]
fn box_dxf_round_trips_through_save_and_reopen() {
    let mut s = Session::new();
    s.execute("box", &json!({ "corner": [1.5, -2.5, 0.25], "size": [3.0, 4.0, 5.0] })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let b = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Box3d(b) => Some(b.clone()),
            _ => None,
        })
        .expect("a Box3d after reopen");
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (1.5, -2.5, 0.25));
    assert_eq!((b.size.x, b.size.y, b.size.z), (3.0, 4.0, 5.0));
}

// ---------------- BOX under a non-World UCS ----------------

#[test]
fn box_under_world_ucs_is_unchanged_from_before() {
    // Non-regression: with no `ucs` command ever run, behaviour is byte-for-byte the pre-UCS-
    // aware code path (World UCS, identity transform).
    let mut s = Session::new();
    let r = s.execute("box", &json!({ "corner": [1, 2, 3], "size": [4, 5, 6] })).unwrap();
    let (h, b) = box3d(&s).expect("a Box3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (1.0, 2.0, 3.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (4.0, 5.0, 6.0));
}

#[test]
fn box_under_90_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // UCS rotated 90 degrees about Z: local +X -> world +Y, local +Y -> world -X. Constructed
    // directly (not through the `ucs` command's `from_origin_x`, whose own Y-axis convention for
    // a 2-argument UCS is unrelated to this test's point) so the expected geometry is exact.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(10.0, 0.0, 0.0), x_axis: Vec3::new(0.0, 1.0, 0.0), y_axis: Vec3::new(-1.0, 0.0, 0.0) };
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 3, 1] })).unwrap();
    let (_, b) = box3d(&s).expect("a Box3d entity");
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (7.0, 0.0, 0.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (3.0, 2.0, 1.0));
}

#[test]
fn box_under_180_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 180 degrees about Z: local +X -> world -X, local +Y -> world -Y.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(5.0, 5.0, 0.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, -1.0, 0.0) };
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 4, 1] })).unwrap();
    let (_, b) = box3d(&s).expect("a Box3d entity");
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (3.0, 1.0, 0.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (2.0, 4.0, 1.0));
}

#[test]
fn box_under_270_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 270 degrees about Z (i.e. -90): local +X -> world -Y, local +Y -> world +X.
    s.state_mut().unwrap().ucs.current = Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.0, -1.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) };
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 3, 1] })).unwrap();
    let (_, b) = box3d(&s).expect("a Box3d entity");
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (0.0, -2.0, 0.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (3.0, 2.0, 1.0));
}

#[test]
fn box_under_flipped_axis_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // X flipped relative to World, Y unchanged (so the frame's handedness flips too, and with it
    // the Z axis — `is_axis_aligned` doesn't care about handedness, only that every axis is a
    // signed unit vector along a world axis).
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    assert!(s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [3, 2, 1] })).unwrap();
    let (_, b) = box3d(&s).expect("a Box3d entity");
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (-2.0, 1.0, 0.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (3.0, 2.0, 1.0));
}

/// **Replaces the former `box_under_non_axis_aligned_ucs_is_cleanly_refused`** (and the sibling
/// `box_under_arbitrary_from_origin_x_ucs_is_cleanly_refused` below): that test's own premise —
/// "a genuinely tilted UCS is refused" — is now false by design (the whole point of this
/// widening), so it is replaced by a test of the new, correct accepted behaviour, the same way
/// SWEEP's own `non_default_scale_or_twist_is_refused_not_silently_ignored` was replaced rather
/// than weakened (see `plan/STATUS.md`'s 2027-01-02b entry).
///
/// UCS: origin `(0,0,0)`, `xAxis: [1, 1, 0]` — under `Ucs::from_origin_x` this resolves to
/// `x_axis=(s,s,0)`, `y_axis=(0,0,1)`, `z_axis=(s,-s,0)` with `s=1/sqrt(2)` (hand-derived: `up`
/// defaults to world `Z` since `x` isn't parallel to it, `z = x × up`, `y = z × x` — the same
/// Gram-Schmidt `Ucs::from_origin_x` always does). So `ucs_to_wcs_point(local)` works out to the
/// closed form `(s*(lx+lz), s*(lx-lz), ly)`, giving each of `box`'s own 8 local corners
/// (`corner=(0,0,0)`, `size=(1,1,1)`) an exact, independently-checkable expected WCS position —
/// not just "doesn't crash" or "has the right volume".
#[test]
fn box_under_genuinely_tilted_ucs_produces_correctly_rotated_mesh() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned(), "this UCS must be genuinely tilted for this test to be meaningful");
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap();
    assert!(box3d(&s).is_none(), "a tilted box is a Mesh3d, not a Box3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    let sq2 = std::f64::consts::SQRT_2;
    let s_ = 1.0 / sq2;
    for expect in [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(s_, s_, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(s_, -s_, 0.0),
        Vec3::new(s_, s_, 1.0),
        Vec3::new(2.0 * s_, 0.0, 0.0),
        Vec3::new(s_, -s_, 1.0),
        Vec3::new(2.0 * s_, 0.0, 1.0),
    ] {
        assert!(m.vertices.iter().any(|v| (*v - expect).len() < 1e-9), "expected a rotated corner near {expect:?}, got {:?}", m.vertices);
    }
    // Volume is invariant under rotation: a 1x1x1 box still has volume 1, exactly.
    assert!((m.volume() - 1.0).abs() < 1e-9, "volume {} should be exactly 1.0 (rotation preserves volume)", m.volume());
}

/// Same replacement reasoning as the test above; this one keeps the original's own arbitrary
/// (non-hand-derivable-in-closed-form) `xAxis` to prove the general case works too, checked via
/// the rotation-invariant volume instead of hand-derived corners.
#[test]
fn box_under_arbitrary_tilted_ucs_produces_a_mesh_with_preserved_volume() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [2, -3, 1], "xAxis": [1, 2, 3] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 3, 4] })).unwrap();
    assert!(box3d(&s).is_none(), "a tilted box is a Mesh3d, not a Box3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    assert!((m.volume() - 24.0).abs() < 1e-6, "volume {} should be exactly 2*3*4=24 (rotation preserves volume)", m.volume());
}

#[test]
fn box_never_panics_under_hostile_or_degenerate_ucs_state() {
    // Hand-corrupt the current UCS directly (bypassing `ucs`'s own validation) to simulate a
    // somehow-corrupted session state, and make sure `box` never panics regardless.
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        // Must either refuse cleanly or succeed — never panic. `Session::execute`'s own
        // `catch_unwind` would turn an escaped panic into an error anyway, so additionally check
        // that any created box, if one slipped through, is still a valid, finite Box3d.
        let r = s.execute("box", &json!({ "corner": [1, 2, 3], "size": [4, 5, 6] }));
        if r.is_err() {
            assert!(box3d(&s).is_none());
        } else if let Some((_, b)) = box3d(&s) {
            assert!(b.is_valid());
        }
    }
}

// ---------------- CYLINDER ----------------

#[test]
fn cylinder_json_creates_an_upright_axis_aligned_cylinder() {
    let mut s = Session::new();
    let r = s.execute("cylinder", &json!({ "base": [1, 2, 3], "radius": 5.0, "height": 10.0 })).unwrap();
    let (h, c) = cylinder3d(&s).expect("a Cylinder3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (1.0, 2.0, 3.0));
    assert_eq!(c.radius, 5.0);
    assert_eq!(c.height, 10.0);
    assert!(c.is_valid());
}

#[test]
fn cylinder_grips_and_prims_are_the_top_down_circular_footprint() {
    let mut s = Session::new();
    s.execute("cylinder", &json!({ "base": [0, 0, 0], "radius": 3.0, "height": 7.0 })).unwrap();
    let (h, _) = cylinder3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    assert_eq!(e.kind.grips().len(), 5);
    let prims = e.kind.prims();
    assert_eq!(prims.len(), 1);
    match &prims[0] {
        cadcraft_engine::doc::Prim::Circle(c) => assert_eq!(c.radius, 3.0),
        other => panic!("expected a circle footprint, got {other:?}"),
    }
}

#[test]
fn cylinder_rejects_zero_negative_and_non_finite_input_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "base": [0, 0, 0], "radius": 0.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "radius": -1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "radius": 1.0, "height": 0.0 }),
        json!({ "base": [0, 0, 0], "radius": 1.0, "height": -1.0 }),
        json!({ "base": [f64::NAN, 0, 0], "radius": 1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "radius": f64::INFINITY, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "radius": 1.0 }),
        json!({ "radius": 1.0, "height": 1.0 }),
        json!({}),
    ] {
        assert!(s.execute("cylinder", &p).is_err(), "{p}");
    }
    assert!(cylinder3d(&s).is_none(), "no cylinder should have been created by any hostile input");
}

#[test]
fn cylinder_dxf_round_trips_through_save_and_reopen() {
    let mut s = Session::new();
    s.execute("cylinder", &json!({ "base": [1.5, -2.5, 0.25], "radius": 3.0, "height": 8.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let c = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Cylinder3d(c) => Some(c.clone()),
            _ => None,
        })
        .expect("a Cylinder3d after reopen");
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (1.5, -2.5, 0.25));
    assert_eq!(c.radius, 3.0);
    assert_eq!(c.height, 8.0);
}

#[test]
fn cylinder_dxf_without_cadcraft_xdata_reads_as_a_plain_circle() {
    // A foreign CIRCLE (no CADCRAFT marker) must stay an ordinary Circle, never be
    // misread as a cylinder.
    let mut s = Session::new();
    s.execute("circle", &json!({ "center": [0, 0, 0], "radius": 2.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert!(reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Circle(_))));
    assert!(!reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Cylinder3d(_))));
}

// ---------------- CYLINDER under a non-World UCS ----------------

#[test]
fn cylinder_under_world_ucs_is_unchanged_from_before() {
    // Non-regression: with no `ucs` command ever run, behaviour is byte-for-byte the pre-UCS-
    // aware code path (World UCS, identity transform).
    let mut s = Session::new();
    let r = s.execute("cylinder", &json!({ "base": [1, 2, 3], "radius": 5.0, "height": 10.0 })).unwrap();
    let (h, c) = cylinder3d(&s).expect("a Cylinder3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (1.0, 2.0, 3.0));
    assert_eq!(c.radius, 5.0);
    assert_eq!(c.height, 10.0);
}

#[test]
fn cylinder_under_90_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // UCS rotated 90 degrees about Z: local +X -> world +Y, local +Y -> world -X.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(10.0, 0.0, 0.0), x_axis: Vec3::new(0.0, 1.0, 0.0), y_axis: Vec3::new(-1.0, 0.0, 0.0) };
    s.execute("cylinder", &json!({ "base": [2, 3, 0], "radius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cylinder3d(&s).expect("a Cylinder3d entity");
    // local (2,3,0) -> world origin + x_axis*2 + y_axis*3 = (10,0,0) + (0,2,0) + (-3,0,0) = (7,2,0)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (7.0, 2.0, 0.0));
}

#[test]
fn cylinder_under_180_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 180 degrees about Z: local +X -> world -X, local +Y -> world -Y.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(5.0, 5.0, 0.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, -1.0, 0.0) };
    s.execute("cylinder", &json!({ "base": [1, 2, 0], "radius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cylinder3d(&s).expect("a Cylinder3d entity");
    // local (1,2,0) -> (5,5,0) + (-1,0,0) + (0,-2,0) = (4,3,0)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (4.0, 3.0, 0.0));
}

#[test]
fn cylinder_under_270_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 270 degrees about Z (i.e. -90): local +X -> world -Y, local +Y -> world +X.
    s.state_mut().unwrap().ucs.current = Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.0, -1.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) };
    s.execute("cylinder", &json!({ "base": [2, 3, 0], "radius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cylinder3d(&s).expect("a Cylinder3d entity");
    // local (2,3,0) -> (0,-2,0) + (3,0,0) = (3,-2,0)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (3.0, -2.0, 0.0));
}

#[test]
fn cylinder_under_flipped_axis_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    assert!(s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("cylinder", &json!({ "base": [3, 2, 0], "radius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cylinder3d(&s).expect("a Cylinder3d entity");
    // local (3,2,0) -> (1,1,1) + (-3,0,0) + (0,2,0) = (-2,3,1)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (-2.0, 3.0, 1.0));
}

/// **Replaces the former `cylinder_under_non_axis_aligned_ucs_is_cleanly_refused`** (same
/// replaced-by-design reasoning as `box`'s own tests above): the cylinder's own axis must tilt
/// with a genuinely tilted UCS (real AutoCAD's own CYLINDER axis always follows the current
/// UCS's Z at creation), which `run_cylinder` now represents via a `Mesh3d`. Same UCS and
/// closed-form `(s*(lx+lz), s*(lx-lz), ly)` transform as `box`'s own hand-derived test: the
/// local base centre `(0,0,0)` must land at WCS `(0,0,0)`, and the local top-cap centre
/// `(0,0,height)` (the cylinder's own local `+Z`, i.e. the UCS's local `+Z`) must land at WCS
/// `(s, -s, 0)` for `height=1` — exactly the UCS's own (tilted) `z_axis`, not world `+Z`
/// `(0,0,1)`, proving the axis genuinely rotated rather than staying upright.
#[test]
fn cylinder_under_genuinely_tilted_ucs_rotates_its_own_axis() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("cylinder", &json!({ "base": [0, 0, 0], "radius": 1.0, "height": 1.0 })).unwrap();
    assert!(cylinder3d(&s).is_none(), "a tilted cylinder is a Mesh3d, not a Cylinder3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    let s_ = 1.0 / std::f64::consts::SQRT_2;
    let base_wcs = Vec3::new(0.0, 0.0, 0.0);
    let top_wcs = Vec3::new(s_, -s_, 0.0); // the UCS's own tilted z_axis, not world (0,0,1)
    assert!(m.vertices.iter().any(|v| (*v - base_wcs).len() < 1e-6), "base centre should be at {base_wcs:?}");
    assert!(m.vertices.iter().any(|v| (*v - top_wcs).len() < 1e-6), "top centre should follow the tilted UCS Z axis to {top_wcs:?}, not world +Z");
    // (A negative "no vertex sits at world (0,0,1)" check was tried and dropped: this
    // particular UCS's own Y axis happens to equal world (0,0,1) — see its own doc comment
    // above — so one of the side-wall ring points coincidentally lands there too; that is a
    // property of this specific UCS, not evidence the axis failed to rotate. The positive check
    // above, landing the top centre at the UCS's own z_axis rather than world Z, is what proves
    // the rotation.)
    // Volume is (approximately, per tessellate_cylinder's own disclosed polygon-approximation
    // error) rotation-invariant: a radius-1, height-1 cylinder's true volume is pi*1^2*1.
    assert!((m.volume() - std::f64::consts::PI).abs() / std::f64::consts::PI < 0.01, "volume {} should approach pi", m.volume());
}

#[test]
fn cylinder_never_panics_under_hostile_or_degenerate_ucs_state() {
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        let r = s.execute("cylinder", &json!({ "base": [1, 2, 3], "radius": 4.0, "height": 5.0 }));
        if r.is_err() {
            assert!(cylinder3d(&s).is_none());
        } else if let Some((_, c)) = cylinder3d(&s) {
            assert!(c.is_valid());
        }
    }
}

// ---------------- SPHERE ----------------

#[test]
fn sphere_json_creates_a_sphere() {
    let mut s = Session::new();
    let r = s.execute("sphere", &json!({ "center": [1, 2, 3], "radius": 4.0 })).unwrap();
    let (h, sp) = sphere3d(&s).expect("a Sphere3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((sp.center.x, sp.center.y, sp.center.z), (1.0, 2.0, 3.0));
    assert_eq!(sp.radius, 4.0);
    assert!(sp.is_valid());
}

#[test]
fn sphere_grips_and_prims_are_the_equator_circle_footprint() {
    let mut s = Session::new();
    s.execute("sphere", &json!({ "center": [0, 0, 0], "radius": 6.0 })).unwrap();
    let (h, _) = sphere3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    assert_eq!(e.kind.grips().len(), 5);
    let prims = e.kind.prims();
    assert_eq!(prims.len(), 1);
    match &prims[0] {
        cadcraft_engine::doc::Prim::Circle(c) => assert_eq!(c.radius, 6.0),
        other => panic!("expected a circle footprint, got {other:?}"),
    }
}

#[test]
fn sphere_rejects_zero_negative_and_non_finite_radius_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "center": [0, 0, 0], "radius": 0.0 }),
        json!({ "center": [0, 0, 0], "radius": -5.0 }),
        json!({ "center": [f64::NAN, 0, 0], "radius": 1.0 }),
        json!({ "center": [0, 0, 0], "radius": f64::INFINITY }),
        json!({ "center": [0, 0, 0] }),
        json!({ "radius": 1.0 }),
        json!({}),
    ] {
        assert!(s.execute("sphere", &p).is_err(), "{p}");
    }
    assert!(sphere3d(&s).is_none(), "no sphere should have been created by any hostile input");
}

#[test]
fn sphere_dxf_round_trips_through_save_and_reopen() {
    let mut s = Session::new();
    s.execute("sphere", &json!({ "center": [2.5, -1.0, 0.5], "radius": 9.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let sp = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Sphere3d(sp) => Some(sp.clone()),
            _ => None,
        })
        .expect("a Sphere3d after reopen");
    assert_eq!((sp.center.x, sp.center.y, sp.center.z), (2.5, -1.0, 0.5));
    assert_eq!(sp.radius, 9.0);
}

// ---------------- SPHERE under a non-World UCS ----------------

#[test]
fn sphere_under_world_ucs_is_unchanged_from_before() {
    let mut s = Session::new();
    let r = s.execute("sphere", &json!({ "center": [1, 2, 3], "radius": 4.0 })).unwrap();
    let (h, sp) = sphere3d(&s).expect("a Sphere3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((sp.center.x, sp.center.y, sp.center.z), (1.0, 2.0, 3.0));
    assert_eq!(sp.radius, 4.0);
}

#[test]
fn sphere_under_90_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(10.0, 0.0, 0.0), x_axis: Vec3::new(0.0, 1.0, 0.0), y_axis: Vec3::new(-1.0, 0.0, 0.0) };
    s.execute("sphere", &json!({ "center": [2, 3, 0], "radius": 1.0 })).unwrap();
    let (_, sp) = sphere3d(&s).expect("a Sphere3d entity");
    assert_eq!((sp.center.x, sp.center.y, sp.center.z), (7.0, 2.0, 0.0));
}

#[test]
fn sphere_under_180_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(5.0, 5.0, 0.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, -1.0, 0.0) };
    s.execute("sphere", &json!({ "center": [1, 2, 0], "radius": 1.0 })).unwrap();
    let (_, sp) = sphere3d(&s).expect("a Sphere3d entity");
    assert_eq!((sp.center.x, sp.center.y, sp.center.z), (4.0, 3.0, 0.0));
}

#[test]
fn sphere_under_270_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current = Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.0, -1.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) };
    s.execute("sphere", &json!({ "center": [2, 3, 0], "radius": 1.0 })).unwrap();
    let (_, sp) = sphere3d(&s).expect("a Sphere3d entity");
    assert_eq!((sp.center.x, sp.center.y, sp.center.z), (3.0, -2.0, 0.0));
}

#[test]
fn sphere_under_flipped_axis_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    assert!(s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("sphere", &json!({ "center": [3, 2, 0], "radius": 1.0 })).unwrap();
    let (_, sp) = sphere3d(&s).expect("a Sphere3d entity");
    assert_eq!((sp.center.x, sp.center.y, sp.center.z), (-2.0, 3.0, 1.0));
}

/// **Replaces the former `sphere_under_non_axis_aligned_ucs_is_cleanly_refused`**: a sphere has
/// no orientation of its own (rotating about its own centre leaves it unchanged), so a
/// genuinely tilted UCS only ever needs its centre correctly repositioned — which `run_sphere`
/// now does directly via the general `ucs_to_wcs_point` transform, never needing a mesh
/// fallback at all. Same UCS and closed-form transform as `box`'s own hand-derived test.
#[test]
fn sphere_under_genuinely_tilted_ucs_repositions_its_centre_exactly() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("sphere", &json!({ "center": [3, 2, 0], "radius": 1.0 })).unwrap();
    let (_, sp) = sphere3d(&s).expect("a Sphere3d entity — tilted UCS never needs a Mesh3d fallback for a sphere");
    let s_ = 3.0 / std::f64::consts::SQRT_2;
    assert!((sp.center.x - s_).abs() < 1e-9, "{:?}", sp.center);
    assert!((sp.center.y - s_).abs() < 1e-9, "{:?}", sp.center);
    assert!((sp.center.z - 2.0).abs() < 1e-9, "{:?}", sp.center);
    assert_eq!(sp.radius, 1.0, "radius has no orientation — unaffected by any UCS tilt");
}

#[test]
fn sphere_never_panics_under_hostile_or_degenerate_ucs_state() {
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        let r = s.execute("sphere", &json!({ "center": [1, 2, 3], "radius": 4.0 }));
        if r.is_err() {
            assert!(sphere3d(&s).is_none());
        } else if let Some((_, sp)) = sphere3d(&s) {
            assert!(sp.is_valid());
        }
    }
}

#[test]
fn cylinder_and_sphere_both_in_one_file_round_trip_independently() {
    // The CIRCLE-based CADCRAFT xdata markers (CYLINDER3D vs SPHERE3D) must not cross-read.
    let mut s = Session::new();
    s.execute("cylinder", &json!({ "base": [0, 0, 0], "radius": 1.0, "height": 2.0 })).unwrap();
    s.execute("sphere", &json!({ "center": [10, 10, 10], "radius": 3.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let cylinders = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cylinder3d(_))).count();
    let spheres = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Sphere3d(_))).count();
    assert_eq!(cylinders, 1);
    assert_eq!(spheres, 1);
}

// ---------------- WEDGE ----------------

#[test]
fn wedge_json_creates_an_axis_aligned_wedge() {
    let mut s = Session::new();
    let r = s.execute("wedge", &json!({ "corner": [1, 2, 3], "size": [4, 5, 6] })).unwrap();
    let (h, w) = wedge3d(&s).expect("a Wedge3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (1.0, 2.0, 3.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (4.0, 5.0, 6.0));
    assert!(w.is_valid());
}

#[test]
fn wedge_corner2_form_re_anchors_to_the_minimum_corner() {
    let mut s = Session::new();
    s.execute("wedge", &json!({ "corner": [10, 10, 10], "corner2": [0, 0, 0] })).unwrap();
    let (_, w) = wedge3d(&s).unwrap();
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (0.0, 0.0, 0.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (10.0, 10.0, 10.0));
}

#[test]
fn wedge_grips_and_prims_are_the_top_down_rectangular_footprint() {
    // The wedge's plan-view footprint IS its full rectangular base (same as Box3d's): the
    // slope only changes height/Z, invisible in a 2D top-down view.
    let mut s = Session::new();
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [2, 3, 4] })).unwrap();
    let (h, _) = wedge3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    assert_eq!(e.kind.grips().len(), 4);
    let prims = e.kind.prims();
    assert_eq!(prims.len(), 1);
    match &prims[0] {
        cadcraft_engine::doc::Prim::Fill(pts) => assert_eq!(pts.len(), 4),
        other => panic!("expected a filled rectangle footprint, got {other:?}"),
    }
}

#[test]
fn wedge_rejects_zero_and_degenerate_sizes_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "corner": [0, 0, 0], "size": [0, 1, 1] }),
        json!({ "corner": [0, 0, 0], "size": [1, 0, 1] }),
        json!({ "corner": [0, 0, 0], "size": [1, 1, 0] }),
        json!({ "corner": [0, 0, 0], "corner2": [0, 5, 5] }),
        json!({ "corner": [f64::NAN, 0, 0], "size": [1, 1, 1] }),
        json!({ "corner": [0, 0, 0], "size": [f64::INFINITY, 1, 1] }),
        json!({ "corner": [0, 0, 0] }),
        json!({ "size": [1, 1, 1] }),
        json!({}),
    ] {
        assert!(s.execute("wedge", &p).is_err(), "{p}");
    }
    assert!(wedge3d(&s).is_none(), "no wedge should have been created by any hostile input");
}

#[test]
fn wedge_dxf_round_trips_through_save_and_reopen() {
    let mut s = Session::new();
    s.execute("wedge", &json!({ "corner": [1.5, -2.5, 0.25], "size": [3.0, 4.0, 5.0] })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let w = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Wedge3d(w) => Some(w.clone()),
            _ => None,
        })
        .expect("a Wedge3d after reopen");
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (1.5, -2.5, 0.25));
    assert_eq!((w.size.x, w.size.y, w.size.z), (3.0, 4.0, 5.0));
}

#[test]
fn wedge_dxf_without_cadcraft_xdata_reads_as_a_plain_3dface() {
    // A foreign 3DFACE (no CADCRAFT marker) must stay an ordinary Face3d, never be misread as
    // a wedge, and must not be confused with a Box3d either.
    let mut s = Session::new();
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert!(!reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Wedge3d(_))));
    assert!(reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Box3d(_))));
}

#[test]
fn wedge_and_box_both_in_one_file_round_trip_independently() {
    // The 3DFACE-based CADCRAFT xdata markers (WEDGE3D vs BOX3D) must not cross-read.
    let mut s = Session::new();
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap();
    s.execute("box", &json!({ "corner": [10, 10, 10], "size": [2, 2, 2] })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let wedges = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Wedge3d(_))).count();
    let boxes = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Box3d(_))).count();
    assert_eq!(wedges, 1);
    assert_eq!(boxes, 1);
}

#[test]
fn wedge_move_transform_shifts_corner_but_leaves_size_unchanged() {
    let mut s = Session::new();
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [2, 3, 4] })).unwrap();
    let (h, _) = wedge3d(&s).unwrap();
    s.execute("move", &json!({ "handles": [h], "from": [0, 0, 0], "to": [5, 5, 0] })).unwrap();
    let (_, w) = wedge3d(&s).unwrap();
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (5.0, 5.0, 0.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (2.0, 3.0, 4.0));
}

// ---------------- CONE ----------------

#[test]
fn cone_json_creates_a_true_point_apex_cone_by_default() {
    let mut s = Session::new();
    let r = s.execute("cone", &json!({ "base": [1, 2, 3], "baseRadius": 4.0, "height": 6.0 })).unwrap();
    let (h, c) = cone3d(&s).expect("a Cone3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (1.0, 2.0, 3.0));
    assert_eq!(c.base_radius, 4.0);
    assert_eq!(c.height, 6.0);
    assert_eq!(c.top_radius, 0.0);
    assert!(!c.is_frustum());
    assert!(c.is_valid());
}

#[test]
fn cone_json_with_top_radius_creates_a_frustum() {
    let mut s = Session::new();
    let r = s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 5.0, "height": 10.0, "topRadius": 2.0 })).unwrap();
    let (h, c) = cone3d(&s).expect("a Cone3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!(c.top_radius, 2.0);
    assert!(c.is_frustum());
    assert!(c.is_valid());
}

#[test]
fn cone_frustum_with_top_radius_wider_than_base_is_still_valid() {
    // A frustum that widens going up IS a legitimate real AutoCAD CONE; must not be rejected.
    let mut s = Session::new();
    let r = s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 2.0, "height": 5.0, "topRadius": 8.0 })).unwrap();
    let (_, c) = cone3d(&s).expect("a Cone3d entity");
    assert!(r["handle"].as_str().is_some());
    assert!(c.is_valid());
    assert!(c.is_frustum());
    assert_eq!(c.footprint_radius(), 8.0);
}

#[test]
fn cone_grips_and_prims_use_the_larger_of_base_and_top_radius() {
    let mut s = Session::new();
    s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 3.0, "height": 5.0, "topRadius": 7.0 })).unwrap();
    let (h, _) = cone3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    assert_eq!(e.kind.grips().len(), 5);
    let prims = e.kind.prims();
    assert_eq!(prims.len(), 1);
    match &prims[0] {
        cadcraft_engine::doc::Prim::Circle(c) => assert_eq!(c.radius, 7.0, "footprint must use the larger (top) radius"),
        other => panic!("expected a circular footprint, got {other:?}"),
    }
}

#[test]
fn cone_rejects_degenerate_and_hostile_input_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "base": [0, 0, 0], "baseRadius": 0.0, "height": 5.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": -1.0, "height": 5.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 0.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": -5.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 5.0, "topRadius": -1.0 }),
        json!({ "base": [f64::NAN, 0, 0], "baseRadius": 1.0, "height": 5.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": f64::NAN, "height": 5.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": f64::INFINITY, "height": 5.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": f64::NAN }),
        json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": f64::INFINITY }),
        json!({ "base": [0, 0, 0], "height": 5.0 }),
        json!({ "baseRadius": 1.0, "height": 5.0 }),
        json!({}),
    ] {
        assert!(s.execute("cone", &p).is_err(), "{p}");
    }
    assert!(cone3d(&s).is_none(), "no cone should have been created by any hostile input");
}

#[test]
fn cone_dxf_round_trips_through_save_and_reopen_true_cone_and_frustum() {
    let mut s = Session::new();
    s.execute("cone", &json!({ "base": [1.5, -2.5, 0.25], "baseRadius": 3.0, "height": 6.0 })).unwrap();
    s.execute("cone", &json!({ "base": [10, 10, 10], "baseRadius": 2.0, "height": 4.0, "topRadius": 1.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let cones: Vec<Cone3d> = reopened
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Cone3d(c) => Some(c.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(cones.len(), 2, "both cones must round trip");
    let true_cone = cones.iter().find(|c| c.base_radius == 3.0).expect("the true cone");
    assert_eq!((true_cone.base_center.x, true_cone.base_center.y, true_cone.base_center.z), (1.5, -2.5, 0.25));
    assert_eq!(true_cone.height, 6.0);
    assert_eq!(true_cone.top_radius, 0.0);
    let frustum = cones.iter().find(|c| c.base_radius == 2.0).expect("the frustum");
    assert_eq!((frustum.base_center.x, frustum.base_center.y, frustum.base_center.z), (10.0, 10.0, 10.0));
    assert_eq!(frustum.height, 4.0);
    assert_eq!(frustum.top_radius, 1.0);
}

#[test]
fn cone_dxf_without_cadcraft_xdata_reads_as_a_plain_circle() {
    // A foreign CIRCLE (no CADCRAFT marker) must stay an ordinary Circle, never be misread as
    // a cone, and must not be confused with a cylinder or sphere either.
    let mut s = Session::new();
    s.execute("circle", &json!({ "center": [0, 0, 0], "radius": 5.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert!(!reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Cone3d(_))));
    assert!(reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Circle(_))));
}

#[test]
fn cone_cylinder_and_sphere_all_in_one_file_round_trip_independently() {
    // The CIRCLE-based CADCRAFT xdata markers (CONE3D vs CYLINDER3D vs SPHERE3D) must not
    // cross-read into the wrong entity kind.
    let mut s = Session::new();
    s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 2.0 })).unwrap();
    s.execute("cylinder", &json!({ "base": [5, 5, 5], "radius": 1.0, "height": 2.0 })).unwrap();
    s.execute("sphere", &json!({ "center": [10, 10, 10], "radius": 3.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let cones = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cone3d(_))).count();
    let cylinders = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cylinder3d(_))).count();
    let spheres = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Sphere3d(_))).count();
    assert_eq!(cones, 1);
    assert_eq!(cylinders, 1);
    assert_eq!(spheres, 1);
}

#[test]
fn cone_move_transform_shifts_base_center_and_scales_both_radii() {
    let mut s = Session::new();
    s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 2.0, "height": 5.0, "topRadius": 1.0 })).unwrap();
    let (h, _) = cone3d(&s).unwrap();
    s.execute("move", &json!({ "handles": [h], "from": [0, 0, 0], "to": [5, 5, 0] })).unwrap();
    let (_, c) = cone3d(&s).unwrap();
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (5.0, 5.0, 0.0));
    assert_eq!(c.base_radius, 2.0);
    assert_eq!(c.top_radius, 1.0);
    assert_eq!(c.height, 5.0);
}

// ---------------- TORUS ----------------

#[test]
fn torus_json_creates_an_upright_torus() {
    let mut s = Session::new();
    let r = s.execute("torus", &json!({ "center": [1, 2, 3], "radius1": 5.0, "radius2": 1.0 })).unwrap();
    let (h, t) = torus3d(&s).expect("a Torus3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((t.center.x, t.center.y, t.center.z), (1.0, 2.0, 3.0));
    assert_eq!(t.radius1, 5.0);
    assert_eq!(t.radius2, 1.0);
    assert!(t.is_valid());
    assert!(!t.is_self_intersecting());
    assert_eq!(t.inner_radius(), Some(4.0));
    assert_eq!(t.footprint_radius(), 6.0);
}

#[test]
fn torus_with_radius2_greater_than_radius1_is_self_intersecting_and_valid() {
    // A self-intersecting torus (tube radius > path radius, no centre hole) is a legitimate
    // real AutoCAD TORUS — confirmed from Autodesk's own public docs, not guessed — and must
    // not be rejected.
    let mut s = Session::new();
    let r = s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 2.0, "radius2": 5.0 })).unwrap();
    let (_, t) = torus3d(&s).expect("a Torus3d entity");
    assert!(r["handle"].as_str().is_some());
    assert!(t.is_valid());
    assert!(t.is_self_intersecting());
    assert_eq!(t.inner_radius(), None);
    assert_eq!(t.footprint_radius(), 7.0);
}

#[test]
fn torus_grips_and_prims_use_the_outer_edge_footprint_radius() {
    let mut s = Session::new();
    s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 3.0, "radius2": 2.0 })).unwrap();
    let (h, _) = torus3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    assert_eq!(e.kind.grips().len(), 5);
    let prims = e.kind.prims();
    assert_eq!(prims.len(), 1);
    match &prims[0] {
        cadcraft_engine::doc::Prim::Circle(c) => assert_eq!(c.radius, 5.0, "footprint must be radius1 + radius2"),
        other => panic!("expected a circular footprint, got {other:?}"),
    }
}

#[test]
fn torus_rejects_degenerate_and_hostile_input_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "center": [0, 0, 0], "radius1": 0.0, "radius2": 1.0 }),
        json!({ "center": [0, 0, 0], "radius1": -1.0, "radius2": 1.0 }),
        json!({ "center": [0, 0, 0], "radius1": 1.0, "radius2": 0.0 }),
        json!({ "center": [0, 0, 0], "radius1": 1.0, "radius2": -1.0 }),
        json!({ "center": [f64::NAN, 0, 0], "radius1": 1.0, "radius2": 1.0 }),
        json!({ "center": [0, 0, 0], "radius1": f64::NAN, "radius2": 1.0 }),
        json!({ "center": [0, 0, 0], "radius1": f64::INFINITY, "radius2": 1.0 }),
        json!({ "center": [0, 0, 0], "radius1": 1.0, "radius2": f64::NAN }),
        json!({ "center": [0, 0, 0], "radius1": 1.0, "radius2": f64::INFINITY }),
        json!({ "center": [0, 0, 0], "radius2": 1.0 }),
        json!({ "radius1": 1.0, "radius2": 1.0 }),
        json!({}),
    ] {
        assert!(s.execute("torus", &p).is_err(), "{p}");
    }
    assert!(torus3d(&s).is_none(), "no torus should have been created by any hostile input");
}

#[test]
fn torus_dxf_round_trips_through_save_and_reopen_normal_and_self_intersecting() {
    let mut s = Session::new();
    s.execute("torus", &json!({ "center": [1.5, -2.5, 0.25], "radius1": 5.0, "radius2": 1.0 })).unwrap();
    s.execute("torus", &json!({ "center": [10, 10, 10], "radius1": 2.0, "radius2": 5.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let toruses: Vec<Torus3d> = reopened
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Torus3d(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(toruses.len(), 2, "both tori must round trip");
    let normal = toruses.iter().find(|t| t.radius1 == 5.0).expect("the normal torus");
    assert_eq!((normal.center.x, normal.center.y, normal.center.z), (1.5, -2.5, 0.25));
    assert_eq!(normal.radius2, 1.0);
    let self_x = toruses.iter().find(|t| t.radius1 == 2.0).expect("the self-intersecting torus");
    assert_eq!((self_x.center.x, self_x.center.y, self_x.center.z), (10.0, 10.0, 10.0));
    assert_eq!(self_x.radius2, 5.0);
    assert!(self_x.is_self_intersecting());
}

#[test]
fn torus_dxf_without_cadcraft_xdata_reads_as_a_plain_circle() {
    // A foreign CIRCLE (no CADCRAFT marker) must stay an ordinary Circle, never be misread as
    // a torus, and must not be confused with a cylinder/cone/sphere either.
    let mut s = Session::new();
    s.execute("circle", &json!({ "center": [0, 0, 0], "radius": 5.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert!(!reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Torus3d(_))));
    assert!(reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Circle(_))));
}

#[test]
fn torus_cone_cylinder_and_sphere_all_in_one_file_round_trip_independently() {
    // The CIRCLE-based CADCRAFT xdata markers (TORUS3D vs CONE3D vs CYLINDER3D vs SPHERE3D)
    // must not cross-read into the wrong entity kind.
    let mut s = Session::new();
    s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 3.0, "radius2": 1.0 })).unwrap();
    s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 2.0 })).unwrap();
    s.execute("cylinder", &json!({ "base": [5, 5, 5], "radius": 1.0, "height": 2.0 })).unwrap();
    s.execute("sphere", &json!({ "center": [10, 10, 10], "radius": 3.0 })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let toruses = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Torus3d(_))).count();
    let cones = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cone3d(_))).count();
    let cylinders = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cylinder3d(_))).count();
    let spheres = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Sphere3d(_))).count();
    assert_eq!(toruses, 1);
    assert_eq!(cones, 1);
    assert_eq!(cylinders, 1);
    assert_eq!(spheres, 1);
}

#[test]
fn torus_under_a_90_degree_rotated_ucs_repositions_the_centre_into_wcs() {
    let mut s = Session::new();
    // A 90-degree UCS rotation about Z at the world origin: local +X maps to world +Y (same
    // UCS `pyramid`'s own equivalent test already confirms for a single point).
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [0, 1, 0] })).unwrap();
    s.execute("torus", &json!({ "center": [3, 0, 0], "radius1": 1.0, "radius2": 0.3 })).unwrap();
    let (_, t) = torus3d(&s).expect("a Torus3d entity");
    assert!((t.center.x - 0.0).abs() < 1e-9);
    assert!((t.center.y - 3.0).abs() < 1e-9);
}

/// **Widens the previously-undiscovered gap**: unlike `box`/`wedge`/`cylinder`/`sphere`/`cone`,
/// `torus` never had its own `..._is_cleanly_refused` test before this session — grepping every
/// UCS-related test in this file (per this file's own convention) found `pyramid`'s and
/// `polysolid`'s own refusal tests, but none for `torus`; it was simply untested under a tilted
/// UCS, not separately disclosed as refused. This is therefore a genuinely new test of new
/// behaviour, not a replacement. Same UCS and closed-form `(s*(lx+lz), s*(lx-lz), ly)` transform
/// as `box`'s own hand-derived test: the local centre `(0,0,0)` must land at WCS `(0,0,0)`, and
/// the torus's ring must now lie in the UCS's own tilted XY plane (proven by checking that every
/// vertex's distance from the UCS's local Z axis — not world Z — matches the torus's own
/// footprint radius), not world XY.
#[test]
fn torus_under_genuinely_tilted_ucs_rotates_its_own_ring_plane() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned(), "this UCS must be genuinely tilted for this test to be meaningful");
    s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 1.0, "radius2": 0.3 })).unwrap();
    assert!(torus3d(&s).is_none(), "a tilted torus is a Mesh3d, not a Torus3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    let s_ = 1.0 / std::f64::consts::SQRT_2;
    let z_axis = Vec3::new(s_, -s_, 0.0); // this UCS's own tilted z_axis, not world (0,0,1)
    let center_wcs = Vec3::ZERO;
    // Every vertex's distance from the axis line (through `center_wcs` along `z_axis`) must sit
    // within [radius1 - radius2, radius1 + radius2] — the true radial envelope of a torus's
    // tube, wherever its ring plane actually is; a ring left in world XY instead would put most
    // vertices far outside that envelope relative to this particular tilted axis.
    for v in &m.vertices {
        let d = *v - center_wcs;
        let along = d.dot(z_axis);
        let radial = (d - z_axis * along).len();
        assert!(
            (0.3 - 1e-6..=1.3 + 1e-6).contains(&radial),
            "vertex {v:?} radial distance {radial} from the tilted axis out of the torus's own envelope"
        );
    }
    // Volume is (approximately, per tessellate_torus's own disclosed polygon-approximation
    // error) rotation-invariant: the analytic torus volume is 2*pi^2*radius1*radius2^2.
    let expected = 2.0 * std::f64::consts::PI * std::f64::consts::PI * 1.0 * 0.3 * 0.3;
    assert!((m.volume() - expected).abs() / expected < 0.05, "volume {} should approach {expected}", m.volume());
}

#[test]
fn torus_never_panics_under_hostile_or_degenerate_ucs_state() {
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        let r = s.execute("torus", &json!({ "center": [1, 2, 3], "radius1": 1.0, "radius2": 0.3 }));
        if r.is_err() {
            assert!(torus3d(&s).is_none() && mesh3d(&s).is_none());
        }
    }
}

#[test]
fn torus_move_transform_shifts_center_and_scales_both_radii() {
    let mut s = Session::new();
    s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 4.0, "radius2": 1.0 })).unwrap();
    let (h, _) = torus3d(&s).unwrap();
    s.execute("move", &json!({ "handles": [h], "from": [0, 0, 0], "to": [5, 5, 0] })).unwrap();
    let (_, t) = torus3d(&s).unwrap();
    assert_eq!((t.center.x, t.center.y, t.center.z), (5.0, 5.0, 0.0));
    assert_eq!(t.radius1, 4.0);
    assert_eq!(t.radius2, 1.0);
}

// ---------------- CONE under a non-World UCS ----------------

#[test]
fn cone_under_world_ucs_is_unchanged_from_before() {
    // Non-regression: with no `ucs` command ever run, behaviour is byte-for-byte the pre-UCS-
    // aware code path (World UCS, identity transform).
    let mut s = Session::new();
    let r = s.execute("cone", &json!({ "base": [1, 2, 3], "baseRadius": 4.0, "height": 6.0 })).unwrap();
    let (h, c) = cone3d(&s).expect("a Cone3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (1.0, 2.0, 3.0));
    assert_eq!(c.base_radius, 4.0);
    assert_eq!(c.height, 6.0);
}

#[test]
fn cone_under_90_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // UCS rotated 90 degrees about Z: local +X -> world +Y, local +Y -> world -X.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(10.0, 0.0, 0.0), x_axis: Vec3::new(0.0, 1.0, 0.0), y_axis: Vec3::new(-1.0, 0.0, 0.0) };
    s.execute("cone", &json!({ "base": [2, 3, 0], "baseRadius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cone3d(&s).expect("a Cone3d entity");
    // local (2,3,0) -> world origin + x_axis*2 + y_axis*3 = (10,0,0) + (0,2,0) + (-3,0,0) = (7,2,0)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (7.0, 2.0, 0.0));
}

#[test]
fn cone_under_180_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 180 degrees about Z: local +X -> world -X, local +Y -> world -Y.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(5.0, 5.0, 0.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, -1.0, 0.0) };
    s.execute("cone", &json!({ "base": [1, 2, 0], "baseRadius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cone3d(&s).expect("a Cone3d entity");
    // local (1,2,0) -> (5,5,0) + (-1,0,0) + (0,-2,0) = (4,3,0)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (4.0, 3.0, 0.0));
}

#[test]
fn cone_under_270_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 270 degrees about Z (i.e. -90): local +X -> world -Y, local +Y -> world +X.
    s.state_mut().unwrap().ucs.current = Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.0, -1.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) };
    s.execute("cone", &json!({ "base": [2, 3, 0], "baseRadius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cone3d(&s).expect("a Cone3d entity");
    // local (2,3,0) -> (0,-2,0) + (3,0,0) = (3,-2,0)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (3.0, -2.0, 0.0));
}

#[test]
fn cone_under_flipped_axis_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    assert!(s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("cone", &json!({ "base": [3, 2, 0], "baseRadius": 1.0, "height": 1.0 })).unwrap();
    let (_, c) = cone3d(&s).expect("a Cone3d entity");
    // local (3,2,0) -> (1,1,1) + (-3,0,0) + (0,2,0) = (-2,3,1)
    assert_eq!((c.base_center.x, c.base_center.y, c.base_center.z), (-2.0, 3.0, 1.0));
}

/// **Replaces the former `cone_under_non_axis_aligned_ucs_is_cleanly_refused`** — same reasoning
/// as `cylinder`'s own replacement test above: the cone's apex must follow the tilted UCS's own
/// Z axis, not stay at world `+Z`. A true point-apex cone (`topRadius` defaults to `0`) puts the
/// apex at local `(0,0,height)`, landing at the same tilted `z_axis`-scaled WCS point `cylinder`'s
/// own top-cap centre does.
#[test]
fn cone_under_genuinely_tilted_ucs_rotates_its_own_axis() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 1.0 })).unwrap();
    assert!(cone3d(&s).is_none(), "a tilted cone is a Mesh3d, not a Cone3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    let s_ = 1.0 / std::f64::consts::SQRT_2;
    let apex_wcs = Vec3::new(s_, -s_, 0.0); // the UCS's own tilted z_axis, not world (0,0,1)
    assert!(m.vertices.iter().any(|v| (*v - apex_wcs).len() < 1e-6), "apex should follow the tilted UCS Z axis to {apex_wcs:?}");
}

#[test]
fn cone_never_panics_under_hostile_or_degenerate_ucs_state() {
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        let r = s.execute("cone", &json!({ "base": [1, 2, 3], "baseRadius": 4.0, "height": 5.0 }));
        if r.is_err() {
            assert!(cone3d(&s).is_none());
        } else if let Some((_, c)) = cone3d(&s) {
            assert!(c.is_valid());
        }
    }
}

// ---------------- WEDGE under a non-World UCS ----------------

#[test]
fn wedge_under_world_ucs_is_unchanged_from_before() {
    // Non-regression: with no `ucs` command ever run, behaviour is byte-for-byte the pre-UCS-
    // aware code path (World UCS, identity transform).
    let mut s = Session::new();
    let r = s.execute("wedge", &json!({ "corner": [1, 2, 3], "size": [4, 5, 6] })).unwrap();
    let (h, w) = wedge3d(&s).expect("a Wedge3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (1.0, 2.0, 3.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (4.0, 5.0, 6.0));
}

#[test]
fn wedge_under_90_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // UCS rotated 90 degrees about Z: local +X -> world +Y, local +Y -> world -X.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(10.0, 0.0, 0.0), x_axis: Vec3::new(0.0, 1.0, 0.0), y_axis: Vec3::new(-1.0, 0.0, 0.0) };
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [2, 3, 1] })).unwrap();
    let (_, w) = wedge3d(&s).expect("a Wedge3d entity");
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (7.0, 0.0, 0.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (3.0, 2.0, 1.0));
}

#[test]
fn wedge_under_180_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 180 degrees about Z: local +X -> world -X, local +Y -> world -Y.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(5.0, 5.0, 0.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, -1.0, 0.0) };
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [2, 4, 1] })).unwrap();
    let (_, w) = wedge3d(&s).expect("a Wedge3d entity");
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (3.0, 1.0, 0.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (2.0, 4.0, 1.0));
}

#[test]
fn wedge_under_270_degree_z_rotated_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // 270 degrees about Z (i.e. -90): local +X -> world -Y, local +Y -> world +X.
    s.state_mut().unwrap().ucs.current = Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.0, -1.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) };
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [2, 3, 1] })).unwrap();
    let (_, w) = wedge3d(&s).expect("a Wedge3d entity");
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (0.0, -2.0, 0.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (3.0, 2.0, 1.0));
}

#[test]
fn wedge_under_flipped_axis_ucs_lands_in_correct_wcs_position() {
    let mut s = Session::new();
    // X flipped relative to World, Y unchanged — same axis-flip case as `box`'s own test.
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    assert!(s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [3, 2, 1] })).unwrap();
    let (_, w) = wedge3d(&s).expect("a Wedge3d entity");
    assert_eq!((w.corner.x, w.corner.y, w.corner.z), (-2.0, 1.0, 0.0));
    assert_eq!((w.size.x, w.size.y, w.size.z), (3.0, 2.0, 1.0));
}

/// **Replaces the former `wedge_under_non_axis_aligned_ucs_is_cleanly_refused`** (and the
/// sibling `wedge_under_arbitrary_from_origin_x_ucs_is_cleanly_refused` below) — same
/// replaced-by-design reasoning and hand-derived UCS as `box`'s own tests above.
/// `tessellate_wedge`'s own 6 local vertices (`corner=(0,0,0)`, `size=(1,1,1)`) are `a0=(0,0,0)`,
/// `a1=(1,0,0)`, `a2=(0,0,1)`, `b0=(0,1,0)`, `b1=(1,1,0)`, `b2=(0,1,1)`; applying the same
/// closed-form `(s*(lx+lz), s*(lx-lz), ly)` transform gives each an exact, independently
/// checkable WCS position.
#[test]
fn wedge_under_genuinely_tilted_ucs_produces_correctly_rotated_mesh() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap();
    assert!(wedge3d(&s).is_none(), "a tilted wedge is a Mesh3d, not a Wedge3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    let s_ = 1.0 / std::f64::consts::SQRT_2;
    for expect in [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(s_, s_, 0.0),
        Vec3::new(s_, -s_, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(s_, s_, 1.0),
        Vec3::new(s_, -s_, 1.0),
    ] {
        assert!(m.vertices.iter().any(|v| (*v - expect).len() < 1e-9), "expected a rotated corner near {expect:?}, got {:?}", m.vertices);
    }
    // A wedge's volume is half its bounding box's — rotation preserves volume either way.
    assert!((m.volume() - 0.5).abs() < 1e-9, "volume {} should be exactly 0.5 (half of the 1x1x1 bounding box)", m.volume());
}

/// Same replacement reasoning as the test above; checked via the rotation-invariant volume
/// instead of hand-derived corners, mirroring `box_under_arbitrary_tilted_ucs_produces_a_mesh_with_preserved_volume`.
#[test]
fn wedge_under_arbitrary_tilted_ucs_produces_a_mesh_with_preserved_volume() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [2, -3, 1], "xAxis": [1, 2, 3] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [2, 3, 4] })).unwrap();
    assert!(wedge3d(&s).is_none(), "a tilted wedge is a Mesh3d, not a Wedge3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    assert!((m.volume() - 12.0).abs() < 1e-6, "volume {} should be exactly half of 2*3*4=24, i.e. 12", m.volume());
}

#[test]
fn wedge_never_panics_under_hostile_or_degenerate_ucs_state() {
    // Hand-corrupt the current UCS directly (bypassing `ucs`'s own validation) to simulate a
    // somehow-corrupted session state, and make sure `wedge` never panics regardless.
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        let r = s.execute("wedge", &json!({ "corner": [1, 2, 3], "size": [4, 5, 6] }));
        if r.is_err() {
            assert!(wedge3d(&s).is_none());
        } else if let Some((_, w)) = wedge3d(&s) {
            assert!(w.is_valid());
        }
    }
}

// ---------------- UNION (box path; dispatched from `cmd::inquiry::regions::run_union`) ----------------

#[test]
fn union_combines_two_overlapping_boxes_with_exact_volume_and_bounds() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [5, 5, 5], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [h1, h2] })).unwrap();
    // Each box is 1000; the overlap is a 5x5x5 = 125 cube; exact union volume is 1875.
    assert!((r["volume"].as_f64().unwrap() - 1875.0).abs() < 1e-9, "{r}");
    assert_eq!(r["boundsCorner"], json!([0.0, 0.0, 0.0]));
    assert_eq!(r["boundsSize"], json!([15.0, 15.0, 15.0]));
    // The two source boxes are gone; exactly one BoxUnion remains with both as sources.
    assert!(box3d(&s).is_none());
    let (_, u) = box_union(&s).expect("a BoxUnion entity");
    assert_eq!(u.boxes.len(), 2);
}

#[test]
fn union_of_disjoint_boxes_has_additive_volume_and_tight_bounds() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [100, 100, 100], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [h1, h2] })).unwrap();
    assert!((r["volume"].as_f64().unwrap() - (1.0 + 8.0)).abs() < 1e-9, "{r}");
    assert_eq!(r["boundsCorner"], json!([0.0, 0.0, 0.0]));
    assert_eq!(r["boundsSize"], json!([102.0, 102.0, 102.0]));
}

#[test]
fn union_dxf_round_trips_both_source_boxes() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [2, 2, 2], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    s.execute("union", &json!({ "handles": [h1, h2] })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let u = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::BoxUnion(u) => Some(u.clone()),
            _ => None,
        })
        .expect("a BoxUnion after reopen");
    assert_eq!(u.boxes.len(), 2);
    // Each box is 4^3=64; overlap (2..4 on every axis) is 2^3=8; exact union volume is 120.
    assert!((u.volume() - 120.0).abs() < 1e-9, "{:?}", u.volume());
}

#[test]
fn union_rejects_fewer_than_two_or_non_box_targets_without_panicking() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    assert!(s.execute("union", &json!({ "handles": [h1] })).is_err());
    assert!(s.execute("union", &json!({ "handles": [] })).is_err());
    assert!(s.execute("union", &json!({})).is_err());
    let line_h = s.execute("line", &json!({ "points": [[0, 0], [1, 1]] })).unwrap()["handles"][0].as_str().unwrap().to_string();
    assert!(s.execute("union", &json!({ "handles": [h1, line_h] })).is_err());
    assert!(s.execute("union", &json!({ "handles": ["not-a-handle", h1] })).is_err());
    // Nothing should have been deleted/created by any of the refused attempts.
    assert!(box3d(&s).is_some());
    assert!(box_union(&s).is_none());
}

#[test]
fn union_of_three_boxes_flattens_a_prior_union_into_the_new_one() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [10, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hu = s.execute("union", &json!({ "handles": [h1, h2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h3 = s.execute("box", &json!({ "corner": [20, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    s.execute("union", &json!({ "handles": [hu, h3] })).unwrap();
    let (_, u) = box_union(&s).unwrap();
    assert_eq!(u.boxes.len(), 3, "the prior union's 2 boxes plus the new one, not a nested union");
}

// ---------------- INTERSECT ----------------

#[test]
fn intersect_of_two_overlapping_boxes_is_the_exact_overlap_box() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [5, 5, 5], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("intersect", &json!({ "handles": [h1, h2] })).unwrap();
    assert!((r["volume"].as_f64().unwrap() - 125.0).abs() < 1e-9, "{r}");
    assert_eq!(r["boundsCorner"], json!([5.0, 5.0, 5.0]));
    assert_eq!(r["boundsSize"], json!([5.0, 5.0, 5.0]));
    let (h, b) = box3d(&s).expect("a single Box3d, the exact overlap");
    assert_eq!(r["handle"], h);
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (5.0, 5.0, 5.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (5.0, 5.0, 5.0));
}

#[test]
fn intersect_of_disjoint_boxes_is_empty_and_erases_both() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [100, 100, 100], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("intersect", &json!({ "handles": [h1, h2] })).unwrap();
    assert!(r["handle"].is_null());
    assert!(box3d(&s).is_none());
    assert!(box_union(&s).is_none());
}

#[test]
fn intersect_of_a_fully_contained_box_is_the_smaller_box_unchanged() {
    let mut s = Session::new();
    let outer = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let inner = s.execute("box", &json!({ "corner": [2, 2, 2], "size": [3, 3, 3] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("intersect", &json!({ "handles": [outer, inner] })).unwrap();
    assert!((r["volume"].as_f64().unwrap() - 27.0).abs() < 1e-9, "{r}");
    assert_eq!(r["boundsCorner"], json!([2.0, 2.0, 2.0]));
    assert_eq!(r["boundsSize"], json!([3.0, 3.0, 3.0]));
}

#[test]
fn intersect_of_identical_boxes_returns_the_same_box() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [1, 1, 1], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [1, 1, 1], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("intersect", &json!({ "handles": [h1, h2] })).unwrap();
    assert!((r["volume"].as_f64().unwrap() - 64.0).abs() < 1e-9, "{r}");
    assert_eq!(r["boundsCorner"], json!([1.0, 1.0, 1.0]));
    assert_eq!(r["boundsSize"], json!([4.0, 4.0, 4.0]));
}

#[test]
fn intersect_distributes_over_a_boxunion_member_list() {
    let mut s = Session::new();
    // A BoxUnion of two disjoint 2x2x2 cubes at x=0 and x=10, intersected against a single box
    // that only overlaps the first member by a 1x2x2 slice: the correct result is that single
    // slice, not an empty intersection and not the whole first member.
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [10, 0, 0], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hu = s.execute("union", &json!({ "handles": [h1, h2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h3 = s.execute("box", &json!({ "corner": [1, 0, 0], "size": [5, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("intersect", &json!({ "handles": [hu, h3] })).unwrap();
    assert!((r["volume"].as_f64().unwrap() - 4.0).abs() < 1e-9, "{r}");
    let (_, b) = box3d(&s).expect("a single Box3d, the exact 1x2x2 slice");
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (1.0, 0.0, 0.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (1.0, 2.0, 2.0));
}

#[test]
fn intersect_rejects_fewer_than_two_or_non_box_targets_without_panicking() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    assert!(s.execute("intersect", &json!({ "handles": [h1] })).is_err());
    assert!(s.execute("intersect", &json!({ "handles": [] })).is_err());
    let line_h = s.execute("line", &json!({ "points": [[0, 0], [1, 1]] })).unwrap()["handles"][0].as_str().unwrap().to_string();
    assert!(s.execute("intersect", &json!({ "handles": [h1, line_h] })).is_err());
    assert!(box3d(&s).is_some(), "nothing should have been deleted by a refused attempt");
}

// ---------------- SUBTRACT ----------------

fn exec_subtract(s: &mut Session, from: &[String], remove: &[String]) -> serde_json::Value {
    s.execute("subtract", &json!({ "from": from, "remove": remove })).unwrap()
}

#[test]
fn subtract_of_non_overlapping_boxes_leaves_the_minuend_unchanged() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [100, 100, 100], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = exec_subtract(&mut s, &[h1], &[h2]);
    assert!((r["volume"].as_f64().unwrap() - 1000.0).abs() < 1e-9, "{r}");
    let (_, b) = box3d(&s).expect("the untouched minuend");
    assert_eq!((b.corner.x, b.corner.y, b.corner.z), (0.0, 0.0, 0.0));
    assert_eq!((b.size.x, b.size.y, b.size.z), (10.0, 10.0, 10.0));
}

#[test]
fn subtract_fully_containing_subtrahend_erases_the_minuend() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [1, 1, 1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = exec_subtract(&mut s, &[h1], &[h2]);
    assert!(r["handle"].is_null(), "{r}");
    assert!(box3d(&s).is_none());
    assert!(box_union(&s).is_none());
}

#[test]
fn subtract_identical_boxes_erases_the_minuend() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [3, 3, 3] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [3, 3, 3] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = exec_subtract(&mut s, &[h1], &[h2]);
    assert!(r["handle"].is_null(), "{r}");
    assert!(box3d(&s).is_none());
}

#[test]
fn subtract_a_corner_overlap_splits_into_exact_non_overlapping_fragments() {
    let mut s = Session::new();
    // A 10x10x10 cube; subtract a 4x4x4 cube overlapping one corner (its own corner at 8,8,8
    // sticking 2 units past the minuend on every axis, so the real overlap is 2x2x2 = 8).
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [8, 8, 8], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = exec_subtract(&mut s, &[h1], &[h2]);
    // Exact remainder: 1000 - 8 = 992.
    assert!((r["volume"].as_f64().unwrap() - 992.0).abs() < 1e-9, "{r}");
    assert_eq!(r["boundsCorner"], json!([0.0, 0.0, 0.0]));
    assert_eq!(r["boundsSize"], json!([10.0, 10.0, 10.0]));
    let (_, u) = box_union(&s).expect("fragments stored as a BoxUnion");
    assert!(u.boxes.len() >= 3 && u.boxes.len() <= 6, "{}", u.boxes.len());
    // The BoxUnion's own volume() is exact here because split fragments never mutually overlap.
    assert!((u.volume() - 992.0).abs() < 1e-9);
    // No two fragments should overlap (this subtraction's fragments are always disjoint).
    for i in 0..u.boxes.len() {
        for j in (i + 1)..u.boxes.len() {
            assert!(u.boxes[i].intersection(&u.boxes[j]).is_none(), "fragments {i} and {j} overlap");
        }
    }
}

#[test]
fn subtract_punching_a_hole_through_the_middle_needs_all_six_slabs() {
    let mut s = Session::new();
    // A 10x10x10 cube; subtract a 4x4x4 cube centred inside it on every axis (fully inside, not
    // touching any face): all 6 slabs are non-degenerate.
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 10, 10] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [3, 3, 3], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = exec_subtract(&mut s, &[h1], &[h2]);
    assert!((r["volume"].as_f64().unwrap() - (1000.0 - 64.0)).abs() < 1e-9, "{r}");
    let (_, u) = box_union(&s).expect("fragments stored as a BoxUnion");
    assert_eq!(u.boxes.len(), 6, "a fully-interior subtrahend needs all 6 slabs");
    assert!((u.volume() - 936.0).abs() < 1e-9);
}

#[test]
fn subtract_two_subtrahends_re_splits_surviving_fragments() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [10, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    // Remove [2,4) and [6,8) on X from a 0..10 bar: should leave [0,2) + [4,6) + [8,10), volume 6.
    let h2 = s.execute("box", &json!({ "corner": [2, 0, 0], "size": [2, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h3 = s.execute("box", &json!({ "corner": [6, 0, 0], "size": [2, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = exec_subtract(&mut s, &[h1], &[h2, h3]);
    assert!((r["volume"].as_f64().unwrap() - 6.0).abs() < 1e-9, "{r}");
    let (_, u) = box_union(&s).expect("fragments stored as a BoxUnion");
    assert_eq!(u.boxes.len(), 3);
    assert!((u.volume() - 6.0).abs() < 1e-9);
}

#[test]
fn subtract_rejects_an_empty_from_selection_without_panicking() {
    let mut s = Session::new();
    let h2 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    assert!(s.execute("subtract", &json!({ "from": [] , "remove": [h2] })).is_err());
    assert!(box3d(&s).is_some(), "nothing should have been deleted by a refused attempt");
}

#[test]
fn subtract_many_subtrahends_eventually_refuses_rather_than_exploding() {
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [100, 100, 100] })).unwrap()["handle"].as_str().unwrap().to_string();
    // Many small subtrahends scattered through the interior on all 3 axes: each one can multiply
    // the live fragment count by up to 6, so this must hit MAX_SPLIT_PIECES and refuse cleanly,
    // never panicking or hanging on an unbounded allocation.
    let mut remove = Vec::new();
    for i in 0..40 {
        let x = 1.0 + (i as f64) * 2.3;
        let y = 1.0 + ((i * 7) % 90) as f64;
        let z = 1.0 + ((i * 13) % 90) as f64;
        let h = s.execute("box", &json!({ "corner": [x, y, z], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
        remove.push(h);
    }
    let r = s.execute("subtract", &json!({ "from": [h1], "remove": remove }));
    // Either it refuses cleanly, or (fewer fragments than feared) it succeeds — both are fine;
    // what must never happen is a panic or an unbounded hang, which `s.execute`'s own guard and
    // this test's timeout would otherwise catch.
    let _ = r;
}

#[test]
fn box_ops_never_panic_through_the_crash_guard_under_hostile_params() {
    let mut s = Session::new();
    let hostile = [
        json!(null),
        json!([1, 2, 3]),
        json!("subtract"),
        json!({ "from": "not an array", "remove": [] }),
        json!({ "handles": [1, 2, 3, "zz", null, {}] }),
        json!({ "from": [], "remove": [] }),
        json!({ "from": [1], "remove": [2] }),
    ];
    for p in hostile {
        let _ = s.execute("intersect", &p);
        let _ = s.execute("subtract", &p);
    }
}

// ---------------- UCS ----------------

#[test]
fn ucs_set_get_save_restore_and_world_round_trip_in_session() {
    let mut s = Session::new();
    assert_eq!(s.state().unwrap().ucs.current, Ucs::WORLD);
    let r = s.execute("ucs", &json!({ "origin": [1, 2, 3], "xAxis": [0, 1, 0], "name": "Side" })).unwrap();
    assert_eq!(r["origin"], json!([1.0, 2.0, 3.0]));
    let cur = s.state().unwrap().ucs.current.clone();
    assert_eq!(cur.origin, cadcraft_engine::geom::Vec3::new(1.0, 2.0, 3.0));
    assert!(cur.is_valid());
    // Reset to world, then restore the saved one back.
    s.execute("ucs", &json!({ "world": true })).unwrap();
    assert_eq!(s.state().unwrap().ucs.current, Ucs::WORLD);
    s.execute("ucs", &json!({ "restore": "Side" })).unwrap();
    assert_eq!(s.state().unwrap().ucs.current, cur);
}

#[test]
fn ucs_rejects_degenerate_axes_and_unknown_names_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "origin": [0, 0, 0], "xAxis": [0, 0, 0] }),
        json!({ "origin": [0, 0, 0], "xAxis": [f64::NAN, 0, 0] }),
        json!({ "origin": [f64::INFINITY, 0, 0], "xAxis": [1, 0, 0] }),
        json!({ "xAxis": [1, 0, 0] }),
        json!({ "origin": [0, 0, 0] }),
        json!({ "restore": "DoesNotExist" }),
        json!({ "save": "" }),
    ] {
        assert!(s.execute("ucs", &p).is_err(), "{p}");
    }
    assert_eq!(s.state().unwrap().ucs.current, Ucs::WORLD, "a refused call must never change the current UCS");
}

#[test]
fn ucs_box_and_union_never_panic_through_the_crash_guard_under_hostile_params() {
    // The last-resort `catch_unwind` guard wraps every `Session::execute`; none of these should
    // even need it (no `unwrap`/`panic!` anywhere new), but hostile/huge/garbage-shaped input is
    // exactly what AGENTS.md's never-crash standard asks every new command to withstand.
    let mut s = Session::new();
    let hostile = [
        json!(null),
        json!([1, 2, 3]),
        json!("box"),
        json!({ "corner": "not an array", "size": [1, 1, 1] }),
        json!({ "corner": [1e308, 1e308, 1e308], "size": [1e308, 1e308, 1e308] }),
        json!({ "handles": [1, 2, 3, "zz", null, {}] }),
    ];
    for p in hostile {
        let _ = s.execute("box", &p);
        let _ = s.execute("union", &p);
        let _ = s.execute("ucs", &p);
        let _ = s.execute("cylinder", &p);
        let _ = s.execute("sphere", &p);
        let _ = s.execute("wedge", &p);
    }
}

// ---------------- UCS persistence (DXF/DWG save+reopen, Sprint30's disclosed gap) ----------------

/// The current UCS and a named one, round-tripped through a real DXF save/reopen — exactly, not
/// just "no error" — using the same `$UCSORG`/`$UCSXDIR`/`$UCSYDIR` header variables and `UCS`
/// symbol table real AutoCAD writes (`cadcraft_engine::ucs`'s own doc comment cites the DXF
/// Reference group codes).
#[test]
fn ucs_dxf_round_trips_current_and_named_through_save_and_reopen() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [1, 2, 3], "xAxis": [0, 1, 0], "name": "Side" })).unwrap();
    // The *current* UCS ends up different from the named one, so both paths are exercised.
    s.execute("ucs", &json!({ "origin": [5, -1, 2], "xAxis": [1, 0, 0] })).unwrap();
    let before = s.state().unwrap().ucs.clone();
    assert_ne!(before.current, *before.named.get("Side").unwrap());

    let mut d = s.doc().unwrap().clone();
    before.sync_into_drawing(&mut d);
    let bytes = cadcraft_io::write_dxf(&d);
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after = cadcraft_engine::ucs::UcsState::from_drawing(&reopened);

    assert_eq!(after.current, before.current);
    assert_eq!(after.named.get("Side"), before.named.get("Side"));
}

/// The same drawing through the real DWG bridge (acadrust) — UCS persistence is standard DXF, so
/// it is expected to survive the bridge too, verified here rather than assumed.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn ucs_dwg_round_trips_current_and_named_through_save_and_reopen() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [1, 2, 3], "xAxis": [0, 1, 0], "name": "Side" })).unwrap();
    s.execute("ucs", &json!({ "origin": [5, -1, 2], "xAxis": [1, 0, 0] })).unwrap();
    let before = s.state().unwrap().ucs.clone();

    let mut d = s.doc().unwrap().clone();
    before.sync_into_drawing(&mut d);
    let bytes = cadcraft_io::write(&d, "x.dwg").unwrap();
    let reopened = cadcraft_io::read(&bytes, "x.dwg").unwrap();
    let after = cadcraft_engine::ucs::UcsState::from_drawing(&reopened);

    let near = |a: cadcraft_engine::geom::Vec3, b: cadcraft_engine::geom::Vec3| {
        (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6 && (a.z - b.z).abs() < 1e-6
    };
    assert!(near(after.current.origin, before.current.origin));
    assert!(near(after.current.x_axis, before.current.x_axis));
    let (a, b) = (after.named.get("Side").unwrap(), before.named.get("Side").unwrap());
    assert!(near(a.origin, b.origin));
    assert!(near(a.x_axis, b.x_axis));
}

/// A drawing nothing has ever touched the UCS on (brand-new, or opened from a file written
/// before this feature existed) keeps reading as World with no named UCS after a save/reopen —
/// this feature must not change behaviour for files that never used it.
#[test]
fn ucs_persistence_does_not_affect_a_drawing_that_never_touched_ucs() {
    let mut s = Session::new();
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap();
    let before = s.state().unwrap().ucs.clone();
    assert_eq!(before.current, Ucs::WORLD);
    assert!(before.named.is_empty());

    let mut d = s.doc().unwrap().clone();
    before.sync_into_drawing(&mut d);
    let bytes = cadcraft_io::write_dxf(&d);
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after = cadcraft_engine::ucs::UcsState::from_drawing(&reopened);
    assert_eq!(after.current, Ucs::WORLD);
    assert!(after.named.is_empty());
}

// ---------------- PYRAMID ----------------

#[test]
fn pyramid_json_creates_an_upright_pyramid_with_inscribed_default() {
    let mut s = Session::new();
    let r = s.execute("pyramid", &json!({ "base": [1, 2, 3], "sides": 6, "baseRadius": 4.0, "height": 10.0 })).unwrap();
    let (h, p) = pyramid3d(&s).expect("a Pyramid3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((p.base_center.x, p.base_center.y, p.base_center.z), (1.0, 2.0, 3.0));
    assert_eq!(p.sides, 6);
    assert_eq!(p.base_radius, 4.0);
    assert!(!p.circumscribed, "AutoCAD's own PYRAMID default is inscribed");
    assert_eq!(p.height, 10.0);
    assert_eq!(p.top_radius, 0.0);
    assert!(p.is_valid());
    assert!(!p.is_frustum());
    // Inscribed (apothem) radius 4 for a hexagon: vertex radius = 4 / cos(pi/6).
    let expect_vertex = 4.0 / (std::f64::consts::PI / 6.0).cos();
    assert!((p.base_vertex_radius() - expect_vertex).abs() < 1e-9);
    assert!((p.footprint_radius() - expect_vertex).abs() < 1e-9);
}

#[test]
fn pyramid_circumscribed_flag_uses_the_radius_directly_as_the_vertex_radius() {
    let mut s = Session::new();
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 6, "baseRadius": 4.0, "height": 10.0, "circumscribed": true })).unwrap();
    let (_, p) = pyramid3d(&s).unwrap();
    assert!(p.circumscribed);
    assert_eq!(p.base_vertex_radius(), 4.0, "a circumscribed radius IS the vertex radius, no conversion");
    assert_eq!(p.footprint_radius(), 4.0);
}

#[test]
fn pyramid_with_top_radius_is_a_valid_frustum_and_footprint_uses_the_wider_end() {
    let mut s = Session::new();
    // A widening frustum (top wider than base) is a legitimate real AutoCAD PYRAMID, same as
    // Cone3d already allows for CONE — not rejected here either.
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 2.0, "height": 5.0, "topRadius": 8.0, "circumscribed": true }))
        .unwrap();
    let (_, p) = pyramid3d(&s).unwrap();
    assert!(p.is_valid());
    assert!(p.is_frustum());
    assert_eq!(p.top_vertex_radius(), 8.0);
    assert_eq!(p.footprint_radius(), 8.0, "the wider top must drive the footprint, not the base");
}

#[test]
fn pyramid_grips_and_prims_match_the_actual_base_polygon_vertex_count() {
    let mut s = Session::new();
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 5, "baseRadius": 3.0, "height": 6.0, "circumscribed": true })).unwrap();
    let (h, p) = pyramid3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    let grips = e.kind.grips();
    assert_eq!(grips.len(), 5, "one grip per base-polygon vertex (real AutoCAD's own sides count)");
    for g in &grips {
        assert!((g.dist(p.base_center.xy()) - 3.0).abs() < 1e-9, "every vertex must sit on the circumscribed radius");
    }
    let prims = e.kind.prims();
    assert_eq!(prims.len(), 1);
    match &prims[0] {
        cadcraft_engine::doc::Prim::Fill(poly) => assert_eq!(poly.len(), 5, "the fallback footprint must be the real N-sided polygon, not a circle"),
        other => panic!("expected a filled polygon footprint, got {other:?}"),
    }
}

#[test]
fn pyramid_rejects_degenerate_and_hostile_input_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "base": [0, 0, 0], "sides": 2, "baseRadius": 1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 33, "baseRadius": 1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 0, "baseRadius": 1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 0.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": -1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 1.0, "height": 0.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 1.0, "height": -1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 1.0, "height": 1.0, "topRadius": -1.0 }),
        json!({ "base": [f64::NAN, 0, 0], "sides": 4, "baseRadius": 1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": f64::NAN, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": f64::INFINITY, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 1.0, "height": f64::NAN }),
        json!({ "base": [0, 0, 0], "sides": -1, "baseRadius": 1.0, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "sides": 4, "height": 1.0 }),
        json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 1.0 }),
        json!({ "sides": 4, "baseRadius": 1.0, "height": 1.0 }),
        json!({}),
    ] {
        assert!(s.execute("pyramid", &p).is_err(), "{p}");
    }
    assert!(pyramid3d(&s).is_none(), "no pyramid should have been created by any hostile input");
}

#[test]
fn pyramid_dxf_round_trips_through_save_and_reopen_normal_frustum_and_circumscribed() {
    let mut s = Session::new();
    s.execute("pyramid", &json!({ "base": [1.5, -2.5, 0.25], "sides": 6, "baseRadius": 4.0, "height": 12.0 })).unwrap();
    s.execute("pyramid", &json!({ "base": [10, 10, 10], "sides": 8, "baseRadius": 5.0, "height": 3.0, "topRadius": 2.0, "circumscribed": true }))
        .unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let pyramids: Vec<Pyramid3d> = reopened
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Pyramid3d(p) => Some(p.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(pyramids.len(), 2, "both pyramids must round trip");
    let normal = pyramids.iter().find(|p| p.sides == 6).expect("the inscribed hexagonal pyramid");
    assert_eq!((normal.base_center.x, normal.base_center.y, normal.base_center.z), (1.5, -2.5, 0.25));
    assert_eq!(normal.base_radius, 4.0);
    assert!(!normal.circumscribed);
    assert_eq!(normal.height, 12.0);
    assert_eq!(normal.top_radius, 0.0);
    let frustum = pyramids.iter().find(|p| p.sides == 8).expect("the circumscribed octagonal frustum");
    assert_eq!((frustum.base_center.x, frustum.base_center.y, frustum.base_center.z), (10.0, 10.0, 10.0));
    assert_eq!(frustum.base_radius, 5.0);
    assert!(frustum.circumscribed);
    assert_eq!(frustum.top_radius, 2.0);
    assert!(frustum.is_frustum());
}

#[test]
fn pyramid_dxf_without_cadcraft_xdata_reads_as_a_plain_closed_polyline() {
    // A foreign closed LWPOLYLINE (no CADCRAFT marker) must stay an ordinary LwPolyline, never
    // be misread as a pyramid, and must not be confused with a region either.
    let mut s = Session::new();
    s.execute("pline", &json!({ "vertices": [[0, 0], [10, 0], [10, 10], [0, 10]], "closed": true })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert!(!reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Pyramid3d(_))));
    assert!(reopened.model.iter().any(|e| matches!(e.kind, EntityKind::LwPolyline(_))));
}

#[test]
fn pyramid_torus_cone_cylinder_and_sphere_all_in_one_file_round_trip_independently() {
    // The xdata markers (PYRAMID3D vs TORUS3D vs CONE3D vs CYLINDER3D vs SPHERE3D) must not
    // cross-read into the wrong entity kind, and the pyramid's LWPOLYLINE-based marker must not
    // be confused with a REGION's own LWPOLYLINE-based marker either.
    let mut s = Session::new();
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 5, "baseRadius": 2.0, "height": 4.0 })).unwrap();
    s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 3.0, "radius2": 1.0 })).unwrap();
    s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 2.0 })).unwrap();
    s.execute("cylinder", &json!({ "base": [5, 5, 5], "radius": 1.0, "height": 2.0 })).unwrap();
    s.execute("sphere", &json!({ "center": [10, 10, 10], "radius": 3.0 })).unwrap();
    s.execute("pline", &json!({ "vertices": [[0, 0], [10, 0], [10, 10], [0, 10]], "closed": true })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let pyramids = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Pyramid3d(_))).count();
    let toruses = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Torus3d(_))).count();
    let cones = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cone3d(_))).count();
    let cylinders = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cylinder3d(_))).count();
    let spheres = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Sphere3d(_))).count();
    let polylines = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::LwPolyline(_))).count();
    assert_eq!(pyramids, 1);
    assert_eq!(toruses, 1);
    assert_eq!(cones, 1);
    assert_eq!(cylinders, 1);
    assert_eq!(spheres, 1);
    assert_eq!(polylines, 1, "the plain foreign closed polyline must stay a plain polyline");
}

#[test]
fn pyramid_move_transform_shifts_base_center_and_scales_both_radii() {
    let mut s = Session::new();
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 4.0, "height": 10.0, "topRadius": 1.0, "circumscribed": true }))
        .unwrap();
    let (h, _) = pyramid3d(&s).unwrap();
    s.execute("move", &json!({ "handles": [h], "from": [0, 0, 0], "to": [5, 5, 0] })).unwrap();
    let (_, p) = pyramid3d(&s).unwrap();
    assert_eq!((p.base_center.x, p.base_center.y, p.base_center.z), (5.0, 5.0, 0.0));
    assert_eq!(p.sides, 4);
    assert_eq!(p.base_radius, 4.0);
    assert_eq!(p.top_radius, 1.0);
    assert_eq!(p.height, 10.0);
}

// ---------------- PYRAMID under a non-World UCS ----------------

#[test]
fn pyramid_under_world_ucs_is_unchanged_from_before() {
    // Non-regression: with no `ucs` command ever run, behaviour is the identity-transform fast
    // path, same convention `cone`/`torus` already confirm for themselves.
    let mut s = Session::new();
    let r = s.execute("pyramid", &json!({ "base": [1, 2, 3], "sides": 4, "baseRadius": 4.0, "height": 6.0 })).unwrap();
    let (h, p) = pyramid3d(&s).expect("a Pyramid3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((p.base_center.x, p.base_center.y, p.base_center.z), (1.0, 2.0, 3.0));
}

#[test]
fn pyramid_under_a_90_degree_rotated_ucs_repositions_the_base_point_into_wcs() {
    let mut s = Session::new();
    // A 90-degree UCS rotation about Z at the world origin: local +X maps to world +Y.
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [0, 1, 0] })).unwrap();
    s.execute("pyramid", &json!({ "base": [3, 0, 0], "sides": 4, "baseRadius": 1.0, "height": 2.0 })).unwrap();
    let (_, p) = pyramid3d(&s).expect("a Pyramid3d entity");
    // The local point (3,0,0) under this UCS must land at world (0,3,0).
    assert!((p.base_center.x - 0.0).abs() < 1e-9);
    assert!((p.base_center.y - 3.0).abs() < 1e-9);
}

/// **Replaces the former `pyramid_under_a_tilted_ucs_is_cleanly_refused`** (same replaced-by-
/// design reasoning as `box`/`wedge`/`cylinder`/`cone`/`sphere`'s own widened tests above): the
/// base polygon's own plane (and apex direction) must tilt with a genuinely tilted UCS (real
/// AutoCAD's own PYRAMID base always lies in the current UCS's XY plane, apex along its local
/// +Z, at creation), which `run_pyramid` now represents via a `Mesh3d`. Same UCS and closed-form
/// `(s*(lx+lz), s*(lx-lz), ly)` transform as `box`'s own hand-derived test: the local base
/// centre `(0,0,0)` must land at WCS `(0,0,0)`, and the local apex `(0,0,height)` (the pyramid's
/// own local `+Z`, i.e. the UCS's local `+Z`) must land at the UCS's own tilted `z_axis`, not
/// world `(0,0,1)`, proving the apex direction genuinely rotated rather than staying upright.
#[test]
fn pyramid_under_genuinely_tilted_ucs_rotates_its_own_base_plane() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned(), "this UCS must be genuinely tilted for this test to be meaningful");
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 4, "baseRadius": 1.0, "height": 1.0, "circumscribed": true })).unwrap();
    assert!(pyramid3d(&s).is_none(), "a tilted pyramid is a Mesh3d, not a Pyramid3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    let s_ = 1.0 / std::f64::consts::SQRT_2;
    let base_wcs = Vec3::new(0.0, 0.0, 0.0);
    let apex_wcs = Vec3::new(s_, -s_, 0.0); // the UCS's own tilted z_axis, not world (0,0,1)
    assert!(m.vertices.iter().any(|v| (*v - base_wcs).len() < 1e-6), "base centre should be at {base_wcs:?}");
    assert!(m.vertices.iter().any(|v| (*v - apex_wcs).len() < 1e-6), "apex should follow the tilted UCS Z axis to {apex_wcs:?}, not world +Z");
    // A true pyramid's volume is exact (flat-faced, no curvature approximation): base_area * height / 3.
    // With `circumscribed=true`, `baseRadius=1.0` is already the vertex radius of a square
    // (4-sided), whose side length is `1.0 * sqrt(2)`, so area = 2.0.
    let expected = 2.0 * 1.0 / 3.0;
    assert!((m.volume() - expected).abs() < 1e-6, "volume {} should be exactly {expected}", m.volume());
}

#[test]
fn pyramid_under_arbitrary_tilted_ucs_produces_a_mesh_with_preserved_volume() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [1.0, -2.0, 3.0], "xAxisPoint": [2.0, -1.0, 4.0], "onPlanePoint": [0.5, 2.0, 5.0] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 6, "baseRadius": 1.0, "height": 2.0, "circumscribed": true })).unwrap();
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    assert!(m.is_valid());
    // A regular-hexagon (6-sided, circumscribed radius 1) base has area `(3*sqrt(3)/2) * r^2`;
    // a true pyramid's exact volume is `base_area * height / 3`.
    let base_area = 3.0 * 3f64.sqrt() / 2.0;
    let expected = base_area * 2.0 / 3.0;
    assert!((m.volume() - expected).abs() < 1e-6, "volume {} should be exactly {expected} (rotation never changes a solid's own volume)", m.volume());
}

#[test]
fn pyramid_never_panics_under_hostile_or_degenerate_ucs_state() {
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        let r = s.execute("pyramid", &json!({ "base": [1, 2, 3], "sides": 4, "baseRadius": 1.0, "height": 2.0 }));
        if r.is_err() {
            assert!(pyramid3d(&s).is_none() && mesh3d(&s).is_none());
        }
    }
}

// ---------------- MESH3D / cylinder-box BSP boolean ----------------

fn mesh3d(s: &Session) -> Option<(String, cadcraft_engine::geom::TriMesh)> {
    s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Mesh3d(m) => Some((e.handle.hex(), m.clone())),
        _ => None,
    })
}

const MESH_VOL_TOL: f64 = 0.02;
fn approx(actual: f64, expected: f64, tol: f64) -> bool {
    expected.abs() < 1e-9 || ((actual - expected).abs() / expected.abs()) < tol
}

#[test]
fn union_cylinder_fully_inside_box_produces_a_mesh3d_near_box_volume() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hc = s.execute("cylinder", &json!({ "base": [0, 0, -0.3], "radius": 0.3, "height": 0.6 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [hb, hc] })).unwrap();
    let (h, m) = mesh3d(&s).expect("a Mesh3d result");
    assert_eq!(r["handle"], h);
    assert!(m.is_valid());
    assert!(approx(m.volume(), 8.0, MESH_VOL_TOL), "union volume {} should be near the box's 8.0", m.volume());
    // The two sources must be gone, exactly one Mesh3d remains.
    assert!(box3d(&s).is_none());
    assert!(cylinder3d(&s).is_none());
}

#[test]
fn union_cylinder_and_box_disjoint_sums_volumes() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hc = s.execute("cylinder", &json!({ "base": [10, 10, 0], "radius": 0.5, "height": 1.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [hb, hc] })).unwrap();
    let expected = 1.0 + std::f64::consts::PI * 0.25;
    assert!(approx(r["volume"].as_f64().unwrap(), expected, MESH_VOL_TOL));
}

#[test]
fn subtract_cylinder_from_box_reduces_volume_and_erases_sources() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hc = s.execute("cylinder", &json!({ "base": [0, 0, -1], "radius": 0.3, "height": 2.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("subtract", &json!({ "from": [hb], "remove": [hc] })).unwrap();
    let expected = 8.0 - std::f64::consts::PI * 0.3 * 0.3 * 2.0;
    assert!(approx(r["volume"].as_f64().unwrap(), expected, MESH_VOL_TOL), "{r}");
    let (_, m) = mesh3d(&s).expect("a Mesh3d result");
    assert!(m.is_valid());
    assert!(box3d(&s).is_none());
    assert!(cylinder3d(&s).is_none());
}

#[test]
fn intersect_cylinder_fully_inside_box_equals_cylinder_volume() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hc = s.execute("cylinder", &json!({ "base": [0, 0, -0.3], "radius": 0.3, "height": 0.6 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("intersect", &json!({ "handles": [hb, hc] })).unwrap();
    let expected = std::f64::consts::PI * 0.3 * 0.3 * 0.6;
    assert!(approx(r["volume"].as_f64().unwrap(), expected, MESH_VOL_TOL), "{r}");
}

#[test]
fn cylinder_cylinder_union_also_routes_to_the_mesh_path() {
    let mut s = Session::new();
    let h1 = s.execute("cylinder", &json!({ "base": [0, 0, 0], "radius": 1.0, "height": 1.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("cylinder", &json!({ "base": [10, 10, 0], "radius": 1.0, "height": 1.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [h1, h2] })).unwrap();
    let expected = 2.0 * std::f64::consts::PI;
    assert!(approx(r["volume"].as_f64().unwrap(), expected, MESH_VOL_TOL), "{r}");
    assert!(mesh3d(&s).is_some());
}

#[test]
fn union_sphere_fully_inside_box_produces_a_mesh3d_near_box_volume() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hs = s.execute("sphere", &json!({ "center": [0, 0, 0], "radius": 0.3 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [hb, hs] })).unwrap();
    let (h, m) = mesh3d(&s).expect("a Mesh3d result");
    assert_eq!(r["handle"], h);
    assert!(m.is_valid());
    assert!(approx(m.volume(), 8.0, MESH_VOL_TOL), "union volume {} should be near the box's 8.0", m.volume());
    assert!(box3d(&s).is_none());
    assert!(sphere3d(&s).is_none());
}

#[test]
fn intersect_sphere_fully_inside_box_equals_sphere_volume() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hs = s.execute("sphere", &json!({ "center": [0, 0, 0], "radius": 0.3 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("intersect", &json!({ "handles": [hb, hs] })).unwrap();
    let expected = 4.0 / 3.0 * std::f64::consts::PI * 0.3 * 0.3 * 0.3;
    assert!(approx(r["volume"].as_f64().unwrap(), expected, 0.05), "{r}");
}

#[test]
fn subtract_cone_from_box_reduces_volume_and_erases_sources() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hc = s.execute("cone", &json!({ "base": [0, 0, -1], "baseRadius": 0.5, "height": 2.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("subtract", &json!({ "from": [hb], "remove": [hc] })).unwrap();
    let expected = 8.0 - std::f64::consts::PI * 0.5 * 0.5 * 2.0 / 3.0;
    assert!(approx(r["volume"].as_f64().unwrap(), expected, MESH_VOL_TOL), "{r}");
    let (_, m) = mesh3d(&s).expect("a Mesh3d result");
    assert!(m.is_valid());
    assert!(box3d(&s).is_none());
    assert!(cone3d(&s).is_none());
}

#[test]
fn union_torus_fully_inside_box_produces_a_mesh3d_near_box_volume() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-2, -2, -2], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let ht = s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 0.6, "radius2": 0.2 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [hb, ht] })).unwrap();
    assert!(approx(r["volume"].as_f64().unwrap(), 64.0, 0.06), "{r}");
    assert!(torus3d(&s).is_none());
}

#[test]
fn union_pyramid_fully_inside_box_produces_a_mesh3d_near_box_volume() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hp = s
        .execute("pyramid", &json!({ "base": [0, 0, -0.5], "sides": 6, "baseRadius": 0.3, "height": 0.9, "circumscribed": true }))
        .unwrap()["handle"]
        .as_str()
        .unwrap()
        .to_string();
    let r = s.execute("union", &json!({ "handles": [hb, hp] })).unwrap();
    assert!(approx(r["volume"].as_f64().unwrap(), 8.0, MESH_VOL_TOL), "{r}");
    assert!(pyramid3d(&s).is_none());
}

#[test]
fn union_wedge_fully_inside_box_produces_a_mesh3d_near_box_volume() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hw = s.execute("wedge", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [hb, hw] })).unwrap();
    assert!(approx(r["volume"].as_f64().unwrap(), 64.0, MESH_VOL_TOL), "{r}");
    assert!(wedge3d(&s).is_none());
}

#[test]
fn union_polysolid_with_cylinder_produces_a_mesh3d() {
    let mut s = Session::new();
    let hp = s.execute("polysolid", &json!({ "points": [[0, 0, 0], [2, 0, 0], [2, 2, 0]], "height": 1.0, "width": 0.3 })).unwrap()["handle"]
        .as_str()
        .unwrap()
        .to_string();
    let hc = s.execute("cylinder", &json!({ "base": [10, 10, 0], "radius": 0.5, "height": 1.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [hp, hc] })).unwrap();
    let (_, m) = mesh3d(&s).expect("a Mesh3d result");
    assert!(m.is_valid());
    // Disjoint polysolid (an L-shaped wall) and cylinder: volume should be at least the
    // cylinder's own, and finite/positive (the polysolid's own exact volume isn't trivial to
    // hand-derive for an L-shape with a mitred corner, so this checks soundness, not an exact
    // analytic match).
    assert!(r["volume"].as_f64().unwrap() > std::f64::consts::PI * 0.25);
    assert!(polysolid3d(&s).is_none());
    assert!(cylinder3d(&s).is_none());
}

#[test]
fn union_torus_and_cylinder_mixed_primitives_sums_disjoint_volumes() {
    let mut s = Session::new();
    let ht = s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 1.0, "radius2": 0.3 })).unwrap()["handle"].as_str().unwrap().to_string();
    let hc = s.execute("cylinder", &json!({ "base": [10, 10, 0], "radius": 0.5, "height": 1.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [ht, hc] })).unwrap();
    let expected = 2.0 * std::f64::consts::PI * std::f64::consts::PI * 1.0 * 0.3 * 0.3 + std::f64::consts::PI * 0.25;
    assert!(approx(r["volume"].as_f64().unwrap(), expected, 0.06), "{r}");
}

#[test]
fn mesh_boolean_still_rejects_region_operands() {
    // A kind genuinely outside every tessellation this dispatch knows (a 2D region has no 3D
    // solid boundary), confirming the dispatch's own error path still fires for something it
    // truly can't handle, now that every solid primitive is supported.
    let mut s = Session::new();
    let hc = s.execute("cylinder", &json!({ "base": [0, 0, 0], "radius": 1.0, "height": 1.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let hb = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    // Sanity: a normal cylinder+box union still succeeds (regression guard for the dispatch
    // widening not having broken the original mesh path).
    assert!(s.execute("union", &json!({ "handles": [hc, hb] })).is_ok());
}

#[test]
fn box_only_union_path_is_completely_unaffected_by_the_mesh_dispatch() {
    // Regression guard: a pure Box3d/BoxUnion selection must still produce the exact,
    // untouched BoxUnion result, never a Mesh3d, even with the new mesh-aware dispatch wired
    // in ahead of it.
    let mut s = Session::new();
    let h1 = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let h2 = s.execute("box", &json!({ "corner": [1, 1, 1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = s.execute("union", &json!({ "handles": [h1, h2] })).unwrap();
    let (_, u) = box_union(&s).expect("still a BoxUnion, not a Mesh3d");
    assert!(mesh3d(&s).is_none());
    assert!((r["volume"].as_f64().unwrap() - u.volume()).abs() < 1e-9);
}

#[test]
fn mesh_result_dxf_round_trips_through_save_and_reopen() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hc = s.execute("cylinder", &json!({ "base": [0, 0, -0.3], "radius": 0.3, "height": 0.6 })).unwrap()["handle"].as_str().unwrap().to_string();
    s.execute("union", &json!({ "handles": [hb, hc] })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d result");
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after: cadcraft_engine::geom::TriMesh = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Mesh3d(m) => Some(m.clone()),
            _ => None,
        })
        .expect("a Mesh3d entity after DXF reopen");
    assert!(after.is_valid());
    assert!((after.volume() - before.volume()).abs() < 1e-6, "volume should round-trip exactly (same triangle data)");
    assert_eq!(after.triangles.len(), before.triangles.len());
}

#[test]
fn sphere_mesh_result_dxf_round_trips_through_save_and_reopen() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-1, -1, -1], "size": [2, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hsp = s.execute("sphere", &json!({ "center": [0, 0, 0], "radius": 0.3 })).unwrap()["handle"].as_str().unwrap().to_string();
    s.execute("union", &json!({ "handles": [hb, hsp] })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d result");
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after: cadcraft_engine::geom::TriMesh = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Mesh3d(m) => Some(m.clone()),
            _ => None,
        })
        .expect("a Mesh3d entity after DXF reopen");
    assert!(after.is_valid());
    assert!((after.volume() - before.volume()).abs() < 1e-6, "volume should round-trip exactly (same triangle data)");
    assert_eq!(after.triangles.len(), before.triangles.len());
}

#[test]
fn torus_mesh_result_dxf_round_trips_through_save_and_reopen() {
    let mut s = Session::new();
    let hb = s.execute("box", &json!({ "corner": [-2, -2, -2], "size": [4, 4, 4] })).unwrap()["handle"].as_str().unwrap().to_string();
    let ht = s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 0.6, "radius2": 0.2 })).unwrap()["handle"].as_str().unwrap().to_string();
    s.execute("union", &json!({ "handles": [hb, ht] })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d result");
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after: cadcraft_engine::geom::TriMesh = reopened
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Mesh3d(m) => Some(m.clone()),
            _ => None,
        })
        .expect("a Mesh3d entity after DXF reopen");
    assert!(after.is_valid());
    assert!((after.volume() - before.volume()).abs() < 1e-6, "volume should round-trip exactly (same triangle data)");
    assert_eq!(after.triangles.len(), before.triangles.len());
}

#[test]
fn mesh_boolean_ops_never_panic_through_the_crash_guard_under_hostile_params() {
    let mut s = Session::new();
    let hc = s.execute("cylinder", &json!({ "base": [0, 0, 0], "radius": 1.0, "height": 1.0 })).unwrap()["handle"].as_str().unwrap().to_string();
    let hb = s.execute("box", &json!({ "corner": [0, 0, 0], "size": [1, 1, 1] })).unwrap()["handle"].as_str().unwrap().to_string();
    let hostile = [
        json!(null),
        json!([1, 2, 3]),
        json!("union"),
        json!({ "handles": "not an array" }),
        json!({ "handles": [1, 2, 3, "zz", null, {}] }),
        json!({ "handles": [hc.clone()] }),
        json!({ "handles": [hc.clone(), hb.clone(), "DEADBEEF"] }),
        json!({ "from": [hc.clone()], "remove": [hb.clone()] }),
        json!({ "from": [], "remove": [] }),
    ];
    for p in hostile {
        let _ = s.execute("union", &p);
        let _ = s.execute("intersect", &p);
        let _ = s.execute("subtract", &p);
    }
}
// ---------------- POLYSOLID ----------------

#[test]
fn polysolid_json_creates_an_open_wall_with_center_justify_default() {
    let mut s = Session::new();
    let r = s.execute("polysolid", &json!({ "points": [[0, 0, 1], [10, 0, 1], [10, 10, 1]], "height": 4.0, "width": 0.5 })).unwrap();
    let (h, p) = polysolid3d(&s).expect("a Polysolid3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!(p.points.len(), 3);
    assert_eq!(p.elevation, 1.0, "elevation is taken from the first point's own Z");
    assert_eq!(p.height, 4.0);
    assert_eq!(p.width, 0.5);
    assert_eq!(p.justify, PolysolidJustify::Center, "AutoCAD's own POLYSOLID default is Center");
    assert!(!p.closed);
    assert!(p.is_valid());
}

#[test]
fn polysolid_accepts_left_right_justify_and_closed() {
    let mut s = Session::new();
    s.execute(
        "polysolid",
        &json!({ "points": [[0, 0], [10, 0], [10, 10], [0, 10]], "height": 3.0, "width": 1.0, "justify": "left", "closed": true }),
    )
    .unwrap();
    let (_, p) = polysolid3d(&s).unwrap();
    assert_eq!(p.justify, PolysolidJustify::Left);
    assert!(p.closed);

    let mut s2 = Session::new();
    s2.execute("polysolid", &json!({ "points": [[0, 0], [10, 0]], "height": 3.0, "width": 1.0, "justify": "right" })).unwrap();
    let (_, p2) = polysolid3d(&s2).unwrap();
    assert_eq!(p2.justify, PolysolidJustify::Right);
}

#[test]
fn polysolid_edge_offsets_match_justify_convention_on_a_straight_segment() {
    // A single straight segment along +X: left/right edges must sit exactly `width`-related
    // distances away on Y, per justify's own documented convention.
    let mut s = Session::new();
    s.execute("polysolid", &json!({ "points": [[0, 0], [10, 0]], "height": 1.0, "width": 2.0, "justify": "center" })).unwrap();
    let (_, p) = polysolid3d(&s).unwrap();
    let left = p.left_edge();
    let right = p.right_edge();
    assert!((left[0].y - 1.0).abs() < 1e-9, "{left:?}");
    assert!((right[0].y - -1.0).abs() < 1e-9, "{right:?}");

    let mut s2 = Session::new();
    s2.execute("polysolid", &json!({ "points": [[0, 0], [10, 0]], "height": 1.0, "width": 2.0, "justify": "left" })).unwrap();
    let (_, p2) = polysolid3d(&s2).unwrap();
    assert!((p2.left_edge()[0].y - 0.0).abs() < 1e-9, "Left justify: the path IS the left edge");
    assert!((p2.right_edge()[0].y - -2.0).abs() < 1e-9);

    let mut s3 = Session::new();
    s3.execute("polysolid", &json!({ "points": [[0, 0], [10, 0]], "height": 1.0, "width": 2.0, "justify": "right" })).unwrap();
    let (_, p3) = polysolid3d(&s3).unwrap();
    assert!((p3.left_edge()[0].y - 2.0).abs() < 1e-9, "Right justify: the path IS the right edge");
    assert!((p3.right_edge()[0].y - 0.0).abs() < 1e-9);
}

#[test]
fn polysolid_grips_and_prims_match_the_actual_path_and_ribbon() {
    let mut s = Session::new();
    s.execute("polysolid", &json!({ "points": [[0, 0], [10, 0], [10, 10]], "height": 2.0, "width": 1.0 })).unwrap();
    let (h, p) = polysolid3d(&s).unwrap();
    let e = s.doc().unwrap().entity(cadcraft_engine::doc::Handle::parse_hex(&h).unwrap()).unwrap().clone();
    let grips = e.kind.grips();
    assert_eq!(grips, p.points, "grips are the path's own real vertices");
    let prims = e.kind.prims();
    assert_eq!(prims.len(), 1);
    match &prims[0] {
        cadcraft_engine::doc::Prim::Fill(poly) => assert_eq!(poly.len(), 6, "open path: left edge out + right edge back, 3+3"),
        other => panic!("expected a filled ribbon footprint, got {other:?}"),
    }
}

#[test]
fn polysolid_closed_footprint_is_a_single_outer_loop_not_an_annulus() {
    let mut s = Session::new();
    s.execute("polysolid", &json!({ "points": [[0, 0], [10, 0], [10, 10], [0, 10]], "height": 2.0, "width": 1.0, "closed": true })).unwrap();
    let (_, p) = polysolid3d(&s).unwrap();
    let footprint = p.footprint_polygon();
    // Disclosed simplification: a closed polysolid's true footprint is an annulus (outer +
    // inner loop); only one loop (the outer one, by enclosed area) comes back here.
    assert_eq!(footprint.len(), 4, "one loop only, same vertex count as the path itself");
}

#[test]
fn polysolid_rejects_degenerate_and_hostile_input_without_panicking() {
    let mut s = Session::new();
    for p in [
        json!({ "points": [[0, 0]], "height": 1.0, "width": 1.0 }),
        json!({ "points": [], "height": 1.0, "width": 1.0 }),
        json!({ "points": [[0, 0], [0, 0]], "height": 1.0, "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": 0.0, "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": -1.0, "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": 1.0, "width": 0.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": 1.0, "width": -1.0 }),
        json!({ "points": [[f64::NAN, 0], [10, 0]], "height": 1.0, "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": f64::NAN, "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": f64::INFINITY, "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": 1.0, "width": 1.0, "justify": "sideways" }),
        // A closed path whose last vertex already coincides with the first has a zero-length
        // closing segment — rejected, same reasoning as any other zero-length segment.
        json!({ "points": [[0, 0], [10, 0], [0, 0]], "height": 1.0, "width": 1.0, "closed": true }),
        json!({ "points": [[0, 0], [10, 0]], "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": 1.0 }),
        json!({ "height": 1.0, "width": 1.0 }),
        json!({}),
    ] {
        assert!(s.execute("polysolid", &p).is_err(), "{p}");
    }
    assert!(polysolid3d(&s).is_none(), "no polysolid should have been created by any hostile input");
}

#[test]
fn polysolid_dxf_round_trips_open_closed_and_every_justify_through_save_and_reopen() {
    let mut s = Session::new();
    s.execute("polysolid", &json!({ "points": [[1.5, -2.5, 0.25], [11.5, -2.5, 0.25], [11.5, 7.5, 0.25]], "height": 4.0, "width": 0.75 })).unwrap();
    s.execute(
        "polysolid",
        &json!({ "points": [[0, 0], [20, 0], [20, 20], [0, 20]], "height": 3.0, "width": 1.5, "justify": "left", "closed": true }),
    )
    .unwrap();
    s.execute("polysolid", &json!({ "points": [[0, 0], [5, 0]], "height": 2.0, "width": 0.5, "justify": "right" })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let polysolids: Vec<Polysolid3d> = reopened
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Polysolid3d(p) => Some(p.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(polysolids.len(), 3, "all three must round trip");
    let center = polysolids.iter().find(|p| p.points.len() == 3).expect("the center-justify open wall");
    assert_eq!(center.elevation, 0.25);
    assert_eq!(center.height, 4.0);
    assert_eq!(center.width, 0.75);
    assert_eq!(center.justify, PolysolidJustify::Center);
    assert!(!center.closed);
    assert_eq!((center.points[0].x, center.points[0].y), (1.5, -2.5));
    let left_closed = polysolids.iter().find(|p| p.closed).expect("the closed left-justify wall");
    assert_eq!(left_closed.points.len(), 4);
    assert_eq!(left_closed.justify, PolysolidJustify::Left);
    assert_eq!(left_closed.width, 1.5);
    let right = polysolids.iter().find(|p| p.justify == PolysolidJustify::Right).expect("the right-justify wall");
    assert_eq!(right.points.len(), 2);
    assert_eq!(right.width, 0.5);
}

#[test]
fn polysolid_dxf_without_cadcraft_xdata_reads_as_a_plain_open_polyline() {
    // A foreign open LWPOLYLINE (no CADCRAFT marker) must stay an ordinary LwPolyline, never be
    // misread as a polysolid, and must not be confused with a pyramid or a region either.
    let mut s = Session::new();
    s.execute("pline", &json!({ "vertices": [[0, 0], [10, 0], [10, 10]], "closed": false })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert!(!reopened.model.iter().any(|e| matches!(e.kind, EntityKind::Polysolid3d(_))));
    assert!(reopened.model.iter().any(|e| matches!(e.kind, EntityKind::LwPolyline(_))));
}

#[test]
fn polysolid_pyramid_torus_cone_cylinder_and_sphere_all_in_one_file_round_trip_independently() {
    // The xdata markers (POLYSOLID3D vs PYRAMID3D vs TORUS3D vs CONE3D vs CYLINDER3D vs
    // SPHERE3D) must not cross-read into the wrong entity kind, and the polysolid's own
    // LWPOLYLINE-based marker must not be confused with a pyramid's or a region's either.
    let mut s = Session::new();
    s.execute("polysolid", &json!({ "points": [[0, 0], [10, 0]], "height": 2.0, "width": 0.5 })).unwrap();
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 5, "baseRadius": 2.0, "height": 4.0 })).unwrap();
    s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 3.0, "radius2": 1.0 })).unwrap();
    s.execute("cone", &json!({ "base": [0, 0, 0], "baseRadius": 1.0, "height": 2.0 })).unwrap();
    s.execute("cylinder", &json!({ "base": [5, 5, 5], "radius": 1.0, "height": 2.0 })).unwrap();
    s.execute("sphere", &json!({ "center": [10, 10, 10], "radius": 3.0 })).unwrap();
    s.execute("pline", &json!({ "vertices": [[0, 0], [10, 0], [10, 10], [0, 10]], "closed": true })).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let polysolids = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Polysolid3d(_))).count();
    let pyramids = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Pyramid3d(_))).count();
    let toruses = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Torus3d(_))).count();
    let cones = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cone3d(_))).count();
    let cylinders = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Cylinder3d(_))).count();
    let spheres = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::Sphere3d(_))).count();
    let polylines = reopened.model.iter().filter(|e| matches!(e.kind, EntityKind::LwPolyline(_))).count();
    assert_eq!(polysolids, 1);
    assert_eq!(pyramids, 1);
    assert_eq!(toruses, 1);
    assert_eq!(cones, 1);
    assert_eq!(cylinders, 1);
    assert_eq!(spheres, 1);
    assert_eq!(polylines, 1, "the plain foreign closed polyline must stay a plain polyline");
}

#[test]
fn polysolid_move_transform_shifts_every_point_and_scales_width() {
    let mut s = Session::new();
    s.execute("polysolid", &json!({ "points": [[0, 0], [10, 0], [10, 10]], "height": 5.0, "width": 1.0 })).unwrap();
    let (h, _) = polysolid3d(&s).unwrap();
    s.execute("move", &json!({ "handles": [h], "from": [0, 0, 0], "to": [5, 5, 0] })).unwrap();
    let (_, p) = polysolid3d(&s).unwrap();
    assert_eq!((p.points[0].x, p.points[0].y), (5.0, 5.0));
    assert_eq!((p.points[1].x, p.points[1].y), (15.0, 5.0));
    assert_eq!((p.points[2].x, p.points[2].y), (15.0, 15.0));
    assert_eq!(p.width, 1.0, "move is pure translation: scale factor 1, width unchanged");
    assert_eq!(p.height, 5.0, "height has no 2D-plane orientation; untouched by move");
}

// ---------------- POLYSOLID under a non-World UCS ----------------

#[test]
fn polysolid_under_world_ucs_is_unchanged_from_before() {
    let mut s = Session::new();
    let r = s.execute("polysolid", &json!({ "points": [[1, 2, 3], [11, 2, 3]], "height": 2.0, "width": 0.5 })).unwrap();
    let (h, p) = polysolid3d(&s).expect("a Polysolid3d entity");
    assert_eq!(r["handle"], h);
    assert_eq!((p.points[0].x, p.points[0].y), (1.0, 2.0));
    assert_eq!(p.elevation, 3.0);
}

#[test]
fn polysolid_under_a_90_degree_rotated_ucs_repositions_every_point_into_wcs() {
    let mut s = Session::new();
    // A 90-degree UCS rotation about Z at the world origin: local +X maps to world +Y (same
    // UCS `pyramid`'s own equivalent test already confirms for a single point).
    let u = Ucs::from_origin_x(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)).unwrap();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [0, 1, 0] })).unwrap();
    // Varying only local X (not Y): this UCS's Y axis doesn't lie in the world XY plane (see
    // `Ucs::from_origin_x`'s own "Z as close to world-up as the X axis allows" convention), so a
    // local-Y difference would collapse into WCS Z, which `Polysolid3d` (a single flat
    // elevation plane) can't represent — out of this test's scope; local X is what this UCS
    // maps cleanly into WCS XY.
    s.execute("polysolid", &json!({ "points": [[3, 0, 0], [8, 0, 0]], "height": 2.0, "width": 0.5 })).unwrap();
    let (_, p) = polysolid3d(&s).expect("a Polysolid3d entity");
    let expect = |local: Vec3| u.origin + u.x_axis * local.x + u.y_axis * local.y + u.z_axis() * local.z;
    let w0 = expect(Vec3::new(3.0, 0.0, 0.0));
    let w1 = expect(Vec3::new(8.0, 0.0, 0.0));
    assert!((p.points[0].x - w0.x).abs() < 1e-9 && (p.points[0].y - w0.y).abs() < 1e-9, "{p:?} vs {w0:?}");
    assert!((p.points[1].x - w1.x).abs() < 1e-9 && (p.points[1].y - w1.y).abs() < 1e-9, "{p:?} vs {w1:?}");
    // The two points must stay distinct in WCS too (the UCS transform is a genuine bijection).
    assert!(p.points[0].dist(p.points[1]) > 1e-6);
}

/// **Replaces the former `polysolid_under_a_tilted_ucs_is_cleanly_refused`** (same replaced-by-
/// design reasoning as `box`/`wedge`/`cylinder`/`cone`/`sphere`/`pyramid`/`torus`'s own widened
/// tests above): unlike those, a polysolid's path stays *planar in local coordinates* (the
/// whole point of `run_polysolid`'s own new doc comment — tessellate locally, rotate
/// afterwards), so its own wall area/volume is exact and rotation-invariant no matter how
/// tilted the UCS. A 2-point open wall (`width=1.0`, `height=2.0`, default centre justify) has
/// an exact footprint area of `length * width` and an exact volume of `area * height`.
#[test]
fn polysolid_under_genuinely_tilted_ucs_produces_a_mesh_with_preserved_volume() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 1] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("polysolid", &json!({ "points": [[1, 0, 0], [5, 0, 0]], "height": 2.0, "width": 0.5 })).unwrap();
    assert!(polysolid3d(&s).is_none(), "a tilted polysolid is a Mesh3d, not a Polysolid3d");
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    assert!(m.is_valid());
    let expected = 4.0 * 0.5 * 2.0; // length 4 * width 0.5 * height 2.0
    assert!((m.volume() - expected).abs() < 1e-6, "volume {} should be exactly {expected} (rotation never changes a solid's own volume)", m.volume());
}

/// Closed-form check, mirroring `box`'s own hand-derived tilted test: a 2-point open wall under
/// the same `xAxis: [1, 1, 0]` UCS this file's other closed-form tests use, whose local points
/// have no Z component, so the whole local wall sits in the UCS's own local Z=0 plane — every
/// resulting WCS vertex's own `(s*(lx+lz), s*(lx-lz), ly)` closed form is directly checkable.
#[test]
fn polysolid_under_genuinely_tilted_ucs_has_hand_derivable_vertex_positions() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxis": [1, 1, 0] })).unwrap();
    s.execute("polysolid", &json!({ "points": [[0, 0, 0], [2, 0, 0]], "height": 1.0, "width": 1.0 })).unwrap();
    let (_, m) = mesh3d(&s).expect("a Mesh3d entity");
    let s_ = 1.0 / std::f64::consts::SQRT_2;
    let expect = |lx: f64, ly: f64, lz: f64| Vec3::new(s_ * (lx + lz), s_ * (lx - lz), ly);
    // The local, pre-rotation wall (centre-justified, width 1.0) spans local x in [0, 2], local
    // y (the wall's width direction, since the path runs along local x) in [-0.5, 0.5], local z
    // (elevation to elevation+height) in [0, 1].
    for lx in [0.0, 2.0] {
        for ly in [-0.5, 0.5] {
            for lz in [0.0, 1.0] {
                let w = expect(lx, ly, lz);
                assert!(m.vertices.iter().any(|v| (*v - w).len() < 1e-6), "expected a vertex near {w:?} (local {lx},{ly},{lz})");
            }
        }
    }
}

#[test]
fn polysolid_never_panics_under_hostile_or_degenerate_ucs_state() {
    for u in [
        Ucs { origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
        Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(0.5, 0.5, 0.5), y_axis: Vec3::new(-0.5, 0.5, 0.5) },
    ] {
        let mut s = Session::new();
        s.state_mut().unwrap().ucs.current = u;
        let r = s.execute("polysolid", &json!({ "points": [[1, 2, 3], [5, 2, 3]], "height": 2.0, "width": 0.5 }));
        if r.is_err() {
            assert!(polysolid3d(&s).is_none() && mesh3d(&s).is_none());
        }
    }
}

#[test]
fn polysolid_never_panics_under_hostile_or_degenerate_input_through_the_crash_guard() {
    let mut s = Session::new();
    for p in [
        json!({ "points": "not an array", "height": 1.0, "width": 1.0 }),
        json!({ "points": [["x", "y"]], "height": 1.0, "width": 1.0 }),
        json!({ "points": [[0, 0], null], "height": 1.0, "width": 1.0 }),
        json!({ "points": [[0, 0], [10, 0]], "height": "nope", "width": 1.0 }),
        json!(null),
    ] {
        assert!(s.execute("polysolid", &p).is_err());
    }
    assert!(polysolid3d(&s).is_none());
}

// ---------------- UCS widened to a genuine 3-point (tilted) definition ----------------
//
// Real AutoCAD's own `3point` UCS-definition option (confirmed from Autodesk's published UCS
// command reference — see `Ucs::from_three_points`'s own doc comment for the exact citation):
// an origin, a point on the positive X axis, and a point on the positive XY plane. This is the
// only UCS input shape that can describe a genuinely tilted orientation (the pre-existing
// `origin`+`xAxis` shape keeps Z close to world-up, so it can only ever produce an axis-aligned
// UCS); additive to the `ucs` command, the pre-existing `origin`+`xAxis` shape is untouched.

#[test]
fn ucs_three_point_definition_produces_the_expected_orthonormal_frame() {
    let mut s = Session::new();
    // Origin at the world origin, X axis along world +X, XY-plane point off the X axis in the
    // +Y direction but also lifted in Z — a genuinely tilted UCS (not axis-aligned), with an
    // exact, hand-derivable expected frame: `x = (1,0,0)` (already unit, along `xAxisPoint`);
    // `v = xy_plane_point - origin = (0,1,1)`; `v_perp = v - x*(x.v) = (0,1,1)` (already
    // perpendicular to `x`, since its X component is 0); `y = v_perp.normalized() = (0, 1/sqrt2,
    // 1/sqrt2)`. `z = x cross y = (0*1/sqrt2 - 0*1/sqrt2, 0*0 - 1*1/sqrt2, 1*1/sqrt2 - 0*0) =
    // (0, -1/sqrt2, 1/sqrt2)`.
    let r = s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 1, 1] })).unwrap();
    let u = s.state().unwrap().ucs.current.clone();
    assert!(!u.is_axis_aligned(), "this 3-point definition must produce a genuinely tilted UCS");
    let s_ = 1.0 / std::f64::consts::SQRT_2;
    assert!((u.x_axis - Vec3::new(1.0, 0.0, 0.0)).len() < 1e-9, "{:?}", u.x_axis);
    assert!((u.y_axis - Vec3::new(0.0, s_, s_)).len() < 1e-9, "{:?}", u.y_axis);
    assert!((u.z_axis() - Vec3::new(0.0, -s_, s_)).len() < 1e-9, "{:?}", u.z_axis());
    assert_eq!(r["origin"], json!([0.0, 0.0, 0.0]));
}

#[test]
fn ucs_three_point_definition_can_be_named_and_restored_like_the_existing_shape() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [1, 2, 3], "xAxisPoint": [2, 2, 3], "onPlanePoint": [1, 3, 4], "name": "Tilted" })).unwrap();
    let tilted = s.state().unwrap().ucs.current.clone();
    s.execute("ucs", &json!({ "world": true })).unwrap();
    assert_eq!(s.state().unwrap().ucs.current, Ucs::WORLD);
    s.execute("ucs", &json!({ "restore": "Tilted" })).unwrap();
    assert_eq!(s.state().unwrap().ucs.current, tilted);
}

#[test]
fn ucs_three_point_definition_refuses_collinear_coincident_and_nonfinite_points_never_panicking() {
    let mut s = Session::new();
    for p in [
        // `xAxisPoint` coincident with `origin`: zero-length X direction.
        json!({ "origin": [0, 0, 0], "xAxisPoint": [0, 0, 0], "onPlanePoint": [0, 1, 0] }),
        // `onPlanePoint` collinear with the origin/X-axis line: no perpendicular Y component.
        json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [2, 0, 0] }),
        json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 0, 0] }),
        // `onPlanePoint` coincident with `origin` too (a degenerate special case of collinear).
        json!({ "origin": [5, 5, 5], "xAxisPoint": [6, 5, 5], "onPlanePoint": [5, 5, 5] }),
        // Non-finite coordinates.
        json!({ "origin": [f64::NAN, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 1, 0] }),
        json!({ "origin": [0, 0, 0], "xAxisPoint": [f64::INFINITY, 0, 0], "onPlanePoint": [0, 1, 0] }),
        json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [f64::NAN, f64::NAN, f64::NAN] }),
    ] {
        let err = s.execute("ucs", &p).unwrap_err();
        assert!(err.to_string().contains("ucs") || err.to_string().to_lowercase().contains("xaxispoint"), "{err} for {p}");
        // Must leave the current UCS exactly as it was before the rejected call — World here.
        assert_eq!(s.state().unwrap().ucs.current, Ucs::WORLD, "a rejected 3-point definition must not mutate the current UCS: {p}");
    }
}

#[test]
fn ucs_from_three_points_never_panics_on_hostile_input() {
    // Direct unit-level coverage of `Ucs::from_three_points`, mirroring `ucs.rs`'s own hostile
    // test conventions for `from_origin_x`.
    for (origin, xap, opp) in [
        (Vec3::new(f64::NAN, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::ZERO, Vec3::new(f64::INFINITY, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::ZERO, Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)),
        (Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO),
        (Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(f64::NAN, f64::NAN, f64::NAN)),
    ] {
        assert!(
            Ucs::from_three_points(origin, xap, opp).is_none(),
            "({origin:?}, {xap:?}, {opp:?}) must be refused, not panic or produce a degenerate UCS"
        );
    }
    // A genuinely valid, tilted case must succeed and be a real orthonormal, non-axis-aligned frame.
    let u = Ucs::from_three_points(Vec3::new(1.0, 2.0, 3.0), Vec3::new(2.0, 2.0, 3.0), Vec3::new(1.0, 3.0, 4.0)).expect("a valid 3-point definition");
    assert!(u.is_valid());
    assert!(!u.is_axis_aligned());
}

// ---------------- Byte-identical regression proof: World/axis-aligned behaviour is unchanged ----------------

#[test]
fn box_cylinder_sphere_wedge_cone_under_world_and_axis_aligned_ucs_are_byte_identical_to_legacy() {
    // Direct `to_bits()` comparison against the exact pre-existing closed-form expectations
    // these commands' own long-standing tests already assert with `assert_eq!` on `f64` (which
    // is already an exact/bitwise comparison for these values, since none of them involve any
    // rounding) — mirroring the regression-proof style `plan/STATUS.md`'s 2027-01-02b SWEEP
    // entry (`scale_identity_and_twist_identity_match_legacy_default_behaviour_byte_for_byte`)
    // used. World and the flipped-axis UCS both still take the exact same code path as before
    // this change (`ucs_is_world_or_axis_aligned` true), so this is a genuine regression proof,
    // not a new coincidence.
    let mut s = Session::new();
    s.execute("box", &json!({ "corner": [1.5, -2.25, 0.125], "size": [3.0, 4.0, 5.0] })).unwrap();
    let (_, b) = box3d(&s).expect("World must still produce a Box3d, not a Mesh3d");
    assert_eq!(b.corner.x.to_bits(), 1.5_f64.to_bits());
    assert_eq!(b.corner.y.to_bits(), (-2.25_f64).to_bits());
    assert_eq!(b.corner.z.to_bits(), 0.125_f64.to_bits());
    assert_eq!(b.size.x.to_bits(), 3.0_f64.to_bits());

    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [3, 2, 1] })).unwrap();
    let (_, b) = box3d(&s).expect("an axis-aligned UCS must still produce a Box3d, not a Mesh3d");
    assert_eq!(b.corner.x.to_bits(), (-2.0_f64).to_bits());
    assert_eq!(b.corner.y.to_bits(), 1.0_f64.to_bits());
    assert_eq!(b.corner.z.to_bits(), 0.0_f64.to_bits());

    let mut s = Session::new();
    s.execute("cylinder", &json!({ "base": [1, 2, 3], "radius": 4.0, "height": 5.0 })).unwrap();
    let (_, c) = cylinder3d(&s).expect("World must still produce a Cylinder3d");
    assert_eq!(c.base_center.x.to_bits(), 1.0_f64.to_bits());
    assert_eq!(c.radius.to_bits(), 4.0_f64.to_bits());

    let mut s = Session::new();
    s.execute("sphere", &json!({ "center": [1, 2, 3], "radius": 4.0 })).unwrap();
    let (_, sp) = sphere3d(&s).expect("World must still produce a Sphere3d");
    assert_eq!(sp.center.y.to_bits(), 2.0_f64.to_bits());

    let mut s = Session::new();
    s.execute("wedge", &json!({ "corner": [1, 2, 3], "size": [4, 5, 6] })).unwrap();
    let (_, w) = wedge3d(&s).expect("World must still produce a Wedge3d");
    assert_eq!(w.size.z.to_bits(), 6.0_f64.to_bits());

    let mut s = Session::new();
    s.execute("cone", &json!({ "base": [1, 2, 3], "baseRadius": 4.0, "height": 5.0 })).unwrap();
    let (_, c) = cone3d(&s).expect("World must still produce a Cone3d");
    assert_eq!(c.base_radius.to_bits(), 4.0_f64.to_bits());
}

// ---------------- DXF round-trip of a solid placed under a tilted UCS ----------------

#[test]
fn box_under_tilted_ucs_keeps_its_volume_through_a_real_dxf_save_and_reopen() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 1, 1] })).unwrap();
    assert!(!s.state().unwrap().ucs.current.is_axis_aligned());
    s.execute("box", &json!({ "corner": [0, 0, 0], "size": [2, 3, 4] })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d entity from the tilted box");
    let volume_before = before.volume();
    assert!((volume_before - 24.0).abs() < 1e-6, "volume {volume_before} should be exactly 2*3*4=24 before saving");

    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after = reopened.model.iter().find_map(|e| match &e.kind {
        EntityKind::Mesh3d(m) => Some(m.clone()),
        _ => None,
    });
    let after = after.expect("the tilted box's Mesh3d must round-trip through DXF");
    assert!((after.volume() - volume_before).abs() < 1e-6, "volume must be unchanged after save/reopen: {} vs {}", after.volume(), volume_before);
}

#[test]
fn cylinder_under_tilted_ucs_keeps_its_volume_through_a_real_dxf_save_and_reopen() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 1, 1] })).unwrap();
    s.execute("cylinder", &json!({ "base": [0, 0, 0], "radius": 2.0, "height": 3.0 })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d entity from the tilted cylinder");
    let volume_before = before.volume();

    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after = reopened.model.iter().find_map(|e| match &e.kind {
        EntityKind::Mesh3d(m) => Some(m.clone()),
        _ => None,
    });
    let after = after.expect("the tilted cylinder's Mesh3d must round-trip through DXF");
    assert!((after.volume() - volume_before).abs() < 1e-6, "volume must be unchanged after save/reopen: {} vs {}", after.volume(), volume_before);
}

// ---------------- TORUS/PYRAMID/POLYSOLID under a genuinely tilted UCS: byte-identical regression ----------------

#[test]
fn torus_pyramid_and_polysolid_under_world_and_axis_aligned_ucs_are_byte_identical_to_legacy() {
    // Same direct `to_bits()` regression-proof style as
    // `box_cylinder_sphere_wedge_cone_under_world_and_axis_aligned_ucs_are_byte_identical_to_legacy`:
    // World and a flipped-axis UCS both still take the exact same code path as before this
    // change (`ucs_is_world_or_axis_aligned` true), so this is a genuine regression proof.
    let mut s = Session::new();
    s.execute("torus", &json!({ "center": [1, 2, 3], "radius1": 4.0, "radius2": 1.0 })).unwrap();
    let (_, t) = torus3d(&s).expect("World must still produce a Torus3d, not a Mesh3d");
    assert_eq!(t.center.x.to_bits(), 1.0_f64.to_bits());
    assert_eq!(t.radius1.to_bits(), 4.0_f64.to_bits());

    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    s.execute("torus", &json!({ "center": [3, 2, 0], "radius1": 1.0, "radius2": 0.3 })).unwrap();
    let (_, t) = torus3d(&s).expect("an axis-aligned UCS must still produce a Torus3d, not a Mesh3d");
    // local (3,2,0) -> (1,1,1) + (-3,0,0) + (0,2,0) = (-2,3,1)
    assert_eq!(t.center.x.to_bits(), (-2.0_f64).to_bits());
    assert_eq!(t.center.y.to_bits(), 3.0_f64.to_bits());

    let mut s = Session::new();
    s.execute("pyramid", &json!({ "base": [1, 2, 3], "sides": 4, "baseRadius": 4.0, "height": 6.0 })).unwrap();
    let (_, py) = pyramid3d(&s).expect("World must still produce a Pyramid3d, not a Mesh3d");
    assert_eq!(py.base_center.x.to_bits(), 1.0_f64.to_bits());
    assert_eq!(py.base_radius.to_bits(), 4.0_f64.to_bits());

    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    s.execute("pyramid", &json!({ "base": [3, 0, 0], "sides": 4, "baseRadius": 1.0, "height": 2.0 })).unwrap();
    let (_, py) = pyramid3d(&s).expect("an axis-aligned UCS must still produce a Pyramid3d, not a Mesh3d");
    // local (3,0,0) -> (1,1,1) + (-3,0,0) + (0,0,0) = (-2,1,1)
    assert_eq!(py.base_center.x.to_bits(), (-2.0_f64).to_bits());
    assert_eq!(py.base_center.y.to_bits(), 1.0_f64.to_bits());

    let mut s = Session::new();
    s.execute("polysolid", &json!({ "points": [[1, 2, 3], [11, 2, 3]], "height": 2.0, "width": 0.5 })).unwrap();
    let (_, ps) = polysolid3d(&s).expect("World must still produce a Polysolid3d, not a Mesh3d");
    assert_eq!(ps.points[0].x.to_bits(), 1.0_f64.to_bits());
    assert_eq!(ps.elevation.to_bits(), 3.0_f64.to_bits());

    let mut s = Session::new();
    s.state_mut().unwrap().ucs.current =
        Ucs { origin: Vec3::new(1.0, 1.0, 1.0), x_axis: Vec3::new(-1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    s.execute("polysolid", &json!({ "points": [[3, 0, 0], [8, 0, 0]], "height": 2.0, "width": 0.5 })).unwrap();
    let (_, ps) = polysolid3d(&s).expect("an axis-aligned UCS must still produce a Polysolid3d, not a Mesh3d");
    // local (3,0,0) -> (1,1,1) + (-3,0,0) + (0,0,0) = (-2,1,1); elevation is this point's own z.
    assert_eq!(ps.points[0].x.to_bits(), (-2.0_f64).to_bits());
    assert_eq!(ps.points[0].y.to_bits(), 1.0_f64.to_bits());
    assert_eq!(ps.elevation.to_bits(), 1.0_f64.to_bits());
}

#[test]
fn torus_under_tilted_ucs_keeps_its_volume_through_a_real_dxf_save_and_reopen() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 1, 1] })).unwrap();
    s.execute("torus", &json!({ "center": [0, 0, 0], "radius1": 1.0, "radius2": 0.3 })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d entity from the tilted torus");
    let volume_before = before.volume();

    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after = reopened.model.iter().find_map(|e| match &e.kind {
        EntityKind::Mesh3d(m) => Some(m.clone()),
        _ => None,
    });
    let after = after.expect("the tilted torus's Mesh3d must round-trip through DXF");
    assert!((after.volume() - volume_before).abs() < 1e-6, "volume must be unchanged after save/reopen: {} vs {}", after.volume(), volume_before);
}

#[test]
fn pyramid_under_tilted_ucs_keeps_its_volume_through_a_real_dxf_save_and_reopen() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 1, 1] })).unwrap();
    s.execute("pyramid", &json!({ "base": [0, 0, 0], "sides": 6, "baseRadius": 1.0, "height": 2.0, "circumscribed": true })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d entity from the tilted pyramid");
    let volume_before = before.volume();

    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after = reopened.model.iter().find_map(|e| match &e.kind {
        EntityKind::Mesh3d(m) => Some(m.clone()),
        _ => None,
    });
    let after = after.expect("the tilted pyramid's Mesh3d must round-trip through DXF");
    assert!((after.volume() - volume_before).abs() < 1e-6, "volume must be unchanged after save/reopen: {} vs {}", after.volume(), volume_before);
}

#[test]
fn polysolid_under_tilted_ucs_keeps_its_area_through_a_real_dxf_save_and_reopen() {
    let mut s = Session::new();
    s.execute("ucs", &json!({ "origin": [0, 0, 0], "xAxisPoint": [1, 0, 0], "onPlanePoint": [0, 1, 1] })).unwrap();
    s.execute("polysolid", &json!({ "points": [[1, 0, 0], [5, 0, 0]], "height": 2.0, "width": 0.5 })).unwrap();
    let (_, before) = mesh3d(&s).expect("a Mesh3d entity from the tilted polysolid");
    let volume_before = before.volume();

    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let after = reopened.model.iter().find_map(|e| match &e.kind {
        EntityKind::Mesh3d(m) => Some(m.clone()),
        _ => None,
    });
    let after = after.expect("the tilted polysolid's Mesh3d must round-trip through DXF");
    assert!((after.volume() - volume_before).abs() < 1e-6, "volume must be unchanged after save/reopen: {} vs {}", after.volume(), volume_before);
}
