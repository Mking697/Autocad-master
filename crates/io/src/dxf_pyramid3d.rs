//! Pyramids in DXF. A real `3DSOLID` holds ACIS modeler data, which no public specification
//! describes in enough detail to reproduce clean-room (see `dxf_box3d`'s own doc comment), so
//! CADCraft writes its own simplified `Pyramid3d` primitive the same way it already writes
//! `Cylinder3d`/`Cone3d`/`Torus3d` (as a plain entity every DXF reader understands) — but unlike
//! those circular primitives, a pyramid's true plan-view footprint is its own N-sided base
//! polygon, not a circle, so it is written as a closed `LWPOLYLINE` tracing the *exact* base
//! polygon (`Pyramid3d::base_polygon`, at the real base vertex radius) rather than an
//! approximating circle, carrying CADCRAFT xdata with the exact centre, sides, base radius,
//! `circumscribed` flag, height and top radius. Reading our own file rebuilds the value from
//! that xdata and drops the plain polygon; an `LWPOLYLINE` without the marker is read as an
//! ordinary `LwPolyline` (or tried next as the region CADCraft itself may have written, by the
//! caller's own cascading fallback — see `dxf_read::lwpolyline`).

use cadcraft_doc::{EntityKind, LwPolyline, Pyramid3d};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

use crate::dxf_ext::{APP, xdata};

/// A standalone pyramid's `LWPOLYLINE` groups (after the common entity groups): the base
/// polygon's own vertex count/flags/geometry, then the CADCRAFT xdata marker carrying the exact
/// primitive.
pub(crate) fn tags(p: &Pyramid3d) -> Vec<Tag> {
    let verts = p.base_polygon();
    let mut t = vec![Tag::i(90, verts.len() as i64), Tag::i(70, 1)];
    if p.base_center.z != 0.0 {
        t.push(Tag::f(38, p.base_center.z));
    }
    for v in &verts {
        t.push(Tag::f(10, v.x));
        t.push(Tag::f(20, v.y));
    }
    t.extend([
        Tag::s(1001, APP),
        Tag::s(1000, "PYRAMID3D"),
        Tag::s(1002, "{"),
        Tag::f(1010, p.base_center.x),
        Tag::f(1020, p.base_center.y),
        Tag::f(1030, p.base_center.z),
        Tag::i(1070, i64::from(p.sides)),
        Tag::i(1071, i64::from(p.circumscribed)),
        Tag::f(1040, p.base_radius),
        Tag::f(1041, p.height),
        Tag::f(1042, p.top_radius),
        Tag::s(1002, "}"),
    ]);
    t
}

/// What a closed `LWPOLYLINE` read as `tags` (already parsed into the plain `fallback` polyline)
/// stands for: a pyramid's base polygon, or (returning the unchanged fallback, wrapped back up
/// as `EntityKind::LwPolyline`) something else — an ordinary foreign/plain polyline, or (tried
/// next by the caller) a region CADCraft itself wrote. Malformed/incomplete xdata falls back to
/// the plain polyline rather than dropping the entity. A missing `1042` (top radius) defaults to
/// `0.0` (a true pyramid), matching `Pyramid3d::top_radius`'s own serde default, so older files
/// written before this field existed still read back correctly; a missing `1071`
/// (circumscribed) defaults to `0` (inscribed), matching `Pyramid3d::circumscribed`'s own serde
/// default and real AutoCAD's own default for this radius convention.
pub(crate) fn from_polyline(tags: &[Tag], fallback: LwPolyline) -> EntityKind {
    let x = xdata(tags, APP);
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "PYRAMID3D") {
        return EntityKind::LwPolyline(fallback);
    }
    let g = |code: i32| x.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite());
    let gi = |code: i32| x.iter().find(|t| t.code == code).map(Tag::i64);
    let (Some(cx), Some(cy), Some(cz), Some(sides), Some(base_radius), Some(height)) = (g(1010), g(1020), g(1030), gi(1070), g(1040), g(1041)) else {
        return EntityKind::LwPolyline(fallback);
    };
    let Ok(sides) = u32::try_from(sides) else { return EntityKind::LwPolyline(fallback) };
    let circumscribed = gi(1071).unwrap_or(0) != 0;
    let top_radius = g(1042).unwrap_or(0.0);
    let p = Pyramid3d { base_center: Vec3::new(cx, cy, cz), sides, base_radius, circumscribed, height, top_radius };
    if p.is_valid() { EntityKind::Pyramid3d(p) } else { EntityKind::LwPolyline(fallback) }
}
