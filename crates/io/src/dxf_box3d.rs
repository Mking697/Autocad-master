//! Boxes (and box unions) in DXF. A real `3DSOLID` holds ACIS modeler data, which no public
//! specification describes in enough detail to reproduce clean-room (see
//! `plan/adr/0001-geometry-libraries.md`), so CADCraft writes its own simplified `Box3d`/
//! `BoxUnion` primitives the same way it already writes `REGION` (`dxf_region.rs`): as plain
//! `3DFACE` entities every DXF reader understands (one bottom rectangle per box, so a foreign
//! program sees at least a flat face), carrying CADCRAFT xdata with the exact corner/size of
//! every source box. Reading our own file rebuilds the value from that xdata and drops the
//! plain geometry; a `3DFACE` without the marker is read as an ordinary `Face3d`.
//!
//! A single `Box3d` is one `3DFACE` marked `1000 BOX3D`. A `BoxUnion` of N boxes is N
//! `3DFACE`s: the first carries every box's corner/size in xdata marked `1000 BOXUNION3D`
//! (one repeated run of six floats per box, same order as `boxes`); the rest are marked
//! `1000 BOX3DPART` and carry no usable data of their own -- on read they're dropped entirely
//! (never become a stray extra entity), the same convention `dxf_region`'s `REGIONPART` uses
//! for a region's non-first loop.

use cadcraft_doc::{Box3d, BoxUnion, EntityKind, Face3d};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

use crate::dxf_ext::{APP, xdata};

/// Most boxes a union keeps whole on round trip; past this, extra boxes are dropped from the
/// write rather than growing the xdata payload without bound (hostile/huge-union protection).
const MAX_UNION_BOXES: usize = 1_000;

fn bottom_face(b: &Box3d) -> [Vec3; 4] {
    let c = b.corner;
    let m = b.max_corner();
    [Vec3::new(c.x, c.y, c.z), Vec3::new(m.x, c.y, c.z), Vec3::new(m.x, m.y, c.z), Vec3::new(c.x, m.y, c.z)]
}

fn face_geometry(b: &Box3d) -> Vec<Tag> {
    let f = bottom_face(b);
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
    ]
}

fn box_xdata(b: &Box3d) -> Vec<Tag> {
    vec![
        Tag::f(1010, b.corner.x),
        Tag::f(1020, b.corner.y),
        Tag::f(1030, b.corner.z),
        Tag::f(1011, b.size.x),
        Tag::f(1021, b.size.y),
        Tag::f(1031, b.size.z),
    ]
}

/// A standalone box's `3DFACE` groups (after the common entity groups).
pub(crate) fn box_tags(b: &Box3d) -> Vec<Tag> {
    let mut t = face_geometry(b);
    t.push(Tag::s(1001, APP));
    t.push(Tag::s(1000, "BOX3D"));
    t.push(Tag::s(1002, "{"));
    t.extend(box_xdata(b));
    t.push(Tag::s(1002, "}"));
    t
}

/// A union's `3DFACE` records: the first (gets the entity's own handle) carries every box in
/// xdata; the rest (own handles, same convention as `dxf_region::polylines`) are marked parts.
pub(crate) fn union_tags(u: &BoxUnion) -> Vec<Vec<Tag>> {
    let Some((first, rest)) = u.boxes.split_first() else { return Vec::new() };
    let mut main = face_geometry(first);
    main.push(Tag::s(1001, APP));
    main.push(Tag::s(1000, "BOXUNION3D"));
    main.push(Tag::s(1002, "{"));
    for b in u.boxes.iter().take(MAX_UNION_BOXES) {
        main.extend(box_xdata(b));
    }
    main.push(Tag::s(1002, "}"));
    let mut out = vec![main];
    for b in rest.iter().take(MAX_UNION_BOXES.saturating_sub(1)) {
        let mut t = face_geometry(b);
        t.extend([Tag::s(1001, APP), Tag::s(1000, "BOX3DPART")]);
        out.push(t);
    }
    out
}

/// What a `3DFACE` read as `tags` (already parsed into the plain `fallback` face) stands for:
/// a lone box, the first entity of a union (returns the full `BoxUnion`), a non-first union
/// member (`None` -- drop it, it carries no data of its own), or an ordinary foreign face.
pub(crate) fn from_face(tags: &[Tag], fallback: Face3d) -> Option<EntityKind> {
    let x = xdata(tags, APP);
    if x.iter().any(|t| t.code == 1000 && t.str().trim() == "BOX3DPART") {
        return None;
    }
    if x.iter().any(|t| t.code == 1000 && t.str().trim() == "BOX3D") {
        return Some(read_one_box(x).map_or(EntityKind::Face3d(fallback), EntityKind::Box3d));
    }
    if x.iter().any(|t| t.code == 1000 && t.str().trim() == "BOXUNION3D") {
        let boxes = read_boxes(x);
        return Some(match boxes.len() {
            0 => EntityKind::Face3d(fallback),
            1 => EntityKind::Box3d(boxes.into_iter().next().unwrap_or(Box3d { corner: Vec3::ZERO, size: Vec3::ZERO })),
            _ => EntityKind::BoxUnion(BoxUnion { boxes }),
        });
    }
    Some(EntityKind::Face3d(fallback))
}

/// Every float-sextet (corner x/y/z, size x/y/z, codes 1010/1020/1030/1011/1021/1031) found in
/// xdata, each becoming one box; a malformed/incomplete sextet is skipped, never panics.
fn read_boxes(x: &[Tag]) -> Vec<Box3d> {
    let cx: Vec<f64> = x.iter().filter(|t| t.code == 1010).map(|t| t.f64()).collect();
    let cy: Vec<f64> = x.iter().filter(|t| t.code == 1020).map(|t| t.f64()).collect();
    let cz: Vec<f64> = x.iter().filter(|t| t.code == 1030).map(|t| t.f64()).collect();
    let sx: Vec<f64> = x.iter().filter(|t| t.code == 1011).map(|t| t.f64()).collect();
    let sy: Vec<f64> = x.iter().filter(|t| t.code == 1021).map(|t| t.f64()).collect();
    let sz: Vec<f64> = x.iter().filter(|t| t.code == 1031).map(|t| t.f64()).collect();
    let n = [cx.len(), cy.len(), cz.len(), sx.len(), sy.len(), sz.len()].into_iter().min().unwrap_or(0).min(MAX_UNION_BOXES);
    (0..n)
        .filter_map(|i| {
            let b = Box3d { corner: Vec3::new(*cx.get(i)?, *cy.get(i)?, *cz.get(i)?), size: Vec3::new(*sx.get(i)?, *sy.get(i)?, *sz.get(i)?) };
            b.is_valid().then_some(b)
        })
        .collect()
}

fn read_one_box(x: &[Tag]) -> Option<Box3d> {
    read_boxes(x).into_iter().next()
}
