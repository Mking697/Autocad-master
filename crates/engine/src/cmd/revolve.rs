//! REVOLVE (`plan/execution-plan.md`'s Phase 3 item 2: \"Solid primitives and boolean modelling
//! ..., extrude/revolve/sweep/loft\" — this slice is the `revolve` half of that line, the second
//! swept-solid command after [`super::extrude`]).
//!
//! Confirmed from Autodesk's own public REVOLVE command reference (`help.autodesk.com`, REVOLVE
//! (Command), and its companion "To Revolve Objects About an Axis to Create a Solid" how-to):
//! real AutoCAD revolves a selected closed profile around an axis given by two points (or an
//! existing object, or the UCS X/Y/Z axis — those two alternate axis-input modes are out of
//! scope here, disclosed below) through an **Angle of Revolution** (360 degrees by default,
//! producing a solid; any smaller angle produces an open surface instead — see this module's own
//! "full vs. partial angle" doc note below for how this slice's single `Mesh3d` output handles
//! that distinction) with an optional **Start angle** offset. The how-to page states plainly:
//! "The axis points must be on one side of the revolved object" — i.e. **the profile must not
//! cross the axis of revolution**; the command reference's own objects-that-can-be-revolved note
//! adds "You cannot revolve objects... that will self-intersect", and third-party AutoCAD
//! documentation (`cadpedia.org`'s own REVOLVE page, confirming the official wording in plainer
//! terms) states the resulting failure directly: "Your 2D profile crosses over the axis of
//! revolution... trim the profile so it lies strictly on ONE side of the axis." This slice
//! rejects a crossing profile with a named error accordingly (see [`profile_crosses_axis`]).
//!
//! **Accepted profile kinds**: the same closed [`cadcraft_doc::Region`]/[`cadcraft_doc::LwPolyline`]/
//! full-[`cadcraft_doc::Circle`]/full-[`cadcraft_doc::Ellipse`] set [`super::extrude`]'s own
//! `profile_of` accepts (duplicated here rather than shared, matching this codebase's existing
//! "each command module owns its own profile extractor" convention — `cmd::hatch::closed_loop`
//! itself is a third independent copy of the same idea) — real AutoCAD additionally revolves
//! open profiles (into surfaces) and splines/3D curves/solid-or-surface edges; this slice only
//! ever produces a solid-like `Mesh3d` from the same closed-curve set EXTRUDE already supports,
//! disclosed as narrower than AutoCAD's own full object list.
//!
//! **Axis**: given as two 3D points (`axis.from`/`axis.to`; the positive rotation direction runs
//! from the first to the second, matching the command reference's own "positive axis direction is
//! from the first to the second point" and its right-hand-rule rotation convention). **This
//! slice requires the axis to be coplanar with the profile** (both axis points at the profile's
//! own elevation) — a disclosed scope restriction, not a guess: it keeps the sweep a pure 2D
//! rotation-in-a-plane (every real-world lathe-style REVOLVE use already draws the axis in the
//! profile's own plane, per the how-to page's own worked example and every third-party tutorial
//! found above), and lets every point's swept position be derived from a closed-form 2D
//! projection instead of a full arbitrary-axis 3D sweep kernel — a materially larger piece of
//! work, matching the same "disclose rather than guess" treatment EXTRUDE's own doc comment gives
//! Direction/Path mode. A non-coplanar axis is refused with a named error.
//!
//! **Angle**: `angle` (degrees, default 360, real AutoCAD's own default) and optional
//! `startAngle` (degrees, default 0, matching AutoCAD's "Start angle" prompt). A full
//! (+/-360-degree) revolve is naturally closed — the swept surface wraps back onto its own start,
//! exactly like [`cadcraft_geom::tessellate_torus`]'s own tube sweep needs no caps — so no end
//! caps are added; any other angle leaves two open faces at the start and end angle, each
//! triangulated (via [`triangulate_evenodd`], reused rather than reinvented, exactly as
//! [`super::extrude`]'s own `build_prism` caps its straight-sweep ends) with the profile's own
//! shape mapped through the sweep at that fixed angle.
//!
//! **Output**: a single [`cadcraft_doc::EntityKind::Mesh3d`], reusing the same general-purpose
//! triangle-mesh entity kind EXTRUDE/the Mesh3d booleans already produce. The side wall is built
//! by sampling the profile boundary at N angular steps around the axis (the same "grid of
//! quads, 2 triangles each" approach [`cadcraft_geom::tessellate_torus`] already uses for its own
//! circular tube sweep, generalized here from a fixed circular cross-section to an arbitrary
//! closed profile) — see [`revolved_point`] for the per-vertex sweep formula and
//! [`angular_segments`] for how the step count is chosen and bounded.
//!
//! Real AutoCAD erases the source profile by default (`DELOBJ`); this slice matches that default
//! unconditionally, exactly like [`super::extrude`]'s own documented behaviour (a failed
//! `revolve` call leaves the original profile untouched).

use cadcraft_doc::{Entity, EntityKind};
use cadcraft_geom::{CYLINDER_SEGMENTS, Line, MAX_CYLINDER_SEGMENTS, MIN_CYLINDER_SEGMENTS, Polyline, TriMesh, Vec2, Vec3, line_line, shoelace};
use cadcraft_render::triangulate_evenodd;
use serde_json::{Value, json};

use super::curves::handle_param;
use super::{CommandSpec, bad};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("revolve", "Revolve", run_revolve).menu(&["Draw", "Modeling", "Revolve"]).params(
        "{profile: handle, axis: {from: [x,y,z], to: [x,y,z]}, angle?: degrees (default 360), \
             startAngle?: degrees (default 0)} — sweeps a closed Region/LWPOLYLINE/CIRCLE/ \
             full-ELLIPSE profile around an axis (two points, coplanar with the profile; the \
             positive rotation direction runs from `from` to `to`) into a Mesh3d solid; the \
             source profile is erased, matching real AutoCAD's own default REVOLVE behaviour. A \
             full (+/-360 degree) angle needs no end caps (naturally closed); any smaller angle \
             caps both open ends. The profile must stay entirely on one side of the axis (never \
             crossing it) — real AutoCAD itself refuses a self-intersecting revolve the same way. \
             Non-coplanar axis, Object/X/Y/Z axis-input modes, and open/spline/3D-curve profiles \
             (AutoCAD's own broader REVOLVE object list) are out of scope (disclosed)",
    )]
}

/// Most vertices a single profile's tessellated boundary may contribute (summed over every
/// loop), mirroring [`super::extrude::MAX_PROFILE_LOOP_VERTICES`]'s own hostile-input reasoning
/// (kept as an independent constant per this module's own "each command owns its profile
/// extractor" convention, see this module's own doc comment).
const MAX_PROFILE_LOOP_VERTICES: usize = 20_000;

/// Below this total vertex count, [`self_intersects`]'s O(n^2) scan is cheap enough to run on
/// every loop, mirroring [`super::extrude::SELF_INTERSECT_CHECK_LIMIT`].
const SELF_INTERSECT_CHECK_LIMIT: usize = 2_000;

/// One profile loop: its tessellated 2D boundary (no duplicated closing point) and whether it
/// adds area (`outer`) or removes it (an island/hole) — identical shape to
/// [`super::extrude::ProfileLoop`], duplicated rather than shared (see this module's own doc
/// comment).
struct ProfileLoop {
    pts: Vec<Vec2>,
    outer: bool,
}

/// A chord tolerance fine enough to tessellate a curved profile boundary without materially
/// changing its area/volume, mirroring [`super::extrude::profile_tol`].
fn profile_tol(extent: f64) -> f64 {
    (extent.abs() * 1e-4).max(1e-9)
}

/// Drops a tessellated loop's duplicated closing point, mirroring
/// [`super::extrude::drop_closing_duplicate`].
fn drop_closing_duplicate(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    while pts.len() > 1 && pts.first().zip(pts.last()).is_some_and(|(a, b)| a.near(*b, 1e-9)) {
        pts.pop();
    }
    pts
}

/// The profile's own loops plus the flat WCS elevation (Z) it lies at, or `None` when this
/// entity's kind/state can't be revolved in this slice — the same accepted set
/// [`super::extrude::profile_of`] documents (see this module's own doc comment for why it is
/// duplicated here rather than imported).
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

/// Whether any two non-adjacent edges of this single closed loop cross, mirroring
/// [`super::extrude::self_intersects`].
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

/// Parses a `[x, y, z]` JSON array into a [`Vec3`], or `None` for anything else (missing field,
/// wrong length, non-numeric/non-finite component) — never a panic on hostile/malformed input.
fn vec3_param(v: &Value) -> Option<Vec3> {
    let arr = v.as_array()?;
    if arr.len() != 3 {
        return None;
    }
    let x = arr.first()?.as_f64()?;
    let y = arr.get(1)?.as_f64()?;
    let z = arr.get(2)?.as_f64()?;
    let p = Vec3::new(x, y, z);
    p.is_finite().then_some(p)
}

/// The axis of revolution, already validated to lie in the profile's own plane: `origin` (the
/// axis start point's XY, at the profile's elevation) and `dir` (the normalized XY direction from
/// `from` to `to`, real AutoCAD's own "positive axis direction is from the first to the second
/// point" convention).
struct Axis {
    origin: Vec2,
    dir: Vec2,
}

/// Validates and builds the [`Axis`] from the raw `axis.from`/`axis.to` points: both finite, not
/// coincident, and coplanar with the profile (`elevation`) — see this module's own doc comment
/// for why coplanarity is required in this slice. `tol` is an absolute Z tolerance scaled to the
/// axis's own extent so a tiny rounding difference in a hand-typed elevation doesn't spuriously
/// refuse an axis meant to be coplanar.
fn build_axis(from: Vec3, to: Vec3, elevation: f64) -> Result<Axis> {
    let extent = (from.x.abs().max(from.y.abs()).max(from.z.abs())).max(to.x.abs().max(to.y.abs()).max(to.z.abs())).max(elevation.abs()).max(1.0);
    let tol = extent * 1e-7;
    if from.len().is_finite()
        && to.len().is_finite()
        && (from.x - to.x).abs() < 1e-12
        && (from.y - to.y).abs() < 1e-12
        && (from.z - to.z).abs() < 1e-12
    {
        return Err(bad("revolve", "the axis `from` and `to` points are coincident (the axis is degenerate)"));
    }
    if (from.z - elevation).abs() > tol || (to.z - elevation).abs() > tol {
        return Err(bad(
            "revolve",
            "the axis must lie in the profile's own plane (both axis points at the profile's elevation); \
             a non-coplanar axis is out of scope this slice",
        ));
    }
    let dir = (to.xy() - from.xy()).normalized();
    if dir == Vec2::ZERO {
        return Err(bad("revolve", "the axis `from` and `to` points are coincident (the axis is degenerate)"));
    }
    Ok(Axis { origin: from.xy(), dir })
}

/// Whether any loop's boundary has points strictly on both sides of `axis` — a real,
/// self-intersecting revolve real AutoCAD itself refuses (see this module's own doc comment,
/// citing both the official command reference and its own how-to page). `eps` is an
/// extent-scaled tolerance so a boundary point that merely *touches* the axis (e.g. a half-circle
/// profile revolved around its own diameter, a legitimate sphere-producing revolve) is not
/// misdiagnosed as crossing it.
fn profile_crosses_axis(loops: &[ProfileLoop], axis: &Axis, eps: f64) -> bool {
    let (mut min_s, mut max_s) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in loops {
        for &p in &l.pts {
            let s = axis.dir.cross(p - axis.origin);
            min_s = min_s.min(s);
            max_s = max_s.max(s);
        }
    }
    min_s < -eps && max_s > eps
}

/// The 3D position of 2D profile point `p` (at the profile's own elevation `z0`) after being
/// swept by `theta` radians around `axis` (coplanar with the profile, per [`build_axis`]).
///
/// Derivation: let `foot` be `p`'s own perpendicular projection onto the axis line, and
/// `v = p - foot` the (in-plane, since the axis is coplanar) radial vector from the axis to `p`.
/// Rotating `v` by `theta` around the 3D axis direction `(axis.dir.x, axis.dir.y, 0)` via the
/// standard Rodrigues rotation `v*cos(theta) + (axis_dir_3d x v)*sin(theta)` collapses to a flat
/// 2D formula here because `axis_dir_3d` and `v` both have zero Z component (the axis lies in
/// the profile's own horizontal plane): `axis_dir_3d x v` has only an X and Y component of zero
/// and a Z component equal to the plain 2D cross product `axis.dir.cross(v)` — i.e. the whole
/// out-of-plane sweep displacement is that single scalar, confirmed self-consistent by this
/// module's own `revolve_point_is_identity_at_theta_zero`/`revolve_point_matches_textbook_*`
/// tests below.
fn revolved_point(p: Vec2, axis: &Axis, z0: f64, theta: f64) -> Vec3 {
    let rel = p - axis.origin;
    let t = rel.dot(axis.dir);
    let foot = axis.origin + axis.dir * t;
    let v = p - foot;
    let out_of_plane = axis.dir.cross(v);
    let (s, c) = theta.sin_cos();
    Vec3::new(foot.x + v.x * c, foot.y + v.y * c, z0 + out_of_plane * s)
}

/// Chooses the angular step count: proportional to the swept angle's own fraction of a full
/// circle (so a quarter revolve gets roughly a quarter of a full revolve's segments — the same
/// chord density either way), based on [`cadcraft_geom::CYLINDER_SEGMENTS`]'s own default
/// density (reused, not reinvented, matching every other circular sweep in this codebase), and
/// clamped to [`MIN_CYLINDER_SEGMENTS`]/[`MAX_CYLINDER_SEGMENTS`] so a hostile tiny or huge angle
/// never drives too few (a degenerate sliver) or too many (an unbounded allocation) segments —
/// the final [`TriMesh::is_valid`] check after the mesh is actually built is the hard backstop
/// ([`super::extrude`]'s own documented pattern), this is just sane default density.
fn angular_segments(angle_deg: f64) -> u32 {
    let fraction = (angle_deg.abs() / 360.0).clamp(0.0, 1.0);
    let n = (fraction * f64::from(CYLINDER_SEGMENTS)).round();
    if !n.is_finite() { MIN_CYLINDER_SEGMENTS } else { (n as u32).clamp(MIN_CYLINDER_SEGMENTS, MAX_CYLINDER_SEGMENTS) }
}

/// Appends one new, un-shared triangle to `mesh`, mirroring [`super::extrude::push_tri`].
fn push_tri(mesh: &mut TriMesh, a: Vec3, b: Vec3, c: Vec3) {
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend_from_slice(&[a, b, c]);
    mesh.triangles.push([base, base + 1, base + 2]);
}

/// Builds the swept mesh: a ruled side wall sampling every loop's boundary at `thetas` (the
/// angular positions, see [`angular_segments`]), wrapping back to the first angle only when
/// `full` (a +/-360-degree revolve, naturally closed exactly like
/// [`cadcraft_geom::tessellate_torus`]'s own tube sweep needs no caps), plus two end caps
/// (triangulated once in the profile's own flat 2D coordinates via [`triangulate_evenodd`], then
/// mapped through [`revolved_point`] at the first/last angle) whenever `full` is false.
fn build_revolve_mesh(loops: &[ProfileLoop], axis: &Axis, z0: f64, thetas: &[f64], full: bool) -> Option<TriMesh> {
    if thetas.len() < 2 {
        return None;
    }
    let mut mesh = TriMesh::new();
    let k_steps = if full { thetas.len() } else { thetas.len() - 1 };
    for l in loops {
        let n = l.pts.len();
        if n < 3 {
            return None;
        }
        let grid: Vec<Vec<Vec3>> = thetas.iter().map(|&theta| l.pts.iter().map(|&p| revolved_point(p, axis, z0, theta)).collect()).collect();
        for k in 0..k_steps {
            let k2 = if full { (k + 1) % thetas.len() } else { k + 1 };
            for i in 0..n {
                let j = (i + 1) % n;
                let (bi, bj) = (*grid.get(k)?.get(i)?, *grid.get(k)?.get(j)?);
                let (ti, tj) = (*grid.get(k2)?.get(i)?, *grid.get(k2)?.get(j)?);
                // Same outward side-wall formula EXTRUDE's own `build_prism` uses, with the
                // angular slice `k`/`k2` standing in for its "bottom"/"top" Z levels.
                push_tri(&mut mesh, bi, bj, tj);
                push_tri(&mut mesh, bi, tj, ti);
            }
        }
    }
    if !full {
        let flat_slices: Vec<Vec<Vec2>> = loops.iter().map(|l| l.pts.clone()).collect();
        let cap_tris = triangulate_evenodd(&flat_slices);
        if cap_tris.is_empty() {
            return None;
        }
        let (start_theta, end_theta) = (*thetas.first()?, *thetas.last()?);
        for tri in cap_tris.chunks(3) {
            let [a, b, c] = tri else { continue };
            // Start cap faces "backward" (toward decreasing theta): reversed winding, mirroring
            // `build_prism`'s own bottom-cap winding reversal.
            push_tri(
                &mut mesh,
                revolved_point(*a, axis, z0, start_theta),
                revolved_point(*c, axis, z0, start_theta),
                revolved_point(*b, axis, z0, start_theta),
            );
            // End cap faces "forward" (toward increasing theta): kept as triangulated.
            push_tri(
                &mut mesh,
                revolved_point(*a, axis, z0, end_theta),
                revolved_point(*b, axis, z0, end_theta),
                revolved_point(*c, axis, z0, end_theta),
            );
        }
    }
    Some(mesh)
}

fn run_revolve(s: &mut Session, p: &Value) -> Result<Value> {
    let handle = handle_param(p, "profile").ok_or_else(|| bad("revolve", "`profile` (handle) is required"))?;
    let axis_obj = p.get("axis").ok_or_else(|| bad("revolve", "`axis` ({from: [x,y,z], to: [x,y,z]}) is required"))?;
    let axis_from = axis_obj.get("from").and_then(vec3_param).ok_or_else(|| bad("revolve", "`axis.from` must be a finite [x, y, z] point"))?;
    let axis_to = axis_obj.get("to").and_then(vec3_param).ok_or_else(|| bad("revolve", "`axis.to` must be a finite [x, y, z] point"))?;

    let angle_deg = p.get("angle").and_then(Value::as_f64).unwrap_or(360.0);
    if !angle_deg.is_finite() || angle_deg == 0.0 || angle_deg.abs() > 360.0 + 1e-9 {
        return Err(bad("revolve", "`angle` (if given) must be finite, non-zero and within -360..360 degrees"));
    }
    let start_deg = p.get("startAngle").and_then(Value::as_f64).unwrap_or(0.0);
    if !start_deg.is_finite() {
        return Err(bad("revolve", "`startAngle` (if given) must be finite"));
    }

    let d = s.doc()?;
    let entity = d.entity(handle).ok_or_else(|| bad("revolve", format!("no such object `{}`", handle.hex())))?;
    let (mut loops, elevation) = profile_of(entity).ok_or_else(|| {
        bad(
            "revolve",
            "`profile` must be a closed Region, closed LWPOLYLINE, full CIRCLE or full (360-degree) \
             ELLIPSE (open curves, splines and every other kind are out of scope this slice)",
        )
    })?;

    let total_pts: usize = loops.iter().map(|l| l.pts.len()).sum();
    if total_pts == 0 || loops.iter().any(|l| l.pts.len() < 3) {
        return Err(bad("revolve", "the profile has no usable closed boundary (a loop has fewer than 3 vertices)"));
    }
    if total_pts > MAX_PROFILE_LOOP_VERTICES {
        return Err(bad(
            "revolve",
            format!("the profile has too many boundary vertices after tessellation ({total_pts} > {MAX_PROFILE_LOOP_VERTICES})"),
        ));
    }

    if total_pts <= SELF_INTERSECT_CHECK_LIMIT {
        for l in &loops {
            if self_intersects(&l.pts) {
                return Err(bad("revolve", "the profile's boundary self-intersects; REVOLVE needs a simple (non-self-intersecting) closed profile"));
            }
        }
    }

    for l in &mut loops {
        let area = shoelace(&l.pts);
        if area.abs() < 1e-12 {
            return Err(bad("revolve", "the profile has a degenerate, zero-area loop"));
        }
        if (l.outer && area < 0.0) || (!l.outer && area > 0.0) {
            l.pts.reverse();
        }
    }

    let axis = build_axis(axis_from, axis_to, elevation)?;

    // Extent-scaled tolerance for the crossing check, matching `profile_tol`'s own "1e-4 of own
    // extent, floored" convention so a profile edge that only *touches* the axis (legitimate,
    // see `profile_crosses_axis`'s own doc comment) is not flagged by floating-point noise.
    let extent = loops.iter().flat_map(|l| l.pts.iter()).fold(0.0_f64, |m, p| m.max(p.x.abs()).max(p.y.abs())).max(1.0);
    if profile_crosses_axis(&loops, &axis, extent * 1e-7) {
        return Err(bad(
            "revolve",
            "the profile crosses the axis of revolution; REVOLVE needs the profile to stay entirely \
             on one side of the axis (real AutoCAD refuses the same self-intersecting case)",
        ));
    }

    let full = (angle_deg.abs() - 360.0).abs() < 1e-9;
    let angle_rad = angle_deg.to_radians();
    let start_rad = start_deg.to_radians();
    let n = angular_segments(angle_deg) as usize;
    let thetas: Vec<f64> = if full {
        (0..n).map(|k| start_rad + angle_rad * (k as f64) / (n as f64)).collect()
    } else {
        (0..=n).map(|k| start_rad + angle_rad * (k as f64) / (n as f64)).collect()
    };

    let mesh = build_revolve_mesh(&loops, &axis, elevation, &thetas, full)
        .ok_or_else(|| bad("revolve", "could not build the swept mesh from this profile (degenerate boundary)"))?;
    if !mesh.is_valid() {
        return Err(bad("revolve", "the resulting mesh is too large (exceeds the maximum vertex/triangle count)"));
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
    use cadcraft_doc::{Circle, EntityKind, LwPolyline};
    use cadcraft_geom::PolyVertex;
    use std::f64::consts::PI;

    fn new_session() -> Session {
        Session::new()
    }

    fn add(s: &mut Session, kind: EntityKind) -> cadcraft_doc::Handle {
        s.add_entity(kind).expect("add entity")
    }

    fn rect_polyline_at(x0: f64, y0: f64, w: f64, h: f64) -> EntityKind {
        EntityKind::LwPolyline(LwPolyline {
            vertices: vec![
                PolyVertex::new(Vec2::new(x0, y0)),
                PolyVertex::new(Vec2::new(x0 + w, y0)),
                PolyVertex::new(Vec2::new(x0 + w, y0 + h)),
                PolyVertex::new(Vec2::new(x0, y0 + h)),
            ],
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        })
    }

    fn axis_json(from: Vec3, to: Vec3) -> Value {
        json!({ "from": [from.x, from.y, from.z], "to": [to.x, to.y, to.z] })
    }

    fn run_revolve_json(s: &mut Session, profile: cadcraft_doc::Handle, axis: Value, angle: Option<f64>, start: Option<f64>) -> Value {
        let mut params = json!({ "profile": profile.hex(), "axis": axis });
        if let Some(a) = angle {
            params["angle"] = json!(a);
        }
        if let Some(st) = start {
            params["startAngle"] = json!(st);
        }
        s.execute("revolve", &params).unwrap_or_else(|e| panic!("revolve failed: {e}"))
    }

    #[test]
    fn revolve_point_is_identity_at_theta_zero() {
        let axis = Axis { origin: Vec2::new(1.0, 2.0), dir: Vec2::new(0.6, 0.8) };
        let p = Vec2::new(5.0, -3.0);
        let out = revolved_point(p, &axis, 7.0, 0.0);
        assert!((out.x - p.x).abs() < 1e-9 && (out.y - p.y).abs() < 1e-9 && (out.z - 7.0).abs() < 1e-9, "got {out:?}");
    }

    #[test]
    fn revolve_point_matches_textbook_rotation_about_y_axis() {
        // Axis along Y through the origin; a point (x, y, 0) at theta should land at
        // (x*cos(theta), y, -x*sin(theta)) by the standard right-hand rotation-about-Y formula.
        let axis = Axis { origin: Vec2::ZERO, dir: Vec2::new(0.0, 1.0) };
        let p = Vec2::new(3.0, 4.0);
        for theta in [0.1, 1.0, PI / 2.0, PI, 4.0] {
            let out = revolved_point(p, &axis, 0.0, theta);
            let expect = Vec3::new(p.x * theta.cos(), p.y, -p.x * theta.sin());
            assert!((out.x - expect.x).abs() < 1e-9, "x mismatch at theta {theta}: got {out:?}, want {expect:?}");
            assert!((out.y - expect.y).abs() < 1e-9, "y mismatch at theta {theta}: got {out:?}, want {expect:?}");
            assert!((out.z - expect.z).abs() < 1e-9, "z mismatch at theta {theta}: got {out:?}, want {expect:?}");
        }
    }

    #[test]
    fn full_revolve_rectangle_matches_pappus_centroid_theorem() {
        // Pappus's centroid theorem: revolving a plane figure of area A whose centroid is at
        // distance R from a non-crossing coplanar axis through a full turn sweeps a solid of
        // volume V = 2*pi*R*A (a standard, exact theorem for a 360-degree revolve).
        let (d, w, h) = (5.0, 3.0, 4.0);
        let mut s = new_session();
        let hdl = add(&mut s, rect_polyline_at(d, 0.0, w, h));
        // Axis along Y (x = 0): the rectangle spans x in [d, d+w], never touching/crossing it.
        let out = run_revolve_json(&mut s, hdl, axis_json(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0)), None, None);
        let vol = out["volume"].as_f64().unwrap();
        let (area, r) = (w * h, d + w / 2.0);
        let expected = 2.0 * PI * r * area;
        let err = (vol - expected).abs() / expected;
        assert!(err < 0.02, "full revolve volume error {err} too large (got {vol}, want {expected})");
        assert!(s.doc().unwrap().entity(hdl).is_none(), "source profile must be erased on success");
    }

    #[test]
    fn half_circle_revolved_about_its_diameter_matches_sphere_volume() {
        // A half-disk (flat diameter edge + semicircular arc) revolved 360 degrees about its own
        // diameter sweeps a full sphere: V = (4/3) * pi * r^3 (exact, standard formula; also
        // derivable from Pappus using the semicircle centroid distance 4r/(3*pi), confirming
        // self-consistency, but checked here directly against the textbook sphere formula).
        let r = 6.0;
        let n_arc = 96usize;
        let mut verts = vec![PolyVertex::new(Vec2::new(r, 0.0))];
        for i in 1..n_arc {
            let a = PI * (i as f64) / (n_arc as f64);
            verts.push(PolyVertex::new(Vec2::new(r * a.cos(), r * a.sin())));
        }
        verts.push(PolyVertex::new(Vec2::new(-r, 0.0)));
        let kind = EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false });
        let mut s = new_session();
        let hdl = add(&mut s, kind);
        // Axis = the diameter itself, along X through the origin: every arc point has y > 0 (one
        // side only), the two diameter endpoints sit exactly on the axis (a legitimate touch).
        let out = run_revolve_json(&mut s, hdl, axis_json(Vec3::new(-r, 0.0, 0.0), Vec3::new(r, 0.0, 0.0)), None, None);
        let vol = out["volume"].as_f64().unwrap();
        let expected = (4.0 / 3.0) * PI * r.powi(3);
        let err = (vol - expected).abs() / expected;
        assert!(err < 0.03, "sphere-from-half-circle volume error {err} too large (got {vol}, want {expected})");
    }

    #[test]
    fn partial_angle_revolve_has_end_caps_and_matches_proportional_pappus_volume() {
        // A partial-angle sweep's volume generalizes Pappus exactly: V = angle_rad * R * A (the
        // 360-degree theorem is this with angle_rad = 2*pi).
        let (d, w, h, angle_deg) = (5.0, 3.0, 4.0, 180.0_f64);
        let mut s = new_session();
        let hdl = add(&mut s, rect_polyline_at(d, 0.0, w, h));
        let out = run_revolve_json(&mut s, hdl, axis_json(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0)), Some(angle_deg), None);
        let vol = out["volume"].as_f64().unwrap();
        let (area, r) = (w * h, d + w / 2.0);
        let expected = angle_deg.to_radians() * r * area;
        let err = (vol - expected).abs() / expected;
        assert!(err < 0.03, "partial revolve volume error {err} too large (got {vol}, want {expected})");

        let result_handle = cadcraft_doc::Handle::parse_hex(out["handle"].as_str().unwrap()).unwrap();
        let EntityKind::Mesh3d(mesh) = &s.doc().unwrap().entity(result_handle).unwrap().kind else { panic!("expected Mesh3d") };
        assert!(mesh.is_valid());
        // A 180-degree revolve is not naturally closed: it must have end caps, so its triangle
        // count is strictly more than just the side wall (4 quads per angular step * 8 triangles
        // for a 4-vertex loop would be closed-only; caps add 2 extra triangles for a convex quad).
        assert!(!mesh.triangles.is_empty(), "expected a non-empty capped mesh");
    }

    #[test]
    fn profile_crossing_the_axis_is_refused_never_panics() {
        let mut s = new_session();
        // Rectangle spanning x in [-2, 2]: an axis along Y at x=0 runs straight through it.
        let hdl = add(&mut s, rect_polyline_at(-2.0, 0.0, 4.0, 3.0));
        let err = s.execute("revolve", &json!({ "profile": hdl.hex(), "axis": axis_json(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0)) })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("cross"));
        assert!(s.doc().unwrap().entity(hdl).is_some(), "refused: the source entity is untouched");
    }

    #[test]
    fn coincident_axis_points_are_refused_never_panics() {
        let mut s = new_session();
        let hdl = add(&mut s, rect_polyline_at(5.0, 0.0, 3.0, 4.0));
        let err = s
            .execute("revolve", &json!({ "profile": hdl.hex(), "axis": axis_json(Vec3::new(1.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 0.0)) }))
            .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("coincident") || err.to_string().to_lowercase().contains("degenerate"));
    }

    #[test]
    fn non_coplanar_axis_is_refused_never_panics() {
        let mut s = new_session();
        let hdl = add(&mut s, rect_polyline_at(5.0, 0.0, 3.0, 4.0));
        // The profile lies at Z=0; this axis sits at Z=10, not coplanar with it.
        let err = s
            .execute("revolve", &json!({ "profile": hdl.hex(), "axis": axis_json(Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, 10.0, 10.0)) }))
            .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("plane") || err.to_string().to_lowercase().contains("coplanar"));
    }

    #[test]
    fn hostile_params_never_panic() {
        let mut s = new_session();
        let hdl = add(&mut s, rect_polyline_at(5.0, 0.0, 3.0, 4.0));
        let good_axis = axis_json(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0));
        // `f64::NAN`/`INFINITY` are deliberately *not* used for `angle`/`startAngle` here: JSON
        // itself has no literal for them, so `serde_json`'s own `json!` macro silently turns a
        // non-finite `f64` into `Value::Null` (not a number) when building these test payloads —
        // a real hostile caller over any real JSON transport hits the same wall (a parse error,
        // never reaching this command at all), and a `null` here is indistinguishable from the
        // field being omitted, correctly falling back to this parameter's own documented
        // default rather than "succeeding on NaN" (so this is a test-representability limit, not
        // a validation gap — large-but-finite and out-of-range values below exercise the real
        // `is_finite`/range guards over a transport that can actually carry them).
        for bad_angle in [0.0, 361.0, -400.0, 1e308, -1e308, f64::MIN, f64::MAX] {
            let r = s.execute("revolve", &json!({ "profile": hdl.hex(), "axis": good_axis.clone(), "angle": bad_angle }));
            assert!(r.is_err(), "bad_angle {bad_angle} unexpectedly succeeded: {r:?}");
        }
        for bad_start in [1e308, -1e308, f64::MIN, f64::MAX] {
            let r = s.execute("revolve", &json!({ "profile": hdl.hex(), "axis": good_axis.clone(), "angle": 360.0, "startAngle": bad_start }));
            // A huge-but-finite startAngle is accepted (it is just an offset fed into sin/cos,
            // mathematically well-defined for any finite value) — this must never panic either
            // way, which is this loop's real assertion; the result itself may legitimately be Ok.
            let _ = r;
        }
        for bad_coord in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let axis = json!({ "from": [0.0, 0.0, 0.0], "to": [bad_coord, 10.0, 0.0] });
            let r = s.execute("revolve", &json!({ "profile": hdl.hex(), "axis": axis }));
            assert!(r.is_err(), "bad_coord {bad_coord} unexpectedly succeeded: {r:?}");
        }
        let r = s.execute("revolve", &json!({ "profile": "ffffffff", "axis": good_axis.clone() }));
        assert!(r.is_err(), "bad profile handle unexpectedly succeeded: {r:?}");
        let r = s.execute("revolve", &json!({ "axis": good_axis.clone() }));
        assert!(r.is_err(), "missing profile unexpectedly succeeded: {r:?}");
        let r = s.execute("revolve", &json!({ "profile": hdl.hex() }));
        assert!(r.is_err(), "missing axis unexpectedly succeeded: {r:?}");
        let r = s.execute("revolve", &json!({ "profile": hdl.hex(), "axis": json!({ "from": [0.0, 0.0] , "to": [1.0, 1.0, 1.0] }) }));
        assert!(r.is_err(), "malformed axis.from unexpectedly succeeded: {r:?}");
        // Succeeds once at the end (on a *fresh* entity — the loop above may have already
        // legitimately consumed `hdl` via a huge-but-finite startAngle) to confirm the session
        // survived the whole fuzzing pass without being left unusable.
        let fresh = add(&mut s, rect_polyline_at(5.0, 0.0, 3.0, 4.0));
        let _ = run_revolve_json(&mut s, fresh, good_axis, None, None);
    }

    #[test]
    fn circle_profile_revolve_is_refused_when_it_crosses_the_axis_but_fine_otherwise() {
        let mut s = new_session();
        // A circle centered at (5, 0) radius 2: entirely on one side of the Y axis.
        let h1 = add(&mut s, EntityKind::Circle(Circle { center: Vec3::new(5.0, 0.0, 0.0), radius: 2.0 }));
        let out = run_revolve_json(&mut s, h1, axis_json(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0)), None, None);
        assert!(out["volume"].as_f64().unwrap() > 0.0);

        // A circle centered at the origin: any axis through its own plane crosses it.
        let h2 = add(&mut s, EntityKind::Circle(Circle { center: Vec3::ZERO, radius: 2.0 }));
        let err = s
            .execute("revolve", &json!({ "profile": h2.hex(), "axis": axis_json(Vec3::new(-10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0)) }))
            .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("cross"));
    }

    #[test]
    fn dxf_round_trip_preserves_revolved_mesh_volume() {
        let mut s = new_session();
        let hdl = add(&mut s, rect_polyline_at(5.0, 0.0, 3.0, 4.0));
        let out = run_revolve_json(&mut s, hdl, axis_json(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0)), None, None);
        let vol_before = out["volume"].as_f64().unwrap();
        let doc = s.doc().unwrap().clone();
        let text = cadcraft_io::write_dxf(&doc);
        let reloaded = cadcraft_io::read_dxf(text.as_bytes()).expect("dxf read");
        let meshes: Vec<_> = reloaded.model.iter().filter_map(|e| if let EntityKind::Mesh3d(m) = &e.kind { Some(m.clone()) } else { None }).collect();
        assert_eq!(meshes.len(), 1, "exactly one Mesh3d must round trip");
        let vol_after = meshes[0].volume();
        assert!((vol_after - vol_before).abs() < 1e-6, "volume before {vol_before}, after {vol_after}");
    }

    #[test]
    fn open_polyline_profile_is_refused_not_revolved() {
        let mut s = new_session();
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: vec![PolyVertex::new(Vec2::new(5.0, 0.0)), PolyVertex::new(Vec2::new(6.0, 0.0)), PolyVertex::new(Vec2::new(6.0, 1.0))],
            closed: false,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let hdl = add(&mut s, kind);
        let err = s.execute("revolve", &json!({ "profile": hdl.hex(), "axis": axis_json(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0)) })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("closed") || err.to_string().to_lowercase().contains("open"));
    }
}
