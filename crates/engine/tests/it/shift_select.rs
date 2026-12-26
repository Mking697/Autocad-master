//! Shift held during a pick (`Session::shift_down`, the same UI-modifier pattern as ARC's
//! `ctrl_down`; see `arc_ctrl_direction.rs`): TRIM/EXTEND's "shift-select to extend"/
//! "shift-select to trim" swaps the operation for that one pick, and FILLET/CHAMFER's
//! "shift-select to apply corner" joins the two objects with a sharp corner without touching
//! the remembered FILLETRAD/CHAMFERA/CHAMFERB/CHAMFERC/CHAMFERD. The prompts have advertised
//! both in their own text all along; neither was wired to real behaviour until now.

use cadcraft_engine::doc::EntityKind;
use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{Input, Session};
use serde_json::json;

fn lines(s: &Session) -> Vec<((f64, f64), (f64, f64))> {
    s.doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(((l.a.x, l.a.y), (l.b.x, l.b.y))) } else { None })
        .collect()
}

fn arcs(s: &Session) -> usize {
    s.doc().unwrap().model.iter().filter(|e| matches!(e.kind, EntityKind::Arc(_))).count()
}

fn line_near(s: &Session, a: (f64, f64), b: (f64, f64)) -> bool {
    let close = |(x1, y1): (f64, f64), (x2, y2): (f64, f64)| (x1 - x2).abs() < 1e-9 && (y1 - y2).abs() < 1e-9;
    lines(s).iter().any(|&(p, q)| (close(p, a) && close(q, b)) || (close(p, b) && close(q, a)))
}

/// A short horizontal line that stops well before a vertical boundary line at x=10.
fn trim_setup() -> Session {
    let mut s = Session::new();
    // Standard mode (TRIMEXTENDMODE = 0): a trim that finds no cutting edge errors instead of
    // Quick mode's "erase the object", which would make the swap-to-extend case moot.
    s.execute("setvar", &json!({ "name": "TRIMEXTENDMODE", "value": 0 })).unwrap();
    s.cmdline("LINE 0,0 8,0").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("LINE 10,-5 10,5").unwrap();
    s.cmdline("").unwrap();
    s
}

#[test]
fn trim_shift_select_extends_to_the_edge_instead_of_trimming() {
    let mut s = trim_setup();
    s.cmdline("trim").unwrap();
    // Standard mode asks for cutting edges first; Enter with none picked means "select all".
    assert!(s.prompt_text().contains("Select objects"), "{}", s.prompt_text());
    s.input(Input::Enter).unwrap();
    assert!(s.prompt_text().contains("shift-select to extend"), "{}", s.prompt_text());
    // Without Shift, a pick on the short line (which never reaches the boundary) finds nothing
    // to trim against and only echoes an error; the line is untouched.
    s.input(Input::Point(Vec2::new(7.0, 0.0))).unwrap();
    assert!(line_near(&s, (0.0, 0.0), (8.0, 0.0)), "{:?}", lines(&s));
    assert!(s.log.iter().any(|l| l.contains("intersect")), "{:?}", s.log);
    // With Shift held, the same pick extends it to the boundary instead.
    s.shift_down = true;
    s.input(Input::Point(Vec2::new(7.0, 0.0))).unwrap();
    s.shift_down = false;
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(line_near(&s, (0.0, 0.0), (10.0, 0.0)), "{:?}", lines(&s));
}

/// A horizontal line already crossing a vertical boundary line at x=10.
fn extend_setup() -> Session {
    let mut s = Session::new();
    s.execute("setvar", &json!({ "name": "TRIMEXTENDMODE", "value": 0 })).unwrap();
    s.cmdline("LINE 0,0 12,0").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("LINE 10,-5 10,5").unwrap();
    s.cmdline("").unwrap();
    s
}

#[test]
fn extend_shift_select_trims_at_the_edge_instead_of_extending() {
    let mut s = extend_setup();
    s.cmdline("extend").unwrap();
    s.input(Input::Enter).unwrap();
    assert!(s.prompt_text().contains("shift-select to trim"), "{}", s.prompt_text());
    // Without Shift, extending a line that already crosses the boundary has nowhere further to
    // go and only echoes an error; the line is untouched.
    s.input(Input::Point(Vec2::new(11.0, 0.0))).unwrap();
    assert!(line_near(&s, (0.0, 0.0), (12.0, 0.0)), "{:?}", lines(&s));
    assert!(s.log.iter().any(|l| l.contains("intersect")), "{:?}", s.log);
    // With Shift held, the same pick trims it back to the boundary instead.
    s.shift_down = true;
    s.input(Input::Point(Vec2::new(11.0, 0.0))).unwrap();
    s.shift_down = false;
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(line_near(&s, (0.0, 0.0), (10.0, 0.0)), "{:?}", lines(&s));
}

/// A horizontal line through a vertical one, crossing at (10,0), far enough from both ends.
fn corner() -> Session {
    let mut s = Session::new();
    for l in ["0,0 12,0", "10,-2 10,12"] {
        s.cmdline(&format!("LINE {l}")).unwrap();
        s.cmdline("").unwrap();
    }
    s
}

#[test]
fn fillet_shift_select_applies_a_sharp_corner_without_changing_filletrad() {
    let mut s = corner();
    s.execute("setvar", &json!({ "name": "FILLETRAD", "value": 5.0 })).unwrap();
    s.cmdline("fillet").unwrap();
    s.input(Input::Point(Vec2::new(5.0, 0.0))).unwrap();
    assert!(s.prompt_text().contains("shift-select to apply corner"), "{}", s.prompt_text());
    s.shift_down = true;
    s.input(Input::Point(Vec2::new(10.0, 5.0))).unwrap();
    s.shift_down = false;
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(arcs(&s), 0, "no arc: a sharp corner, not a 5-radius fillet");
    assert!(line_near(&s, (0.0, 0.0), (10.0, 0.0)) && line_near(&s, (10.0, 0.0), (10.0, 12.0)), "{:?}", lines(&s));
    assert_eq!(s.doc().unwrap().header.f64("FILLETRAD", 0.0), 5.0, "the remembered radius must not change");
}

#[test]
fn trim_crossing_shift_select_extends_instead_of_trimming() {
    let mut s = trim_setup();
    s.cmdline("trim").unwrap();
    s.input(Input::Enter).unwrap();
    assert!(s.prompt_text().contains("shift-select to extend"), "{}", s.prompt_text());
    // A crossing window around the short line, nowhere near the boundary, finds nothing to
    // trim against without Shift and only echoes an error; the line is untouched.
    s.input(Input::Keyword("Crossing".into())).unwrap();
    s.input(Input::Point(Vec2::new(5.0, -1.0))).unwrap();
    s.input(Input::Point(Vec2::new(7.0, 1.0))).unwrap();
    assert!(line_near(&s, (0.0, 0.0), (8.0, 0.0)), "{:?}", lines(&s));
    assert!(s.log.iter().any(|l| l.contains("intersect")), "{:?}", s.log);
    // With Shift held, the very same crossing window extends it to the boundary instead.
    s.shift_down = true;
    s.input(Input::Keyword("Crossing".into())).unwrap();
    s.input(Input::Point(Vec2::new(5.0, -1.0))).unwrap();
    s.input(Input::Point(Vec2::new(7.0, 1.0))).unwrap();
    s.shift_down = false;
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(line_near(&s, (0.0, 0.0), (10.0, 0.0)), "{:?}", lines(&s));
}

#[test]
fn extend_fence_shift_select_trims_instead_of_extending() {
    let mut s = extend_setup();
    s.cmdline("extend").unwrap();
    s.input(Input::Enter).unwrap();
    assert!(s.prompt_text().contains("shift-select to trim"), "{}", s.prompt_text());
    // A fence crossing the already-past-boundary line finds nowhere further to extend without
    // Shift and only echoes an error; the line is untouched.
    s.input(Input::Keyword("Fence".into())).unwrap();
    s.input(Input::Point(Vec2::new(11.0, -2.0))).unwrap();
    s.input(Input::Point(Vec2::new(11.0, 2.0))).unwrap();
    s.input(Input::Enter).unwrap();
    assert!(line_near(&s, (0.0, 0.0), (12.0, 0.0)), "{:?}", lines(&s));
    assert!(s.log.iter().any(|l| l.contains("intersect")), "{:?}", s.log);
    // With Shift held, the same fence trims it back to the boundary instead.
    s.shift_down = true;
    s.input(Input::Keyword("Fence".into())).unwrap();
    s.input(Input::Point(Vec2::new(11.0, -2.0))).unwrap();
    s.input(Input::Point(Vec2::new(11.0, 2.0))).unwrap();
    s.input(Input::Enter).unwrap();
    s.shift_down = false;
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(line_near(&s, (0.0, 0.0), (10.0, 0.0)), "{:?}", lines(&s));
}

#[test]
fn chamfer_shift_select_applies_a_sharp_corner_without_changing_chamfer_settings() {
    let mut s = corner();
    s.execute("setvar", &json!({ "name": "CHAMFERA", "value": 2.0 })).unwrap();
    s.execute("setvar", &json!({ "name": "CHAMFERB", "value": 3.0 })).unwrap();
    s.cmdline("chamfer").unwrap();
    s.input(Input::Point(Vec2::new(5.0, 0.0))).unwrap();
    assert!(s.prompt_text().contains("shift-select to apply corner"), "{}", s.prompt_text());
    s.shift_down = true;
    s.input(Input::Point(Vec2::new(10.0, 5.0))).unwrap();
    s.shift_down = false;
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert!(line_near(&s, (0.0, 0.0), (10.0, 0.0)) && line_near(&s, (10.0, 0.0), (10.0, 12.0)), "{:?}", lines(&s));
    let d = s.doc().unwrap();
    assert_eq!((d.header.f64("CHAMFERA", 0.0), d.header.f64("CHAMFERB", 0.0)), (2.0, 3.0), "the remembered distances must not change");
}
