//! EXTRUDE (`plan/execution-plan.md`'s Phase 3 item 2: "Solid primitives and boolean modelling
//! ..., extrude/revolve/sweep/loft" — this slice is the `extrude` half of that line).
//!
//! Confirmed from Autodesk's own public EXTRUDE command reference (`help.autodesk.com`, EXTRUDE
//! (Command)): real AutoCAD extrudes a selected closed profile along one of three input modes —
//! **Height** (straight along the profile's own plane normal, i.e. +/-Z for a WCS-planar
//! profile), **Direction** (two points give a non-Z sweep direction) or **Path** (swept along an
//! existing curve) — each optionally combined with a **Taper angle** (-90..90 degrees exclusive;
//! positive narrows the solid toward the far end, negative widens it; "a large taper angle or a
//! long extrusion height can cause the object... to taper to a point before reaching the
//! extrusion height").
//!
//! **This slice implements Height mode only, with a basic Taper angle.** Direction and Path mode
//! are explicitly out of scope (disclosed, not guessed at): Direction needs no new geometry
//! beyond what Height already has (it would just replace the Z-only sweep vector with an
//! arbitrary one — a reasonable follow-up), but Path mode needs a true sweep-along-an-arbitrary-
//! 3D-curve kernel (orientation frames, non-planar twist) that is a materially larger piece of
//! work than this slice's own scope.
//!
//! **Accepted profile kinds**: a closed [`cadcraft_doc::Region`] (any number of outer/island
//! loops — real AutoCAD's own REGION/EXTRUDE both support multi-loop regions, "individual loops
//! of a region are always extruded to the same height" per the command reference above), a
//! closed [`cadcraft_doc::LwPolyline`], a full-circle [`cadcraft_doc::Circle`], or a full
//! (360-degree) [`cadcraft_doc::Ellipse`] — matching the closed-curve kinds
//! `cmd::hatch::closed_loop` already treats as a hatch/REGION boundary, since that's the same
//! "what counts as a closed 2D profile" question. Open polylines, non-full ellipses/circles,
//! splines and every other entity kind are refused with a named error, never guessed at.
//!
//! **Output**: a single [`cadcraft_doc::EntityKind::Mesh3d`] — this reuses the existing general-
//! purpose triangle-mesh entity kind the cylinder/box BSP boolean already produces
//! (`cadcraft_doc::Mesh3d`'s own doc comment), not a new entity kind. The cap (top and bottom)
//! is triangulated with [`cadcraft_render::triangulate_evenodd`] (the same even-odd, hole-aware,
//! concave-safe slab triangulator the HATCH fill pipeline already uses — reused here rather than
//! writing a second, naive, convex-only fan triangulator); the side wall is a ruled strip between
//! each loop's own bottom and top vertices, following the usual outward-normal convention every
//! other mesh in this codebase already uses (`cadcraft_geom::tessellate_cylinder`'s own side-wall
//! formula, reused verbatim: for a loop traversed so material sits to its left — real AutoCAD's
//! own "outer loop CCW, island loop CW" region-boundary convention — `(bottom[i], bottom[j],
//! top[j])` + `(bottom[i], top[j], top[i])` for `j = i + 1` faces outward).
//!
//! **Taper** is implemented as a simple per-edge inset: each boundary edge is offset inward (or
//! outward, for a negative angle) by `height.abs() * tan(taper_angle)`, and each new top vertex
//! is the intersection of its two adjacent offset edges — exact for a convex polygon (the
//! rectangle test below checks this against the closed-form frustum volume), a reasonable
//! approximation for a mild concave polygon, but **not** a full straight-skeleton/offset-polygon
//! implementation: a taper steep enough to invert or collapse part of a concave profile's
//! boundary is refused with a named error (disclosed limitation) rather than silently producing
//! a wrong or self-intersecting mesh, unlike real AutoCAD's own point-apex collapse handling.
//!
//! Real AutoCAD erases the source profile by default (`DELOBJ`); this slice matches that default
//! unconditionally (no `DELOBJ`-equivalent setting yet, disclosed) — the source entity is removed
//! once the new `Mesh3d` is built and validated, never before (a failed `extrude` call leaves the
//! original profile untouched).

use cadcraft_doc::{Entity, EntityKind};
use cadcraft_geom::{Line, Polyline, TriMesh, Vec2, Vec3, line_line, line_line_infinite, shoelace};
use cadcraft_render::triangulate_evenodd;
use serde_json::{Value, json};

use super::curves::handle_param;
use super::{CommandSpec, bad};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("extrude", "Extrude", run_extrude).menu(&["Draw", "Modeling", "Extrude"]).params(
        "{profile: handle, height: h, taperAngle?: degrees} — sweeps a closed Region/ \
             LWPOLYLINE/CIRCLE/full-ELLIPSE profile straight along its own plane's normal \
             (+/-Z for a WCS-planar profile, by the sign of `height`) into a Mesh3d solid; \
             the source profile is erased, matching real AutoCAD's own default EXTRUDE \
             behaviour. `taperAngle` (degrees, strictly between -90 and 90) insets every \
             boundary edge by `height.abs() * tan(taperAngle)` (positive narrows, negative \
             widens, AutoCAD's own convention); too steep a taper for the given profile/height \
             is refused rather than guessed at. Direction and Path extrusion modes (AutoCAD's \
             other two EXTRUDE input modes) are out of scope (disclosed)",
    )]
}

/// Most vertices a single profile's tessellated boundary may contribute (summed over every
/// loop) — bounds a hostile closed curve (a huge-vertex-count LWPOLYLINE, or a circle/ellipse
/// whose own size would otherwise drive an enormous tessellation) before any heavier
/// triangulation/mesh-building work runs.
const MAX_PROFILE_LOOP_VERTICES: usize = 20_000;

/// Below this total vertex count, [`self_intersects`]'s O(n^2) scan is cheap enough to run on
/// every loop; past it, a self-intersecting profile is not explicitly refused (still bounded
/// and panic-free via [`triangulate_evenodd`]'s own guarantees, just not specially diagnosed —
/// disclosed, matching this module's own doc comment).
const SELF_INTERSECT_CHECK_LIMIT: usize = 2_000;

/// One profile loop: its tessellated 2D boundary (no duplicated closing point — every helper
/// below relies on the usual "index `n-1` wraps to index `0`" convention) and whether it adds
/// area (`outer`) or removes it (an island/hole), mirroring [`cadcraft_doc::HatchLoop::outer`].
struct ProfileLoop {
    pts: Vec<Vec2>,
    outer: bool,
}

/// A chord tolerance fine enough to tessellate a curved profile boundary without materially
/// changing its area or volume: 1e-4 of the profile's own extent, floored so a tiny profile
/// still gets a strictly positive, usable tolerance.
fn profile_tol(extent: f64) -> f64 {
    (extent.abs() * 1e-4).max(1e-9)
}

/// Drops a tessellated loop's duplicated closing point: both `Polyline::tessellate` (closed) and
/// `Region::tessellate` end a loop back at its own first point, which would otherwise look like a
/// degenerate zero-length final edge to every loop-processing helper here (shoelace,
/// `triangulate_evenodd`, the side-wall builder), all of which assume the usual implicit
/// "last wraps to first" convention instead.
fn drop_closing_duplicate(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    while pts.len() > 1 && pts.first().zip(pts.last()).is_some_and(|(a, b)| a.near(*b, 1e-9)) {
        pts.pop();
    }
    pts
}

/// The profile's own loops plus the flat WCS elevation (Z) it lies at, or `None` when this
/// entity's kind/state can't be extruded in this slice (unsupported kind, an open polyline, a
/// non-full ellipse — see this module's own doc comment for the exact accepted set).
fn profile_of(e: &Entity) -> Option<(Vec<ProfileLoop>, f64)> {
    match &e.kind {
        EntityKind::Region(r) => {
            if r.loops.is_empty() || r.loops.len() > cadcraft_doc::MAX_REGION_LOOPS {
                return None;
            }
            let b = r.bounds();
            let tol = profile_tol(b.width().max(b.height()));
            let loops: Vec<ProfileLoop> =
                r.loops.iter().zip(r.tessellate(tol)).map(|(l, pts)| ProfileLoop { pts: drop_closing_duplicate(pts), outer: l.outer }).collect();
            // `Region` carries no elevation of its own in this codebase (always WCS Z = 0).
            Some((loops, 0.0))
        }
        EntityKind::Circle(c) => {
            let tol = profile_tol(c.radius * 2.0);
            let mut pts = Vec::new();
            cadcraft_geom::Circle { center: c.center.xy(), radius: c.radius }.tessellate(tol, &mut pts);
            Some((vec![ProfileLoop { pts: drop_closing_duplicate(pts), outer: true }], c.center.z))
        }
        EntityKind::Ellipse(el) => {
            let ge = cadcraft_geom::Ellipse { center: el.center.xy(), major: el.major.xy(), ratio: el.ratio, start: el.start, end: el.end };
            if !ge.is_full() {
                return None;
            }
            let tol = profile_tol(el.major.xy().len() * 2.0);
            let mut pts = Vec::new();
            ge.tessellate(tol, &mut pts);
            Some((vec![ProfileLoop { pts: drop_closing_duplicate(pts), outer: true }], el.center.z))
        }
        EntityKind::LwPolyline(p) => {
            let closed = p.closed || p.vertices.first().zip(p.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-9));
            if !closed || p.vertices.len() < 2 {
                return None;
            }
            let pl = Polyline { vertices: p.vertices.clone(), closed: true };
            let b = pl.bounds();
            let tol = profile_tol(b.width().max(b.height()));
            Some((vec![ProfileLoop { pts: drop_closing_duplicate(pl.tessellate(tol)), outer: true }], p.elevation))
        }
        _ => None,
    }
}

/// Whether any two non-adjacent edges of this single closed loop cross — a cheap, deliberately
/// approximate self-intersection check (shared-vertex "touches" between non-consecutive edges
/// are not flagged; see [`SELF_INTERSECT_CHECK_LIMIT`]'s own doc comment for the size bound this
/// is only ever run under).
fn self_intersects(pts: &[Vec2]) -> bool {
    let n = pts.len();
    for i in 0..n {
        let (Some(&a1), Some(&a2)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
        for j in (i + 1)..n {
            if j == i || (j + 1) % n == i || (i + 1) % n == j {
                continue; // adjacent (including the wraparound pair) edges share a vertex.
            }
            let (Some(&b1), Some(&b2)) = (pts.get(j), pts.get((j + 1) % n)) else { continue };
            if line_line(&Line::new(a1, a2), &Line::new(b1, b2)).is_some() {
                return true;
            }
        }
    }
    false
}

/// Insets (or, for a negative `dist`, outsets) every edge of `pts` by `dist` along its own
/// outward normal, then re-derives each vertex as the intersection of its two adjacent offset
/// edges — exact for a convex polygon, see this module's own doc comment for the disclosed
/// limitation on concave ones. `pts` must already be oriented so material sits to its left (the
/// same convention [`build_prism`]'s side walls assume); `None` on any degenerate edge
/// (coincident consecutive vertices) or non-finite/parallel-and-non-intersecting result.
fn offset_loop(pts: &[Vec2], dist: f64) -> Option<Vec<Vec2>> {
    let n = pts.len();
    if n < 3 || !dist.is_finite() {
        return None;
    }
    let mut edge_origin = Vec::with_capacity(n);
    let mut edge_dir = Vec::with_capacity(n);
    for i in 0..n {
        let a = *pts.get(i)?;
        let b = *pts.get((i + 1) % n)?;
        let d = (b - a).normalized();
        if d == Vec2::ZERO {
            return None;
        }
        // Outward = the edge direction rotated -90 degrees (to the right of travel), the same
        // "material to the left" convention `build_prism`'s side walls rely on.
        let outward = Vec2::new(d.y, -d.x);
        edge_origin.push(a - outward * dist);
        edge_dir.push(d);
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = (i + n - 1) % n;
        let (p0, d0) = (edge_origin[prev], edge_dir[prev]);
        let (p1, d1) = (edge_origin[i], edge_dir[i]);
        let (hit, ..) = line_line_infinite(p0, p0 + d0, p1, p1 + d1)?;
        if !hit.is_finite() {
            return None;
        }
        out.push(hit);
    }
    Some(out)
}

/// Appends one new, un-shared triangle `(a, b, c)` to `mesh` — the same "simple, always correct,
/// not maximally compact" convention `cadcraft_geom::mesh::TriMesh`'s own (private)
/// `push_triangles` already uses for every other tessellation in this codebase.
fn push_tri(mesh: &mut TriMesh, a: Vec3, b: Vec3, c: Vec3) {
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend_from_slice(&[a, b, c]);
    mesh.triangles.push([base, base + 1, base + 2]);
}

/// Builds the prism: a bottom cap at `z0` (facing -Z), a top cap at `z1` (facing +Z, following
/// `top_loops`'s own shape — identical to `bottom_loops` for a straight extrude, or the inset/
/// outset taper result otherwise), and a ruled side wall between each loop's corresponding
/// bottom/top vertices. `None` when either cap fails to triangulate at all (an entirely
/// degenerate profile) or a loop's vertex count changed between bottom and top (should not
/// happen for this module's own callers, defensive only).
fn build_prism(bottom_loops: &[ProfileLoop], top_loops: &[Vec<Vec2>], z0: f64, z1: f64) -> Option<TriMesh> {
    let bottom_slices: Vec<Vec<Vec2>> = bottom_loops.iter().map(|l| l.pts.clone()).collect();
    let bottom_cap = triangulate_evenodd(&bottom_slices);
    let top_cap = triangulate_evenodd(top_loops);
    if bottom_cap.is_empty() || top_cap.is_empty() {
        return None;
    }
    let mut mesh = TriMesh::new();
    for tri in bottom_cap.chunks(3) {
        let [a, b, c] = tri else { continue };
        // `triangulate_evenodd` returns CCW (+Z-facing) triangles; the bottom cap faces -Z, so
        // the last two vertices are swapped to reverse the winding.
        push_tri(&mut mesh, Vec3::new(a.x, a.y, z0), Vec3::new(c.x, c.y, z0), Vec3::new(b.x, b.y, z0));
    }
    for tri in top_cap.chunks(3) {
        let [a, b, c] = tri else { continue };
        push_tri(&mut mesh, Vec3::new(a.x, a.y, z1), Vec3::new(b.x, b.y, z1), Vec3::new(c.x, c.y, z1));
    }
    for (bl, tl) in bottom_loops.iter().zip(top_loops) {
        let n = bl.pts.len();
        if n != tl.len() {
            return None;
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let (b_i, b_j) = (bl.pts[i], bl.pts[j]);
            let (t_i, t_j) = (tl[i], tl[j]);
            let (bi3, bj3) = (Vec3::new(b_i.x, b_i.y, z0), Vec3::new(b_j.x, b_j.y, z0));
            let (ti3, tj3) = (Vec3::new(t_i.x, t_i.y, z1), Vec3::new(t_j.x, t_j.y, z1));
            // Outward side-wall formula for a loop traversed with material to its left —
            // identical to `cadcraft_geom::tessellate_cylinder`'s own CCW-ring side wall.
            push_tri(&mut mesh, bi3, bj3, tj3);
            push_tri(&mut mesh, bi3, tj3, ti3);
        }
    }
    Some(mesh)
}

fn run_extrude(s: &mut Session, p: &Value) -> Result<Value> {
    let handle = handle_param(p, "profile").ok_or_else(|| bad("extrude", "`profile` (handle) is required"))?;
    let height = p.get("height").and_then(Value::as_f64).ok_or_else(|| bad("extrude", "`height` (number) is required"))?;
    if !height.is_finite() || height == 0.0 {
        return Err(bad("extrude", "`height` must be finite and non-zero"));
    }
    let taper_deg = p.get("taperAngle").and_then(Value::as_f64).unwrap_or(0.0);
    if !taper_deg.is_finite() || !(-90.0..90.0).contains(&taper_deg) {
        return Err(bad("extrude", "`taperAngle` (if given) must be finite and strictly between -90 and 90 degrees"));
    }

    let d = s.doc()?;
    let entity = d.entity(handle).ok_or_else(|| bad("extrude", format!("no such object `{}`", handle.hex())))?;
    let (mut loops, elevation) = profile_of(entity).ok_or_else(|| {
        bad(
            "extrude",
            "`profile` must be a closed Region, closed LWPOLYLINE, full CIRCLE or full (360-degree) \
             ELLIPSE (open curves, splines and every other kind are out of scope this slice)",
        )
    })?;

    let total_pts: usize = loops.iter().map(|l| l.pts.len()).sum();
    if total_pts == 0 || loops.iter().any(|l| l.pts.len() < 3) {
        return Err(bad("extrude", "the profile has no usable closed boundary (a loop has fewer than 3 vertices)"));
    }
    if total_pts > MAX_PROFILE_LOOP_VERTICES {
        return Err(bad(
            "extrude",
            format!("the profile has too many boundary vertices after tessellation ({total_pts} > {MAX_PROFILE_LOOP_VERTICES})"),
        ));
    }

    // Normalize every loop's winding so material always sits to its left: outer loops CCW
    // (positive shoelace area), island/hole loops CW (negative area) — real AutoCAD's own
    // region-boundary convention, and the orientation every side-wall/cap triangle below assumes.
    //
    // Self-intersection is checked *before* this normalization (and before the zero-area check
    // below): a self-intersecting loop's even-odd "lobes" wind oppositely, so its shoelace sum
    // can cancel to near zero even though it is not a degenerate, legitimately-empty profile —
    // checking self-intersection first gives that case its own clear, named error instead of a
    // misleading "zero-area loop" one.
    if total_pts <= SELF_INTERSECT_CHECK_LIMIT {
        for l in &loops {
            if self_intersects(&l.pts) {
                return Err(bad("extrude", "the profile's boundary self-intersects; EXTRUDE needs a simple (non-self-intersecting) closed profile"));
            }
        }
    }

    for l in &mut loops {
        let area = shoelace(&l.pts);
        if area.abs() < 1e-12 {
            return Err(bad("extrude", "the profile has a degenerate, zero-area loop"));
        }
        if (l.outer && area < 0.0) || (!l.outer && area > 0.0) {
            l.pts.reverse();
        }
    }

    let z0 = elevation;
    let z1 = elevation + height;

    let top_loops: Vec<Vec<Vec2>> = if taper_deg == 0.0 {
        loops.iter().map(|l| l.pts.clone()).collect()
    } else {
        let dist = height.abs() * taper_deg.to_radians().tan();
        let mut out = Vec::with_capacity(loops.len());
        for l in &loops {
            let offset = offset_loop(&l.pts, dist).ok_or_else(|| {
                bad(
                    "extrude",
                    "the taper angle is too steep for this profile and height (an edge or vertex would \
                     collapse/invert); try a smaller taper angle or height",
                )
            })?;
            let (orig_area, new_area) = (shoelace(&l.pts), shoelace(&offset));
            let (oa, na) = (orig_area.abs(), new_area.abs());
            // A positive taper must narrow (never grow) the loop; a negative taper must widen
            // (never shrink) it. Checking magnitude, not just sign, catches the case a sign-only
            // check misses: an edge-offset-and-intersect inset steep enough to overshoot the
            // polygon's centre on every axis flips each vertex *twice* (once per axis), which
            // cancels back to the original sign while the resulting area balloons far past the
            // original — a real, silently-wrong mesh a sign check alone would wave through.
            let narrowed = na <= oa + 1e-9;
            let widened = na >= oa - 1e-9;
            let direction_ok = if dist >= 0.0 { narrowed } else { widened };
            if na < 1e-9 || (orig_area > 0.0) != (new_area > 0.0) || !direction_ok {
                return Err(bad(
                    "extrude",
                    "the taper angle is too steep for this profile and height (the top face would collapse \
                     to a point or invert); try a smaller taper angle or height",
                ));
            }
            out.push(offset);
        }
        out
    };

    let mesh = build_prism(&loops, &top_loops, z0, z1)
        .ok_or_else(|| bad("extrude", "could not triangulate the profile into a solid (degenerate boundary)"))?;
    if !mesh.is_valid() {
        return Err(bad("extrude", "the resulting mesh is too large (exceeds the maximum vertex/triangle count)"));
    }
    let bounds = mesh.bounds();
    let volume = mesh.volume();
    let dm = s.doc_mut()?;
    dm.remove_entity(handle);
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
    use cadcraft_doc::{Circle, Ellipse, EntityKind, HatchLoop, LwPolyline, Region};
    use cadcraft_geom::PolyVertex;
    use std::f64::consts::PI;

    fn new_session() -> Session {
        Session::new()
    }

    fn add(s: &mut Session, kind: EntityKind) -> cadcraft_doc::Handle {
        s.add_entity(kind).expect("add entity")
    }

    fn rect_polyline(w: f64, h: f64) -> EntityKind {
        EntityKind::LwPolyline(LwPolyline {
            vertices: vec![
                PolyVertex::new(Vec2::new(0.0, 0.0)),
                PolyVertex::new(Vec2::new(w, 0.0)),
                PolyVertex::new(Vec2::new(w, h)),
                PolyVertex::new(Vec2::new(0.0, h)),
            ],
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        })
    }

    fn run_extrude_json(s: &mut Session, profile: cadcraft_doc::Handle, height: f64, taper: Option<f64>) -> Value {
        let mut params = json!({ "profile": profile.hex(), "height": height });
        if let Some(t) = taper {
            params["taperAngle"] = json!(t);
        }
        s.execute("extrude", &params).unwrap_or_else(|e| panic!("extrude failed: {e}"))
    }

    #[test]
    fn rectangle_extrude_matches_exact_box_volume() {
        let mut s = new_session();
        let h = add(&mut s, rect_polyline(3.0, 4.0));
        let out = run_extrude_json(&mut s, h, 5.0, None);
        let vol = out["volume"].as_f64().unwrap();
        assert!((vol - 3.0 * 4.0 * 5.0).abs() < 1e-9, "got {vol}");
        // the source profile is erased (real AutoCAD's own default EXTRUDE behaviour)
        assert!(s.doc().unwrap().entity(h).is_none());
        let result_handle = cadcraft_doc::Handle::parse_hex(out["handle"].as_str().unwrap()).unwrap();
        let EntityKind::Mesh3d(mesh) = &s.doc().unwrap().entity(result_handle).unwrap().kind else { panic!("expected Mesh3d") };
        assert!(mesh.is_valid());
    }

    #[test]
    fn circle_extrude_volume_close_to_analytic_within_tessellation_tolerance() {
        let mut s = new_session();
        let h = add(&mut s, EntityKind::Circle(Circle { center: Vec3::new(0.0, 0.0, 0.0), radius: 2.0 }));
        let out = run_extrude_json(&mut s, h, 5.0, None);
        let vol = out["volume"].as_f64().unwrap();
        let analytic = PI * 2.0 * 2.0 * 5.0;
        let err = (vol - analytic).abs() / analytic;
        assert!(err < 0.01, "circle extrude volume error {err} too large (got {vol}, want {analytic})");
    }

    #[test]
    fn concave_polygon_extrude_has_correct_volume_not_a_convex_fan() {
        // An "L" shape: a 4x4 square with its top-right 2x2 quadrant removed, area = 12.
        let mut s = new_session();
        let verts = [(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (2.0, 2.0), (2.0, 4.0), (0.0, 4.0)];
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: verts.iter().map(|&(x, y)| PolyVertex::new(Vec2::new(x, y))).collect(),
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let h = add(&mut s, kind);
        let out = run_extrude_json(&mut s, h, 3.0, None);
        let vol = out["volume"].as_f64().unwrap();
        // A naive convex fan from the first vertex would NOT give the correct area/volume for
        // this concave shape (it would include area outside the true L).
        assert!((vol - 12.0 * 3.0).abs() < 1e-9, "got {vol}, want {}", 12.0 * 3.0);
    }

    #[test]
    fn region_with_hole_extrudes_to_an_annulus_volume() {
        let mut s = new_session();
        let outer = HatchLoop { vertices: square_verts(0.0, 0.0, 10.0), outer: true, sources: Vec::new() };
        let hole = HatchLoop { vertices: square_verts(3.0, 3.0, 4.0), outer: false, sources: Vec::new() };
        let region = EntityKind::Region(Region { loops: vec![outer, hole] });
        let h = add(&mut s, region);
        let out = run_extrude_json(&mut s, h, 2.0, None);
        let vol = out["volume"].as_f64().unwrap();
        assert!((vol - (100.0 - 16.0) * 2.0).abs() < 1e-6, "got {vol}");
    }

    fn square_verts(x: f64, y: f64, size: f64) -> Vec<PolyVertex> {
        vec![
            PolyVertex::new(Vec2::new(x, y)),
            PolyVertex::new(Vec2::new(x + size, y)),
            PolyVertex::new(Vec2::new(x + size, y + size)),
            PolyVertex::new(Vec2::new(x, y + size)),
        ]
    }

    #[test]
    fn taper_rectangle_matches_closed_form_frustum_volume() {
        let mut s = new_session();
        let (w0, h0, height, angle_deg) = (2000.0, 1000.0, 500.0, 5.0_f64);
        let hdl = add(&mut s, rect_polyline(w0, h0));
        let out = run_extrude_json(&mut s, hdl, height, Some(angle_deg));
        let vol = out["volume"].as_f64().unwrap();
        let d = height * angle_deg.to_radians().tan();
        let (w1, h1) = (w0 - 2.0 * d, h0 - 2.0 * d);
        let (wm, hm) = ((w0 + w1) / 2.0, (h0 + h1) / 2.0);
        // Frustum (prismatoid) formula: V = height/6 * (A0 + 4*Am + A1).
        let expected = height / 6.0 * (w0 * h0 + 4.0 * wm * hm + w1 * h1);
        let err = (vol - expected).abs() / expected;
        assert!(err < 1e-6, "got {vol}, want {expected} (err {err})");
    }

    #[test]
    fn negative_taper_widens_the_top() {
        let mut s = new_session();
        let hdl = add(&mut s, rect_polyline(10.0, 10.0));
        let out = run_extrude_json(&mut s, hdl, 5.0, Some(-10.0));
        let vol = out["volume"].as_f64().unwrap();
        assert!(vol > 10.0 * 10.0 * 5.0, "a negative taper must widen (and so grow volume), got {vol}");
    }

    #[test]
    fn full_ellipse_extrudes_close_to_analytic_volume() {
        let mut s = new_session();
        let h = add(
            &mut s,
            EntityKind::Ellipse(Ellipse { center: Vec3::ZERO, major: Vec3::new(3.0, 0.0, 0.0), ratio: 0.5, start: 0.0, end: std::f64::consts::TAU }),
        );
        let out = run_extrude_json(&mut s, h, 4.0, None);
        let vol = out["volume"].as_f64().unwrap();
        let analytic = PI * 3.0 * 1.5 * 4.0;
        assert!((vol - analytic).abs() / analytic < 0.01, "got {vol}, want ~{analytic}");
    }

    #[test]
    fn open_polyline_is_refused_not_extruded() {
        let mut s = new_session();
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: vec![PolyVertex::new(Vec2::new(0.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 1.0))],
            closed: false,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let h = add(&mut s, kind);
        let err = s.execute("extrude", &json!({ "profile": h.hex(), "height": 5.0 })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("closed") || err.to_string().to_lowercase().contains("open"));
        // refused cleanly: the source entity is untouched.
        assert!(s.doc().unwrap().entity(h).is_some());
    }

    #[test]
    fn self_intersecting_profile_is_refused_never_panics() {
        let mut s = new_session();
        // A bowtie: edges (0,0)-(2,2) and (2,0)-(0,2) cross in the middle.
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: vec![
                PolyVertex::new(Vec2::new(0.0, 0.0)),
                PolyVertex::new(Vec2::new(2.0, 2.0)),
                PolyVertex::new(Vec2::new(2.0, 0.0)),
                PolyVertex::new(Vec2::new(0.0, 2.0)),
            ],
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let h = add(&mut s, kind);
        let err = s.execute("extrude", &json!({ "profile": h.hex(), "height": 3.0 })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("intersect"));
    }

    #[test]
    fn zero_area_profile_is_refused_never_panics() {
        let mut s = new_session();
        // All three points collinear: zero area.
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: vec![PolyVertex::new(Vec2::new(0.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 0.0)), PolyVertex::new(Vec2::new(2.0, 0.0))],
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let h = add(&mut s, kind);
        let result = s.execute("extrude", &json!({ "profile": h.hex(), "height": 3.0 }));
        assert!(result.is_err());
    }

    #[test]
    fn huge_vertex_count_is_refused_never_panics() {
        let mut s = new_session();
        let n = 100_000usize;
        let verts: Vec<PolyVertex> = (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                PolyVertex::new(Vec2::new(a.cos(), a.sin()))
            })
            .collect();
        let kind = EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false });
        let h = add(&mut s, kind);
        let result = s.execute("extrude", &json!({ "profile": h.hex(), "height": 3.0 }));
        assert!(result.is_err(), "a huge-vertex-count profile must be refused, not accepted");
    }

    #[test]
    fn hostile_params_never_panic() {
        let mut s = new_session();
        let h = add(&mut s, rect_polyline(1.0, 1.0));
        for bad_height in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0] {
            let _ = s.execute("extrude", &json!({ "profile": h.hex(), "height": bad_height }));
        }
        for bad_taper in [f64::NAN, f64::INFINITY, 90.0, -90.0, 89.999999] {
            let _ = s.execute("extrude", &json!({ "profile": h.hex(), "height": 5.0, "taperAngle": bad_taper }));
        }
        let _ = s.execute("extrude", &json!({ "profile": "ffffffff", "height": 5.0 }));
        let _ = s.execute("extrude", &json!({ "height": 5.0 }));
        let _ = s.execute("extrude", &json!({ "profile": h.hex() }));
    }

    #[test]
    fn extreme_taper_on_a_small_profile_is_refused_not_a_wrong_mesh() {
        let mut s = new_session();
        let h = add(&mut s, rect_polyline(1.0, 1.0));
        // height*tan(89.9deg) is enormous relative to a 1x1 square: must collapse/invert.
        let result = s.execute("extrude", &json!({ "profile": h.hex(), "height": 100.0, "taperAngle": 89.9 }));
        assert!(result.is_err());
    }

    #[test]
    fn dxf_round_trip_preserves_extruded_mesh_volume() {
        let mut s = new_session();
        let h = add(&mut s, rect_polyline(3.0, 4.0));
        let out = run_extrude_json(&mut s, h, 5.0, None);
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
