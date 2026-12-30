//! Indexed triangle meshes: CADCraft's general-purpose 3D boundary representation for solids
//! that aren't axis-aligned boxes (see `docs/phase3-boolean-ops-research.md`). A [`TriMesh`] is
//! deliberately the simplest possible shape — a flat vertex list plus a flat triangle-index
//! list, each triangle wound counter-clockwise as seen from outside the solid (the same
//! right-hand-rule convention [`crate::Vec3::cross`] already uses elsewhere in this crate) — no
//! half-edge/winged-edge adjacency, no external mesh-crate type. [`crate::mesh_boolean`] builds
//! on top of this for the actual boolean operations.
//!
//! Tessellation is intentionally approximate for curved primitives (documented per-function) and
//! exact for flat-faced ones, the same "disclosed limitation, not silently wrong" convention
//! every other primitive in this codebase already uses (see `cadcraft_doc::Box3d`'s own doc
//! comment).

use crate::Vec3;

/// Hostile-input cap on a [`TriMesh`]'s vertex count: past this, [`TriMesh::is_valid`] refuses
/// the mesh rather than letting downstream code (rendering, DXF export, the BSP boolean) walk
/// or allocate an unbounded amount of per-vertex work from a single corrupted/hostile value.
pub const MAX_MESH_VERTICES: usize = 200_000;
/// Hostile-input cap on a [`TriMesh`]'s triangle count, mirroring [`MAX_MESH_VERTICES`].
pub const MAX_MESH_TRIANGLES: usize = 200_000;

/// An indexed triangle mesh: [`Self::vertices`] positions, each [`Self::triangles`] entry three
/// indices into it (counter-clockwise winding gives the outward-facing normal, following
/// [`crate::Vec3::cross`]'s right-hand rule). Deliberately not watertight-checked at
/// construction — [`TriMesh::is_valid`] only bounds the *size* against hostile input, matching
/// every other primitive's own `is_valid` here; a non-manifold or self-intersecting mesh is a
/// disclosed, accepted degenerate case (callers such as the BSP boolean handle it by failing
/// named, never by panicking).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TriMesh {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

impl TriMesh {
    pub fn new() -> Self {
        TriMesh { vertices: Vec::new(), triangles: Vec::new() }
    }

    /// Every vertex is finite, every triangle's three indices are in range, and the counts stay
    /// within [`MAX_MESH_VERTICES`]/[`MAX_MESH_TRIANGLES`] — the same "finite + bounded size"
    /// shape every other primitive's own `is_valid` already checks, not a manifold/watertight
    /// proof (disclosed above).
    pub fn is_valid(&self) -> bool {
        if self.vertices.len() > MAX_MESH_VERTICES || self.triangles.len() > MAX_MESH_TRIANGLES {
            return false;
        }
        if !self.vertices.iter().all(|v| v.is_finite()) {
            return false;
        }
        let n = self.vertices.len() as u64;
        self.triangles.iter().all(|t| t.iter().all(|&i| u64::from(i) < n))
    }

    /// Axis-aligned bounding box as `(min, max)`, or `None` for an empty mesh.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut it = self.vertices.iter().copied();
        let first = it.next()?;
        let (mut lo, mut hi) = (first, first);
        for v in it {
            lo = Vec3::new(lo.x.min(v.x), lo.y.min(v.y), lo.z.min(v.z));
            hi = Vec3::new(hi.x.max(v.x), hi.y.max(v.y), hi.z.max(v.z));
        }
        Some((lo, hi))
    }

    /// Approximate volume via the divergence theorem's signed-tetrahedron-volume sum: for each
    /// triangle `(a, b, c)`, `a · (b × c) / 6` is the signed volume of the tetrahedron from the
    /// origin to that triangle, and summing over every triangle of a closed, consistently-wound
    /// mesh telescopes to the enclosed volume (the origin-dependent terms cancel on shared
    /// internal structure — standard identity, exact for the mesh *as given*; the only error
    /// relative to the true curved solid is the mesh's own tessellation error, see
    /// [`tessellate_cylinder`]'s own doc comment). Returns the absolute value so winding
    /// direction (inward vs. outward normals) doesn't flip the sign silently. A non-finite or
    /// malformed triangle contributes zero rather than poisoning the whole sum with a NaN.
    pub fn volume(&self) -> f64 {
        let mut sum = 0.0;
        for t in &self.triangles {
            let (Some(a), Some(b), Some(c)) = (self.vertices.get(t[0] as usize), self.vertices.get(t[1] as usize), self.vertices.get(t[2] as usize))
            else {
                continue;
            };
            let v = a.dot(b.cross(*c)) / 6.0;
            if v.is_finite() {
                sum += v;
            }
        }
        sum.abs()
    }

    /// Appends `tris` (each a flat `[v0, v1, v2]` position triple, already wound outward) to
    /// this mesh as new, un-shared vertices — simple and always correct, at the cost of not
    /// deduplicating coincident vertices between triangles (a disclosed "compact, not maximally
    /// compact" tradeoff suitable for a first slice; see `docs/phase3-boolean-ops-research.md`).
    fn push_triangles(&mut self, tris: &[[Vec3; 3]]) {
        for t in tris {
            let base = self.vertices.len() as u32;
            self.vertices.extend_from_slice(t);
            self.triangles.push([base, base + 1, base + 2]);
        }
    }
}

/// Exact tessellation of an axis-aligned box: 12 triangles, 2 per face, each face split along
/// the same diagonal convention. No approximation at all — a box is already flat-faced, so this
/// mesh's vertices sit exactly on the box's 8 true corners.
pub fn tessellate_box(corner: Vec3, size: Vec3) -> TriMesh {
    let c = corner;
    let m = Vec3::new(corner.x + size.x, corner.y + size.y, corner.z + size.z);
    // 8 corners, low-Z face first then high-Z, matching `cadcraft_doc::Box3d::corners`'s own
    // winding so the two stay visually consistent even though this crate can't depend on `doc`.
    let p = [
        Vec3::new(c.x, c.y, c.z),
        Vec3::new(m.x, c.y, c.z),
        Vec3::new(m.x, m.y, c.z),
        Vec3::new(c.x, m.y, c.z),
        Vec3::new(c.x, c.y, m.z),
        Vec3::new(m.x, c.y, m.z),
        Vec3::new(m.x, m.y, m.z),
        Vec3::new(c.x, m.y, m.z),
    ];
    // Each quad face as two triangles, wound so the normal faces outward (right-hand rule).
    let quad = |a: usize, b: usize, c: usize, d: usize| [[p[a], p[b], p[c]], [p[a], p[c], p[d]]];
    let mut mesh = TriMesh::new();
    let faces = [
        quad(0, 3, 2, 1), // bottom (-Z), viewed from below: CCW when seen from -Z looking +Z
        quad(4, 5, 6, 7), // top (+Z)
        quad(0, 1, 5, 4), // -Y
        quad(1, 2, 6, 5), // +X
        quad(2, 3, 7, 6), // +Y
        quad(3, 0, 4, 7), // -X
    ];
    for f in faces {
        mesh.push_triangles(&f);
    }
    mesh
}

/// Default side-segment count for [`tessellate_cylinder`]: 32 sides. Chosen as a standard,
/// visually-smooth-enough "general purpose" polygon approximation of a circle (the same density
/// many CAD/graphics tools default a cylinder primitive to) — a fixed constant rather than
/// adaptive-by-radius for this first slice (disclosed: an adaptive scheme, e.g. via
/// [`crate::arc_segments`]'s own tolerance-driven approach, is a reasonable v2 but was not
/// needed to validate the tessellation → BSP → mesh pipeline this slice targets).
pub const CYLINDER_SEGMENTS: u32 = 32;
/// Fewest sides [`tessellate_cylinder`] will ever build, even for a hostile/zero `segments`
/// input — below this a "cylinder" is a degenerate sliver, not a useful approximation.
pub const MIN_CYLINDER_SEGMENTS: u32 = 8;
/// Most sides [`tessellate_cylinder`] will ever build, defensively bounding a hostile/huge
/// `segments` input before any per-vertex allocation.
pub const MAX_CYLINDER_SEGMENTS: u32 = 256;

/// Approximate tessellation of an upright circular cylinder into `segments`-sided prism: two
/// `segments`-gon caps (fan-triangulated from each cap's own centre) plus `segments` side
/// quads (each split into 2 triangles) — `2 * segments` side triangles, `2 * (segments - 2)`
/// cap triangles.
///
/// **Disclosed precision limitation** (same honest-approximation convention every curved
/// primitive here already uses): this is a polygonal approximation of a true circular cylinder,
/// not an exact curved surface. The chord error between the true circle and the inscribed
/// `segments`-gon is `radius * (1 - cos(pi / segments))`; at `segments = 32` that is about
/// `0.0038 * radius` (under 0.4% of the radius), shrinking quadratically as `segments` grows and
/// vanishing only as `segments -> infinity`. Volume computed from this mesh
/// ([`TriMesh::volume`]) is correspondingly an *underestimate* of the true `pi * r^2 * h`
/// (the inscribed polygon's area is always slightly less than the circle's), by the standard
/// inscribed-polygon-vs-circle area ratio `segments * sin(2*pi/segments) / (2*pi)` — at
/// `segments = 32` this ratio is about 0.9949, i.e. about a 0.5% volume shortfall, which is the
/// tolerance [`crate::mesh_boolean`]'s own tests budget for cylinder-involving known-volume
/// checks.
///
/// `segments` is clamped to `[`[`MIN_CYLINDER_SEGMENTS`]`, `[`MAX_CYLINDER_SEGMENTS`]`]` so a
/// corrupted/hostile value never drives an unbounded allocation.
pub fn tessellate_cylinder(base_center: Vec3, radius: f64, height: f64, segments: u32) -> TriMesh {
    let n = segments.clamp(MIN_CYLINDER_SEGMENTS, MAX_CYLINDER_SEGMENTS) as usize;
    let top_center = Vec3::new(base_center.x, base_center.y, base_center.z + height);
    let ring = |z: f64| -> Vec<Vec3> {
        (0..n)
            .map(|i| {
                let theta = crate::TAU * (i as f64) / (n as f64);
                Vec3::new(base_center.x + radius * theta.cos(), base_center.y + radius * theta.sin(), z)
            })
            .collect()
    };
    let bottom = ring(base_center.z);
    let top = ring(top_center.z);
    let mut mesh = TriMesh::new();
    // Side wall: for each i, the quad (bottom[i], bottom[i+1], top[i+1], top[i]) faces outward.
    let mut side = Vec::with_capacity(n * 2);
    for i in 0..n {
        let j = (i + 1) % n;
        side.push([bottom[i], bottom[j], top[j]]);
        side.push([bottom[i], top[j], top[i]]);
    }
    mesh.push_triangles(&side);
    // Bottom cap: fan from base_center, wound to face -Z (outward/down). Triangle
    // (center, bottom[j], bottom[i]) with i<j gives -Z-facing normal for a CCW-from-above ring.
    let mut bottom_cap = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + 1) % n;
        bottom_cap.push([base_center, bottom[j], bottom[i]]);
    }
    mesh.push_triangles(&bottom_cap);
    // Top cap: fan from top_center, wound to face +Z (outward/up).
    let mut top_cap = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + 1) % n;
        top_cap.push([top_center, top[i], top[j]]);
    }
    mesh.push_triangles(&top_cap);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_mesh_is_valid_and_has_exact_volume() {
        let m = tessellate_box(Vec3::ZERO, Vec3::new(2.0, 3.0, 4.0));
        assert!(m.is_valid());
        assert_eq!(m.triangles.len(), 12);
        assert!((m.volume() - 24.0).abs() < 1e-9);
    }

    #[test]
    fn cylinder_mesh_volume_approaches_analytic_value_as_segments_grow() {
        let analytic = std::f64::consts::PI * 2.0 * 2.0 * 5.0;
        let coarse = tessellate_cylinder(Vec3::ZERO, 2.0, 5.0, 8);
        let fine = tessellate_cylinder(Vec3::ZERO, 2.0, 5.0, 128);
        assert!(coarse.is_valid() && fine.is_valid());
        let err_coarse = (coarse.volume() - analytic).abs() / analytic;
        let err_fine = (fine.volume() - analytic).abs() / analytic;
        assert!(err_fine < err_coarse, "more segments must approximate the true cylinder better");
        assert!(err_fine < 0.001, "128-gon should be within 0.1% of the analytic volume, got {err_fine}");
    }

    #[test]
    fn hostile_segment_counts_never_panic_and_stay_bounded() {
        for n in [0, 1, 2, u32::MAX] {
            let m = tessellate_cylinder(Vec3::ZERO, 1.0, 1.0, n);
            assert!(m.is_valid());
            assert!(m.triangles.len() <= 2 * MAX_CYLINDER_SEGMENTS as usize * 3);
        }
    }

    #[test]
    fn hostile_nonfinite_inputs_never_panic() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = tessellate_cylinder(Vec3::new(bad, 0.0, 0.0), bad, bad, 16);
            // Non-finite input yields a non-finite (hence invalid) mesh, not a panic.
            let _ = m.is_valid();
            let b = tessellate_box(Vec3::new(bad, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
            let _ = b.is_valid();
        }
    }
}
