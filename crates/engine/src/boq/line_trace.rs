//! Reconstructing a closed room-boundary polygon from plain LINE segments, for a real
//! customer-authored drawing whose walls were drawn as individual, unconnected `Line` entities
//! instead of one joined/closed `LwPolyline` — see `from_drawing`'s own doc comment: this is the
//! common case for a drawing opened by the owner's own client, not drawn in CADCraft, and it is
//! NOT something `room_from_drawing`'s boundary reader (closed-polyline-only) can see at all.
//!
//! This module solves the narrower, safe version of that problem: given a SELECTION the user has
//! already curated to exactly one room's own wall segments (not the whole drawing's line soup —
//! auto-detecting which of a drawing's hundreds of lines belong to which of several rooms is a
//! much harder, unsolved planar-face-extraction problem, deliberately out of scope here), chain
//! them head-to-tail by shared endpoints into the same `Vec<Pt>` polygon `room_from_drawing`
//! already builds from a closed `LwPolyline`. A set of segments that doesn't actually close (gap,
//! stray extra line, wrong selection) is a hard, explicit error — this never guesses a polygon
//! that might be wrong, since that risks a wrong BOQ on a real production job.

use super::types::{Mm, Pt};

/// Hard cap on how many segments one call will try to chain — guards against a pathological/
/// hostile selection turning this into an unbounded O(n^2) scan (see this module's own doc
/// comment: `AGENTS.md`'s "input-derived numbers are hostile" standard applies to a user
/// selection exactly as much as to a parsed file).
const MAX_SEGMENTS: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineTraceError {
    /// No segments were given at all.
    Empty,
    /// More segments than [`MAX_SEGMENTS`] — refuse rather than hang.
    TooMany(usize),
    /// Could not find a next connected segment, or the chain never returned to its start, after
    /// placing this many of the total. Almost always means the selection is missing a segment,
    /// has a stray extra one, or the tolerance is too tight for how the drawing was actually
    /// snapped — not a bug in this function.
    DoesNotClose { placed: usize, total: usize },
    /// The chained loop has fewer than 3 distinct points (a degenerate line, not a room).
    TooFewDistinctPoints,
    /// The chained loop encloses (near) zero area — almost always two coincident points chained
    /// as if they were a real quadrilateral, or a selection that isn't actually a room's walls.
    DegenerateArea,
}

impl std::fmt::Display for LineTraceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LineTraceError::Empty => write!(f, "no line segments were given"),
            LineTraceError::TooMany(n) => write!(f, "{n} segments is too many to chain in one selection (max {MAX_SEGMENTS})"),
            LineTraceError::DoesNotClose { placed, total } => {
                write!(
                    f,
                    "these {total} line segments don't form one closed loop (only {placed} of them connect end to end) \u{2014} check for a missing or extra line, or a gap bigger than the snap tolerance"
                )
            }
            LineTraceError::TooFewDistinctPoints => write!(f, "the closed loop has fewer than 3 distinct corners"),
            LineTraceError::DegenerateArea => write!(f, "the closed loop encloses essentially zero area"),
        }
    }
}

impl std::error::Error for LineTraceError {}

fn dist2(a: Pt, b: Pt) -> f64 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    dx * dx + dy * dy
}

/// Chains `segments` (each an unordered pair of endpoints) end-to-end, snapping endpoints within
/// `tolerance` (mm) of each other as the same point, into one closed polygon — the same
/// `Vec<Pt>` shape `room_from_drawing` builds from a closed `LwPolyline`'s own vertices. Every
/// segment must be used exactly once and the chain must return to its own start; this never
/// partially succeeds or picks a "best effort" polygon from an inconsistent selection.
pub fn polygon_from_lines(segments: &[(Pt, Pt)], tolerance: Mm) -> Result<Vec<Pt>, LineTraceError> {
    if segments.is_empty() {
        return Err(LineTraceError::Empty);
    }
    if segments.len() > MAX_SEGMENTS {
        return Err(LineTraceError::TooMany(segments.len()));
    }
    let tol = if tolerance.is_finite() { tolerance.max(0.0) } else { 0.0 };
    let tol2 = tol * tol;

    let mut used = vec![false; segments.len()];
    used[0] = true;
    let start = segments[0].0;
    let mut current = segments[0].1;
    let mut points = vec![start, current];
    let mut placed = 1usize;

    while placed < segments.len() {
        let mut found: Option<(usize, Pt)> = None;
        for (i, (a, b)) in segments.iter().enumerate() {
            if used[i] {
                continue;
            }
            if dist2(*a, current) <= tol2 {
                found = Some((i, *b));
                break;
            }
            if dist2(*b, current) <= tol2 {
                found = Some((i, *a));
                break;
            }
        }
        match found {
            Some((i, next)) => {
                used[i] = true;
                placed += 1;
                current = next;
                points.push(next);
            }
            None => return Err(LineTraceError::DoesNotClose { placed, total: segments.len() }),
        }
    }

    if dist2(current, start) > tol2 {
        return Err(LineTraceError::DoesNotClose { placed, total: segments.len() });
    }
    // The walk's last point closes back onto `start` -- drop that duplicate.
    points.pop();

    if points.len() < 3 {
        return Err(LineTraceError::TooFewDistinctPoints);
    }

    let n = points.len();
    let mut signed_area2 = 0.0;
    for i in 0..n {
        let (x1, y1) = points[i];
        // n >= 3 here, so (i + 1) % n always lands on another real index -- no wraparound bug.
        let (x2, y2) = points[(i + 1) % n];
        signed_area2 += x1 * y2 - x2 * y1;
    }
    if signed_area2.abs() < 1.0 {
        return Err(LineTraceError::DegenerateArea);
    }

    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(w: f64, l: f64) -> Vec<(Pt, Pt)> {
        vec![((0.0, 0.0), (w, 0.0)), ((w, 0.0), (w, l)), ((w, l), (0.0, l)), ((0.0, l), (0.0, 0.0))]
    }

    #[test]
    fn a_clean_rectangle_chains_into_its_4_corners_in_order() {
        let poly = polygon_from_lines(&rect(3050.0, 4575.0), 1.0).unwrap();
        assert_eq!(poly, vec![(0.0, 0.0), (3050.0, 0.0), (3050.0, 4575.0), (0.0, 4575.0)]);
    }

    #[test]
    fn segments_given_out_of_order_and_reversed_still_chain() {
        let mut segs = rect(3050.0, 4575.0);
        segs.swap(0, 2);
        segs[1] = (segs[1].1, segs[1].0); // reverse one segment's own direction
        let poly = polygon_from_lines(&segs, 1.0).unwrap();
        assert_eq!(poly.len(), 4);
        // every original corner is present, regardless of starting point/winding.
        for corner in [(0.0, 0.0), (3050.0, 0.0), (3050.0, 4575.0), (0.0, 4575.0)] {
            assert!(poly.contains(&corner), "{poly:?} missing {corner:?}");
        }
    }

    #[test]
    fn endpoints_a_fraction_of_a_mm_apart_still_snap_within_tolerance() {
        let mut segs = rect(3050.0, 4575.0);
        segs[1].0 = (3050.3, -0.2); // off by well under 1mm from the real corner
        let poly = polygon_from_lines(&segs, 1.0).unwrap();
        assert_eq!(poly.len(), 4);
    }

    #[test]
    fn a_real_gap_bigger_than_tolerance_is_a_clear_error_not_a_guess() {
        let mut segs = rect(3050.0, 4575.0);
        segs[1].0 = (3060.0, 0.0); // 10mm gap -- not a drafting rounding error
        let err = polygon_from_lines(&segs, 1.0).unwrap_err();
        assert!(matches!(err, LineTraceError::DoesNotClose { .. }), "{err:?}");
    }

    #[test]
    fn a_three_walled_open_run_with_no_4th_segment_does_not_close() {
        let mut segs = rect(3050.0, 4575.0);
        segs.pop();
        let err = polygon_from_lines(&segs, 1.0).unwrap_err();
        assert!(matches!(err, LineTraceError::DoesNotClose { placed: 3, total: 3 }), "{err:?}");
    }

    #[test]
    fn empty_input_is_a_clear_error_not_a_panic() {
        assert_eq!(polygon_from_lines(&[], 1.0), Err(LineTraceError::Empty));
    }

    #[test]
    fn hostile_tolerance_values_never_panic() {
        let segs = rect(3050.0, 4575.0);
        for tol in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -5.0, 0.0] {
            let _ = polygon_from_lines(&segs, tol);
        }
    }

    #[test]
    fn a_degenerate_zero_area_loop_is_rejected() {
        // Three collinear "corners" back and forth along one line -- zero enclosed area.
        let segs = vec![((0.0, 0.0), (10.0, 0.0)), ((10.0, 0.0), (5.0, 0.0)), ((5.0, 0.0), (0.0, 0.0))];
        let err = polygon_from_lines(&segs, 1.0).unwrap_err();
        assert!(matches!(err, LineTraceError::DegenerateArea | LineTraceError::TooFewDistinctPoints), "{err:?}");
    }

    #[test]
    fn too_many_segments_is_refused_not_a_slow_hang() {
        let segs: Vec<(Pt, Pt)> = (0..MAX_SEGMENTS + 1).map(|i| ((i as f64, 0.0), (i as f64 + 1.0, 0.0))).collect();
        assert_eq!(polygon_from_lines(&segs, 1.0), Err(LineTraceError::TooMany(MAX_SEGMENTS + 1)));
    }
}
