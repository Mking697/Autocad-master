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
//! Scope, disclosed up front rather than silently assumed:
//! - `ucs` is in-session only (see `crate::ucs`'s own doc comment) — not yet written to or read
//!   from DXF/DWG.
//! - `box` always creates an axis-aligned [`cadcraft_doc::Box3d`] in WCS coordinates; the
//!   current UCS does not yet rotate it (a real UCS-aligned box needs a 3D-rotated entity kind,
//!   which this slice's `Box3d` deliberately doesn't carry — axis-aligned only, see its own doc
//!   comment). `at`/`corner2` are read as plain `[x, y, z]` world coordinates.
//! - `cylinder` always creates an upright, axis-aligned [`cadcraft_doc::Cylinder3d`] (base centre,
//!   radius, height along +Z) — AutoCAD's simplest CYLINDER case; no elliptical or tilted
//!   cylinder yet, same WCS-only, UCS-unaware scope as `box`.
//! - `sphere` creates a [`cadcraft_doc::Sphere3d`] (centre, radius); it has no orientation to
//!   begin with, so the UCS question doesn't apply to it.
//! - `union`'s box path only accepts [`cadcraft_doc::Box3d`]/[`cadcraft_doc::BoxUnion`] sources
//!   (CADCraft's only solid kinds so far) and combines them by AABB-based CSG
//!   (`Box3d::intersection`, `BoxUnion::volume`'s inclusion-exclusion) — correct boolean
//!   containment/volume math for axis-aligned boxes, not a general BREP/NURBS kernel. Boolean
//!   ops involving `Cylinder3d`/`Sphere3d` are explicitly out of this slice's scope.

use cadcraft_doc::{Box3d, BoxUnion, Cylinder3d, EntityKind, Handle, Sphere3d};
use cadcraft_geom::Vec3;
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
    let x_axis = vec3_param(p, "xAxis").ok_or_else(|| bad("ucs", "`xAxis` ([dx, dy, dz]) is required"))?;
    let u = Ucs::from_origin_x(origin, x_axis).ok_or_else(|| bad("ucs", "`xAxis` must be a non-zero, finite direction"))?;
    s.state_mut()?.ucs.current = u.clone();
    if let Some(name) = p.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
        s.state_mut()?.ucs.named.insert(name.to_string(), u.clone());
    }
    Ok(ucs_json(&u))
}

// ---------------- BOX ----------------

fn run_box(s: &mut Session, p: &Value) -> Result<Value> {
    let corner = vec3_param(p, "corner").ok_or_else(|| bad("box", "`corner` ([x, y, z]) is required"))?;
    let size = if let Some(size) = vec3_param(p, "size") {
        size
    } else if let Some(c2) = vec3_param(p, "corner2") {
        Vec3::new(c2.x - corner.x, c2.y - corner.y, c2.z - corner.z)
    } else {
        return Err(bad("box", "`size` ([dx, dy, dz]) or `corner2` ([x, y, z]) is required"));
    };
    // `size` may be given as an opposite corner in any direction; re-anchor to the true minimum
    // corner with positive extents so `Box3d`'s own axis-aligned invariant always holds.
    let lo = Vec3::new(corner.x.min(corner.x + size.x), corner.y.min(corner.y + size.y), corner.z.min(corner.z + size.z));
    let b = Box3d { corner: lo, size: Vec3::new(size.x.abs(), size.y.abs(), size.z.abs()) };
    if !b.is_valid() {
        return Err(bad("box", "the box has zero or non-finite extent on at least one axis"));
    }
    let handle = s.add_entity(EntityKind::Box3d(b))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- CYLINDER ----------------

fn run_cylinder(s: &mut Session, p: &Value) -> Result<Value> {
    let base = vec3_param(p, "base").ok_or_else(|| bad("cylinder", "`base` ([x, y, z]) is required"))?;
    let radius = p.get("radius").and_then(Value::as_f64).ok_or_else(|| bad("cylinder", "`radius` (number) is required"))?;
    let height = p.get("height").and_then(Value::as_f64).ok_or_else(|| bad("cylinder", "`height` (number) is required"))?;
    let c = Cylinder3d { base_center: base, radius, height };
    if !c.is_valid() {
        return Err(bad("cylinder", "`radius` and `height` must both be finite and strictly positive"));
    }
    let handle = s.add_entity(EntityKind::Cylinder3d(c))?;
    Ok(json!({ "handle": handle.hex() }))
}

// ---------------- SPHERE ----------------

fn run_sphere(s: &mut Session, p: &Value) -> Result<Value> {
    let center = vec3_param(p, "center").ok_or_else(|| bad("sphere", "`center` ([x, y, z]) is required"))?;
    let radius = p.get("radius").and_then(Value::as_f64).ok_or_else(|| bad("sphere", "`radius` (number) is required"))?;
    let sph = Sphere3d { center, radius };
    if !sph.is_valid() {
        return Err(bad("sphere", "`radius` must be finite and strictly positive"));
    }
    let handle = s.add_entity(EntityKind::Sphere3d(sph))?;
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
