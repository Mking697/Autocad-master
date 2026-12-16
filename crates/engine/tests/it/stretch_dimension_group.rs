//! Grip menu: "Stretch Dimension Group" moves an associative dimension's definition point
//! together with the object it is attached to (AutoCAD's dimension grip menu), instead of the
//! object being left behind (`grip.option` with `option: "stretchGroup"`).

use cadcraft_engine::Session;
use cadcraft_engine::doc::{EntityKind, Handle};
use cadcraft_geom::Vec2;
use serde_json::{Value, json};

fn h(v: &Value) -> Handle {
    Handle::parse_hex(v["handle"].as_str().unwrap()).unwrap()
}

fn line_start(s: &Session, h: Handle) -> Vec2 {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Line(l) => l.a.xy(),
        other => panic!("not a line: {other:?}"),
    }
}

fn dim_p13(s: &Session, h: Handle) -> Vec2 {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Dimension(d) => d.p13.xy(),
        other => panic!("not a dimension: {other:?}"),
    }
}

fn setup(s: &mut Session) -> (Handle, Handle) {
    s.execute("line", &json!({ "points": [[0.0, 0.0], [10.0, 0.0]] })).unwrap();
    let l = s.doc().unwrap().model.last().unwrap().handle;
    let d = h(&s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, -2] })).unwrap());
    (l, d)
}

#[test]
fn stretch_group_moves_the_associated_line_with_the_dimension() {
    let mut s = Session::new();
    let (l, d) = setup(&mut s);
    assert!((dim_p13(&s, d) - Vec2::ZERO).len() < 1e-9);

    // Grip index 0 is p13, associated with the line's start.
    s.execute("grip.option", &json!({ "handle": d.hex(), "index": 0, "option": "stretchGroup", "to": [-5.0, 0.0] })).unwrap();

    assert!((dim_p13(&s, d) - Vec2::new(-5.0, 0.0)).len() < 1e-9, "{:?}", dim_p13(&s, d));
    assert!((line_start(&s, l) - Vec2::new(-5.0, 0.0)).len() < 1e-9, "the line moved with it: {:?}", line_start(&s, l));
}

#[test]
fn plain_stretch_on_an_associative_point_leaves_the_line_where_it_was() {
    let mut s = Session::new();
    let (l, d) = setup(&mut s);

    // Without the group option, only the dimension's own grip moves; the line is untouched
    // (the association survives, but nothing forces the two back in sync until the line itself
    // changes again).
    s.execute("grip.move", &json!({ "handle": d.hex(), "index": 0, "to": [-5.0, 0.0] })).unwrap();

    assert!((line_start(&s, l) - Vec2::ZERO).len() < 1e-9, "the line never moved: {:?}", line_start(&s, l));
    assert!((dim_p13(&s, d) - Vec2::new(-5.0, 0.0)).len() < 1e-9, "the dimension's own grip moved: {:?}", dim_p13(&s, d));
}

#[test]
fn stretch_group_is_offered_only_on_an_associated_grip() {
    let mut s = Session::new();
    let (_, d) = setup(&mut s);
    let dm = match &s.doc().unwrap().entity(d).unwrap().kind {
        EntityKind::Dimension(d) => d.clone(),
        other => panic!("not a dimension: {other:?}"),
    };
    // p13 (index 0) and p14 (index 1) are both associated; the text grip (index 3+) never is.
    assert!(cadcraft_engine::grips::grip_actions(&EntityKind::Dimension(dm.clone()), 0).contains(&cadcraft_engine::grips::GripAction::StretchGroup));
    assert!(cadcraft_engine::grips::grip_actions(&EntityKind::Dimension(dm.clone()), 1).contains(&cadcraft_engine::grips::GripAction::StretchGroup));
    assert!(!cadcraft_engine::grips::grip_actions(&EntityKind::Dimension(dm), 4).contains(&cadcraft_engine::grips::GripAction::StretchGroup));
}
