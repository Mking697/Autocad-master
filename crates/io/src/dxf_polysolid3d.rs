//! Polysolids in DXF. A real `3DSOLID` holds ACIS modeler data, which no public specification
//! describes in enough detail to reproduce clean-room (see `dxf_box3d`'s own doc comment), so
//! CADCraft writes its own simplified `Polysolid3d` primitive the same way it already writes
//! `Pyramid3d` — as a plain `LWPOLYLINE` every DXF reader understands tracing the path's own
//! centreline, carrying CADCRAFT xdata with the exact `height`, `width`, `justify` and
//! `elevation`. Unlike `Pyramid3d`'s own base polygon, a polysolid's path vertices don't need to
//! be re-derived from parameters — they're the primitive's own data — so this reuses the native
//! `LWPOLYLINE` vertex list and `const_width` (group 43) field directly: `const_width` already
//! carries `Polysolid3d::width` honestly (a real `LWPOLYLINE` wide-polyline's own documented
//! purpose), and `closed` is the standard group-70 bit-1 flag every `LWPOLYLINE` already uses.
//! Reading our own file rebuilds the value from the xdata plus the already-parsed vertex list;
//! an `LWPOLYLINE` without the marker is read as an ordinary `LwPolyline` (or tried next as a
//! `Pyramid3d` base polygon / region CADCraft itself may have written, by the caller's own
//! cascading fallback — see `dxf_read::lwpolyline`).

use cadcraft_doc::{EntityKind, LwPolyline, Polysolid3d, PolysolidJustify};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec2;

use crate::dxf_ext::{APP, xdata};

fn justify_code(j: PolysolidJustify) -> i64 {
    match j {
        PolysolidJustify::Left => 0,
        PolysolidJustify::Center => 1,
        PolysolidJustify::Right => 2,
    }
}

fn justify_from_code(c: i64) -> PolysolidJustify {
    match c {
        0 => PolysolidJustify::Left,
        2 => PolysolidJustify::Right,
        _ => PolysolidJustify::Center,
    }
}

/// A standalone polysolid's `LWPOLYLINE` groups (after the common entity groups): the path's own
/// vertex count/flags/geometry and `PSOLWIDTH` as the native const-width field, then the
/// CADCRAFT xdata marker carrying the exact primitive's non-polyline-representable parameters.
pub(crate) fn tags(p: &Polysolid3d) -> Vec<Tag> {
    // Group 70 bit 1 is the standard LWPOLYLINE closed flag; bit 128 (`plinegen`) is irrelevant
    // here (no linetype-generation concept for a CADCraft-written polysolid marker), left unset.
    let flags: i64 = if p.closed { 1 } else { 0 };
    let mut t = vec![Tag::i(90, p.points.len() as i64), Tag::i(70, flags)];
    if p.elevation != 0.0 {
        t.push(Tag::f(38, p.elevation));
    }
    if p.width != 0.0 {
        t.push(Tag::f(43, p.width));
    }
    for v in &p.points {
        t.push(Tag::f(10, v.x));
        t.push(Tag::f(20, v.y));
    }
    t.extend([
        Tag::s(1001, APP),
        Tag::s(1000, "POLYSOLID3D"),
        Tag::s(1002, "{"),
        Tag::f(1040, p.height),
        Tag::f(1041, p.width),
        Tag::i(1070, justify_code(p.justify)),
        Tag::f(1042, p.elevation),
        Tag::s(1002, "}"),
    ]);
    t
}

/// What a closed-or-open `LWPOLYLINE` read as `tags` (already parsed into the plain `fallback`
/// polyline) stands for: a polysolid's path, or (returning the unchanged fallback, wrapped back
/// up as `EntityKind::LwPolyline`) something else — an ordinary foreign/plain polyline, a
/// `Pyramid3d` base polygon, or a region CADCraft itself wrote. Malformed/incomplete xdata falls
/// back to the plain polyline rather than dropping the entity. A missing `1070` (justify)
/// defaults to Center, matching `PolysolidJustify`'s own serde default and real AutoCAD's own
/// default for this prompt.
pub(crate) fn from_polyline(tags: &[Tag], fallback: LwPolyline) -> EntityKind {
    let x = xdata(tags, APP);
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "POLYSOLID3D") {
        return EntityKind::LwPolyline(fallback);
    }
    let g = |code: i32| x.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite());
    let gi = |code: i32| x.iter().find(|t| t.code == code).map(Tag::i64);
    let (Some(height), Some(width)) = (g(1040), g(1041)) else {
        return EntityKind::LwPolyline(fallback);
    };
    let justify = justify_from_code(gi(1070).unwrap_or(1));
    let elevation = g(1042).unwrap_or(fallback.elevation);
    let points: Vec<Vec2> = fallback.vertices.iter().map(|v| v.p).collect();
    let p = Polysolid3d { points, elevation, height, width, justify, closed: fallback.closed };
    if p.is_valid() { EntityKind::Polysolid3d(p) } else { EntityKind::LwPolyline(fallback) }
}
