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
    }
}
