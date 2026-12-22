//! Associative hatches follow their boundary objects (#451): MOVE, STRETCH and SCALE of a
//! boundary fill the hatch again; erasing an island lets the hatch fill it; erasing or opening
//! the outer boundary, or moving the hatch on its own, ends the link.

use cadcraft_engine::Session;
use cadcraft_engine::doc::{EntityKind, Handle, Hatch, HatchLoop};
use cadcraft_engine::geom::{Bounds2, PolyVertex, Polyline, Vec2, shoelace};
use serde_json::{Value, json};

fn hatch(s: &Session, h: &str) -> Hatch {
    let h = Handle::parse_hex(h).unwrap();
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Hatch(x) => x.clone(),
        k => panic!("not a hatch: {k:?}"),
    }
}

fn outline(l: &HatchLoop) -> Vec<Vec2> {
    Polyline { vertices: l.vertices.clone(), closed: true }.tessellate(1e-4)
}

/// Filled area: outer loops minus islands.
fn area(h: &Hatch) -> f64 {
    h.loops.iter().map(|l| shoelace(&outline(l)).abs() * if l.outer { 1.0 } else { -1.0 }).sum()
}

fn bounds(h: &Hatch) -> Bounds2 {
    Bounds2::from_points(h.loops.iter().flat_map(outline))
}

fn handle(v: &Value) -> String {
    v["handle"].as_str().unwrap().to_string()
}

fn line(s: &mut Session, a: [f64; 2], b: [f64; 2]) -> String {
    s.execute("line", &json!({ "points": [a, b] })).unwrap()["handles"][0].as_str().unwrap().to_string()
}

/// A 10 x 10 square of four separate lines, hatched by picking inside.
fn square_of_lines(s: &mut Session) -> (Vec<String>, String) {
    let ls = vec![
        line(s, [0.0, 0.0], [10.0, 0.0]),
        line(s, [10.0, 0.0], [10.0, 10.0]),
        line(s, [10.0, 10.0], [0.0, 10.0]),
        line(s, [0.0, 10.0], [0.0, 0.0]),
    ];
    let h = handle(&s.execute("hatch", &json!({ "points": [[5, 5]] })).unwrap());
    (ls, h)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * (1.0 + b.abs())
}

#[test]
fn pick_point_hatch_follows_stretched_lines() {
    let mut s = Session::new();
    let (ls, h) = square_of_lines(&mut s);
    let hh = hatch(&s, &h);
    assert!(hh.associative);
    let mut src: Vec<String> = hh.loops[0].sources.iter().map(|h| h.hex()).collect();
    src.sort();
    let mut want = ls.clone();
    want.sort();
    assert_eq!(src, want, "the outer loop remembers its four lines");
    // Stretch the right edge 5 units to the right: the hatch fills 15 x 10.
    s.execute("stretch", &json!({ "window": [[8, -1], [12, 11]], "delta": [5, 0] })).unwrap();
    let hh = hatch(&s, &h);
    assert!(hh.associative);
    assert!(close(area(&hh), 150.0), "area {}", area(&hh));
    // Undo puts the hatch back with its boundary.
    s.execute("u", &json!({})).unwrap();
    assert!(close(area(&hatch(&s, &h)), 100.0));
}

#[test]
fn hatch_of_selected_polyline_follows_move_and_scale() {
    let mut s = Session::new();
    let r = handle(&s.execute("rectang", &json!({ "p1": [0, 0], "p2": [4, 2] })).unwrap());
    let h = handle(&s.execute("hatch", &json!({ "handles": [r.clone()] })).unwrap());
    s.execute("move", &json!({ "handles": [r.clone()], "delta": [100, 50] })).unwrap();
    let b = bounds(&hatch(&s, &h));
    assert!(b.min.dist(Vec2::new(100.0, 50.0)) < 1e-9 && b.max.dist(Vec2::new(104.0, 52.0)) < 1e-9, "{b:?}");
    s.execute("scale", &json!({ "handles": [r], "base": [100, 50], "factor": 2 })).unwrap();
    let hh = hatch(&s, &h);
    assert!(close(area(&hh), 32.0), "area {}", area(&hh));
    assert!(hh.associative);
}

#[test]
fn moving_hatch_with_its_boundary_keeps_the_link() {
    let mut s = Session::new();
    let (mut ls, h) = square_of_lines(&mut s);
    ls.push(h.clone());
    s.execute("move", &json!({ "handles": ls, "delta": [20, 0] })).unwrap();
    let hh = hatch(&s, &h);
    assert!(hh.associative);
    assert!(close(area(&hh), 100.0));
    assert!(bounds(&hh).min.dist(Vec2::new(20.0, 0.0)) < 1e-6);
}

#[test]
fn erased_island_is_filled_erased_boundary_ends_the_link() {
    let mut s = Session::new();
    let r = handle(&s.execute("rectang", &json!({ "p1": [0, 0], "p2": [20, 20] })).unwrap());
    let c = handle(&s.execute("circle", &json!({ "center": [10, 10], "radius": 2 })).unwrap());
    let h = handle(&s.execute("hatch", &json!({ "points": [[1, 1]] })).unwrap());
    assert_eq!(hatch(&s, &h).loops.len(), 2, "outer + circle island");
    s.execute("erase", &json!({ "handles": [c] })).unwrap();
    let hh = hatch(&s, &h);
    assert_eq!(hh.loops.len(), 1, "the island's area is hatched");
    assert!(hh.associative);
    assert!(close(area(&hh), 400.0));
    // Erasing the outer boundary keeps the hatch where it is, no longer associative.
    s.execute("erase", &json!({ "handles": [r] })).unwrap();
    let hh = hatch(&s, &h);
    assert!(!hh.associative);
    assert!(hh.loops.iter().all(|l| l.sources.is_empty()));
    assert!(close(area(&hh), 400.0));
    assert!(s.log.iter().any(|m| m.contains("no longer associative")), "{:?}", s.log);
}

#[test]
fn opening_the_boundary_ends_the_link() {
    let mut s = Session::new();
    let (ls, h) = square_of_lines(&mut s);
    // Pull the top edge away: the lines no longer enclose an area.
    s.execute("move", &json!({ "handles": [ls[2].clone()], "delta": [0, 5] })).unwrap();
    let hh = hatch(&s, &h);
    assert!(!hh.associative);
    assert!(close(area(&hh), 100.0), "the hatch keeps its shape");
}

#[test]
fn moving_or_copying_the_hatch_alone_ends_the_link() {
    let mut s = Session::new();
    let (_, h) = square_of_lines(&mut s);
    let n = s.doc().unwrap().model.len();
    s.execute("copy", &json!({ "handles": [h.clone()], "delta": [30, 0] })).unwrap();
    let copy = s.doc().unwrap().model.iter().skip(n).find(|e| matches!(e.kind, EntityKind::Hatch(_))).map(|e| e.handle.hex()).unwrap();
    assert!(!hatch(&s, &copy).associative, "a copy away from the boundary isn't associative");
    assert!(hatch(&s, &h).associative, "the original still is");
    s.execute("move", &json!({ "handles": [h.clone()], "delta": [0, 30] })).unwrap();
    assert!(!hatch(&s, &h).associative);
}

/// COPY of an associative hatch together with its own boundary (docs/gaps.md F13): the new
/// hatch copy links to the *new* boundary copy, not the original, so each pair stays
/// independently associative — moving the new boundary refills the new hatch only, and moving
/// the original boundary still refills the original hatch only.
#[test]
fn copying_a_hatch_with_its_boundary_links_the_copy_to_the_new_boundary() {
    let mut s = Session::new();
    let (mut ls, h) = square_of_lines(&mut s);
    ls.push(h.clone());
    let n = s.doc().unwrap().model.len();
    s.execute("copy", &json!({ "handles": ls, "delta": [30, 0] })).unwrap();
    let new_entities: Vec<_> = s.doc().unwrap().model.iter().skip(n).map(|e| e.handle).collect();
    let new_h = new_entities.iter().find(|h| matches!(s.doc().unwrap().entity(**h).unwrap().kind, EntityKind::Hatch(_))).unwrap().hex();
    let new_boundary: Vec<Handle> =
        new_entities.into_iter().filter(|h| !matches!(s.doc().unwrap().entity(*h).unwrap().kind, EntityKind::Hatch(_))).collect();

    // The copy is still associative, and points at the *new* boundary lines, not the originals.
    let copied = hatch(&s, &new_h);
    assert!(copied.associative, "the copy is still associative, linked to its own copied boundary");
    let mut src: Vec<Handle> = copied.loops[0].sources.clone();
    src.sort();
    let mut want = new_boundary.clone();
    want.sort();
    assert_eq!(src, want, "the copy's loop must point at the copied boundary lines, not the originals");

    // Moving only the new boundary refills only the new hatch; the original is untouched.
    let moves: Vec<Value> = new_boundary.iter().map(|h| Value::String(h.hex())).collect();
    s.execute("move", &json!({ "handles": moves, "delta": [0, 20] })).unwrap();
    let new_hh = hatch(&s, &new_h);
    assert!(new_hh.associative, "the new hatch keeps following its own copied boundary");
    assert!(bounds(&new_hh).min.dist(Vec2::new(30.0, 20.0)) < 1e-6, "{:?}", bounds(&new_hh));
    let original = hatch(&s, &h);
    assert!(original.associative, "the original hatch is unaffected by the copy's boundary moving");
    assert!(bounds(&original).min.dist(Vec2::ZERO) < 1e-6, "{:?}", bounds(&original));

    // Moving only the original boundary (all four lines, so the loop stays closed) still
    // refills only the original hatch; the new copy must stay put.
    let orig_boundary: Vec<String> = ls[..ls.len() - 1].to_vec();
    let moves: Vec<Value> = orig_boundary.iter().map(|h| Value::String(h.clone())).collect();
    s.execute("move", &json!({ "handles": moves, "delta": [0, -5] })).unwrap();
    let original = hatch(&s, &h);
    assert!(original.associative);
    assert!(bounds(&original).min.dist(Vec2::new(0.0, -5.0)) < 1e-6, "{:?}", bounds(&original));
    let new_hh = hatch(&s, &new_h);
    assert!(bounds(&new_hh).min.dist(Vec2::new(30.0, 20.0)) < 1e-6, "the new hatch must stay where it is, {:?}", bounds(&new_hh));
}

/// A hostile associative hatch whose loop sources no longer resolve to any entity (corrupted
/// data, or a handle from a different drawing) must not panic when it is copied together with
/// other objects (#never-crash).
#[test]
fn copying_a_hatch_with_dangling_sources_never_panics() {
    let mut s = Session::new();
    let r = handle(&s.execute("rectang", &json!({ "p1": [0, 0], "p2": [4, 2] })).unwrap());
    let sq = vec![PolyVertex::new(Vec2::ZERO), PolyVertex::new(Vec2::new(4.0, 0.0)), PolyVertex::new(Vec2::new(4.0, 2.0))];
    let k = EntityKind::Hatch(Hatch {
        pattern: "ANSI31".into(),
        solid: false,
        loops: vec![HatchLoop { vertices: sq, outer: true, sources: vec![Handle(u64::MAX), Handle(0)] }],
        scale: 1.0,
        angle: 0.0,
        associative: true,
        style: 0,
        elevation: 0.0,
        gradient: None,
        origin: Vec2::ZERO,
        background: None,
        pattern_lines: Vec::new(),
        mpolygon: false,
    });
    let hh = s.add_entity(k).unwrap().hex();
    s.execute("copy", &json!({ "handles": [r, hh], "delta": [1, 1] })).ok();
}

#[test]
fn non_associative_hatch_keeps_no_sources() {
    let mut s = Session::new();
    let r = handle(&s.execute("rectang", &json!({ "p1": [0, 0], "p2": [4, 2] })).unwrap());
    let h = handle(&s.execute("hatch", &json!({ "handles": [r.clone()], "associative": false })).unwrap());
    assert!(hatch(&s, &h).loops.iter().all(|l| l.sources.is_empty()));
    s.execute("move", &json!({ "handles": [r], "delta": [10, 0] })).unwrap();
    assert!(bounds(&hatch(&s, &h)).min.dist(Vec2::ZERO) < 1e-9, "stays put");
}

#[test]
fn hostile_sources_never_panic() {
    let mut s = Session::new();
    let r = handle(&s.execute("rectang", &json!({ "p1": [0, 0], "p2": [4, 2] })).unwrap());
    let rh = Handle::parse_hex(&r).unwrap();
    let sq = vec![PolyVertex::new(Vec2::ZERO), PolyVertex::new(Vec2::new(4.0, 0.0)), PolyVertex::new(Vec2::new(4.0, 2.0))];
    let nan = vec![PolyVertex::new(Vec2::new(f64::NAN, 0.0)); 3];
    let mut sources = vec![Handle(u64::MAX), Handle(0), rh];
    sources.extend((1..10_000).map(Handle));
    let k = EntityKind::Hatch(Hatch {
        pattern: "ANSI31".into(),
        solid: false,
        loops: vec![HatchLoop { vertices: sq, outer: true, sources: sources.clone() }, HatchLoop { vertices: nan, outer: false, sources }],
        scale: 1.0,
        angle: 0.0,
        associative: true,
        style: 0,
        elevation: 0.0,
        gradient: None,
        origin: Vec2::ZERO,
        background: None,
        pattern_lines: Vec::new(),
        mpolygon: false,
    });
    s.add_entity(k).unwrap();
    s.execute("move", &json!({ "handles": [r], "delta": [1, 1] })).unwrap();
    s.execute("erase", &json!({ "handles": "all" })).ok();
}

// ---------------- ARRAY/ARRAYPOLAR/ARRAYPATH (docs/gaps.md F13 fast-follow) ----------------

/// The new entities an array command added, in creation order, split into one chunk per item
/// (`per_item` entities each — the same count and order COPY would produce for the same `hs`).
fn array_items(s: &Session, n_before: usize, per_item: usize) -> Vec<Vec<Handle>> {
    let news: Vec<Handle> = s.doc().unwrap().model.iter().skip(n_before).map(|e| e.handle).collect();
    news.chunks(per_item).map(<[Handle]>::to_vec).collect()
}

fn hatch_and_boundary(s: &Session, item: &[Handle]) -> (Handle, Vec<Handle>) {
    let hh = *item.iter().find(|h| matches!(s.doc().unwrap().entity(**h).unwrap().kind, EntityKind::Hatch(_))).unwrap();
    let boundary: Vec<Handle> = item.iter().copied().filter(|h| *h != hh).collect();
    (hh, boundary)
}

/// Non-associative ARRAYRECT of a hatch together with its boundary (docs/gaps.md F13's
/// ARRAY/ARRAYPOLAR/ARRAYPATH fast-follow): each copied item's hatch links to *that item's own*
/// copied boundary, not the original and not another item's — moving one item's boundary
/// refills only that item's hatch.
#[test]
fn arrayrect_non_associative_relinks_each_items_hatch_to_its_own_boundary() {
    let mut s = Session::new();
    let (mut ls, h) = square_of_lines(&mut s);
    ls.push(h.clone());
    let hs: Vec<Handle> = ls.iter().map(|x| Handle::parse_hex(x).unwrap()).collect();
    let n = s.doc().unwrap().model.len();
    s.execute("arrayrect", &json!({ "handles": hs, "rows": 1, "cols": 3, "colSpacing": 30, "associative": false })).unwrap();

    let items = array_items(&s, n, 5);
    assert_eq!(items.len(), 2, "cols=3 minus the source objects makes 2 copied items");
    let mut hatches = Vec::new();
    for item in &items {
        let (hh, boundary) = hatch_and_boundary(&s, item);
        let hhv = hatch(&s, &hh.hex());
        assert!(hhv.associative, "the copy is still associative, linked to its own copied boundary");
        let mut src = hhv.loops[0].sources.clone();
        src.sort();
        let mut want = boundary.clone();
        want.sort();
        assert_eq!(src, want, "each item's hatch must point at that item's own boundary lines");
        hatches.push(hh);
    }

    // Moving only the first item's boundary refills only that item's hatch.
    let (_, b0) = hatch_and_boundary(&s, &items[0]);
    let before1 = bounds(&hatch(&s, &hatches[1].hex()));
    let moves: Vec<Value> = b0.iter().map(|h| Value::String(h.hex())).collect();
    s.execute("move", &json!({ "handles": moves, "delta": [0, 25] })).unwrap();
    let h0 = hatch(&s, &hatches[0].hex());
    assert!(h0.associative, "item 0's hatch keeps following its own boundary");
    assert!(close(area(&h0), 100.0), "item 0's hatch refilled to the moved boundary's shape");
    let h1 = hatch(&s, &hatches[1].hex());
    assert_eq!(bounds(&h1).min, before1.min, "item 1's hatch must not move when item 0's boundary moves");
    let original = hatch(&s, &h);
    assert!(original.associative, "the original hatch is unaffected");
}

/// Same F13 coverage for ARRAYPOLAR's non-associative copies.
#[test]
fn arraypolar_non_associative_relinks_each_items_hatch_to_its_own_boundary() {
    let mut s = Session::new();
    let (mut ls, h) = square_of_lines(&mut s);
    ls.push(h.clone());
    let hs: Vec<Handle> = ls.iter().map(|x| Handle::parse_hex(x).unwrap()).collect();
    let n = s.doc().unwrap().model.len();
    s.execute("arraypolar", &json!({ "handles": hs, "center": [50, 5], "count": 3, "angle": 270.0, "rotate": false, "associative": false })).unwrap();

    let items = array_items(&s, n, 5);
    assert_eq!(items.len(), 2, "count=3 minus the source objects makes 2 copied items");
    let mut hatches = Vec::new();
    for item in &items {
        let (hh, boundary) = hatch_and_boundary(&s, item);
        let hhv = hatch(&s, &hh.hex());
        assert!(hhv.associative);
        let mut src = hhv.loops[0].sources.clone();
        src.sort();
        let mut want = boundary.clone();
        want.sort();
        assert_eq!(src, want, "each item's hatch must point at that item's own boundary lines, not another item's");
        hatches.push(hh);
    }

    // Moving the second item's boundary refills only the second item's hatch.
    let (_, b1) = hatch_and_boundary(&s, &items[1]);
    let before0 = bounds(&hatch(&s, &hatches[0].hex()));
    let moves: Vec<Value> = b1.iter().map(|h| Value::String(h.hex())).collect();
    s.execute("move", &json!({ "handles": moves, "delta": [5, 5] })).unwrap();
    let h1 = hatch(&s, &hatches[1].hex());
    assert!(h1.associative);
    assert!(close(area(&h1), 100.0), "item 1's hatch refilled to its moved boundary");
    let h0 = hatch(&s, &hatches[0].hex());
    assert_eq!(bounds(&h0).min, before0.min, "item 0's hatch must stay put");
}

/// Same F13 coverage for ARRAYPATH's non-associative copies (it reuses the same `create`/
/// `copy_all` core as ARRAYRECT and ARRAYPOLAR, so the same relinking applies).
#[test]
fn arraypath_non_associative_relinks_each_items_hatch_to_its_own_boundary() {
    let mut s = Session::new();
    let (mut ls, h) = square_of_lines(&mut s);
    ls.push(h.clone());
    let hs: Vec<Handle> = ls.iter().map(|x| Handle::parse_hex(x).unwrap()).collect();
    let path = line(&mut s, [0.0, -30.0], [80.0, -30.0]);
    let mut handles = hs.clone();
    handles.push(Handle::parse_hex(&path).unwrap());
    let n = s.doc().unwrap().model.len();
    s.execute("arraypath", &json!({ "handles": handles, "path": path, "count": 3, "align": false, "associative": false })).unwrap();

    let items = array_items(&s, n, 5);
    assert_eq!(items.len(), 2, "count=3 minus the source objects makes 2 copied items");
    let mut hatches = Vec::new();
    for item in &items {
        let (hh, boundary) = hatch_and_boundary(&s, item);
        let hhv = hatch(&s, &hh.hex());
        assert!(hhv.associative);
        let mut src = hhv.loops[0].sources.clone();
        src.sort();
        let mut want = boundary.clone();
        want.sort();
        assert_eq!(src, want, "each path item's hatch must point at that item's own boundary lines");
        hatches.push(hh);
    }

    let (_, b0) = hatch_and_boundary(&s, &items[0]);
    let before1 = bounds(&hatch(&s, &hatches[1].hex()));
    let moves: Vec<Value> = b0.iter().map(|h| Value::String(h.hex())).collect();
    s.execute("move", &json!({ "handles": moves, "delta": [0, 15] })).unwrap();
    let h0 = hatch(&s, &hatches[0].hex());
    assert!(h0.associative);
    assert!(close(area(&h0), 100.0));
    let h1 = hatch(&s, &hatches[1].hex());
    assert_eq!(bounds(&h1).min, before1.min, "item 1's hatch must stay put");
}

/// Associative ARRAYRECT of a hatch together with its boundary (docs/gaps.md F13): the array's
/// source block holds its own copy of the hatch, linked to the source block's own copy of the
/// boundary — not the stale handles the objects had before the array was made — and this
/// survives a DXF round trip.
#[test]
fn associative_arrayrect_relinks_hatch_to_its_own_source_block_boundary() {
    let mut s = Session::new();
    let (mut ls, h) = square_of_lines(&mut s);
    ls.push(h.clone());
    let hs: Vec<Handle> = ls.iter().map(|x| Handle::parse_hex(x).unwrap()).collect();
    let orig: Vec<Handle> = hs.clone();
    let r = s.execute("arrayrect", &json!({ "handles": hs, "rows": 1, "cols": 2, "colSpacing": 30, "associative": true })).unwrap();
    let arr_h = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();

    let check = |d: &cadcraft_engine::doc::Drawing, arr_h: Handle| {
        let e = d.entity(arr_h).unwrap();
        let p = d.array_params(e).unwrap();
        let blk = d.block(&p.source).unwrap();
        let hatch_e = blk.entities.iter().find(|e| matches!(e.kind, EntityKind::Hatch(_))).unwrap();
        let EntityKind::Hatch(hh) = &hatch_e.kind else { panic!("not a hatch") };
        assert!(hh.associative, "the block's own hatch copy is still associative");
        let boundary: Vec<Handle> = blk.entities.iter().map(|e| e.handle).filter(|bh| *bh != hatch_e.handle).collect();
        let mut src = hh.loops[0].sources.clone();
        src.sort();
        let mut want = boundary.clone();
        want.sort();
        assert_eq!(src, want, "the block's hatch must point at the block's own boundary copies");
        for s in &src {
            assert!(!orig.contains(s), "must not keep pointing at the pre-array handles");
        }
    };
    check(s.doc().unwrap(), arr_h);

    // DXF round trip.
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let d2 = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    check(&d2, arr_h);
}

/// A hatch array'd on its own (no boundary in the selection) keeps today's existing behaviour:
/// the relinking fix only rewrites sources that were themselves duplicated in the same array,
/// so a lone hatch's sources (not part of the array at all) are left exactly as before.
#[test]
fn hatch_arrayed_alone_keeps_previous_behavior_unchanged() {
    let mut s = Session::new();
    let (_, h) = square_of_lines(&mut s);
    let hv = Handle::parse_hex(&h).unwrap();
    let before_sources = hatch(&s, &h).loops[0].sources.clone();

    // Non-associative: the copies made alone must detach (same as COPY of a hatch alone).
    let n = s.doc().unwrap().model.len();
    s.execute("arrayrect", &json!({ "handles": [hv], "rows": 1, "cols": 2, "colSpacing": 30, "associative": false })).unwrap();
    let copy = s.doc().unwrap().model.iter().skip(n).find(|e| matches!(e.kind, EntityKind::Hatch(_))).map(|e| e.handle.hex()).unwrap();
    assert!(!hatch(&s, &copy).associative, "a copy made without its boundary isn't associative, same as COPY");
    assert!(hatch(&s, &h).associative, "the original is unaffected");
    assert_eq!(hatch(&s, &h).loops[0].sources, before_sources);
}

/// A hostile associative hatch whose loop sources don't resolve to any entity must not panic
/// when array'd together with other objects, in either associative mode (#never-crash).
#[test]
fn arraying_a_hatch_with_dangling_sources_never_panics() {
    for assoc in [false, true] {
        let mut s = Session::new();
        let r = handle(&s.execute("rectang", &json!({ "p1": [0, 0], "p2": [4, 2] })).unwrap());
        let rh = Handle::parse_hex(&r).unwrap();
        let sq = vec![PolyVertex::new(Vec2::ZERO), PolyVertex::new(Vec2::new(4.0, 0.0)), PolyVertex::new(Vec2::new(4.0, 2.0))];
        let k = EntityKind::Hatch(Hatch {
            pattern: "ANSI31".into(),
            solid: false,
            loops: vec![HatchLoop { vertices: sq, outer: true, sources: vec![Handle(u64::MAX), Handle(0), rh] }],
            scale: 1.0,
            angle: 0.0,
            associative: true,
            style: 0,
            elevation: 0.0,
            gradient: None,
            origin: Vec2::ZERO,
            background: None,
            pattern_lines: Vec::new(),
            mpolygon: false,
        });
        let hh = s.add_entity(k).unwrap().hex();
        s.execute("arrayrect", &json!({ "handles": [r, hh], "rows": 2, "cols": 2, "colSpacing": 10, "rowSpacing": 10, "associative": assoc })).ok();
        s.execute("arraypolar", &json!({ "handles": [r, hh], "center": [20, 20], "count": 3, "associative": assoc })).ok();
    }
}

/// Degenerate array sizes (a count of zero gets clamped to the minimum of one, matching
/// ARRAYRECT/ARRAYPOLAR's own existing validation) must not panic while arraying an associative
/// hatch with its boundary (#never-crash).
#[test]
fn degenerate_array_sizes_never_panic_with_an_associative_hatch() {
    for assoc in [false, true] {
        let mut s = Session::new();
        let (ls, h) = square_of_lines(&mut s);
        let mut hs = ls;
        hs.push(h);
        s.execute("arrayrect", &json!({ "handles": hs, "rows": 0, "cols": 0, "colSpacing": 10, "rowSpacing": 10, "associative": assoc })).ok();
    }
}

#[test]
fn interactive_stretch_at_the_command_line_refills() {
    let mut s = Session::new();
    s.execute("rectang", &json!({ "p1": [0, 0], "p2": [10, 10] })).unwrap();
    let h = handle(&s.execute("hatch", &json!({ "points": [[5, 5]] })).unwrap());
    // Crossing-select the right edge and stretch it 5 to the right: the hatch fills 15 x 10.
    s.script("STRETCH\nC\n12,-1\n8,11\n\n0,0\n5,0\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    let hh = hatch(&s, &h);
    assert!(hh.associative);
    assert!(close(area(&hh), 150.0), "area {}", area(&hh));
}
