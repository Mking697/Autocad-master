//! A genuinely new combination: OFFSET (typed distance, picked side) feeding its own freshly
//! computed, floating-point line straight into TRIM's Fence mode in the very next command —
//! exercising OFFSET's geometry and Fence's own multi-object crossing detection together, not
//! each in isolation (OFFSET's own tests in `offset_move.rs` never run a TRIM afterwards; Fence's
//! own tests in `trim_extend_options.rs` only ever trim hand-typed lines, never an OFFSET
//! result). Chained: OFFSET a vertical line twice (each offset's source is the previous offset's
//! own output, not the original), then one Fence sweep trims all three parallel verticals in a
//! single TRIM, in Quick mode (every visible object, including the unrelated horizontal line, is
//! an implied cutting edge) — checked against the exact analytic corner, not just "no error".

use cadcraft_engine::Session;
use cadcraft_engine::doc::EntityKind;

type Seg = ((f64, f64), (f64, f64));

fn r(v: f64) -> f64 {
    (v * 1e9).round() / 1e9 + 0.0
}

/// Every line, ends in a fixed order (rounded), sorted.
fn lines(s: &Session) -> Vec<Seg> {
    let mut v: Vec<Seg> = s
        .doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(((r(l.a.x), r(l.a.y)), (r(l.b.x), r(l.b.y)))) } else { None })
        .map(|(a, b)| if (a.0, a.1) <= (b.0, b.1) { (a, b) } else { (b, a) })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

#[test]
fn offset_result_feeds_directly_into_a_fence_trim() {
    let mut s = Session::new();
    // A vertical line (0,0)-(0,10) and an unrelated horizontal cutting line at y=5.
    s.cmdline("LINE 0,0 0,10").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("LINE -1,5 5,5").unwrap();
    s.cmdline("").unwrap();
    assert_eq!(lines(&s), vec![((-1.0, 5.0), (5.0, 5.0)), ((0.0, 0.0), (0.0, 10.0))]);

    // Offset the vertical line 2 units right, twice over -- each offset's source is the PREVIOUS
    // offset's own newly computed line, never the original. Picked at y=2, away from the
    // horizontal cutting line at y=5 (picking exactly where the two lines cross would be
    // ambiguous about which object is meant -- a different, uninteresting kind of bug).
    s.script("OFFSET 2 0,2 1,2\n\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    s.script("OFFSET 2 2,2 3,2\n\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(
        lines(&s),
        vec![((-1.0, 5.0), (5.0, 5.0)), ((0.0, 0.0), (0.0, 10.0)), ((2.0, 0.0), (2.0, 10.0)), ((4.0, 0.0), (4.0, 10.0))],
        "two chained offsets give exact lines at x=2 and x=4, both full height"
    );

    // One Fence sweep below the horizontal line, at y=2, crosses all three verticals at once;
    // Quick mode makes every visible object (including the horizontal line) an implied cutting
    // edge, so each vertical trims at its own exact crossing with it (y=5), keeping the upper
    // piece (the pick side) and discarding the lower one.
    s.script("TRIM F -1,2 5,2\n\n\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(
        lines(&s),
        vec![((-1.0, 5.0), (5.0, 5.0)), ((0.0, 5.0), (0.0, 10.0)), ((2.0, 5.0), (2.0, 10.0)), ((4.0, 5.0), (4.0, 10.0))],
        "all three offset verticals trimmed to their exact upper piece in one Fence sweep: {:?}",
        lines(&s)
    );
}

/// The same chain, but the fence sweeps ABOVE the cutting line (y=8): the pick side flips, so
/// the piece KEPT is the lower one this time -- proving the result tracks the pick point's own
/// side of the cutting edge, not merely "something got shortened".
#[test]
fn fence_pick_side_above_the_cutting_edge_keeps_the_lower_piece() {
    let mut s = Session::new();
    s.cmdline("LINE 0,0 0,10").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("LINE -1,5 5,5").unwrap();
    s.cmdline("").unwrap();
    s.script("OFFSET 2 0,2 1,2\n\n").unwrap();

    s.script("TRIM F -1,8 5,8\n\n\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(
        lines(&s),
        vec![((-1.0, 5.0), (5.0, 5.0)), ((0.0, 0.0), (0.0, 5.0)), ((2.0, 0.0), (2.0, 5.0))],
        "picking above the cutting line keeps the lower piece: {:?}",
        lines(&s)
    );
}
