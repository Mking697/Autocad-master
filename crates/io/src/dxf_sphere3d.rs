//! Spheres in DXF. A real `3DSOLID` holds ACIS modeler data (see `dxf_box3d`'s own doc comment
//! for why CADCraft can't reproduce it clean-room), so CADCraft writes its own simplified
//! `Sphere3d` primitive as a plain `CIRCLE` on the sphere's equator (its centre, at the
//! sphere's own centre, with the sphere's own radius: an honest great circle of the sphere, not
//! a fabricated approximation), carrying CADCRAFT xdata with the exact centre and radius.
//! Reading our own file rebuilds the value from that xdata and drops the plain circle; a
//! `CIRCLE` without the marker is read as an ordinary `Circle`.

use cadcraft_doc::{Circle, EntityKind, Sphere3d};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

use crate::dxf_ext::{APP, xdata};

/// A standalone sphere's `CIRCLE` groups (after the common entity groups): the equator circle's
/// geometry, then the CADCRAFT xdata marker carrying the exact primitive.
pub(crate) fn tags(s: &Sphere3d) -> Vec<Tag> {
    vec![
        Tag::f(10, s.center.x),
        Tag::f(20, s.center.y),
        Tag::f(30, s.center.z),
        Tag::f(40, s.radius),
        Tag::s(1001, APP),
        Tag::s(1000, "SPHERE3D"),
        Tag::s(1002, "{"),
        Tag::f(1010, s.center.x),
        Tag::f(1020, s.center.y),
        Tag::f(1030, s.center.z),
        Tag::f(1040, s.radius),
        Tag::s(1002, "}"),
    ]
}

/// What a `CIRCLE` read as `tags` (already parsed into the plain `fallback` circle) stands for:
/// a sphere's equator, or (returning the unchanged fallback) an ordinary foreign circle.
/// Malformed/incomplete xdata falls back to the plain circle rather than dropping the entity.
pub(crate) fn from_circle(tags: &[Tag], fallback: Circle) -> EntityKind {
    let x = xdata(tags, APP);
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "SPHERE3D") {
        return EntityKind::Circle(fallback);
    }
    let g = |code: i32| x.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite());
    let (Some(cx), Some(cy), Some(cz), Some(radius)) = (g(1010), g(1020), g(1030), g(1040)) else {
        return EntityKind::Circle(fallback);
    };
    let s = Sphere3d { center: Vec3::new(cx, cy, cz), radius };
    if s.is_valid() { EntityKind::Sphere3d(s) } else { EntityKind::Circle(fallback) }
}
