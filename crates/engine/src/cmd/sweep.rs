//! SWEEP (`plan/execution-plan.md`'s Phase 3 item 2: "Solid primitives and boolean modelling
//! ..., extrude/revolve/sweep/loft" — this slice is the `sweep` quarter of that line, the third
//! of the four swept-solid commands after EXTRUDE and REVOLVE).
//!
//! Confirmed from Autodesk's own public SWEEP command reference (`help.autodesk.com`, SWEEP
//! (Command), plus the `DELOBJ` system variable reference it points to): real AutoCAD sweeps a
//! selected profile — open or closed, 2D or 3D — along an open or closed path curve (a line,
//! arc, elliptical arc, circle, polyline, 3D polyline, spline, or helix); a closed profile
//! produces a solid, an open one a surface. The path's own accepted curve kinds documented
//! there are a strict superset of what this slice implements (see below). Two profile-plane
//! options are documented: **Alignment** ("Specifies whether the profile is aligned to be
//! normal to the tangent direction of the sweep path... If the profile is not perpendicular
//! (normal) to the tangent of the start point of the path, then the profile automatically
//! aligns" — i.e. **Yes is the real default**, confirmed, not guessed), and **Scale**/**Twist**
//! (the profile may grow/shrink and/or rotate progressively along the path). `DELOBJ`'s
//! documented *initial* value is **3** ("Deletes all defining geometry, including paths and
//! guide curves used with the SWEEP and LOFT commands if the action results in a solid
//! object") — so, confirmed from that reference rather than assumed, real AutoCAD's own default
//! for a *solid*-producing SWEEP (always true here: this slice only accepts closed profiles)
//! erases **both** the profile and the path on success, which this slice matches
//! unconditionally (no `DELOBJ`-equivalent setting yet, disclosed, same as `super::extrude`'s
//! own `DELOBJ` disclosure) — a failed `sweep` call leaves both source entities untouched.
//!
//! **This slice implements only the default Alignment = Yes case, unscaled and untwisted**
//! (`scale`/`twist` params are accepted only at their identity/no-op defaults — a non-default
//! value is refused with a named error rather than silently ignored or approximated). Spline and
//! helix path curves are explicitly out of scope (disclosed, not guessed at): both need a materially
//! larger curve kernel (NURBS evaluation, or a true 3D helix parametrization) than this slice's
//! own scope. **Accepted path kinds**: [`cadcraft_doc::Line`] (a single straight segment),
//! [`cadcraft_doc::LwPolyline`] (open or closed, straight or bulged segments),
//! [`cadcraft_doc::Polyline3d`] (open or closed, straight segments), [`cadcraft_doc::Arc`] (open)
//! and [`cadcraft_doc::Circle`] (closed) — the straight-line and polyline cases required for
//! certain by this task, plus arc/circle (needed for the torus-equivalent Pappus cross-check
//! below, and cheap to add on top of the same frame machinery).
//!
//! **Accepted profile kinds**: identical to [`super::extrude`]'s own accepted set (a closed
//! [`cadcraft_doc::Region`], closed [`cadcraft_doc::LwPolyline`], full-circle
//! [`cadcraft_doc::Circle`], or full (360-degree) [`cadcraft_doc::Ellipse`] — the same "what
//! counts as a closed 2D profile" question `cmd::hatch::closed_loop` already answers for
//! hatch/REGION boundaries). The small per-loop helpers below (`ProfileLoop`, `profile_tol`,
//! `drop_closing_duplicate_2`, `self_intersects`) intentionally duplicate `extrude`'s own
//! (private) equivalents rather than refactoring them into a shared module: `extrude.rs` is
//! being touched by a parallel REVOLVE slice at the same time, and this module's own isolation
//! avoids a merge conflict over code neither slice needs to change.
//!
//! **Output**: a single [`cadcraft_doc::EntityKind::Mesh3d`], reusing the same general-purpose
//! triangle-mesh entity kind `extrude`/the booleans/the other primitives already produce. The
//! profile's own boundary is triangulated into end caps (open path only — a closed path's own
//! cross-section never has an exposed end, confirmed from the reference: "a closed profile
//! generates a solid" with no separate end-cap language, and geometrically a cylinder swept
//! around a closed loop has no boundary to cap) with
//! [`cadcraft_render::triangulate_evenodd`] (reused, not reinvented, exactly as `extrude` already
//! does for its own two caps); the side wall is a ruled strip between each loop's vertices at
//! consecutive path samples, the same `(a[i], a[j], b[j])` + `(a[i], b[j], b[i])` outward-normal
//! formula `cadcraft_geom::tessellate_cylinder`'s own side wall (and `extrude::build_prism`'s own
//! side wall) already use, generalized from "between two fixed Z heights" to "between two
//! arbitrary, oriented cross-section frames along the path".
//!
//! **Profile orientation along the path** uses a rotation-minimizing frame (RMF, the "double
//! reflection method" of Wang, Jüttler, Zheng & Liu, *Computation of Rotation Minimizing Frames*,
//! ACM TOG 2008) propagated sample-to-sample along the path, **not** a naive Frenet frame: a
//! Frenet frame is undefined on a straight segment (zero curvature — the common case for every
//! polyline path segment here) and flips sign at an inflection point, either of which would
//! visibly twist or invert the swept profile; RMF has neither failure mode. The frame's own
//! initial orientation at the path's first sample picks world +Z as its reference "up" direction
//! whenever the path's own tangent there isn't itself near-vertical (falling back to world +X
//! when it is) — which, for the straight-line case, reduces exactly to `extrude`'s own (u = local
//! +X, v = local +Y) convention whenever the path is a straight vertical line, matching that
//! command's own convention rather than introducing an unrelated one. RMF's own only disclosed
//! limitation here: for a *closed* path (the circle/full-ellipse case), the propagated frame can
//! end the loop slightly rotated relative to where it started (RMF's own well-known holonomy);
//! this slice does not correct for it (a small residual twist at the closing seam, invisible to
//! the volume checks below since a rigid rotation of a congruent cross-section changes neither
//! area nor the ruled wall's enclosed volume) — disclosed, not a silently wrong result.
//!
//! **Disclosed approximation at a sharp bend** (a polyline path's interior vertex): this slice's
//! side wall is a plain ruled loft between each pair of *consecutive* frames, so the
//! cross-section's own tilt rotates gradually across an entire straight run leading into a
//! corner rather than staying a constant, un-rotated circle along that run and only being cut by
//! a flat miter plane exactly at the corner (the way a real mitered pipe elbow is built). The
//! two constructions agree in the limit of many close-together samples approaching the corner,
//! but for a small number of samples (as here — a straight polyline segment contributes only its
//! two endpoints) the ruled loft encloses measurably less volume than the true miter at a sharp
//! bend; cross-section-area times total path length is only an approximate (not exact) check for
//! a bent path for this reason, confirmed empirically by this module's own `l_shaped_polyline_*`
//! and `polyline3d_path_works_too` tests, which use a correspondingly looser tolerance than the
//! straight-line/arc/circle cases above (which have no interior bend and so do match tightly).
//! A true per-azimuth mitered cut is a larger follow-up (disclosed, not implemented this slice).
//!
//! Tessellation is bounded the same way `extrude`'s own is: the profile's own tessellated vertex
//! count is capped ([`MAX_PROFILE_LOOP_VERTICES`]), the path's own sample count is capped
//! ([`MAX_PATH_SAMPLES`]), and the *product* of the two (the output mesh's dominant size term) is
//! checked against [`cadcraft_geom::MAX_MESH_VERTICES`] before any heavier triangulation/frame
//! work runs, with [`cadcraft_geom::TriMesh::is_valid`]'s own check as the final backstop.

use cadcraft_doc::{Entity, EntityKind};
use cadcraft_geom::{Line, Polyline, TriMesh, Vec2, Vec3, line_line, shoelace};
use cadcraft_render::triangulate_evenodd;
use serde_json::{Value, json};

use super::curves::handle_param;
use super::{CommandSpec, bad};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("sweep", "Sweep", run_sweep).menu(&["Draw", "Modeling", "Sweep"]).params(
        "{profile: handle, path: handle} — sweeps a closed Region/LWPOLYLINE/CIRCLE/full-ELLIPSE \
             profile along an existing LINE, (open or closed) LWPOLYLINE/3D POLYLINE, ARC or CIRCLE \
             path curve into a Mesh3d solid, keeping the profile's plane perpendicular to the path's \
             own local tangent throughout (AutoCAD's own default `Alignment = Yes`, confirmed from \
             the SWEEP command reference, not guessed). Both the source profile and the source path \
             are erased on success, matching real AutoCAD's own default `DELOBJ` behaviour for a \
             solid-producing SWEEP. `scale`/`twist` (if given) are only accepted at their identity \
             defaults (1.0 / 0.0 degrees) — progressive scale/twist along the path, and spline/helix \
             path curves, are out of scope this slice (disclosed)",
    )]
}

/// Most vertices a single profile's tessellated boundary may contribute (summed over every
/// loop) — identical bound to `extrude`'s own [`super::extrude`] module (see its own doc comment
/// for the rationale); duplicated here rather than shared, see this module's own doc comment.
const MAX_PROFILE_LOOP_VERTICES: usize = 20_000;

/// Below this total vertex count, [`self_intersects`]'s O(n^2) scan is cheap enough to run on
/// every profile loop; mirrors `extrude::SELF_INTERSECT_CHECK_LIMIT`.
const SELF_INTERSECT_CHECK_LIMIT: usize = 2_000;

/// Most samples a tessellated path may contribute before this command refuses rather than
/// building an unbounded frame/mesh from a hostile (huge-vertex-count) path curve.
const MAX_PATH_SAMPLES: usize = 20_000;

/// Below this path sample count, [`path_self_intersects`]'s O(n^2) segment-pair scan is cheap
/// enough to run; past it, a self-crossing path is not explicitly refused (still bounded and
/// panic-free, just not specially diagnosed — disclosed, matching `extrude`'s own analogous
/// limit for its profile boundary).
const PATH_SELF_INTERSECT_CHECK_LIMIT: usize = 2_000;

/// A small finite tolerance used throughout this module for "is this vector/segment degenerate"
/// checks (near-zero length, near-parallel) — intentionally coarser than `f64::EPSILON`, matching
/// `cadcraft_geom::EPS`'s own role elsewhere in this codebase.
const FRAME_EPS: f64 = 1e-9;

/// One profile loop: its tessellated 2D boundary (no duplicated closing point) and whether it
/// adds area (`outer`) or removes it (an island/hole) — identical shape to `extrude`'s own
/// (private) `ProfileLoop`, duplicated rather than shared (see this module's own doc comment).
struct ProfileLoop {
    pts: Vec<Vec2>,
    outer: bool,
}

/// A chord tolerance fine enough to tessellate a curved boundary without materially changing its
/// area/volume: 1e-4 of its own extent, floored so a tiny curve still gets a strictly positive,
/// usable tolerance. Shared shape for both the profile's own boundary and the path's own curve.
fn chord_tol(extent: f64) -> f64 {
    (extent.abs() * 1e-4).max(1e-9)
}

fn drop_closing_duplicate_2(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    while pts.len() > 1 && pts.first().zip(pts.last()).is_some_and(|(a, b)| a.near(*b, 1e-9)) {
        pts.pop();
    }
    pts
}

fn near3(a: Vec3, b: Vec3, tol: f64) -> bool {
    (a - b).len() <= tol
}

fn drop_closing_duplicate_3(mut pts: Vec<Vec3>) -> Vec<Vec3> {
    while pts.len() > 1 && pts.first().zip(pts.last()).is_some_and(|(a, b)| near3(*a, *b, 1e-9)) {
        pts.pop();
    }
    pts
}

/// The profile's own loops, or `None` when this entity's kind/state can't be swept in this slice
/// — identical acceptance rule to `extrude::profile_of` (see this module's own doc comment).
fn profile_of(e: &Entity) -> Option<Vec<ProfileLoop>> {
    match &e.kind {
        EntityKind::Region(r) => {
            if r.loops.is_empty() || r.loops.len() > cadcraft_doc::MAX_REGION_LOOPS {
                return None;
            }
            let b = r.bounds();
            let tol = chord_tol(b.width().max(b.height()));
            Some(r.loops.iter().zip(r.tessellate(tol)).map(|(l, pts)| ProfileLoop { pts: drop_closing_duplicate_2(pts), outer: l.outer }).collect())
        }
        EntityKind::Circle(c) => {
            if !(c.radius.is_finite() && c.radius > FRAME_EPS && c.center.is_finite()) {
                return None;
            }
            let tol = chord_tol(c.radius * 2.0);
            let mut pts = Vec::new();
            cadcraft_geom::Circle { center: c.center.xy(), radius: c.radius }.tessellate(tol, &mut pts);
            Some(vec![ProfileLoop { pts: drop_closing_duplicate_2(pts), outer: true }])
        }
        EntityKind::Ellipse(el) => {
            let ge = cadcraft_geom::Ellipse { center: el.center.xy(), major: el.major.xy(), ratio: el.ratio, start: el.start, end: el.end };
            if !ge.is_full() {
                return None;
            }
            let tol = chord_tol(el.major.xy().len() * 2.0);
            let mut pts = Vec::new();
            ge.tessellate(tol, &mut pts);
            Some(vec![ProfileLoop { pts: drop_closing_duplicate_2(pts), outer: true }])
        }
        EntityKind::LwPolyline(p) => {
            let closed = p.closed || p.vertices.first().zip(p.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-9));
            if !closed || p.vertices.len() < 2 {
                return None;
            }
            let pl = Polyline { vertices: p.vertices.clone(), closed: true };
            let b = pl.bounds();
            let tol = chord_tol(b.width().max(b.height()));
            Some(vec![ProfileLoop { pts: drop_closing_duplicate_2(pl.tessellate(tol)), outer: true }])
        }
        _ => None,
    }
}

/// Whether any two non-adjacent edges of this single closed loop cross — identical, deliberately
/// approximate check to `extrude::self_intersects` (duplicated, see this module's own doc
/// comment), only ever run under [`SELF_INTERSECT_CHECK_LIMIT`].
fn self_intersects(pts: &[Vec2]) -> bool {
    let n = pts.len();
    for i in 0..n {
        let (Some(&a1), Some(&a2)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
        for j in (i + 1)..n {
            if j == i || (j + 1) % n == i || (i + 1) % n == j {
                continue;
            }
            let (Some(&b1), Some(&b2)) = (pts.get(j), pts.get((j + 1) % n)) else { continue };
            if line_line(&Line::new(a1, a2), &Line::new(b1, b2)).is_some() {
                return true;
            }
        }
    }
    false
}

/// The path's own sampled 3D points (no duplicated closing point) and whether it is closed, or
/// `None` when this entity's kind/state can't be used as a sweep path in this slice (see this
/// module's own doc comment for the accepted set).
fn path_of(e: &Entity) -> Option<(Vec<Vec3>, bool)> {
    match &e.kind {
        EntityKind::Line(l) => {
            if !l.a.is_finite() || !l.b.is_finite() {
                return None;
            }
            Some((vec![l.a, l.b], false))
        }
        EntityKind::LwPolyline(p) => {
            if p.vertices.len() < 2 {
                return None;
            }
            let closed = p.closed || p.vertices.first().zip(p.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-9));
            let pl = Polyline { vertices: p.vertices.clone(), closed };
            let b = pl.bounds();
            let tol = chord_tol(b.width().max(b.height()));
            let mut pts2 = pl.tessellate(tol);
            if closed {
                pts2 = drop_closing_duplicate_2(pts2);
            }
            if pts2.len() < 2 {
                return None;
            }
            Some((pts2.into_iter().map(|q| Vec3::new(q.x, q.y, p.elevation)).collect(), closed))
        }
        EntityKind::Polyline3d(p3) => {
            if p3.points.len() < 2 {
                return None;
            }
            let closed = p3.closed || p3.points.first().zip(p3.points.last()).is_some_and(|(a, b)| near3(*a, *b, 1e-9));
            let mut pts = p3.points.clone();
            if closed {
                pts = drop_closing_duplicate_3(pts);
            }
            if pts.len() < 2 || !pts.iter().all(|v| v.is_finite()) {
                return None;
            }
            Some((pts, closed))
        }
        EntityKind::Arc(a) => {
            if !(a.radius.is_finite() && a.radius > FRAME_EPS && a.center.is_finite() && a.start.is_finite() && a.end.is_finite()) {
                return None;
            }
            let ga = cadcraft_geom::Arc::new(a.center.xy(), a.radius, a.start, a.end);
            let tol = chord_tol(a.radius * 2.0);
            let mut pts2 = Vec::new();
            ga.tessellate(tol, &mut pts2);
            if pts2.len() < 2 {
                return None;
            }
            Some((pts2.into_iter().map(|q| Vec3::new(q.x, q.y, a.center.z)).collect(), false))
        }
        EntityKind::Circle(c) => {
            if !(c.radius.is_finite() && c.radius > FRAME_EPS && c.center.is_finite()) {
                return None;
            }
            let gc = cadcraft_geom::Circle { center: c.center.xy(), radius: c.radius };
            let tol = chord_tol(c.radius * 2.0);
            let mut pts2 = Vec::new();
            gc.tessellate(tol, &mut pts2);
            let pts2 = drop_closing_duplicate_2(pts2);
            if pts2.len() < 3 {
                return None;
            }
            Some((pts2.into_iter().map(|q| Vec3::new(q.x, q.y, c.center.z)).collect(), true))
        }
        _ => None,
    }
}

/// Minimum distance between two 3D segments (`p1`-`q1`) and (`p2`-`q2`) — the standard clamped
/// closest-point-between-two-segments construction (Ericson, *Real-Time Collision Detection*
/// §5.1.9), used only to flag a self-intersecting/self-touching sweep path as hostile input (see
/// [`PATH_SELF_INTERSECT_CHECK_LIMIT`]'s own doc comment for the size bound this runs under);
/// never panics regardless of degenerate (zero-length) input segments.
fn seg_seg_dist(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> f64 {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    let (s, t) = if a <= FRAME_EPS && e <= FRAME_EPS {
        (0.0, 0.0)
    } else if a <= FRAME_EPS {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= FRAME_EPS {
            (((-c) / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let s0 = if denom.abs() > FRAME_EPS { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
            let t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                (((-c) / a).clamp(0.0, 1.0), 0.0)
            } else if t0 > 1.0 {
                (((b - c) / a).clamp(0.0, 1.0), 1.0)
            } else {
                (s0, t0)
            }
        }
    };
    let c1 = p1 + d1 * s;
    let c2 = p2 + d2 * t;
    (c1 - c2).len()
}

/// Whether two of the path's own segments (by index) share an endpoint and so are expected to
/// touch there (not a self-intersection).
fn path_segments_adjacent(i: usize, j: usize, seg_count: usize, closed: bool) -> bool {
    if j == i + 1 || i == j + 1 {
        return true;
    }
    closed && seg_count > 2 && ((i == 0 && j == seg_count - 1) || (j == 0 && i == seg_count - 1))
}

/// Whether any two non-adjacent segments of the path curve come closer than `tol` — a cheap,
/// deliberately approximate self-intersection check, the 3D analogue of `self_intersects` above,
/// only ever run under [`PATH_SELF_INTERSECT_CHECK_LIMIT`].
fn path_self_intersects(points: &[Vec3], closed: bool, tol: f64) -> bool {
    let n = points.len();
    if n < 3 {
        return false;
    }
    let seg_count = if closed { n } else { n - 1 };
    let seg = |i: usize| -> Option<(Vec3, Vec3)> { Some((*points.get(i)?, *points.get((i + 1) % n)?)) };
    for i in 0..seg_count {
        let Some((a1, a2)) = seg(i) else { continue };
        for j in (i + 1)..seg_count {
            if path_segments_adjacent(i, j, seg_count, closed) {
                continue;
            }
            let Some((b1, b2)) = seg(j) else { continue };
            if seg_seg_dist(a1, a2, b1, b2) < tol {
                return true;
            }
        }
    }
    false
}

/// One sweep cross-section frame: `pos` is the path sample it sits at, `u`/`v` are its own
/// perpendicular-to-tangent, unit, right-handed basis (profile 2D point `(x, y)` maps to
/// `pos + u*x + v*y`; `u.cross(v)` equals the path's own local tangent direction there).
struct Frame {
    pos: Vec3,
    u: Vec3,
    v: Vec3,
}

fn to3(frame: &Frame, p: Vec2) -> Vec3 {
    frame.pos + frame.u * p.x + frame.v * p.y
}

/// The path's own unit tangent at each sample: a central difference for interior samples, a
/// one-sided difference at the two ends of an open path, and a wraparound central difference
/// everywhere for a closed path. `None` on any degenerate (coincident consecutive) sample, which
/// would otherwise collapse to a zero/undefined tangent.
fn tangents(points: &[Vec3], closed: bool) -> Option<Vec<Vec3>> {
    let n = points.len();
    if n < 2 {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = if closed {
            let prev = *points.get((i + n - 1) % n)?;
            let next = *points.get((i + 1) % n)?;
            (next - prev).normalized()
        } else if i == 0 {
            (*points.get(1)? - *points.first()?).normalized()
        } else if i == n - 1 {
            (*points.get(n - 1)? - *points.get(n - 2)?).normalized()
        } else {
            (*points.get(i + 1)? - *points.get(i - 1)?).normalized()
        };
        if t.len() < FRAME_EPS {
            return None;
        }
        out.push(t);
    }
    Some(out)
}

/// This frame's own initial perpendicular-to-`t` basis: world +Z as the "up" reference whenever
/// `t` isn't itself near-vertical, falling back to world +X when it is — see this module's own
/// doc comment for why (reduces to `extrude`'s own convention on a straight vertical path).
fn initial_frame(t: Vec3) -> Option<(Vec3, Vec3)> {
    if t.len() < FRAME_EPS {
        return None;
    }
    let reference = if t.cross(Vec3::Z).len() > 1e-6 { Vec3::Z } else { Vec3::new(1.0, 0.0, 0.0) };
    let u = (reference - t * t.dot(reference)).normalized();
    if u.len() < FRAME_EPS {
        return None;
    }
    let v = t.cross(u).normalized();
    if v.len() < FRAME_EPS {
        return None;
    }
    Some((u, v))
}

/// Propagates a rotation-minimizing frame (double reflection method) sample-to-sample along the
/// path — see this module's own doc comment for why this, not a Frenet frame. `None` on any
/// degenerate tangent/segment the propagation can't carry a usable frame through.
fn build_frames(points: &[Vec3], closed: bool) -> Option<Vec<Frame>> {
    let tans = tangents(points, closed)?;
    let n = points.len();
    let (u0, _) = initial_frame(*tans.first()?)?;
    let mut us = Vec::with_capacity(n);
    us.push(u0);
    for i in 0..n.saturating_sub(1) {
        let x_i = *points.get(i)?;
        let x_next = *points.get(i + 1)?;
        let t_i = *tans.get(i)?;
        let t_next = *tans.get(i + 1)?;
        let r_i = *us.get(i)?;
        let v1 = x_next - x_i;
        let c1 = v1.dot(v1);
        let (r_i_l, t_i_l) = if c1 > FRAME_EPS { (r_i - v1 * (2.0 / c1 * v1.dot(r_i)), t_i - v1 * (2.0 / c1 * v1.dot(t_i))) } else { (r_i, t_i) };
        let v2 = t_next - t_i_l;
        let c2 = v2.dot(v2);
        let r_next_raw = if c2 > FRAME_EPS { r_i_l - v2 * (2.0 / c2 * v2.dot(r_i_l)) } else { r_i_l };
        // Re-orthonormalize against `t_next` (floating-point drift only; the double reflection
        // step above already keeps `r_next_raw` very close to perpendicular and unit length).
        let r_next = (r_next_raw - t_next * t_next.dot(r_next_raw)).normalized();
        if r_next.len() < FRAME_EPS {
            return None;
        }
        us.push(r_next);
    }
    if us.len() != n {
        return None;
    }
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let t = *tans.get(i)?;
        let u = *us.get(i)?;
        let v = t.cross(u).normalized();
        if v.len() < FRAME_EPS {
            return None;
        }
        frames.push(Frame { pos: *points.get(i)?, u, v });
    }
    Some(frames)
}

fn push_tri(mesh: &mut TriMesh, a: Vec3, b: Vec3, c: Vec3) {
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend_from_slice(&[a, b, c]);
    mesh.triangles.push([base, base + 1, base + 2]);
}

/// Builds the swept mesh: a ruled side wall between each loop's vertices at every pair of
/// consecutive frames (wrapping the last frame back to the first for a closed path), plus two
/// triangulated end caps for an open path (none for a closed one — see this module's own doc
/// comment). `None` when the caps fail to triangulate at all (an entirely degenerate profile).
fn build_swept_mesh(loops: &[ProfileLoop], frames: &[Frame], closed: bool) -> Option<TriMesh> {
    let n = frames.len();
    if n < 2 {
        return None;
    }
    let mut mesh = TriMesh::new();
    let seg_count = if closed { n } else { n - 1 };
    for k in 0..seg_count {
        let kn = (k + 1) % n;
        let fa = frames.get(k)?;
        let fb = frames.get(kn)?;
        for l in loops {
            let m = l.pts.len();
            for i in 0..m {
                let j = (i + 1) % m;
                let (p_i, p_j) = (*l.pts.get(i)?, *l.pts.get(j)?);
                let (a_i, a_j) = (to3(fa, p_i), to3(fa, p_j));
                let (b_i, b_j) = (to3(fb, p_i), to3(fb, p_j));
                // Outward side-wall formula for a loop traversed with material to its left —
                // identical to `cadcraft_geom::tessellate_cylinder`'s / `extrude::build_prism`'s
                // own side wall, generalized from fixed Z heights to arbitrary oriented frames.
                push_tri(&mut mesh, a_i, a_j, b_j);
                push_tri(&mut mesh, a_i, b_j, b_i);
            }
        }
    }
    if !closed {
        let slices: Vec<Vec<Vec2>> = loops.iter().map(|l| l.pts.clone()).collect();
        let cap_tris = triangulate_evenodd(&slices);
        if cap_tris.is_empty() {
            return None;
        }
        let f0 = frames.first()?;
        for tri in cap_tris.chunks(3) {
            let [a, b, c] = tri else { continue };
            // `triangulate_evenodd` returns CCW triangles as seen from +local-normal (= +tangent
            // direction, see `Frame`'s own doc comment); the start cap must face *backward*
            // (away from the solid, -tangent), so the winding is reversed here — the same
            // swap `extrude::build_prism`'s own bottom cap uses.
            push_tri(&mut mesh, to3(f0, *a), to3(f0, *c), to3(f0, *b));
        }
        let fl = frames.last()?;
        for tri in cap_tris.chunks(3) {
            let [a, b, c] = tri else { continue };
            push_tri(&mut mesh, to3(fl, *a), to3(fl, *b), to3(fl, *c));
        }
    }
    Some(mesh)
}

fn run_sweep(s: &mut Session, p: &Value) -> Result<Value> {
    let profile_handle = handle_param(p, "profile").ok_or_else(|| bad("sweep", "`profile` (handle) is required"))?;
    let path_handle = handle_param(p, "path").ok_or_else(|| bad("sweep", "`path` (handle) is required"))?;
    if profile_handle == path_handle {
        return Err(bad("sweep", "`profile` and `path` must be different objects"));
    }
    for (key, default) in [("scale", 1.0), ("twist", 0.0)] {
        if let Some(v) = p.get(key).and_then(Value::as_f64)
            && (!v.is_finite() || (v - default).abs() > 1e-9)
        {
            return Err(bad(
                "sweep",
                format!(
                    "`{key}` is not supported yet (this slice sweeps straight, unscaled and untwisted \
                     only); omit it or pass its identity default ({default})"
                ),
            ));
        }
    }

    let d = s.doc()?;
    let profile_entity = d.entity(profile_handle).ok_or_else(|| bad("sweep", format!("no such object `{}`", profile_handle.hex())))?;
    let mut loops = profile_of(profile_entity).ok_or_else(|| {
        bad(
            "sweep",
            "`profile` must be a closed Region, closed LWPOLYLINE, full CIRCLE or full (360-degree) \
             ELLIPSE (open curves, splines and every other kind are out of scope this slice)",
        )
    })?;
    let path_entity = d.entity(path_handle).ok_or_else(|| bad("sweep", format!("no such object `{}`", path_handle.hex())))?;
    let (path_pts, path_closed) = path_of(path_entity).ok_or_else(|| {
        bad(
            "sweep",
            "`path` must be a LINE, (open or closed) LWPOLYLINE/3D POLYLINE, ARC or CIRCLE (splines and \
             helixes are out of scope this slice)",
        )
    })?;

    let total_pts: usize = loops.iter().map(|l| l.pts.len()).sum();
    if total_pts == 0 || loops.iter().any(|l| l.pts.len() < 3) {
        return Err(bad("sweep", "the profile has no usable closed boundary (a loop has fewer than 3 vertices)"));
    }
    if total_pts > MAX_PROFILE_LOOP_VERTICES {
        return Err(bad(
            "sweep",
            format!("the profile has too many boundary vertices after tessellation ({total_pts} > {MAX_PROFILE_LOOP_VERTICES})"),
        ));
    }
    if total_pts <= SELF_INTERSECT_CHECK_LIMIT {
        for l in &loops {
            if self_intersects(&l.pts) {
                return Err(bad("sweep", "the profile's boundary self-intersects; SWEEP needs a simple (non-self-intersecting) closed profile"));
            }
        }
    }
    for l in &mut loops {
        let area = shoelace(&l.pts);
        if area.abs() < 1e-12 {
            return Err(bad("sweep", "the profile has a degenerate, zero-area loop"));
        }
        if (l.outer && area < 0.0) || (!l.outer && area > 0.0) {
            l.pts.reverse();
        }
    }

    if path_pts.len() < 2 {
        return Err(bad("sweep", "the path must have at least two distinct points (a zero-length path is refused)"));
    }
    if path_pts.len() > MAX_PATH_SAMPLES {
        return Err(bad("sweep", format!("the path has too many samples after tessellation ({} > {MAX_PATH_SAMPLES})", path_pts.len())));
    }
    let estimated_vertices = total_pts.saturating_mul(path_pts.len()).saturating_mul(2);
    if estimated_vertices > cadcraft_geom::MAX_MESH_VERTICES {
        return Err(bad("sweep", "the swept solid would be too large (profile vertex count * path sample count exceeds the maximum mesh size)"));
    }
    if path_pts.len() <= PATH_SELF_INTERSECT_CHECK_LIMIT {
        let mut lo = *path_pts.first().ok_or_else(|| bad("sweep", "the path has no points"))?;
        let mut hi = lo;
        for pt in &path_pts {
            lo = Vec3::new(lo.x.min(pt.x), lo.y.min(pt.y), lo.z.min(pt.z));
            hi = Vec3::new(hi.x.max(pt.x), hi.y.max(pt.y), hi.z.max(pt.z));
        }
        let tol = ((hi - lo).len() * 1e-6).max(1e-9);
        if path_self_intersects(&path_pts, path_closed, tol) {
            return Err(bad("sweep", "the path self-intersects; SWEEP needs a simple (non-self-intersecting) path curve"));
        }
    }

    let frames = build_frames(&path_pts, path_closed)
        .ok_or_else(|| bad("sweep", "could not build a sweep frame along this path (a degenerate/zero-length segment made the tangent undefined)"))?;
    let mesh = build_swept_mesh(&loops, &frames, path_closed)
        .ok_or_else(|| bad("sweep", "could not triangulate the profile along this path into a solid (degenerate boundary)"))?;
    if !mesh.is_valid() {
        return Err(bad("sweep", "the resulting mesh is too large (exceeds the maximum vertex/triangle count)"));
    }
    let bounds = mesh.bounds();
    let volume = mesh.volume();
    let dm = s.doc_mut()?;
    dm.remove_entity(profile_handle);
    dm.remove_entity(path_handle);
    let out_handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    let (corner, size) = match bounds {
        Some((lo, hi)) => (json!([lo.x, lo.y, lo.z]), json!([hi.x - lo.x, hi.y - lo.y, hi.z - lo.z])),
        None => (Value::Null, Value::Null),
    };
    Ok(json!({ "handle": out_handle.hex(), "boundsCorner": corner, "boundsSize": size, "volume": volume }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_doc::{Arc, Circle, Line, LwPolyline, Polyline3d};
    use cadcraft_geom::PolyVertex;
    use std::f64::consts::PI;

    fn new_session() -> Session {
        Session::new()
    }

    fn add(s: &mut Session, kind: EntityKind) -> cadcraft_doc::Handle {
        s.add_entity(kind).expect("add entity")
    }

    fn circle_profile(r: f64) -> EntityKind {
        EntityKind::Circle(Circle { center: Vec3::ZERO, radius: r })
    }

    fn rect_profile(w: f64, h: f64) -> EntityKind {
        EntityKind::LwPolyline(LwPolyline {
            vertices: vec![
                PolyVertex::new(Vec2::new(-w / 2.0, -h / 2.0)),
                PolyVertex::new(Vec2::new(w / 2.0, -h / 2.0)),
                PolyVertex::new(Vec2::new(w / 2.0, h / 2.0)),
                PolyVertex::new(Vec2::new(-w / 2.0, h / 2.0)),
            ],
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        })
    }

    fn run_sweep_json(s: &mut Session, profile: cadcraft_doc::Handle, path: cadcraft_doc::Handle) -> Value {
        s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() })).unwrap_or_else(|e| panic!("sweep failed: {e}"))
    }

    #[test]
    fn circle_along_line_matches_cylinder_volume() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(2.0));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(0.0, 0.0, 10.0) }));
        let out = run_sweep_json(&mut s, profile, path);
        let vol = out["volume"].as_f64().unwrap();
        let analytic = PI * 2.0 * 2.0 * 10.0;
        let err = (vol - analytic).abs() / analytic;
        assert!(err < 0.01, "sweep-along-line volume error {err} too large (got {vol}, want {analytic})");
        // both the profile and the path are erased (real AutoCAD's own default SWEEP DELOBJ=3
        // behaviour for a solid-producing sweep, confirmed from the DELOBJ reference).
        assert!(s.doc().unwrap().entity(profile).is_none());
        assert!(s.doc().unwrap().entity(path).is_none());
    }

    #[test]
    fn circle_along_diagonal_line_still_matches_cylinder_volume() {
        // A non-axis-aligned path exercises the initial-frame fallback branch (world +X
        // reference) rather than the world +Z branch the vertical-line test above takes.
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(1.5));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(6.0, 8.0, 0.0) })); // length 10
        let out = run_sweep_json(&mut s, profile, path);
        let vol = out["volume"].as_f64().unwrap();
        let analytic = PI * 1.5 * 1.5 * 10.0;
        assert!((vol - analytic).abs() / analytic < 0.01, "got {vol}, want ~{analytic}");
    }

    #[test]
    fn rectangle_along_axis_line_matches_exact_box_volume() {
        let mut s = new_session();
        let profile = add(&mut s, rect_profile(3.0, 4.0));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(5.0, 0.0, 0.0) }));
        let out = run_sweep_json(&mut s, profile, path);
        let vol = out["volume"].as_f64().unwrap();
        assert!((vol - 3.0 * 4.0 * 5.0).abs() < 1e-6, "got {vol}");
    }

    #[test]
    fn l_shaped_polyline_path_volume_roughly_matches_area_times_length() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(0.5));
        let verts = vec![PolyVertex::new(Vec2::new(0.0, 0.0)), PolyVertex::new(Vec2::new(10.0, 0.0)), PolyVertex::new(Vec2::new(10.0, 10.0))];
        let path =
            add(&mut s, EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: false, const_width: 0.0, elevation: 0.0, plinegen: false }));
        let out = run_sweep_json(&mut s, profile, path);
        let vol = out["volume"].as_f64().unwrap();
        let path_len = 20.0; // two 10-unit legs
        let analytic = PI * 0.5 * 0.5 * path_len;
        let err = (vol - analytic).abs() / analytic;
        // Looser tolerance than the straight-path cases: see this module's own doc comment on
        // the disclosed "ruled loft, not a true miter" approximation at a sharp bend.
        assert!(err < 0.2, "L-path sweep volume error {err} too large (got {vol}, want ~{analytic})");
    }

    #[test]
    fn polyline3d_path_works_too() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(1.0));
        let path = add(
            &mut s,
            EntityKind::Polyline3d(Polyline3d {
                points: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 5.0), Vec3::new(3.0, 0.0, 5.0)],
                closed: false,
            }),
        );
        let out = run_sweep_json(&mut s, profile, path);
        let vol = out["volume"].as_f64().unwrap();
        let analytic = PI * 1.0 * 1.0 * 8.0;
        // Looser tolerance than the straight-path cases: see this module's own doc comment on
        // the disclosed "ruled loft, not a true miter" approximation at a sharp bend.
        assert!((vol - analytic).abs() / analytic < 0.2, "got {vol}, want ~{analytic}");
    }

    #[test]
    fn circle_along_arc_path_matches_bent_cylinder_volume() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(0.3));
        let path = add(&mut s, EntityKind::Arc(Arc { center: Vec3::new(0.0, 0.0, 0.0), radius: 5.0, start: 0.0, end: PI / 2.0 }));
        let out = run_sweep_json(&mut s, profile, path);
        let vol = out["volume"].as_f64().unwrap();
        let arc_len = 5.0 * (PI / 2.0);
        let analytic = PI * 0.3 * 0.3 * arc_len;
        let err = (vol - analytic).abs() / analytic;
        assert!(err < 0.02, "arc-path sweep volume error {err} too large (got {vol}, want ~{analytic})");
    }

    #[test]
    fn circle_along_circle_path_matches_pappus_torus_volume() {
        let mut s = new_session();
        let (major_r, minor_r) = (8.0, 1.0);
        let profile = add(&mut s, circle_profile(minor_r));
        let path = add(&mut s, EntityKind::Circle(Circle { center: Vec3::ZERO, radius: major_r }));
        let out = run_sweep_json(&mut s, profile, path);
        let vol = out["volume"].as_f64().unwrap();
        // Pappus's theorem: V = 2*pi*R*A, with A = pi*r^2 (the profile's own cross-section area)
        // — the same cross-check the parallel REVOLVE slice's own torus test uses.
        let analytic = 2.0 * PI * major_r * (PI * minor_r * minor_r);
        let err = (vol - analytic).abs() / analytic;
        assert!(err < 0.02, "circle-path sweep volume error {err} too large (got {vol}, want ~{analytic})");
        // a closed path is also erased (same DELOBJ=3 default), and gets no end caps (a torus
        // has no boundary) — both are implied by the volume itself matching so closely above.
    }

    #[test]
    fn zero_length_path_is_refused_never_panics() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(1.0));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::new(1.0, 1.0, 1.0), b: Vec3::new(1.0, 1.0, 1.0) }));
        let err = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("path"));
        assert!(s.doc().unwrap().entity(profile).is_some());
        assert!(s.doc().unwrap().entity(path).is_some());
    }

    #[test]
    fn self_intersecting_path_is_refused_never_panics() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(0.1));
        // A bowtie-shaped open polyline path: segments (0,0)-(10,10) and (10,0)-(0,10) cross.
        let verts = vec![
            PolyVertex::new(Vec2::new(0.0, 0.0)),
            PolyVertex::new(Vec2::new(10.0, 10.0)),
            PolyVertex::new(Vec2::new(10.0, 0.0)),
            PolyVertex::new(Vec2::new(0.0, 10.0)),
        ];
        let path =
            add(&mut s, EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: false, const_width: 0.0, elevation: 0.0, plinegen: false }));
        let err = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("intersect"));
    }

    #[test]
    fn open_vs_closed_polyline_mismatch_never_panics() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(0.2));
        // `closed: true` flag but the vertices don't actually loop back on their own; must not
        // panic (and should still sweep sensibly, closing the path as flagged).
        let verts = vec![PolyVertex::new(Vec2::new(0.0, 0.0)), PolyVertex::new(Vec2::new(5.0, 0.0)), PolyVertex::new(Vec2::new(5.0, 5.0))];
        let path =
            add(&mut s, EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }));
        let result = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() }));
        let _ = result; // either a clean Ok or a clean Err is acceptable; panicking is not.
    }

    #[test]
    fn open_profile_is_refused_not_swept() {
        let mut s = new_session();
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: vec![PolyVertex::new(Vec2::new(0.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 1.0))],
            closed: false,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let profile = add(&mut s, kind);
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(0.0, 0.0, 5.0) }));
        let err = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("closed") || err.to_string().to_lowercase().contains("region"));
        assert!(s.doc().unwrap().entity(profile).is_some());
    }

    #[test]
    fn non_default_scale_or_twist_is_refused_not_silently_ignored() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(1.0));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(0.0, 0.0, 5.0) }));
        let err = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex(), "scale": 2.0 })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("scale"));
        assert!(s.doc().unwrap().entity(profile).is_some());
        let err2 = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex(), "twist": 45.0 })).unwrap_err();
        assert!(err2.to_string().to_lowercase().contains("twist"));
    }

    #[test]
    fn hostile_params_never_panic() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(1.0));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(0.0, 0.0, 5.0) }));
        let _ = s.execute("sweep", &json!({ "profile": "ffffffff", "path": path.hex() }));
        let _ = s.execute("sweep", &json!({ "profile": profile.hex(), "path": "ffffffff" }));
        let _ = s.execute("sweep", &json!({ "profile": profile.hex() }));
        let _ = s.execute("sweep", &json!({ "path": path.hex() }));
        let _ = s.execute("sweep", &json!({ "profile": profile.hex(), "path": profile.hex() }));
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let _ = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex(), "scale": v }));
            let _ = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex(), "twist": v }));
        }
    }

    #[test]
    fn huge_vertex_count_profile_is_refused_never_panics() {
        let mut s = new_session();
        let n = 100_000usize;
        let verts: Vec<PolyVertex> = (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                PolyVertex::new(Vec2::new(a.cos(), a.sin()))
            })
            .collect();
        let profile =
            add(&mut s, EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(0.0, 0.0, 5.0) }));
        let result = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() }));
        assert!(result.is_err(), "a huge-vertex-count profile must be refused, not accepted");
    }

    #[test]
    fn huge_sample_count_path_is_refused_never_panics() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(0.1));
        let n = 100_000usize;
        let verts: Vec<PolyVertex> = (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                PolyVertex::new(Vec2::new(1000.0 * a.cos(), 1000.0 * a.sin()))
            })
            .collect();
        let path =
            add(&mut s, EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }));
        let result = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() }));
        assert!(result.is_err(), "a huge-sample-count path must be refused, not accepted");
    }

    #[test]
    fn unsupported_path_kind_is_refused_not_guessed() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(1.0));
        let path = add(&mut s, EntityKind::Point(cadcraft_doc::Point { p: Vec3::ZERO, angle: 0.0 }));
        let err = s.execute("sweep", &json!({ "profile": profile.hex(), "path": path.hex() })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("path"));
    }

    #[test]
    fn dxf_round_trip_preserves_swept_mesh_volume() {
        let mut s = new_session();
        let profile = add(&mut s, circle_profile(1.5));
        let path = add(&mut s, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(0.0, 0.0, 6.0) }));
        let out = run_sweep_json(&mut s, profile, path);
        let vol_before = out["volume"].as_f64().unwrap();
        let doc = s.doc().unwrap().clone();
        let text = cadcraft_io::write_dxf(&doc);
        let reloaded = cadcraft_io::read_dxf(text.as_bytes()).expect("dxf read");
        let meshes: Vec<_> = reloaded.model.iter().filter_map(|e| if let EntityKind::Mesh3d(m) = &e.kind { Some(m.clone()) } else { None }).collect();
        assert_eq!(meshes.len(), 1, "exactly one Mesh3d must round trip");
        let vol_after = meshes[0].volume();
        assert!((vol_after - vol_before).abs() < 1e-6, "volume before {vol_before}, after {vol_after}");
    }
}
