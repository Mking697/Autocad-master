//! Exact-as-possible OFFSET curves for ellipses and splines (the remaining Top-10 #3 offset
//! case): a real curve approximating the true parallel curve to a tight, documented error bound,
//! not a tessellated polyline that only ever touches a chord of the *original* curve.
//!
//! What "exact" honestly means here, stated up front because it differs by curve type:
//!
//! - The offset point at parameter `t` — `curve.at(t) + d * left_unit_normal(t)` — is always
//!   computed in closed form from the curve's own exact position and derivative. That formula
//!   *is* the true analytic offset curve; nothing about locating a point on it is approximate.
//! - For an ellipse, the true offset curve is in general a quartic algebraic curve, not an
//!   ellipse (a circle is the one special case where it is — tested below). There is no "exact
//!   ellipse" to hand back, so [`Ellipse::offset_curve`] adaptively samples the exact formula
//!   above and fits those samples to a B-spline that passes through them, within `tol`.
//! - For a spline, the true offset of a NURBS curve is itself not generally rational/polynomial
//!   at all (Farouki & Neff's classical result — the offset of a rational curve is rational only
//!   for special "Pythagorean-hodograph" cases). [`Spline::offset_curve`] takes the same
//!   adaptive-sample-and-fit approach, which is the accepted industry practice for a general
//!   NURBS offset (every mainstream kernel does this, under names like "approximate offset").
//!
//! Both use the same adaptive sampler (`adaptive_sample`): it bisects the parameter range
//! wherever the true curve's midpoint sags away from the straight chord by more than `tol`
//! (the same flattening criterion `arc_segments` uses for tessellation), so the final point set
//! is dense exactly where the curve bends and sparse where it's nearly straight. The B-spline is
//! then built to interpolate those points exactly (`FitOptions::tolerance = 0.0`): the sampler
//! already did the error-bounding, so the fit should not add more slack on top of it.
//!
//! One more honest limitation, inherent to offsetting *any* curve, not particular to this
//! implementation: the formula above places each offset point correctly relative to the curve
//! point it came from, but for a sufficiently eccentric curve and large enough `d`, the offset
//! can fold over itself (self-intersect) — the nearest point on the *original* curve to some
//! offset point is then no longer the one that generated it. `offset_curve` does not detect or
//! trim this; it returns the curve the formula describes, cusps and all, the same as most CAD
//! kernels' "simple offset" (self-intersection cleanup, where offered, is a separate step).

use crate::spline_fit::FitOptions;
use crate::{Ellipse, Spline, Vec2};

/// Deepest the adaptive sampler bisects one panel: `2^-24` of a parameter span is far below any
/// drafting tolerance, so reaching this on a hostile curve means giving up, not missing detail.
const MAX_SAMPLE_DEPTH: u32 = 24;
/// Most points the sampler ever produces for one offset curve (bounds memory on a pathological
/// input that saturates the error test at every level). High-curvature curves asked for a very
/// tight `tol` legitimately need many samples (chord sag falls off with the *square* of the step,
/// so a curve with curvature ~1 needs on the order of `sqrt(tol)` radians per step); this is sized
/// generously enough that any `tol` down to machine epsilon on a drafting-scale curve converges
/// well before the cap, while still bounding memory on deliberately hostile input.
const MAX_SAMPLES: usize = 65_536;

/// Bisect `[a, b]` wherever `at(mid)` sags away from the chord `at(a)..at(b)` by more than `tol`,
/// collecting `(t, at(t))` pairs in increasing `t` (the left end of each accepted panel; the
/// caller appends `(b, at(b))` once at the very end). Capped by both `MAX_SAMPLE_DEPTH` and a
/// shared point budget so no input can make this allocate or recurse without bound.
fn adaptive_sample(a: f64, b: f64, at: &impl Fn(f64) -> Vec2, tol: f64, depth: u32, budget: &mut usize, out: &mut Vec<(f64, Vec2)>) {
    if *budget == 0 || !(a.is_finite() && b.is_finite()) {
        return;
    }
    let pa = at(a);
    if !pa.is_finite() {
        return;
    }
    let pb = at(b);
    let mid_t = a + (b - a) * 0.5;
    let mid = at(mid_t);
    let sag = if pb.is_finite() && mid.is_finite() { mid.dist(pa.mid(pb)) } else { f64::INFINITY };
    if depth >= MAX_SAMPLE_DEPTH || sag.is_finite() && sag <= tol {
        *budget -= 1;
        out.push((a, pa));
        return;
    }
    adaptive_sample(a, mid_t, at, tol, depth + 1, budget, out);
    adaptive_sample(mid_t, b, at, tol, depth + 1, budget, out);
}

/// Sample `at` adaptively over `[lo, hi]` and fit a B-spline that interpolates the samples
/// (`closed` for a periodic fit, matching a full ellipse or closed spline). `None` on a
/// degenerate domain or too few usable samples (never a panic).
fn fit_offset(lo: f64, hi: f64, closed: bool, at: impl Fn(f64) -> Vec2, tol: f64) -> Option<Spline> {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo {
        return None;
    }
    let mut budget = MAX_SAMPLES;
    let mut samples = Vec::new();
    adaptive_sample(lo, hi, &at, tol, 0, &mut budget, &mut samples);
    let last = at(hi);
    if last.is_finite() {
        samples.push((hi, last));
    }
    let pts: Vec<Vec2> = samples.into_iter().filter(|(_, p)| p.is_finite()).map(|(_, p)| p).collect();
    if pts.len() < 2 {
        return None;
    }
    let s = Spline::fit_with(&pts, closed, FitOptions { tolerance: 0.0, ..FitOptions::default() });
    s.is_valid().then_some(s)
}

impl Ellipse {
    /// The offset curve at distance `d`, to the left of travel direction (matching
    /// `Segment::offset`'s convention: left of a CCW arc is toward the centre), as a B-spline
    /// within `tol` of the true analytic offset — see the module docs for exactly what that
    /// means. `tol` non-positive or non-finite falls back to a small default relative to the
    /// ellipse's own size. `None` on degenerate input (a zero or non-finite axis, non-finite
    /// `d`) or if the sampled offset collapses to fewer than two usable points.
    pub fn offset_curve(&self, d: f64, tol: f64) -> Option<Spline> {
        let a = self.major.len();
        if !(a.is_finite() && a > crate::EPS && self.ratio.is_finite() && self.ratio > 0.0 && d.is_finite()) {
            return None;
        }
        let tol = if tol.is_finite() && tol > 1e-12 { tol } else { a * 1e-6 };
        let at = |t: f64| {
            let tangent = self.derivative(t);
            let n = tangent.perp().normalized();
            self.at_param(t) + n * d
        };
        fit_offset(self.start, self.start + self.sweep(), self.is_full(), at, tol)
    }
}

impl Spline {
    /// The offset curve at distance `d`, to the left of travel direction, as a B-spline within
    /// `tol` of the true analytic offset formula sampled at machine precision (see the module
    /// docs: a general NURBS offset is not itself rational, so this is the accepted
    /// sample-and-fit practice, not a chord approximation of the *original* curve). `None` on an
    /// invalid spline, a non-finite `d`, or too degenerate a domain to sample.
    pub fn offset_curve(&self, d: f64, tol: f64) -> Option<Spline> {
        if !self.is_valid() || !d.is_finite() {
            return None;
        }
        let (lo, hi) = self.domain();
        let scale = self.control.iter().fold(0.0f64, |m, p| m.max(p.x.abs()).max(p.y.abs()));
        let tol = if tol.is_finite() && tol > 1e-12 { tol } else { scale.max(1.0) * 1e-6 };
        let at = |t: f64| {
            let n = self.unit_tangent(t).perp();
            self.eval(t) + n * d
        };
        fit_offset(lo, hi, self.closed, at, tol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PI, TAU};

    #[test]
    fn circle_offset_is_still_a_circle() {
        // The one case where an ellipse's true offset *is* a conic: a pure circle offsets to
        // another concentric circle. Left of a CCW full circle is toward the centre.
        let c = Ellipse::full(Vec2::ZERO, Vec2::new(5.0, 0.0), 1.0);
        let off = c.offset_curve(2.0, 1e-9).unwrap();
        let (lo, hi) = off.domain();
        for i in 0..=40 {
            let t = lo + (hi - lo) * f64::from(i) / 40.0;
            let p = off.eval(t);
            assert!((p.dist(Vec2::ZERO) - 3.0).abs() < 1e-6, "{p:?} dist {}", p.dist(Vec2::ZERO));
        }
    }

    #[test]
    fn ellipse_offset_matches_the_true_nearest_point_distance() {
        // Independent check of the defining property of an offset/parallel curve: for a sample
        // point Q on the offset curve, the distance from Q to the nearest point on the ORIGINAL
        // ellipse must be `|d|`. The nearest point is found here by a brute-force dense angular
        // scan (not `Ellipse::closest`, and not the formula `offset_curve` itself uses) so the
        // check doesn't depend on either implementation being right.
        fn brute_force_min_dist(e: &Ellipse, q: Vec2) -> f64 {
            let mut best = f64::INFINITY;
            const N: usize = 200_000;
            for i in 0..N {
                let t = TAU * f64::from(i as u32) / N as f64;
                best = best.min(e.at_param(t).dist(q));
            }
            best
        }
        let e = Ellipse::full(Vec2::new(1.0, -2.0), Vec2::new(6.0, 1.0), 0.4);
        let d = 0.3;
        let off = e.offset_curve(d, 1e-6).unwrap();
        let (lo, hi) = off.domain();
        for i in 0..=10 {
            let t = lo + (hi - lo) * f64::from(i) / 10.0;
            let q = off.eval(t);
            let dist = brute_force_min_dist(&e, q);
            // The scan's own angular resolution (2π/200000) bounds its error far below 1e-3.
            assert!((dist - d.abs()).abs() < 1e-3, "t={t}: dist {dist} vs {d}");
        }
    }

    #[test]
    fn elliptical_arc_offset_endpoints_match_the_trimmed_sweep() {
        let e = Ellipse { center: Vec2::ZERO, major: Vec2::new(4.0, 0.0), ratio: 0.5, start: 0.0, end: PI };
        let off = e.offset_curve(0.5, 1e-7).unwrap();
        let (lo, hi) = off.domain();
        let want_start = e.at_param(0.0) + e.derivative(0.0).perp().normalized() * 0.5;
        let want_end = e.at_param(PI) + e.derivative(PI).perp().normalized() * 0.5;
        assert!(off.eval(lo).near(want_start, 1e-6), "{:?} vs {want_start:?}", off.eval(lo));
        assert!(off.eval(hi).near(want_end, 1e-6), "{:?} vs {want_end:?}", off.eval(hi));
    }

    #[test]
    fn straight_line_spline_offsets_exactly_perpendicular() {
        let s = Spline::from_line(Vec2::ZERO, Vec2::new(10.0, 0.0), 1);
        let off = s.offset_curve(3.0, 1e-9).unwrap();
        let (lo, hi) = off.domain();
        for i in 0..=10 {
            let t = lo + (hi - lo) * f64::from(i) / 10.0;
            let p = off.eval(t);
            assert!((p.y - 3.0).abs() < 1e-9, "{p:?}");
        }
    }

    #[test]
    fn circular_arc_spline_offset_matches_the_known_radius() {
        let arc = Spline::from_conic_arc(Vec2::ZERO, Vec2::new(5.0, 0.0), Vec2::new(0.0, 5.0), 0.0, PI).unwrap();
        let off = arc.offset_curve(-1.0, 1e-7).unwrap();
        let (lo, hi) = off.domain();
        for i in 0..=20 {
            let t = lo + (hi - lo) * f64::from(i) / 20.0;
            let p = off.eval(t);
            assert!((p.dist(Vec2::ZERO) - 6.0).abs() < 1e-5, "{p:?} dist {}", p.dist(Vec2::ZERO));
        }
    }

    #[test]
    fn hostile_offset_inputs_never_panic() {
        let bad_ellipses = [
            Ellipse::full(Vec2::ZERO, Vec2::ZERO, 1.0),
            Ellipse::full(Vec2::new(f64::NAN, 0.0), Vec2::new(1.0, 0.0), 1.0),
            Ellipse::full(Vec2::ZERO, Vec2::new(f64::INFINITY, 0.0), 1.0),
            Ellipse { center: Vec2::ZERO, major: Vec2::new(5.0, 0.0), ratio: -1.0, start: 0.0, end: TAU },
            Ellipse::full(Vec2::ZERO, Vec2::new(1e300, 0.0), 1e-300),
        ];
        for e in &bad_ellipses {
            for d in [0.0, f64::NAN, f64::INFINITY, -1e9, 1e9] {
                let _ = e.offset_curve(d, 1e-6);
                let _ = e.offset_curve(d, f64::NAN);
                let _ = e.offset_curve(d, -1.0);
            }
        }
        // A huge offset relative to the minor radius makes the true offset self-intersect
        // (a cusp/loop); the function must still return without panicking either way.
        let tight = Ellipse::full(Vec2::ZERO, Vec2::new(5.0, 0.0), 0.1);
        let _ = tight.offset_curve(10.0, 1e-6);

        let bad_splines = [
            Spline::default(),
            Spline::from_line(Vec2::ZERO, Vec2::ZERO, 1),
            {
                let mut s = Spline::from_line(Vec2::ZERO, Vec2::new(1.0, 0.0), 3);
                s.knots[0] = f64::NAN;
                s
            },
            {
                let mut s = Spline::from_control(vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(2.0, -1.0)], 2);
                s.weights = vec![1.0, f64::NAN, 1.0];
                s
            },
        ];
        for s in &bad_splines {
            for d in [0.0, f64::NAN, f64::INFINITY, -1e9, 1e9] {
                let _ = s.offset_curve(d, 1e-6);
                let _ = s.offset_curve(d, f64::NAN);
            }
        }
    }
}
