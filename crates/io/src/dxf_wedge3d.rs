//! Wedges in DXF. A real `3DSOLID` holds ACIS modeler data, which no public specification
//! describes in enough detail to reproduce clean-room (see `dxf_box3d`'s own doc comment), so
//! CADCraft writes its own simplified `Wedge3d` primitive the same way it already writes
//! `Box3d` (as a plain `3DFACE` every DXF reader understands): the wedge's rectangular base —
//! identical to `Box3d`'s own bottom face, since a wedge's plan-view footprint IS its full
//! rectangular base (the slope only changes height/Z) — carrying CADCRAFT xdata with the exact
//! corner/size of the source `Wedge3d`. Reading our own file rebuilds the value from that xdata
//! and drops the plain geometry; a `3DFACE` without the marker is read as an ordinary `Face3d`
//! (or, tried first, a `Box3d`/`BoxUnion` — see `dxf_box3d::from_face`, which this module's
//! `from_face` is tried alongside by the caller).

use cadcraft_doc::{EntityKind, Wedge3d};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

use crate::dxf_ext::{APP, xdata};

fn bottom_face(w: &Wedge3d) -> [Vec3; 4] {
    let c = w.corner;
    let m = w.max_corner();
    [Vec3::new(c.x, c.y, c.z), Vec3::new(m.x, c.y, c.z), Vec3::new(m.x, m.y, c.z), Vec3::new(c.x, m.y, c.z)]
}

/// A standalone wedge's `3DFACE` groups (after the common entity groups): the base rectangle's
/// geometry, then the CADCRAFT xdata marker carrying the exact primitive.
pub(crate) fn tags(w: &Wedge3d) -> Vec<Tag> {
    let f = bottom_face(w);
    vec![
        Tag::f(10, f[0].x),
        Tag::f(20, f[0].y),
        Tag::f(30, f[0].z),
        Tag::f(11, f[1].x),
        Tag::f(21, f[1].y),
        Tag::f(31, f[1].z),
        Tag::f(12, f[2].x),
        Tag::f(22, f[2].y),
        Tag::f(32, f[2].z),
        Tag::f(13, f[3].x),
        Tag::f(23, f[3].y),
        Tag::f(33, f[3].z),
        Tag::s(1001, APP),
        Tag::s(1000, "WEDGE3D"),
        Tag::s(1002, "{"),
        Tag::f(1010, w.corner.x),
        Tag::f(1020, w.corner.y),
        Tag::f(1030, w.corner.z),
        Tag::f(1011, w.size.x),
        Tag::f(1021, w.size.y),
        Tag::f(1031, w.size.z),
        Tag::s(1002, "}"),
    ]
}

/// What a `3DFACE` read as `tags` stands for: a wedge (returns the rebuilt `Wedge3d`), or
/// (returning `None`, meaning "not a wedge, try the next cascading reader" -- the caller still
/// has its own plain `Face3d`/`Box3d` fallback available) an ordinary foreign or Box3d face.
/// Malformed/incomplete xdata also falls back to `None` rather than ever dropping the entity.
pub(crate) fn from_face(tags: &[Tag]) -> Option<EntityKind> {
    let x = xdata(tags, APP);
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "WEDGE3D") {
        return None;
    }
    let g = |code: i32| x.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite());
    let (Some(cx), Some(cy), Some(cz), Some(sx), Some(sy), Some(sz)) = (g(1010), g(1020), g(1030), g(1011), g(1021), g(1031)) else {
        return None;
    };
    let w = Wedge3d { corner: Vec3::new(cx, cy, cz), size: Vec3::new(sx, sy, sz) };
    w.is_valid().then_some(EntityKind::Wedge3d(w))
}
