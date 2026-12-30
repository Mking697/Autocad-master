//! Tori in DXF. A real `3DSOLID` holds ACIS modeler data, which no public specification
//! describes in enough detail to reproduce clean-room (see `dxf_box3d`'s own doc comment), so
//! CADCraft writes its own simplified `Torus3d` primitive the same way it already writes
//! `Cylinder3d`/`Cone3d` (as a plain entity every DXF reader understands): a `CIRCLE` at the
//! torus's own elevation, with its centre at the torus's own centre and radius equal to
//! `radius1 + radius2` — the torus's real, honest outer-edge footprint (its exact plan-view
//! silhouette, not a fabricated approximation) — carrying CADCRAFT xdata with the exact centre,
//! `radius1` and `radius2`. Reading our own file rebuilds the value from that xdata and drops
//! the plain circle; a `CIRCLE` without the marker is read as an ordinary `Circle` (or tried
//! next as a `Cylinder3d`/`Cone3d`/`Sphere3d` by the caller's own cascading fallback).

use cadcraft_doc::{Circle, EntityKind, Torus3d};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

use crate::dxf_ext::{APP, xdata};

/// A standalone torus's `CIRCLE` groups (after the common entity groups): the outer-edge
/// footprint circle's geometry, then the CADCRAFT xdata marker carrying the exact primitive.
pub(crate) fn tags(t: &Torus3d) -> Vec<Tag> {
    vec![
        Tag::f(10, t.center.x),
        Tag::f(20, t.center.y),
        Tag::f(30, t.center.z),
        Tag::f(40, t.footprint_radius()),
        Tag::s(1001, APP),
        Tag::s(1000, "TORUS3D"),
        Tag::s(1002, "{"),
        Tag::f(1010, t.center.x),
        Tag::f(1020, t.center.y),
        Tag::f(1030, t.center.z),
        Tag::f(1040, t.radius1),
        Tag::f(1041, t.radius2),
        Tag::s(1002, "}"),
    ]
}

/// What a `CIRCLE` read as `tags` (already parsed into the plain `fallback` circle) stands for:
/// a torus's outer-edge footprint, or (returning the unchanged fallback) something else — an
/// ordinary foreign circle, a `Cylinder3d`, a `Cone3d`'s base footprint, or a `Sphere3d`'s
/// equator, all tried by the caller's own cascading fallback. Malformed/incomplete xdata falls
/// back to the plain circle rather than dropping the entity.
pub(crate) fn from_circle(tags: &[Tag], fallback: Circle) -> EntityKind {
    let x = xdata(tags, APP);
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "TORUS3D") {
        return EntityKind::Circle(fallback);
    }
    let g = |code: i32| x.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite());
    let (Some(cx), Some(cy), Some(cz), Some(radius1), Some(radius2)) = (g(1010), g(1020), g(1030), g(1040), g(1041)) else {
        return EntityKind::Circle(fallback);
    };
    let t = Torus3d { center: Vec3::new(cx, cy, cz), radius1, radius2 };
    if t.is_valid() { EntityKind::Torus3d(t) } else { EntityKind::Circle(fallback) }
}
