//! Phase 3's first 3D-kernel commands (`plan/execution-plan.md`'s Phase 3 item 1-2): `ucs` and
//! `box` (the BOX solid primitive). JSON-only in this slice — no interactive prompt sequence
//! yet, so no new canvas/dialog UI is implied (every other rule in `AGENTS.md` — command
//! architecture, never-crash, layering — still applies).
//!
//! UNION is **not** a new command here: AutoCAD's real `UNION` already works on regions and on
//! 3D solids alike by looking at what's selected, so this slice extends the existing `union`
//! command (`cmd::inquiry::regions`) with a Box3d/BoxUnion path ([`run_box_union`]) instead of
//! registering a second, colliding `union` id.
//!
//! `cylinder` (upright circular [`cadcraft_doc::Cylinder3d`]) and `sphere` ([`cadcraft_doc::Sphere3d`])
//! are this same slice's second and third solid primitives, following `box`'s exact JSON-only,
//! WCS-coordinates, no-prompt-sequence shape. Neither participates in `union`'s box-only CSG
//! path above (disclosed, out of scope here; `boxes_of`/`run_box_union` are untouched).
//!
//! `wedge` ([`cadcraft_doc::Wedge3d`]) is this slice's fourth solid primitive: AutoCAD's own
//! documented WEDGE geometry, defined exactly like `box` (`corner` + `size`), but understood as
//! a right-triangular prism whose top face's `+X` edge is collapsed to the bottom, tapering the
//! full height (`size.z`) at `corner.x` down to zero at `corner.x + size.x` — real AutoCAD's own
//! documented convention (WEDGE always slopes "in the positive X-axis direction of the UCS").
//! Same JSON-only, WCS-only, no-prompt-sequence shape as `box`/`cylinder`/`sphere`; it does not
//! participate in `union`/`intersect`/`subtract`'s box-only CSG path either (disclosed, out of
//! scope here, same as `cylinder`/`sphere`).
//!
//! Scope, disclosed up front rather than silently assumed:
//! - `ucs`'s current/named state persists through DXF/DWG save/reopen (see `crate::ucs`'s own
//!   doc comment for the exact header variables and table used); `BOX`'s own corner/size still
//!   stay in WCS regardless of the current UCS — unrelated to persistence, see below.
//! - `box`/`cylinder`/`sphere`/`wedge`/`cone` all honour an axis-aligned current UCS the same way:
//!   their point/center/corner parameters are read in the session's current UCS's local frame and
//!   transformed into WCS (`ucs_to_wcs_point`) whenever that UCS is `Ucs::WORLD` or any
//!   90-degree-rotation/axis-flip of it (`Ucs::is_axis_aligned`); a genuinely tilted UCS is
//!   refused with a clear, named error rather than silently producing wrong or rotated geometry
//!   — none of `Box3d`/`Cylinder3d`/`Sphere3d`/`Wedge3d`/`Cone3d` carry a 3D rotation, so that's
//!   the limit of what they can represent. `box`/`wedge` additionally re-derive their extent/size
//!   from the
//!   transformed near and far corners (handling axis-flip sign correctly, since the transform is
//!   affine); `cylinder`/`sphere` only reposition their single point — a radius/height is never
//!   negative in either frame, so no sign handling applies to them. `sphere`'s radius has no
//!   orientation either way, so only its center's position is ever in question.
//! - `union`'s box path only accepts [`cadcraft_doc::Box3d`]/[`cadcraft_doc::BoxUnion`] sources
//!   (CADCraft's only solid kinds so far) and combines them by AABB-based CSG
//!   (`Box3d::intersection`, `BoxUnion::volume`'s inclusion-exclusion) — correct boolean
//!   containment/volume math for axis-aligned boxes, not a general BREP/NURBS kernel. Boolean
//!   ops involving `Cylinder3d`/`Sphere3d` are explicitly out of this slice's scope.
//!
//! `intersect` and `subtract` extend the same box path ([`run_box_intersect`],
//! [`run_box_subtract`]), dispatched from `cmd::inquiry::regions` exactly like `union`'s:
//! - **INTERSECT** distributes pairwise `Box3d::intersection` across every source box of every
//!   selected target (a target is one box for a `Box3d`, or all its member boxes for a
//!   `BoxUnion`), so `intersect(A, B1 ∪ B2) = (A∩B1) ∪ (A∩B2)` comes out exact, not just the
//!   single-box-per-target case.
//! - **SUBTRACT** is the harder case: subtracting one AABB from another isn't always another
//!   single AABB, so [`subtract_box`] splits the minuend into up to 6 axis-aligned slabs around
//!   the overlap (a well-known, exact box-difference decomposition — see its own doc comment for
//!   the proof) and keeps only the non-degenerate remainder pieces. Multiple subtrahends are
//!   applied one at a time, re-splitting every surviving fragment; the result is stored as a
//!   `BoxUnion` of the remaining fragments (or a single `Box3d` when exactly one survives) —
//!   `BoxUnion` already holds an arbitrary box list, so this is a correct, exact reuse, not a new
//!   kind. `MAX_SPLIT_PIECES`/`MAX_INTERSECT_BOXES` bound the fragment count against hostile
//!   input (many subtrahends can split exponentially); past the cap the command refuses cleanly
//!   rather than allocating unbounded memory.

use cadcraft_doc::{
    Box3d, BoxUnion, Cone3d, Cylinder3d, EntityKind, Handle, Mesh3d, Polysolid3d, PolysolidJustify, Pyramid3d, Sphere3d, Torus3d, Wedge3d,
};
use cadcraft_geom::{
    CONE_SEGMENTS, CYLINDER_SEGMENTS, SPHERE_LAT_SEGMENTS, SPHERE_LON_SEGMENTS, TORUS_PATH_SEGMENTS, TORUS_TUBE_SEGMENTS, Vec3, mesh_intersect,
    mesh_subtract, mesh_union, tessellate_box, tessellate_cone, tessellate_cylinder, tessellate_polygon_prism, tessellate_pyramid, tessellate_sphere,
    tessellate_torus, tessellate_wedge,
};
use serde_json::{Value, json};

use super::{CommandSpec, bad};
use crate::ucs::Ucs;
use crate::{EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("ucs", "UCS", run_ucs)
            .menu(&["Tools", "New UCS", "World"])
            .params(
                "{world: true} (reset to WCS) \
                 | {origin: [x,y,z], xAxis: [dx,dy,dz], name?} (origin + X axis; Z stays as close to world-up as possible) \
                 | {save: name} (save the current UCS under a name) \
                 | {restore: name} (make a previously saved UCS current)",
            )
            .noundo(),
        CommandSpec::new("box", "Box", run_box)
            .menu(&["Draw", "Modeling", "Box"])
            .params("{corner: [x,y,z], size: [dx,dy,dz]} | {corner: [x,y,z], corner2: [x,y,z]}"),
        CommandSpec::new("cylinder", "Cylinder", run_cylinder)
            .menu(&["Draw", "Modeling", "Cylinder"])
            .params("{base: [x,y,z], radius: r, height: h} — upright, axis-aligned, circular only"),
        CommandSpec::new("sphere", "Sphere", run_sphere).menu(&["Draw", "Modeling", "Sphere"]).params("{center: [x,y,z], radius: r}"),
        CommandSpec::new("wedge", "Wedge", run_wedge).menu(&["Draw", "Modeling", "Wedge"]).params(
            "{corner: [x,y,z], size: [dx,dy,dz]} | {corner: [x,y,z], corner2: [x,y,z]} — \
                 full height at `corner.x`, tapering to zero at `corner.x + size.x` (AutoCAD's own WEDGE convention)",
        ),
        CommandSpec::new("cone", "Cone", run_cone).menu(&["Draw", "Modeling", "Cone"]).params(
            "{base: [x,y,z], baseRadius: r, height: h, topRadius?: r2} — upright, axis-aligned, \
                 circular only; `topRadius` defaults to 0 (a true point-apex cone); a nonzero \
                 `topRadius` (even greater than `baseRadius`) produces a frustum",
        ),
        CommandSpec::new("torus", "Torus", run_torus).menu(&["Draw", "Modeling", "Torus"]).params(
            "{center: [x,y,z], radius1: r1, radius2: r2} — upright, axis-aligned, circular only; \
                 `radius1` is the distance from the centre to the centre of the tube, `radius2` \
                 is the tube's own cross-section radius; `radius2` greater than `radius1` \
                 produces a self-intersecting torus with no centre hole (a valid real AutoCAD \
                 TORUS, not rejected)",
        ),
        CommandSpec::new("pyramid", "Pyramid", run_pyramid).menu(&["Draw", "Modeling", "Pyramid"]).params(
            "{base: [x,y,z], sides: n (3-32), baseRadius: r, height: h, topRadius?: r2, \
                 circumscribed?: bool} — upright, axis-aligned regular-polygon pyramid; \
                 `baseRadius`/`topRadius` are inscribed (apothem) radii unless `circumscribed` \
                 is `true` (AutoCAD's own PYRAMID default is inscribed); `topRadius` defaults to \
                 0 (a true point-apex pyramid), a nonzero `topRadius` produces a frustum. The \
                 Edge-length base-definition input mode and an explicit base rotation are out \
                 of scope (disclosed); the base polygon's first vertex is always along local +X",
        ),
        CommandSpec::new("polysolid", "Polysolid", run_polysolid).menu(&["Draw", "Modeling", "Polysolid"]).params(
            "{points: [[x,y,z], ...] (2+), height: h, width: w, justify?: left/center/right, \
                 closed?: bool} — upright wall-like solid extruded along +Z from the points' own \
                 flat elevation plane; `justify` defaults to center (AutoCAD's own POLYSOLID \
                 default). Curved (Arc) segments and the Object-conversion input mode are out of \
                 scope (disclosed) — straight segments only",
        ),
    ]
}

// ---------------- UCS ----------------

fn vec3_param(p: &Value, key: &str) -> Option<Vec3> {
    let a = p.get(key)?.as_array()?;
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    let z = a.get(2).and_then(Value::as_f64).unwrap_or(0.0);
    let v = Vec3::new(x, y, z);
    v.is_finite().then_some(v)
}

fn ucs_json(u: &Ucs) -> Value {
    json!({ "origin": [u.origin.x, u.origin.y, u.origin.z], "xAxis": [u.x_axis.x, u.x_axis.y, u.x_axis.z], "yAxis": [u.y_axis.x, u.y_axis.y, u.y_axis.z] })
}

fn run_ucs(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("world").and_then(Value::as_bool).unwrap_or(false) {
        s.state_mut()?.ucs.current = Ucs::WORLD;
        return Ok(ucs_json(&Ucs::WORLD));
    }
    if let Some(name) = p.get("restore").and_then(Value::as_str) {
        let st = s.state_mut()?;
        let u = st.ucs.named.get(name).cloned().ok_or_else(|| bad("ucs", format!("no saved UCS named `{name}`")))?;
        st.ucs.current = u.clone();
        return Ok(ucs_json(&u));
    }
    if let Some(name) = p.get("save").and_then(Value::as_str) {
        if name.trim().is_empty() {
            return Err(bad("ucs", "`save` name must not be empty"));
        }
        let st = s.state_mut()?;
        let u = st.ucs.current.clone();
        st.ucs.named.insert(name.to_string(), u.clone());
        return Ok(ucs_json(&u));
    }
    let origin = vec3_param(p, "origin").ok_or_else(|| bad("ucs", "`origin` ([x, y, z]) is required"))?;
    // Additive widening: real AutoCAD's own `3point` UCS-definition option (confirmed from
    // Autodesk's published UCS command reference, cited on `Ucs::from_three_points`'s own doc
    // comment) — an origin, a point on the positive X axis, and a point on the positive XY
    // plane. This is the only input shape that can describe a genuinely tilted UCS (the
    // existing `origin`+`xAxis` shape below keeps Z close to world-up, so it can only ever
    // produce an axis-aligned UCS); tried first so `{origin, xAxisPoint, onPlanePoint}` doesn't
    // silently fall through to `xAxis`'s own, different error message when both are absent.
    if let (Some(xap), Some(opp)) = (vec3_param(p, "xAxisPoint"), vec3_param(p, "onPlanePoint")) {
        let u = Ucs::from_three_points(origin, xap, opp).ok_or_else(|| {
            bad(
                "ucs",
                "`xAxisPoint`/`onPlanePoint` must be finite and not collinear with `origin` \
                 (the origin, the X-axis point and the XY-plane point must form a genuine \
                 triangle, not a degenerate/collinear/coincident one)",
            )
        })?;
        s.state_mut()?.ucs.current = u.clone();
        if let Some(name) = p.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
            s.state_mut()?.ucs.named.insert(name.to_string(), u.clone());
        }
        return Ok(ucs_json(&u));
    }
    let x_axis = vec3_param(p, "xAxis").ok_or_else(|| bad("ucs", "`xAxis` ([dx, dy, dz]) is required"))?;
    let u = Ucs::from_origin_x(origin, x_axis).ok_or_else(|| bad("ucs", "`xAxis` must be a non-zero, finite direction"))?;
    s.state_mut()?.ucs.current = u.clone();
    if let Some(name) = p.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
        s.state_mut()?.ucs.named.insert(name.to_string(), u.clone());
    }
    Ok(ucs_json(&u))
}

// ---------------- BOX ----------------

/// Transform a point given in the current UCS's local coordinate frame into WCS:
/// `origin + x_axis*local.x + y_axis*local.y + z_axis*local.z`. A fully general affine
/// transform — correct for **any** valid `Ucs`, including a genuinely tilted one, since `Ucs`
/// already stores a real orthonormal basis (not just an axis-aligned enum); there never was a
/// mathematical reason this couldn't handle a tilt, only the callers below historically refused
/// to ask it to.
fn ucs_to_wcs_point(u: &Ucs, local: Vec3) -> Vec3 {
    u.origin + u.x_axis * local.x + u.y_axis * local.y + u.z_axis() * local.z
}

/// Maps every vertex of a mesh tessellated in the current UCS's local frame into WCS via
/// [`ucs_to_wcs_point`] — used by [`run_box`]/[`run_wedge`]/[`run_cylinder`]/[`run_cone`]'s own
/// genuinely-tilted-UCS path (see their own doc comments): since none of `Box3d`/`Wedge3d`/
/// `Cylinder3d`/`Cone3d` can themselves carry a 3D rotation (disclosed at the top of this file),
/// a solid placed under a tilted UCS is instead tessellated in local coordinates exactly as it
/// already is for World, then every vertex of that *already-correct* local mesh is carried into
/// WCS by the same general rotation+translation transform every point parameter already uses —
/// producing the true rotated solid (an `EntityKind::Mesh3d`, which — unlike the primitive
/// kinds above — carries no axis-aligned/upright invariant at all) rather than a sheared or
/// wrong approximation.
fn mesh_to_wcs(u: &Ucs, mut mesh: Mesh3d) -> Mesh3d {
    for v in &mut mesh.vertices {
        *v = ucs_to_wcs_point(u, *v);
    }
    mesh
}

/// True when `u` is `Ucs::WORLD` or any 90-degree-rotation/axis-flip of it — the boundary every
/// primitive command below still honours with its own pre-existing, byte-identical path; a
/// `false` here is this file's signal for a genuinely tilted UCS, now handled via
/// [`mesh_to_wcs`] rather than refused.
fn ucs_is_world_or_axis_aligned(u: &Ucs) -> bool {
    *u == Ucs::WORLD || u.is_axis_aligned()
}

fn run_box(s: &mut Session, p: &Value) -> Result<Value> {
    let corner = vec3_param(p, "corner").ok_or_else(|| bad("box", "`corner` ([x, y, z]) is required"))?;
    let size = if let Some(size) = vec3_param(p, "size") {
        size
    } else if let Some(c2) = vec3_param(p, "corner2") {
        Vec3::new(c2.x - corner.x, c2.y - corner.y, c2.z - corner.z)
    } else {
        return Err(bad("box", "`size` ([dx, dy, dz]) or `corner2` ([x, y, z]) is required"));
    };
    // `corner`/`size` are given in the session's current UCS, matching real AutoCAD's own BOX
    // behaviour (picks/coordinates relative to the active UCS). When the current UCS is World,
    // or any 90-degree-rotation/axis-flip of World, transforming local coordinates into WCS still
    // yields a perfectly valid axis-aligned box — just potentially re-oriented/relocated — so this
    // case is honoured exactly, byte-identically to before this change. A genuinely tilted UCS
    // cannot be represented by `Box3d` (axis-aligned only) without a new, rotated entity kind —
    // rather than refuse, this now tessellates the box in local UCS coordinates (exactly as
    // `cadcraft_geom::tessellate_box` already tessellates a World box) and carries every vertex
    // into WCS via `mesh_to_wcs`, producing an exact `EntityKind::Mesh3d` of the true rotated box
    // (see `mesh_to_wcs`'s own doc comment).
    let ucs = s.state()?.ucs.current.clone();
    if ucs_is_world_or_axis_aligned(&ucs) {
        let (corner, size) = if ucs == Ucs::WORLD {
            (corner, size)
        } else {
            // Transform both the near corner and the opposite corner (corner + size) through the
            // UCS, then re-derive size from the two transformed WCS points. This handles the sign
            // flips introduced by a flipped/rotated axis correctly: the transform is affine, so the
            // opposite corner maps to the true opposite corner in WCS too.
            let far = Vec3::new(corner.x + size.x, corner.y + size.y, corner.z + size.z);
            let wcs_corner = ucs_to_wcs_point(&ucs, corner);
            let wcs_far = ucs_to_wcs_point(&ucs, far);
            (wcs_corner, wcs_far - wcs_corner)
        };
        // `size` may be given as an opposite corner in any direction; re-anchor to the true minimum
        // corner with positive extents so `Box3d`'s own axis-aligned invariant always holds.
        let lo = Vec3::new(corner.x.min(corner.x + size.x), corner.y.min(corner.y + size.y), corner.z.min(corner.z + size.z));
        let b = Box3d { corner: lo, size: Vec3::new(size.x.abs(), size.y.abs(), size.z.abs()) };
        if !b.is_valid() {
            return Err(bad("box", "the box has zero or non-finite extent on at least one axis"));
        }
        let handle = s.add_entity(EntityKind::Box3d(b))?;
        return Ok(json!({ "handle": handle.hex() }));
    }
    // Genuinely tilted UCS: re-anchor to the true minimum corner in *local* coordinates first
    // (same re-anchoring `Box3d`'s own invariant needs, just performed before rotating into WCS
    // instead of after), then tessellate and rotate every vertex.
    let lo = Vec3::new(corner.x.min(corner.x + size.x), corner.y.min(corner.y + size.y), corner.z.min(corner.z + size.z));
    let local_size = Vec3::new(size.x.abs(), size.y.abs(), size.z.abs());
    if !lo.is_finite() || !local_size.is_finite() || local_size.x <= 1e-9 || local_size.y <= 1e-9 || local_size.z <= 1e-9 {
        return Err(bad("box", "the box has zero or non-finite extent on at least one axis"));
    }
    let mesh = mesh_to_wcs(&ucs, tessellate_box(lo, local_size));
    if !mesh.is_valid() {
        return Err(bad("box", "the tilted box produced an invalid mesh"));
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- CYLINDER ----------------

/// Transform a single point parameter (`base`/`center`) through the session's current UCS,
/// exactly mirroring `run_box`'s own World/axis-aligned fast paths: World is an identity fast
/// path, any other axis-aligned UCS (90-degree rotation and/or axis-flip) transforms the point
/// into WCS via [`ucs_to_wcs_point`]. A genuinely tilted UCS is refused here with a clear,
/// named error — this file's remaining callers for a genuinely tilted UCS (after this session's
/// torus/pyramid widening) are only `polysolid`'s own axis-aligned branch (each of its points
/// individually, see `run_polysolid`'s own doc comment for why its *tilted* branch bypasses this
/// helper instead). `sphere` no longer calls this helper at all, since a sphere's own radius has
/// no orientation either way, so it can honour a tilted UCS with nothing more than the general
/// `ucs_to_wcs_point` transform directly (see `run_sphere`). `cylinder`/`cone`/`torus`/`pyramid`
/// also no longer call this for a genuinely tilted UCS (see their own doc comments) since their
/// own orientation (an axis, or a base polygon's plane) must rotate with the UCS too, which only
/// a full mesh tessellation can represent.
fn ucs_aware_point(s: &Session, cmd: &str, local: Vec3) -> Result<Vec3> {
    let ucs = s.state()?.ucs.current.clone();
    if ucs == Ucs::WORLD {
        return Ok(local);
    }
    if ucs.is_axis_aligned() {
        return Ok(ucs_to_wcs_point(&ucs, local));
    }
    Err(bad(
        cmd,
        format!(
            "the current UCS is not WCS-axis-aligned (not World and not a 90-degree rotation/axis-flip of it); \
             `{cmd}` cannot yet create a UCS-tilted solid. \
             Reset to World (or an axis-aligned UCS) before using `{cmd}`, or give coordinates already in WCS."
        ),
    ))
}

fn run_cylinder(s: &mut Session, p: &Value) -> Result<Value> {
    let base = vec3_param(p, "base").ok_or_else(|| bad("cylinder", "`base` ([x, y, z]) is required"))?;
    let radius = p.get("radius").and_then(Value::as_f64).ok_or_else(|| bad("cylinder", "`radius` (number) is required"))?;
    let height = p.get("height").and_then(Value::as_f64).ok_or_else(|| bad("cylinder", "`height` (number) is required"))?;
    // `base` is given in the session's current UCS, matching `run_box`'s own convention (see its
    // doc comment). For World or any axis-aligned UCS, a radius/height is never negative in
    // either frame — unlike `box`'s extent/size — so only the base point needs repositioning;
    // this path is byte-identical to before this change. A genuinely tilted UCS, though, must
    // rotate the cylinder's own axis along with the UCS's local Z (a real AutoCAD CYLINDER's
    // axis always follows the current UCS's Z at creation time) — `Cylinder3d` has no axis field
    // of its own (disclosed at the top of this file), so this is represented the same way
    // `run_box`'s tilted path is: tessellate in local coordinates, then carry every vertex into
    // WCS via `mesh_to_wcs`, producing an `EntityKind::Mesh3d` whose side wall genuinely runs
    // along the tilted UCS's Z axis rather than staying upright along world Z.
    let ucs = s.state()?.ucs.current.clone();
    if ucs_is_world_or_axis_aligned(&ucs) {
        let base = ucs_aware_point(s, "cylinder", base)?;
        let c = Cylinder3d { base_center: base, radius, height };
        if !c.is_valid() {
            return Err(bad("cylinder", "`radius` and `height` must both be finite and strictly positive"));
        }
        let handle = s.add_entity(EntityKind::Cylinder3d(c))?;
        return Ok(json!({ "handle": handle.hex() }));
    }
    if !(base.is_finite() && radius.is_finite() && radius > 1e-9 && height.is_finite() && height > 1e-9) {
        return Err(bad("cylinder", "`radius` and `height` must both be finite and strictly positive"));
    }
    let mesh = mesh_to_wcs(&ucs, tessellate_cylinder(base, radius, height, CYLINDER_SEGMENTS));
    if !mesh.is_valid() {
        return Err(bad("cylinder", "the tilted cylinder produced an invalid mesh"));
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- SPHERE ----------------

fn run_sphere(s: &mut Session, p: &Value) -> Result<Value> {
    let center = vec3_param(p, "center").ok_or_else(|| bad("sphere", "`center` ([x, y, z]) is required"))?;
    let radius = p.get("radius").and_then(Value::as_f64).ok_or_else(|| bad("sphere", "`radius` (number) is required"))?;
    // `center` is given in the session's current UCS, same convention as `box`/`cylinder`. A
    // sphere has no orientation at all — rotating a sphere about its own centre leaves it
    // unchanged — so, unlike `box`/`wedge`/`cylinder`/`cone`, it never needs the mesh-fallback
    // path at all: a genuinely tilted UCS only ever needs its centre correctly repositioned,
    // which the general `ucs_to_wcs_point` transform already does correctly for World, any
    // axis-aligned UCS, and any genuinely tilted one alike (see `ucs_to_wcs_point`'s own doc
    // comment on why it was always general). The `ucs == Ucs::WORLD` fast path below is kept
    // only to stay byte-identical to the pre-existing World behaviour (no new floating-point
    // operations introduced on that path), not because the general formula would be wrong there.
    let ucs = s.state()?.ucs.current.clone();
    let center = if ucs == Ucs::WORLD { center } else { ucs_to_wcs_point(&ucs, center) };
    let sph = Sphere3d { center, radius };
    if !sph.is_valid() {
        return Err(bad("sphere", "`radius` must be finite and strictly positive"));
    }
    let handle = s.add_entity(EntityKind::Sphere3d(sph))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- WEDGE ----------------

fn run_wedge(s: &mut Session, p: &Value) -> Result<Value> {
    let corner = vec3_param(p, "corner").ok_or_else(|| bad("wedge", "`corner` ([x, y, z]) is required"))?;
    let size = if let Some(size) = vec3_param(p, "size") {
        size
    } else if let Some(c2) = vec3_param(p, "corner2") {
        Vec3::new(c2.x - corner.x, c2.y - corner.y, c2.z - corner.z)
    } else {
        return Err(bad("wedge", "`size` ([dx, dy, dz]) or `corner2` ([x, y, z]) is required"));
    };
    // `corner`/`size` are given in the session's current UCS, exactly like `run_box`'s own
    // corner/size (wedge has the same corner+size extent shape as box, with the taper always
    // along the UCS's local +X). Duplicated rather than extracted into a shared helper with
    // `run_box`: `run_box`'s own World/axis-aligned body is untouched by this change (see this
    // file's own instructions), and the two differ in entity kind, so inlining avoids any risk
    // of altering `run_box`'s already-tested behaviour. A genuinely tilted UCS follows the same
    // mesh-fallback shape `run_box` uses (see `mesh_to_wcs`'s own doc comment), tessellating via
    // `tessellate_wedge` instead of `tessellate_box`.
    let ucs = s.state()?.ucs.current.clone();
    if ucs_is_world_or_axis_aligned(&ucs) {
        let (corner, size) = if ucs == Ucs::WORLD {
            (corner, size)
        } else {
            // Transform both the near corner and the opposite corner (corner + size) through the
            // UCS, then re-derive size from the two transformed WCS points — handles axis-flip sign
            // flips correctly, exactly as `run_box` does, since the transform is affine.
            let far = Vec3::new(corner.x + size.x, corner.y + size.y, corner.z + size.z);
            let wcs_corner = ucs_to_wcs_point(&ucs, corner);
            let wcs_far = ucs_to_wcs_point(&ucs, far);
            (wcs_corner, wcs_far - wcs_corner)
        };
        // Same re-anchor-to-minimum-corner convention as `box`: `size`/`corner2` may point in any
        // direction, so the wedge always ends up with a positive extent and the true minimum corner.
        let lo = Vec3::new(corner.x.min(corner.x + size.x), corner.y.min(corner.y + size.y), corner.z.min(corner.z + size.z));
        let w = Wedge3d { corner: lo, size: Vec3::new(size.x.abs(), size.y.abs(), size.z.abs()) };
        if !w.is_valid() {
            return Err(bad("wedge", "the wedge has zero or non-finite extent on at least one axis"));
        }
        let handle = s.add_entity(EntityKind::Wedge3d(w))?;
        return Ok(json!({ "handle": handle.hex() }));
    }
    let lo = Vec3::new(corner.x.min(corner.x + size.x), corner.y.min(corner.y + size.y), corner.z.min(corner.z + size.z));
    let local_size = Vec3::new(size.x.abs(), size.y.abs(), size.z.abs());
    if !lo.is_finite() || !local_size.is_finite() || local_size.x <= 1e-9 || local_size.y <= 1e-9 || local_size.z <= 1e-9 {
        return Err(bad("wedge", "the wedge has zero or non-finite extent on at least one axis"));
    }
    let mesh = mesh_to_wcs(&ucs, tessellate_wedge(lo, local_size));
    if !mesh.is_valid() {
        return Err(bad("wedge", "the tilted wedge produced an invalid mesh"));
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- CONE ----------------

/// Phase 3's fifth solid primitive: AutoCAD's own CONE (base centre, base radius, height along
/// +Z, and an optional top radius producing a frustum). Same JSON-only, WCS-coordinates,
/// no-prompt-sequence shape as `cylinder`/`sphere`/`wedge`; it does not participate in
/// `union`/`intersect`/`subtract`'s box-only CSG path either (disclosed, out of scope, same as
/// `cylinder`/`sphere`/`wedge`).
fn run_cone(s: &mut Session, p: &Value) -> Result<Value> {
    let base = vec3_param(p, "base").ok_or_else(|| bad("cone", "`base` ([x, y, z]) is required"))?;
    let base_radius = p.get("baseRadius").and_then(Value::as_f64).ok_or_else(|| bad("cone", "`baseRadius` (number) is required"))?;
    let height = p.get("height").and_then(Value::as_f64).ok_or_else(|| bad("cone", "`height` (number) is required"))?;
    let top_radius = p.get("topRadius").and_then(Value::as_f64).unwrap_or(0.0);
    // `base` is given in the session's current UCS, same convention as `box`/`cylinder`/`sphere`.
    // For World or any axis-aligned UCS, neither radius is ever negative in either frame — like
    // `cylinder`/`sphere` — so only the base point needs repositioning; this path is
    // byte-identical to before this change. A genuinely tilted UCS must rotate the cone's own
    // axis along with the UCS's local Z, exactly like `run_cylinder`'s own tilted path (see its
    // doc comment) — `Cone3d` has no axis field either, so this is represented the same way, via
    // `mesh_to_wcs`/`tessellate_cone` producing an `EntityKind::Mesh3d`.
    let ucs = s.state()?.ucs.current.clone();
    if ucs_is_world_or_axis_aligned(&ucs) {
        let base = ucs_aware_point(s, "cone", base)?;
        let c = Cone3d { base_center: base, base_radius, height, top_radius };
        if !c.is_valid() {
            return Err(bad(
                "cone",
                "`baseRadius` and `height` must both be finite and strictly positive, and `topRadius` \
                 (if given) must be finite and non-negative",
            ));
        }
        let handle = s.add_entity(EntityKind::Cone3d(c))?;
        return Ok(json!({ "handle": handle.hex() }));
    }
    if !(base.is_finite()
        && base_radius.is_finite()
        && base_radius > 1e-9
        && height.is_finite()
        && height > 1e-9
        && top_radius.is_finite()
        && top_radius >= 0.0)
    {
        return Err(bad(
            "cone",
            "`baseRadius` and `height` must both be finite and strictly positive, and `topRadius` \
             (if given) must be finite and non-negative",
        ));
    }
    let mesh = mesh_to_wcs(&ucs, tessellate_cone(base, base_radius, height, top_radius, CONE_SEGMENTS));
    if !mesh.is_valid() {
        return Err(bad("cone", "the tilted cone produced an invalid mesh"));
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- TORUS ----------------

/// Phase 3's sixth solid primitive: AutoCAD's own TORUS (centre, `radius1` — distance from
/// centre to the tube's own centre — and `radius2` — the tube's cross-section radius). Same
/// JSON-only, WCS-coordinates, no-prompt-sequence shape as `cylinder`/`sphere`/`wedge`/`cone`;
/// it does not participate in `union`/`intersect`/`subtract`'s box-only CSG path either
/// (disclosed, out of scope, same as the other non-box primitives).
fn run_torus(s: &mut Session, p: &Value) -> Result<Value> {
    let center = vec3_param(p, "center").ok_or_else(|| bad("torus", "`center` ([x, y, z]) is required"))?;
    let radius1 = p.get("radius1").and_then(Value::as_f64).ok_or_else(|| bad("torus", "`radius1` (number) is required"))?;
    let radius2 = p.get("radius2").and_then(Value::as_f64).ok_or_else(|| bad("torus", "`radius2` (number) is required"))?;
    // `center` is given in the session's current UCS, same convention as `cylinder`/`sphere`/
    // `cone`. For World or any axis-aligned UCS, a torus's ring is upright either way, so only
    // its single centre point needs repositioning — this path is byte-identical to before this
    // change. A genuinely tilted UCS must tilt the torus's own ring plane along with the UCS's
    // local XY plane (a real AutoCAD TORUS's ring always lies in the current UCS's XY plane at
    // creation time) — `Torus3d` has no orientation field of its own (disclosed at the top of
    // this file), so this is represented the same way `run_cylinder`'s tilted path is:
    // tessellate in local coordinates, then carry every vertex into WCS via `mesh_to_wcs`,
    // producing an `EntityKind::Mesh3d` whose ring genuinely lies in the tilted UCS's XY plane
    // rather than staying in world XY.
    let ucs = s.state()?.ucs.current.clone();
    if ucs_is_world_or_axis_aligned(&ucs) {
        let center = ucs_aware_point(s, "torus", center)?;
        let t = Torus3d { center, radius1, radius2 };
        if !t.is_valid() {
            return Err(bad("torus", "`radius1` and `radius2` must both be finite and strictly positive"));
        }
        let handle = s.add_entity(EntityKind::Torus3d(t))?;
        return Ok(json!({ "handle": handle.hex() }));
    }
    if !(center.is_finite() && radius1.is_finite() && radius1 > 1e-9 && radius2.is_finite() && radius2 > 1e-9) {
        return Err(bad("torus", "`radius1` and `radius2` must both be finite and strictly positive"));
    }
    let mesh = mesh_to_wcs(&ucs, tessellate_torus(center, radius1, radius2, TORUS_PATH_SEGMENTS, TORUS_TUBE_SEGMENTS));
    if !mesh.is_valid() {
        return Err(bad("torus", "the tilted torus produced an invalid mesh"));
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- PYRAMID ----------------

/// Phase 3's seventh solid primitive: AutoCAD's own PYRAMID (base centre, number of `sides`
/// 3-32, `baseRadius`, `height`, optional `topRadius` for a frustum). Same JSON-only, WCS-
/// coordinates, no-prompt-sequence shape as `cylinder`/`sphere`/`wedge`/`cone`/`torus`; it does
/// not participate in `union`/`intersect`/`subtract`'s box-only CSG path either (disclosed, out
/// of scope, same as the other non-box primitives). The Edge-length base-definition input mode
/// and an explicit base rotation are out of scope this slice (disclosed in `Pyramid3d`'s own
/// doc comment); `baseRadius`/`topRadius` default to AutoCAD's own real default for this
/// prompt — inscribed (apothem) — unless `circumscribed` is given as `true`.
fn run_pyramid(s: &mut Session, p: &Value) -> Result<Value> {
    let base = vec3_param(p, "base").ok_or_else(|| bad("pyramid", "`base` ([x, y, z]) is required"))?;
    let sides = p.get("sides").and_then(Value::as_u64).ok_or_else(|| bad("pyramid", "`sides` (integer, 3-32) is required"))?;
    let sides = u32::try_from(sides).map_err(|_| bad("pyramid", "`sides` must fit in a 32-bit integer"))?;
    let base_radius = p.get("baseRadius").and_then(Value::as_f64).ok_or_else(|| bad("pyramid", "`baseRadius` (number) is required"))?;
    let height = p.get("height").and_then(Value::as_f64).ok_or_else(|| bad("pyramid", "`height` (number) is required"))?;
    let top_radius = p.get("topRadius").and_then(Value::as_f64).unwrap_or(0.0);
    let circumscribed = p.get("circumscribed").and_then(Value::as_bool).unwrap_or(false);
    // `base` is given in the session's current UCS, same convention as `box`/`cylinder`/
    // `sphere`/`cone`/`torus`. For World or any axis-aligned UCS, neither radius is ever
    // negative in either frame and the base polygon's own orientation is fixed (no rotation
    // parameter in this slice), so — like `cylinder`/`sphere`/`cone`/`torus` — only the base
    // point needs repositioning, not any sign handling; this path is byte-identical to before
    // this change. A genuinely tilted UCS must tilt the base polygon's own plane (and the apex
    // direction) along with the UCS's local XY/Z (a real AutoCAD PYRAMID's base always lies in
    // the current UCS's XY plane, apex along its local +Z, at creation time) — `Pyramid3d` has
    // no orientation field of its own (disclosed at the top of this file), so this is
    // represented the same way `run_cylinder`/`run_cone`'s tilted path is: tessellate in local
    // coordinates, then carry every vertex into WCS via `mesh_to_wcs`.
    let ucs = s.state()?.ucs.current.clone();
    if ucs_is_world_or_axis_aligned(&ucs) {
        let base = ucs_aware_point(s, "pyramid", base)?;
        let py = Pyramid3d { base_center: base, sides, base_radius, circumscribed, height, top_radius };
        if !py.is_valid() {
            return Err(bad(
                "pyramid",
                "`sides` must be an integer from 3 to 32, `baseRadius` and `height` must both be \
                 finite and strictly positive, and `topRadius` (if given) must be finite and \
                 non-negative",
            ));
        }
        let handle = s.add_entity(EntityKind::Pyramid3d(py))?;
        return Ok(json!({ "handle": handle.hex() }));
    }
    // Build (and validate) the local pyramid exactly as the World/axis-aligned branch above
    // does, just with a local (not yet UCS-transformed) base centre, then reuse its own
    // `base_vertex_radius`/`top_vertex_radius` (the inscribed-to-circumscribed conversion) —
    // the same values `mesh_of`'s own `EntityKind::Pyramid3d` arm already feeds to
    // `tessellate_pyramid` for the World case — to tessellate in local coordinates.
    let py = Pyramid3d { base_center: base, sides, base_radius, circumscribed, height, top_radius };
    if !py.is_valid() {
        return Err(bad(
            "pyramid",
            "`sides` must be an integer from 3 to 32, `baseRadius` and `height` must both be \
             finite and strictly positive, and `topRadius` (if given) must be finite and \
             non-negative",
        ));
    }
    let mesh = mesh_to_wcs(&ucs, tessellate_pyramid(py.base_center, py.sides, py.base_vertex_radius(), py.top_vertex_radius(), py.height));
    if !mesh.is_valid() {
        return Err(bad("pyramid", "the tilted pyramid produced an invalid mesh"));
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- POLYSOLID ----------------

/// Phase 3's eighth solid primitive: AutoCAD's own POLYSOLID (a path of 2+ points, `height`,
/// `width`, an optional `justify` and an optional `closed`). Unlike every other primitive in
/// this file, its defining geometry is itself a *list* of points rather than a single centre —
/// each is read in the session's current UCS's local frame first; for World or any axis-aligned
/// UCS they are then transformed individually via [`ucs_aware_point`], the same point-level
/// UCS-awareness every other non-box primitive already uses (`cylinder`/`sphere`/`cone`/
/// `torus`/`pyramid`'s own base point) — no axis-flip sign handling is ever needed for a point
/// list the way `box`/`wedge`'s own extent is, since each point is independently transformed.
/// This path is byte-identical to before this change.
///
/// A genuinely tilted UCS instead builds the *entire* `Polysolid3d` in local coordinates (its
/// path points, its single elevation plane, everything [`Polysolid3d::is_valid`] checks) exactly
/// as the axis-aligned branch does, just without transforming any point first — the wall is
/// still perfectly planar there, where it was always defined — then tessellates it once via the
/// existing, already-exact [`tessellate_polysolid`] (the same function `mesh_of`'s own
/// `EntityKind::Polysolid3d` arm already calls for the World case) and only *afterwards* carries
/// every resulting mesh vertex into WCS via [`mesh_to_wcs`]. This sidesteps the "a rotated
/// path's points no longer share one WCS Z" problem a naive per-point transform followed by
/// reusing `Polysolid3d`'s own flat-elevation representation would hit — the rotation happens
/// after triangulation, not before, the same order `run_box`/`run_cylinder`/`run_cone`'s own
/// tilted paths already use. Same JSON-only, no-prompt-sequence shape as the other non-box
/// primitives; it does not participate in `union`/`intersect`/`subtract`'s box-only CSG path
/// either (disclosed, out of scope, same as the others). Curved (Arc) segments and the
/// Object-conversion input mode are out of scope this slice (disclosed in `Polysolid3d`'s own
/// doc comment).
fn run_polysolid(s: &mut Session, p: &Value) -> Result<Value> {
    let pts = p.get("points").and_then(Value::as_array).ok_or_else(|| bad("polysolid", "`points` (array of [x,y,z], 2+) is required"))?;
    if pts.len() < 2 {
        return Err(bad("polysolid", "`points` needs at least 2 entries"));
    }
    const MAX_POLYSOLID_INPUT_POINTS: usize = 100_000;
    if pts.len() > MAX_POLYSOLID_INPUT_POINTS {
        return Err(bad("polysolid", format!("too many points ({} > {MAX_POLYSOLID_INPUT_POINTS})", pts.len())));
    }
    let height = p.get("height").and_then(Value::as_f64).ok_or_else(|| bad("polysolid", "`height` (number) is required"))?;
    let width = p.get("width").and_then(Value::as_f64).ok_or_else(|| bad("polysolid", "`width` (number) is required"))?;
    let justify = match p.get("justify").and_then(Value::as_str) {
        None | Some("center") => PolysolidJustify::Center,
        Some("left") => PolysolidJustify::Left,
        Some("right") => PolysolidJustify::Right,
        Some(other) => return Err(bad("polysolid", format!("`justify` must be \"left\", \"center\" or \"right\", got `{other}`"))),
    };
    let closed = p.get("closed").and_then(Value::as_bool).unwrap_or(false);
    // Each point is parsed into the session's current UCS's local frame first (no transform
    // yet) — shared by both branches below, same convention as `cylinder`/`sphere`/`cone`/
    // `torus`/`pyramid`'s own base point.
    let mut local_points = Vec::with_capacity(pts.len());
    for (i, v) in pts.iter().enumerate() {
        let x = v.as_array().and_then(|a| a.first()).and_then(Value::as_f64);
        let y = v.as_array().and_then(|a| a.get(1)).and_then(Value::as_f64);
        let z = v.as_array().and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0);
        let (Some(x), Some(y)) = (x, y) else { return Err(bad("polysolid", format!("`points[{i}]` must be [x, y] or [x, y, z]"))) };
        let local = Vec3::new(x, y, z);
        if !local.is_finite() {
            return Err(bad("polysolid", format!("`points[{i}]` must be finite")));
        }
        local_points.push(local);
    }
    let ucs = s.state()?.ucs.current.clone();
    if ucs_is_world_or_axis_aligned(&ucs) {
        let mut wcs_points = Vec::with_capacity(local_points.len());
        for local in &local_points {
            wcs_points.push(ucs_aware_point(s, "polysolid", *local)?);
        }
        // A polysolid is always planar in this slice (see `Polysolid3d`'s own doc comment): the
        // first point's own Z becomes the single shared elevation plane, matching real AutoCAD's
        // own LWPOLYLINE-backed POLYSOLID representation (which this is written as — see
        // `dxf_polysolid3d`'s own doc comment).
        let elevation = wcs_points.first().map(|pt: &Vec3| pt.z).unwrap_or(0.0);
        let points = wcs_points.iter().map(|p| p.xy()).collect();
        let ps = Polysolid3d { points, elevation, height, width, justify, closed };
        if !ps.is_valid() {
            return Err(bad(
                "polysolid",
                "`height` and `width` must both be finite and strictly positive, `points` must have \
                 2-100000 finite entries, and no two consecutive points (including the closing \
                 segment when `closed`) may coincide",
            ));
        }
        let handle = s.add_entity(EntityKind::Polysolid3d(ps))?;
        return Ok(json!({ "handle": handle.hex() }));
    }
    // Genuinely tilted UCS: the same elevation/point-list construction as above, just kept in
    // local coordinates instead of transformed into WCS first (see this function's own doc
    // comment for why).
    let local_elevation = local_points.first().map(|pt: &Vec3| pt.z).unwrap_or(0.0);
    let local_xy = local_points.iter().map(|p| p.xy()).collect();
    let local_ps = Polysolid3d { points: local_xy, elevation: local_elevation, height, width, justify, closed };
    if !local_ps.is_valid() {
        return Err(bad(
            "polysolid",
            "`height` and `width` must both be finite and strictly positive, `points` must have \
             2-100000 finite entries, and no two consecutive points (including the closing \
             segment when `closed`) may coincide",
        ));
    }
    let mesh = tessellate_polysolid(&local_ps)
        .ok_or_else(|| bad("polysolid", "the tilted polysolid's footprint could not be tessellated (degenerate or self-intersecting path)"))?;
    let mesh = mesh_to_wcs(&ucs, mesh);
    if !mesh.is_valid() {
        return Err(bad("polysolid", "the tilted polysolid produced an invalid mesh"));
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- UNION (box path; dispatched from `cmd::inquiry::regions::run_union`) ----------------

/// A target's boxes (a lone `Box3d` is one box; a `BoxUnion` contributes its own source boxes),
/// or `None` when it is neither (a clear, named error at the call site, not a silent skip).
fn boxes_of(k: &EntityKind) -> Option<Vec<Box3d>> {
    match k {
        EntityKind::Box3d(b) => Some(vec![b.clone()]),
        EntityKind::BoxUnion(u) => Some(u.boxes.clone()),
        _ => None,
    }
}

/// True when `hs` contains at least one Box3d/BoxUnion — `cmd::inquiry::regions::run_union`'s
/// signal to dispatch here instead of its own region-only path.
pub(crate) fn any_box(s: &Session, hs: &[Handle]) -> bool {
    let Ok(d) = s.doc() else { return false };
    hs.iter().any(|h| d.entity(*h).is_some_and(|e| boxes_of(&e.kind).is_some()))
}

pub(crate) fn run_box_union(s: &mut Session, hs: &[Handle]) -> Result<Value> {
    if hs.len() < 2 {
        return Err(bad("union", "`union` needs at least 2 objects (Box3d or BoxUnion)"));
    }
    let d = s.doc()?;
    let mut boxes = Vec::new();
    for h in hs {
        let e = d.entity(*h).ok_or_else(|| bad("union", format!("no such object `{}`", h.hex())))?;
        let bs = boxes_of(&e.kind).ok_or_else(|| bad("union", "every object to union must be a Box3d or BoxUnion"))?;
        boxes.extend(bs);
    }
    // MAX_UNION_BOXES-sized cap against a hostile/huge selection, matching the DXF writer's own
    // bound — never panics or allocates unbounded memory from input size alone.
    const MAX_UNION_BOXES: usize = 1_000;
    if boxes.len() > MAX_UNION_BOXES {
        return Err(bad("union", format!("too many boxes to union ({} > {MAX_UNION_BOXES})", boxes.len())));
    }
    let union = BoxUnion { boxes };
    let bounds = union.bounds().ok_or_else(|| EngineError::Other("union produced no geometry".into()))?;
    let volume = union.volume();
    let dm = s.doc_mut()?;
    for h in hs {
        dm.remove_entity(*h);
    }
    let handle = s.add_entity(EntityKind::BoxUnion(union))?;
    Ok(
        json!({ "handle": handle.hex(), "boundsCorner": [bounds.corner.x, bounds.corner.y, bounds.corner.z], "boundsSize": [bounds.size.x, bounds.size.y, bounds.size.z], "volume": volume }),
    )
}

// ---------------- INTERSECT (box path; dispatched from `cmd::inquiry::regions::run_intersect`) ----------------

/// Most boxes a single INTERSECT may ever produce (pairwise distribution over `BoxUnion`
/// members can multiply, not just add, box counts) — a hostile/huge selection refuses cleanly
/// instead of allocating unbounded memory.
const MAX_INTERSECT_BOXES: usize = 1_000;

/// `handles[0] ∩ handles[1] ∩ … ∩ handles[n-1]`, exact for axis-aligned boxes. Each target
/// contributes its own *region* (a lone box, or a `BoxUnion`'s full member list understood as
/// their union); the N-way intersection is formed by repeatedly distributing
/// `Box3d::intersection` over every pair of surviving box from the running result and the next
/// target's boxes — `A ∩ (B1 ∪ B2) = (A∩B1) ∪ (A∩B2)` — so a `BoxUnion` input is handled
/// correctly, not flattened into a meaningless box soup.
pub(crate) fn run_box_intersect(s: &mut Session, hs: &[Handle]) -> Result<Value> {
    if hs.len() < 2 {
        return Err(bad("intersect", "`intersect` needs at least 2 objects (Box3d or BoxUnion)"));
    }
    let d = s.doc()?;
    let mut groups: Vec<Vec<Box3d>> = Vec::with_capacity(hs.len());
    for h in hs {
        let e = d.entity(*h).ok_or_else(|| bad("intersect", format!("no such object `{}`", h.hex())))?;
        let bs = boxes_of(&e.kind).ok_or_else(|| bad("intersect", "every object to intersect must be a Box3d or BoxUnion"))?;
        groups.push(bs);
    }
    let mut groups = groups.into_iter();
    // `hs.len() >= 2` was checked above, so `groups` has at least 2 entries and this never fires.
    let Some(mut result) = groups.next() else { return Err(bad("intersect", "`intersect` needs at least 2 objects (Box3d or BoxUnion)")) };
    for g in groups {
        if result.is_empty() {
            break; // already empty: no overlap can ever reappear from further distribution.
        }
        let mut next = Vec::new();
        for a in &result {
            for b in &g {
                if let Some(ix) = a.intersection(b) {
                    next.push(ix);
                }
            }
            if next.len() > MAX_INTERSECT_BOXES {
                return Err(bad("intersect", format!("too many boxes to intersect ({} > {MAX_INTERSECT_BOXES})", next.len())));
            }
        }
        result = next;
    }
    let dm = s.doc_mut()?;
    for h in hs {
        dm.remove_entity(*h);
    }
    if result.is_empty() {
        return Ok(json!({ "handle": Value::Null, "message": "The result is empty: the boxes don't overlap and were erased." }));
    }
    if result.len() == 1 {
        let b = result.remove(0);
        let volume = b.size.x * b.size.y * b.size.z;
        let (corner, size) = (b.corner, b.size);
        let handle = s.add_entity(EntityKind::Box3d(b))?;
        return Ok(
            json!({ "handle": handle.hex(), "boundsCorner": [corner.x, corner.y, corner.z], "boundsSize": [size.x, size.y, size.z], "volume": volume }),
        );
    }
    let union = BoxUnion { boxes: result };
    let bounds = union.bounds().ok_or_else(|| EngineError::Other("intersect produced no geometry".into()))?;
    let volume = union.volume();
    let handle = s.add_entity(EntityKind::BoxUnion(union))?;
    Ok(
        json!({ "handle": handle.hex(), "boundsCorner": [bounds.corner.x, bounds.corner.y, bounds.corner.z], "boundsSize": [bounds.size.x, bounds.size.y, bounds.size.z], "volume": volume }),
    )
}

// ---------------- SUBTRACT (box path; dispatched from `cmd::inquiry::regions::run_subtract`) ----------------

/// Most fragments a single SUBTRACT may ever keep: each subtrahend can split every surviving
/// fragment into up to 6 pieces, so N subtrahends can multiply the count by up to 6^N — a
/// hostile/huge selection refuses cleanly instead of growing unbounded memory.
const MAX_SPLIT_PIECES: usize = 10_000;

/// `m \ s`: the exact axis-aligned remainder of box `m` after removing its overlap with box `s`.
///
/// A box minus a box is not generally a single box (think of punching a hole through the middle
/// of a face), so when the two overlap this slices `m` into up to 6 axis-aligned slabs around
/// the overlap region `ov = m ∩ s`, a standard, exact box-difference decomposition:
///
/// - 2 "outer" slabs spanning `m`'s full Y/Z extent, to the left/right of `ov` on X;
/// - 2 "middle" slabs spanning `ov`'s X range and `m`'s full Z extent, below/above `ov` on Y;
/// - 2 "inner" slabs spanning `ov`'s X and Y range, below/above `ov` on Z.
///
/// Every point of `m` outside `ov` falls in exactly one slab (whichever axis first takes it
/// outside `ov`'s range, checked X then Y then Z), so the slabs exactly tile `m \ ov` with no
/// overlap and no gap; summing their volumes algebraically telescopes to
/// `volume(m) - volume(ov)` for any interval lengths, not just the test cases checked here.
/// Degenerate (zero-width) slabs — e.g. when `s` fully contains `m` on some axis — are dropped
/// via [`Box3d::is_valid`], so a fully-contained `m` correctly yields no pieces at all.
fn subtract_box(m: &Box3d, s: &Box3d) -> Vec<Box3d> {
    let Some(ov) = m.intersection(s) else { return vec![m.clone()] };
    let (mc, mm) = (m.corner, m.max_corner());
    let (oc, om) = (ov.corner, ov.max_corner());
    let mut pieces = vec![
        // X- slab: full Y/Z extent of `m`, X from `m`'s low face to the overlap's low face.
        Box3d { corner: mc, size: Vec3::new(oc.x - mc.x, mm.y - mc.y, mm.z - mc.z) },
        // X+ slab: full Y/Z extent of `m`, X from the overlap's high face to `m`'s high face.
        Box3d { corner: Vec3::new(om.x, mc.y, mc.z), size: Vec3::new(mm.x - om.x, mm.y - mc.y, mm.z - mc.z) },
        // Y- slab: overlap's X range, full Z extent of `m`, Y below the overlap.
        Box3d { corner: Vec3::new(oc.x, mc.y, mc.z), size: Vec3::new(om.x - oc.x, oc.y - mc.y, mm.z - mc.z) },
        // Y+ slab: overlap's X range, full Z extent of `m`, Y above the overlap.
        Box3d { corner: Vec3::new(oc.x, om.y, mc.z), size: Vec3::new(om.x - oc.x, mm.y - om.y, mm.z - mc.z) },
        // Z- slab: overlap's X and Y range, Z below the overlap.
        Box3d { corner: Vec3::new(oc.x, oc.y, mc.z), size: Vec3::new(om.x - oc.x, om.y - oc.y, oc.z - mc.z) },
        // Z+ slab: overlap's X and Y range, Z above the overlap.
        Box3d { corner: Vec3::new(oc.x, oc.y, om.z), size: Vec3::new(om.x - oc.x, om.y - oc.y, mm.z - om.z) },
    ];
    pieces.retain(Box3d::is_valid);
    pieces
}

/// `from` minus `remove`, exact for axis-aligned boxes: each target contributes its own box list
/// (as [`run_box_intersect`] does), every minuend box is split by [`subtract_box`] against every
/// subtrahend box in turn (each subtrahend re-splits every fragment surviving so far), and the
/// union of whatever fragments remain is the result. Fragments produced by splitting the *same*
/// minuend are always mutually disjoint by construction (the slabs above tile without overlap);
/// fragments from *different* original minuends can still overlap if the `from` selection itself
/// had overlapping boxes, in which case the result `BoxUnion`'s `volume()` inherits that type's
/// own disclosed 3+-overlap limitation — unchanged behaviour, not a new one introduced here.
pub(crate) fn run_box_subtract(s: &mut Session, from: &[Handle], remove: &[Handle]) -> Result<Value> {
    let d = s.doc()?;
    let mut minuends = Vec::new();
    for h in from {
        let e = d.entity(*h).ok_or_else(|| bad("subtract", format!("no such object `{}`", h.hex())))?;
        let bs = boxes_of(&e.kind).ok_or_else(|| bad("subtract", "every object to subtract from must be a Box3d or BoxUnion"))?;
        minuends.extend(bs);
    }
    if minuends.is_empty() {
        return Err(bad("subtract", "`subtract` needs at least one Box3d/BoxUnion to subtract from"));
    }
    let mut subtrahends = Vec::new();
    for h in remove {
        let e = d.entity(*h).ok_or_else(|| bad("subtract", format!("no such object `{}`", h.hex())))?;
        let bs = boxes_of(&e.kind).ok_or_else(|| bad("subtract", "every object to subtract must be a Box3d or BoxUnion"))?;
        subtrahends.extend(bs);
    }
    let mut result = minuends;
    for sub in &subtrahends {
        let mut next = Vec::with_capacity(result.len());
        for m in &result {
            next.extend(subtract_box(m, sub));
            if next.len() > MAX_SPLIT_PIECES {
                return Err(bad("subtract", format!("too many fragments from box subtraction (> {MAX_SPLIT_PIECES})")));
            }
        }
        result = next;
    }
    let dm = s.doc_mut()?;
    for h in from.iter().chain(remove) {
        dm.remove_entity(*h);
    }
    if result.is_empty() {
        return Ok(json!({ "handle": Value::Null, "message": "The result is empty: the boxes were erased." }));
    }
    if result.len() == 1 {
        let b = result.remove(0);
        let volume = b.size.x * b.size.y * b.size.z;
        let (corner, size) = (b.corner, b.size);
        let handle = s.add_entity(EntityKind::Box3d(b))?;
        return Ok(
            json!({ "handle": handle.hex(), "boundsCorner": [corner.x, corner.y, corner.z], "boundsSize": [size.x, size.y, size.z], "volume": volume }),
        );
    }
    let union = BoxUnion { boxes: result };
    let bounds = union.bounds().ok_or_else(|| EngineError::Other("subtract produced no geometry".into()))?;
    let volume = union.volume();
    let handle = s.add_entity(EntityKind::BoxUnion(union))?;
    Ok(
        json!({ "handle": handle.hex(), "boundsCorner": [bounds.corner.x, bounds.corner.y, bounds.corner.z], "boundsSize": [bounds.size.x, bounds.size.y, bounds.size.z], "volume": volume }),
    )
}

// ---------------- MESH BOOLEAN (cylinder/box/mesh path; dispatched from `cmd::inquiry::regions`) ----------------
//
// A new, additive dispatch path: `union`/`intersect`/`subtract` route here instead of the
// box-only AABB path above whenever at least one selected operand is a `Cylinder3d`/`Mesh3d`
// (see `any_mesh_op`'s own doc comment for the exact trigger and why it can never fire for a
// selection the box-only path already handles). This tessellates every operand into a
// `cadcraft_geom::TriMesh` (box: exact; cylinder: an approximate N-gon, see
// `cadcraft_geom::tessellate_cylinder`'s own doc comment) and runs the in-house BSP-tree mesh
// boolean (`cadcraft_geom::mesh_boolean`, Naylor/Thibault/Doran 1990), producing a single
// `EntityKind::Mesh3d` result. See `docs/phase3-boolean-ops-research.md` for the research this
// implements and its disclosed scope/limitations (approximate volumes, no exact curved BREP).

/// Most operands a single mesh boolean call will tessellate/combine at once — a hostile/huge
/// selection refuses cleanly (named error) rather than doing unbounded BSP work.
const MAX_MESH_OPERANDS: usize = 64;

/// Most points a single [`Polysolid3d`] footprint will ever triangulate — bounding
/// [`cadcraft_geom::tessellate_polygon_prism`]'s own `O(n^3)`-worst-case ear-clipping against a
/// hostile/huge path (`Polysolid3d::is_valid` already allows up to `MAX_POLYSOLID_VERTICES` =
/// 100,000 points; this slice's mesh boolean cannot triangulate a loop anywhere near that
/// cheaply, so it is refused — named, not a panic or a multi-minute hang — well before that).
/// Kept at exactly [`cadcraft_geom::MAX_POLYGON_PRISM_VERTICES`] (the outline for an open path
/// doubles the point count — left edge out, right edge back — so this is the budget for the
/// *path*, not the outline).
const MAX_POLYSOLID_TESS_SEGMENTS: usize = cadcraft_geom::MAX_POLYGON_PRISM_VERTICES / 2;

/// Tessellates a [`Polysolid3d`] as a single exact extruded polygon prism, reusing
/// `Polysolid3d::footprint_polygon`'s own already-established plan-view outline — for an open
/// path the full ribbon outline (left edge out, right edge back), for a closed path the single
/// outer loop (the same disclosed "outer silhouette only, inner hole omitted" simplification
/// that type's own doc comment already discloses, not a new one introduced here) — extruded via
/// [`cadcraft_geom::tessellate_polygon_prism`]'s ear-clipping. This crate-layering split (the
/// *outline* comes from `cadcraft_doc::Polysolid3d`, L1; the *triangulation/extrusion* lives in
/// `cadcraft_geom`, L0, which cannot depend on `cadcraft_doc`) is the same reason
/// [`cadcraft_geom::tessellate_quad_prism`]'s own doc comment gives for its own generic shape.
///
/// A single polygon-prism tessellation (rather than one quad-prism per straight segment,
/// unioned together) was chosen deliberately: unioning adjacent per-segment quad-prisms
/// through the BSP path makes every path joint a *fully coincident coplanar face* shared by two
/// separate operand meshes — exactly the adversarial case `cadcraft_geom::mesh_boolean`'s own
/// doc comment discloses BSP booleans can struggle with (confirmed empirically: it collapsed a
/// simple two-segment L-shaped polysolid to an empty mesh). Triangulating the whole footprint
/// once, as one mesh, never creates that cross-mesh-coplanar situation at all.
fn tessellate_polysolid(ps: &Polysolid3d) -> Option<Mesh3d> {
    if ps.points.len() > MAX_POLYSOLID_TESS_SEGMENTS {
        return None;
    }
    let outline = ps.footprint_polygon();
    tessellate_polygon_prism(&outline, ps.elevation, ps.elevation + ps.height)
}

/// This entity's boundary as a triangle mesh, or `None` when its kind has no mesh tessellation
/// at all (regions and every other non-solid kind — disclosed out of scope). `BoxUnion`
/// tessellates as the union of its own member boxes' meshes (through the same BSP path), so a
/// `BoxUnion` operand composes correctly rather than only using its first box.
fn mesh_of(k: &EntityKind) -> Option<Mesh3d> {
    match k {
        EntityKind::Box3d(b) => Some(tessellate_box(b.corner, b.size)),
        EntityKind::Cylinder3d(c) => Some(tessellate_cylinder(c.base_center, c.radius, c.height, CYLINDER_SEGMENTS)),
        EntityKind::Sphere3d(s) => Some(tessellate_sphere(s.center, s.radius, SPHERE_LON_SEGMENTS, SPHERE_LAT_SEGMENTS)),
        EntityKind::Cone3d(c) => Some(tessellate_cone(c.base_center, c.base_radius, c.height, c.top_radius, CONE_SEGMENTS)),
        EntityKind::Torus3d(t) => Some(tessellate_torus(t.center, t.radius1, t.radius2, TORUS_PATH_SEGMENTS, TORUS_TUBE_SEGMENTS)),
        EntityKind::Pyramid3d(p) => Some(tessellate_pyramid(p.base_center, p.sides, p.base_vertex_radius(), p.top_vertex_radius(), p.height)),
        EntityKind::Wedge3d(w) => Some(tessellate_wedge(w.corner, w.size)),
        EntityKind::Polysolid3d(ps) => tessellate_polysolid(ps),
        EntityKind::Mesh3d(m) => Some(m.clone()),
        EntityKind::BoxUnion(u) => {
            let mut it = u.boxes.iter().map(|b| tessellate_box(b.corner, b.size));
            let first = it.next()?;
            it.try_fold(first, |acc, next| mesh_union(&acc, &next))
        }
        _ => None,
    }
}

/// True when `hs` contains at least one entity whose boundary this mesh path knows how to
/// tessellate (every solid kind except the exact-AABB-only `Box3d`/`BoxUnion`) — the signal
/// that distinguishes this mesh path from the box-only AABB path above. A selection of only
/// `Box3d`/`BoxUnion` never satisfies this (so the exact box-only path stays completely
/// untouched, byte-for-byte, for every selection it already handled); a selection mixing a
/// `Box3d` with any of these kinds, or containing any of them at all, routes here instead.
pub(crate) fn any_mesh_op(s: &Session, hs: &[Handle]) -> bool {
    let Ok(d) = s.doc() else { return false };
    hs.iter().any(|h| {
        d.entity(*h).is_some_and(|e| {
            matches!(
                e.kind,
                EntityKind::Cylinder3d(_)
                    | EntityKind::Mesh3d(_)
                    | EntityKind::Sphere3d(_)
                    | EntityKind::Cone3d(_)
                    | EntityKind::Torus3d(_)
                    | EntityKind::Pyramid3d(_)
                    | EntityKind::Wedge3d(_)
                    | EntityKind::Polysolid3d(_)
            )
        })
    })
}

fn mesh_err(cmd: &str) -> EngineError {
    bad(cmd, "the boolean result could not be computed reliably from this input (unsupported operand, or a degenerate/adversarial mesh)")
}

/// Every handle's mesh, erroring (named, not a panic) on an unsupported kind or an oversized
/// selection.
fn meshes_of(cmd: &str, s: &Session, hs: &[Handle]) -> Result<Vec<Mesh3d>> {
    if hs.len() > MAX_MESH_OPERANDS {
        return Err(bad(cmd, format!("too many objects for a mesh boolean ({} > {MAX_MESH_OPERANDS})", hs.len())));
    }
    let d = s.doc()?;
    hs.iter()
        .map(|h| {
            let e = d.entity(*h).ok_or_else(|| bad(cmd, format!("no such object `{}`", h.hex())))?;
            mesh_of(&e.kind).ok_or_else(|| {
                bad(cmd, "every object must be a Box3d, BoxUnion, Cylinder3d, Sphere3d, Cone3d, Torus3d, Pyramid3d, Wedge3d, Polysolid3d or Mesh3d for this mesh boolean")
            })
        })
        .collect()
}

fn mesh_result(s: &mut Session, erase: &[Handle], mesh: Mesh3d) -> Result<Value> {
    if !mesh.is_valid() {
        return Err(EngineError::Other("the mesh boolean produced an invalid result".into()));
    }
    let bounds = mesh.bounds();
    let volume = mesh.volume();
    let dm = s.doc_mut()?;
    for h in erase {
        dm.remove_entity(*h);
    }
    let handle = s.add_entity(EntityKind::Mesh3d(mesh))?;
    let (corner, size) = match bounds {
        Some((lo, hi)) => (json!([lo.x, lo.y, lo.z]), json!([hi.x - lo.x, hi.y - lo.y, hi.z - lo.z])),
        None => (Value::Null, Value::Null),
    };
    Ok(json!({ "handle": handle.hex(), "boundsCorner": corner, "boundsSize": size, "volume": volume }))
}

pub(crate) fn run_mesh_union(s: &mut Session, hs: &[Handle]) -> Result<Value> {
    if hs.len() < 2 {
        return Err(bad("union", "`union` needs at least 2 objects"));
    }
    let meshes = meshes_of("union", s, hs)?;
    let mut it = meshes.into_iter();
    // `hs.len() >= 2` guarantees at least 2 entries.
    let Some(first) = it.next() else { return Err(bad("union", "`union` needs at least 2 objects")) };
    let merged = it.try_fold(first, |acc, next| mesh_union(&acc, &next)).ok_or_else(|| mesh_err("union"))?;
    mesh_result(s, hs, merged)
}

pub(crate) fn run_mesh_intersect(s: &mut Session, hs: &[Handle]) -> Result<Value> {
    if hs.len() < 2 {
        return Err(bad("intersect", "`intersect` needs at least 2 objects"));
    }
    let meshes = meshes_of("intersect", s, hs)?;
    let mut it = meshes.into_iter();
    let Some(first) = it.next() else { return Err(bad("intersect", "`intersect` needs at least 2 objects")) };
    let merged = it.try_fold(first, |acc, next| mesh_intersect(&acc, &next)).ok_or_else(|| mesh_err("intersect"))?;
    mesh_result(s, hs, merged)
}

pub(crate) fn run_mesh_subtract(s: &mut Session, from: &[Handle], remove: &[Handle]) -> Result<Value> {
    if from.is_empty() {
        return Err(bad("subtract", "`subtract` needs at least one object to subtract from"));
    }
    let all: Vec<Handle> = from.iter().chain(remove).copied().collect();
    let minuends = meshes_of("subtract", s, from)?;
    let subtrahends = meshes_of("subtract", s, remove)?;
    let mut it = minuends.into_iter();
    let Some(first) = it.next() else { return Err(bad("subtract", "`subtract` needs at least one object to subtract from")) };
    let base = it.try_fold(first, |acc, next| mesh_union(&acc, &next)).ok_or_else(|| mesh_err("subtract"))?;
    let result = subtrahends.into_iter().try_fold(base, |acc, next| mesh_subtract(&acc, &next)).ok_or_else(|| mesh_err("subtract"))?;
    mesh_result(s, &all, result)
}
