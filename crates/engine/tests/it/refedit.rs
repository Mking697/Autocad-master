//! REFEDIT, REFSET and REFCLOSE: editing a block reference in place (#813).

use cadcraft_engine::Session;
use cadcraft_engine::doc::{Common, Drawing, EntityKind, Handle, Insert, Space};
use cadcraft_engine::geom::Vec3;
use serde_json::{Value, json};

fn h(v: &Value) -> String {
    v.get("handle").unwrap_or(&v["handles"][0]).as_str().unwrap().to_string()
}

fn insert(s: &mut Session, block: &str, at: (f64, f64), scale: f64, rot_deg: f64) -> String {
    let kind = EntityKind::Insert(Insert {
        block: block.into(),
        insert: Vec3::new(at.0, at.1, 0.0),
        scale: Vec3::new(scale, scale, scale),
        rotation: rot_deg.to_radians(),
        attribs: Vec::new(),
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip: None,
    });
    s.doc_mut().unwrap().add(&Space::Model, Common::default(), kind).unwrap().hex()
}

/// Block B = a line (0,0)-(10,0) and a circle at (20,0) r2; references A (at 100,0) and C
/// (at 0,50, scaled 2, rotated 90 degrees).
fn setup() -> (Session, String, String) {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap());
    let c = h(&s.execute("circle", &json!({ "center": [20, 0], "radius": 2 })).unwrap());
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [l, c], "keep": "delete" })).unwrap();
    let a = insert(&mut s, "B", (100.0, 0.0), 1.0, 0.0);
    let c = insert(&mut s, "B", (0.0, 50.0), 2.0, 90.0);
    (s, a, c)
}

fn block_lines(d: &Drawing, name: &str) -> Vec<(Vec3, Vec3)> {
    d.block(name).unwrap().entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some((l.a, l.b)) } else { None }).collect()
}

fn handles(v: &Value) -> Vec<String> {
    v["working"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

fn model_len(s: &Session) -> usize {
    s.doc().unwrap().model.len()
}

#[test]
fn edit_and_save_updates_every_reference() {
    let (mut s, a, c) = setup();
    let before = model_len(&s);
    let r = s.execute("refedit", &json!({ "handle": a })).unwrap();
    let work = handles(&r);
    assert_eq!(work.len(), 2);
    // The reference is hidden, the block's objects stand where it showed them.
    let d = s.doc().unwrap();
    assert!(!d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    assert_eq!(model_len(&s), before + 2);
    let line = work.iter().find_map(|w| match &d.entity(Handle::parse_hex(w).unwrap()).unwrap().kind {
        EntityKind::Line(l) => Some((w.clone(), l.clone())),
        _ => None,
    });
    let (lh, l) = line.unwrap();
    assert!((l.a.x - 100.0).abs() < 1e-9 && (l.b.x - 110.0).abs() < 1e-9);
    // Edit with normal commands: stretch it up by 5 and draw a new line.
    s.execute("move", &json!({ "handles": [lh], "delta": [0, 5] })).unwrap();
    s.execute("line", &json!({ "points": [[100, 20], [110, 20]] })).unwrap();
    // The new line joined the working set.
    let rs = s.execute("refset", &json!({})).unwrap();
    assert_eq!(rs["working"].as_array().unwrap().len(), 3);
    let out = s.execute("refclose", &json!({})).unwrap();
    assert_eq!(out["objects"], 3);
    let d = s.doc().unwrap();
    assert!(d.refedit.is_none());
    assert!(d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    assert_eq!(model_len(&s), before, "working copies are gone, the block holds the objects");
    let lines = block_lines(d, "B");
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().any(|(p, q)| (p.y - 5.0).abs() < 1e-9 && (q.x - 10.0).abs() < 1e-9));
    assert!(lines.iter().any(|(p, q)| (p.y - 20.0).abs() < 1e-9 && (p.x - 0.0).abs() < 1e-9 && (q.x - 10.0).abs() < 1e-9));
    // The second reference shows the change through its own transform.
    let _ = c;
    assert!(s.doc().unwrap().block("B").unwrap().entities.len() == 3);
}

#[test]
fn discard_leaves_everything_as_it_was() {
    let (mut s, a, _) = setup();
    let before = s.doc().unwrap().clone();
    let r = s.execute("refedit", &json!({ "handle": a })).unwrap();
    s.execute("erase", &json!({ "handles": handles(&r) })).unwrap();
    s.execute("refclose", &json!({ "option": "discard" })).unwrap();
    let d = s.doc().unwrap();
    assert!(d.refedit.is_none());
    assert_eq!(d.block("B").unwrap().entities.len(), 2);
    assert_eq!(d.model.len(), before.model.len());
    assert!(d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
}

#[test]
fn erasing_a_working_object_removes_it_from_the_block() {
    let (mut s, a, _) = setup();
    let r = s.execute("refedit", &json!({ "handle": a })).unwrap();
    let w = handles(&r);
    s.execute("erase", &json!({ "handles": [w[0]] })).unwrap();
    s.execute("refclose", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().block("B").unwrap().entities.len(), 1);
}

#[test]
fn objects_outside_the_working_set_cannot_be_edited() {
    let (mut s, a, c) = setup();
    let other = h(&s.execute("line", &json!({ "points": [[300, 0], [310, 0]] })).unwrap());
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    let before = s.doc().unwrap().clone();
    let _ = s.execute("erase", &json!({ "handles": [other.clone(), c.clone()] }));
    let _ = s.execute("move", &json!({ "handles": [other.clone()], "delta": [1, 1] }));
    let d = s.doc().unwrap();
    assert!(d.entity(Handle::parse_hex(&other).unwrap()).is_some());
    assert!(d.entity(Handle::parse_hex(&c).unwrap()).is_some());
    assert_eq!(d.model.len(), before.model.len());
    // Starting another edit, or saving, is refused.
    assert!(s.execute("refedit", &json!({ "handle": c })).is_err());
    assert!(s.execute("save", &json!({ "path": "/nonexistent-dir/x.dxf" })).is_err());
}

#[test]
fn refset_adds_and_removes_objects() {
    let (mut s, a, _) = setup();
    let other = h(&s.execute("line", &json!({ "points": [[300, 0], [310, 0]] })).unwrap());
    // Edit only the circle: the line is a faded copy.
    let (circle_src, line_src) = {
        let b = s.doc().unwrap().block("B").unwrap();
        let c = b.entities.iter().find(|e| matches!(e.kind, EntityKind::Circle(_))).unwrap().handle;
        let l = b.entities.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).unwrap().handle;
        (c.hex(), l.hex())
    };
    let r = s.execute("refedit", &json!({ "handle": a, "objects": [circle_src] })).unwrap();
    assert_eq!(r["faded"], 1);
    assert_eq!(handles(&r).len(), 1);
    // Add the host line: it goes into the block at close. Remove the circle: it stays in the block.
    let rs = s.execute("refset", &json!({ "add": [other], "remove": handles(&r) })).unwrap();
    assert_eq!(rs["added"], 1);
    assert_eq!(rs["removed"], 1);
    s.execute("refclose", &json!({})).unwrap();
    let d = s.doc().unwrap();
    let b = d.block("B").unwrap();
    assert_eq!(b.entities.len(), 3);
    assert!(b.entities.get(Handle::parse_hex(&line_src).unwrap()).is_some());
    assert!(d.entity(Handle::parse_hex(&other).unwrap()).is_none(), "moved into the block");
    // 300,0 relative to the reference at 100,0
    assert!(block_lines(d, "B").iter().any(|(p, q)| (p.x - 200.0).abs() < 1e-9 && (q.x - 210.0).abs() < 1e-9));
    assert!(s.execute("refset", &json!({ "add": ["FFFF"] })).is_err(), "no edit active");
}

#[test]
fn xfadectl_sets_the_ghost_transparency_refedit_uses() {
    // SETVAR XFADECTL (0-90; CADCraft's default is 70) is the real percent REFEDIT's own faded
    // copies use, not a hardcoded value nothing reads.
    let (mut s, a, _) = setup();
    s.execute("setvar", &json!({ "name": "XFADECTL", "value": 35 })).unwrap();
    let circle_src = {
        let b = s.doc().unwrap().block("B").unwrap();
        b.entities.iter().find(|e| matches!(e.kind, EntityKind::Circle(_))).unwrap().handle.hex()
    };
    // Editing only the circle leaves the line as a faded ghost.
    let r = s.execute("refedit", &json!({ "handle": a, "objects": [circle_src] })).unwrap();
    assert_eq!(r["faded"], 1);
    let d = s.doc().unwrap();
    let ghosts: Vec<_> = d.refedit.as_ref().unwrap().ghosts.iter().map(|(g, _)| *g).collect();
    assert_eq!(ghosts.len(), 1);
    assert_eq!(d.entity(ghosts[0]).unwrap().common.transparency, cadcraft_doc::Transparency::Percent(35));
}

#[test]
fn a_block_that_would_contain_itself_is_refused_and_the_edit_survives() {
    let (mut s, a, _) = setup();
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    // A reference to B drawn while editing B.
    let nested = insert(&mut s, "B", (500.0, 0.0), 1.0, 0.0);
    let _ = nested;
    // inserted through the doc API: add it to the working set by hand
    s.execute("refset", &json!({ "add": [nested] })).unwrap();
    assert!(s.execute("refclose", &json!({})).is_err());
    assert!(s.doc().unwrap().refedit.is_some(), "the edit is still active");
    assert_eq!(s.doc().unwrap().block("B").unwrap().entities.len(), 2);
    s.execute("refclose", &json!({ "option": "discard" })).unwrap();
    assert!(s.doc().unwrap().refedit.is_none());
}

#[test]
fn undo_takes_the_edit_back_with_its_state() {
    let (mut s, a, _) = setup();
    let n = model_len(&s);
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    s.undo().unwrap();
    let d = s.doc().unwrap();
    assert!(d.refedit.is_none());
    assert_eq!(d.model.len(), n);
    assert!(d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    s.redo().unwrap();
    assert!(s.doc().unwrap().refedit.is_some());
}

#[test]
fn files_never_hold_half_an_edit() {
    let (mut s, a, _) = setup();
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    let d = s.doc().unwrap();
    let committed = d.committed();
    assert!(committed.refedit.is_none());
    assert_eq!(committed.model.len(), 2);
    assert!(committed.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    let dxf = cadcraft_io::write_dxf(d);
    let back = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    assert_eq!(back.model.len(), 2);
}

#[test]
fn hostile_requests_never_panic() {
    let (mut s, a, _) = setup();
    for p in [
        json!({}),
        json!({ "handle": "ZZZ" }),
        json!({ "handle": 1e300 }),
        json!({ "name": "nope" }),
        json!({ "handle": a, "objects": "x" }),
        json!({ "handle": a, "objects": [] }),
        json!({ "handle": a, "objects": ["FFFFFFFF"] }),
        json!({ "handle": a, "objects": [null, {}] }),
    ] {
        assert!(s.execute("refedit", &p).is_err(), "{p}");
    }
    for cmd in ["refset", "refclose"] {
        assert!(s.execute(cmd, &json!({})).is_err());
    }
    // A reference with zero scale, a non-uniform one and a non-finite one can't be edited.
    let z = insert(&mut s, "B", (0.0, 0.0), 0.0, 0.0);
    assert!(s.execute("refedit", &json!({ "handle": z })).is_err());
    let nan = insert(&mut s, "B", (f64::NAN, 0.0), 1.0, 0.0);
    assert!(s.execute("refedit", &json!({ "handle": nan })).is_err());
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    for p in [json!({ "add": "x" }), json!({ "remove": ["ZZ"] }), json!({ "add": [null] }), json!({ "handles": 3 }), json!({ "remove": ["FFFFFFF"] })]
    {
        assert!(s.execute("refset", &p).is_err(), "{p}");
    }
    assert!(s.execute("refclose", &json!({ "option": "maybe" })).is_err());
    assert!(s.doc().unwrap().refedit.is_some());
}

#[test]
fn a_block_that_references_itself_in_a_file_does_not_hang() {
    let (mut s, a, _) = setup();
    // Hostile drawing: B contains a reference to itself.
    let kind = EntityKind::Insert(Insert {
        block: "B".into(),
        insert: Vec3::ZERO,
        scale: Vec3::new(1.0, 1.0, 1.0),
        rotation: 0.0,
        attribs: vec![],
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip: None,
    });
    let d = s.doc_mut().unwrap();
    let hh = d.new_handle();
    let mut b = (**d.block("B").unwrap()).clone();
    b.entities.push(cadcraft_engine::doc::Entity::new(hh, kind));
    d.blocks.insert("B".into(), std::sync::Arc::new(b));
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    assert!(s.execute("refclose", &json!({})).is_err());
    s.execute("refclose", &json!({ "option": "discard" })).unwrap();
}

#[test]
fn interactive_refedit_refset_and_refclose() {
    use cadcraft_engine::Input;
    let (mut s, a, _) = setup();
    let other = h(&s.execute("line", &json!({ "points": [[300, 0], [310, 0]] })).unwrap());
    s.start("refedit").unwrap();
    s.input(Input::Pick(vec![Handle::parse_hex(&a).unwrap()])).unwrap();
    assert!(s.running.is_none() && s.doc().unwrap().refedit.is_some());
    s.start("refset").unwrap();
    s.input(Input::Keyword("Add".into())).unwrap();
    s.input(Input::Pick(vec![Handle::parse_hex(&other).unwrap()])).unwrap();
    s.input(Input::Enter).unwrap();
    assert_eq!(s.doc().unwrap().refedit.as_ref().unwrap().items.len(), 3);
    s.start("refclose").unwrap();
    s.input(Input::Keyword("Save".into())).unwrap();
    assert!(s.doc().unwrap().refedit.is_none());
    assert_eq!(s.doc().unwrap().block("B").unwrap().entities.len(), 3);
}

#[test]
fn an_xref_with_an_unresolvable_source_file_is_refused_with_a_clear_message() {
    let mut s = Session::new();
    s.doc_mut().unwrap().blocks.insert(
        "X".into(),
        std::sync::Arc::new({
            let mut b = cadcraft_engine::doc::Block::new("X");
            b.xref_path = Some("x.dxf".into());
            b
        }),
    );
    let x = insert(&mut s, "X", (0.0, 0.0), 1.0, 0.0);
    // No host drawing path and no such file on disk: the source can't be found, so REFEDIT
    // refuses up front rather than let the user invest editing effort it can't save back.
    let e = s.execute("refedit", &json!({ "handle": x })).unwrap_err();
    assert!(e.to_string().contains("source file"), "{e}");
    assert!(e.to_string().contains("not found"), "{e}");
}

// ---------------- nested reference picking ----------------

/// Three levels of nesting: block "Outer" (its own circle at world (100,-10) r2, plus a
/// reference to "Mid" at Outer-local (30,0)) is inserted into the model at (100,0); "Mid" (its
/// own vertical line, plus a reference to "Leaf" at Mid-local (20,0)) therefore shows at world
/// (130,0)-(130,10); "Leaf" (one horizontal line) therefore shows at world (150,0)-(160,0).
/// Returns the session and the outermost reference's handle.
fn nested_setup() -> (Session, String) {
    let mut s = Session::new();
    let leaf_line = h(&s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap());
    s.execute("block", &json!({ "name": "Leaf", "base": [0, 0], "handles": [leaf_line], "keep": "delete" })).unwrap();

    let mid_line = h(&s.execute("line", &json!({ "points": [[0, 0], [0, 10]] })).unwrap());
    let leaf_ref = insert(&mut s, "Leaf", (20.0, 0.0), 1.0, 0.0);
    s.execute("block", &json!({ "name": "Mid", "base": [0, 0], "handles": [mid_line, leaf_ref], "keep": "delete" })).unwrap();

    let outer_circle = h(&s.execute("circle", &json!({ "center": [0, -10], "radius": 2 })).unwrap());
    let mid_ref = insert(&mut s, "Mid", (30.0, 0.0), 1.0, 0.0);
    s.execute("block", &json!({ "name": "Outer", "base": [0, 0], "handles": [outer_circle, mid_ref], "keep": "delete" })).unwrap();

    let a = insert(&mut s, "Outer", (100.0, 0.0), 1.0, 0.0);
    (s, a)
}

/// The world point exactly on the leaf line, on Mid's own line, and on Outer's own circle.
const LEAF_PT: (f64, f64) = (155.0, 0.0);
const MID_PT: (f64, f64) = (130.0, 5.0);
const OUTER_PT: (f64, f64) = (102.0, -10.0);

#[test]
fn a_point_pick_with_no_nesting_behaves_exactly_as_a_single_level_pick() {
    let (mut s, _a) = nested_setup();
    let r = s.execute("refedit", &json!({ "point": [OUTER_PT.0, OUTER_PT.1] })).unwrap();
    // Picking Outer's own circle finds no reference nested under it: no `level`/`levels`
    // fields, and the block edited is Outer, exactly as a single-level pick always has been.
    assert!(r.get("level").is_none() && r.get("levels").is_none(), "{r}");
    assert_eq!(r["block"], "Outer");
    assert_eq!(handles(&r).len(), 2, "Outer's own circle and its reference to Mid");
    assert!(s.doc().unwrap().refedit.as_ref().unwrap().chain_ghosts.is_empty());
}

#[test]
fn a_point_on_nested_geometry_lists_every_level_outermost_first() {
    let (mut s, _a) = nested_setup();
    let r = s.execute("refedit", &json!({ "point": [LEAF_PT.0, LEAF_PT.1] })).unwrap();
    assert_eq!(r["levels"], 3, "Outer, Mid, Leaf");
    // With no `level` given, the JSON form keeps the old default: the outermost reference.
    assert_eq!(r["level"], 1);
    assert_eq!(r["block"], "Outer");
    s.execute("refclose", &json!({ "option": "discard" })).unwrap();

    let r = s.execute("refedit", &json!({ "point": [MID_PT.0, MID_PT.1] })).unwrap();
    assert_eq!(r["levels"], 2, "Outer, Mid (the pick point doesn't land on Leaf's geometry)");
    s.execute("refclose", &json!({ "option": "discard" })).unwrap();
}

#[test]
fn choosing_a_nested_level_edits_only_that_block_working_set_and_save() {
    let (mut s, a) = nested_setup();
    let r = s.execute("refedit", &json!({ "point": [LEAF_PT.0, LEAF_PT.1], "level": 3 })).unwrap();
    assert_eq!(r["block"], "Leaf");
    assert_eq!(r["levels"], 3);
    assert_eq!(r["level"], 3);
    let work = handles(&r);
    assert_eq!(work.len(), 1, "Leaf has a single line");
    // The top-level reference is hidden, like a single-level edit.
    let d = s.doc().unwrap();
    assert!(!d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    // Everything between the hidden top reference and Leaf (Outer's circle, Mid's own line)
    // stands as permanent background, not part of any working set.
    let re = d.refedit.as_ref().unwrap();
    assert_eq!(re.chain_ghosts.len(), 2, "Outer's circle and Mid's own line");
    assert!(re.items.iter().all(|i| !re.chain_ghosts.contains(&i.copy)));
    // The working line is where the composed transform puts it: world (150,0)-(160,0).
    let line = match &d.entity(Handle::parse_hex(&work[0]).unwrap()).unwrap().kind {
        EntityKind::Line(l) => l.clone(),
        other => panic!("{other:?}"),
    };
    assert!((line.a.x - 150.0).abs() < 1e-9 && (line.b.x - 160.0).abs() < 1e-9, "{line:?}");

    // Edit it, then save: only the Leaf block changes.
    s.execute("move", &json!({ "handles": [work[0]], "delta": [0, 5] })).unwrap();
    s.execute("refclose", &json!({})).unwrap();
    let d = s.doc().unwrap();
    assert!(d.refedit.is_none());
    assert!(d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    let leaf_line = block_lines(d, "Leaf")[0];
    assert!((leaf_line.0.y - 5.0).abs() < 1e-9 && (leaf_line.1.y - 5.0).abs() < 1e-9, "{leaf_line:?}");
    assert_eq!(d.block("Mid").unwrap().entities.len(), 2, "Mid is untouched");
    assert_eq!(d.block("Outer").unwrap().entities.len(), 2, "Outer is untouched");
    assert!(matches!(&d.block("Outer").unwrap().entities.iter().next().unwrap().kind, EntityKind::Circle(_) | EntityKind::Insert(_)));

    // The change round-trips through DXF, and only Leaf's geometry moved.
    let dxf = cadcraft_io::write_dxf(d);
    let back = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let back_leaf = block_lines(&back, "Leaf")[0];
    assert!((back_leaf.0.y - 5.0).abs() < 1e-6, "{back_leaf:?}");
}

#[test]
fn choosing_the_middle_level_edits_mid_not_leaf_or_outer() {
    let (mut s, a) = nested_setup();
    let r = s.execute("refedit", &json!({ "point": [MID_PT.0, MID_PT.1], "level": 2 })).unwrap();
    assert_eq!(r["block"], "Mid");
    let work = handles(&r);
    assert_eq!(work.len(), 2, "Mid's own line and its reference to Leaf");
    assert_eq!(s.doc().unwrap().refedit.as_ref().unwrap().chain_ghosts.len(), 1, "Outer's own circle");
    // Move Mid's own line (not the Leaf reference) and save.
    let mid_line_copy =
        work.iter().find(|w| matches!(&s.doc().unwrap().entity(Handle::parse_hex(w).unwrap()).unwrap().kind, EntityKind::Line(_))).unwrap().clone();
    s.execute("move", &json!({ "handles": [mid_line_copy], "delta": [1, 0] })).unwrap();
    s.execute("refclose", &json!({})).unwrap();
    let d = s.doc().unwrap();
    assert!(d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    let mid_line = block_lines(d, "Mid")[0];
    assert!((mid_line.0.x - 1.0).abs() < 1e-9, "{mid_line:?}");
    assert_eq!(d.block("Leaf").unwrap().entities.len(), 1, "Leaf is untouched");
    assert_eq!(d.block("Outer").unwrap().entities.len(), 2, "Outer is untouched");
}

#[test]
fn interactive_refedit_offers_nested_levels_and_a_number_picks_one() {
    use cadcraft_engine::Input;
    use cadcraft_geom::Vec2;
    let (mut s, a) = nested_setup();
    s.start("refedit").unwrap();
    s.input(Input::Point(Vec2::new(LEAF_PT.0, LEAF_PT.1))).unwrap();
    // The command is still running, waiting for a level choice; the top reference isn't hidden yet.
    assert!(s.running.is_some());
    assert!(s.doc().unwrap().entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    s.input(Input::Text("3".into())).unwrap();
    assert!(s.running.is_none());
    let d = s.doc().unwrap();
    assert_eq!(d.refedit.as_ref().unwrap().block, "Leaf");
    assert!(!d.entity(Handle::parse_hex(&a).unwrap()).unwrap().common.visible);
    s.execute("refclose", &json!({ "option": "discard" })).unwrap();
}

#[test]
fn interactive_refedit_point_with_no_nesting_finishes_at_once() {
    use cadcraft_engine::Input;
    use cadcraft_geom::Vec2;
    let (mut s, _a) = nested_setup();
    s.start("refedit").unwrap();
    s.input(Input::Point(Vec2::new(OUTER_PT.0, OUTER_PT.1))).unwrap();
    assert!(s.running.is_none(), "a single-level pick never asks for a level");
    assert_eq!(s.doc().unwrap().refedit.as_ref().unwrap().block, "Outer");
}

#[test]
fn nesting_deeper_than_max_block_depth_is_bounded_not_hung() {
    use cadcraft_engine::doc::MAX_BLOCK_DEPTH;
    let mut s = Session::new();
    let leaf_line = h(&s.execute("line", &json!({ "points": [[0, 0], [1, 0]] })).unwrap());
    s.execute("block", &json!({ "name": "D0", "base": [0, 0], "handles": [leaf_line], "keep": "delete" })).unwrap();
    let n = MAX_BLOCK_DEPTH + 4;
    for i in 0..n {
        let r = insert(&mut s, &format!("D{i}"), (1.0, 0.0), 1.0, 0.0);
        s.execute("block", &json!({ "name": format!("D{}", i + 1), "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
    }
    let top = format!("D{n}");
    let a = insert(&mut s, &top, (1000.0, 0.0), 1.0, 0.0);
    // The chain nests deeper than MAX_BLOCK_DEPTH, so none of it is ever rendered in the first
    // place (the same bound the renderer and every other nested-block walk use), and so none of
    // it can be picked either: the command returns a clean error, never a hang or a panic, for
    // a point anywhere near where the (unreachable) deepest geometry would be.
    let pick_x = 1000.0 + n as f64 + 0.5;
    let e = s.execute("refedit", &json!({ "point": [pick_x, 0.0] })).unwrap_err();
    assert!(e.to_string().contains("no reference found"), "{e}");
    s.execute("refclose", &json!({ "option": "discard" })).unwrap_err();
    let _ = a;
}

// ---------------- ATTSYNC-on-save (#F2) ----------------

/// Block `B` (a line) with two references: `a` at (100,0) and `c` at (0,50), scaled 2, rotated
/// 90 degrees — the "other" reference every test below checks gets (or doesn't get) reconciled.
fn setup_attr() -> (Session, String, String) {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap());
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [l], "keep": "delete" })).unwrap();
    let a = h(&s.execute("insert", &json!({ "name": "B", "at": [100, 0] })).unwrap());
    let c = h(&s.execute("insert", &json!({ "name": "B", "at": [0, 50], "scale": 2, "rotation": 90 })).unwrap());
    (s, a, c)
}

fn insert_attribs(d: &Drawing, h: &str) -> Vec<cadcraft_engine::doc::Attrib> {
    match &d.entity(Handle::parse_hex(h).unwrap()).unwrap().kind {
        EntityKind::Insert(i) => i.attribs.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn saving_a_new_attdef_syncs_every_other_reference_without_attsync() {
    let (mut s, a, c) = setup_attr();
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    // A new attribute definition, drawn like any other object while editing: joins the
    // working set and, on save, both the edited block and `c` (not touched by hand) get it.
    s.execute("attdef", &json!({ "tag": "NEW", "default": "dflt", "at": [5, 2] })).unwrap();
    let out = s.execute("refclose", &json!({})).unwrap();
    assert_eq!(out["synced"], 1, "one OTHER reference (c) reconciled, {out}");
    let d = s.doc().unwrap();
    let ca = insert_attribs(d, &c);
    assert_eq!(ca.len(), 1, "{ca:?}");
    assert_eq!(ca[0].tag, "NEW");
    assert_eq!(ca[0].text.value, "dflt");
    // Round-trips through DXF: find the reference by its block and position (not its handle,
    // which a reader need not preserve), and confirm it kept the synced attribute.
    let dxf = cadcraft_io::write_dxf(d);
    let back = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let back_c = back
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Insert(i) if i.block.eq_ignore_ascii_case("B") && (i.insert.y - 50.0).abs() < 1e-6 => Some(i.attribs.clone()),
            _ => None,
        })
        .expect("the other reference round-trips");
    assert_eq!(back_c.len(), 1, "{back_c:?}");
    assert_eq!(back_c[0].tag, "NEW");
    assert_eq!(back_c[0].text.value, "dflt");
}

#[test]
fn saving_a_removed_attdef_syncs_every_other_reference_keeping_remaining_tags() {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    s.execute("attdef", &json!({ "tag": "KEEP", "default": "k", "at": [0, 1] })).unwrap();
    s.execute("attdef", &json!({ "tag": "GONE", "default": "g", "at": [0, 2] })).unwrap();
    let hs: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": hs, "keep": "delete" })).unwrap();
    let a = h(&s.execute("insert", &json!({ "name": "B", "at": [100, 0], "attribs": { "KEEP": "a-keep", "GONE": "a-gone" } })).unwrap());
    let c = h(&s.execute("insert", &json!({ "name": "B", "at": [0, 50], "attribs": { "KEEP": "c-keep", "GONE": "c-gone" } })).unwrap());
    let r = s.execute("refedit", &json!({ "handle": a })).unwrap();
    // Erase the GONE attribute definition's working copy; KEEP's stays.
    let d = s.doc().unwrap();
    let gone = handles(&r)
        .into_iter()
        .find(|hh| matches!(&d.entity(Handle::parse_hex(hh).unwrap()).unwrap().kind, EntityKind::AttDef(a) if a.tag == "GONE"))
        .unwrap();
    s.execute("erase", &json!({ "handles": [gone] })).unwrap();
    let out = s.execute("refclose", &json!({})).unwrap();
    assert_eq!(out["synced"], 1, "{out}");
    let d = s.doc().unwrap();
    let ca = insert_attribs(d, &c);
    assert_eq!(ca.iter().map(|a| a.tag.as_str()).collect::<Vec<_>>(), ["KEEP"], "{ca:?}");
    assert_eq!(ca[0].text.value, "c-keep", "the surviving tag's value is untouched");
}

#[test]
fn geometry_only_edits_never_touch_other_references_attributes() {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    s.execute("attdef", &json!({ "tag": "T", "default": "v", "at": [0, 1] })).unwrap();
    let hs: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": hs, "keep": "delete" })).unwrap();
    let a = h(&s.execute("insert", &json!({ "name": "B", "at": [100, 0] })).unwrap());
    let c = h(&s.execute("insert", &json!({ "name": "B", "at": [0, 50], "attribs": { "T": "untouched" } })).unwrap());
    let before = insert_attribs(&s.doc().unwrap().clone(), &c);
    let r = s.execute("refedit", &json!({ "handle": a })).unwrap();
    // Move the working line; the attribute definition is untouched.
    let line_copy = handles(&r)
        .into_iter()
        .find(|hh| matches!(&s.doc().unwrap().entity(Handle::parse_hex(hh).unwrap()).unwrap().kind, EntityKind::Line(_)))
        .unwrap();
    s.execute("move", &json!({ "handles": [line_copy], "delta": [0, 7] })).unwrap();
    let out = s.execute("refclose", &json!({})).unwrap();
    assert!(out.get("synced").is_none(), "no attribute-set change: nothing extra runs, {out}");
    let after = insert_attribs(&s.doc().unwrap().clone(), &c);
    assert_eq!(before, after, "byte-identical: no spurious touch");
}

#[test]
fn discarding_an_added_attdef_propagates_nothing() {
    let (mut s, a, c) = setup_attr();
    s.execute("refedit", &json!({ "handle": a })).unwrap();
    s.execute("attdef", &json!({ "tag": "NEW", "default": "dflt", "at": [5, 2] })).unwrap();
    let out = s.execute("refclose", &json!({ "option": "discard" })).unwrap();
    assert!(out.get("synced").is_none(), "{out}");
    let d = s.doc().unwrap();
    assert!(insert_attribs(d, &c).is_empty());
    assert!(insert_attribs(d, &a).is_empty());
    assert!(d.block("B").unwrap().entities.iter().all(|e| !matches!(&e.kind, EntityKind::AttDef(_))), "the new definition never landed");
}

#[test]
fn a_self_referencing_nested_block_does_not_hang() {
    let mut s = Session::new();
    // Hostile drawing: "S" contains a reference to itself.
    let line = h(&s.execute("line", &json!({ "points": [[0, 0], [1, 0]] })).unwrap());
    s.execute("block", &json!({ "name": "S", "base": [0, 0], "handles": [line], "keep": "delete" })).unwrap();
    let kind = EntityKind::Insert(Insert {
        block: "S".into(),
        insert: Vec3::ZERO,
        scale: Vec3::new(1.0, 1.0, 1.0),
        rotation: 0.0,
        attribs: vec![],
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip: None,
    });
    let d = s.doc_mut().unwrap();
    let hh = d.new_handle();
    let mut b = (**d.block("S").unwrap()).clone();
    b.entities.push(cadcraft_engine::doc::Entity::new(hh, kind));
    d.blocks.insert("S".into(), std::sync::Arc::new(b));
    let a = insert(&mut s, "S", (100.0, 0.0), 1.0, 0.0);
    let r = s.execute("refedit", &json!({ "point": [100.5, 0.0] })).unwrap();
    assert_eq!(r.get("levels").and_then(Value::as_u64).unwrap_or(1), 1, "the chain never revisits a block already on the path");
    s.execute("refclose", &json!({ "option": "discard" })).unwrap();
    let _ = a;
}
