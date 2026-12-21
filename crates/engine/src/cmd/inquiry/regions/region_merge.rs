//! Boundary merge for UNION/SUBTRACT/INTERSECT when two regions' boundaries touch (share
//! vertices or whole edges), properly cross each other, or overlap collinearly for part of
//! their length.
//!
//! The regions are already tessellated to straight edges. [`split_crossings`] turns every
//! transversal crossing between an edge of one region and an edge of the other into a shared
//! vertex (a Weiler-Atherton style boundary split), *and* turns every partial collinear overlap
//! (two boundaries running along the same line for part of their length without matching
//! endpoint-for-endpoint) into a shared sub-segment by splitting each edge at the points where
//! the other boundary's endpoints land strictly inside it. Either way, the graph this module
//! builds afterwards only ever has to deal with edges that meet exactly at an endpoint: each
//! unique edge is sampled just off both sides to see which side (if any) the operator's result
//! covers, kept — oriented with the result on its left — when the two sides differ, and the
//! kept edges are traced into closed loops the same way a planar graph's faces are traced
//! (always the sharpest clockwise turn).

use std::collections::{HashMap, HashSet};

use cadcraft_geom::{Bounds2, Line, TAU, Vec2, line_line_infinite, norm_angle};

use super::{Op, inside};

/// Most intersections computed while splitting one region's boundary against the other's
/// (hostile input: very fine tessellation on both sides).
const MAX_SPLITS: usize = 200_000;

/// Most unique edges considered (hostile input: very fine tessellation).
const MAX_EDGES: usize = 200_000;
/// Most loops traced out of one merge (hostile input: pathological touching configurations).
const MAX_TRACE_LOOPS: usize = 10_000;

/// Splits every edge of `a` and `b` at points where an edge of one properly crosses an edge of
/// the other (an intersection strictly inside both segments, more than `tol` from every
/// endpoint), *and* at the points where an edge of one overlaps an edge of the other
/// collinearly for only part of its length (the other edge's endpoint lands strictly inside
/// it), so every crossing or partial overlap becomes a shared vertex/sub-segment the graph
/// trace in [`merge`] can route through, like a Weiler-Atherton boundary split. A loop with no
/// crossings or overlaps against the other side comes back unchanged. Returns `None` on
/// hostile input (too many intersections to bound the work).
pub fn split_crossings(a: &[Vec<Vec2>], b: &[Vec<Vec2>], tol: f64) -> Option<(Vec<Vec<Vec2>>, Vec<Vec<Vec2>>)> {
    let edges = |ls: &[Vec<Vec2>]| -> Vec<Line> {
        ls.iter().flat_map(|l| (0..l.len()).filter_map(move |i| Some(Line::new(*l.get(i)?, *l.get((i + 1) % l.len())?)))).collect()
    };
    let other_edges_a = edges(b);
    let other_edges_b = edges(a);
    let mut total = 0usize;
    let split_one = |loops: &[Vec<Vec2>], other: &[Line], total: &mut usize| -> Option<Vec<Vec<Vec2>>> {
        loops
            .iter()
            .map(|l| {
                let n = l.len();
                let mut out = Vec::with_capacity(n);
                for i in 0..n {
                    let (p0, p1) = (*l.get(i)?, *l.get((i + 1) % n)?);
                    out.push(p0);
                    let len = p0.dist(p1);
                    if len < tol {
                        continue;
                    }
                    let mut ts: Vec<f64> = Vec::new();
                    let dir = (p1 - p0) / len;
                    for y in other {
                        if y.len() < tol {
                            continue;
                        }
                        if let Some((pt, t, u)) = line_line_infinite(p0, p1, y.a, y.b) {
                            let eps = (tol / len).min(0.49);
                            if !(eps..=1.0 - eps).contains(&t) || !(0.0..=1.0).contains(&u) {
                                continue;
                            }
                            if pt.dist(p0) <= tol || pt.dist(p1) <= tol || pt.dist(y.a) <= tol || pt.dist(y.b) <= tol {
                                continue; // already a shared endpoint; nothing to split
                            }
                            *total += 1;
                            if *total > MAX_SPLITS {
                                return None;
                            }
                            ts.push(t);
                            continue;
                        }
                        // Parallel (or near-parallel) with this edge: when the two are also
                        // collinear and `y` overlaps part of this edge's length without
                        // matching endpoint-for-endpoint, split this edge wherever one of `y`'s
                        // endpoints lands strictly inside it, so the overlapping run ends up
                        // bounded by matching vertices on both boundaries.
                        if (y.a - p0).cross(dir).abs() > tol || (y.b - p0).cross(dir).abs() > tol {
                            continue; // not collinear with this edge
                        }
                        let eps = (tol / len).min(0.49);
                        for q in [y.a, y.b] {
                            let t = (q - p0).dot(dir) / len;
                            if !(eps..=1.0 - eps).contains(&t) {
                                continue;
                            }
                            *total += 1;
                            if *total > MAX_SPLITS {
                                return None;
                            }
                            ts.push(t);
                        }
                    }
                    ts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
                    let mut last = 0.0;
                    for t in ts {
                        if (t - last) * len < tol {
                            continue; // two crossings too close together to tell apart
                        }
                        out.push(p0 + (p1 - p0) * t);
                        last = t;
                    }
                }
                Some(out)
            })
            .collect()
    };
    let sa = split_one(a, &other_edges_a, &mut total)?;
    let sb = split_one(b, &other_edges_b, &mut total)?;
    Some((sa, sb))
}

fn qkey(p: Vec2, origin: Vec2, q: f64) -> (i64, i64) {
    (((p.x - origin.x) / q).round() as i64, ((p.y - origin.y) / q).round() as i64)
}

struct Verts {
    pts: Vec<Vec2>,
    index: HashMap<(i64, i64), usize>,
    origin: Vec2,
    q: f64,
}

impl Verts {
    fn id(&mut self, p: Vec2) -> usize {
        let k = qkey(p, self.origin, self.q);
        *self.index.entry(k).or_insert_with(|| {
            self.pts.push(p);
            self.pts.len() - 1
        })
    }
}

/// One undirected edge from the tessellated input, with which region(s) contributed it.
struct EdgeInfo {
    u: usize,
    v: usize,
    from_a: bool,
    from_b: bool,
}

/// `a` op `b`'s boundary loops, for loops that only touch (no proper crossing); `None` when
/// tracing can't close a loop (hostile/degenerate input — the caller falls back to reporting
/// the combine as not available).
pub fn merge(ta: &[Vec<Vec2>], tb: &[Vec<Vec2>], op: Op, tol: f64) -> Option<Vec<Vec<Vec2>>> {
    let all_pts = ta.iter().chain(tb).flatten().copied().filter(|p| p.is_finite());
    let bb = Bounds2::from_points(all_pts);
    if bb.is_empty() {
        return None;
    }
    let count = ta.iter().chain(tb).try_fold(0usize, |n, l| n.checked_add(l.len()))?;
    if count.saturating_mul(count) > super::MAX_PAIRS || !tol.is_finite() || tol <= 0.0 {
        return None;
    }
    let q = tol.max(1e-12);
    let mut verts = Verts { pts: Vec::new(), index: HashMap::new(), origin: bb.min, q };
    let mut edge_index: HashMap<(usize, usize), usize> = HashMap::new();
    let mut edges: Vec<EdgeInfo> = Vec::new();
    let add = |loops: &[Vec<Vec2>],
               from_a: bool,
               verts: &mut Verts,
               edges: &mut Vec<EdgeInfo>,
               edge_index: &mut HashMap<(usize, usize), usize>|
     -> Option<()> {
        for l in loops {
            let n = l.len();
            for i in 0..n {
                let (p, p2) = (*l.get(i)?, *l.get((i + 1) % n)?);
                if !p.is_finite() || !p2.is_finite() || p.near(p2, tol) {
                    continue;
                }
                let (u, v) = (verts.id(p), verts.id(p2));
                if u == v {
                    continue;
                }
                let key = (u.min(v), u.max(v));
                match edge_index.get(&key) {
                    Some(&i) => {
                        if let Some(e) = edges.get_mut(i) {
                            if from_a {
                                e.from_a = true;
                            } else {
                                e.from_b = true;
                            }
                        }
                    }
                    None => {
                        if edges.len() >= MAX_EDGES {
                            return None;
                        }
                        edge_index.insert(key, edges.len());
                        edges.push(EdgeInfo { u, v, from_a, from_b: !from_a });
                    }
                }
            }
        }
        Some(())
    };
    add(ta, true, &mut verts, &mut edges, &mut edge_index)?;
    add(tb, false, &mut verts, &mut edges, &mut edge_index)?;

    let result = |in_a: bool, in_b: bool| match op {
        Op::Union => in_a || in_b,
        Op::Subtract => in_a && !in_b,
        Op::Intersect => in_a && in_b,
    };

    // Directed kept edges: `from -> list of to`, with interior of the op's result on the left.
    let mut out_edges: HashMap<usize, Vec<usize>> = HashMap::new();
    for e in &edges {
        let (p, pv) = (verts.pts.get(e.u).copied()?, verts.pts.get(e.v).copied()?);
        let dir = (pv - p).normalized();
        if dir == Vec2::ZERO {
            continue;
        }
        let left = dir.perp();
        let len = p.dist(pv);
        let eps = (tol * 0.25).min(len * 0.1);
        let mid = p.mid(pv);
        let (sl, sr) = (mid + left * eps, mid - left * eps);
        let rl = result(inside(ta, sl), inside(tb, sl));
        let rr = result(inside(ta, sr), inside(tb, sr));
        if rl == rr {
            continue; // interior wall or outside both ways: not a result boundary
        }
        let (from, to) = if rl { (e.u, e.v) } else { (e.v, e.u) };
        out_edges.entry(from).or_default().push(to);
    }

    let mut visited: HashSet<(usize, usize)> = HashSet::new();
    let mut loops: Vec<Vec<Vec2>> = Vec::new();
    let mut starts: Vec<(usize, usize)> = out_edges.iter().flat_map(|(&u, vs)| vs.iter().map(move |&v| (u, v))).collect();
    starts.sort_unstable();
    // Total turn-following steps across every trace, bounded by a small multiple of the kept
    // edges: a well-formed cycle uses each edge once, so this only trips on hostile input.
    let mut budget = starts.len().saturating_mul(4).max(16);
    for (u0, v0) in starts {
        if visited.contains(&(u0, v0)) {
            continue;
        }
        if loops.len() >= MAX_TRACE_LOOPS {
            return None;
        }
        let mut ids = vec![u0];
        let mut used = vec![(u0, v0)];
        let (mut u, mut v) = (u0, v0);
        let mut closed = false;
        loop {
            ids.push(v);
            if budget == 0 {
                break;
            }
            budget -= 1;
            let (Some(pv), Some(pu)) = (verts.pts.get(v).copied(), verts.pts.get(u).copied()) else { break };
            let back = (pu - pv).angle();
            let mut best: Option<(f64, usize)> = None;
            for &w in out_edges.get(&v).into_iter().flatten() {
                let Some(pw) = verts.pts.get(w).copied() else { continue };
                let a = (pw - pv).angle();
                let mut cw = norm_angle(back - a);
                if cw < 1e-12 {
                    cw = TAU;
                }
                if best.is_none_or(|(b, _)| cw < b) {
                    best = Some((cw, w));
                }
            }
            let Some((_, w)) = best else { break };
            u = v;
            v = w;
            used.push((u, v));
            if u == u0 && v == v0 {
                ids.pop();
                closed = true;
                break;
            }
        }
        if !closed || ids.len() < 3 {
            return None;
        }
        visited.extend(used);
        let pts = ids.iter().map(|&i| verts.pts.get(i).copied()).collect::<Option<Vec<_>>>()?;
        loops.push(pts);
    }
    Some(loops)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f64, y0: f64, s: f64) -> Vec<Vec2> {
        vec![Vec2::new(x0, y0), Vec2::new(x0 + s, y0), Vec2::new(x0 + s, y0 + s), Vec2::new(x0, y0 + s)]
    }

    #[test]
    fn union_of_two_adjacent_squares_merges() {
        let ta = vec![square(0.0, 0.0, 1.0)];
        let tb = vec![square(1.0, 0.0, 1.0)];
        let out = merge(&ta, &tb, Op::Union, 1e-9).unwrap();
        println!("UNION loops: {out:?}");
        assert_eq!(out.len(), 1);
    }
}
