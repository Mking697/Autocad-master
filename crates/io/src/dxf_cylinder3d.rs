//! Cylinders in DXF. A real `3DSOLID` holds ACIS modeler data, which no public specification
//! describes in enough detail to reproduce clean-room (see `dxf_box3d`'s own doc comment), so
//! CADCraft writes its own simplified `Cylinder3d` primitive the same way it already writes
//! `Box3d` (as a plain entity every DXF reader understands): a `CIRCLE` at the cylinder's base
//! elevation, with the base centre and radius exactly matching the real footprint, carrying
//! CADCRAFT xdata with the exact base centre, radius and height. Reading our own file rebuilds
//! the value from that xdata and drops the plain circle; a `CIRCLE` without the marker is read
//! as an ordinary `Circle`.

use cadcraft_doc::{Circle, Cylinder3d, EntityKind};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

use crate::dxf_ext::{APP, xdata};

/// A standalone cylinder's `CIRCLE` groups (after the common entity groups): the base circle's
/// geometry, then the CADCRAFT xdata marker carrying the exact primitive.
pub(crate) fn tags(c: &Cylinder3d) -> Vec<Tag> {
    vec![
        Tag::f(10, c.base_center.x),
        Tag::f(20, c.base_center.y),
        Tag::f(30, c.base_center.z),
        Tag::f(40, c.radius),
        Tag::s(1001, APP),
        Tag::s(1000, "CYLINDER3D"),
        Tag::s(1002, "{"),
        Tag::f(1010, c.base_center.x),
        Tag::f(1020, c.base_center.y),
        Tag::f(1030, c.base_center.z),
        Tag::f(1040, c.radius),
        Tag::f(1041, c.height),
        Tag::s(1002, "}"),
    ]
}

/// What a `CIRCLE` read as `tags` (already parsed into the plain `fallback` circle) stands for:
/// a cylinder's base footprint, or (returning the unchanged fallback) an ordinary foreign
/// circle, or a circle without this marker that might still be a sphere's equator
/// (`dxf_sphere3d::from_circle` is tried next by the caller). Malformed/incomplete xdata falls
/// back to the plain circle rather than dropping the entity.
pub(crate) fn from_circle(tags: &[Tag], fallback: Circle) -> EntityKind {
    let x = xdata(tags, APP);
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "CYLINDER3D") {
        return EntityKind::Circle(fallback);
    }
    let g = |code: i32| x.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite());
    let (Some(cx), Some(cy), Some(cz), Some(radius), Some(height)) = (g(1010), g(1020), g(1030), g(1040), g(1041)) else {
        return EntityKind::Circle(fallback);
    };
    let c = Cylinder3d { base_center: Vec3::new(cx, cy, cz), radius, height };
    if c.is_valid() { EntityKind::Cylinder3d(c) } else { EntityKind::Circle(fallback) }
}
