//! Phase 3's first vertical 3D slice: UCS, the BOX solid primitive and UNION. Creation, JSON
//! round trips, DXF save/reopen round trips, boolean-result geometry correctness and hostile/
//! degenerate input never panicking.

use cadcraft_engine::Session;
use cadcraft_engine::doc::{Box3d, BoxUnion, EntityKind};
use cadcraft_engine::ucs::Ucs;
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

// ---------------- UNION ----------------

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
    }
}
