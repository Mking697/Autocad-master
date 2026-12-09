//! Plan geometry -> wall list (ported from the owner's `Palen-Suite` repo's `core/plan.ts`).
//!
//! A room is a closed polygon of its external envelope. Everything the BOQ needs about a wall
//! is a property of that polygon: wall run (edge length), corner panel (convex 90° vertex
//! between two walls this room owns), butt joint (concave/re-entrant vertex), cut at site (a
//! vertex that is not 90°), no wall (an edge marked shared, i.e. the neighbour's wall).
//!
//! Nothing here guesses: a polygon that does not close, an angle with no shop rule, or a concave
//! corner with no stated through-wall is an error, not a value quietly picked.

use super::types::{Mm, Pt, RoomOutline, Through, VertexOverride, WallSpec};

/// Two lengths are the same wall if they agree to this, in mm.
const LENGTH_EPS: f64 = 0.5;
/// How far off 90 degrees a corner may be and still be a corner.
const RIGHT_ANGLE_TOL_DEG: f64 = 0.5;
/// Hostile-input cap: an outline with more points than this is refused rather than walked.
const MAX_POINTS: usize = 10_000;

fn sub(a: Pt, b: Pt) -> Pt {
    (a.0 - b.0, a.1 - b.1)
}
fn len(v: Pt) -> f64 {
    v.0.hypot(v.1)
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.0 * b.1 - a.1 * b.0
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

/// Shoelace. Sign gives the winding direction; magnitude is twice the area.
fn signed_area(points: &[Pt]) -> f64 {
    let n = points.len();
    if n == 0 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..n {
        s += cross(points[i], points[(i + 1) % n]);
    }
    s / 2.0
}

#[derive(Clone, Copy, Debug)]
pub struct VertexInfo {
    /// Interior angle at this vertex, degrees — 90 at a corner, 270 re-entrant.
    pub angle: f64,
    /// True if the polygon turns outward here (a normal room corner).
    pub convex: bool,
    /// A right angle either way round: a corner panel or a butt joint.
    pub square: bool,
}

/// Angle and turn direction at every vertex. Vertex i joins edge i-1 to edge i.
pub fn vertex_info(points: &[Pt]) -> Vec<VertexInfo> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    let orientation = signed_area(points).signum();

    points
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let prev = points[(i + n - 1) % n];
            let next = points[(i + 1) % n];
            let incoming = sub(p, prev);
            let outgoing = sub(next, p);

            let turn = cross(incoming, outgoing);
            let convex = turn.signum() == orientation;

            let back = sub(prev, p);
            let fwd = sub(next, p);
            let denom = len(back) * len(fwd);
            let cos = if denom > 0.0 { (dot(back, fwd) / denom).clamp(-1.0, 1.0) } else { 1.0 };
            let mut angle = cos.acos().to_degrees();
            if !convex {
                angle = 360.0 - angle;
            }

            let square = (angle - 90.0).abs() <= RIGHT_ANGLE_TOL_DEG || (angle - 270.0).abs() <= RIGHT_ANGLE_TOL_DEG;

            VertexInfo { angle, convex, square }
        })
        .collect()
}

/// Edge i runs `points[i] -> points[i+1]`.
pub fn edge_lengths(points: &[Pt]) -> Vec<Mm> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    (0..n).map(|i| len(sub(points[(i + 1) % n], points[i]))).collect()
}

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("Outline needs at least 3 points, got {0}.")]
    TooFewPoints(usize),
    #[error("Outline has more than {MAX_POINTS} points.")]
    TooManyPoints,
    #[error("Outline edge {0} has zero length — duplicate point?")]
    ZeroLengthEdge(usize),
    #[error("Outline encloses no area — the points may be collinear.")]
    NoArea,
    #[error(
        "Vertex {0} has its corner panel turned off. State which wall runs through it with \
         vertices: {{ {0}: {{ through: \"prev\" | \"next\" }} }} — the other one butts into its face."
    )]
    CornerOffNoThrough(usize),
    #[error(
        "Vertex {0} is a re-entrant corner. State which wall runs through it with vertices: \
         {{ {0}: {{ through: \"prev\" | \"next\" }} }} — the other one butts into its face and \
         loses a wall thickness."
    )]
    ReentrantNoThrough(usize),
    #[error(
        "Vertex {v} is {angle:.1} degrees, not 90. State vertices: {{ {v}: {{ cut: true }} }} to \
         accept it as a cut corner — neither wall gets a corner panel there, and both must state \
         their own panel widths (panels or equalPieces)."
    )]
    NotSquare { v: usize, angle: f64 },
    #[error(
        "Wall {0} meets a cut (non-90°) vertex and has no stated split. Give it edges: \
         {{ {0}: {{ panels: [...] }} }} or {{ equalPieces: n }} read off the drawing."
    )]
    CutVertexNoSplit(String),
    #[error("A corner panel of {leg}mm is claimed by {ends} wall end(s); a corner is shared by two walls which must agree on its leg.")]
    UnevenCornerLeg { leg: Mm, ends: u32 },
}

fn validate(outline: &RoomOutline) -> Result<(), PlanError> {
    let points = &outline.points;
    if points.len() < 3 {
        return Err(PlanError::TooFewPoints(points.len()));
    }
    if points.len() > MAX_POINTS {
        return Err(PlanError::TooManyPoints);
    }
    for (i, &l) in edge_lengths(points).iter().enumerate() {
        if l < LENGTH_EPS {
            return Err(PlanError::ZeroLengthEdge(i));
        }
    }
    if signed_area(points).abs() < 1.0 {
        return Err(PlanError::NoArea);
    }
    Ok(())
}

/// Build the wall list for a room outline.
pub fn compile_walls(outline: &RoomOutline) -> Result<Vec<WallSpec>, PlanError> {
    validate(outline)?;

    let points = &outline.points;
    let n = points.len();
    let empty_edge = super::types::EdgeOverride::default();
    let empty_vertex = VertexOverride::default();
    let edge_at = |i: usize| outline.edges.get(&((i + n) % n)).unwrap_or(&empty_edge);
    let vertex_at = |v: usize| outline.vertices.get(&v).unwrap_or(&empty_vertex);
    let lengths = edge_lengths(points);
    let info = vertex_info(points);

    let owned = |i: usize| !edge_at(i).shared;
    let start_vertex = |i: usize| i;
    let end_vertex = |i: usize| (i + 1) % n;

    let mut corners = vec![false; n];
    let mut butt_start = vec![false; n];
    let mut butt_end = vec![false; n];

    for v in 0..n {
        let prev_edge = (v + n - 1) % n;
        let next_edge = v;
        if !owned(prev_edge) || !owned(next_edge) {
            continue;
        }

        let VertexInfo { convex, square, angle } = info[v];

        if square && convex && vertex_at(v).corner != Some(false) {
            corners[v] = true;
            continue;
        }
        // Square+convex with an explicit `corner: false` falls through to the butt/through
        // handling below.

        if square {
            let through = vertex_at(v).through;
            let Some(through) = through else {
                return Err(if convex { PlanError::CornerOffNoThrough(v) } else { PlanError::ReentrantNoThrough(v) });
            };
            if through == Through::Prev {
                butt_start[next_edge] = true;
            } else {
                butt_end[prev_edge] = true;
            }
            continue;
        }

        if !vertex_at(v).cut {
            return Err(PlanError::NotSquare { v, angle });
        }
    }

    let mut walls = Vec::with_capacity(n);
    for i in 0..n {
        if !owned(i) {
            continue;
        }
        let o = edge_at(i);
        let leg_at = |v: usize| vertex_at(v).leg;
        let cut_at = |v: usize| vertex_at(v).cut;

        if (cut_at(start_vertex(i)) || cut_at(end_vertex(i))) && o.panels.is_none() && o.equal_pieces.is_none() {
            return Err(PlanError::CutVertexNoSplit(o.id.clone().unwrap_or_else(|| format!("E{i}"))));
        }

        walls.push(WallSpec {
            id: o.id.clone().unwrap_or_else(|| format!("E{i}")),
            length: lengths[i].round(),
            corner_start: corners[start_vertex(i)],
            corner_end: corners[end_vertex(i)],
            corner_start_leg: if corners[start_vertex(i)] { leg_at(start_vertex(i)) } else { None },
            corner_end_leg: if corners[end_vertex(i)] { leg_at(end_vertex(i)) } else { None },
            butt_start: butt_start[i],
            butt_end: butt_end[i],
            butt_joint: o.butt_joint,
            door: o.door.clone(),
            skin: o.skin.clone(),
            equal_pieces: o.equal_pieces,
            panels: o.panels.clone(),
        });
    }

    // A corner panel is shared by the two walls meeting there, so every leg's tally of ends must
    // be even (one leg value could only disagree between the two walls a job file writes `walls`
    // itself rather than through `compile_walls`, which always hands both ends the same figure).
    let mut by_leg: std::collections::BTreeMap<i64, u32> = std::collections::BTreeMap::new();
    for w in &walls {
        if w.corner_start {
            *by_leg.entry((w.corner_start_leg.unwrap_or(0.0) * 1000.0).round() as i64).or_insert(0) += 1;
        }
        if w.corner_end {
            *by_leg.entry((w.corner_end_leg.unwrap_or(0.0) * 1000.0).round() as i64).or_insert(0) += 1;
        }
    }
    for (leg_key, ends) in by_leg {
        if ends % 2 != 0 {
            return Err(PlanError::UnevenCornerLeg { leg: leg_key as f64 / 1000.0, ends });
        }
    }

    Ok(walls)
}

/// A plain rectangular room, clockwise from the origin. `w` runs along x, `l` along y.
pub fn rect(w: Mm, l: Mm, edges: std::collections::BTreeMap<usize, super::types::EdgeOverride>) -> RoomOutline {
    RoomOutline { points: vec![(0.0, 0.0), (w, 0.0), (w, l), (0.0, l)], edges, vertices: Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boq::types::EdgeOverride;
    use std::collections::BTreeMap;

    #[test]
    fn a_plain_rectangle_has_four_square_corners() {
        let o = rect(3050.0, 4575.0, BTreeMap::new());
        let walls = compile_walls(&o).expect("a rectangle compiles");
        assert_eq!(walls.len(), 4);
        assert!(walls.iter().all(|w| w.corner_start && w.corner_end));
        assert_eq!(walls[0].length, 3050.0);
        assert_eq!(walls[1].length, 4575.0);
    }

    #[test]
    fn a_shared_edge_is_dropped_and_its_ends_get_no_corner() {
        let mut edges = BTreeMap::new();
        edges.insert(0, EdgeOverride { shared: true, ..Default::default() });
        let o = rect(3050.0, 1525.0, edges);
        let walls = compile_walls(&o).expect("compiles");
        // 3 walls instead of 4 (edge 0 dropped). Vertices 0 and 1, both touching the dropped
        // edge, get no corner; vertices 2 and 3 stay real right-angle corners, each shared by
        // two of the remaining walls (4 corner-ends total) — exactly HI-15191's Ante Room.
        assert_eq!(walls.len(), 3);
        let corner_ends = walls.iter().filter(|w| w.corner_start).count() + walls.iter().filter(|w| w.corner_end).count();
        assert_eq!(corner_ends, 4);
    }

    #[test]
    fn too_few_points_is_an_error_not_a_panic() {
        let o = RoomOutline { points: vec![(0.0, 0.0), (1.0, 0.0)], ..Default::default() };
        assert!(matches!(compile_walls(&o), Err(PlanError::TooFewPoints(2))));
    }

    #[test]
    fn zero_length_edge_is_an_error() {
        let o = RoomOutline { points: vec![(0.0, 0.0), (0.0, 0.0), (10.0, 10.0)], ..Default::default() };
        assert!(matches!(compile_walls(&o), Err(PlanError::ZeroLengthEdge(_))));
    }

    #[test]
    fn hostile_point_count_never_panics() {
        let points: Vec<Pt> = (0..20_000).map(|i| (i as f64, 0.0)).collect();
        let o = RoomOutline { points, ..Default::default() };
        assert!(matches!(compile_walls(&o), Err(PlanError::TooManyPoints)));
    }

    /// An L-shaped notch: the re-entrant vertex must state which wall runs through it.
    #[test]
    fn reentrant_corner_without_through_is_an_error() {
        let points = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (5.0, 5.0), (5.0, 10.0), (0.0, 10.0)];
        let o = RoomOutline { points, ..Default::default() };
        assert!(matches!(compile_walls(&o), Err(PlanError::ReentrantNoThrough(_))));
    }

    #[test]
    fn reentrant_corner_with_through_produces_a_butt_end() {
        let points = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (5.0, 5.0), (5.0, 10.0), (0.0, 10.0)];
        let mut vertices = std::collections::BTreeMap::new();
        vertices.insert(3, VertexOverride { through: Some(Through::Next), ..Default::default() });
        let o = RoomOutline { points, vertices, ..Default::default() };
        let walls = compile_walls(&o).expect("compiles with through stated");
        assert_eq!(walls.len(), 6);
        assert!(walls.iter().any(|w| w.butt_end) || walls.iter().any(|w| w.butt_start));
    }
}
