use cadcraft_doc::{EntityKind, Handle, Space};
use cadcraft_geom::{Arc, Polyline, Vec2};
use serde_json::{Value, json};

use crate::Session;

fn last(s: &Session) -> EntityKind {
    s.doc().unwrap().model.last().unwrap().kind.clone()
}

fn kind(s: &Session, h: &str) -> EntityKind {
    s.doc().unwrap().entity(Handle::parse_hex(h).unwrap()).unwrap().kind.clone()
}

fn h(r: &Value) -> String {
    r["handle"].as_str().or_else(|| r["handles"][0].as_str()).unwrap().to_string()
}

fn near(a: Vec2, x: f64, y: f64) -> bool {
    a.near(Vec2::new(x, y), 1e-6)
}

fn pline(s: &mut Session, pts: Value, closed: bool) -> String {
    h(&s.execute("pline", &json!({"vertices": pts, "closed": closed})).unwrap())
}

fn poly(k: &EntityKind) -> cadcraft_doc::LwPolyline {
    match k {
        EntityKind::LwPolyline(p) => p.clone(),
        k => panic!("not a polyline: {k:?}"),
    }
}

fn spline(k: &EntityKind) -> cadcraft_geom::Spline {
    match k {
        EntityKind::Spline(s) => s.clone(),
        k => panic!("not a spline: {k:?}"),
    }
}

fn arc_of(k: &EntityKind) -> Arc {
    match k {
        EntityKind::Arc(a) => Arc::new(a.center.xy(), a.radius, a.start, a.end),
        k => panic!("not an arc: {k:?}"),
    }
}

// ---------------- PEDIT ----------------

#[test]
fn pedit_json_options() {
    let mut s = Session::new();
    let p = pline(&mut s, json!([[0, 0], [10, 0], [10, 10], [0, 10]]), false);
    s.execute("pedit", &json!({"handle": p, "option": "close"})).unwrap();
    assert!(poly(&kind(&s, &p)).closed);
    s.execute("pedit", &json!({"handle": p, "option": "open"})).unwrap();
    assert!(!poly(&kind(&s, &p)).closed);
    s.execute("pedit", &json!({"handle": p, "option": "width", "width": 0.5})).unwrap();
    assert_eq!(poly(&kind(&s, &p)).const_width, 0.5);
    s.execute("pedit", &json!({"handle": p, "option": "fit"})).unwrap();
    let f = poly(&kind(&s, &p));
    assert_eq!(f.vertices.len(), 7);
    assert!(f.vertices.iter().take(6).all(|v| v.bulge.abs() > 1e-6), "fit curve is all arcs");
    // Tangent continuity at an original vertex.
    let segs = Polyline { vertices: f.vertices.clone(), closed: false }.segments();
    assert!(segs[1].tangent(1.0).near(segs[2].tangent(0.0), 1e-6));
    assert!(near(f.vertices[2].p, 10.0, 0.0), "original vertices are kept");
    s.execute("pedit", &json!({"handle": p, "option": "decurve"})).unwrap();
    assert!(poly(&kind(&s, &p)).vertices.iter().all(|v| v.bulge == 0.0));
    let q = pline(&mut s, json!([[0, 20], [10, 20], [10, 30], [0, 30]]), false);
    s.execute("pedit", &json!({"handle": q, "option": "spline"})).unwrap();
    let sp = poly(&kind(&s, &q));
    assert_eq!(sp.vertices.len(), 25);
    assert!(near(sp.vertices[0].p, 0.0, 20.0) && near(sp.vertices[24].p, 0.0, 30.0));
    s.execute("pedit", &json!({"handle": q, "option": "reverse"})).unwrap();
    assert!(near(poly(&kind(&s, &q)).vertices[0].p, 0.0, 30.0));
    s.execute("pedit", &json!({"handle": q, "option": "ltypegen"})).unwrap();
    assert!(poly(&kind(&s, &q)).plinegen);
    // Vertex editing.
    let r = pline(&mut s, json!([[0, 50], [5, 50], [10, 50]]), false);
    s.execute("pedit", &json!({"handle": r, "option": "vertex", "action": "move", "index": 1, "to": [5, 55]})).unwrap();
    assert!(near(poly(&kind(&s, &r)).vertices[1].p, 5.0, 55.0));
    s.execute("pedit", &json!({"handle": r, "option": "vertex", "action": "insert", "index": 0, "to": [2, 52]})).unwrap();
    assert_eq!(poly(&kind(&s, &r)).vertices.len(), 4);
    s.execute("pedit", &json!({"handle": r, "option": "vertex", "action": "width", "index": 0, "startWidth": 1, "endWidth": 0})).unwrap();
    assert_eq!(poly(&kind(&s, &r)).vertices[0].start_width, 1.0);
    assert!(s.execute("pedit", &json!({"handle": r, "option": "vertex", "index": 99, "to": [0, 0]})).is_err());
    assert!(s.execute("pedit", &json!({"handle": r, "option": "bogus"})).is_err());
    // A line is converted, then joined with a touching arc and polyline.
    let l = h(&s.execute("line", &json!({"points": [[0, 100], [10, 100]]})).unwrap());
    let a = h(&s.execute("arc", &json!({"center": [10, 105], "radius": 5, "start": -90, "end": 90})).unwrap());
    let far = h(&s.execute("line", &json!({"points": [[50, 50], [60, 60]]})).unwrap());
    let tail = pline(&mut s, json!([[10, 110], [0, 110]]), false);
    let r = s.execute("pedit", &json!({"handle": l, "option": "join", "handles2": [a, tail, far]})).unwrap();
    assert_eq!(r["joined"], 2);
    let j = poly(&kind(&s, &l));
    assert_eq!(j.vertices.len(), 4);
    assert!(j.vertices[1].bulge > 0.9);
    assert!(s.doc().unwrap().entity(Handle::parse_hex(&far).unwrap()).is_some(), "unconnected objects stay");
    let c = h(&s.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap());
    assert!(s.execute("pedit", &json!({"handle": c, "option": "close"})).is_err());
}

#[test]
fn join_keeps_selected_objects_outside_the_chain() {
    let mut s = Session::new();
    let a = h(&s.execute("line", &json!({"points": [[0, 0], [5, 0]]})).unwrap());
    let b = h(&s.execute("line", &json!({"points": [[5, 0], [5, 5]]})).unwrap());
    let far = h(&s.execute("line", &json!({"points": [[50, 50], [60, 60]]})).unwrap());
    let c = h(&s.execute("circle", &json!({"center": [50, 50], "radius": 2})).unwrap());
    let r = s.execute("join", &json!({"handles": [a, b, far, c]})).unwrap();
    let joined = r["handle"].as_str().unwrap().to_string();
    assert_eq!(poly(&kind(&s, &joined)).vertices.len(), 3);
    let d = s.doc().unwrap();
    assert!(d.entity(Handle::parse_hex(&a).unwrap()).is_none());
    assert!(d.entity(Handle::parse_hex(&b).unwrap()).is_none());
    assert!(d.entity(Handle::parse_hex(&far).unwrap()).is_some(), "unconnected line stays");
    assert!(d.entity(Handle::parse_hex(&c).unwrap()).is_some(), "unrelated circle stays");
}

#[test]
fn pedit_command_line() {
    let mut s = Session::new();
    pline(&mut s, json!([[0, 0], [10, 0], [10, 10]]), false);
    s.cmdline("pedit 5,0 c").unwrap();
    assert!(poly(&last(&s)).closed);
    s.cmdline("w 0.25").unwrap();
    s.cmdline("f").unwrap();
    assert!(poly(&last(&s)).vertices.len() > 3);
    s.cmdline("d").unwrap();
    assert_eq!(poly(&last(&s)).vertices.len(), 3, "decurve restores the frame");
    s.cmdline("u").unwrap();
    assert!(poly(&last(&s)).vertices.len() > 3, "undo the decurve");
    s.cmdline("u u").unwrap();
    s.cmdline("o").unwrap();
    assert!(!poly(&last(&s)).closed);
    s.cmdline("e n m 10,-5 x").unwrap();
    assert!(near(poly(&last(&s)).vertices[1].p, 10.0, -5.0));
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert_eq!(s.state().unwrap().undo.len(), 2, "one undo step for the PEDIT session");
    // Line conversion and join.
    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], [5, 0]]})).unwrap();
    s.execute("line", &json!({"points": [[5, 0], [5, 5]]})).unwrap();
    s.cmdline("pedit 2,0 y j 5,3").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(s.doc().unwrap().model.len(), 1);
    assert_eq!(poly(&last(&s)).vertices.len(), 3);
}

// ---------------- SPLINEDIT ----------------

#[test]
fn splinedit_json_and_command_line() {
    let mut s = Session::new();
    let sp = h(&s.execute("spline", &json!({"fit": [[0, 0], [2, 2], [4, 0], [6, 2]]})).unwrap());
    s.execute("splinedit", &json!({"handle": sp, "option": "close"})).unwrap();
    assert!(matches!(kind(&s, &sp), EntityKind::Spline(x) if x.closed && x.is_periodic() && x.fit.len() == 4));
    s.execute("splinedit", &json!({"handle": sp, "option": "open"})).unwrap();
    assert!(matches!(kind(&s, &sp), EntityKind::Spline(x) if !x.closed && x.fit.len() == 4));
    s.execute("splinedit", &json!({"handle": sp, "option": "reverse"})).unwrap();
    assert!(matches!(kind(&s, &sp), EntityKind::Spline(x) if near(x.fit[0], 6.0, 2.0)));
    s.execute("splinedit", &json!({"handle": sp, "option": "move", "index": 0, "to": [7, 3]})).unwrap();
    assert!(matches!(kind(&s, &sp), EntityKind::Spline(x) if near(x.fit[0], 7.0, 3.0)));
    s.execute("splinedit", &json!({"handle": sp, "option": "refit", "fit": [[0, 0], [1, 1], [2, 0]]})).unwrap();
    assert!(matches!(kind(&s, &sp), EntityKind::Spline(x) if x.fit.len() == 3));
    s.execute("splinedit", &json!({"handle": sp, "option": "purge"})).unwrap();
    assert!(matches!(kind(&s, &sp), EntityKind::Spline(x) if x.fit.is_empty()));
    assert!(s.execute("splinedit", &json!({"handle": sp, "option": "refit"})).is_err());
    s.execute("splinedit", &json!({"handle": sp, "option": "move", "index": 1, "to": [1, 5]})).unwrap();
    s.execute("splinedit", &json!({"handle": sp, "option": "polyline", "precision": 4})).unwrap();
    assert!(matches!(kind(&s, &sp), EntityKind::LwPolyline(p) if p.vertices.len() > 4));
    assert!(s.execute("splinedit", &json!({"handle": sp, "option": "close"})).is_err());

    let mut s = Session::new();
    s.execute("spline", &json!({"control": [[0, 0], [2, 3], [4, 0], [6, 3]]})).unwrap();
    s.cmdline("splinedit 0,0 c").unwrap();
    assert!(matches!(last(&s), EntityKind::Spline(x) if x.closed));
    s.cmdline("o r u").unwrap();
    assert!(matches!(last(&s), EntityKind::Spline(x) if !x.closed && near(x.control[0], 0.0, 0.0)));
    s.cmdline("f p 4").unwrap();
    assert!(s.running.is_none());
    assert!(matches!(last(&s), EntityKind::LwPolyline(_)));
}

// ---------------- LENGTHEN ----------------

#[test]
fn lengthen_json() {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    assert_eq!(s.execute("lengthen", &json!({"handle": l})).unwrap()["length"], 10.0);
    s.execute("lengthen", &json!({"handle": l, "delta": 2})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if (x.b.x - 12.0).abs() < 1e-9));
    s.execute("lengthen", &json!({"handle": l, "delta": -2, "pick": [0, 0]})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if (x.a.x - 2.0).abs() < 1e-9));
    s.execute("lengthen", &json!({"handle": l, "percent": 50})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if (x.b.x - 7.0).abs() < 1e-9));
    s.execute("lengthen", &json!({"handle": l, "total": 3})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if (x.b.x - 5.0).abs() < 1e-9));
    s.execute("lengthen", &json!({"handle": l, "to": [9, 4]})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if (x.b.x - 9.0).abs() < 1e-9 && x.b.y == 0.0));
    assert!(s.execute("lengthen", &json!({"handle": l, "delta": -100})).is_err());
    assert!(s.execute("lengthen", &json!({"handle": l, "deltaAngle": 10})).is_err());
    let a = h(&s.execute("arc", &json!({"center": [0, 0], "radius": 1, "start": 0, "end": 90})).unwrap());
    s.execute("lengthen", &json!({"handle": a, "deltaAngle": 90})).unwrap();
    assert!((arc_of(&kind(&s, &a)).sweep() - std::f64::consts::PI).abs() < 1e-9);
    s.execute("lengthen", &json!({"handle": a, "totalAngle": 45, "pick": [1, 0]})).unwrap();
    let g = arc_of(&kind(&s, &a));
    assert!((g.sweep() - std::f64::consts::FRAC_PI_4).abs() < 1e-9 && near(g.end_point(), -1.0, 0.0));
    s.execute("lengthen", &json!({"handle": a, "total": std::f64::consts::FRAC_PI_2})).unwrap();
    assert!((arc_of(&kind(&s, &a)).sweep() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    assert!(s.execute("lengthen", &json!({"handle": a, "percent": 1000})).is_err());
    let p = pline(&mut s, json!([[0, 10], [5, 10], [5, 15]]), false);
    s.execute("lengthen", &json!({"handle": p, "delta": 5})).unwrap();
    assert!(near(poly(&kind(&s, &p)).vertices[2].p, 5.0, 20.0));
    s.execute("lengthen", &json!({"handle": p, "total": 20, "pick": [0, 10]})).unwrap();
    assert!(near(poly(&kind(&s, &p)).vertices[0].p, -5.0, 10.0));
}

#[test]
fn lengthen_keeps_elevation() {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    let a = h(&s.execute("arc", &json!({"center": [0, 0], "radius": 1, "start": 0, "end": 90})).unwrap());
    let doc = s.doc_mut().unwrap();
    doc.modify_entity(Handle::parse_hex(&l).unwrap(), |e| {
        if let EntityKind::Line(x) = &mut e.kind {
            x.a.z = 5.0;
            x.b.z = 5.0;
        }
    })
    .unwrap();
    doc.modify_entity(Handle::parse_hex(&a).unwrap(), |e| {
        if let EntityKind::Arc(x) = &mut e.kind {
            x.center.z = 3.0;
        }
    })
    .unwrap();
    s.execute("lengthen", &json!({"handle": l, "delta": 2})).unwrap();
    let EntityKind::Line(x) = kind(&s, &l) else { panic!("not a line") };
    assert_eq!((x.a.x, x.a.y, x.a.z), (0.0, 0.0, 5.0));
    assert_eq!((x.b.x, x.b.y, x.b.z), (12.0, 0.0, 5.0));
    s.execute("lengthen", &json!({"handle": l, "delta": 1, "pick": [0, 0]})).unwrap();
    let EntityKind::Line(x) = kind(&s, &l) else { panic!("not a line") };
    assert_eq!((x.a.x, x.a.y, x.a.z), (-1.0, 0.0, 5.0));
    assert_eq!((x.b.x, x.b.y, x.b.z), (12.0, 0.0, 5.0));
    s.execute("lengthen", &json!({"handle": a, "deltaAngle": 10})).unwrap();
    let EntityKind::Arc(x) = kind(&s, &a) else { panic!("not an arc") };
    assert_eq!(x.center.z, 3.0);
    assert!((arc_of(&kind(&s, &a)).sweep() - 100f64.to_radians()).abs() < 1e-9);
}

#[test]
fn lengthen_command_line() {
    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap();
    s.cmdline("lengthen 5,0").unwrap();
    assert!(s.log.iter().any(|l| l.contains("Current length: 10.0000")));
    s.cmdline("de 2 9,0 9,0 u").unwrap();
    assert!(matches!(last(&s), EntityKind::Line(x) if (x.b.x - 12.0).abs() < 1e-9));
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    s.cmdline("lengthen t 4 1,0").unwrap();
    s.cmdline("").unwrap();
    assert!(matches!(last(&s), EntityKind::Line(x) if (x.a.x - 8.0).abs() < 1e-9));
    s.cmdline("lengthen p 50 11,0").unwrap();
    s.cmdline("").unwrap();
    assert!(matches!(last(&s), EntityKind::Line(x) if (x.b.x - 10.0).abs() < 1e-9));
    s.cmdline("lengthen dy 9.5,0 20,3").unwrap();
    s.cmdline("").unwrap();
    assert!(matches!(last(&s), EntityKind::Line(x) if (x.b.x - 20.0).abs() < 1e-9));
    s.execute("arc", &json!({"center": [50, 0], "radius": 1, "start": 0, "end": 90})).unwrap();
    s.cmdline("lengthen de a 90 50,1").unwrap();
    s.cmdline("").unwrap();
    assert!((arc_of(&last(&s)).sweep() - std::f64::consts::PI).abs() < 1e-9);
}

// ---------------- ALIGN / BLEND / REVERSE ----------------

#[test]
fn align_json_and_command_line() {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap());
    s.execute("align", &json!({"handles": [l], "s1": [0, 0], "d1": [5, 5], "s2": [2, 0], "d2": [5, 9], "scale": true})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if near(x.a.xy(), 5.0, 5.0) && near(x.b.xy(), 5.0, 9.0)));
    s.execute("align", &json!({"handles": [l], "s1": [5, 5], "d1": [0, 0]})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if near(x.a.xy(), 0.0, 0.0) && near(x.b.xy(), 0.0, 4.0)));

    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.cmdline("align 1,0").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("0,0 10,10 2,0 10,11").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(matches!(last(&s), EntityKind::Line(x) if near(x.a.xy(), 10.0, 10.0) && near(x.b.xy(), 10.0, 12.0)));
    // One pair only: a move.
    s.cmdline("align 10,11").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("10,10 0,0").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert!(matches!(last(&s), EntityKind::Line(x) if near(x.a.xy(), 0.0, 0.0)));
}

#[test]
fn blend_json_and_command_line() {
    let mut s = Session::new();
    let a = h(&s.execute("line", &json!({"points": [[0, 0], [5, 0]]})).unwrap());
    let b = h(&s.execute("line", &json!({"points": [[10, 3], [15, 3]]})).unwrap());
    let r = s.execute("blend", &json!({"h1": a, "p1": [4, 0], "h2": b, "p2": [11, 3]})).unwrap();
    match kind(&s, &h(&r)) {
        EntityKind::Spline(sp) => {
            assert_eq!(sp.degree, 3);
            assert!(near(sp.control[0], 5.0, 0.0) && near(sp.control[3], 10.0, 3.0));
            assert!(sp.control[1].y.abs() < 1e-9 && sp.control[1].x > 5.0, "tangent to the first line");
            assert!((sp.control[2].y - 3.0).abs() < 1e-9 && sp.control[2].x < 10.0, "tangent to the second line");
        }
        k => panic!("{k:?}"),
    }
    let r = s.execute("blend", &json!({"h1": a, "p1": [1, 0], "h2": b, "p2": [14, 3], "continuity": "smooth"})).unwrap();
    assert!(matches!(kind(&s, &h(&r)), EntityKind::Spline(sp) if sp.degree == 5 && near(sp.control[0], 0.0, 0.0)));
    let c = h(&s.execute("circle", &json!({"center": [30, 0], "radius": 1})).unwrap());
    assert!(s.execute("blend", &json!({"h1": a, "p1": [1, 0], "h2": c, "p2": [31, 0]})).is_err());

    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], [5, 0]]})).unwrap();
    s.execute("arc", &json!({"center": [10, 0], "radius": 2, "start": 90, "end": 180})).unwrap();
    s.cmdline("blend con s 4,0 8,0").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(matches!(last(&s), EntityKind::Spline(sp) if sp.degree == 5 && near(*sp.control.last().unwrap(), 8.0, 0.0)));
}

#[test]
fn reverse_json_and_command_line() {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[0, 0], [5, 0]]})).unwrap());
    let p = pline(&mut s, json!([{"p": [0, 5], "bulge": 1}, [2, 5], [4, 6]]), false);
    let sp = h(&s.execute("spline", &json!({"control": [[0, 10], [1, 12], [3, 12], [4, 10]]})).unwrap());
    let p3 = h(&s.execute("3dpoly", &json!({"points": [[0, 20, 0], [1, 20, 1]]})).unwrap());
    let c = h(&s.execute("circle", &json!({"center": [0, 30], "radius": 1})).unwrap());
    let before = Polyline { vertices: poly(&kind(&s, &p)).vertices, closed: false }.tessellate(1e-3);
    let r = s.execute("reverse", &json!({"handles": [l, p, sp, p3, c]})).unwrap();
    assert_eq!(r["reversed"], 4);
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if near(x.a.xy(), 5.0, 0.0)));
    let after = Polyline { vertices: poly(&kind(&s, &p)).vertices, closed: false }.tessellate(1e-3);
    assert!(after.first().unwrap().near(*before.last().unwrap(), 1e-9));
    let mid_b = before[before.len() / 2];
    assert!(after.iter().any(|q| q.near(mid_b, 1e-2)), "same shape");
    assert!(matches!(kind(&s, &sp), EntityKind::Spline(x) if near(x.eval(x.domain().0), 4.0, 10.0)));
    assert!(matches!(kind(&s, &p3), EntityKind::Polyline3d(x) if x.points[0].z == 1.0));

    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], [5, 0]]})).unwrap();
    s.cmdline("reverse 2,0").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert!(matches!(last(&s), EntityKind::Line(x) if near(x.a.xy(), 5.0, 0.0)));
}

// ---------------- NCOPY / CHSPACE / FLATTEN ----------------

fn make_block(s: &mut Session) -> String {
    let a = h(&s.execute("line", &json!({"points": [[0, 0], [1, 0]]})).unwrap());
    let c = h(&s.execute("circle", &json!({"center": [3, 0], "radius": 0.5})).unwrap());
    s.execute("block", &json!({"name": "PART", "base": [0, 0], "handles": [a, c], "keep": "delete"})).unwrap();
    h(&s.execute("insert", &json!({"name": "PART", "at": [10, 10], "rotation": 90})).unwrap())
}

#[test]
fn ncopy_json_and_command_line() {
    let mut s = Session::new();
    let ins = make_block(&mut s);
    let r = s.execute("ncopy", &json!({"handle": ins, "pick": [10, 13]})).unwrap();
    assert_eq!(r["handles"].as_array().unwrap().len(), 1);
    assert!(matches!(last(&s), EntityKind::Circle(c) if near(c.center.xy(), 10.0, 13.0)));
    let r = s.execute("ncopy", &json!({"handle": ins, "delta": [5, 0]})).unwrap();
    assert_eq!(r["handles"].as_array().unwrap().len(), 2);
    assert!(matches!(last(&s), EntityKind::Circle(c) if near(c.center.xy(), 15.0, 13.0)));
    let line = h(&s.execute("line", &json!({"points": [[50, 50], [51, 50]]})).unwrap());
    assert!(s.execute("ncopy", &json!({"handle": line})).is_err());

    let mut s = Session::new();
    make_block(&mut s);
    s.cmdline("ncopy 10,10.5").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("0,0 20,0").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(matches!(last(&s), EntityKind::Line(l) if near(l.a.xy(), 30.0, 10.0) && near(l.b.xy(), 30.0, 11.0)));
}

#[test]
fn chspace_json_and_command_line() {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    // A viewport on Layout1 showing model (0,0) at paper (5,5) at scale 1:2.
    let vp = cadcraft_doc::Viewport {
        center: cadcraft_geom::Vec3::new(5.0, 5.0, 0.0),
        width: 8.0,
        height: 6.0,
        view_center: Vec2::ZERO,
        view_height: 12.0,
        id: 2,
        locked: false,
        frozen_layers: Vec::new(),
        layer_colors: Vec::new(),
        clip: None,
        on: true,
        ..Default::default()
    };
    s.doc_mut().unwrap().add(&Space::Paper("Layout1".into()), Default::default(), EntityKind::Viewport(vp)).unwrap();
    let r = s.execute("chspace", &json!({"handles": [l]})).unwrap();
    assert_eq!(r["moved"], 1);
    assert_eq!(r["to"], "Layout1");
    let hh = Handle::parse_hex(&l).unwrap();
    let d = s.doc().unwrap();
    assert_eq!(d.space_of(hh), Some(Space::Paper("Layout1".into())));
    assert!(matches!(&d.entity(hh).unwrap().kind, EntityKind::Line(x) if near(x.a.xy(), 5.0, 5.0) && near(x.b.xy(), 10.0, 5.0)));
    // Back to model space from the layout.
    s.state_mut().unwrap().space = Space::Paper("Layout1".into());
    s.execute("chspace", &json!({"handles": [l]})).unwrap();
    let d = s.doc().unwrap();
    assert_eq!(d.space_of(hh), Some(Space::Model));
    assert!(matches!(&d.entity(hh).unwrap().kind, EntityKind::Line(x) if near(x.b.xy(), 10.0, 0.0)));
    s.state_mut().unwrap().space = Space::Model;
    assert!(s.execute("chspace", &json!({"handles": [l], "to": "Nope"})).is_err());

    s.cmdline("chspace 5,0").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert_eq!(s.doc().unwrap().space_of(hh), Some(Space::Paper("Layout1".into())));
    assert!(s.log.iter().any(|l| l.contains("changed from MODEL space to PAPER space")));
}

#[test]
fn flatten_json_and_command_line() {
    let mut s = Session::new();
    let p3 = h(&s.execute("3dpoly", &json!({"points": [[0, 0, 5], [1, 0, 6], [1, 1, 7]]})).unwrap());
    let l = h(&s.execute("line", &json!({"points": [[0, 5], [3, 5]]})).unwrap());
    s.doc_mut()
        .unwrap()
        .modify_entity(Handle::parse_hex(&l).unwrap(), |e| {
            if let EntityKind::Line(x) = &mut e.kind {
                x.a.z = 4.0;
            }
            e.common.thickness = 2.0;
        })
        .unwrap();
    let r = s.execute("flatten", &json!({"handles": [p3, l]})).unwrap();
    assert_eq!(r["flattened"], 2);
    assert!(matches!(kind(&s, &p3), EntityKind::LwPolyline(p) if p.vertices.len() == 3));
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if x.a.z == 0.0));
    assert_eq!(s.doc().unwrap().entity(Handle::parse_hex(&l).unwrap()).unwrap().common.thickness, 0.0);

    let mut s = Session::new();
    s.execute("3dpoly", &json!({"points": [[0, 0, 5], [4, 0, 6]]})).unwrap();
    s.cmdline("flatten 2,0").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert!(matches!(last(&s), EntityKind::LwPolyline(_)));
}

// ---------------- FILLET extensions ----------------

#[test]
fn fillet_line_arc_and_arcs() {
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[-10, 0], [10, 0]]})).unwrap());
    let a = h(&s.execute("arc", &json!({"center": [0, 4], "radius": 3, "start": 180, "end": 360})).unwrap());
    // Arc bottom is at y=1; a fillet of radius 1 between the line (below) and the arc.
    let r = s.execute("fillet", &json!({"h1": l, "p1": [8, 0], "h2": a, "p2": [3, 4], "radius": 1})).unwrap();
    let fa = arc_of(&kind(&s, r["arc"].as_str().unwrap()));
    assert!((fa.radius - 1.0).abs() < 1e-9 && (fa.center.y - 1.0).abs() < 1e-9 && fa.center.x > 0.0, "{fa:?}");
    // Tangent points: the line now ends under the fillet centre; the arc ends where it touches.
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if (x.a.x - fa.center.x).abs() < 1e-9 && x.b.x == 10.0));
    let ga = arc_of(&kind(&s, &a));
    assert!((ga.start_point().dist(fa.center) - 1.0).abs() < 1e-6 || (ga.end_point().dist(fa.center) - 1.0).abs() < 1e-6);
    // Endpoints connect.
    assert!(fa.start_point().near(Vec2::new(fa.center.x, 0.0), 1e-6) || fa.end_point().near(Vec2::new(fa.center.x, 0.0), 1e-6));

    // Two arcs.
    let mut s = Session::new();
    let a1 = h(&s.execute("arc", &json!({"center": [0, 0], "radius": 2, "start": 0, "end": 90})).unwrap());
    let a2 = h(&s.execute("arc", &json!({"center": [5, 0], "radius": 2, "start": 90, "end": 180})).unwrap());
    let r = s.execute("fillet", &json!({"h1": a1, "p1": [1.4, 1.4], "h2": a2, "p2": [3.6, 1.4], "radius": 1})).unwrap();
    let fa = arc_of(&kind(&s, r["arc"].as_str().unwrap()));
    assert!((fa.center.x - 2.5).abs() < 1e-9 && fa.center.y > 0.0);
    let g1 = arc_of(&kind(&s, &a1));
    let g2 = arc_of(&kind(&s, &a2));
    assert!(
        fa.start_point().near(g1.start_point(), 1e-6) || fa.start_point().near(g1.end_point(), 1e-6) || fa.end_point().near(g1.end_point(), 1e-6)
    );
    assert!(
        fa.start_point().near(g2.start_point(), 1e-6) || fa.end_point().near(g2.start_point(), 1e-6) || fa.end_point().near(g2.end_point(), 1e-6)
    );
    // Zero radius: sharp corner between a line and an arc.
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[-10, 0], [-5, 0]]})).unwrap());
    let a = h(&s.execute("arc", &json!({"center": [0, 0], "radius": 3, "start": 90, "end": 150})).unwrap());
    s.execute("fillet", &json!({"h1": l, "p1": [-8, 0], "h2": a, "p2": [0, 3], "radius": 0})).unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::Line(x) if near(x.b.xy(), -3.0, 0.0)));
    assert!(near(arc_of(&kind(&s, &a)).end_point(), -3.0, 0.0));
    // Unsupported pairs report an error.
    let t = h(&s.execute("text", &json!({"at": [0, 0], "text": "x"})).unwrap());
    assert!(s.execute("fillet", &json!({"h1": l, "p1": [-8, 0], "h2": t, "p2": [0, 0], "radius": 1})).is_err());
}

#[test]
fn fillet_polyline_json_and_command_line() {
    let mut s = Session::new();
    let p = pline(&mut s, json!([[0, 0], [10, 0], [10, 10], [0, 10]]), true);
    let r = s.execute("fillet", &json!({"handle": p, "polyline": true, "radius": 1})).unwrap();
    assert_eq!(r["filleted"], 4);
    let pl = poly(&kind(&s, &p));
    assert_eq!(pl.vertices.len(), 8);
    let area = Polyline { vertices: pl.vertices.clone(), closed: true }.area();
    assert!((area - (100.0 - 4.0 + std::f64::consts::PI)).abs() < 1e-3, "{area}");
    // Too-large radius: corners that do not fit are skipped.
    let q = pline(&mut s, json!([[0, 20], [2, 20], [2, 22]]), false);
    assert_eq!(s.execute("fillet", &json!({"handle": q, "polyline": true, "radius": 5})).unwrap()["filleted"], 0);

    let mut s = Session::new();
    pline(&mut s, json!([[0, 0], [10, 0], [10, 10]]), false);
    s.cmdline("fillet r 2").unwrap();
    s.cmdline("p 5,0").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(poly(&last(&s)).vertices.len(), 4);
    assert!(s.log.iter().any(|l| l.contains("1 lines were filleted")));
}

#[test]
fn fillet_command_line_line_and_arc() {
    let mut s = Session::new();
    s.execute("line", &json!({"points": [[-10, 0], [10, 0]]})).unwrap();
    s.execute("arc", &json!({"center": [0, 4], "radius": 3, "start": 180, "end": 360})).unwrap();
    s.cmdline("fillet r 1").unwrap();
    s.cmdline("8,0 3,4").unwrap();
    assert!(s.running.is_none());
    assert!(matches!(last(&s), EntityKind::Arc(a) if (a.radius - 1.0).abs() < 1e-9));
}

// ---------------- TRIM / EXTEND for ellipses and splines ----------------

#[test]
fn trim_and_extend_ellipse_and_spline() {
    let mut s = Session::new();
    let e = h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [4, 0], "ratio": 0.5})).unwrap());
    s.execute("line", &json!({"points": [[0, -5], [0, 5]]})).unwrap();
    let r = s.execute("trim", &json!({"handle": e, "pick": [4, 0]})).unwrap();
    let nh = r["handles"][0].as_str().unwrap().to_string();
    match kind(&s, &nh) {
        EntityKind::Ellipse(x) => {
            let ge = cadcraft_geom::Ellipse { center: x.center.xy(), major: x.major.xy(), ratio: x.ratio, start: x.start, end: x.end };
            assert!((ge.sweep() - std::f64::consts::PI).abs() < 1e-6);
            assert!(ge.at_param(ge.start + ge.sweep() / 2.0).x < 0.0, "the right half was removed");
        }
        k => panic!("{k:?}"),
    }
    // Extend the elliptical arc back to a new edge.
    s.execute("line", &json!({"points": [[3, -5], [3, 5]]})).unwrap();
    let mut s2 = Session::new();
    let ea = h(&s2.execute("ellipse", &json!({"center": [0, 0], "major": [4, 0], "ratio": 0.5, "start": 90, "end": 180})).unwrap());
    s2.execute("line", &json!({"points": [[2, -5], [2, 5]]})).unwrap();
    s2.execute("extend", &json!({"handle": ea, "pick": [0, 2]})).unwrap();
    match kind(&s2, &ea) {
        EntityKind::Ellipse(x) => {
            let ge = cadcraft_geom::Ellipse { center: x.center.xy(), major: x.major.xy(), ratio: x.ratio, start: x.start, end: x.end };
            assert!((ge.at_param(ge.start).x - 2.0).abs() < 1e-6, "{:?}", ge.at_param(ge.start));
        }
        k => panic!("{k:?}"),
    }
    // Splines.
    let mut s = Session::new();
    let sp = h(&s.execute("spline", &json!({"control": [[0, 0], [3, 3], [6, -3], [9, 0]]})).unwrap());
    s.execute("line", &json!({"points": [[4.5, -5], [4.5, 5]]})).unwrap();
    let r = s.execute("trim", &json!({"handle": sp, "pick": [8.9, 0.0]})).unwrap();
    let nh = r["handles"][0].as_str().unwrap().to_string();
    match kind(&s, &nh) {
        EntityKind::Spline(x) => {
            assert!(near(x.eval(x.domain().0), 0.0, 0.0));
            assert!((x.eval(x.domain().1).x - 4.5).abs() < 1e-6);
        }
        k => panic!("{k:?}"),
    }
    assert!(s.execute("extend", &json!({"handle": nh, "pick": [4.5, 0]})).is_err());
}

/// Top-10 #3 (docs/gaps.md): trimming/extending a LINE against an ELLIPSE cutting edge now uses
/// `line_ellipse`, exact, alongside the tessellated-chord candidates (additive, per the lesson
/// recorded in `craft-apps-rust-workflow`: never suppress the chord candidates).
#[test]
fn trim_and_extend_a_line_against_an_ellipse_cutting_edge_is_exact() {
    // Ellipse x^2/16 + y^2/4 = 1 (major 4, ratio 0.5): crosses y=0 at x = +/-4 exactly.
    let mut s = Session::new();
    h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [4, 0], "ratio": 0.5})).unwrap());
    let l = h(&s.execute("line", &json!({"points": [[-10, 0], [10, 0]]})).unwrap());
    // Picking the middle piece (between the two exact crossings at x = -4 and x = 4) removes
    // it, leaving the two outer pieces whose shared boundary is each exact crossing.
    let r = s.execute("trim", &json!({"handle": l, "pick": [0, 0]})).unwrap();
    let nh = r["handles"][0].as_str().unwrap().to_string();
    match kind(&s, &nh) {
        EntityKind::Line(x) => {
            assert!((x.a.x - -10.0).abs() < 1e-9 && x.a.y == 0.0, "{x:?}");
            assert!((x.b.x - -4.0).abs() < 1e-9 && x.b.y == 0.0, "{x:?}");
        }
        k => panic!("{k:?}"),
    }

    let mut s = Session::new();
    h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [4, 0], "ratio": 0.5})).unwrap());
    let l = h(&s.execute("line", &json!({"points": [[-2, 0], [0, 0]]})).unwrap());
    s.execute("extend", &json!({"handle": l, "pick": [-2, 0]})).unwrap();
    match kind(&s, &l) {
        EntityKind::Line(x) => {
            assert!((x.a.x - -4.0).abs() < 1e-9 && x.a.y == 0.0, "{x:?}");
        }
        k => panic!("{k:?}"),
    }
}

/// docs/gaps.md Top-10 #3: trimming an ELLIPSE object against another ELLIPSE cutting edge now
/// uses `ellipse_ellipse`, exact -- the resulting arc's endpoints land on the true crossing to
/// machine precision (1e-7), far tighter than the old chord-tessellated set's ~1e-4 tolerance.
#[test]
fn trim_ellipse_against_ellipse_cutting_edge_is_exact() {
    let mut s = Session::new();
    // r=5 circles (as ellipses) centred 8 apart cross at (4, +/-3) by the 3-4-5 triangle.
    let obj = h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [5, 0], "ratio": 1})).unwrap());
    h(&s.execute("ellipse", &json!({"center": [8, 0], "major": [5, 0], "ratio": 1})).unwrap());
    let r = s.execute("trim", &json!({"handle": obj, "pick": [5, 0]})).unwrap();
    let nh = r["handles"][0].as_str().unwrap().to_string();
    match kind(&s, &nh) {
        EntityKind::Ellipse(x) => {
            let ge = cadcraft_geom::Ellipse { center: x.center.xy(), major: x.major.xy(), ratio: x.ratio, start: x.start, end: x.end };
            let is_exact_crossing = |p: Vec2| p.near(Vec2::new(4.0, 3.0), 1e-7) || p.near(Vec2::new(4.0, -3.0), 1e-7);
            let (p0, p1) = (ge.at_param(ge.start), ge.at_param(ge.end));
            assert!(is_exact_crossing(p0) && is_exact_crossing(p1), "{p0:?} {p1:?}");
        }
        k => panic!("{k:?}"),
    }
}

/// Same as above for an ELLIPSE object trimmed against a SPLINE cutting edge (`ellipse_spline`).
#[test]
fn trim_ellipse_against_spline_cutting_edge_is_exact() {
    let mut s = Session::new();
    // Circle r=5 crosses the line y=3 at x = +/-4 exactly (x^2+y^2=25).
    let obj = h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [5, 0], "ratio": 1})).unwrap());
    h(&s.execute("spline", &json!({"control": [[-10, 3], [10, 3]], "degree": 1})).unwrap());
    let r = s.execute("trim", &json!({"handle": obj, "pick": [5, 0]})).unwrap();
    let nh = r["handles"][0].as_str().unwrap().to_string();
    match kind(&s, &nh) {
        EntityKind::Ellipse(x) => {
            let ge = cadcraft_geom::Ellipse { center: x.center.xy(), major: x.major.xy(), ratio: x.ratio, start: x.start, end: x.end };
            let is_exact_crossing = |p: Vec2| p.near(Vec2::new(4.0, 3.0), 1e-7) || p.near(Vec2::new(-4.0, 3.0), 1e-7);
            let (p0, p1) = (ge.at_param(ge.start), ge.at_param(ge.end));
            assert!(is_exact_crossing(p0) && is_exact_crossing(p1), "{p0:?} {p1:?}");
        }
        k => panic!("{k:?}"),
    }
}

/// Same again for a SPLINE object trimmed against another SPLINE cutting edge (`spline_spline`):
/// two straight-line splines crossing at the origin, resolved to machine precision.
#[test]
fn trim_spline_against_spline_cutting_edge_is_exact() {
    let mut s = Session::new();
    let obj = h(&s.execute("spline", &json!({"control": [[-5, -5], [5, 5]], "degree": 1})).unwrap());
    h(&s.execute("spline", &json!({"control": [[-5, 5], [5, -5]], "degree": 1})).unwrap());
    let r = s.execute("trim", &json!({"handle": obj, "pick": [-3, -3]})).unwrap();
    let nh = r["handles"][0].as_str().unwrap().to_string();
    match kind(&s, &nh) {
        EntityKind::Spline(x) => {
            let (lo, _hi) = x.domain();
            assert!(x.eval(lo).near(Vec2::ZERO, 1e-9), "{:?}", x.eval(lo));
        }
        k => panic!("{k:?}"),
    }
}

/// docs/gaps.md Top-10 #3: extending an ELLIPSE object against an ELLIPSE or SPLINE boundary
/// edge is exact too (`ellipse_ellipse`/`ellipse_spline`), not the chord-tessellated set.
#[test]
fn extend_ellipse_against_ellipse_or_spline_boundary_is_exact() {
    for boundary in [json!({"center": [8, 0], "major": [5, 0], "ratio": 1}), Value::Null] {
        let mut s = Session::new();
        let ea = h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [5, 0], "ratio": 1, "start": 0, "end": 30})).unwrap());
        if boundary.is_null() {
            // Circle r=5 crosses the line y=3 at x = +/-4 exactly, the same target point (4,3).
            h(&s.execute("spline", &json!({"control": [[-10, 3], [10, 3]], "degree": 1})).unwrap());
        } else {
            h(&s.execute("ellipse", &boundary).unwrap());
        }
        // Closer to the arc's end (~(4.33, 2.5) at 30 deg) than its start (5,0): extends forward.
        s.execute("extend", &json!({"handle": ea, "pick": [4.0, 2.0]})).unwrap();
        match kind(&s, &ea) {
            EntityKind::Ellipse(x) => {
                let ge = cadcraft_geom::Ellipse { center: x.center.xy(), major: x.major.xy(), ratio: x.ratio, start: x.start, end: x.end };
                let p = ge.at_param(ge.end);
                assert!(p.near(Vec2::new(4.0, 3.0), 1e-7), "{p:?}");
            }
            k => panic!("{k:?}"),
        }
    }
}

/// Never-crash (AGENTS.md): a degenerate (zero-axis) ellipse or a degenerate (coincident
/// control points) spline as a cutting/boundary edge, and as an OSNAP intersection candidate,
/// must error or return no result, never panic, through the new exact curve-curve wiring.
#[test]
fn trim_extend_and_osnap_never_panic_on_degenerate_curve_edges() {
    let mut s = Session::new();
    let obj = h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [5, 0], "ratio": 1})).unwrap());
    // Bypasses `ellipse`'s own validation (which rejects a zero major axis) to exercise the
    // cutting-edge path with a geometry no command could normally create.
    s.add_entity(EntityKind::Ellipse(cadcraft_doc::Ellipse {
        center: cadcraft_geom::Vec3::ZERO,
        major: cadcraft_geom::Vec3::ZERO,
        ratio: 1.0,
        start: 0.0,
        end: std::f64::consts::TAU,
    }))
    .unwrap();
    let _ = s.execute("trim", &json!({"handle": obj, "pick": [5, 0]}));
    let _ = s.execute("extend", &json!({"handle": obj, "pick": [5, 0]}));

    let mut s2 = Session::new();
    let obj2 = h(&s2.execute("spline", &json!({"control": [[-5, -5], [5, 5]], "degree": 1})).unwrap());
    // A spline whose control points all coincide: zero length, degenerate tangents.
    s2.add_entity(EntityKind::Spline(cadcraft_geom::Spline::from_control(vec![Vec2::ZERO, Vec2::ZERO, Vec2::ZERO], 2))).unwrap();
    let _ = s2.execute("trim", &json!({"handle": obj2, "pick": [-3, -3]}));
    let _ = s2.execute("extend", &json!({"handle": obj2, "pick": [-3, -3]}));

    // OSNAP Intersection near the degenerate objects must not panic either.
    let d2 = s2.doc().unwrap().clone();
    let _ = crate::snap::osnap(&d2, &Space::Model, Vec2::ZERO, 1.0, crate::snap::mode::INT, None, false);
    let d1 = s.doc().unwrap().clone();
    let _ = crate::snap::osnap(&d1, &Space::Model, Vec2::ZERO, 1.0, crate::snap::mode::INT, None, false);
}

#[test]
fn new_modify_commands_survive_garbage_input() {
    let ids = ["pedit", "splinedit", "lengthen", "align", "blend", "reverse", "ncopy", "chspace", "flatten", "fillet", "trim", "extend"];
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    let sp = h(&s.execute("spline", &json!({"control": [[0, 1], [1, 2], [2, 1]]})).unwrap());
    let e = h(&s.execute("ellipse", &json!({"center": [5, 5], "major": [1, 0], "ratio": 0.5})).unwrap());
    for id in ids {
        for p in [
            json!({"handle": l, "option": "vertex", "action": "insert", "index": u64::MAX, "to": [1e308, 1e308]}),
            json!({"handle": sp, "option": "move", "index": 1e10, "to": [0, 0]}),
            json!({"handle": l, "delta": 1e308, "percent": -1, "to": [1e308, -1e308]}),
            json!({"handles": [l, sp, e], "s1": [0, 0], "d1": [0, 0], "s2": [0, 0], "d2": [1e308, 0], "scale": true}),
            json!({"h1": l, "p1": [0, 0], "h2": l, "p2": [0, 0], "radius": 1e308}),
            json!({"handle": e, "pick": [1e308, 0], "polyline": true}),
            json!({"handle": sp, "pick": [0, 0]}),
            json!({"handles": ["zz"], "to": ""}),
        ] {
            let _ = s.execute(id, &p);
        }
        s.start(id).unwrap();
        for t in ["5,0", "", "x", "1e999", "c", "e", "n", "m", "0,0", "5,5", "u", "x", "", ""] {
            if s.running.is_none() {
                break;
            }
            let _ = s.cmdline(t);
        }
        let _ = s.preview(Vec2::new(-1e300, 1e300));
        s.cancel();
    }
}

#[test]
fn arraypath_json_and_command_line() {
    let mut s = Session::new();
    let dot = h(&s.execute("circle", &json!({"center": [0, 1], "radius": 0.25})).unwrap());
    let path = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    // Associative by default (ARRAYASSOCIATIVITY): the result is one block reference, not a
    // flat list of copies.
    let r = s.execute("arraypath", &json!({"handles": [dot], "path": path, "count": 6})).unwrap();
    assert!(r["associative"].as_bool().unwrap_or(false), "{r}");
    let arr_handle = r["handle"].as_str().unwrap().to_string();
    let d = s.doc().unwrap();
    let e = d.entity(Handle::parse_hex(&arr_handle).unwrap()).unwrap();
    let p = d.array_params(e).unwrap();
    assert!(matches!(&p.kind, cadcraft_doc::ArrayKind::Path(pa) if pa.positions.len() == 6));
    s.execute("u", &json!({})).unwrap();

    // Non-associative (plain copies), as the previous behaviour: a flat list of handles, the
    // last one translated to the far end of the path.
    let r = s.execute("arraypath", &json!({"handles": [dot], "path": path, "count": 6, "associative": false})).unwrap();
    assert_eq!(r["created"].as_u64(), Some(5));
    assert!(matches!(last(&s), EntityKind::Circle(c) if near(c.center.xy(), 10.0, 1.0)));
    let r = s.execute("arraypath", &json!({"handles": [dot], "path": path, "spacing": 4, "associative": false})).unwrap();
    assert_eq!(r["created"].as_u64(), Some(2));
    // Aligned along an arc: the copy turns with the tangent.
    let arc = h(&s.execute("arc", &json!({"center": [0, 20], "radius": 5, "start": 0, "end": 180})).unwrap());
    let tick = h(&s.execute("line", &json!({"points": [[5, 20], [6, 20]]})).unwrap());
    s.execute("arraypath", &json!({"handles": [tick], "path": arc, "count": 2, "associative": false})).unwrap();
    assert!(matches!(last(&s), EntityKind::Line(l) if near(l.a.xy(), -5.0, 20.0) && near(l.b.xy(), -6.0, 20.0)));
    assert!(s.execute("arraypath", &json!({"handles": [dot], "path": dot})).is_err());

    let mut s = Session::new();
    s.execute("circle", &json!({"center": [0, 1], "radius": 0.25})).unwrap();
    s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap();
    s.cmdline("arraypath 0.25,1").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("5,0 3").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    // Associative: the circle moved into a source block and the array adds one block reference
    // beside the path, instead of 2 more flat copies.
    assert_eq!(s.doc().unwrap().model.len(), 2);
    let d = s.doc().unwrap();
    let arr = d.model.iter().find(|e| d.array_params(e).is_some()).unwrap();
    let p = d.array_params(arr).unwrap();
    assert!(matches!(&p.kind, cadcraft_doc::ArrayKind::Path(pa) if pa.positions.len() == 3));
}

/// Associativity: a path array's items follow the path curve's own edits (#gaps/arraypath).
#[test]
fn arraypath_associative_follows_the_path_after_it_is_edited() {
    let mut s = Session::new();
    let dot = h(&s.execute("circle", &json!({"center": [0, 0], "radius": 0.1})).unwrap());
    let path = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    let r = s.execute("arraypath", &json!({"handles": [dot], "path": path, "count": 3})).unwrap();
    let arr = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();

    let positions_of = |s: &Session| -> Vec<cadcraft_geom::Vec2> {
        let d = s.doc().unwrap();
        let e = d.entity(arr).unwrap();
        let p = d.array_params(e).unwrap();
        let cadcraft_doc::ArrayKind::Path(pa) = &p.kind else { panic!("not a path array") };
        pa.positions.iter().map(|pp| pp.point).collect()
    };
    let before = positions_of(&s);
    assert_eq!(before.len(), 3);
    assert!(before[2].near(cadcraft_geom::Vec2::new(10.0, 0.0), 1e-6), "{before:?}");

    // Stretch the path to twice its length: the array's items re-follow it without another
    // ARRAYPATH call.
    s.execute("stretch", &json!({"handles": [path], "window": [[9, -1], [11, 1]], "delta": [10, 0]})).unwrap();
    let after = positions_of(&s);
    assert_eq!(after.len(), 3, "the item count does not change, only their spacing");
    assert!(after[2].near(cadcraft_geom::Vec2::new(20.0, 0.0), 1e-6), "{after:?}");
    assert_ne!(before, after, "the array did resample from the stretched path");
}

/// Erasing the path leaves the array's last placement untouched (like a hatch that loses its
/// boundary keeps its last shape) instead of panicking or silently vanishing.
#[test]
fn arraypath_associative_survives_the_path_being_erased() {
    let mut s = Session::new();
    let dot = h(&s.execute("circle", &json!({"center": [0, 0], "radius": 0.1})).unwrap());
    let path = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    let r = s.execute("arraypath", &json!({"handles": [dot], "path": path, "count": 3})).unwrap();
    let arr = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    s.execute("erase", &json!({"handles": [path]})).unwrap();
    // The array's block reference is still there with its last-known placement; nothing panics.
    let d = s.doc().unwrap();
    assert!(d.entity(arr).is_some());
    let e = d.entity(arr).unwrap();
    assert!(d.array_params(e).is_some(), "the array keeps its parameters even though the path is gone");
}

#[test]
fn textedit_json_and_command_line() {
    let mut s = Session::new();
    let t = h(&s.execute("text", &json!({"at": [0, 0], "text": "old"})).unwrap());
    s.execute("textedit", &json!({"handle": t, "text": "new"})).unwrap();
    assert!(matches!(kind(&s, &t), EntityKind::Text(x) if x.value == "new"));
    let m = h(&s.execute("mtext", &json!({"at": [0, 5], "text": "a"})).unwrap());
    s.execute("textedit", &json!({"handle": m, "text": "x\ny"})).unwrap();
    assert!(matches!(kind(&s, &m), EntityKind::MText(x) if x.contents == "x\\Py"));
    let l = h(&s.execute("line", &json!({"points": [[0, 10], [1, 10]]})).unwrap());
    assert!(s.execute("textedit", &json!({"handle": l, "text": "x"})).is_err());
    s.cmdline("textedit 0,0").unwrap();
    s.cmdline("hello world").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert!(matches!(kind(&s, &t), EntityKind::Text(x) if x.value == "hello world"));
}

/// TEXTEDIT (DDEDIT) in place on a TOLERANCE feature control frame: the frame's content
/// changes, its location/style/rotation stay put, and an empty result is rejected the same
/// way TOLERANCE itself rejects it. (#F8: no in-place editing of a frame's contents.)
#[test]
fn textedit_edits_a_tolerance_frame_in_place() {
    let mut s = Session::new();
    let t = h(&s.execute("tolerance", &json!({"at": [1, 2], "symbol": "flatness", "tol1": "0.1"})).unwrap());
    let before = match kind(&s, &t) {
        EntityKind::Tolerance(x) => x,
        other => panic!("not a tolerance: {other:?}"),
    };
    let new_text = "{\\Fgdt;j}%%v0.2%%v%%vA";
    s.execute("textedit", &json!({"handle": t, "text": new_text})).unwrap();
    match kind(&s, &t) {
        EntityKind::Tolerance(x) => {
            assert_eq!(x.text, new_text);
            assert_eq!(x.insert, before.insert, "the frame stays where it was");
            assert_eq!(x.style, before.style);
        }
        other => panic!("not a tolerance: {other:?}"),
    }
    // Clearing the frame to nothing is rejected, same as TOLERANCE itself.
    let err = s.execute("textedit", &json!({"handle": t, "text": ""})).unwrap_err().to_string();
    assert!(err.contains("empty"), "{err}");
    assert!(matches!(kind(&s, &t), EntityKind::Tolerance(x) if x.text == new_text), "rejected edit leaves the frame untouched");
    // On a locked layer: refused, like every other TEXTEDIT target.
    s.doc_mut().unwrap().ensure_layer("LOCKED");
    s.doc_mut().unwrap().layer_mut("LOCKED").unwrap().locked = true;
    s.doc_mut().unwrap().modify_entity(Handle::parse_hex(&t).unwrap(), |e| e.common.layer = "LOCKED".into()).unwrap();
    assert!(s.execute("textedit", &json!({"handle": t, "text": "{\\Fgdt;j}%%v0.3"})).is_err());
}

#[test]
fn explode_polyline3d_keeps_elevations() {
    let mut s = Session::new();
    let p = h(&s.execute("3dpoly", &json!({"points": [[0, 0, 5], [1, 0, 6], [1, 1, 7]]})).unwrap());
    s.execute("explode", &json!({"handles": [p]})).unwrap();
    let lines: Vec<(f64, f64)> = s
        .doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.z, l.b.z)),
            _ => None,
        })
        .collect();
    assert_eq!(lines, vec![(5.0, 6.0), (6.0, 7.0)]);
}

/// Snapshot of every model entity, to prove a command left the drawing untouched.
fn model_dump(s: &Session) -> String {
    format!("{:?}", s.doc().unwrap().model.iter().map(|e| e.kind.clone()).collect::<Vec<_>>())
}

#[test]
fn editing_commands_leave_locked_layer_objects_alone() {
    let mut s = Session::new();
    let a = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    let b = h(&s.execute("line", &json!({"points": [[5, -5], [5, 5]]})).unwrap());
    let c = h(&s.execute("line", &json!({"points": [[0, 0], [0, 10]]})).unwrap());
    let e = h(&s.execute("line", &json!({"points": [[0, 10], [3, 10]]})).unwrap());
    let r = h(&s.execute("rectang", &json!({"p1": [20, 0], "p2": [25, 5]})).unwrap());
    let sp = h(&s.execute("spline", &json!({"control": [[0, 20], [2, 23], [4, 23], [6, 20]], "degree": 3})).unwrap());
    s.execute("layer.set", &json!({"name": "0", "locked": true})).unwrap();
    let before = model_dump(&s);
    // Commands that reject the request.
    assert!(s.execute("trim", &json!({"handle": a, "pick": [2, 0], "edges": [b]})).is_err());
    assert!(s.execute("extend", &json!({"handle": e, "pick": [3, 10], "edges": [b]})).is_err());
    assert!(s.execute("fillet", &json!({"h1": a, "p1": [8, 0], "h2": c, "p2": [0, 8], "radius": 2})).is_err());
    assert!(s.execute("splinedit", &json!({"handle": sp, "option": "move", "index": 1, "to": [2, 29]})).is_err());
    // Commands that skip the locked objects.
    s.execute("select", &json!({"handles": [a, r]})).unwrap();
    assert_eq!(s.execute("erase.selection", &json!({})).unwrap()["erased"], 0);
    assert_eq!(s.execute("cutclip", &json!({"handles": [a]})).unwrap()["cut"], 0);
    assert_eq!(s.execute("stretch", &json!({"window": [[-1, -1], [11, 1]], "delta": [10, 0]})).unwrap()["stretched"], 0);
    s.execute("explode", &json!({"handles": [r]})).unwrap();
    // The interactive STRETCH (crossing window, base point, second point) too.
    s.start("stretch").unwrap();
    for (x, y) in [(-1.0, -1.0), (11.0, 1.0), (0.0, 0.0), (10.0, 0.0)] {
        s.input(crate::Input::Point(Vec2::new(x, y))).unwrap();
    }
    assert_eq!(model_dump(&s), before);
    // Unlocked, the same edits work.
    s.execute("layer.set", &json!({"name": "0", "locked": false})).unwrap();
    s.execute("trim", &json!({"handle": a, "pick": [2, 0], "edges": [b]})).unwrap();
    s.execute("explode", &json!({"handles": [r]})).unwrap();
    assert_ne!(model_dump(&s), before);
}

#[test]
fn pedit_preselected_line_asks_to_convert() {
    // Yes converts the pre-selected line and continues with the option prompt.
    let mut s = Session::new();
    let l = h(&s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap());
    s.set_selection(vec![Handle::parse_hex(&l).unwrap()]);
    s.cmdline("pedit").unwrap();
    assert!(s.running.is_some());
    assert!(matches!(kind(&s, &l), EntityKind::Line(_)), "nothing changes before the answer");
    s.cmdline("y").unwrap();
    assert!(matches!(kind(&s, &l), EntityKind::LwPolyline(_)));
    s.cmdline("c").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());

    // No ends the command and leaves the line alone.
    let m = h(&s.execute("line", &json!({"points": [[0, 5], [10, 5]]})).unwrap());
    s.set_selection(vec![Handle::parse_hex(&m).unwrap()]);
    s.cmdline("pedit").unwrap();
    s.cmdline("n").unwrap();
    assert!(s.running.is_none());
    assert!(matches!(kind(&s, &m), EntityKind::Line(_)));
}

#[test]
fn offset_polyline_arc_bulge_follows_joined_endpoints() {
    let mut s = Session::new();
    // A diagonal line into a CCW semicircle centred on (10, 5); offsetting inward moves the arc start.
    let pl = pline(&mut s, json!([[0, -5], {"p": [10, 0], "bulge": 1}, [10, 10]]), false);
    s.execute("offset", &json!({"handle": pl, "distance": 1, "side": [12, 5]})).unwrap();
    let p = poly(&last(&s));
    let (a, b) = (p.vertices[1], p.vertices[2]);
    let (arc, ccw) = cadcraft_geom::bulge_to_arc(a.p, b.p, a.bulge).unwrap();
    assert!(ccw);
    assert!(near(arc.center, 10.0, 5.0), "arc centre drifted to {:?}", arc.center);
    assert!((arc.radius - 4.0).abs() < 1e-6, "radius {}", arc.radius);
}

#[test]
fn offset_elliptical_arc_follows_picked_side() {
    let max_x = |side: Value| {
        let mut s = Session::new();
        let e = h(&s.execute("ellipse", &json!({"center": [0, 0], "major": [10, 0], "ratio": 0.5, "start": 0, "end": 90})).unwrap());
        s.execute("offset", &json!({"handle": e, "distance": 1, "side": side})).unwrap();
        let sp = spline(&last(&s));
        sp.tessellate(1e-4).into_iter().map(|p| p.x).fold(f64::MIN, f64::max)
    };
    let centre = max_x(json!([0, 0]));
    assert!((centre - 9.0).abs() < 0.05, "centre side went outward: max x = {centre}");
    let outer = max_x(json!([20, 20]));
    assert!((outer - 11.0).abs() < 0.05, "outer side went inward: max x = {outer}");
}

/// docs/gaps.md Top-10 #3: OFFSET on an ellipse now returns the real analytic offset curve (a
/// spline fit to `Ellipse::offset_curve`'s exact formula), not a polyline chord of the
/// tessellated ellipse -- every sampled point sits within the documented tolerance of the true
/// offset distance from the *original* ellipse, checked independently of `offset_curve`'s own
/// implementation by a brute-force angular scan.
#[test]
fn offset_ellipse_is_the_exact_analytic_offset_curve_not_a_chord() {
    let mut s = Session::new();
    let e = h(&s.execute("ellipse", &json!({"center": [1, -2], "major": [6, 1], "ratio": 0.4, "start": 0, "end": 360})).unwrap());
    s.execute("offset", &json!({"handle": e, "distance": 0.3, "side": [20, 20]})).unwrap();
    let sp = spline(&last(&s));
    let ge = cadcraft_geom::Ellipse { center: Vec2::new(1.0, -2.0), major: Vec2::new(6.0, 1.0), ratio: 0.4, start: 0.0, end: cadcraft_geom::TAU };
    let brute_force_min_dist = |q: Vec2| {
        let mut best = f64::INFINITY;
        const N: usize = 20_000;
        for i in 0..N {
            let t = cadcraft_geom::TAU * f64::from(i as u32) / N as f64;
            best = best.min(ge.at_param(t).dist(q));
        }
        best
    };
    let (lo, hi) = sp.domain();
    for i in 0..=10 {
        let t = lo + (hi - lo) * f64::from(i) / 10.0;
        let q = sp.eval(t);
        let dist = brute_force_min_dist(q);
        assert!((dist - 0.3).abs() < 1e-2, "t={t}: dist {dist} vs 0.3 (q={q:?})");
    }
}

/// docs/gaps.md Top-10 #3: OFFSET on a spline now returns the real analytic offset curve, not
/// a chord-offset refit -- a straight line's spline offset must sample exactly perpendicular.
#[test]
fn offset_spline_is_the_exact_analytic_offset_curve() {
    let mut s = Session::new();
    let sp0 = h(&s.execute("spline", &json!({"fit": [[0, 0], [5, 0], [10, 0]]})).unwrap());
    s.execute("offset", &json!({"handle": sp0, "distance": 2, "side": [5, 5]})).unwrap();
    let sp = spline(&last(&s));
    let (lo, hi) = sp.domain();
    for i in 0..=10 {
        let t = lo + (hi - lo) * f64::from(i) / 10.0;
        let p = sp.eval(t);
        assert!((p.y - 2.0).abs() < 1e-6, "{p:?}");
    }
}

/// TEXTEDIT/DDEDIT on an existing MTEXT now exposes it through `Session::editing_mtext` (the
/// same hook the in-place canvas editor uses while MTEXT creation collects its text), seeded
/// with the entity's real position, height, width, attach point, style and current contents —
/// so re-opening an existing MTEXT uses the same rich editor as creating a new one, instead of
/// the bare command-line text prompt every other TEXTEDIT target still gets.
/// (#F9: "existing MTEXT cannot be edited (no DDEDIT/MTEDIT)".)
#[test]
fn textedit_exposes_an_existing_mtext_to_the_in_place_editor() {
    let mut s = Session::new();
    let m = h(&s.execute("mtext", &json!({"at": [3.0, 4.0], "height": 0.5, "width": 8.0, "attach": 5, "text": "bold\nitalic"})).unwrap());
    let t = h(&s.execute("text", &json!({"at": [0.0, 0.0], "text": "plain"})).unwrap());
    assert!(s.editing_mtext().is_none(), "nothing running");

    s.start("textedit").unwrap();
    assert!(s.editing_mtext().is_none(), "nothing selected yet");
    s.input(crate::Input::Point(Vec2::new(0.0, 0.0))).unwrap(); // picks the TEXT entity
    assert!(s.editing_mtext().is_none(), "a plain TEXT has no rich in-place editor");
    s.input(crate::Input::Text("still plain".into())).unwrap();
    assert!(matches!(kind(&s, &t), EntityKind::Text(x) if x.value == "still plain"));

    s.input(crate::Input::Point(Vec2::new(3.0, 4.0))).unwrap(); // picks the MTEXT entity
    let editing = s.editing_mtext().expect("selecting an existing MTEXT opens the in-place editor");
    assert!(near(editing.insert.xy(), 3.0, 4.0));
    assert_eq!(editing.height, 0.5);
    assert_eq!(editing.width, 8.0);
    assert_eq!(editing.attach, 5);
    assert_eq!(editing.contents, "bold\\Pitalic", "seeded with the entity's real current contents, not empty");

    // Committing one new text (as the canvas editor's OK button sends) finishes the edit; the
    // editor state is gone again and the entity's own position/height/width/attach are untouched.
    s.input(crate::Input::Text("changed\\Pcontent".into())).unwrap();
    assert!(s.editing_mtext().is_none());
    let EntityKind::MText(after) = kind(&s, &m) else { panic!("still an MTEXT") };
    assert_eq!(after.contents, "changed\\Pcontent");
    assert!(near(after.insert.xy(), 3.0, 4.0));
    assert_eq!(after.height, 0.5);
    assert_eq!(after.width, 8.0);
    assert_eq!(after.attach, 5);
}

/// The content TEXTEDIT writes into an existing MTEXT via the in-place editor is not just
/// session state: it is the entity's real `contents`, so it survives a DXF export/import
/// round trip exactly like any other edit to the drawing.
#[test]
fn textedit_on_an_existing_mtext_round_trips_through_dxf() {
    let mut s = Session::new();
    let m = h(&s.execute("mtext", &json!({"at": [3.0, 4.0], "height": 0.5, "width": 8.0, "text": "before"})).unwrap());

    s.start("textedit").unwrap();
    s.input(crate::Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.editing_mtext().is_some());
    s.input(crate::Input::Text("after\\Pedit".into())).unwrap();
    assert!(s.editing_mtext().is_none());

    let EntityKind::MText(before_save) = kind(&s, &m) else { panic!("still an MTEXT") };
    assert_eq!(before_save.contents, "after\\Pedit");

    let bytes = cadcraft_io::write(s.doc().unwrap(), "roundtrip.dxf").unwrap();
    let reopened = cadcraft_io::read(&bytes, "roundtrip.dxf").unwrap();
    let found = reopened.model.iter().find_map(|e| match &e.kind {
        EntityKind::MText(t) if t.contents == "after\\Pedit" => Some(t.clone()),
        _ => None,
    });
    let after_load = found.expect("the edited contents must survive a DXF write/read round trip");
    assert!(near(after_load.insert.xy(), 3.0, 4.0));
    assert_eq!(after_load.height, 0.5);
    assert_eq!(after_load.width, 8.0);
}

/// Cancelling TEXTEDIT (Escape, modelled as `Session::cancel`) while the in-place editor is
/// open on an existing MTEXT leaves the entity's contents, position, height, width and attach
/// exactly as they were -- nothing is committed, and `editing_mtext()` clears the same way it
/// does on a normal commit.
#[test]
fn textedit_cancel_leaves_the_existing_mtext_unchanged() {
    let mut s = Session::new();
    let m = h(&s.execute("mtext", &json!({"at": [3.0, 4.0], "height": 0.5, "width": 8.0, "attach": 5, "text": "original"})).unwrap());

    s.start("textedit").unwrap();
    s.input(crate::Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.editing_mtext().is_some(), "the in-place editor is open on the existing MTEXT");

    s.cancel();
    assert!(s.editing_mtext().is_none(), "cancelling closes the in-place editor");
    assert!(s.running.is_none(), "TEXTEDIT itself is no longer running");
    let EntityKind::MText(after) = kind(&s, &m) else { panic!("still an MTEXT") };
    assert_eq!(after.contents, "original", "cancel must not commit any edit");
    assert!(near(after.insert.xy(), 3.0, 4.0));
    assert_eq!(after.height, 0.5);
    assert_eq!(after.width, 8.0);
    assert_eq!(after.attach, 5);
}

/// TEXTEDIT with nothing selected and nothing pre-selected in the drawing: the JSON form is
/// refused cleanly (not a panic, not a silent no-op) because `targets` has no handle to resolve,
/// and the interactive form simply has nothing to act on and can be exited with Enter.
#[test]
fn textedit_with_no_selection_is_refused_or_ends_cleanly() {
    let mut s = Session::new();
    // JSON form, no `handle`/`handles`, nothing pre-selected: a clean error, not a panic.
    let err = s.execute("textedit", &json!({"text": "x"})).unwrap_err().to_string();
    assert!(!err.is_empty());

    // Interactive form: nothing picked yet, Enter ends TEXTEDIT without touching the drawing.
    s.start("textedit").unwrap();
    assert!(s.editing_mtext().is_none());
    s.input(crate::Input::Enter).unwrap();
    assert!(s.running.is_none());
    assert!(s.doc().unwrap().model.is_empty(), "nothing was created or changed");
}

/// A hostile handle (one that never existed) given directly in the JSON form is refused with
/// an error rather than panicking, exactly like any other TEXTEDIT target.
#[test]
fn textedit_hostile_handle_never_panics() {
    let mut s = Session::new();
    assert!(s.execute("textedit", &json!({"handle": "FFFFFFFF", "text": "x"})).is_err());
    assert!(s.execute("textedit", &json!({"handle": "not-a-handle", "text": "x"})).is_err());
}

/// A TOLERANCE frame has `text_of`/`set_text` but is not an MTEXT, so TEXTEDIT must never
/// expose it to the in-place canvas editor (it would otherwise lose the frame's `{\Fgdt;…}`
/// symbol codes, which that editor's `Formatted` model does not understand).
#[test]
fn textedit_never_opens_the_mtext_editor_for_a_tolerance_frame() {
    let mut s = Session::new();
    let f = h(&s.execute("tolerance", &json!({"at": [1.0, 2.0], "symbol": "flatness", "tol1": "0.1"})).unwrap());
    s.start("textedit").unwrap();
    s.input(crate::Input::Point(Vec2::new(1.0, 2.0))).unwrap();
    assert!(s.editing_mtext().is_none());
    assert!(matches!(kind(&s, &f), EntityKind::Tolerance(_)));
}

// ---------------- OFFSET Erase/Layer/Multiple, ROTATE Reference (docs/gaps.md) ----------------

fn line_at(s: &mut Session, a: [f64; 2], b: [f64; 2]) -> Handle {
    let hex = h(&s.execute("line", &json!({"points": [a, b]})).unwrap());
    Handle::parse_hex(&hex).unwrap()
}

fn line_ab(s: &Session, h: Handle) -> (Vec2, Vec2) {
    match s.doc().unwrap().entity(h).unwrap().kind.clone() {
        EntityKind::Line(l) => (l.a.xy(), l.b.xy()),
        k => panic!("not a line: {k:?}"),
    }
}

/// OFFSET's Erase keyword (command line "e"/"Erase" then "y"/"Yes") actually removes the source
/// entity after a successful offset, instead of just leaving a copy behind.
#[test]
fn offset_erase_keyword_removes_the_source_object() {
    let mut s = Session::new();
    let src = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    for t in ["offset", "e", "y", "1"] {
        s.cmdline(t).unwrap();
    }
    assert_eq!(s.current_prompt().unwrap().message, "Select object to offset");
    s.cmdline("5,0").unwrap(); // pick the source line
    s.cmdline("5,5").unwrap(); // side point above -> offset copy at y=1
    s.cmdline("").unwrap(); // Enter: end OFFSET
    assert!(s.running.is_none());
    assert!(s.doc().unwrap().entity(src).is_none(), "Erase=Yes must delete the source object");
    assert_eq!(s.doc().unwrap().model.len(), 1, "only the offset copy should remain");
    let copy = s.doc().unwrap().model.iter().next().unwrap().handle;
    let (a, b) = line_ab(&s, copy);
    assert!(near(a, 0.0, 1.0) && near(b, 10.0, 1.0), "{a:?} {b:?}");
}

/// Without Erase, the source survives (default is No) -- a control for the test above.
#[test]
fn offset_default_keeps_the_source_object() {
    let mut s = Session::new();
    let src = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    for t in ["offset", "1"] {
        s.cmdline(t).unwrap();
    }
    s.cmdline("5,0").unwrap();
    s.cmdline("5,5").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert!(s.doc().unwrap().entity(src).is_some(), "Erase defaults to No");
    assert_eq!(s.doc().unwrap().model.len(), 2);
}

/// OFFSET's Layer keyword ("l"/"Layer" then "c"/"Current") puts the new copy on CLAYER instead
/// of the source's layer, while the source itself is untouched.
#[test]
fn offset_layer_current_puts_the_copy_on_the_current_layer() {
    let mut s = Session::new();
    let src = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.execute("layer.new", &json!({"name": "DEST"})).unwrap();
    s.execute("setvar", &json!({"name": "CLAYER", "value": "DEST"})).unwrap();
    for t in ["offset", "l", "c", "1"] {
        s.cmdline(t).unwrap();
    }
    s.cmdline("5,0").unwrap();
    s.cmdline("5,5").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    let d = s.doc().unwrap();
    assert_eq!(d.entity(src).unwrap().common.layer, "0", "the source layer is unchanged");
    let copy = d.model.iter().find(|e| e.handle != src).unwrap();
    assert_eq!(copy.common.layer, "DEST", "Layer=Current must put the copy on CLAYER");
}

/// The Layer keyword's default (Source) is a control: the copy lands on the source's own layer.
#[test]
fn offset_layer_source_default_keeps_the_source_layer() {
    let mut s = Session::new();
    let src = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.execute("layer.new", &json!({"name": "DEST"})).unwrap();
    s.execute("setvar", &json!({"name": "CLAYER", "value": "DEST"})).unwrap();
    for t in ["offset", "l", "s", "1"] {
        s.cmdline(t).unwrap();
    }
    s.cmdline("5,0").unwrap();
    s.cmdline("5,5").unwrap();
    s.cmdline("").unwrap();
    let d = s.doc().unwrap();
    let copy = d.model.iter().find(|e| e.handle != src).unwrap();
    assert_eq!(copy.common.layer, "0");
}

/// OFFSET's Multiple keyword keeps offsetting the newest copy at the same distance without
/// re-selecting the object or re-entering the distance, until Enter ends the command.
#[test]
fn offset_multiple_produces_several_copies_from_one_selection() {
    let mut s = Session::new();
    line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    for t in ["offset", "1"] {
        s.cmdline(t).unwrap();
    }
    s.cmdline("5,0").unwrap(); // pick the source line
    s.cmdline("m").unwrap(); // enable Multiple
    s.cmdline("5,5").unwrap(); // offset #1 at y=1
    s.cmdline("5,5").unwrap(); // offset #2, from the new copy at y=1 -> y=2, no re-pick
    s.cmdline("5,5").unwrap(); // offset #3 -> y=3
    s.cmdline("").unwrap(); // Enter: Multiple returns to "Select object to offset" (stays running)
    assert!(s.running.is_some());
    assert_eq!(s.current_prompt().unwrap().message, "Select object to offset");
    s.cmdline("").unwrap(); // Enter again: ends OFFSET
    assert!(s.running.is_none());
    let d = s.doc().unwrap();
    assert_eq!(d.model.len(), 4, "the source plus 3 multiple copies");
    let mut ys: Vec<i64> = d
        .model
        .iter()
        .map(|e| match &e.kind {
            EntityKind::Line(l) => l.a.y.round() as i64,
            k => panic!("not a line: {k:?}"),
        })
        .collect();
    ys.sort_unstable();
    assert_eq!(ys, vec![0, 1, 2, 3], "{ys:?}");
}

/// Hostile input: a garbage keyword at OFFSET's Erase/Layer sub-prompts is rejected, echoed as
/// an error, and the option prompt stays open (never a panic, never silently accepted) so the
/// user can retype a valid answer.
#[test]
fn offset_erase_and_layer_prompts_reject_garbage_without_panicking() {
    let mut s = Session::new();
    line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.cmdline("offset").unwrap();
    s.cmdline("e").unwrap();
    s.cmdline("zzz").unwrap(); // rejected, not a panic
    assert!(s.running.is_some(), "the command keeps running after a rejected keyword");
    assert_eq!(s.current_prompt().unwrap().message, "Erase source object after offsetting?");
    assert!(s.log.last().is_some_and(|m| m.contains("Invalid option keyword")), "{:?}", s.log.last());
    s.cmdline("n").unwrap(); // recovers with a valid answer
    s.cmdline("l").unwrap();
    s.cmdline("???").unwrap();
    assert!(s.running.is_some());
    assert_eq!(s.current_prompt().unwrap().message, "Enter layer option for offset objects");
    s.cancel();
    assert!(s.running.is_none());
}

/// Erase + Layer survive a DXF write/read round trip: the erased source is gone and the new
/// copy's layer is the one OFFSET actually assigned, not just in-memory session state.
#[test]
fn offset_erase_and_layer_survive_a_dxf_round_trip() {
    let mut s = Session::new();
    let src = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.execute("layer.new", &json!({"name": "DEST"})).unwrap();
    s.execute("setvar", &json!({"name": "CLAYER", "value": "DEST"})).unwrap();
    for t in ["offset", "e", "y", "l", "c", "1"] {
        s.cmdline(t).unwrap();
    }
    s.cmdline("5,0").unwrap();
    s.cmdline("5,5").unwrap();
    s.cmdline("").unwrap();
    assert!(s.doc().unwrap().entity(src).is_none());

    let bytes = cadcraft_io::write(s.doc().unwrap(), "offset_roundtrip.dxf").unwrap();
    let reopened = cadcraft_io::read(&bytes, "offset_roundtrip.dxf").unwrap();
    assert_eq!(reopened.model.len(), 1, "the erased source must not come back from the file");
    let copy = reopened.model.iter().next().unwrap();
    assert_eq!(copy.common.layer, "DEST");
}

/// ROTATE's Reference keyword: a reference angle then a new angle rotate by their difference,
/// not by the typed new angle directly (here 150 - 90 = 60 degrees, not 150).
#[test]
fn rotate_reference_turns_by_new_minus_reference() {
    let mut s = Session::new();
    let r = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![r]);
    s.cmdline("rotate").unwrap();
    s.cmdline("0,0").unwrap();
    assert_eq!(s.current_prompt().unwrap().message, "Specify rotation angle");
    s.cmdline("r").unwrap();
    assert_eq!(s.current_prompt().unwrap().message, "Specify the reference angle");
    s.cmdline("90").unwrap();
    assert_eq!(s.current_prompt().unwrap().message, "Specify the new angle");
    s.cmdline("150").unwrap();
    assert!(s.running.is_none());
    let (_, b) = line_ab(&s, r);
    let expect = Vec2::polar(Vec2::new(0.0, 0.0), 10.0, 60f64.to_radians());
    assert!(b.near(expect, 1e-6), "rotated by new-minus-reference (60deg): got {b:?}, want {expect:?}");
}

/// ROTATE Reference from two points (the `Points` keyword) instead of typed angles: the
/// reference is the angle between the two reference points, the new angle from base to the
/// cursor point.
#[test]
fn rotate_reference_from_points() {
    let mut s = Session::new();
    let r = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![r]);
    s.cmdline("rotate").unwrap();
    s.cmdline("0,0").unwrap();
    s.cmdline("r").unwrap();
    s.cmdline("0,0").unwrap(); // reference from point...
    s.cmdline("10,0").unwrap(); // ...to point: reference angle = 0deg
    s.cmdline("p").unwrap(); // Points: new angle from two points too
    s.cmdline("0,0").unwrap();
    s.cmdline("0,10").unwrap(); // new angle = 90deg
    assert!(s.running.is_none());
    let (_, b) = line_ab(&s, r);
    let expect = Vec2::polar(Vec2::new(0.0, 0.0), 10.0, 90f64.to_radians());
    assert!(b.near(expect, 1e-6), "got {b:?}, want {expect:?}");
}

/// Hostile input: the two reference points (or the two `Points` angle points) must differ --
/// rejected and echoed, never a panic, with ROTATE still running afterwards so the user can
/// retype.
#[test]
fn rotate_reference_rejects_degenerate_input_without_panicking() {
    let mut s = Session::new();
    let r = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.set_selection(vec![r]);
    s.cmdline("rotate").unwrap();
    s.cmdline("0,0").unwrap();
    s.cmdline("r").unwrap();
    s.cmdline("0,0").unwrap();
    s.cmdline("0,0").unwrap(); // same point again: rejected, not a panic
    assert!(s.running.is_some(), "the two reference points must differ, but the command keeps running");
    assert_eq!(s.current_prompt().unwrap().message, "Specify second point");
    assert!(s.log.last().is_some_and(|m| m.contains("must differ")), "{:?}", s.log.last());
    s.cancel();
    assert!(s.running.is_none());
}

/// The same Reference behaviour is available to the non-interactive JSON form (programmatic
/// callers never see a dialog or keyword prompt): `angle` is the new absolute angle, `reference`
/// (default 0) is subtracted from it before rotating.
#[test]
fn rotate_json_reference_param_rotates_by_angle_minus_reference() {
    let mut s = Session::new();
    let r = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    s.execute("rotate", &json!({"handle": r.hex(), "base": [0, 0], "angle": 150, "reference": 90})).unwrap();
    let (_, b) = line_ab(&s, r);
    let expect = Vec2::polar(Vec2::new(0.0, 0.0), 10.0, 60f64.to_radians());
    assert!(b.near(expect, 1e-6), "got {b:?}, want {expect:?}");

    // Omitting `reference` keeps today's behaviour: rotate by `angle` directly (reference 0).
    let mut s2 = Session::new();
    let r2 = line_at(&mut s2, [0.0, 0.0], [10.0, 0.0]);
    s2.execute("rotate", &json!({"handle": r2.hex(), "base": [0, 0], "angle": 60})).unwrap();
    let (_, b2) = line_ab(&s2, r2);
    assert!(b2.near(expect, 1e-6), "got {b2:?}, want {expect:?}");
}

/// Hostile JSON params: an `angle`/`reference` combination that overflows to a non-finite turn
/// is a plain `BadParams` error (the JSON form never opens a dialog or re-prompts), never a
/// panic, and the drawing is left untouched.
#[test]
fn rotate_json_reference_hostile_params_never_panic() {
    let mut s = Session::new();
    let r = line_at(&mut s, [0.0, 0.0], [10.0, 0.0]);
    let before = line_ab(&s, r);
    // Both finite JSON numbers, but `angle - reference` overflows f64 to +-infinity.
    assert!(s.execute("rotate", &json!({"handle": r.hex(), "base": [0, 0], "angle": 1e308, "reference": -1e308})).is_err());
    assert!(s.execute("rotate", &json!({"handle": r.hex(), "base": [0, 0], "angle": -1e308, "reference": 1e308})).is_err());
    // A missing/non-numeric `angle` is a plain `BadParams` error, not a panic.
    assert!(s.execute("rotate", &json!({"handle": r.hex(), "base": [0, 0], "angle": "not a number"})).is_err());
    assert_eq!(line_ab(&s, r), before, "a rejected reference/angle must leave the drawing untouched");

    // A non-numeric `reference` is not required, so it just falls back to the default (0):
    // the command succeeds and rotates by `angle` alone, on a separate drawing.
    let mut s2 = Session::new();
    let r2 = line_at(&mut s2, [0.0, 0.0], [10.0, 0.0]);
    s2.execute("rotate", &json!({"handle": r2.hex(), "base": [0, 0], "angle": 90, "reference": "nope"})).unwrap();
    let (_, b2) = line_ab(&s2, r2);
    assert!(b2.near(Vec2::polar(Vec2::new(0.0, 0.0), 10.0, 90f64.to_radians()), 1e-6), "got {b2:?}");
}
