//! Object snap overrides typed at a point prompt (#393): `END`, `MID`, `CEN`, `PER` … apply to the
//! next point only, `NON` turns snapping off for it, and they nest with FROM.

use cadcraft_doc::EntityKind;
use cadcraft_engine::pointmod::snap_candidates;
use cadcraft_engine::snap::{self, mode};
use cadcraft_engine::{Input, Session};
use cadcraft_geom::Vec2;

/// A session with a line 0,0–10,0, a line 10,0–10,10 and a circle at 20,20 radius 3. The
/// default view and window put the snap aperture at 0.125 drawing units.
fn drawing() -> Session {
    let mut s = Session::new();
    s.script("LINE 0,0 10,0 10,10\n\nCIRCLE 20,20 3\n").unwrap();
    assert!(s.running.is_none());
    s
}

/// The last line drawn as (start, end).
fn last_line(s: &Session) -> (Vec2, Vec2) {
    s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some((l.a.xy(), l.b.xy())) } else { None }).last().unwrap()
}

fn near(p: Vec2, x: f64, y: f64) -> bool {
    p.near(Vec2::new(x, y), 1e-9)
}

#[test]
fn typed_overrides_snap_the_next_typed_point() {
    let mut s = drawing();
    s.cmdline("line end").unwrap();
    assert!(s.prompt_text().ends_with("Endpoint of:"), "{}", s.prompt_text());
    assert_eq!(s.snap_override(), Some(mode::END));
    s.cmdline("9.97,0.03").unwrap();
    assert_eq!(s.snap_override(), None, "one pick only");
    s.cmdline("_mid 5.04,-0.02").unwrap();
    s.cmdline("").unwrap();
    let (a, b) = last_line(&s);
    assert!(near(a, 10.0, 0.0) && near(b, 5.0, 0.0), "{a:?} {b:?}");

    // Long names and the transparent prefix; CEN finds the circle's centre.
    s.script("LINE '_center 20.05,19.98\n_endpoint 0.02,0.01\n\n").unwrap();
    let (a, b) = last_line(&s);
    assert!(near(a, 20.0, 20.0) && near(b, 0.0, 0.0), "{a:?} {b:?}");

    // PER from the previous point onto the first line.
    s.script("LINE 3,5 PER 3.02,0.01\n\n").unwrap();
    let (a, b) = last_line(&s);
    assert!(near(a, 3.0, 5.0) && near(b, 3.0, 0.0), "{a:?} {b:?}");
}

#[test]
fn an_override_lasts_one_point_and_non_turns_snapping_off() {
    let mut s = drawing();
    s.script("LINE END 9.97,0.03 9.97,0.03\n\n").unwrap();
    let (a, b) = last_line(&s);
    assert!(near(a, 10.0, 0.0) && near(b, 9.97, 0.03), "the second point is not snapped: {b:?}");

    s.cmdline("line non").unwrap();
    assert_eq!(s.snap_override(), Some(0), "no object snap for the next pick");
    s.cmdline("0.01,0.01").unwrap();
    // A second override replaces the first.
    s.cmdline("mid end 9.99,9.98").unwrap();
    s.cmdline("").unwrap();
    let (a, b) = last_line(&s);
    assert!(near(a, 0.01, 0.01) && near(b, 10.0, 10.0), "{a:?} {b:?}");
    assert!(s.point_mods.is_empty());
}

#[test]
fn nothing_to_snap_to_rejects_the_point() {
    let mut s = drawing();
    s.cmdline("line end 50,50").unwrap();
    assert!(s.log.iter().any(|l| l == "No Endpoint found for specified point."), "{:?}", s.log);
    assert!(s.prompt_text().contains("Specify first point"), "{}", s.prompt_text());
    // A picked point goes through the same override.
    s.cmdline("end").unwrap();
    s.input(Input::Point(Vec2::new(10.04, 9.96))).unwrap();
    assert!(s.prompt_text().contains("Specify next point"), "{}", s.prompt_text());
    assert!(near(s.last_point, 10.0, 10.0));
}

#[test]
fn from_nests_with_a_snap_override() {
    let mut s = drawing();
    s.script("LINE FROM END 10.02,0.01 @0,2\n@5,0\n\n").unwrap();
    let (a, b) = last_line(&s);
    assert!(near(a, 10.0, 2.0) && near(b, 15.0, 2.0), "{a:?} {b:?}");
}

#[test]
fn tab_cycling_candidates_start_with_the_running_snap() {
    let s = drawing();
    let d = s.doc().unwrap();
    let space = s.space();
    let osmode = mode::END | mode::MID | mode::INT | mode::NEA;
    let cursor = Vec2::new(9.95, 0.02);
    let cands = snap_candidates(d, &space, cursor, 0.125, osmode, None, false);
    assert_eq!(cands.first().copied(), snap::osnap(d, &space, cursor, 0.125, osmode, None, false));
    let modes: Vec<u32> = cands.iter().map(|h| h.mode).collect();
    for m in [mode::END, mode::INT, mode::NEA] {
        assert!(modes.contains(&m), "{modes:?}");
    }
    assert!(!modes.contains(&mode::MID), "no midpoint in the aperture");
    assert!(snap_candidates(d, &space, Vec2::new(50.0, 50.0), 0.125, osmode, None, false).is_empty());
}

#[test]
fn tab_cycling_offers_every_overlapping_endpoint_not_just_the_closest() {
    // Two separate lines that share an endpoint at the origin: Tab cycling with Endpoint
    // running must offer both lines' endpoints there, not collapse to the nearest one (U4).
    let mut s = drawing();
    s.script("LINE 0,0 1,5\n\n").unwrap();
    let d = s.doc().unwrap();
    let space = s.space();
    let cursor = Vec2::new(0.02, -0.01);
    let cands = snap_candidates(d, &space, cursor, 0.125, mode::END, None, false);
    let ends: Vec<Vec2> = cands.iter().filter(|h| h.mode == mode::END).map(|h| h.point).collect();
    assert!(ends.iter().any(|p| near(*p, 0.0, 0.0)), "{ends:?}");
    // Every line touching the shared corner also has a far endpoint just outside the aperture;
    // only the near, shared corner is expected inside it (deduped once, not once per line).
    assert_eq!(ends.iter().filter(|p| near(**p, 0.0, 0.0)).count(), 1, "the shared corner must not repeat: {ends:?}");

    // Two distinct, separately reachable endpoints of different objects within one aperture.
    let mut s2 = drawing();
    s2.script("LINE 10,0.02 10,5\n\n").unwrap(); // a new line ending 0.02 from the existing corner 10,0
    let d2 = s2.doc().unwrap();
    let space2 = s2.space();
    let cursor2 = Vec2::new(10.0, 0.01);
    let cands2 = snap_candidates(d2, &space2, cursor2, 0.125, mode::END, None, false);
    let ends2: Vec<Vec2> = cands2.iter().filter(|h| h.mode == mode::END).map(|h| h.point).collect();
    assert!(ends2.iter().any(|p| near(*p, 10.0, 0.0)), "{ends2:?}");
    assert!(ends2.iter().any(|p| near(*p, 10.0, 0.02)), "both nearby endpoints must be offered, not just the closest: {ends2:?}");
}

#[test]
fn tab_cycling_offers_every_nearby_intersection_not_just_the_closest() {
    // Two separate crossing pairs close together: Tab cycling with Intersection running must
    // offer every crossing point near the cursor, not collapse to the closest one (U4).
    let mut s = Session::new();
    s.script("LINE 0,0 10,10\n\nLINE 0,10 10,0\n\nLINE 5.02,4.9 5.02,10\n\nLINE 5,5.02 10,5.02\n\n").unwrap();
    let d = s.doc().unwrap();
    let space = s.space();
    let cursor = Vec2::new(5.01, 5.01);
    let cands = snap_candidates(d, &space, cursor, 0.2, mode::INT, None, false);
    let ints: Vec<Vec2> = cands.iter().filter(|h| h.mode == mode::INT).map(|h| h.point).collect();
    assert!(ints.iter().any(|p| near(*p, 5.0, 5.0)), "{ints:?}");
    assert!(ints.iter().any(|p| near(*p, 5.02, 5.02)), "both nearby crossings must be offered, not just the closest: {ints:?}");
}

#[test]
fn tab_cycling_offers_a_perpendicular_and_nearest_from_each_nearby_line() {
    // Two parallel lines close together: Tab cycling with Perpendicular/Nearest running must
    // offer each line's own candidate point, not just the closest line's (U4).
    let mut s = Session::new();
    s.script("LINE 0,0 10,0\n\nLINE 0,1 10,1\n\n").unwrap();
    let d = s.doc().unwrap();
    let space = s.space();
    let cursor = Vec2::new(5.0, 0.5);
    let base = Vec2::new(5.0, -5.0);

    let per = snap_candidates(d, &space, cursor, 0.6, mode::PER, Some(base), false);
    let per_pts: Vec<Vec2> = per.iter().filter(|h| h.mode == mode::PER).map(|h| h.point).collect();
    assert!(per_pts.iter().any(|p| near(*p, 5.0, 0.0)), "{per_pts:?}");
    assert!(per_pts.iter().any(|p| near(*p, 5.0, 1.0)), "both lines' own perpendicular foot must be offered: {per_pts:?}");

    let nea = snap_candidates(d, &space, cursor, 0.6, mode::NEA, None, false);
    let nea_pts: Vec<Vec2> = nea.iter().filter(|h| h.mode == mode::NEA).map(|h| h.point).collect();
    assert!(nea_pts.iter().any(|p| near(*p, 5.0, 0.0)), "{nea_pts:?}");
    assert!(nea_pts.iter().any(|p| near(*p, 5.0, 1.0)), "both lines' own nearest point must be offered: {nea_pts:?}");
}

#[test]
fn tab_cycling_offers_a_tangent_from_each_nearby_circle() {
    // Two overlapping circles: Tab cycling with Tangent running from a base point must offer
    // each circle's own tangent point, not just the closest circle's (U4).
    let mut s = Session::new();
    s.script("CIRCLE 5,5 2\n\nCIRCLE 5,5.1 1\n\n").unwrap();
    let d = s.doc().unwrap();
    let space = s.space();
    let cursor = Vec2::new(5.0, 5.0);
    let base = Vec2::new(5.0, -5.0);
    let cands = snap_candidates(d, &space, cursor, 10.0, mode::TAN, Some(base), false);
    let tan_pts: Vec<Vec2> = cands.iter().filter(|h| h.mode == mode::TAN).map(|h| h.point).collect();

    // What each circle alone would offer (its own single closest tangent point).
    let mut s1 = Session::new();
    s1.script("CIRCLE 5,5 2\n\n").unwrap();
    let p1 = snap::osnap(s1.doc().unwrap(), &s1.space(), cursor, 10.0, mode::TAN, Some(base), false).unwrap().point;
    let mut s2 = Session::new();
    s2.script("CIRCLE 5,5.1 1\n\n").unwrap();
    let p2 = snap::osnap(s2.doc().unwrap(), &s2.space(), cursor, 10.0, mode::TAN, Some(base), false).unwrap().point;

    assert!(!p1.near(p2, 1e-6), "test circles must give distinct tangent points: {p1:?} {p2:?}");
    assert!(tan_pts.iter().any(|p| p.near(p1, 1e-6)), "{tan_pts:?}");
    assert!(tan_pts.iter().any(|p| p.near(p2, 1e-6)), "both circles' own tangent point must be offered: {tan_pts:?}");
}

#[test]
fn a_command_keyword_wins_over_a_snap_word() {
    let mut s = drawing();
    // ARC's Center keyword is still `cen`; `_cen` is the override.
    s.cmdline("arc cen").unwrap();
    assert!(s.prompt_text().contains("center"), "{}", s.prompt_text());
    assert!(s.point_mods.is_empty());
    s.cancel();
    s.cmdline("arc _cen").unwrap();
    assert!(s.prompt_text().ends_with("Center of:"), "{}", s.prompt_text());
}
