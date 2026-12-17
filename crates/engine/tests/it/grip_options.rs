//! Hot-grip options, typed at the command line as AutoCAD's grip modes take them: Base point,
//! Copy, Undo, Reference and eXit; Enter cycles the modes; several grips can be hot at once.
//! A whole grip edit, copies included, is one undo step.

use cadcraft_engine::Input;
use cadcraft_engine::Session;
use cadcraft_engine::doc::{EntityKind, Handle};
use cadcraft_engine::geom::Vec2;
use serde_json::json;

fn line(s: &mut Session, a: [f64; 2], b: [f64; 2]) -> Handle {
    let r = s.execute("line", &json!({ "points": [a, b] })).unwrap();
    Handle::parse_hex(r["handles"][0].as_str().unwrap()).unwrap()
}

fn lines(s: &Session) -> Vec<(Vec2, Vec2)> {
    let d = s.doc().unwrap();
    d.model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.xy(), l.b.xy())),
            _ => None,
        })
        .collect()
}

fn ends(s: &Session, h: Handle) -> (Vec2, Vec2) {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Line(l) => (l.a.xy(), l.b.xy()),
        k => panic!("not a line: {k:?}"),
    }
}

fn near(p: Vec2, x: f64, y: f64) -> bool {
    p.near(Vec2::new(x, y), 1e-9)
}

fn grip_index(s: &Session, h: Handle, x: f64, y: f64) -> usize {
    s.grips_of(h).unwrap().iter().position(|g| near(*g, x, y)).unwrap()
}

fn typed(s: &mut Session, inputs: &[&str]) {
    for t in inputs {
        s.cmdline(t).unwrap();
    }
}

#[test]
fn base_point_copy_and_undo_make_one_undo_step() {
    let mut s = Session::new();
    let a = line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![a]);
    let undo = s.state().unwrap().undo.len();
    s.start_grip_edit(&[(a, grip_index(&s, a, 10.0, 0.0))]).unwrap();
    assert!(s.prompt_text().contains("** STRETCH ** Specify stretch point or [Base point/Copy/Undo/Lengthen/eXit]"), "{}", s.prompt_text());

    // Base point 0,0, then Copy: each point stretches a new copy by (point - base).
    typed(&mut s, &["B", "0,0", "C", "5,5", "0,5", "0,9"]);
    assert_eq!(lines(&s).len(), 4, "the original and three copies");
    // Undo takes back the last copy only.
    typed(&mut s, &["U"]);
    assert_eq!(lines(&s).len(), 3);
    assert!(s.running.is_some(), "Copy mode carries on");
    // Enter after copies ends the edit.
    typed(&mut s, &[""]);
    assert!(s.running.is_none());
    let ls = lines(&s);
    assert!(near(ends(&s, a).1, 10.0, 0.0), "the original stays");
    assert!(ls.iter().any(|(p, q)| near(*p, 0.0, 0.0) && near(*q, 15.0, 5.0)), "{ls:?}");
    assert!(ls.iter().any(|(p, q)| near(*p, 0.0, 0.0) && near(*q, 10.0, 5.0)), "{ls:?}");
    assert_eq!(s.state().unwrap().undo.len(), undo + 1, "one undo step for the whole edit");
    s.undo().unwrap();
    assert_eq!(lines(&s).len(), 1);
}

#[test]
fn enter_cycles_the_modes_and_typed_values_apply() {
    let mut s = Session::new();
    let a = line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![a]);
    s.start_grip_edit(&[(a, 0)]).unwrap();
    typed(&mut s, &[""]);
    assert!(s.prompt_text().contains("** MOVE **"), "{}", s.prompt_text());
    typed(&mut s, &[""]);
    assert!(s.prompt_text().contains("** ROTATE ** Specify rotation angle or [Base point/Copy/Undo/Reference/eXit]"), "{}", s.prompt_text());
    // A typed angle rotates about the grip; without Copy the edit ends.
    typed(&mut s, &["90"]);
    assert!(s.running.is_none());
    let (p, q) = ends(&s, a);
    assert!(near(p, 0.0, 0.0) && near(q, 0.0, 10.0), "{p:?} {q:?}");

    // SCALE takes a typed factor; MIRROR a second point; after MIRROR comes STRETCH again.
    s.start_grip_edit(&[(a, 0)]).unwrap();
    typed(&mut s, &["", "", "", "2"]);
    assert!(near(ends(&s, a).1, 0.0, 20.0), "{:?}", ends(&s, a));
    s.start_grip_edit(&[(a, 0)]).unwrap();
    typed(&mut s, &["", "", "", ""]);
    assert!(s.prompt_text().contains("** MIRROR ** Specify second point"), "{}", s.prompt_text());
    typed(&mut s, &[""]);
    assert!(s.prompt_text().contains("** STRETCH **"), "{}", s.prompt_text());
    // eXit leaves the objects as they are.
    typed(&mut s, &["X"]);
    assert!(s.running.is_none());
    assert!(near(ends(&s, a).1, 0.0, 20.0));
}

#[test]
fn reference_rotate_and_scale() {
    let mut s = Session::new();
    let a = line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![a]);
    // ROTATE Reference: from 45° to 90° turns by 45°.
    s.start_grip_edit(&[(a, 0)]).unwrap();
    typed(&mut s, &["", "", "R", "45", "90"]);
    let q = ends(&s, a).1;
    let r = std::f64::consts::FRAC_1_SQRT_2 * 10.0;
    assert!(near(q, r, r), "{q:?}");

    // SCALE Reference with two points: reference length 5 (two points), new length 10.
    let b = line(&mut s, [0.0, 0.0], [4.0, 0.0]);
    s.set_selection(vec![b]);
    s.start_grip_edit(&[(b, 0)]).unwrap();
    typed(&mut s, &["", "", "", "R", "0,0", "5,0", "10"]);
    assert!(near(ends(&s, b).1, 8.0, 0.0), "{:?}", ends(&s, b));
    assert!(s.running.is_none());
}

#[test]
fn move_with_base_point_and_copy_on_the_selection() {
    let mut s = Session::new();
    let a = line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    let b = line(&mut s, [0.0, 5.0], [10.0, 5.0]);
    s.set_selection(vec![a, b]);
    s.start_grip_edit(&[(a, 0)]).unwrap();
    // MOVE, Copy: both selected lines are copied by each displacement.
    typed(&mut s, &["", "C", "0,20", "0,40", "X"]);
    assert!(s.running.is_none());
    assert_eq!(lines(&s).len(), 6);
    assert!(near(ends(&s, a).0, 0.0, 0.0), "the originals stay");
}

#[test]
fn several_hot_grips_stretch_together() {
    let mut s = Session::new();
    s.execute("pline", &json!({ "vertices": [[0, 0], [10, 0], [10, 10], [0, 10]], "closed": true })).unwrap();
    let h = s.doc().unwrap().model.iter().last().unwrap().handle;
    s.set_selection(vec![h]);
    let (i, j) = (grip_index(&s, h, 10.0, 0.0), grip_index(&s, h, 10.0, 10.0));
    s.start_grip_edit(&[(h, i), (h, j)]).unwrap();
    typed(&mut s, &["15,0"]);
    assert!(s.running.is_none());
    let g = s.grips_of(h).unwrap();
    assert!(g.iter().any(|p| near(*p, 15.0, 0.0)) && g.iter().any(|p| near(*p, 15.0, 10.0)), "{g:?}");

    // Typed: GRIP, pick the hot grips, Enter, then the stretch point.
    typed(&mut s, &["GRIP", "0,0", "0,10", "", "-5,0"]);
    assert!(s.running.is_none());
    let g = s.grips_of(h).unwrap();
    assert!(g.iter().any(|p| near(*p, -5.0, 0.0)) && g.iter().any(|p| near(*p, -5.0, 10.0)), "{g:?}");

    // JSON: grip.stretch with several grips.
    let (i, j) = (grip_index(&s, h, 15.0, 0.0), grip_index(&s, h, 15.0, 10.0));
    s.execute("grip.stretch", &json!({ "grips": [[h.hex(), i], [h.hex(), j]], "delta": [5, 0] })).unwrap();
    let g = s.grips_of(h).unwrap();
    assert!(g.iter().any(|p| near(*p, 20.0, 0.0)) && g.iter().any(|p| near(*p, 20.0, 10.0)), "{g:?}");
}

#[test]
fn bad_grips_are_errors_not_panics() {
    let mut s = Session::new();
    let a = line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![a]);
    assert!(s.start_grip_edit(&[]).is_err());
    assert!(s.start_grip_edit(&[(a, 99)]).is_err());
    assert!(s.start_grip_edit(&[(Handle(0xFFFF), 0)]).is_err());
    for p in [
        json!({ "grips": "x" }),
        json!({ "grips": [] , "delta": [1, 0] }),
        json!({ "grips": [[a.hex()]], "delta": [1, 0] }),
        json!({ "grips": [[a.hex(), -1]], "delta": [1, 0] }),
        json!({ "grips": [[a.hex(), 0]], "delta": [f64::MAX, 0] }),
        json!({ "grips": [[a.hex(), 0]] }),
    ] {
        let _ = s.execute("grip.stretch", &p);
    }
    assert!(s.execute("grip", &json!({})).is_err());
    // Typed GRIP away from any grip re-prompts; nonsense at the mode prompt too.
    typed(&mut s, &["GRIP", "50,50"]);
    assert!(s.running.is_some());
    typed(&mut s, &["10,0", "", "foo", "1e400,0"]);
    s.cancel();
    assert!(s.running.is_none());
    let (p, q) = ends(&s, a);
    assert!(p.is_finite() && q.is_finite());
}

// ---------------- multifunctional grips ----------------

fn pline(s: &mut Session, pts: &[[f64; 2]], closed: bool) -> Handle {
    s.execute("pline", &json!({ "vertices": pts, "closed": closed })).unwrap();
    s.doc().unwrap().model.iter().last().unwrap().handle
}

fn vertices(s: &Session, h: Handle) -> Vec<(Vec2, f64)> {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::LwPolyline(p) => p.vertices.iter().map(|v| (v.p, v.bulge)).collect(),
        k => panic!("not a polyline: {k:?}"),
    }
}

#[test]
fn polyline_vertex_options() {
    let mut s = Session::new();
    let h = pline(&mut s, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false);
    s.set_selection(vec![h]);
    let undo = s.state().unwrap().undo.len();
    s.start_grip_edit(&[(h, grip_index(&s, h, 10.0, 0.0))]).unwrap();
    assert!(s.prompt_text().contains("[Base point/Copy/Undo/Add vertex/Remove vertex/eXit]"), "{}", s.prompt_text());
    // Add vertex after the hot vertex.
    typed(&mut s, &["A"]);
    assert!(s.prompt_text().contains("** ADD VERTEX ** Specify new vertex point"), "{}", s.prompt_text());
    typed(&mut s, &["15,5"]);
    assert!(s.running.is_none());
    let v: Vec<Vec2> = vertices(&s, h).into_iter().map(|v| v.0).collect();
    assert_eq!(v.len(), 4);
    assert!(near(v[2], 15.0, 5.0), "{v:?}");
    assert_eq!(s.state().unwrap().undo.len(), undo + 1);

    // Remove vertex acts at once.
    s.start_grip_edit(&[(h, grip_index(&s, h, 15.0, 5.0))]).unwrap();
    typed(&mut s, &["R"]);
    assert!(s.running.is_none());
    assert_eq!(vertices(&s, h).len(), 3);

    // Add vertex from a segment midpoint: the new vertex goes on that segment.
    s.start_grip_edit(&[(h, grip_index(&s, h, 5.0, 0.0))]).unwrap();
    typed(&mut s, &["A", "5,-3"]);
    let v: Vec<Vec2> = vertices(&s, h).into_iter().map(|v| v.0).collect();
    assert!(v.len() == 4 && near(v[1], 5.0, -3.0), "{v:?}");

    // Enter at an option prompt goes back to STRETCH.
    s.start_grip_edit(&[(h, 0)]).unwrap();
    typed(&mut s, &["A", ""]);
    assert!(s.prompt_text().contains("** STRETCH **"), "{}", s.prompt_text());
    typed(&mut s, &["X"]);
    assert_eq!(vertices(&s, h).len(), 4);
}

#[test]
fn polyline_segment_converts_to_arc_and_back() {
    let mut s = Session::new();
    let h = pline(&mut s, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false);
    s.set_selection(vec![h]);
    let mid = grip_index(&s, h, 5.0, 0.0);
    s.start_grip_edit(&[(h, mid)]).unwrap();
    assert!(s.prompt_text().contains("Add vertex/conVert to arc/eXit"), "{}", s.prompt_text());
    typed(&mut s, &["V", "5,3"]);
    let b = vertices(&s, h)[0].1;
    assert!(b.abs() > 0.1, "an arc segment: bulge {b}");
    // The arc's midpoint grip now offers Convert to Line.
    let g = s.grips_of(h).unwrap();
    assert!(near(g[mid], 5.0, 3.0), "{g:?}");
    s.start_grip_edit(&[(h, mid)]).unwrap();
    assert!(s.prompt_text().contains("conVert to line"), "{}", s.prompt_text());
    typed(&mut s, &["V"]);
    assert!(s.running.is_none());
    assert_eq!(vertices(&s, h)[0].1, 0.0);
}

#[test]
fn line_and_arc_lengthen_and_radius() {
    let mut s = Session::new();
    let a = line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![a]);
    s.start_grip_edit(&[(a, 2)]).unwrap();
    assert!(s.prompt_text().contains("Undo/Lengthen/eXit"), "{}", s.prompt_text());
    // A picked point is projected onto the line.
    typed(&mut s, &["L", "15,3"]);
    assert!(near(ends(&s, a).1, 15.0, 0.0), "{:?}", ends(&s, a));
    // A typed value is the change in length; from the start grip.
    s.start_grip_edit(&[(a, 0)]).unwrap();
    typed(&mut s, &["L", "-5"]);
    assert!(near(ends(&s, a).0, 5.0, 0.0), "{:?}", ends(&s, a));
    // Shortening past the other end is refused (re-prompts).
    s.start_grip_edit(&[(a, 2)]).unwrap();
    typed(&mut s, &["L", "-50"]);
    assert!(s.running.is_some());
    s.cancel();
    assert!(near(ends(&s, a).1, 15.0, 0.0));

    // Arc: Radius from the midpoint grip, Lengthen from an end grip.
    s.execute("arc", &json!({ "center": [0, 0], "radius": 5, "start": 0, "end": 90 })).unwrap();
    let arc = s.doc().unwrap().model.iter().last().unwrap().handle;
    s.set_selection(vec![arc]);
    s.start_grip_edit(&[(arc, 1)]).unwrap();
    assert!(s.prompt_text().contains("Undo/Radius/eXit"), "{}", s.prompt_text());
    typed(&mut s, &["R", "8"]);
    s.start_grip_edit(&[(arc, 2)]).unwrap();
    typed(&mut s, &["L", "-1,0.0001"]);
    match &s.doc().unwrap().entity(arc).unwrap().kind {
        EntityKind::Arc(k) => {
            assert!((k.radius - 8.0).abs() < 1e-9, "{k:?}");
            assert!((k.end.to_degrees() - 180.0).abs() < 0.01, "{k:?}");
        }
        k => panic!("{k:?}"),
    }
}

#[test]
fn dimension_extension_grip_flip_arrow() {
    let mut s = Session::new();
    let r = s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [10, 0], "at": [0, -5] })).unwrap();
    let dm = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    s.set_selection(vec![dm]);
    let flip1 = |s: &Session| match &s.doc().unwrap().entity(dm).unwrap().kind {
        EntityKind::Dimension(d) => (d.marks.flip1, d.marks.flip2),
        k => panic!("not a dimension: {k:?}"),
    };
    assert_eq!(flip1(&s), (false, false));
    // Grip 0 is the first extension origin (p13): only Flip Arrow besides Stretch.
    s.start_grip_edit(&[(dm, 0)]).unwrap();
    assert!(s.prompt_text().contains("Undo/Flip arrow/COntinue dimension/BAseline dimension/eXit"), "{}", s.prompt_text());
    typed(&mut s, &["F"]);
    assert!(s.running.is_none(), "Flip Arrow acts at once");
    assert_eq!(flip1(&s), (true, false));
    // Toggling again flips it back; grip 1 (p14) flips the other end independently.
    s.start_grip_edit(&[(dm, 0)]).unwrap();
    typed(&mut s, &["F"]);
    assert_eq!(flip1(&s), (false, false));
    s.start_grip_edit(&[(dm, 1)]).unwrap();
    typed(&mut s, &["F"]);
    assert_eq!(flip1(&s), (false, true));
    // Neither grip 2 (the dimension line point) nor grip 3 (text) offers Flip Arrow.
    s.start_grip_edit(&[(dm, 2)]).unwrap();
    assert!(!s.prompt_text().contains("Flip"), "{}", s.prompt_text());
    s.cancel();
}

/// A linear dimension's grip offers Continue Dimension/Baseline Dimension (AutoCAD's own
/// dimension grip menu, `GripAction::ChainContinue`/`ChainBaseline`): choosing one adds a brand
/// new dimension continuing (or offset, for baseline) from this one, leaving the original
/// untouched — the same per-point math DIMCONTINUE/DIMBASELINE use, reached directly from the
/// grip instead of a separate command. Ctrl-cycling to it mid-drag (not just picking it from the
/// hover/right-click menu beforehand) reaches the exact same result.
#[test]
fn dimension_grip_continue_and_baseline_dimension() {
    let mut s = Session::new();
    let r = s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [10, 0], "at": [0, -5] })).unwrap();
    let dm = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    s.set_selection(vec![dm]);

    // Picking it like a menu click would (typing its keyword at the mode prompt).
    s.start_grip_edit(&[(dm, 1)]).unwrap();
    typed(&mut s, &["CO", "20,0"]);
    assert!(s.running.is_none(), "the grip edit ends once the new dimension is added");
    let count = |s: &Session| s.doc().unwrap().model.iter().filter(|e| matches!(e.kind, EntityKind::Dimension(_))).count();
    assert_eq!(count(&s), 2, "a new dimension was added, the original untouched");
    let EntityKind::Dimension(orig) = s.doc().unwrap().entity(dm).unwrap().kind.clone() else { panic!() };
    assert!(near(orig.p14.xy(), 10.0, 0.0), "the original dimension's own geometry is unchanged: {orig:?}");
    let added_h = s.last_dim.expect("chain_from_grip sets last_dim to the new dimension");
    assert_ne!(added_h, dm, "a genuinely new entity, not the original rewritten");
    let EntityKind::Dimension(added) = s.doc().unwrap().entity(added_h).unwrap().kind.clone() else { panic!() };
    assert!(near(added.p13.xy(), 10.0, 0.0), "continues from the original's second origin: {added:?}");
    assert!(near(added.p14.xy(), 20.0, 0.0), "{added:?}");

    // Ctrl-cycling (Stretch -> Flip arrow -> Continue Dimension) reaches the same option without
    // ever opening a menu, exactly like AutoCAD's own Ctrl-cycle during an active drag.
    s.start_grip_edit(&[(dm, 1)]).unwrap();
    s.grip_ctrl_cycle().unwrap();
    assert!(s.prompt_text().contains("** FLIP ARROW **"), "{}", s.prompt_text());
    s.grip_ctrl_cycle().unwrap();
    assert!(s.prompt_text().contains("** CONTINUE DIMENSION **"), "{}", s.prompt_text());
    s.input(Input::Point(Vec2::new(30.0, 0.0))).unwrap();
    assert_eq!(count(&s), 3, "Ctrl-cycling to Continue Dimension then picking a point added a third");

    // Baseline offsets the new dimension's own line instead of continuing along the original's.
    s.start_grip_edit(&[(dm, 1)]).unwrap();
    typed(&mut s, &["BA", "20,0"]);
    let baseline_h = s.last_dim.expect("chain_from_grip sets last_dim to the new dimension");
    let EntityKind::Dimension(baseline) = s.doc().unwrap().entity(baseline_h).unwrap().kind.clone() else { panic!() };
    assert!(!near(baseline.defpt.xy(), orig.defpt.xy().x, orig.defpt.xy().y), "baseline offsets the dimension line: {baseline:?}");
}

#[test]
fn grip_option_json_form() {
    let mut s = Session::new();
    let h = pline(&mut s, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false);
    s.execute("grip.option", &json!({ "handle": h.hex(), "index": 0, "option": "addVertex", "to": [-5, 0] })).unwrap();
    assert_eq!(vertices(&s, h).len(), 4);
    s.execute("grip.option", &json!({ "handle": h.hex(), "index": 0, "option": "removeVertex" })).unwrap();
    assert_eq!(vertices(&s, h).len(), 3);
    // Options that don't apply, unknown options and hostile values are errors, not panics.
    for p in [
        json!({ "handle": h.hex(), "index": 0, "option": "radius", "value": 3 }),
        json!({ "handle": h.hex(), "index": 0, "option": "explode" }),
        json!({ "handle": h.hex(), "index": 99, "option": "addVertex", "to": [1, 1] }),
        json!({ "handle": h.hex(), "index": 1, "option": "toArc", "to": [1e308, 1e308] }),
        json!({ "handle": h.hex(), "index": 1, "option": "toArc" }),
        json!({ "index": 1, "option": "toLine" }),
    ] {
        assert!(s.execute("grip.option", &p).is_err(), "{p}");
    }
}

// ---------------- U5: hover/Ctrl-cycle multifunctional grips (text, mleader, hatch, radial dim) ----------------

#[test]
fn radius_dimension_arrow_grip_flip_arrow() {
    let mut s = Session::new();
    let r = s.execute("dimradius", &json!({ "center": [0.0, 0.0], "point": [5.0, 0.0] })).unwrap();
    let dm = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    s.set_selection(vec![dm]);
    let flip1 = |s: &Session| match &s.doc().unwrap().entity(dm).unwrap().kind {
        EntityKind::Dimension(d) => d.marks.flip1,
        k => panic!("not a dimension: {k:?}"),
    };
    assert!(!flip1(&s));
    // Grip 2 (defpt, the arrowhead end) offers only Flip Arrow besides Stretch.
    s.start_grip_edit(&[(dm, 2)]).unwrap();
    assert!(s.prompt_text().contains("Flip arrow"), "{}", s.prompt_text());
    typed(&mut s, &["F"]);
    assert!(s.running.is_none(), "Flip Arrow acts at once");
    assert!(flip1(&s));
    // Toggles back.
    s.start_grip_edit(&[(dm, 2)]).unwrap();
    typed(&mut s, &["F"]);
    assert!(!flip1(&s));
}

#[test]
fn text_grip_cycles_justification_in_place() {
    let mut s = Session::new();
    let r = s.execute("text", &json!({ "at": [3.0, 4.0], "text": "hi", "height": 1.0 })).unwrap();
    let h = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    s.set_selection(vec![h]);
    let anchor = |s: &Session| match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Text(t) => (t.justify_point(), t.halign, t.valign),
        k => panic!("not text: {k:?}"),
    };
    let (p0, h0, v0) = anchor(&s);
    assert!(near(p0, 3.0, 4.0));
    s.start_grip_edit(&[(h, 0)]).unwrap();
    assert!(s.prompt_text().contains("Justify"), "{}", s.prompt_text());
    typed(&mut s, &["J"]);
    assert!(s.running.is_none(), "Justify acts at once");
    let (p1, h1, v1) = anchor(&s);
    assert!(near(p1, 3.0, 4.0), "the anchor stays where it was: {p1:?}");
    assert!((h1, v1) != (h0, v0), "the justification changed");
    // Cycling four times (Left/Center/Right/Middle) returns to the start.
    for _ in 0..3 {
        s.start_grip_edit(&[(h, 0)]).unwrap();
        typed(&mut s, &["J"]);
    }
    assert_eq!(anchor(&s), (p0, h0, v0));
}

#[test]
fn mleader_landing_grip_add_and_remove_leader() {
    let mut s = Session::new();
    let r = s.execute("mleader", &json!({ "points": [[0.0, 0.0], [5.0, 2.0]], "text": "note" })).unwrap();
    let h = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    let leaders = |s: &Session| match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::MLeader(m) => m.leaders.len(),
        k => panic!("not a multileader: {k:?}"),
    };
    assert_eq!(leaders(&s), 1);
    s.set_selection(vec![h]);
    // The landing grip is the last one (every leader vertex, then the landing); it shifts after
    // Add Leader pushes a new leader vertex in front of it, so it is recomputed each time.
    let landing = s.grips_of(h).unwrap().len() - 1;
    s.start_grip_edit(&[(h, landing)]).unwrap();
    assert!(s.prompt_text().contains("Add leader"), "{}", s.prompt_text());
    typed(&mut s, &["A", "-5,2"]);
    assert!(s.running.is_none());
    assert_eq!(leaders(&s), 2);
    // With two leaders, Remove leader is offered and drops the one nearest the picked point.
    let landing = s.grips_of(h).unwrap().len() - 1;
    s.start_grip_edit(&[(h, landing)]).unwrap();
    assert!(s.prompt_text().contains("Remove leader"), "{}", s.prompt_text());
    typed(&mut s, &["R", "-5,2"]);
    assert!(s.running.is_none());
    assert_eq!(leaders(&s), 1);
}

#[test]
fn hatch_control_grip_origin_angle_and_scale() {
    let mut s = Session::new();
    pline(&mut s, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], true);
    let r = s.execute("hatch", &json!({ "points": [[5.0, 5.0]], "pattern": "ANSI31" })).unwrap();
    let h = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    s.set_selection(vec![h]);
    s.start_grip_edit(&[(h, 0)]).unwrap();
    assert!(s.prompt_text().contains("Origin point"), "{}", s.prompt_text());
    assert!(s.prompt_text().contains("Hatch Angle"), "{}", s.prompt_text());
    assert!(s.prompt_text().contains("Hatch Scale"), "{}", s.prompt_text());
    typed(&mut s, &["O", "1,1"]);
    assert!(s.running.is_none());
    let hatch = |s: &Session| match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Hatch(ht) => ht.clone(),
        k => panic!("not a hatch: {k:?}"),
    };
    assert!(near(hatch(&s).origin, 1.0, 1.0));
    s.start_grip_edit(&[(h, 0)]).unwrap();
    typed(&mut s, &["HA", "45"]);
    assert!((hatch(&s).angle.to_degrees() - 45.0).abs() < 1e-6, "{}", hatch(&s).angle.to_degrees());
    s.start_grip_edit(&[(h, 0)]).unwrap();
    typed(&mut s, &["HS", "2.5"]);
    assert!((hatch(&s).scale - 2.5).abs() < 1e-9, "{}", hatch(&s).scale);
}

#[test]
fn ctrl_cycle_steps_stretch_then_each_option_then_wraps() {
    let mut s = Session::new();
    let h = pline(&mut s, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false);
    s.set_selection(vec![h]);
    // The grip at (10,0) is a vertex with two options besides Stretch: Add/Remove vertex.
    let vtx = grip_index(&s, h, 10.0, 0.0);
    s.start_grip_edit(&[(h, vtx)]).unwrap();
    assert!(s.prompt_text().contains("** STRETCH **"), "{}", s.prompt_text());
    s.grip_ctrl_cycle().unwrap();
    assert!(s.prompt_text().contains("** ADD VERTEX **"), "{}", s.prompt_text());
    s.grip_ctrl_cycle().unwrap();
    assert!(s.prompt_text().contains("** REMOVE VERTEX **"), "{}", s.prompt_text());
    // One more Ctrl press wraps back to plain Stretch, same as the right-click menu's own list.
    s.grip_ctrl_cycle().unwrap();
    assert!(s.prompt_text().contains("** STRETCH **"), "wraps back to Stretch: {}", s.prompt_text());
    // Committing the currently-cycled option (Add Vertex) works exactly as choosing it would.
    s.grip_ctrl_cycle().unwrap();
    typed(&mut s, &["15,5"]);
    assert!(s.running.is_none());
    assert_eq!(vertices(&s, h).len(), 4);
    // Ctrl-cycle with no grip edit running (or some other command) is a harmless no-op.
    s.grip_ctrl_cycle().unwrap();
    s.cmdline("line").unwrap();
    s.grip_ctrl_cycle().unwrap();
    assert!(s.running.is_some(), "the unrelated command keeps running");
    s.cancel();
}
