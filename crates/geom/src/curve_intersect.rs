//! Exact curve-curve intersection for ellipses and splines (the remaining Top-10 #3 cases that
//! `intersect.rs`'s `line_ellipse`/`circle_circle` don't cover: ellipse∩ellipse, ellipse∩spline,
//! spline∩spline).
//!
//! An ellipse (or elliptical arc) converts losslessly to a rational quadratic B-spline via
//! [`Spline::from_ellipse`] (proved exact by `nurbs.rs`'s `conic_arcs_are_exact` test: every
//! sample satisfies the ellipse equation to 1e-9). That means ellipse∩ellipse and ellipse∩spline
//! both reduce to the one general problem, spline∩spline, which is solved the standard CAD-kernel
//! way: decompose each curve into Bézier pieces, recursively subdivide pairs of pieces (de
//! Casteljau, done in the curve's own homogeneous coordinates so the subdivision is exact for
//! rational pieces too), and prune pairs whose control-polygon bounding boxes don't overlap. A
//! rational Bézier curve always lies within the convex hull — and so within the bounding box — of
//! its *projected* control points when every weight is non-negative (true for every weight this
//! crate produces: `basis`/NURBS evaluation never negates a weight), so the box test never throws
//! away a real crossing. Once a pair of boxes has both shrunk below the tolerance, their midpoint
//! parameters seed a two-variable Newton iteration on the real curves (exact derivatives from
//! `Spline::derivative`) that converges to machine precision — this is the "exact, not more
//! segments" bar the project's Top-10 #3 entry asks for: the box search only *locates* each root,
//! Newton's method is what actually solves `A(ta) = B(tb)`.
//!
//! Two curves that run along the same locus for a stretch (most commonly two identical ellipses)
//! have infinitely many common points, not a finite set; like `circle_circle`'s identical-circle
//! case, that is reported as no intersections rather than an arbitrary sample of them. A cheap
//! sample-and-closest-point check catches the explicit, commonly-hit case of two coincident full
//! ellipses up front. For splines, no such short-circuit exists; a shared recursion-and-candidate
//! budget bounds the work instead (see `MAX_CANDIDATES`/the node budget in `subdivide`), so a
//! pathological near-coincident pair returns a capped, still-correct-up-to-the-cap set rather than
//! hanging or exhausting memory.

use crate::{Bounds2, EPS, Ellipse, Spline, TAU, Vec2};

/// A homogeneous control point: (w·P, w). Mirrors `nurbs.rs`'s private `H` type; duplicated here
/// (a two-line lerp/divide) rather than exposed crate-wide, since the two modules' use of it
/// never needs to interoperate beyond the plain `(Vec2, f64)` tuples `bezier_pieces_for_curves`
/// already hands across.
type H = (Vec2, f64);

fn hlerp(a: H, b: H, t: f64) -> H {
    (a.0 * (1.0 - t) + b.0 * t, a.1 * (1.0 - t) + b.1 * t)
}

fn hpoint(h: H) -> Vec2 {
    if h.1.abs() > 1e-300 { h.0 / h.1 } else { h.0 }
}

/// One Bézier piece being subdivided: its current homogeneous control points and the parameter
/// range `[t0, t1]` it covers in the original curve's own domain.
#[derive(Clone)]
struct Piece {
    h: Vec<H>,
    t0: f64,
    t1: f64,
}

fn piece_bounds(p: &Piece) -> Bounds2 {
    Bounds2::from_points(p.h.iter().map(|h| hpoint(*h)))
}

/// De Casteljau split of a (possibly rational) Bézier piece at local parameter `s` in `[0, 1]`,
/// in homogeneous coordinates so the split is exact for rational pieces. `None` on a piece too
/// short to split or a non-finite split point, never a panic (every index is bounds-checked).
fn split_piece(p: &Piece, s: f64) -> Option<(Piece, Piece)> {
    let n = p.h.len();
    if n < 2 || !s.is_finite() {
        return None;
    }
    let mut tri = p.h.clone();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    left.push(*tri.first()?);
    right.push(*tri.get(n - 1)?);
    for r in 1..n {
        let m = n.checked_sub(r)?;
        for i in 0..m {
            let a = *tri.get(i)?;
            let b = *tri.get(i + 1)?;
            *tri.get_mut(i)? = hlerp(a, b, s);
        }
        left.push(*tri.first()?);
        right.push(*tri.get(m - 1)?);
    }
    let tm = p.t0 + (p.t1 - p.t0) * s;
    if !tm.is_finite() {
        return None;
    }
    Some((Piece { h: left, t0: p.t0, t1: tm }, Piece { h: right, t0: tm, t1: p.t1 }))
}

/// Most candidate root-pairs collected before giving up on a piece-pair (a wildly oscillating or
/// near-coincident pair of curves could otherwise produce unbounded output).
const MAX_CANDIDATES: usize = 512;
/// Most subdivision levels for one piece-pair: `2^-MAX_DEPTH` of the original parameter range is
/// far below any drafting tolerance, so hitting this cap means the pair never isolated (most
/// often true overlap, not a missed root).
const MAX_DEPTH: u32 = 36;

/// Recursively bisect whichever of `a`/`b` currently has the larger bounding-box extent (so the
/// branching factor is 2 per level, not 4), pruning pairs whose boxes don't overlap within `tol`.
/// `budget` is a hard cap on total node visits shared across the whole curve pair — the actual
/// safety net against runaway recursion on hostile or coincident input, independent of `MAX_DEPTH`
/// or the per-piece-pair candidate cap.
fn subdivide(a: Piece, b: Piece, tol: f64, depth: u32, budget: &mut usize, out: &mut Vec<(f64, f64)>) {
    if *budget == 0 || out.len() >= MAX_CANDIDATES {
        return;
    }
    *budget -= 1;
    let (ba, bb) = (piece_bounds(&a), piece_bounds(&b));
    if ba.is_empty() || bb.is_empty() || !ba.expand(tol).intersects(&bb.expand(tol)) {
        return;
    }
    let extent = |x: &Bounds2| x.width().max(x.height());
    let (ea, eb) = (extent(&ba), extent(&bb));
    if depth >= MAX_DEPTH || (ea <= tol && eb <= tol) {
        out.push(((a.t0 + a.t1) * 0.5, (b.t0 + b.t1) * 0.5));
        return;
    }
    if ea >= eb {
        let Some((al, ar)) = split_piece(&a, 0.5) else { return };
        subdivide(al, b.clone(), tol, depth + 1, budget, out);
        subdivide(ar, b, tol, depth + 1, budget, out);
    } else {
        let Some((bl, br)) = split_piece(&b, 0.5) else { return };
        subdivide(a.clone(), bl, tol, depth + 1, budget, out);
        subdivide(a, br, tol, depth + 1, budget, out);
    }
}

/// Two-variable Newton polish of a subdivision candidate to the true root of `A(ta) - B(tb) = 0`,
/// using the curves' exact derivatives. `None` if the iteration doesn't converge to within a
/// tolerance scaled to the curves' own size (a genuinely false candidate, or a singular Jacobian
/// at a non-transversal crossing that the subdivision estimate already bounds well enough).
fn polish(a: &Spline, b: &Spline, ta0: f64, tb0: f64) -> Option<(f64, f64, Vec2)> {
    if !(ta0.is_finite() && tb0.is_finite()) {
        return None;
    }
    let (alo, ahi) = a.domain();
    let (blo, bhi) = b.domain();
    let mut ta = ta0.clamp(alo, ahi);
    let mut tb = tb0.clamp(blo, bhi);
    for _ in 0..25 {
        let (pa, pb) = (a.eval(ta), b.eval(tb));
        let r = pa - pb;
        if !r.is_finite() {
            return None;
        }
        if r.len() < 1e-13 {
            break;
        }
        let (da, db) = (a.derivative(ta), b.derivative(tb));
        let (m00, m01, m10, m11) = (da.x, -db.x, da.y, -db.y);
        let det = m00 * m11 - m01 * m10;
        if !(det.is_finite()) || det.abs() < 1e-18 {
            break;
        }
        let dta = ((-r.x) * m11 - m01 * (-r.y)) / det;
        let dtb = (m00 * (-r.y) - (-r.x) * m10) / det;
        if !(dta.is_finite() && dtb.is_finite()) {
            break;
        }
        ta = (ta + dta).clamp(alo, ahi);
        tb = (tb + dtb).clamp(blo, bhi);
    }
    let (pa, pb) = (a.eval(ta), b.eval(tb));
    let d = pa.dist(pb);
    let accept = 1e-6 * curve_scale(a).max(curve_scale(b)).max(1.0);
    (d.is_finite() && d <= accept).then_some((ta, tb, pa.mid(pb)))
}

fn curve_scale(s: &Spline) -> f64 {
    Bounds2::from_points(s.control.iter().copied()).width().max(Bounds2::from_points(s.control.iter().copied()).height()).max(1.0)
}

fn default_tol(a: &Spline, b: &Spline) -> f64 {
    1e-9 * curve_scale(a).max(curve_scale(b))
}

fn dedupe(v: Vec<(f64, f64, Vec2)>) -> Vec<(f64, f64, Vec2)> {
    let scale = v.iter().fold(1.0f64, |m, (_, _, p)| m.max(p.x.abs()).max(p.y.abs()));
    let merge_tol = 1e-6 * scale;
    let mut out: Vec<(f64, f64, Vec2)> = Vec::with_capacity(v.len());
    'items: for item in v {
        for kept in &out {
            if kept.2.dist(item.2) < merge_tol {
                continue 'items;
            }
        }
        out.push(item);
    }
    out
}

/// All intersections between two splines: (point, parameter on `a`, parameter on `b`).
fn curve_curve_raw(a: &Spline, b: &Spline, tol: f64) -> Vec<(f64, f64, Vec2)> {
    if !a.is_valid() || !b.is_valid() || !(tol.is_finite() && tol > 0.0) {
        return Vec::new();
    }
    let (Some(pa), Some(pb)) = (a.bezier_pieces_for_curves(), b.bezier_pieces_for_curves()) else {
        return Vec::new();
    };
    if pa.is_empty() || pb.is_empty() || pa.len().saturating_mul(pb.len()) > 4096 {
        // A spline decomposed into an absurd number of Bézier pieces (extreme knot multiplicity)
        // would make even pairing them up too expensive; report no intersections rather than
        // hang, consistent with capping work on hostile input rather than refusing it outright.
        return Vec::new();
    }
    let mut raw: Vec<(f64, f64)> = Vec::new();
    let mut budget: usize = 200_000;
    'pairs: for (ca, t0a, t1a) in &pa {
        for (cb, t0b, t1b) in &pb {
            if raw.len() >= MAX_CANDIDATES || budget == 0 {
                break 'pairs;
            }
            let pa_piece = Piece { h: ca.clone(), t0: *t0a, t1: *t1a };
            let pb_piece = Piece { h: cb.clone(), t0: *t0b, t1: *t1b };
            subdivide(pa_piece, pb_piece, tol, 0, &mut budget, &mut raw);
        }
    }
    let polished: Vec<(f64, f64, Vec2)> = raw.into_iter().filter_map(|(ta, tb)| polish(a, b, ta, tb)).collect();
    dedupe(polished)
}

/// Exact intersections between two splines (NURBS or plain B-splines): recursive Bézier
/// subdivision located, then Newton-polished to machine precision. Returns (point, parameter on
/// `a`, parameter on `b`) for each crossing; empty on invalid input or (by convention, as for
/// `circle_circle`'s identical circles) two curves that coincide over a stretch rather than cross
/// at isolated points.
pub fn spline_spline(a: &Spline, b: &Spline) -> Vec<(Vec2, f64, f64)> {
    let tol = default_tol(a, b);
    curve_curve_raw(a, b, tol).into_iter().map(|(ta, tb, p)| (p, ta, tb)).collect()
}

/// Exact intersections between an ellipse (or elliptical arc) and a spline: the ellipse converts
/// losslessly to a rational spline (`Spline::from_ellipse`) and the general spline∩spline solver
/// runs on the pair; each hit's ellipse parameter is recovered exactly from the point with
/// [`Ellipse::param_of`] (an exact `atan2` in the ellipse's own frame, not a re-derivation).
/// Returns (point, parameter on `e`, parameter on `s`).
pub fn ellipse_spline(e: &Ellipse, s: &Spline) -> Vec<(Vec2, f64, f64)> {
    let Some(es) = Spline::from_ellipse(e) else { return Vec::new() };
    let tol = default_tol(&es, s);
    curve_curve_raw(&es, s, tol).into_iter().map(|(_, tb, p)| (p, e.param_of(p), tb)).collect()
}

/// True when `e1`/`e2` are the same full ellipse (coincident, not just intersecting): both full,
/// centres coincide, and twelve evenly-spaced sample points on `e1` all land on `e2` within
/// tolerance via `e2`'s own exact closest-point search. Deliberately narrow (partial-arc
/// coincidence isn't special-cased) — it only needs to catch the common, explicitly-required
/// "two identical ellipses" case cheaply, before the general solver would otherwise spend its
/// whole candidate/node budget on a curve pair with no isolated intersection points at all.
fn coincident_ellipses(e1: &Ellipse, e2: &Ellipse) -> bool {
    if !(e1.is_full() && e2.is_full()) {
        return false;
    }
    let a = e1.major.len();
    if !(a.is_finite() && a > EPS) {
        return false;
    }
    let scale = a.max(e2.major.len()).max(1.0);
    if e1.center.dist(e2.center) > 1e-7 * scale {
        return false;
    }
    (0..12).all(|i| {
        let t = TAU * f64::from(i) / 12.0;
        let p = e1.at_param(t);
        e2.closest(p).dist(p) <= 1e-6 * scale
    })
}

/// Exact intersections between two ellipses (or elliptical arcs): both convert losslessly to
/// rational splines and the general spline∩spline solver runs on the pair, with each hit's
/// parameter on each ellipse recovered exactly via [`Ellipse::param_of`]. Returns (point,
/// parameter on `e1`, parameter on `e2`). Two coincident full ellipses report no intersections
/// (see [`coincident_ellipses`]), matching `circle_circle`'s convention for identical circles.
pub fn ellipse_ellipse(e1: &Ellipse, e2: &Ellipse) -> Vec<(Vec2, f64, f64)> {
    if coincident_ellipses(e1, e2) {
        return Vec::new();
    }
    let (Some(s1), Some(s2)) = (Spline::from_ellipse(e1), Spline::from_ellipse(e2)) else {
        return Vec::new();
    };
    let tol = default_tol(&s1, &s2);
    curve_curve_raw(&s1, &s2, tol).into_iter().map(|(_, _, p)| (p, e1.param_of(p), e2.param_of(p))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Spline as S;

    fn circle(center: Vec2, r: f64) -> Ellipse {
        Ellipse::full(center, Vec2::new(r, 0.0), 1.0)
    }

    #[test]
    fn two_circles_as_ellipses_match_the_analytic_crossing() {
        // r=5 circles centred 8 apart: crossings at (4, ±3) by the classic 3-4-5 triangle.
        let (a, b) = (circle(Vec2::ZERO, 5.0), circle(Vec2::new(8.0, 0.0), 5.0));
        let mut hits = ellipse_ellipse(&a, &b);
        assert_eq!(hits.len(), 2, "{hits:?}");
        hits.sort_by(|p, q| p.0.y.partial_cmp(&q.0.y).unwrap_or(std::cmp::Ordering::Equal));
        assert!(hits[0].0.near(Vec2::new(4.0, -3.0), 1e-6), "{:?}", hits[0]);
        assert!(hits[1].0.near(Vec2::new(4.0, 3.0), 1e-6), "{:?}", hits[1]);
        // Each hit's own ellipse parameter actually reproduces the point on that ellipse.
        for (p, ta, tb) in &hits {
            assert!(a.at_param(*ta).near(*p, 1e-6));
            assert!(b.at_param(*tb).near(*p, 1e-6));
        }
    }

    #[test]
    fn tangent_circles_meet_at_one_point() {
        let (a, b) = (circle(Vec2::ZERO, 5.0), circle(Vec2::new(10.0, 0.0), 5.0));
        let hits = ellipse_ellipse(&a, &b);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].0.near(Vec2::new(5.0, 0.0), 1e-5), "{:?}", hits[0]);
    }

    #[test]
    fn non_intersecting_ellipses_find_nothing() {
        let (a, b) = (circle(Vec2::ZERO, 1.0), circle(Vec2::new(100.0, 0.0), 1.0));
        assert!(ellipse_ellipse(&a, &b).is_empty());
    }

    #[test]
    fn identical_ellipses_report_no_discrete_intersections() {
        let e = Ellipse::full(Vec2::new(2.0, -1.0), Vec2::new(5.0, 2.0), 0.6);
        let same = e;
        assert!(ellipse_ellipse(&e, &same).is_empty());
        // A copy rotated to a different starting parameter is still the same curve.
        let shifted = Ellipse { start: 1.2, end: 1.2 + TAU, ..e };
        assert!(ellipse_ellipse(&e, &shifted).is_empty());
    }

    #[test]
    fn tilted_ellipses_cross_where_expected() {
        // An axis-aligned ellipse and one rotated 90 degrees (so it's the same shape with major
        // and minor swapped) sharing a centre: they cross where |x/5|^2+|y/2|^2=1 meets
        // |y/5|^2+|x/2|^2=1, i.e. at the four points x=±y with x^2(1/25+1/4)=1.
        let e1 = Ellipse::full(Vec2::ZERO, Vec2::new(5.0, 0.0), 0.4);
        let e2 = Ellipse::full(Vec2::ZERO, Vec2::new(0.0, 5.0), 0.4);
        let hits = ellipse_ellipse(&e1, &e2);
        assert_eq!(hits.len(), 4, "{hits:?}");
        let x: f64 = (1.0f64 / (1.0 / 25.0 + 1.0 / 4.0)).sqrt();
        for (p, _, _) in &hits {
            assert!((p.x.abs() - x).abs() < 1e-6 && (p.y.abs() - x).abs() < 1e-6, "{p:?}");
            assert!((p.x.abs() - p.y.abs()).abs() < 1e-9, "{p:?}");
        }
    }

    #[test]
    fn ellipse_crosses_a_straight_spline_at_the_known_point() {
        let circle = circle(Vec2::ZERO, 5.0);
        let line = S::from_line(Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0), 1);
        let mut hits = ellipse_spline(&circle, &line);
        assert_eq!(hits.len(), 2, "{hits:?}");
        hits.sort_by(|p, q| p.0.x.partial_cmp(&q.0.x).unwrap_or(std::cmp::Ordering::Equal));
        assert!(hits[0].0.near(Vec2::new(-5.0, 0.0), 1e-6));
        assert!(hits[1].0.near(Vec2::new(5.0, 0.0), 1e-6));
        // The spline parameter for the recovered point actually re-evaluates to that point.
        for (p, _, t) in &hits {
            assert!(line.eval(*t).near(*p, 1e-6));
        }
    }

    #[test]
    fn ellipse_tangent_to_a_spline_still_finds_the_touch_point() {
        let circle = circle(Vec2::ZERO, 5.0);
        let line = S::from_line(Vec2::new(-10.0, 5.0), Vec2::new(10.0, 5.0), 1);
        let hits = ellipse_spline(&circle, &line);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].0.near(Vec2::new(0.0, 5.0), 1e-5), "{:?}", hits[0]);
    }

    #[test]
    fn crossing_line_splines_meet_at_the_origin() {
        let a = S::from_line(Vec2::new(-5.0, -5.0), Vec2::new(5.0, 5.0), 1);
        let b = S::from_line(Vec2::new(-5.0, 5.0), Vec2::new(5.0, -5.0), 1);
        let hits = spline_spline(&a, &b);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].0.near(Vec2::ZERO, 1e-9), "{:?}", hits[0]);
    }

    #[test]
    fn non_intersecting_splines_find_nothing() {
        let a = S::from_line(Vec2::ZERO, Vec2::new(1.0, 0.0), 1);
        let b = S::from_line(Vec2::new(0.0, 5.0), Vec2::new(1.0, 5.0), 1);
        assert!(spline_spline(&a, &b).is_empty());
    }

    #[test]
    fn hostile_curve_pairs_never_panic() {
        let degenerate_ellipses = [
            Ellipse::full(Vec2::ZERO, Vec2::ZERO, 1.0),
            Ellipse::full(Vec2::new(f64::NAN, 0.0), Vec2::new(1.0, 0.0), 1.0),
            Ellipse::full(Vec2::ZERO, Vec2::new(f64::INFINITY, 0.0), 1.0),
            Ellipse { center: Vec2::ZERO, major: Vec2::new(5.0, 0.0), ratio: -1.0, start: 0.0, end: 0.0 },
            Ellipse::full(Vec2::ZERO, Vec2::new(1e300, 0.0), 1e-300),
        ];
        let good = circle(Vec2::ZERO, 5.0);
        for e in &degenerate_ellipses {
            let _ = ellipse_ellipse(e, &good);
            let _ = ellipse_ellipse(e, e);
        }
        let degenerate_splines = [
            Spline::default(),
            S::from_line(Vec2::ZERO, Vec2::ZERO, 1),
            {
                let mut s = S::from_line(Vec2::ZERO, Vec2::new(1.0, 0.0), 3);
                s.knots[0] = f64::NAN;
                s
            },
            {
                let mut s = S::from_control(vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(2.0, -1.0)], 2);
                s.weights = vec![1.0, f64::NAN, 1.0];
                s
            },
        ];
        let good_spline = S::from_line(Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0), 1);
        for s in &degenerate_splines {
            let _ = spline_spline(s, &good_spline);
            let _ = spline_spline(s, s);
            let _ = ellipse_spline(&good, s);
        }
        for e in &degenerate_ellipses {
            for s in &degenerate_splines {
                let _ = ellipse_spline(e, s);
            }
        }
    }
}
