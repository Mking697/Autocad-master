//! Cones/frustums in DXF. A real `3DSOLID` holds ACIS modeler data, which no public
//! specification describes in enough detail to reproduce clean-room (see `dxf_box3d`'s own doc
//! comment), so CADCraft writes its own simplified `Cone3d` primitive the same way it already
//! writes `Cylinder3d` (as a plain entity every DXF reader understands): a `CIRCLE` at the
//! cone's base elevation, with the base centre and base radius exactly matching the real base
//! footprint, carrying CADCRAFT xdata with the exact base centre, base radius, height and top
//! radius. Reading our own file rebuilds the value from that xdata and drops the plain circle;
//! a `CIRCLE` without the marker is read as an ordinary `Circle` (or tried next as a
//! `Cylinder3d`/`Sphere3d` by the caller's own cascading fallback).

use cadcraft_doc::{Circle, Cone3d, EntityKind};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

use crate::dxf_ext::{APP, xdata};

/// A standalone cone/frustum's `CIRCLE` groups (after the common entity groups): the base
/// circle's geometry, then the CADCRAFT xdata marker carrying the exact primitive.
pub(crate) fn tags(c: &Cone3d) -> Vec<Tag> {
    vec![
        Tag::f(10, c.base_center.x),
        Tag::f(20, c.base_center.y),
        Tag::f(30, c.base_center.z),
        Tag::f(40, c.base_radius),
        Tag::s(1001, APP),
        Tag::s(1000, "CONE3D"),
        Tag::s(1002, "{"),
        Tag::f(1010, c.base_center.x),
        Tag::f(1020, c.base_center.y),
        Tag::f(1030, c.base_center.z),
        Tag::f(1040, c.base_radius),
        Tag::f(1041, c.height),
        Tag::f(1042, c.top_radius),
        Tag::s(1002, "}"),
    ]
}

/// What a `CIRCLE` read as `tags` (already parsed into the plain `fallback` circle) stands for:
/// a cone/frustum's base footprint, or (returning the unchanged fallback) something else — an
/// ordinary foreign circle, a `Cylinder3d`, or a `Sphere3d`'s equator, all tried by the caller's
/// own cascading fallback. Malformed/incomplete xdata falls back to the plain circle rather
/// than dropping the entity. A missing `1042` (top radius) defaults to `0.0` (a true cone),
/// matching `Cone3d::top_radius`'s own serde default, so older files written before this field
/// existed still read back correctly.
pub(crate) fn from_circle(tags: &[Tag], fallback: Circle) -> EntityKind {
    let x = xdata(tags, APP);
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "CONE3D") {
        return EntityKind::Circle(fallback);
    }
    let g = |code: i32| x.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite());
    let (Some(cx), Some(cy), Some(cz), Some(base_radius), Some(height)) = (g(1010), g(1020), g(1030), g(1040), g(1041)) else {
        return EntityKind::Circle(fallback);
    };
    let top_radius = g(1042).unwrap_or(0.0);
    let c = Cone3d { base_center: Vec3::new(cx, cy, cz), base_radius, height, top_radius };
    if c.is_valid() { EntityKind::Cone3d(c) } else { EntityKind::Circle(fallback) }
}
