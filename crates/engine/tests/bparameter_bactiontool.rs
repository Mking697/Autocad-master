//! BPARAMETER + BACTIONTOOL + BSAVE: the smallest vertical slice of dynamic-block authoring
//! (`docs/gaps.md`'s Top-10 #4 / F3). A Linear parameter and its paired Stretch action are
//! authored while editing a block, saved, and read back exactly as this crate's own reader
//! (`cadcraft_doc::dynblock`) reads a dynamic block authored by another program — including a
//! working stretch grip on a reference to it. The DXF round trip proves the written bytes, not
//! just the in-memory structures.

use cadcraft_doc::dynblock::{self, GripPart};
use cadcraft_doc::{EntityKind, Handle, Line};
use serde_json::json;

use cadcraft_engine::Session;

/// A "DOOR2" block: two lines, (0,0)-(2,0) (the leaf's width) and (2,0)-(2,1) (its swing, which
/// should move with the stretch), base point (0,0); and a reference to it at (100, 0).
fn door_block() -> (Session, Handle, Handle) {
    let mut s = Session::new();
    let l1 = s.execute("line", &json!({ "points": [[0.0, 0.0], [2.0, 0.0]] })).unwrap()["handles"][0].as_str().unwrap().to_string();
    let l2 = s.execute("line", &json!({ "points": [[2.0, 0.0], [2.0, 1.0]] })).unwrap()["handles"][0].as_str().unwrap().to_string();
    s.execute("block", &json!({ "name": "DOOR2", "base": [0.0, 0.0], "handles": [l1, l2], "keep": "retain" })).unwrap();
    let r = s.execute("insert", &json!({ "name": "DOOR2", "at": [100.0, 0.0] })).unwrap()["handle"].as_str().unwrap().to_string();
    let r = Handle::parse_hex(&r).unwrap();
    let _ = l2;
    // BLOCK gives the block's copies fresh handles: find the swing line (2,0)-(2,1) among them.
    let swing = s
        .doc()
        .unwrap()
        .block("DOOR2")
        .unwrap()
        .entities
        .iter()
        .find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0))
        .unwrap()
        .handle;
    (s, r, swing)
}

/// The swing line in block `name` (the one not on the 0..2 width segment, found by shape since
/// a stretched reference's anonymous block copies its lines under fresh handles).
fn swing(d: &cadcraft_doc::Drawing, name: &str) -> Line {
    let b = d.block(name).unwrap().clone();
    let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
    lines.into_iter().find(|l| l.a.y != l.b.y).expect("no swing line")
}

#[test]
fn bparameter_bactiontool_bsave_round_trips_through_dxf_and_the_grip_works() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a Linear parameter (Width, its end at (2, 0)) and pair a Stretch
    // action that moves the swing line (the leaf's own width line is not in the selection).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s
        .execute(
            "bactiontool",
            &json!({ "type": "stretch", "handles": [swing_in_editor.hex()], "frame": [[1.0, -1.0], [3.0, 2.0]], "name": "Stretch1" }),
        )
        .unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with a working grip.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1);
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let end = g.iter().find(|g| g.part == GripPart::End).expect("the end grip is shown");
    assert_eq!((end.at.x, end.at.y), (102.0, 0.0), "reference at (100,0), parameter end at (2,0)");

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Linear { base, end, label, from_midpoint, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((base.x, base.y, end.x, end.y, *from_midpoint), (0.0, 0.0, 2.0, 0.0, false));
    assert_eq!(label, "Width");
    let a = &m2.actions[0];
    assert_eq!(a.connections, [(p.node, "EndXDelta".to_string()), (p.node, "EndYDelta".to_string())]);
    let dynblock::ActionKind::Stretch { .. } = &a.kind else { panic!("{a:?}") };

    // Dragging the reopened reference's end grip to (105, 0) stretches the swing line (+3 in x)
    // and leaves the leaf's own width line where it was (it isn't in the action's selection).
    let mut reopened = reopened;
    let g = dynblock::grips(&reopened, reference);
    let end = g.iter().find(|g| g.part == GripPart::End).expect("the end grip is shown after reopening");
    dynblock::drag_grip(&mut reopened, reference, end.node, GripPart::End, cadcraft_geom::Vec2::new(105.0, 0.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let swung = swing(&reopened, &ins.block);
    assert_eq!((swung.a.x, swung.a.y, swung.b.x, swung.b.y), (5.0, 0.0, 5.0, 1.0), "the swing line moved by the drag");
}

#[test]
fn bparameter_point_bactiontool_move_bsave_round_trips_through_dxf_and_the_grip_works() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a Point parameter at the swing's corner (2, 0) and pair a Move
    // action that moves the swing line whole (the leaf's own width line is not in the selection).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "point", "at": [2.0, 0.0], "label": "Position1" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s.execute("bactiontool", &json!({ "type": "move", "handles": [swing_in_editor.hex()], "name": "Move1" })).unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with a working grip.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1);
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let at = g.iter().find(|g| g.part == GripPart::At).expect("the position grip is shown");
    assert_eq!((at.at.x, at.at.y), (102.0, 0.0), "reference at (100,0), parameter at (2,0)");

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Point { at, label, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((at.x, at.y), (2.0, 0.0));
    assert_eq!(label, "Position1");
    let a = &m2.actions[0];
    let dynblock::ActionKind::Move { .. } = &a.kind else { panic!("{a:?}") };

    // Dragging the reopened reference's position grip to (105, 3) moves the swing line by
    // (+3, +3) and leaves the leaf's own width line where it was (not in the action's selection).
    let mut reopened = reopened;
    let g = dynblock::grips(&reopened, reference);
    let at = g.iter().find(|g| g.part == GripPart::At).expect("the position grip is shown after reopening");
    dynblock::drag_grip(&mut reopened, reference, at.node, GripPart::At, cadcraft_geom::Vec2::new(105.0, 3.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let swung = swing(&reopened, &ins.block);
    assert_eq!((swung.a.x, swung.a.y, swung.b.x, swung.b.y), (5.0, 3.0, 5.0, 4.0), "the swing line moved by the drag");
}

/// The real multi-parameter/multi-action workflow: author a Linear+Stretch pair, BSAVE/BCLOSE,
/// then BEDIT the SAME block again and author a second, independent Point+Move pair. The second
/// BPARAMETER/BACTIONTOOL call reports graph ids continuing after the first pair's (3, 4, not
/// restarting at 1, 2) and both pairs keep working as independent grips on the one reference —
/// this is `author_target`'s append path exercised through the real engine commands, not just
/// `cadcraft-doc`'s own unit tests.
#[test]
fn a_second_bedit_session_appends_a_second_parameter_action_pair() {
    let (mut s, reference, _swing_in_block) = door_block();

    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s
        .execute(
            "bactiontool",
            &json!({ "type": "stretch", "handles": [swing_in_editor.hex()], "frame": [[1.0, -1.0], [3.0, 2.0]], "name": "Stretch1" }),
        )
        .unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // Reopen the SAME block and author a second, independent pair.
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let leaf_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 0.0 && l.b.x == 2.0 && l.a.y == 0.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "point", "at": [0.0, 0.0], "label": "Position1" })).unwrap();
    assert_eq!(r["node"], 3, "the second pair continues after the first's node ids, not restarting at 1");
    let r = s.execute("bactiontool", &json!({ "type": "move", "handles": [leaf_in_editor.hex()], "name": "Move1" })).unwrap();
    assert_eq!(r["node"], 4);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is still a dynamic block");
    assert_eq!(m.parameters.len(), 2, "{:?}", m.parameters);
    assert_eq!(m.actions.len(), 2, "{:?}", m.actions);

    // Both pairs still drive independent, working grips on the SAME reference.
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let end = g.iter().find(|g| g.part == GripPart::End).expect("the Linear parameter's end grip is shown");
    assert_eq!((end.at.x, end.at.y), (102.0, 0.0));
    let at = g.iter().find(|g| g.part == GripPart::At).expect("the Point parameter's own grip is shown");
    assert_eq!((at.at.x, at.at.y), (100.0, 0.0));

    // Dragging the Linear end grip still stretches only the swing line (the second pair's own
    // Move action, on the leaf's width line, is untouched by it).
    let mut doc = s.doc().unwrap().clone();
    dynblock::drag_grip(&mut doc, reference, end.node, GripPart::End, cadcraft_geom::Vec2::new(105.0, 0.0)).unwrap();
    let EntityKind::Insert(ins) = &doc.entity(reference).unwrap().kind else { panic!("not a reference") };
    let swung = swing(&doc, &ins.block);
    assert_eq!((swung.a.x, swung.a.y, swung.b.x, swung.b.y), (5.0, 0.0, 5.0, 1.0), "the swing line moved by the first pair's own drag");

    // The real proof: the whole appended graph survives a DXF round trip too.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the appended dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 2, "{:?}", m2.parameters);
    assert_eq!(m2.actions.len(), 2, "{:?}", m2.actions);
}

/// The bug this regresses: authoring a second, different parameter/action pair in the SAME
/// still-open BEDIT session (BSAVE after the first pair, but no BCLOSE before authoring the
/// second) used to silently discard the first pair at the second BSAVE — `author_target`
/// (`cadcraft_doc::dynblock::author`) read the editor's own live document, which never saw the
/// first BSAVE's committed graph until a BCLOSE/BEDIT reopen round-tripped it through the host,
/// so it took the `Target::Fresh` path again and overwrote pair #1 instead of appending pair #2
/// onto it. Two different pairs (Point+Move, then Rotation+Rotate), BSAVE after each, no BCLOSE
/// in between; only after everything is saved does BCLOSE run once, then a DXF round trip. Both
/// node ids keep incrementing across the two pairs (1, 2 then 3, 4 — not restarting at 1, 2 for
/// the second pair) and both pairs must be present afterwards with independently working grips.
#[test]
fn two_pairs_in_one_continuous_bedit_session_both_survive_bsave_without_bclose_between() {
    let (mut s, reference, _swing_in_block) = door_block();

    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let leaf_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 0.0 && l.b.x == 2.0 && l.a.y == 0.0)).unwrap();
        l.handle
    };

    // Pair #1: Point + Move, authored and BSAVEd first.
    let r = s.execute("bparameter", &json!({ "type": "point", "at": [2.0, 0.0], "label": "Position1" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s.execute("bactiontool", &json!({ "type": "move", "handles": [swing_in_editor.hex()], "name": "Move1" })).unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();

    // The Block Editor is still open (no BCLOSE): author pair #2, Rotation + Rotate, on the
    // other line. The node ids must continue after pair #1's (3, 4), not restart at 1, 2 — the
    // same proof `next_graph_node` already gives for the BCLOSE+reopen workaround, now required
    // to hold within one still-open session too.
    let r = s.execute("bparameter", &json!({ "type": "rotation", "base": [0.0, 0.0], "end": [0.0, 1.0], "label": "Angle1" })).unwrap();
    assert_eq!(r["node"], 3, "the second pair must continue after the first's node ids, not restart at 1, within the SAME open session");
    let r = s.execute("bactiontool", &json!({ "type": "rotate", "handles": [leaf_in_editor.hex()], "name": "Rotate1" })).unwrap();
    assert_eq!(r["node"], 4);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // Both pairs are present, not just the second one.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is a dynamic block");
    assert_eq!(m.parameters.len(), 2, "{:?}", m.parameters);
    assert_eq!(m.actions.len(), 2, "{:?}", m.actions);

    // Both pairs still drive independent, working grips on the same reference.
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let at = g.iter().find(|g| g.part == GripPart::At).expect("the Point parameter's own grip is shown");
    assert_eq!((at.at.x, at.at.y), (102.0, 0.0));
    let end = g.iter().find(|g| g.part == GripPart::End).expect("the Rotation parameter's end grip is shown");
    assert_eq!((end.at.x, end.at.y), (100.0, 1.0));

    // Dragging the Point parameter's grip moves only the swing line (pair #1's own selection);
    // the leaf's own width line, pair #2's selection, is untouched by it.
    let mut doc = s.doc().unwrap().clone();
    dynblock::drag_grip(&mut doc, reference, at.node, GripPart::At, cadcraft_geom::Vec2::new(105.0, 3.0)).unwrap();
    let EntityKind::Insert(ins) = &doc.entity(reference).unwrap().kind else { panic!("not a reference") };
    let moved_swing = swing(&doc, &ins.block);
    assert_eq!((moved_swing.a.x, moved_swing.a.y, moved_swing.b.x, moved_swing.b.y), (5.0, 3.0, 5.0, 4.0));
    let unmoved_leaf =
        doc.block(&ins.block).unwrap().entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y == 0.0 && l.b.y == 0.0));
    assert!(unmoved_leaf.is_some_and(|e| matches!(&e.kind, EntityKind::Line(l) if (l.a.x, l.b.x) == (0.0, 2.0))));

    // The real proof: both pairs survive a DXF byte round trip, not just the in-memory graph.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("both pairs survive the DXF round trip");
    assert_eq!(m2.parameters.len(), 2, "{:?}", m2.parameters);
    assert_eq!(m2.actions.len(), 2, "{:?}", m2.actions);
}

/// The same regression, extended to three different pairs (Linear+Stretch, Point+Move,
/// Rotation+Rotate), each BSAVEd before the next is authored, with no BCLOSE until the very
/// end: every one of the three must survive, not just the last.
#[test]
fn three_pairs_in_one_continuous_bedit_session_all_survive_bsave_without_bclose_between() {
    let (mut s, reference, _swing_in_block) = door_block();

    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let leaf_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 0.0 && l.b.x == 2.0 && l.a.y == 0.0)).unwrap();
        l.handle
    };

    // Pair #1: Linear + Stretch (nodes 1, 2).
    let r = s.execute("bparameter", &json!({ "type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s
        .execute(
            "bactiontool",
            &json!({ "type": "stretch", "handles": [swing_in_editor.hex()], "frame": [[1.0, -1.0], [3.0, 2.0]], "name": "Stretch1" }),
        )
        .unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();

    // Pair #2: Point + Move (nodes 3, 4) — still the same open session.
    let r = s.execute("bparameter", &json!({ "type": "point", "at": [0.0, 0.0], "label": "Position1" })).unwrap();
    assert_eq!(r["node"], 3);
    let r = s.execute("bactiontool", &json!({ "type": "move", "handles": [leaf_in_editor.hex()], "name": "Move1" })).unwrap();
    assert_eq!(r["node"], 4);
    s.execute("bsave", &json!({})).unwrap();

    // Pair #3: Rotation + Rotate (nodes 5, 6) — still the same open session, no BCLOSE yet.
    let r = s.execute("bparameter", &json!({ "type": "rotation", "base": [0.0, 0.0], "end": [0.0, 1.0], "label": "Angle1" })).unwrap();
    assert_eq!(r["node"], 5, "the third pair continues after the first two's node ids");
    let r = s.execute("bactiontool", &json!({ "type": "rotate", "handles": [leaf_in_editor.hex()], "name": "Rotate1" })).unwrap();
    assert_eq!(r["node"], 6);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // All three pairs are present.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is a dynamic block");
    assert_eq!(m.parameters.len(), 3, "{:?}", m.parameters);
    assert_eq!(m.actions.len(), 3, "{:?}", m.actions);

    // All three still drive independent, working grips on the same reference.
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let stretch_end = g.iter().find(|g| g.part == GripPart::End && g.property == "Width").expect("the Linear parameter's end grip is shown");
    assert_eq!((stretch_end.at.x, stretch_end.at.y), (102.0, 0.0));
    let move_at = g.iter().find(|g| g.part == GripPart::At).expect("the Point parameter's own grip is shown");
    assert_eq!((move_at.at.x, move_at.at.y), (100.0, 0.0));
    let rotate_end = g.iter().find(|g| g.part == GripPart::End && g.property == "Angle1").expect("the Rotation parameter's end grip is shown");
    assert_eq!((rotate_end.at.x, rotate_end.at.y), (100.0, 1.0));

    // All three survive a DXF byte round trip too.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("all three pairs survive the DXF round trip");
    assert_eq!(m2.parameters.len(), 3, "{:?}", m2.parameters);
    assert_eq!(m2.actions.len(), 3, "{:?}", m2.actions);
}

#[test]
fn bparameter_xy_move_round_trip_moves_only_selected_geometry_on_both_axes() {
    let (mut s, reference, _) = door_block();
    s.execute("bedit", &json!({"name": "DOOR2"})).unwrap();
    let selected = s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap().handle;
    s.execute("bparameter", &json!({"type": "xy", "base": [0.0, 0.0], "end": [2.0, 1.0], "label": "Position"})).unwrap();
    // Omitted type must choose the compatible Move action.
    s.execute("bactiontool", &json!({"handles": [selected.hex()]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&reopened, "DOOR2").unwrap();
    assert!(matches!(&graph.parameters[0].kind, dynblock::ParameterKind::Xy { label, .. } if label == "Position"));
    assert!(matches!(graph.actions[0].kind, dynblock::ActionKind::Move { .. }));
    let (_, properties) = dynblock::custom_properties(&reopened, reference).unwrap();
    assert_eq!(properties.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Position X", "Position Y"]);
    let mut by_property = reopened.clone();
    dynblock::set_property(&mut by_property, reference, "Position X", "5").unwrap();
    let x_grip = dynblock::grips(&by_property, reference).into_iter().find(|g| g.part == GripPart::End).unwrap();
    assert_eq!((x_grip.at.x, x_grip.at.y), (105.0, 1.0));
    dynblock::set_property(&mut by_property, reference, "Position Y", "4").unwrap();
    let y_grip = dynblock::grips(&by_property, reference).into_iter().find(|g| g.part == GripPart::End).unwrap();
    assert_eq!((y_grip.at.x, y_grip.at.y), (105.0, 4.0));
    let EntityKind::Insert(property_ins) = &by_property.entity(reference).unwrap().kind else { panic!("insert") };
    let moved = swing(&by_property, &property_ins.block);
    assert_eq!((moved.a.x, moved.a.y, moved.b.x, moved.b.y), (5.0, 3.0, 5.0, 4.0));
    let grips = dynblock::grips(&reopened, reference);
    let grip = grips.iter().find(|g| g.part == GripPart::End).unwrap();
    assert_eq!((grip.at.x, grip.at.y), (102.0, 1.0));
    dynblock::drag_grip(&mut reopened, reference, grip.node, grip.part, cadcraft_geom::Vec2::new(105.0, 4.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("insert") };
    let entities = &reopened.block(&ins.block).unwrap().entities;
    assert!(entities.iter().any(|e| matches!(&e.kind, EntityKind::Line(l) if
        (l.a.x, l.a.y, l.b.x, l.b.y) == (5.0, 3.0, 5.0, 4.0))));
    assert!(entities.iter().any(|e| matches!(&e.kind, EntityKind::Line(l) if
        (l.a.x, l.a.y, l.b.x, l.b.y) == (0.0, 0.0, 2.0, 0.0))));
}

#[test]
fn invalid_xy_parameter_requests_leave_the_editor_drawing_unchanged() {
    let (mut s, _, _) = door_block();
    s.execute("bedit", &json!({"name": "DOOR2"})).unwrap();
    let before = cadcraft_io::write_dxf(s.doc().unwrap());
    for params in
        [json!({"type": "xy"}), json!({"type": "xy", "base": [0, 0], "end": [0, 0]}), json!({"type": "xy", "base": ["bad", 0], "end": [2, 1]})]
    {
        let error = s.execute("bparameter", &params).unwrap_err();
        assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{error}");
        assert_eq!(cadcraft_io::write_dxf(s.doc().unwrap()), before);
    }
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").is_none());
}

#[test]
fn xy_incompatible_action_save_is_atomic_and_can_be_corrected() {
    let (mut s, _, _) = door_block();
    s.execute("bedit", &json!({"name": "DOOR2"})).unwrap();
    let selected = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({"type": "xy", "base": [0, 0], "end": [2, 1]})).unwrap();
    s.execute("bactiontool", &json!({"type": "rotate", "handles": [selected.hex()]})).unwrap();
    let before = cadcraft_io::write_dxf(s.doc().unwrap());
    let error = s.execute("bsave", &json!({})).unwrap_err();
    assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{error}");
    assert!(error.to_string().contains("doesn't pair"), "{error}");
    assert_eq!(cadcraft_io::write_dxf(s.doc().unwrap()), before);
    s.execute("bactiontool", &json!({"handles": [selected.hex()]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").is_some());
}

#[test]
fn bparameter_polar_move_round_trip_moves_selected_geometry_after_a_grip_drag() {
    let (mut s, reference, _) = door_block();
    s.execute("bedit", &json!({"name": "DOOR2"})).unwrap();
    let selected = s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap().handle;
    s.execute("bparameter", &json!({"type": "polar", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Distance1"})).unwrap();
    // Omitted type must choose the compatible Move action.
    s.execute("bactiontool", &json!({"handles": [selected.hex()]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with a working distance grip.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1);
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let end = g.iter().find(|g| g.part == GripPart::End).expect("the distance grip is shown");
    assert_eq!((end.at.x, end.at.y), (102.0, 0.0), "reference at (100,0), parameter end at (2,0)");

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(graph.parameters.len(), 1);
    assert_eq!(graph.actions.len(), 1);
    let p = &graph.parameters[0];
    let dynblock::ParameterKind::Polar { base, end, label, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
    assert_eq!(label, "Distance1");
    let a = &graph.actions[0];
    assert_eq!(a.connections, [(p.node, "PosXDelta".to_string()), (p.node, "PosYDelta".to_string())]);
    let dynblock::ActionKind::Move { .. } = &a.kind else { panic!("{a:?}") };

    let (_, properties) = dynblock::custom_properties(&reopened, reference).unwrap();
    assert_eq!(properties.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Distance1", "Distance1 Angle"]);

    // Dragging the reopened reference's distance grip from (102,0) (reference base (100,0),
    // parameter end (2,0)) to (100,2) sets the parameter's end to (0,2): a (-2,+2) move of the
    // selected swing line, (2,0)-(2,1) in block coordinates, to (0,2)-(0,3).
    let g = dynblock::grips(&reopened, reference);
    let grip = g.iter().find(|g| g.part == GripPart::End).unwrap();
    assert_eq!((grip.at.x, grip.at.y), (102.0, 0.0));
    dynblock::drag_grip(&mut reopened, reference, grip.node, grip.part, cadcraft_geom::Vec2::new(100.0, 2.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let swung = swing(&reopened, &ins.block);
    assert_eq!((swung.a.x, swung.a.y, swung.b.x, swung.b.y), (0.0, 2.0, 0.0, 3.0), "the swing line moved by the drag");
}

/// A malformed Polar request refuses BPARAMETER outright, changing nothing — same defensive
/// shape as the XY parameter's own hostile-request test above.
#[test]
fn invalid_polar_parameter_requests_leave_the_editor_drawing_unchanged() {
    let (mut s, _, _) = door_block();
    s.execute("bedit", &json!({"name": "DOOR2"})).unwrap();
    let before = cadcraft_io::write_dxf(s.doc().unwrap());
    for params in [
        json!({"type": "polar"}),
        json!({"type": "polar", "base": [0, 0], "end": [0, 0]}),
        json!({"type": "polar", "base": ["bad", 0], "end": [2, 1]}),
    ] {
        let error = s.execute("bparameter", &params).unwrap_err();
        assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{error}");
        assert_eq!(cadcraft_io::write_dxf(s.doc().unwrap()), before);
    }
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").is_none());
}

/// A Polar parameter paired with any action other than Move refuses atomically at BSAVE — the
/// same mismatched-pairing defence Xy's own equivalent test proves — and can be corrected by a
/// fresh compatible BACTIONTOOL call without reopening the editor.
#[test]
fn polar_incompatible_action_save_is_atomic_and_can_be_corrected() {
    let (mut s, _, _) = door_block();
    s.execute("bedit", &json!({"name": "DOOR2"})).unwrap();
    let selected = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({"type": "polar", "base": [0, 0], "end": [2, 1]})).unwrap();
    s.execute("bactiontool", &json!({"type": "rotate", "handles": [selected.hex()]})).unwrap();
    let before = cadcraft_io::write_dxf(s.doc().unwrap());
    let error = s.execute("bsave", &json!({})).unwrap_err();
    assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{error}");
    assert!(error.to_string().contains("doesn't pair"), "{error}");
    assert_eq!(cadcraft_io::write_dxf(s.doc().unwrap()), before);
    s.execute("bactiontool", &json!({"handles": [selected.hex()]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").is_some());
}

#[test]
fn bparameter_visibility_bsave_round_trips_through_dxf_and_set_property_hides_the_line() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a Visibility parameter with two states — "On" shows the swing line,
    // "Off" hides it (the leaf's own width line is not controlled, so it stays visible either way).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s
        .execute(
            "bparameter",
            &json!({
                "type": "visibility",
                "at": [2.0, 0.0],
                "label": "Visibility1",
                "handles": [swing_in_editor.hex()],
                "states": [
                    { "name": "On", "visible": [swing_in_editor.hex()] },
                    { "name": "Off", "visible": [] },
                ],
            }),
        )
        .unwrap();
    assert_eq!(r["node"], 1);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with no paired action.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 0, "a Visibility parameter authors with no paired action");

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Visibility { label, states, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!(label, "Visibility1");
    assert_eq!(states.len(), 2);
    assert_eq!(states[0].name, "On");
    assert_eq!(states[1].name, "Off");

    // Setting Visibility1 to "Off" on the reopened reference hides the swing line and leaves the
    // leaf's own width line (not a controlled object) alone.
    let mut reopened = reopened;
    dynblock::set_property(&mut reopened, reference, "Visibility1", "Off").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let hidden = b.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).expect("the swing line's copy");
    assert!(!hidden.common.visible, "the swing line is hidden in the Off state");
    let still_shown = b.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y == l.b.y)).expect("the width line's copy");
    assert!(still_shown.common.visible, "the uncontrolled width line stays visible");
}

#[test]
fn bparameter_basepoint_bsave_round_trips_through_dxf_and_the_grip_moves() {
    use cadcraft_geom::Vec2;
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a BasePoint parameter at the swing's corner (2, 0). It pairs with
    // no action (same as Visibility and Alignment; the interactive BACTIONTOOL factory refuses
    // it, see `bactiontool_interactive.rs`'s own equivalent test for Visibility).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let r = s.execute("bparameter", &json!({ "type": "basepoint", "at": [2.0, 0.0] })).unwrap();
    assert_eq!(r["node"], 1);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with no paired action.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 0, "a BasePoint parameter authors with no paired action");
    let p = &m.parameters[0];
    let dynblock::ParameterKind::BasePoint { at } = &p.kind else { panic!("{p:?}") };
    assert_eq!((at.x, at.y), (2.0, 0.0));
    assert!(p.kind.label().is_none(), "BasePoint shows no Properties-palette entry");

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 0);
    let p2 = &m2.parameters[0];
    let dynblock::ParameterKind::BasePoint { at } = &p2.kind else { panic!("{p2:?}") };
    assert_eq!((at.x, at.y), (2.0, 0.0));

    // Its grip shows at the reference's position (base at (100,0), parameter at (2,0)), and
    // dragging it to a new world position moves the grip itself (there is no paired action).
    let g = dynblock::grips(&reopened, reference);
    let grip = g.iter().find(|g| g.part == GripPart::At).expect("the base point grip is shown");
    assert_eq!((grip.at.x, grip.at.y), (102.0, 0.0));

    let mut reopened = reopened;
    dynblock::drag_grip(&mut reopened, reference, grip.node, GripPart::At, Vec2::new(110.0, 5.0)).unwrap();
    let g = dynblock::grips(&reopened, reference);
    let moved = g.iter().find(|g| g.part == GripPart::At).expect("the base point grip is shown after the drag");
    assert_eq!((moved.at.x, moved.at.y), (110.0, 5.0), "the base point grip moved to the dragged position");
}

/// Lookup: the one remaining parameter/action type with no authoring support (see
/// `crates/doc/src/dynblock/author.rs`'s `LookupParam`/`LookupAction`/`author_lookup` own doc
/// comments for the model-limitation decision this closes — the input Linear parameter's
/// definition travels inside the `bactiontool` call rather than needing `BlockEdit` to hold two
/// pending parameters at once). A single-input ("Width"), single-output ("Size1") table: Width
/// 2 -> "Small", Width 5 -> "Large". This is the real end-to-end proof the prior 2026-11-27c
/// attempt couldn't get past: the input parameter genuinely selects the table row, not a
/// vacuous zero-input match that always picks the first row regardless of what's set.
#[test]
fn bparameter_lookup_bactiontool_bsave_round_trips_through_dxf_and_the_table_follows_the_input() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a Lookup parameter (Size1) and, in the same BACTIONTOOL call, its
    // paired input Linear parameter (Width, base (0,0)-end (2,0)) and the lookup table itself.
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let r = s.execute("bparameter", &json!({ "type": "lookup", "at": [2.0, 1.0], "label": "Size1" })).unwrap();
    assert_eq!(r["node"], 2);
    let r = s
        .execute(
            "bactiontool",
            &json!({
                "type": "lookup",
                "input": { "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width" },
                "rows": [["2", "Small"], ["5", "Large"]],
                "unmatched": "Custom",
                "name": "Lookup1",
            }),
        )
        .unwrap();
    assert_eq!(r["node"], 3);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session: two parameters (input Linear + Lookup) and one Lookup action.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 2, "the input parameter and the Lookup parameter are both real graph members");
    assert_eq!(m.actions.len(), 1);

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 2);
    assert_eq!(m2.actions.len(), 1);
    let input_param = m2.parameters.iter().find(|p| matches!(p.kind, dynblock::ParameterKind::Linear { .. })).expect("the input parameter");
    let dynblock::ParameterKind::Linear { base, end, label, .. } = &input_param.kind else { unreachable!() };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
    assert_eq!(label, "Width");
    let lookup_param = m2.parameters.iter().find(|p| matches!(p.kind, dynblock::ParameterKind::Lookup { .. })).expect("the Lookup parameter");
    let dynblock::ParameterKind::Lookup { label, .. } = &lookup_param.kind else { unreachable!() };
    assert_eq!(label, "Size1");
    let a = &m2.actions[0];
    let dynblock::ActionKind::Lookup { columns, rows } = &a.kind else { panic!("{a:?}") };
    assert_eq!(rows, &[vec!["2".to_string(), "Small".to_string()], vec!["5".to_string(), "Large".to_string()]]);
    assert_eq!(columns.len(), 2);
    assert!(columns.iter().any(|c| c.node == input_param.node && !c.lookup));
    assert!(columns.iter().any(|c| c.node == lookup_param.node && c.lookup && c.unmatched == "Custom"));

    // The real behaviour the prior (reverted) attempt couldn't prove: the reopened reference's
    // Width starts at 2 (the row 1 input), so Size1 already reads "Small" with no further
    // changes — the match is real, not the vacuous "always row 1" bug a zero-input table had.
    let (_, props) = dynblock::custom_properties(&reopened, reference).expect("custom properties");
    let size1 = props.iter().find(|p| p.name == "Size1").expect("Size1 is shown");
    assert_eq!(size1.value, "Small");

    // Setting the input parameter's own property (Width) to 5 changes the Lookup's own output
    // to the matching row's value ("Large") — the geometry/property change this test exists to
    // prove, not just the absence of an error.
    dynblock::set_property(&mut reopened, reference, "Width", "5").unwrap();
    let (_, props) = dynblock::custom_properties(&reopened, reference).expect("custom properties");
    let size1 = props.iter().find(|p| p.name == "Size1").expect("Size1 is shown");
    assert_eq!(size1.value, "Large", "Size1 follows the input parameter's new value to the matching row");

    // A Width with no matching row reads the table's own "no match" name.
    dynblock::set_property(&mut reopened, reference, "Width", "9").unwrap();
    let (_, props) = dynblock::custom_properties(&reopened, reference).expect("custom properties");
    let size1 = props.iter().find(|p| p.name == "Size1").expect("Size1 is shown");
    assert_eq!(size1.value, "Custom", "no row matches Width 9");
}

#[test]
fn bparameter_rotation_bactiontool_rotate_bsave_round_trips_through_dxf_and_the_grip_works() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a Rotation parameter about the base point (0,0), its grip starting
    // at (0,1) (radius 1, angle 90 degrees), and pair a Rotate action that turns the swing line
    // (the leaf's own width line is not in the selection, so it stays put).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "rotation", "base": [0.0, 0.0], "end": [0.0, 1.0], "label": "Angle1" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s.execute("bactiontool", &json!({ "type": "rotate", "handles": [swing_in_editor.hex()], "name": "Rotate1" })).unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with a working angle grip.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1);
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let end = g.iter().find(|g| g.part == GripPart::End).expect("the angle grip is shown");
    assert_eq!((end.at.x, end.at.y), (100.0, 1.0), "reference at (100,0), parameter end at (0,1)");

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Rotation { base, end, label, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 0.0, 1.0));
    assert_eq!(label, "Angle1");
    let a = &m2.actions[0];
    assert_eq!(a.connections, [(p.node, "AngleDelta".to_string())]);
    let dynblock::ActionKind::Rotate { base: action_base, .. } = &a.kind else { panic!("{a:?}") };
    assert_eq!((action_base.x, action_base.y), (0.0, 0.0));

    // Dragging the reopened reference's angle grip from (100,1) (angle 90 degrees, reference base
    // at (100,0)) to (101,0) (angle 0 degrees) turns the parameter -90 degrees, which rotates the
    // swing line, (2,0)-(2,1) in block coordinates, by -90 degrees about the origin: (x,y) ->
    // (y,-x), giving (0,-2)-(1,-2); the leaf's own width line, not in the selection, is untouched.
    let mut reopened = reopened;
    let g = dynblock::grips(&reopened, reference);
    let end = g.iter().find(|g| g.part == GripPart::End).expect("the angle grip is shown after reopening");
    dynblock::drag_grip(&mut reopened, reference, end.node, GripPart::End, cadcraft_geom::Vec2::new(101.0, 0.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
    // The leaf's own width line is unselected and unchanged, (0,0)-(2,0); the other is the swung
    // one (both its points land at y = -2 after the -90-degree turn, unlike the width line's 0).
    let still = lines.iter().find(|l| l.a.y == 0.0 && l.b.y == 0.0).expect("the leaf's own width line's copy");
    assert_eq!((still.a.x, still.a.y, still.b.x, still.b.y), (0.0, 0.0, 2.0, 0.0), "the un-selected line is unchanged");
    let swung = lines.iter().find(|l| l.a.y != 0.0 || l.b.y != 0.0).expect("the swung swing line's copy");
    assert!((swung.a.x - 0.0).abs() < 1e-9 && (swung.a.y - (-2.0)).abs() < 1e-9, "{swung:?}");
    assert!((swung.b.x - 1.0).abs() < 1e-9 && (swung.b.y - (-2.0)).abs() < 1e-9, "{swung:?}");
}

#[test]
fn bparameter_flip_bactiontool_flip_bsave_round_trips_through_dxf_and_the_toggle_works() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a Flip parameter whose reflection line is the vertical line x = 2
    // (base (2,0) -> end (2,5)), and pair a Flip action that mirrors the leaf's own width line
    // (the swing line, (2,0)-(2,1), sits ON that line and so is not selected — it would stay put
    // either way, which wouldn't prove the mirror actually ran).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let width_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 0.0 && l.b.x == 2.0 && l.a.y == 0.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "flip", "base": [2.0, 0.0], "end": [2.0, 5.0], "label": "Flip1" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s.execute("bactiontool", &json!({ "type": "flip", "handles": [width_in_editor.hex()], "name": "Flip1" })).unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with a working toggle grip.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1);
    let g = dynblock::grips(s.doc().unwrap(), reference);
    let toggle = g.iter().find(|g| g.property == "Flip1").expect("the flip grip is shown");
    assert_eq!((toggle.at.x, toggle.at.y), (102.0, 2.5), "reference at (100,0), parameter line midpoint (2, 2.5)");

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Flip { base, end, label, base_state_label, flipped_state_label, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((base.x, base.y, end.x, end.y), (2.0, 0.0, 2.0, 5.0));
    assert_eq!(label, "Flip1");
    assert_eq!((base_state_label.as_str(), flipped_state_label.as_str()), ("Not flipped", "Flipped"));
    let a = &m2.actions[0];
    assert_eq!(a.connections, [(p.node, "Flip".to_string())]);
    assert!(matches!(a.kind, dynblock::ActionKind::Flip));

    // Setting Flip1 to "Flipped" on the reopened reference mirrors the leaf's own width line
    // about x = 2: (0,0)-(2,0) -> (4,0)-(2,0); the swing line, on the reflection line and not
    // selected, is unchanged.
    let mut reopened = reopened;
    dynblock::set_property(&mut reopened, reference, "Flip1", "Flipped").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
    let unselected = lines.iter().find(|l| l.a.x == 2.0 && l.b.y == 1.0).expect("the swing line's copy");
    assert_eq!((unselected.a.x, unselected.a.y, unselected.b.x, unselected.b.y), (2.0, 0.0, 2.0, 1.0));
    let mirrored = lines.iter().find(|l| (l.a.x - 4.0).abs() < 1e-9 || (l.b.x - 4.0).abs() < 1e-9).expect("the mirrored width line's copy");
    assert!((mirrored.a.x - 4.0).abs() < 1e-9 && (mirrored.a.y - 0.0).abs() < 1e-9, "{mirrored:?}");
    assert!((mirrored.b.x - 2.0).abs() < 1e-9 && (mirrored.b.y - 0.0).abs() < 1e-9, "{mirrored:?}");
}

#[test]
fn bparameter_linear_bactiontool_scale_bsave_round_trips_through_dxf_and_setting_the_distance_scales_the_selection() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author a Linear parameter (Width, base (0,0), end (2,0)) and pair a Scale
    // action that scales the swing line, (2,0)-(2,1) (the leaf's own width line is not in the
    // selection, so it stays put).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s.execute("bactiontool", &json!({ "type": "scale", "handles": [swing_in_editor.hex()], "name": "Scale1" })).unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with a Scale action.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1);
    let a = &m.actions[0];
    let dynblock::ActionKind::Scale { .. } = &a.kind else { panic!("{a:?}") };

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Linear { base, end, label, from_midpoint, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((base.x, base.y, end.x, end.y, *from_midpoint), (0.0, 0.0, 2.0, 0.0, false));
    assert_eq!(label, "Width");
    let a = &m2.actions[0];
    assert_eq!(a.connections, [(p.node, "Scale".to_string())]);
    let dynblock::ActionKind::Scale { base: action_base, .. } = &a.kind else { panic!("{a:?}") };
    assert_eq!((action_base.x, action_base.y), (0.0, 0.0));

    // Setting Width to 4 on the reopened reference doubles the distance (2 -> 4), which scales
    // the swing line, (2,0)-(2,1) in block coordinates, by 2 about the parameter's own base
    // point (0,0): (4,0)-(4,2); the leaf's own width line, not in the selection, is untouched.
    let mut reopened = reopened;
    dynblock::set_property(&mut reopened, reference, "Width", "4").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
    let still = lines.iter().find(|l| l.a.y == 0.0 && l.b.y == 0.0).expect("the leaf's own width line's copy");
    assert_eq!((still.a.x, still.a.y, still.b.x, still.b.y), (0.0, 0.0, 2.0, 0.0), "the un-selected line is unchanged");
    let scaled = lines.iter().find(|l| l.a.y != 0.0 || l.b.y != 0.0).expect("the scaled swing line's copy");
    assert!((scaled.a.x - 4.0).abs() < 1e-9 && (scaled.a.y - 0.0).abs() < 1e-9, "{scaled:?}");
    assert!((scaled.b.x - 4.0).abs() < 1e-9 && (scaled.b.y - 2.0).abs() < 1e-9, "{scaled:?}");
}

/// BPARAMETER's Linear value-set limits (`docs/gaps.md`'s F3 follow-up): `minimum`/`maximum`/
/// `increment` round-trip through DXF and actually clamp a typed Properties value, via the
/// `allowed()` helper (`dynblock/apply.rs`) this slice's reader/apply code already had wired up
/// for a parameter authored by another program — only authoring a nonzero value set was missing.
#[test]
fn bparameter_linear_value_set_round_trips_through_dxf_and_clamps_a_typed_distance() {
    let (mut s, reference, swing_in_block) = door_block();
    let _ = swing_in_block;
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    s.execute(
        "bparameter",
        &json!({ "type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width", "minimum": 1.0, "maximum": 10.0, "increment": 2.0 }),
    )
    .unwrap();
    s.execute("bactiontool", &json!({ "type": "stretch", "handles": [swing_in_editor.hex()], "frame": [[1.0, -1.0], [3.0, 2.0]] })).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    let p = &m.parameters[0];
    let dynblock::ParameterKind::Linear { values, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((values.has_minimum(), values.has_maximum(), values.has_increment(), values.is_list()), (true, true, true, false));
    assert_eq!((values.minimum, values.maximum, values.increment), (1.0, 10.0, 2.0));

    // 7 isn't a multiple of 2 from the minimum (1, 3, 5, 7, 9 actually are — pick 7.9, which
    // isn't): `allowed()` snaps it to the nearest increment from 1, i.e. 7.
    dynblock::set_property(&mut reopened, reference, "Width", "7.9").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
    let swing = lines.iter().find(|l| l.a.y != l.b.y).expect("the stretched swing line's copy");
    assert_eq!((swing.a.x, swing.b.x), (7.0, 7.0), "{swing:?}");

    // Above the maximum clamps into range (`allowed()`'s own behaviour), rather than refusing.
    dynblock::set_property(&mut reopened, reference, "Width", "20").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
    let swing = lines.iter().find(|l| l.a.y != l.b.y).expect("the stretched swing line's copy");
    assert_eq!((swing.a.x, swing.b.x), (10.0, 10.0), "clamped to the maximum of 10: {swing:?}");
}

/// A malformed value set (`minimum` above `maximum`, a non-finite bound, a non-positive
/// increment, or a non-numeric list entry) refuses BPARAMETER outright, changing nothing — the
/// same defensive shape every other `bparameter`/`bactiontool` input validation already has.
#[test]
fn hostile_value_set_params_refuse_bparameter_without_changing_pending_authoring() {
    let mut s = Session::new();
    let h = s.execute("line", &json!({ "points": [[0.0, 0.0], [2.0, 0.0]] })).unwrap()["handles"][0].as_str().unwrap().to_string();
    s.execute("block", &json!({ "name": "V", "base": [0.0, 0.0], "handles": [h], "keep": "retain" })).unwrap();
    s.execute("bedit", &json!({ "name": "V" })).unwrap();
    for bad in [
        json!({ "type": "linear", "base": [0, 0], "end": [2, 0], "minimum": 5, "maximum": 1 }),
        json!({ "type": "linear", "base": [0, 0], "end": [2, 0], "minimum": f64::NAN }),
        json!({ "type": "linear", "base": [0, 0], "end": [2, 0], "increment": -1 }),
        json!({ "type": "linear", "base": [0, 0], "end": [2, 0], "list": [1, "x", 3] }),
    ] {
        let err = s.execute("bparameter", &bad).expect_err("malformed value set");
        assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)), "{err}");
        assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_param.is_none());
    }
    // A valid list still works afterwards: the earlier refusals didn't corrupt any shared state.
    s.execute("bparameter", &json!({ "type": "linear", "base": [0, 0], "end": [2, 0], "list": [1.0, 3.0, 5.0] })).unwrap();
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_param.is_some());
}

/// BPARAMETER + BACTIONTOOL type:"array" + BSAVE + BCLOSE: a Xy parameter paired with an Array
/// action (`docs/gaps.md`'s F3 row). The DXF byte round trip proves the written bytes, not just
/// the in-memory structures; then setting the paired Xy parameter's own "Position X" property on
/// the reopened reference moves its position, and the regenerated copy count/positions are
/// checked directly — with `rowSpacing` left at its default (0, no row axis), this exercises the
/// pure 1D column repeat this build's `ActionKind::Array` always supported, now the one-row
/// special case of the real 2D grid (see `bparameter_xy_bactiontool_array_tiles_a_real_2d_grid`
/// below for the general case): the column count derives from how far the position moved
/// divided by the action's own `columnSpacing`, there being no separate literal "column count"
/// property on a real array action either (a real BLOCKARRAYACTION's own grip count is likewise
/// derived from a drag distance).
#[test]
fn bparameter_xy_bactiontool_array_bsave_round_trips_through_dxf_and_regenerates_copies() {
    let (mut s, reference, _swing_in_block) = door_block();

    // Edit the block: author an Xy parameter (Position, base (0,0), end (2,0)) and pair an
    // Array action, 2 units apart, that repeats the swing line (the leaf's own width line is
    // not in the selection, so it never multiplies).
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "xy", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Position" })).unwrap();
    assert_eq!(r["node"], 1);
    let r =
        s.execute("bactiontool", &json!({ "type": "array", "handles": [swing_in_editor.hex()], "columnSpacing": 2.0, "name": "Array1" })).unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with an Array action.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1);
    let a = &m.actions[0];
    let dynblock::ActionKind::Array { column_spacing, row_offset } = &a.kind else { panic!("{a:?}") };
    assert_eq!((*column_spacing, *row_offset), (2.0, 0.0));

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Xy { base, end, label, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
    assert_eq!(label, "Position");
    let a2 = &m2.actions[0];
    assert_eq!(a2.connections, [(p.node, "DisplacementX".to_string()), (p.node, "DisplacementY".to_string())]);
    let dynblock::ActionKind::Array { column_spacing, .. } = &a2.kind else { panic!("{a2:?}") };
    assert_eq!(*column_spacing, 2.0);

    // Before any change: only one copy of the swing line exists (no displacement yet).
    let count_of = |d: &cadcraft_doc::Drawing| -> usize {
        let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("not a reference") };
        d.block(&ins.block).unwrap().entities.iter().filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).count()
    };
    assert_eq!(count_of(&reopened), 1, "no displacement yet: the action makes no extra copies");

    // Setting "Position X" to 8 moves the parameter's end from (2,0) to (8,0): a displacement
    // of 6 along the x axis, which at 2 units apart rounds to 4 copies in all (round(6/2)+1).
    dynblock::set_property(&mut reopened, reference, "Position X", "8").unwrap();
    assert_eq!(count_of(&reopened), 4, "6 units of displacement at 2 apart makes 4 copies");
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let mut xs: Vec<f64> =
        b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { (l.a.y != l.b.y).then_some(l.a.x) } else { None }).collect();
    xs.sort_by(f64::total_cmp);
    // The original swing line (x=2) plus 3 more, 2 units apart along +x (the parameter's own
    // position-change direction): x = 2, 4, 6, 8.
    for (got, want) in xs.iter().zip([2.0, 4.0, 6.0, 8.0]) {
        assert!((got - want).abs() < 1e-9, "{xs:?}");
    }
    // The leaf's own width line (not selected) never multiplies and stays exactly where it was.
    let width_copies = b.entities.iter().filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y == 0.0 && l.b.y == 0.0)).count();
    assert_eq!(width_copies, 1, "the un-selected width line is never repeated");
}

/// The general case: a real 2D grid, `rowSpacing` given alongside `columnSpacing`, so a
/// diagonal position change tiles both columns AND rows independently (not a single diagonal
/// line of copies, which is what the prior 1D simplification would have made) — proves the
/// closed gap from `docs/gaps.md`'s F3 row's own disclosed limitation. A real DXF byte round
/// trip, same as the 1D test above.
#[test]
fn bparameter_xy_bactiontool_array_tiles_a_real_2d_grid() {
    let (mut s, reference, _swing_in_block) = door_block();

    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    s.execute("bparameter", &json!({ "type": "xy", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Position" })).unwrap();
    s.execute(
        "bactiontool",
        &json!({ "type": "array", "handles": [swing_in_editor.hex()], "columnSpacing": 2.0, "rowSpacing": 3.0, "name": "Array1" }),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    let a2 = &m2.actions[0];
    let dynblock::ActionKind::Array { column_spacing, row_offset } = &a2.kind else { panic!("{a2:?}") };
    assert_eq!((*column_spacing, *row_offset), (2.0, 3.0), "rowSpacing round trips through the DXF bytes");

    let count_of = |d: &cadcraft_doc::Drawing| -> usize {
        let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("not a reference") };
        d.block(&ins.block).unwrap().entities.iter().filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).count()
    };
    assert_eq!(count_of(&reopened), 1, "no displacement yet: the action makes no extra copies");

    // Moving the parameter diagonally from (2,0) to (8,9): 6 units of X displacement at 2 apart
    // (4 columns) and 9 units of Y displacement at 3 apart (4 rows) — a real 4x4 = 16-copy grid,
    // not 4 copies along the diagonal (the prior 1D simplification's behaviour). Drags the XY
    // parameter's own combined grip in one gesture (`drag_grip`, `GripPart::End`) — the real
    // path both axes move through together, unlike two sequential single-axis Properties-panel
    // edits (`set_property("Position X", ...)` then `("Position Y", ...)`), which only ever
    // changes one axis per call and so can't exercise a genuinely diagonal drag.
    dynblock::drag_grip(&mut reopened, reference, 1, GripPart::End, cadcraft_geom::Vec2::new(108.0, 9.0)).unwrap();
    assert_eq!(count_of(&reopened), 16, "a 4-column x 4-row grid, not a 4-copy diagonal line");

    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let mut xy: Vec<(f64, f64)> =
        b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { (l.a.y != l.b.y).then_some((l.a.x, l.a.y)) } else { None }).collect();
    xy.sort_by(|a, b| a.partial_cmp(b).unwrap());
    // Every (column, row) combination of x in {2,4,6,8} and y-offset in {0,3,6,9} must be
    // present exactly once — a genuine independent grid on both axes.
    let mut want: Vec<(f64, f64)> = Vec::new();
    for row in 0..4 {
        for col in 0..4 {
            want.push((2.0 + 2.0 * col as f64, 3.0 * row as f64));
        }
    }
    want.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(xy.len(), want.len(), "{xy:?}");
    for ((gx, gy), (wx, wy)) in xy.iter().zip(want.iter()) {
        assert!((gx - wx).abs() < 1e-9 && (gy - wy).abs() < 1e-9, "{xy:?} vs {want:?}");
    }
}

/// A hostile `rowSpacing` (negative, non-finite) refuses BACTIONTOOL outright, same as a
/// hostile `columnSpacing` — `rowSpacing` is new surface area this slice adds and needs its own
/// defensive coverage (#never-crash: no panic, no silent corruption).
#[test]
fn hostile_array_row_spacing_refuses_bactiontool_without_changing_pending_authoring() {
    let (mut s, _reference, _) = door_block();
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let selected = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({ "type": "xy", "base": [0.0, 0.0], "end": [2.0, 0.0] })).unwrap();
    for spacing in [-1.0, f64::NAN, f64::NEG_INFINITY] {
        let err = s
            .execute("bactiontool", &json!({ "type": "array", "handles": [selected.hex()], "columnSpacing": 1.0, "rowSpacing": spacing }))
            .expect_err("hostile row spacing");
        assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)), "{err}");
        assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
    }
    // A valid (including zero, meaning no row axis) rowSpacing still works afterwards.
    for spacing in [0.0, 2.5] {
        s.execute("bactiontool", &json!({ "type": "array", "handles": [selected.hex()], "columnSpacing": 1.0, "rowSpacing": spacing })).unwrap();
        assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_some());
    }
}

/// A hostile `columnSpacing` (zero, negative, non-finite, or omitted-but-defaulted-then-overridden
/// to something invalid) refuses BACTIONTOOL outright — the same defensive shape every other
/// `bactiontool` input validation already has (#never-crash: no panic, no silent corruption).
#[test]
fn hostile_array_column_spacing_refuses_bactiontool_without_changing_pending_authoring() {
    let (mut s, _reference, _) = door_block();
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let selected = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({ "type": "xy", "base": [0.0, 0.0], "end": [2.0, 0.0] })).unwrap();
    for spacing in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let err = s
            .execute("bactiontool", &json!({ "type": "array", "handles": [selected.hex()], "columnSpacing": spacing }))
            .expect_err("hostile column spacing");
        assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)), "{err}");
        assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
    }
    // A valid spacing still works afterwards: the earlier refusals didn't corrupt any state.
    s.execute("bactiontool", &json!({ "type": "array", "handles": [selected.hex()], "columnSpacing": 1.5 })).unwrap();
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_some());
}

/// A huge displacement never allocates unbounded memory (`MAX_ARRAY_ACTION_COPIES`, #never-crash
/// / CWE-400): the regenerated copy count is capped rather than growing with the drag distance.
#[test]
fn hostile_array_displacement_caps_the_regenerated_copy_count() {
    let (mut s, reference, _) = door_block();
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    s.execute("bparameter", &json!({ "type": "xy", "base": [0.0, 0.0], "end": [2.0, 0.0] })).unwrap();
    // A tiny spacing with a huge displacement would otherwise ask for billions of copies.
    s.execute("bactiontool", &json!({ "type": "array", "handles": [swing_in_editor.hex()], "columnSpacing": 1e-9 })).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    dynblock::set_property(s.doc_mut().unwrap(), reference, "Position1 X", "1000000").unwrap();
    let EntityKind::Insert(ins) = &s.doc().unwrap().entity(reference).unwrap().kind else { panic!("not a reference") };
    let n = s.doc().unwrap().block(&ins.block).unwrap().entities.iter().filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).count();
    assert!(n <= 1000, "{n} copies: the cap must bound memory regardless of the drag distance");
}

/// Each axis alone could be within `MAX_ARRAY_ACTION_COPIES`, yet their PRODUCT (the real grid's
/// total copy count) could still be enormous (e.g. 500 columns x 500 rows = 250,000) — the cap
/// must bound the TOTAL grid, not just each axis independently (#never-crash / CWE-400).
#[test]
fn hostile_array_2d_grid_total_is_capped_even_when_each_axis_alone_is_small() {
    let (mut s, reference, _) = door_block();
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    s.execute("bparameter", &json!({ "type": "xy", "base": [0.0, 0.0], "end": [2.0, 0.0] })).unwrap();
    s.execute("bactiontool", &json!({ "type": "array", "handles": [swing_in_editor.hex()], "columnSpacing": 1e-3, "rowSpacing": 1e-3 })).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    // 600 units of X displacement at 0.001 apart and 500 of Y at 0.001 apart: each axis alone
    // clamps to MAX_ARRAY_ACTION_COPIES via `tile_count`, but a naive cols*rows product of two
    // 1000-count axes would still ask for ~1,000,000 entities.
    dynblock::drag_grip(s.doc_mut().unwrap(), reference, 1, GripPart::End, cadcraft_geom::Vec2::new(600.0, 500.0)).unwrap();
    let EntityKind::Insert(ins) = &s.doc().unwrap().entity(reference).unwrap().kind else { panic!("not a reference") };
    let n = s.doc().unwrap().block(&ins.block).unwrap().entities.iter().filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).count();
    assert!(n <= 1000, "{n} copies: the TOTAL grid must be bounded, not just each axis");
}

/// `docs/gaps.md` (as of this writing) lists "Array's own 2D grid connection-layout caveat"
/// among F3's open items. `4e710d47` ("F3: Array action's real 2D grid (ColumnOffset x
/// RowOffset independently)") already closed the literal wording -- a SINGLE evaluation call
/// (one `drag_grip`/`set_property`, as `bparameter_xy_bactiontool_array_tiles_a_real_2d_grid`
/// above proves with a 4x4 grid) already tiles both axes independently and correctly.
///
/// But investigating that claim surfaced a real, narrower gap the stale row's wording didn't
/// name: a SECOND, separate evaluation of an already-gridded reference corrupted the grid two
/// different ways, both now fixed in `dynblock/apply.rs`:
///
/// 1. The X/Y displacement `dx`/`dy` were read as the delta since the *last persisted* value
///    (correct for Move/Stretch/Rotate/Scale/Flip, which apply each call's own increment on top
///    of an already-displaced copy), not the TOTAL distance from the connected parameter's own
///    home position. Array doesn't incrementally transform anything -- it regenerates a whole
///    grid sized from a displacement -- so two separate single-axis edits (the Properties
///    panel's X field, then its Y field, each its own `set_property` call -- exactly how a user
///    edits an Xy parameter's two properties) each computed their own grid from only that
///    call's own tiny step, losing the other axis's already-committed displacement.
/// 2. `copy_of`'s only way to match the dynamic block's definition entity to its current
///    counterpart in an edited reference's block is positional (entity-list index), falling
///    back to that whenever (as here, in every production path -- `AcDbBlockRepETag` is read
///    but never actually written anywhere outside a unit-test helper) no real element tag
///    exists. An Array action's own extra copies change the reference's entity count, so a
///    second evaluation's own positional index no longer lines up with the definition's, and
///    `copy_of` resolves to an arbitrary leftover duplicate instead of the true original --
///    now fixed by stamping the array's own canonical (undisplaced) copy with a real tag
///    (`array_stable_id`, matching exactly the tag `copy_of` used to find it) the first time,
///    so later evaluations keep finding it by that real tag regardless of position drift, and
///    by dropping stale duplicates sharing that tag when the array fires again.
///
/// This test proves the fix: two separate `set_property` calls (X then Y, the real Properties
/// panel path, which a single-call `drag_grip` test can't exercise) on an asymmetric 3x5 grid,
/// through a DXF round trip.
#[test]
fn array_action_survives_two_separate_set_property_calls_on_both_axes() {
    let (mut s, reference, _swing_in_block) = door_block();

    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    s.execute("bparameter", &json!({ "type": "xy", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Position2" })).unwrap();
    s.execute(
        "bactiontool",
        &json!({ "type": "array", "handles": [swing_in_editor.hex()], "columnSpacing": 5.0, "rowSpacing": 4.0, "name": "Array2" }),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    let a = &m.actions[0];
    let dynblock::ActionKind::Array { column_spacing, row_offset } = &a.kind else { panic!("{a:?}") };
    assert_eq!((*column_spacing, *row_offset), (5.0, 4.0));

    // 10 units of X displacement at 5 apart (3 columns: 0,5,10) and 16 units of Y at 4 apart
    // (5 rows: 0,4,8,12,16) -- a real 3x5 = 15-copy grid, via the Properties-panel path rather
    // than a canvas grip drag.
    dynblock::set_property(&mut reopened, reference, "Position2 X", "10").unwrap();
    dynblock::set_property(&mut reopened, reference, "Position2 Y", "16").unwrap();

    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let mut xy: Vec<(f64, f64)> =
        b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { (l.a.y != l.b.y).then_some((l.a.x, l.a.y)) } else { None }).collect();
    xy.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mut want: Vec<(f64, f64)> = Vec::new();
    for row in 0..5 {
        for col in 0..3 {
            want.push((2.0 + 5.0 * col as f64, 4.0 * row as f64));
        }
    }
    want.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(xy.len(), 15, "a genuine 3x5 grid (15 copies), not a 1D 3-copy or 5-copy repeat: {xy:?}");
    assert_eq!(xy.len(), want.len());
    for ((gx, gy), (wx, wy)) in xy.iter().zip(want.iter()) {
        assert!((gx - wx).abs() < 1e-9 && (gy - wy).abs() < 1e-9, "{xy:?} vs {want:?}");
    }
}

/// BPARAMETER + BACTIONTOOL type:"array" paired with a POINT parameter (not XY) + BSAVE +
/// BCLOSE: `ActionKind::Array`'s own doc comment in `crates/doc/src/dynblock.rs` explicitly
/// documents "the connected Point or XY parameter", but `author.rs` only ever had
/// `author_xy_array` -- a Point parameter paired with "array" reached BSAVE successfully (the
/// combination wasn't rejected earlier) and then failed with "That action type doesn't pair
/// with the authored parameter type." (`blockedit.rs`'s own catch-all), silently discarding the
/// whole pending pair. This is the real, bounded F3 gap this slice closes: `author_point_array`
/// mirrors `author_xy_array` but for a Point parameter's single `at` point, whose own X/Y
/// changes independently drive the same `DisplacementX`/`DisplacementY` connections (both
/// naming the SAME parameter node, unlike XY's base/end pair) -- `apply.rs`'s generic `delta()`
/// already reads a single-point `Val::Point` correctly, so only the write side needed this fix.
/// A real DXF byte round trip, then a real 2D grid tiled via two separate `set_property` calls
/// (the Properties-panel path), proving both axes independently, same as the XY tests above.
#[test]
fn bparameter_point_bactiontool_array_bsave_round_trips_and_tiles_a_real_2d_grid() {
    let (mut s, reference, _swing_in_block) = door_block();

    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    let r = s.execute("bparameter", &json!({ "type": "point", "at": [2.0, 0.0], "label": "Position3" })).unwrap();
    assert_eq!(r["node"], 1);
    let r = s
        .execute(
            "bactiontool",
            &json!({ "type": "array", "handles": [swing_in_editor.hex()], "columnSpacing": 2.0, "rowSpacing": 3.0, "name": "Array3" }),
        )
        .unwrap();
    assert_eq!(r["node"], 2);
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    // In the same session, it already reads as a dynamic block with an Array action paired
    // with a Point parameter -- not refused, not silently dropped.
    let m = dynblock::dynamic_block(s.doc().unwrap(), "DOOR2").expect("DOOR2 is now a dynamic block");
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.len(), 1, "the Array action actually got authored, not silently discarded");
    assert!(matches!(m.parameters[0].kind, dynblock::ParameterKind::Point { .. }));
    let a = &m.actions[0];
    assert_eq!(a.connections, [(m.parameters[0].node, "DisplacementX".to_string()), (m.parameters[0].node, "DisplacementY".to_string())]);
    let dynblock::ActionKind::Array { column_spacing, row_offset } = &a.kind else { panic!("{a:?}") };
    assert_eq!((*column_spacing, *row_offset), (2.0, 3.0));

    // The real proof: write it to DXF bytes and reparse them, exactly as a saved file reopens.
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m2 = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    assert_eq!(m2.parameters.len(), 1);
    assert_eq!(m2.actions.len(), 1);
    let p = &m2.parameters[0];
    let dynblock::ParameterKind::Point { at, label, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((at.x, at.y), (2.0, 0.0));
    assert_eq!(label, "Position3");
    let a2 = &m2.actions[0];
    let dynblock::ActionKind::Array { column_spacing, row_offset } = &a2.kind else { panic!("{a2:?}") };
    assert_eq!((*column_spacing, *row_offset), (2.0, 3.0));

    let count_of = |d: &cadcraft_doc::Drawing| -> usize {
        let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("not a reference") };
        d.block(&ins.block).unwrap().entities.iter().filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).count()
    };
    assert_eq!(count_of(&reopened), 1, "no displacement yet: the action makes no extra copies");

    // Two separate set_property calls (X then Y -- the real Properties-panel path a single
    // combined grip drag can't exercise): from (2,0) to (6,6) is 4 units of X at 2 apart (3
    // columns) and 6 units of Y at 3 apart (3 rows) -- a real 3x3 = 9-copy grid.
    dynblock::set_property(&mut reopened, reference, "Position3 X", "6").unwrap();
    dynblock::set_property(&mut reopened, reference, "Position3 Y", "6").unwrap();
    assert_eq!(count_of(&reopened), 9, "a genuine 3x3 grid driven by a single-point Point parameter");

    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let mut xy: Vec<(f64, f64)> =
        b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { (l.a.y != l.b.y).then_some((l.a.x, l.a.y)) } else { None }).collect();
    xy.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut want: Vec<(f64, f64)> = Vec::new();
    for row in 0..3 {
        for col in 0..3 {
            want.push((2.0 + 2.0 * col as f64, 3.0 * row as f64));
        }
    }
    want.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(xy, want, "every (column, row) combination present exactly once");
    // The leaf's own width line (not selected) never multiplies and stays exactly where it was.
    let width_copies = b.entities.iter().filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y == 0.0 && l.b.y == 0.0)).count();
    assert_eq!(width_copies, 1, "the un-selected width line is never repeated");
}

/// Before this slice, `(PendingParam::Point(_), Some(PendingAction::Array(_)))` fell into
/// `blockedit.rs`'s catch-all "doesn't pair" error -- BACTIONTOOL happily accepted `type:
/// "array"` for a pending Point parameter (nothing validated the pairing that early), so the
/// failure only surfaced at BSAVE, discarding both the parameter and the action. Proves BSAVE
/// itself no longer errors for this exact pairing (the regression this slice fixes), with a
/// hostile zero/negative spacing still cleanly refused same as every other action type.
#[test]
fn point_array_bsave_no_longer_hits_the_doesnt_pair_catch_all() {
    let (mut s, _reference, _) = door_block();
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let selected = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({ "type": "point", "at": [1.0, 1.0] })).unwrap();
    let err = s.execute("bactiontool", &json!({ "type": "array", "handles": [selected.hex()], "columnSpacing": -1.0 })).expect_err("hostile spacing");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)), "{err}");
    s.execute("bactiontool", &json!({ "type": "array", "handles": [selected.hex()], "columnSpacing": 2.0 })).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    let m = dynblock::dynamic_block(s.doc().unwrap(), "*Model_Space").or_else(|| dynblock::dynamic_block(s.doc().unwrap(), "DOOR2"));
    assert!(m.is_some(), "BSAVE succeeded instead of silently dropping the pending pair");
}

/// BPARAMETER's Rotation type also now authors real value-set limits (the same follow-up as
/// Linear's own, `docs/gaps.md`'s F3 entry), given in degrees like every other angle this
/// command line takes, converted to radians before storage since `allowed()`'s own clamping
/// (`dynblock/apply.rs`) converts a typed degrees Properties value to radians before comparing.
#[test]
fn bparameter_rotation_value_set_round_trips_through_dxf_in_radians_and_clamps_a_typed_angle() {
    let (mut s, reference, _swing_in_block) = door_block();
    s.execute("bedit", &json!({ "name": "DOOR2" })).unwrap();
    let swing_in_editor = {
        let b = s.doc().unwrap();
        let l = b.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).unwrap();
        l.handle
    };
    s.execute(
        "bparameter",
        &json!({ "type": "rotation", "base": [0.0, 0.0], "end": [1.0, 0.0], "label": "Angle1", "minimum": 0.0, "maximum": 180.0, "increment": 90.0 }),
    )
    .unwrap();
    s.execute("bactiontool", &json!({ "type": "rotate", "handles": [swing_in_editor.hex()] })).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();

    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let m = dynblock::dynamic_block(&reopened, "DOOR2").expect("the dynamic block survives the DXF round trip");
    let p = &m.parameters[0];
    let dynblock::ParameterKind::Rotation { values, .. } = &p.kind else { panic!("{p:?}") };
    assert_eq!((values.has_minimum(), values.has_maximum(), values.has_increment()), (true, true, true));
    // Stored in radians, not the 0/180/90 degrees given: 0 and PI, increment PI/2.
    assert!((values.minimum - 0.0).abs() < 1e-9, "{values:?}");
    assert!((values.maximum - std::f64::consts::PI).abs() < 1e-9, "{values:?}");
    assert!((values.increment - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{values:?}");

    // Typing 100 degrees snaps to the nearest 90-degree increment from 0, i.e. 90: the swing
    // line, (2,0)-(2,1) in block coordinates, rotates 90 degrees about the base point (0,0) to
    // (0,2)-(-1,2) (not the full 100 degrees the Properties palette was asked for).
    dynblock::set_property(&mut reopened, reference, "Angle1", "100").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("not a reference") };
    let b = reopened.block(&ins.block).unwrap();
    let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
    // The un-selected width line stays at (0,0)-(2,0); whichever copy isn't that is the rotated
    // swing line (both happen to end up horizontal after a 90-degree turn, so `a.y != b.y` can't
    // tell them apart here the way other tests in this file use it).
    let still = lines.iter().find(|l| (l.a.x, l.a.y, l.b.x, l.b.y) == (0.0, 0.0, 2.0, 0.0)).expect("the un-rotated width line's copy");
    let _ = still;
    let swing = lines.iter().find(|l| (l.a.x, l.a.y, l.b.x, l.b.y) != (0.0, 0.0, 2.0, 0.0)).expect("the rotated swing line's copy");
    assert!((swing.a.x - 0.0).abs() < 1e-9 && (swing.a.y - 2.0).abs() < 1e-9, "{swing:?}");
    assert!((swing.b.x - -1.0).abs() < 1e-9 && (swing.b.y - 2.0).abs() < 1e-9, "{swing:?}");
}
