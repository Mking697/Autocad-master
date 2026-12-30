//! Meshes (CSG boolean results and any future general mesh) in DXF. A real `3DSOLID` holds
//! ACIS modeler data, which no public specification describes in enough detail to reproduce
//! clean-room (see `dxf_box3d`'s own doc comment), so CADCraft writes its own `Mesh3d`
//! (`cadcraft_doc::Mesh3d`, an alias for `cadcraft_geom::TriMesh`) the same honest-simplification
//! way it already writes `Box3d`/`BoxUnion`: as plain `3DFACE` entities every DXF reader
//! understands (one per triangle, up to [`MAX_DXF_MESH_TRIANGLES`]), carrying `CADCRAFT` xdata
//! on the first face with the mesh's exact vertex/triangle data as chunked JSON (reusing
//! `dxf_ext::json_chunks`, the same mechanism the constraint/array/layer-state XRECORDs already
//! use for an arbitrarily-sized payload split across 255-byte-safe xdata strings).
//!
//! **Disclosed bound**: a mesh with more than [`MAX_DXF_MESH_TRIANGLES`] triangles (far beyond
//! anything this slice's own tessellation/boolean path produces — a box is 12, a 32-gon
//! cylinder about 124, their BSP union well under a thousand) is written *truncated* to that
//! many triangles, both as plain 3DFACEs and in the JSON payload: a deliberately lossy
//! "still opens, doesn't crash or grow the file without bound" fallback rather than an silent
//! full round trip promise this slice doesn't make for pathological sizes.
//!
//! Reading our own file rebuilds the value from the JSON xdata and drops the plain `3DFACE`
//! geometry; a `3DFACE` without the marker is read as an ordinary `Face3d` (or, tried first, a
//! `Box3d`/`BoxUnion`/`Wedge3d` — see `dxf_box3d::from_face`/`dxf_wedge3d::from_face`, tried
//! alongside this module's own `from_face` by the caller).

use cadcraft_doc::{EntityKind, Mesh3d};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;
use serde::{Deserialize, Serialize};

use crate::dxf_ext::{APP, json_chunks, xdata, xdata_list};

/// Most triangles a single `Mesh3d` keeps whole on DXF round trip (both as 3DFACEs and in the
/// JSON xdata payload) — a hostile/huge mesh is written truncated rather than growing the file
/// or the in-memory xdata list without bound.
pub(crate) const MAX_DXF_MESH_TRIANGLES: usize = 4_096;
/// Most xdata items read back out of one mesh's JSON payload before parsing (defends against a
/// hostile file claiming an enormous chunk count).
const MAX_JSON_CHUNKS: usize = 20_000;

#[derive(Serialize, Deserialize)]
struct MeshPayload {
    version: u32,
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

fn triangle_face(m: &Mesh3d, t: &[u32; 3]) -> Option<[Vec3; 3]> {
    Some([*m.vertices.get(t[0] as usize)?, *m.vertices.get(t[1] as usize)?, *m.vertices.get(t[2] as usize)?])
}

fn face_geometry(f: [Vec3; 3]) -> Vec<Tag> {
    // 3DFACE takes 4 corners (10/20/30 .. 13/23/33); a triangle repeats its last corner, the
    // DXF Reference's own documented convention for a triangular 3DFACE.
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
        Tag::f(13, f[2].x),
        Tag::f(23, f[2].y),
        Tag::f(33, f[2].z),
    ]
}

/// A `Mesh3d`'s `3DFACE` records (one per triangle, truncated to [`MAX_DXF_MESH_TRIANGLES`]):
/// the first carries the full (equally truncated) mesh as chunked JSON xdata marked `MESH3D`;
/// the rest are marked `MESH3DPART` and carry no usable data of their own (same convention
/// `dxf_box3d::union_tags`'s `BOX3DPART` uses).
pub(crate) fn tags(m: &Mesh3d) -> Vec<Vec<Tag>> {
    let tris: Vec<&[u32; 3]> = m.triangles.iter().take(MAX_DXF_MESH_TRIANGLES).collect();
    let faces: Vec<[Vec3; 3]> = tris.iter().filter_map(|t| triangle_face(m, t)).collect();
    if faces.is_empty() {
        return Vec::new();
    }
    let payload = MeshPayload {
        version: 1,
        vertices: m.vertices.iter().take(MAX_DXF_MESH_TRIANGLES * 3).map(|v| [v.x, v.y, v.z]).collect(),
        triangles: tris.into_iter().copied().collect(),
    };
    let chunks = serde_json::to_string(&payload).ok().map(|j| json_chunks(&j)).unwrap_or_default();
    let mut out = Vec::with_capacity(faces.len());
    for (i, f) in faces.iter().enumerate() {
        let mut t = face_geometry(*f);
        t.push(Tag::s(1001, APP));
        if i == 0 {
            t.push(Tag::s(1000, "MESH3D"));
            t.push(Tag::s(1002, "{"));
            for c in &chunks {
                t.push(Tag::s(1000, c.clone()));
            }
            t.push(Tag::s(1002, "}"));
        } else {
            t.push(Tag::s(1000, "MESH3DPART"));
        }
        out.push(t);
    }
    out
}

/// True for a non-first `Mesh3d` part (`MESH3DPART` marker): the caller should drop the
/// entity entirely rather than falling through to an ordinary-face/box/wedge reading, since a
/// mesh part's plain 3DFACE geometry (one triangle of a larger mesh) isn't a meaningful
/// standalone face on its own.
pub(crate) fn is_mesh_part(tags: &[Tag]) -> bool {
    xdata(tags, APP).iter().any(|t| t.code == 1000 && t.str().trim() == "MESH3DPART")
}

/// What a `3DFACE` read as `tags` stands for: the first entity of a `Mesh3d` (returns the
/// rebuilt mesh), a non-first part (`None` meaning "drop it, it carries no data of its own" —
/// distinct from "not a mesh at all", but both return `None` here so the caller's own
/// plain-`Face3d` fallback only applies to genuinely foreign `3DFACE`s; see `from_face`'s own
/// doc comment for how the caller tells the two apart). Malformed/incomplete JSON falls back to
/// `None` (try the next cascading reader) rather than ever dropping the entity outright.
pub(crate) fn from_face(tags: &[Tag]) -> Option<EntityKind> {
    let x = xdata(tags, APP);
    if x.iter().any(|t| t.code == 1000 && t.str().trim() == "MESH3DPART") {
        return None;
    }
    if !x.iter().any(|t| t.code == 1000 && t.str().trim() == "MESH3D") {
        return None;
    }
    let list = xdata_list(x, "MESH3D");
    let mut text = String::new();
    for t in list.iter().take(MAX_JSON_CHUNKS).filter(|t| t.code == 1000) {
        text.push_str(&t.str());
    }
    let payload: MeshPayload = serde_json::from_str(&text).ok()?;
    if payload.version != 1 || payload.vertices.len() > MAX_DXF_MESH_TRIANGLES * 3 || payload.triangles.len() > MAX_DXF_MESH_TRIANGLES {
        return None;
    }
    let mesh = Mesh3d { vertices: payload.vertices.into_iter().map(|[x, y, z]| Vec3::new(x, y, z)).collect(), triangles: payload.triangles };
    mesh.is_valid().then_some(EntityKind::Mesh3d(mesh))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_geom::tessellate_box;

    #[test]
    fn mesh_round_trips_through_its_own_xdata() {
        let mesh = tessellate_box(Vec3::ZERO, Vec3::new(2.0, 3.0, 4.0));
        let records = tags(&mesh);
        assert_eq!(records.len(), mesh.triangles.len());
        let EntityKind::Mesh3d(back) = from_face(&records[0]).expect("first record must parse back") else {
            panic!("expected Mesh3d");
        };
        assert!(back.is_valid());
        assert!((back.volume() - mesh.volume()).abs() < 1e-6);
        for part in &records[1..] {
            assert!(from_face(part).is_none(), "non-first parts carry no data of their own");
        }
    }

    #[test]
    fn foreign_face_without_marker_is_not_claimed() {
        let plain = vec![Tag::f(10, 0.0), Tag::f(20, 0.0), Tag::f(30, 0.0)];
        assert!(from_face(&plain).is_none());
    }

    #[test]
    fn hostile_truncated_or_malformed_payload_never_panics() {
        let mesh = tessellate_box(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let mut records = tags(&mesh);
        // Corrupt the JSON payload's xdata string in place; must fail cleanly, not panic.
        if let Some(first) = records.first_mut() {
            for t in first.iter_mut() {
                if t.code == 1000 && t.str().starts_with('{') {
                    *t = Tag::s(1000, "not json at all");
                }
            }
        }
        let _ = from_face(&records[0]);

        let empty_mesh = Mesh3d::default();
        assert!(tags(&empty_mesh).is_empty());
    }
}
