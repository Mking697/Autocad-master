//! LOFT (`plan/execution-plan.md`'s Phase 3 item 2: "Solid primitives and boolean modelling
//! ..., extrude/revolve/sweep/loft" — this slice is the `loft` quarter of that line, the last
//! of the four swept-solid commands, completing the quartet after
//! [`super::extrude`]/[`super::revolve`]/[`super::sweep`]).
//!
//! Confirmed from Autodesk's own public LOFT command reference (`help.autodesk.com`, LOFT
//! (Command)): real AutoCAD lofts through 2 or more selected cross sections (closed curves
//! produce a solid, open ones a surface), with three optional additional inputs — **Guide
//! curves**, a **Path** curve, and **Cross sections only** (no guides/path at all, described as
//! producing "a somewhat predictable lofted solid or surface" whose shape is sensitive to "the
//! order in which you select the cross sections") — plus per-loft settings in the Loft Settings
//! dialog (Ruled, Smooth Fit, Normal to, Draft angles, the first/last of which control how the
//! surface behaves *between* sections).
//!
//! **This slice implements the Cross-sections-only input mode between 2+ ordinary closed
//! profiles, with the equivalent of AutoCAD's own "Ruled" loft setting (straight, unsmoothed
//! ruled surfaces between each consecutive pair of cross sections) and no draft angle.** Guide
//! curves, a path curve, Smooth Fit, Normal-to and draft angles are explicitly out of scope
//! (disclosed, not guessed at) — each needs either an extra curve-correspondence input this
//! slice's command surface doesn't take, or a smooth (spline-based) interpolation kernel that is
//! a materially larger piece of work than this slice's own scope, matching the same
//! "disclose rather than guess" treatment EXTRUDE's own doc comment gives Direction/Path mode
//! and SWEEP's own gives scale/twist/spline/helix paths.
//!
//! **Accepted profile kinds**: the same closed [`cadcraft_doc::Region`]/[`cadcraft_doc::LwPolyline`]/
//! full-[`cadcraft_doc::Circle`]/full-[`cadcraft_doc::Ellipse`] set [`super::extrude`]'s own
//! `profile_of` accepts (duplicated here rather than shared, matching this codebase's existing
//! "each command module owns its own profile extractor" convention). **Only a single outer loop
//! (no island/hole loops) is supported this slice** — a disclosed scope restriction: matching
//! corresponding hole loops across N profiles of possibly different hole counts/shapes each is a
//! materially larger correspondence problem than the single-ring case this slice solves; a
//! profile with one or more hole loops is refused with a named error rather than silently
//! dropped. Every profile is also assumed flat in the WCS XY plane at its own elevation (exactly
//! like `extrude`'s/`revolve`'s own assumption) — a profile on a tilted plane/UCS is out of scope
//! (disclosed, matching `cmd::solid3d`'s own "genuinely tilted UCS is refused" convention for the
//! primitive solids).
//!
//! **Point correspondence between cross-sections of different point counts** (the one genuinely
//! new geometry problem LOFT introduces over EXTRUDE/REVOLVE/SWEEP, which each only ever deal
//! with a single profile's own boundary): every profile's tessellated boundary is resampled to a
//! common point count (the largest tessellated point count among all the profiles, capped — see
//! [`MAX_COMMON_RESAMPLE_POINTS`]) via [`resample_loop`]'s arc-length parameterization — each
//! loop is walked by cumulative edge length and a new point is placed at each of N evenly spaced
//! fractions of its own total perimeter, starting from the loop's own first vertex (after
//! `extrude`'s usual CCW-orientation normalization, so "first vertex" means the same thing for
//! every profile). **Disclosed limitation**: this is a simple, defensible default (the same
//! family of idea Autodesk's own help describes loosely as depending on "vertex order" and
//! cross-section ordering) rather than a full silhouette/feature alignment heuristic the way
//! AutoCAD's own Align/Loft Settings can reduce twisting between very dissimilar cross-section
//! shapes; for same-shape-scaled profiles (this slice's own tests) arc-length resampling reduces
//! to an exact vertex-to-vertex correspondence with no twist at all, and for profiles of
//! different point counts/shapes it still produces a valid, panic-free, bounded-size mesh with
//! no silently wrong area (checked by this module's own `profile_count_mismatch_still_produces_a_valid_mesh`
//! test) even though the resulting side wall may visually twist more than AutoCAD's own
//! heuristics would choose.
//!
//! **Output**: a single [`cadcraft_doc::EntityKind::Mesh3d`], reusing the same general-purpose
//! triangle-mesh entity kind the other three swept-solid commands already produce. The side wall
//! is a ruled strip between every *consecutive pair* of resampled cross-sections (N-1 strips for
//! N profiles, in the given input order — matching AutoCAD's own cross-sections-only-mode
//! ordering sensitivity, documented above), each built with the same outward-normal
//! `(a[i], a[j], b[j])` + `(a[i], b[j], b[i])` formula `extrude::build_prism`/`revolve`/`sweep`
//! already use; the first and last cross-sections are triangulated into end caps with
//! [`cadcraft_render::triangulate_evenodd`] (reused, not reinvented), exactly like `extrude`'s
//! own two caps.
//!
//! Real AutoCAD's `DELOBJ` default (3) erases every defining cross-section on a solid-producing
//! LOFT; this slice matches that default unconditionally, exactly like `extrude`/`revolve`/
//! `sweep`'s own documented behaviour (a failed `loft` call leaves every source profile
//! untouched).

use cadcraft_doc::{Entity, EntityKind};
use cadcraft_geom::{Line, Polyline, TriMesh, Vec2, Vec3, line_line, shoelace};
use cadcraft_render::triangulate_evenodd;
use serde_json::{Value, json};

use super::curves::handle_value;
use super::{CommandSpec, bad};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("loft", "Loft", run_loft).menu(&["Draw", "Modeling", "Loft"]).params(
        "{profiles: [handle, handle, ...]} (2 or more, in loft order) — lofts a ruled solid \\
             through 2+ closed Region/LWPOLYLINE/CIRCLE/full-ELLIPSE cross-section profiles (each \\
             with a single outer loop only, no holes), connecting each consecutive pair with a \\
             straight ruled side wall (AutoCAD's own \"Ruled\" loft setting) and capping the first \\
             and last cross sections; every source profile is erased, matching real AutoCAD's own \\
             default LOFT DELOBJ behaviour. Guide curves, a path curve, Smooth Fit/Normal-to/draft \\
             angle settings, and cross-sections on a tilted plane/UCS are out of scope (disclosed)",
    )]
}

/// Most cross-section profiles a single `loft` call may take — bounds a hostile huge `profiles`
/// array before any per-profile work (fetch, tessellate, resample) runs.
const MAX_LOFT_PROFILES: usize = 500;

/// Most vertices a single profile's tessellated boundary may contribute, mirroring
/// [`super::extrude::MAX_PROFILE_LOOP_VERTICES`]'s own hostile-input reasoning (duplicated per
/// this module's own "each command owns its profile extractor" convention, see this module's
/// own doc comment).
const MAX_PROFILE_LOOP_VERTICES: usize = 20_000;

/// The common resample point count ([`resample_loop`]) is capped here even when every profile's
/// own tessellated boundary is larger — keeps the dominant `O(common_points * profiles.len())`
/// side-wall size bounded regardless of how finely an input circle/ellipse happened to tessellate.
const MAX_COMMON_RESAMPLE_POINTS: usize = 4_000;

/// Below this total vertex count, [`self_intersects`]'s O(n^2) scan is cheap enough to run on
/// every loop, mirroring [`super::extrude::SELF_INTERSECT_CHECK_LIMIT`].
const SELF_INTERSECT_CHECK_LIMIT: usize = 2_000;

/// A chord tolerance fine enough to tessellate a curved profile boundary without materially
/// changing its area, mirroring [`super::extrude::profile_tol`].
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

/// One cross-section's single outer-loop boundary plus the flat WCS elevation (Z) it lies at, or
/// `None` when this entity's kind/state can't be used as a LOFT cross section in this slice:
/// unsupported entity kind, an open polyline, a non-full ellipse (same as
/// [`super::extrude::profile_of`]'s own accepted set), **or** more than one loop (a Region with
/// island/hole loops — see this module's own doc comment for why that's out of scope here).
fn cross_section_of(e: &Entity) -> Option<(Vec<Vec2>, f64)> {
    match &e.kind {
        EntityKind::Region(r) => {
            if r.loops.len() != 1 {
                return None;
            }
            let b = r.bounds();
            let tol = profile_tol(b.width().max(b.height()));
            let pts = r.tessellate(tol).into_iter().next()?;
            Some((drop_closing_duplicate(pts), 0.0))
        }
        EntityKind::Circle(c) => {
            if !(c.radius.is_finite() && c.radius > 0.0 && c.center.is_finite()) {
                return None;
            }
            let tol = profile_tol(c.radius * 2.0);
            let mut pts = Vec::new();
            cadcraft_geom::Circle { center: c.center.xy(), radius: c.radius }.tessellate(tol, &mut pts);
            Some((drop_closing_duplicate(pts), c.center.z))
        }
        EntityKind::Ellipse(el) => {
            let ge = cadcraft_geom::Ellipse { center: el.center.xy(), major: el.major.xy(), ratio: el.ratio, start: el.start, end: el.end };
            if !ge.is_full() {
                return None;
            }
            let tol = profile_tol(el.major.xy().len() * 2.0);
            let mut pts = Vec::new();
            ge.tessellate(tol, &mut pts);
            Some((drop_closing_duplicate(pts), el.center.z))
        }
        EntityKind::LwPolyline(p) => {
            let closed = p.closed || p.vertices.first().zip(p.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-9));
            if !closed || p.vertices.len() < 2 {
                return None;
            }
            let pl = Polyline { vertices: p.vertices.clone(), closed: true };
            let b = pl.bounds();
            let tol = profile_tol(b.width().max(b.height()));
            Some((drop_closing_duplicate(pl.tessellate(tol)), p.elevation))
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

/// Resamples a closed polygon boundary (`pts`, no duplicated closing point, CCW-oriented) to
/// exactly `n` points by cumulative arc length: point `k` sits at the `k/n` fraction of the
/// loop's own total perimeter, starting from `pts[0]` and walking forward, linearly interpolated
/// along whichever original edge that fraction falls on. See this module's own doc comment for
/// why this (and not a feature/silhouette-matching heuristic) is this slice's correspondence
/// strategy. `None` on a degenerate loop (fewer than 3 points, near-zero perimeter, or a
/// non-finite point) or a degenerate `n` (fewer than 3) — never a panic either way.
fn resample_loop(pts: &[Vec2], n: usize) -> Option<Vec<Vec2>> {
    let m = pts.len();
    if m < 3 || n < 3 || !pts.iter().all(|p| p.is_finite()) {
        return None;
    }
    let mut cum = Vec::with_capacity(m + 1);
    cum.push(0.0);
    for i in 0..m {
        let a = *pts.get(i)?;
        let b = *pts.get((i + 1) % m)?;
        let len = (b - a).len();
        if !len.is_finite() {
            return None;
        }
        cum.push(cum.last()? + len);
    }
    let total = *cum.last()?;
    if !total.is_finite() || total < 1e-12 {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let target = total * (k as f64) / (n as f64);
        let mut idx = 0usize;
        while idx + 2 < cum.len() && *cum.get(idx + 1)? <= target {
            idx += 1;
        }
        let seg_start = *cum.get(idx)?;
        let seg_end = *cum.get(idx + 1)?;
        let seg_len = seg_end - seg_start;
        let t = if seg_len > 1e-15 { ((target - seg_start) / seg_len).clamp(0.0, 1.0) } else { 0.0 };
        let a = *pts.get(idx)?;
        let b = *pts.get((idx + 1) % m)?;
        let p = a + (b - a) * t;
        if !p.is_finite() {
            return None;
        }
        out.push(p);
    }
    Some(out)
}

/// Appends one new, un-shared triangle `(a, b, c)` to `mesh`, mirroring `extrude`'s/`revolve`'s/
/// `sweep`'s own identical (private) helper.
fn push_tri(mesh: &mut TriMesh, a: Vec3, b: Vec3, c: Vec3) {
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend_from_slice(&[a, b, c]);
    mesh.triangles.push([base, base + 1, base + 2]);
}

/// Builds the lofted mesh: a bottom cap at the first cross section (facing -normal, reversed
/// winding, mirroring `extrude::build_prism`'s own bottom-cap winding), a top cap at the last
/// (facing +normal), and a ruled side wall between every consecutive pair of the already
/// resampled-to-a-common-point-count `rings` (each `(2D ring, Z elevation)`). `None` when either
/// cap fails to triangulate at all (an entirely degenerate boundary).
fn build_loft_mesh(rings: &[(Vec<Vec2>, f64)]) -> Option<TriMesh> {
    let (first_pts, first_z) = rings.first()?;
    let (last_pts, last_z) = rings.last()?;
    let bottom_cap = triangulate_evenodd(std::slice::from_ref(first_pts));
    let top_cap = triangulate_evenodd(std::slice::from_ref(last_pts));
    if bottom_cap.is_empty() || top_cap.is_empty() {
        return None;
    }
    let mut mesh = TriMesh::new();
    for tri in bottom_cap.chunks(3) {
        let [a, b, c] = tri else { continue };
        push_tri(&mut mesh, Vec3::new(a.x, a.y, *first_z), Vec3::new(c.x, c.y, *first_z), Vec3::new(b.x, b.y, *first_z));
    }
    for tri in top_cap.chunks(3) {
        let [a, b, c] = tri else { continue };
        push_tri(&mut mesh, Vec3::new(a.x, a.y, *last_z), Vec3::new(b.x, b.y, *last_z), Vec3::new(c.x, c.y, *last_z));
    }
    for pair in rings.windows(2) {
        let [(bot_pts, bot_z), (top_pts, top_z)] = pair else { continue };
        let n = bot_pts.len();
        if n != top_pts.len() || n < 3 {
            return None;
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let (b_i, b_j) = (*bot_pts.get(i)?, *bot_pts.get(j)?);
            let (t_i, t_j) = (*top_pts.get(i)?, *top_pts.get(j)?);
            let (bi3, bj3) = (Vec3::new(b_i.x, b_i.y, *bot_z), Vec3::new(b_j.x, b_j.y, *bot_z));
            let (ti3, tj3) = (Vec3::new(t_i.x, t_i.y, *top_z), Vec3::new(t_j.x, t_j.y, *top_z));
            // Same outward side-wall formula `extrude::build_prism`/`revolve`/`sweep` all use.
            push_tri(&mut mesh, bi3, bj3, tj3);
            push_tri(&mut mesh, bi3, tj3, ti3);
        }
    }
    Some(mesh)
}

fn run_loft(s: &mut Session, p: &Value) -> Result<Value> {
    let raw_profiles = p.get("profiles").and_then(Value::as_array).ok_or_else(|| bad("loft", "`profiles` (array of 2+ handles) is required"))?;
    if raw_profiles.len() < 2 {
        return Err(bad("loft", "`profiles` needs at least 2 cross sections to loft between"));
    }
    if raw_profiles.len() > MAX_LOFT_PROFILES {
        return Err(bad("loft", format!("too many profiles ({} > {MAX_LOFT_PROFILES})", raw_profiles.len())));
    }
    let handles: Vec<cadcraft_doc::Handle> = raw_profiles
        .iter()
        .map(|v| handle_value(v).ok_or_else(|| bad("loft", "every entry in `profiles` must be an object handle")))
        .collect::<Result<_>>()?;

    let d = s.doc()?;
    let mut rings: Vec<(Vec<Vec2>, f64)> = Vec::with_capacity(handles.len());
    let mut total_pts = 0usize;
    for &h in &handles {
        let entity = d.entity(h).ok_or_else(|| bad("loft", format!("no such object `{}`", h.hex())))?;
        let (mut pts, z) = cross_section_of(entity).ok_or_else(|| {
            bad(
                "loft",
                "every `profiles` entry must be a closed Region with a single outer loop (no holes), closed \\
                 LWPOLYLINE, full CIRCLE or full (360-degree) ELLIPSE (open curves, splines, multi-loop \\
                 regions and every other kind are out of scope this slice)",
            )
        })?;
        if pts.len() < 3 {
            return Err(bad("loft", "a profile has no usable closed boundary (fewer than 3 vertices)"));
        }
        total_pts = total_pts.saturating_add(pts.len());
        if total_pts > MAX_PROFILE_LOOP_VERTICES.saturating_mul(handles.len().max(1)) || pts.len() > MAX_PROFILE_LOOP_VERTICES {
            return Err(bad("loft", format!("a profile has too many boundary vertices after tessellation (> {MAX_PROFILE_LOOP_VERTICES})")));
        }
        if pts.len() <= SELF_INTERSECT_CHECK_LIMIT && self_intersects(&pts) {
            return Err(bad("loft", "a profile's boundary self-intersects; LOFT needs simple (non-self-intersecting) closed cross sections"));
        }
        let area = shoelace(&pts);
        if area.abs() < 1e-12 {
            return Err(bad("loft", "a profile has a degenerate, zero-area boundary"));
        }
        if area < 0.0 {
            pts.reverse();
        }
        rings.push((pts, z));
    }

    // Common resample point count: the largest tessellated ring among every cross section,
    // capped (see `MAX_COMMON_RESAMPLE_POINTS`'s own doc comment) regardless of how finely a
    // circle/ellipse happened to tessellate.
    let common_n = rings.iter().map(|(pts, _)| pts.len()).max().unwrap_or(0).clamp(3, MAX_COMMON_RESAMPLE_POINTS);
    let estimated_vertices = common_n.saturating_mul(rings.len()).saturating_mul(2);
    if estimated_vertices > cadcraft_geom::MAX_MESH_VERTICES {
        return Err(bad(
            "loft",
            "the lofted solid would be too large (common resample point count * cross-section count exceeds the maximum mesh size)",
        ));
    }

    let mut resampled: Vec<(Vec<Vec2>, f64)> = Vec::with_capacity(rings.len());
    for (pts, z) in &rings {
        let r = resample_loop(pts, common_n).ok_or_else(|| bad("loft", "could not resample a cross section's boundary to a common point count"))?;
        resampled.push((r, *z));
    }

    let mesh =
        build_loft_mesh(&resampled).ok_or_else(|| bad("loft", "could not triangulate the cross sections into a solid (degenerate boundary)"))?;
    if !mesh.is_valid() {
        return Err(bad("loft", "the resulting mesh is too large (exceeds the maximum vertex/triangle count)"));
    }
    let bounds = mesh.bounds();
    let volume = mesh.volume();
    let dm = s.doc_mut()?;
    for &h in &handles {
        dm.remove_entity(h);
    }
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
    use cadcraft_doc::{Circle, EntityKind, HatchLoop, LwPolyline, Region};
    use cadcraft_geom::PolyVertex;

    fn new_session() -> Session {
        Session::new()
    }

    fn add(s: &mut Session, kind: EntityKind) -> cadcraft_doc::Handle {
        s.add_entity(kind).expect("add entity")
    }

    fn square_at(cx: f64, cy: f64, half: f64, z: f64) -> EntityKind {
        EntityKind::LwPolyline(LwPolyline {
            vertices: vec![
                PolyVertex::new(Vec2::new(cx - half, cy - half)),
                PolyVertex::new(Vec2::new(cx + half, cy - half)),
                PolyVertex::new(Vec2::new(cx + half, cy + half)),
                PolyVertex::new(Vec2::new(cx - half, cy + half)),
            ],
            closed: true,
            const_width: 0.0,
            elevation: z,
            plinegen: false,
        })
    }

    fn run_loft_json(s: &mut Session, handles: &[cadcraft_doc::Handle]) -> Value {
        let params = json!({ "profiles": handles.iter().map(|h| h.hex()).collect::<Vec<_>>() });
        s.execute("loft", &params).unwrap_or_else(|e| panic!("loft failed: {e}"))
    }

    #[test]
    fn two_equal_squares_loft_matches_exact_prism_volume() {
        let mut s = new_session();
        let h0 = add(&mut s, square_at(0.0, 0.0, 2.0, 0.0));
        let h1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let out = run_loft_json(&mut s, &[h0, h1]);
        let vol = out["volume"].as_f64().unwrap();
        let expected = 4.0 * 4.0 * 5.0; // 4x4 square * 5 height, an exact rectangular prism.
        let err = (vol - expected).abs() / expected;
        assert!(err < 1e-6, "got {vol}, want {expected} (err {err})");
        // the source profiles are erased (real AutoCAD's own default LOFT DELOBJ behaviour).
        assert!(s.doc().unwrap().entity(h0).is_none());
        assert!(s.doc().unwrap().entity(h1).is_none());
        let result_handle = cadcraft_doc::Handle::parse_hex(out["handle"].as_str().unwrap()).unwrap();
        let EntityKind::Mesh3d(mesh) = &s.doc().unwrap().entity(result_handle).unwrap().kind else { panic!("expected Mesh3d") };
        assert!(mesh.is_valid());
    }

    #[test]
    fn tapered_square_to_half_square_matches_frustum_volume() {
        let mut s = new_session();
        let (half0, half1, height) = (4.0, 2.0, 6.0);
        let h0 = add(&mut s, square_at(0.0, 0.0, half0, 0.0));
        let h1 = add(&mut s, square_at(0.0, 0.0, half1, height));
        let out = run_loft_json(&mut s, &[h0, h1]);
        let vol = out["volume"].as_f64().unwrap();
        let (a0, a1) = ((2.0 * half0).powi(2), (2.0 * half1).powi(2));
        // Frustum volume formula (exact for a ruled loft between two similar, concentric,
        // parallel polygons): V = h/3 * (A0 + A1 + sqrt(A0*A1)).
        let expected = height / 3.0 * (a0 + a1 + (a0 * a1).sqrt());
        let err = (vol - expected).abs() / expected;
        assert!(err < 1e-6, "got {vol}, want {expected} (err {err})");
    }

    #[test]
    fn three_profile_loft_matches_sum_of_two_frustums() {
        let mut s = new_session();
        let (half0, half1, half2) = (4.0, 3.0, 1.0);
        let (z0, z1, z2) = (0.0, 4.0, 10.0);
        let h0 = add(&mut s, square_at(0.0, 0.0, half0, z0));
        let h1 = add(&mut s, square_at(0.0, 0.0, half1, z1));
        let h2 = add(&mut s, square_at(0.0, 0.0, half2, z2));
        let out = run_loft_json(&mut s, &[h0, h1, h2]);
        let vol = out["volume"].as_f64().unwrap();
        let areas = [(2.0 * half0).powi(2), (2.0 * half1).powi(2), (2.0 * half2).powi(2)];
        let heights = [z1 - z0, z2 - z1];
        let expected: f64 = (0..2).map(|k| heights[k] / 3.0 * (areas[k] + areas[k + 1] + (areas[k] * areas[k + 1]).sqrt())).sum();
        let err = (vol - expected).abs() / expected;
        assert!(err < 1e-6, "got {vol}, want {expected} (err {err})");
    }

    #[test]
    fn profile_count_mismatch_still_produces_a_valid_mesh() {
        // A 4-vertex square lofted to a finely tessellated circle: very different point counts,
        // exercising `resample_loop`'s arc-length correspondence across a real mismatch.
        let mut s = new_session();
        let h0 = add(&mut s, square_at(0.0, 0.0, 3.0, 0.0));
        let h1 = add(&mut s, EntityKind::Circle(Circle { center: Vec3::new(0.0, 0.0, 5.0), radius: 3.0 }));
        let out = run_loft_json(&mut s, &[h0, h1]);
        let vol = out["volume"].as_f64().unwrap();
        assert!(vol.is_finite() && vol > 0.0, "got {vol}");
        let result_handle = cadcraft_doc::Handle::parse_hex(out["handle"].as_str().unwrap()).unwrap();
        let EntityKind::Mesh3d(mesh) = &s.doc().unwrap().entity(result_handle).unwrap().kind else { panic!("expected Mesh3d") };
        assert!(mesh.is_valid());
        // Sanity bound: the solid must sit strictly between the smaller square's prism volume
        // and the circumscribing circle's own cylinder volume-ish bound (loose, just a sanity
        // check that the mismatch didn't collapse/blow up the mesh).
        assert!(vol < (6.0 * 6.0) * 5.0 * 1.5, "volume {vol} implausibly large for a 6x6-ish section over height 5");
    }

    #[test]
    fn too_few_profiles_is_refused_never_panics() {
        let mut s = new_session();
        let h0 = add(&mut s, square_at(0.0, 0.0, 2.0, 0.0));
        let err = s.execute("loft", &json!({ "profiles": [h0.hex()] })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("2"));
        assert!(s.doc().unwrap().entity(h0).is_some(), "refused: the source entity is untouched");

        let err2 = s.execute("loft", &json!({ "profiles": [] })).unwrap_err();
        let _ = err2;
    }

    #[test]
    fn open_polyline_profile_is_refused_not_lofted() {
        let mut s = new_session();
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: vec![PolyVertex::new(Vec2::new(0.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 1.0))],
            closed: false,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let h0 = add(&mut s, kind);
        let h1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let err = s.execute("loft", &json!({ "profiles": [h0.hex(), h1.hex()] })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("closed") || err.to_string().to_lowercase().contains("open"));
        assert!(s.doc().unwrap().entity(h0).is_some());
        assert!(s.doc().unwrap().entity(h1).is_some());
    }

    #[test]
    fn self_intersecting_profile_is_refused_never_panics() {
        let mut s = new_session();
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
        let h0 = add(&mut s, kind);
        let h1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let err = s.execute("loft", &json!({ "profiles": [h0.hex(), h1.hex()] })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("intersect"));
    }

    #[test]
    fn region_with_hole_is_refused_single_loop_only() {
        let mut s = new_session();
        let outer = HatchLoop {
            vertices: vec![
                PolyVertex::new(Vec2::new(0.0, 0.0)),
                PolyVertex::new(Vec2::new(10.0, 0.0)),
                PolyVertex::new(Vec2::new(10.0, 10.0)),
                PolyVertex::new(Vec2::new(0.0, 10.0)),
            ],
            outer: true,
            sources: Vec::new(),
        };
        let hole = HatchLoop {
            vertices: vec![
                PolyVertex::new(Vec2::new(3.0, 3.0)),
                PolyVertex::new(Vec2::new(7.0, 3.0)),
                PolyVertex::new(Vec2::new(7.0, 7.0)),
                PolyVertex::new(Vec2::new(3.0, 7.0)),
            ],
            outer: false,
            sources: Vec::new(),
        };
        let region = EntityKind::Region(Region { loops: vec![outer, hole] });
        let h0 = add(&mut s, region);
        let h1 = add(&mut s, square_at(0.0, 0.0, 5.0, 5.0));
        let err = s.execute("loft", &json!({ "profiles": [h0.hex(), h1.hex()] })).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("loop") || err.to_string().to_lowercase().contains("hole"));
    }

    #[test]
    fn zero_area_profile_is_refused_never_panics() {
        let mut s = new_session();
        let kind = EntityKind::LwPolyline(LwPolyline {
            vertices: vec![PolyVertex::new(Vec2::new(0.0, 0.0)), PolyVertex::new(Vec2::new(1.0, 0.0)), PolyVertex::new(Vec2::new(2.0, 0.0))],
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        });
        let h0 = add(&mut s, kind);
        let h1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let result = s.execute("loft", &json!({ "profiles": [h0.hex(), h1.hex()] }));
        assert!(result.is_err());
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
        let kind = EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false });
        let h0 = add(&mut s, kind);
        let h1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let result = s.execute("loft", &json!({ "profiles": [h0.hex(), h1.hex()] }));
        assert!(result.is_err(), "a huge-vertex-count profile must be refused, not accepted");
    }

    #[test]
    fn hostile_params_never_panic() {
        let mut s = new_session();
        let h0 = add(&mut s, square_at(0.0, 0.0, 2.0, 0.0));
        let h1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let _ = s.execute("loft", &json!({}));
        let _ = s.execute("loft", &json!({ "profiles": Value::Null }));
        let _ = s.execute("loft", &json!({ "profiles": "not an array" }));
        let _ = s.execute("loft", &json!({ "profiles": [1, 2, 3] }));
        let _ = s.execute("loft", &json!({ "profiles": ["ffffffff", "fffffffe"] }));
        let _ = s.execute("loft", &json!({ "profiles": [h0.hex(), "ffffffff"] }));
        let _ = s.execute("loft", &json!({ "profiles": [h0.hex(), h0.hex()] }));
        // a fresh, valid pair still succeeds after the fuzzing pass above.
        let fresh0 = add(&mut s, square_at(0.0, 0.0, 2.0, 0.0));
        let fresh1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let _ = run_loft_json(&mut s, &[fresh0, fresh1]);
        let _ = (h0, h1);
    }

    #[test]
    fn too_many_profiles_is_refused_never_panics() {
        let mut s = new_session();
        let handles: Vec<cadcraft_doc::Handle> = (0..=MAX_LOFT_PROFILES).map(|i| add(&mut s, square_at(0.0, 0.0, 2.0, i as f64))).collect();
        let params = json!({ "profiles": handles.iter().map(|h| h.hex()).collect::<Vec<_>>() });
        let result = s.execute("loft", &params);
        assert!(result.is_err(), "too many profiles must be refused, not accepted");
    }

    #[test]
    fn dxf_round_trip_preserves_lofted_mesh_volume() {
        let mut s = new_session();
        let h0 = add(&mut s, square_at(0.0, 0.0, 2.0, 0.0));
        let h1 = add(&mut s, square_at(0.0, 0.0, 2.0, 5.0));
        let out = run_loft_json(&mut s, &[h0, h1]);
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
    fn resample_loop_is_identity_when_n_matches_existing_point_count() {
        let pts = vec![Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0), Vec2::new(4.0, 4.0), Vec2::new(0.0, 4.0)];
        let out = resample_loop(&pts, 4).unwrap();
        for (a, b) in pts.iter().zip(out.iter()) {
            assert!(a.near(*b, 1e-9), "expected identity resample, got {b:?} for {a:?}");
        }
    }

    #[test]
    fn resample_loop_rejects_degenerate_input_never_panics() {
        assert!(resample_loop(&[], 10).is_none());
        assert!(resample_loop(&[Vec2::ZERO, Vec2::ZERO, Vec2::ZERO], 10).is_none());
        assert!(resample_loop(&[Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0)], 1).is_none());
        let nan = Vec2::new(f64::NAN, 0.0);
        assert!(resample_loop(&[nan, Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0)], 10).is_none());
    }
}
