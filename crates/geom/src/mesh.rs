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

use crate::{Vec2, Vec3};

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

/// Exact tessellation of an axis-aligned [`crate::Vec3`]-cornered wedge, matching real
/// AutoCAD's own WEDGE convention (see `cadcraft_doc::Wedge3d`'s own doc comment): full height
/// `size.z` at `corner.x`, tapering linearly to zero height at `corner.x + size.x`. This is a
/// right-triangular prism extruded along Y — 6 vertices, 5 faces (2 triangular ends, 3
/// quads — bottom, the vertical back face at `corner.x`, and the sloped hypotenuse face), no
/// approximation of any kind (the wedge's true geometry already is this exact polyhedron, same
/// as [`tessellate_box`]).
pub fn tessellate_wedge(corner: Vec3, size: Vec3) -> TriMesh {
    let c = corner;
    let m = Vec3::new(corner.x + size.x, corner.y + size.y, corner.z + size.z);
    // Front (y = c.y) and back (y = m.y) triangle vertices: (low corner, far corner, ridge top).
    let a0 = Vec3::new(c.x, c.y, c.z);
    let a1 = Vec3::new(m.x, c.y, c.z);
    let a2 = Vec3::new(c.x, c.y, m.z);
    let b0 = Vec3::new(c.x, m.y, c.z);
    let b1 = Vec3::new(m.x, m.y, c.z);
    let b2 = Vec3::new(c.x, m.y, m.z);
    let mut mesh = TriMesh::new();
    mesh.push_triangles(&[
        [a0, a1, a2], // front end (-Y), CCW seen from outside (-Y looking +Y)
        [b0, b2, b1], // back end (+Y)
        [a0, b0, b1],
        [a0, b1, a1], // bottom (-Z)
        [a0, a2, b2],
        [a0, b2, b0], // vertical face at x = c.x (-X)
        [a1, b1, b2],
        [a1, b2, a2], // sloped hypotenuse face
    ]);
    mesh
}

/// Exact tessellation of a single planar-footprint prism extruded vertically from `z0` to `z1`:
/// the flat (possibly non-rectangular, but planar and convex) quad `[p0, p1, p2, p3]` (in order
/// around its own boundary) as the footprint, same winding convention [`tessellate_box`] already
/// uses for each of its own 6 faces. Used by `cadcraft_engine::cmd::solid3d` to build a
/// [`crate::Polysolid3d`]'s ribbon one straight segment at a time (each segment's own offset
/// footprint quad, extruded by the polysolid's `height`), unioned together via
/// `cadcraft_geom::mesh_boolean::mesh_union` the same way `EntityKind::BoxUnion` already
/// composes multiple [`tessellate_box`] calls — kept here as a small generic building block
/// rather than a `Polysolid3d`-specific function, since this crate (`L0`) cannot depend on
/// `cadcraft_doc` (`L1`) to see that type (see `AGENTS.md`'s layering rule).
pub fn tessellate_quad_prism(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, z0: f64, z1: f64) -> TriMesh {
    let lift = |p: Vec3, z: f64| Vec3::new(p.x, p.y, z);
    let (b0, b1, b2, b3) = (lift(p0, z0), lift(p1, z0), lift(p2, z0), lift(p3, z0));
    let (t0, t1, t2, t3) = (lift(p0, z1), lift(p1, z1), lift(p2, z1), lift(p3, z1));
    let quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [[a, b, c], [a, c, d]];
    let mut mesh = TriMesh::new();
    for f in [
        quad(b0, b3, b2, b1), // bottom (-Z), reversed footprint order so the normal faces down
        quad(t0, t1, t2, t3), // top (+Z)
        quad(b0, b1, t1, t0), // side 0-1
        quad(b1, b2, t2, t1), // side 1-2
        quad(b2, b3, t3, t2), // side 2-3
        quad(b3, b0, t0, t3), // side 3-0
    ] {
        mesh.push_triangles(&f);
    }
    mesh
}

/// Default longitude/latitude band counts for [`tessellate_sphere`]: a 32x16 UV-sphere grid —
/// the same "standard, visually-smooth-enough" density convention [`CYLINDER_SEGMENTS`] picks
/// for a cylinder's circular cross-section, applied in both sweep directions of a sphere.
pub const SPHERE_LON_SEGMENTS: u32 = 20;
pub const SPHERE_LAT_SEGMENTS: u32 = 12;
/// Defensive clamp bounds for [`tessellate_sphere`]'s two segment counts, mirroring
/// [`MIN_CYLINDER_SEGMENTS`]/[`MAX_CYLINDER_SEGMENTS`]'s own hostile-input reasoning.
pub const MIN_SPHERE_LON_SEGMENTS: u32 = 8;
pub const MAX_SPHERE_LON_SEGMENTS: u32 = 256;
pub const MIN_SPHERE_LAT_SEGMENTS: u32 = 2;
pub const MAX_SPHERE_LAT_SEGMENTS: u32 = 128;

/// Approximate tessellation of a sphere as a UV grid: two poles, `lat_segments - 1` interior
/// latitude rings of `lon_segments` vertices each, fan-capped at both poles and quad-walled
/// (2 triangles each) between consecutive rings.
///
/// **Disclosed precision limitation** (same convention [`tessellate_cylinder`]'s own doc comment
/// uses): every ring is an inscribed `lon_segments`-gon of its own true circle, and every
/// meridian strip between two rings is likewise chorded rather than curved, so this is a
/// polygonal approximation in *both* sweep directions, not an exact curved surface. By the same
/// inscribed-polygon-vs-circle area ratio [`tessellate_cylinder`] already derives
/// (`n * sin(2*pi/n) / (2*pi)`, applied once per sweep direction here, longitude and latitude),
/// the volume computed from this mesh ([`TriMesh::volume`]) underestimates the true
/// `4/3 * pi * r^3` by roughly that ratio's shortfall compounded twice (longitude *and*
/// latitude, unlike a cylinder's single circular cross-section); at the defaults
/// (`lon_segments = 20`, `lat_segments = 12`) that comes out to about 3.3% (confirmed by this
/// module's own `sphere_mesh_volume_approaches_analytic_value_as_segments_grow` test, which also
/// confirms the error shrinks as segment counts grow), a tolerance [`crate::mesh_boolean`]'s own
/// sphere-involving known-volume tests budget a generous margin above. These defaults are kept
/// deliberately modest, not pushed as high as [`CYLINDER_SEGMENTS`]'s own 32: a sphere's
/// triangle count is `lon_segments * (2 * lat_segments - 2)`, and
/// `crate::mesh_boolean`'s BSP tree builder's own `MAX_BSP_DEPTH` cap (tuned around the existing
/// cylinder/box primitives' own triangle counts) can empirically fail a sphere mesh with several
/// hundred triangles on some inputs — confirmed empirically against this module's own BSP
/// boolean tests, not derived from a closed-form bound on the tree builder's own pivot
/// selection. `20 x 12` (220 triangles) was chosen as a value confirmed to boolean reliably
/// against a box across a range of radii/positions in `crate::mesh_boolean`'s own sphere tests.
///
/// `lon_segments`/`lat_segments` are clamped to their own `[MIN_*, MAX_*]` ranges so a
/// corrupted/hostile value never drives an unbounded allocation.
pub fn tessellate_sphere(center: Vec3, radius: f64, lon_segments: u32, lat_segments: u32) -> TriMesh {
    let n_lon = lon_segments.clamp(MIN_SPHERE_LON_SEGMENTS, MAX_SPHERE_LON_SEGMENTS) as usize;
    let n_lat = lat_segments.clamp(MIN_SPHERE_LAT_SEGMENTS, MAX_SPHERE_LAT_SEGMENTS) as usize;
    let top_pole = Vec3::new(center.x, center.y, center.z + radius);
    let bottom_pole = Vec3::new(center.x, center.y, center.z - radius);
    // Interior rings, ordered from nearest the top pole to nearest the bottom pole.
    let rings: Vec<Vec<Vec3>> = (1..n_lat)
        .map(|i| {
            let theta = std::f64::consts::PI * (i as f64) / (n_lat as f64);
            let z = center.z + radius * theta.cos();
            let r = radius * theta.sin();
            (0..n_lon)
                .map(|j| {
                    let phi = crate::TAU * (j as f64) / (n_lon as f64);
                    Vec3::new(center.x + r * phi.cos(), center.y + r * phi.sin(), z)
                })
                .collect()
        })
        .collect();
    let mut mesh = TriMesh::new();
    let Some(first_ring) = rings.first() else {
        // n_lat clamped to >= 2, so this never fires, but never panic on a degenerate clamp.
        return mesh;
    };
    // Top cap: fan from the pole to the nearest ring, same winding convention as
    // `tessellate_cylinder`'s own top cap (fan from top_center, (apex, ring[i], ring[j])).
    let mut top_cap = Vec::with_capacity(n_lon);
    for i in 0..n_lon {
        let j = (i + 1) % n_lon;
        top_cap.push([top_pole, first_ring[i], first_ring[j]]);
    }
    mesh.push_triangles(&top_cap);
    // Side walls between consecutive interior rings, same quad-split convention as
    // `tessellate_cylinder`'s own side wall.
    for pair in rings.windows(2) {
        let (top, bottom) = (&pair[0], &pair[1]);
        let mut side = Vec::with_capacity(n_lon * 2);
        for i in 0..n_lon {
            let j = (i + 1) % n_lon;
            side.push([bottom[i], bottom[j], top[j]]);
            side.push([bottom[i], top[j], top[i]]);
        }
        mesh.push_triangles(&side);
    }
    // Bottom cap: fan from the last ring to the bottom pole, same winding convention as
    // `tessellate_cylinder`'s own bottom cap ((base_center, ring[j], ring[i])).
    let Some(last_ring) = rings.last() else { return mesh };
    let mut bottom_cap = Vec::with_capacity(n_lon);
    for i in 0..n_lon {
        let j = (i + 1) % n_lon;
        bottom_cap.push([bottom_pole, last_ring[j], last_ring[i]]);
    }
    mesh.push_triangles(&bottom_cap);
    mesh
}

/// Shared frustum/cone/pyramid builder: `n`-gon base and (optional, when `top_radius > 0`) top
/// ring at `base_center.z + height`, side quads (or, when `top_radius` is ~0, a point apex and
/// side triangles) and fan-triangulated caps. `vertex_at` places the `i`-th vertex of an
/// `n`-gon of the given radius, letting callers choose between an inscribed-circle
/// approximation ([`tessellate_cone`]) and an exact regular polygon ([`tessellate_pyramid`]) —
/// the two differ only in what `n`/the radius *mean*, not in this shared triangulation shape.
fn tessellate_radial_solid(base_center: Vec3, n: usize, bottom_radius: f64, top_radius: f64, height: f64) -> TriMesh {
    let vertex_at = |z: f64, r: f64, i: usize| {
        let theta = crate::TAU * (i as f64) / (n as f64);
        Vec3::new(base_center.x + r * theta.cos(), base_center.y + r * theta.sin(), z)
    };
    let bottom: Vec<Vec3> = (0..n).map(|i| vertex_at(base_center.z, bottom_radius, i)).collect();
    let mut mesh = TriMesh::new();
    // Bottom cap, same fan-from-centre convention as `tessellate_cylinder`'s own bottom cap.
    let mut bottom_cap = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + 1) % n;
        bottom_cap.push([base_center, bottom[j], bottom[i]]);
    }
    mesh.push_triangles(&bottom_cap);
    if top_radius > 1e-9 {
        // Frustum: a genuine top ring, side quads, and a top cap — structurally identical to
        // `tessellate_cylinder` but with the top ring's own (generally different) radius.
        let top_center = Vec3::new(base_center.x, base_center.y, base_center.z + height);
        let top: Vec<Vec3> = (0..n).map(|i| vertex_at(top_center.z, top_radius, i)).collect();
        let mut side = Vec::with_capacity(n * 2);
        for i in 0..n {
            let j = (i + 1) % n;
            side.push([bottom[i], bottom[j], top[j]]);
            side.push([bottom[i], top[j], top[i]]);
        }
        mesh.push_triangles(&side);
        let mut top_cap = Vec::with_capacity(n);
        for i in 0..n {
            let j = (i + 1) % n;
            top_cap.push([top_center, top[i], top[j]]);
        }
        mesh.push_triangles(&top_cap);
    } else {
        // True point apex: side triangles fanning up to a single point, no top cap (zero area).
        let apex = Vec3::new(base_center.x, base_center.y, base_center.z + height);
        let mut side = Vec::with_capacity(n);
        for i in 0..n {
            let j = (i + 1) % n;
            side.push([bottom[i], bottom[j], apex]);
        }
        mesh.push_triangles(&side);
    }
    mesh
}

/// Default side-segment count for [`tessellate_cone`]: reuses [`CYLINDER_SEGMENTS`]'s own
/// density choice (a cone's circular cross-section is the same kind of shape a cylinder's is).
pub const CONE_SEGMENTS: u32 = CYLINDER_SEGMENTS;

/// Approximate tessellation of an upright circular cone/frustum (see `cadcraft_doc::Cone3d`'s
/// own doc comment): `segments`-gon base, and either a matching top ring (frustum, `top_radius
/// > 0`) or a single point apex (true cone, `top_radius` ~ `0.0`).
///
/// **Disclosed precision limitation**, identical in kind and magnitude to
/// [`tessellate_cylinder`]'s own doc comment (same inscribed-`segments`-gon-vs-circle chord
/// error and area-ratio volume shortfall, since a cone's cross-section at any height is just a
/// scaled copy of the same circle a cylinder's is) — at `segments = 32` the volume shortfall is
/// about 0.5%, the same tolerance [`crate::mesh_boolean`]'s own cone-involving tests budget for.
///
/// `segments` is clamped to [`MIN_CYLINDER_SEGMENTS`]/[`MAX_CYLINDER_SEGMENTS`] for the same
/// hostile-input reason [`tessellate_cylinder`] already clamps.
pub fn tessellate_cone(base_center: Vec3, base_radius: f64, height: f64, top_radius: f64, segments: u32) -> TriMesh {
    let n = segments.clamp(MIN_CYLINDER_SEGMENTS, MAX_CYLINDER_SEGMENTS) as usize;
    let top_radius = if top_radius.is_finite() && top_radius > 0.0 { top_radius } else { 0.0 };
    tessellate_radial_solid(base_center, n, base_radius, top_radius, height)
}

/// Fewest sides [`tessellate_pyramid`] will ever build, mirroring real AutoCAD's own documented
/// PYRAMID minimum (`cadcraft_doc::MIN_PYRAMID_SIDES`, duplicated here rather than imported
/// since this crate — `L0` — cannot depend on `cadcraft_doc` — `L1`, see `AGENTS.md`'s layering
/// rule).
pub const MIN_TESS_PYRAMID_SIDES: u32 = 3;
/// Most sides [`tessellate_pyramid`] will ever build, mirroring `cadcraft_doc::MAX_PYRAMID_SIDES`
/// for the same cross-crate-constant reason [`MIN_TESS_PYRAMID_SIDES`]'s own doc comment gives.
pub const MAX_TESS_PYRAMID_SIDES: u32 = 32;

/// Exact tessellation of an upright regular-polygon pyramid/frustum (see
/// `cadcraft_doc::Pyramid3d`'s own doc comment): `sides`-gon base at the given *vertex* radius,
/// and either a matching top ring (frustum, `top_radius > 0`) or a single point apex (true
/// pyramid, `top_radius` ~ `0.0`). Callers pass the already-converted *vertex* (circumscribed)
/// radius (`Pyramid3d::base_vertex_radius`/`top_vertex_radius`), not the raw possibly-inscribed
/// field, since this crate has no notion of `Pyramid3d::circumscribed`.
///
/// **No approximation at all**, unlike [`tessellate_cone`]: a real AutoCAD pyramid's faces
/// already are flat polygons meeting at straight edges — this mesh's vertices sit exactly on the
/// true solid's own corners, the same "flat-faced, exact" category [`tessellate_box`]/
/// [`tessellate_wedge`] are in, not the "curved, approximated" category
/// [`tessellate_cylinder`]/[`tessellate_cone`]/[`tessellate_sphere`]/[`tessellate_torus`] are.
///
/// `sides` is clamped to [`MIN_TESS_PYRAMID_SIDES`]/[`MAX_TESS_PYRAMID_SIDES`] so a
/// corrupted/hostile value never drives an unbounded allocation.
pub fn tessellate_pyramid(base_center: Vec3, sides: u32, base_vertex_radius: f64, top_vertex_radius: f64, height: f64) -> TriMesh {
    let n = sides.clamp(MIN_TESS_PYRAMID_SIDES, MAX_TESS_PYRAMID_SIDES) as usize;
    let top_radius = if top_vertex_radius.is_finite() && top_vertex_radius > 0.0 { top_vertex_radius } else { 0.0 };
    tessellate_radial_solid(base_center, n, base_vertex_radius, top_radius, height)
}

/// Default tube/path sweep segment counts for [`tessellate_torus`]: a 16 (tube) x 32 (path)
/// grid — the path sweep (the torus's own outer silhouette circle) gets the same density
/// [`CYLINDER_SEGMENTS`] already picks for a circle, the tube sweep (the cross-section circle,
/// visually smaller/less noticeable on a typical torus) half that.
pub const TORUS_PATH_SEGMENTS: u32 = 32;
pub const TORUS_TUBE_SEGMENTS: u32 = 16;
/// Defensive clamp bounds for [`tessellate_torus`]'s two segment counts, mirroring
/// [`MIN_CYLINDER_SEGMENTS`]/[`MAX_CYLINDER_SEGMENTS`]'s own hostile-input reasoning.
pub const MIN_TORUS_SEGMENTS: u32 = 8;
/// Capped lower than [`MAX_CYLINDER_SEGMENTS`]'s own 256: a torus's vertex count grows with the
/// *product* of its two segment counts (`6 * path_segments * tube_segments` after
/// [`TriMesh::push_triangles`]'s own un-shared-vertex convention), so both maxed out at once
/// must still stay within [`MAX_MESH_VERTICES`] (`128 * 128 * 6 = 98_304`, comfortably under it).
pub const MAX_TORUS_SEGMENTS: u32 = 128;

/// Approximate tessellation of an upright circular torus (see `cadcraft_doc::Torus3d`'s own doc
/// comment): a `path_segments` x `tube_segments` grid of quads (2 triangles each), no caps (a
/// torus is already a closed surface with no boundary). `radius2 > radius1` (a self-intersecting
/// torus with no centre hole) is handled by the same parametric formula with no special-casing —
/// a legitimate real AutoCAD TORUS, not rejected here, matching `Torus3d::is_valid`'s own
/// acceptance of it.
///
/// Winding is derived directly from the surface's own parametrisation
/// `V(theta, phi) = center + ((r1 + r2*cos(phi))*cos(theta), (r1 + r2*cos(phi))*sin(theta), r2*sin(phi))`:
/// `dV/dtheta x dV/dphi = (r1 + r2*cos(phi)) * r2 * (cos(theta)*cos(phi), sin(theta)*cos(phi), sin(phi))`,
/// i.e. a positive multiple of the true outward unit normal `(cos(theta)*cos(phi),
/// sin(theta)*cos(phi), sin(phi))` whenever `r1 + r2*cos(phi) > 0` (true for the whole surface
/// except possibly a sliver of a self-intersecting torus's innermost ring) — so triangulating in
/// increasing-theta-then-increasing-phi order, as this function does, gives outward-facing
/// winding without needing a separate per-triangle normal check.
///
/// **Disclosed precision limitation**, the same inscribed-polygon-chord category
/// [`tessellate_sphere`]'s own doc comment is in (chorded in both sweep directions — and, unlike
/// a sphere, the tube's own cross-section is a *constant-radius* circle swept along the whole
/// path, so the tube-direction chord error applies uniformly over the whole surface rather than
/// shrinking near the poles the way a sphere's does): at the defaults (32 path segments, 16 tube
/// segments) the volume shortfall is about 3% (confirmed by this module's own
/// `torus_mesh_volume_approaches_analytic_value_as_segments_grow` test, which also confirms the
/// error shrinks as segment counts grow; the analytic torus volume is
/// `2 * pi^2 * radius1 * radius2^2`), a tolerance [`crate::mesh_boolean`]'s own torus-involving
/// tests budget a generous margin above.
///
/// `path_segments`/`tube_segments` are clamped to [`MIN_TORUS_SEGMENTS`]/[`MAX_TORUS_SEGMENTS`]
/// so a corrupted/hostile value never drives an unbounded allocation.
pub fn tessellate_torus(center: Vec3, radius1: f64, radius2: f64, path_segments: u32, tube_segments: u32) -> TriMesh {
    let n = path_segments.clamp(MIN_TORUS_SEGMENTS, MAX_TORUS_SEGMENTS) as usize;
    let m = tube_segments.clamp(MIN_TORUS_SEGMENTS, MAX_TORUS_SEGMENTS) as usize;
    let vertex = |i: usize, j: usize| -> Vec3 {
        let theta = crate::TAU * (i as f64) / (n as f64);
        let phi = crate::TAU * (j as f64) / (m as f64);
        let rr = radius1 + radius2 * phi.cos();
        Vec3::new(center.x + rr * theta.cos(), center.y + rr * theta.sin(), center.z + radius2 * phi.sin())
    };
    let grid: Vec<Vec<Vec3>> = (0..n).map(|i| (0..m).map(|j| vertex(i, j)).collect()).collect();
    let mut mesh = TriMesh::new();
    let mut tris = Vec::with_capacity(n * m * 2);
    for i in 0..n {
        let i2 = (i + 1) % n;
        for j in 0..m {
            let j2 = (j + 1) % m;
            let (a, b, c, d) = (grid[i][j], grid[i2][j], grid[i2][j2], grid[i][j2]);
            tris.push([a, b, d]);
            tris.push([b, c, d]);
        }
    }
    mesh.push_triangles(&tris);
    mesh
}

/// Fewest vertices a simple polygon needs to tessellate at all.
const MIN_POLYGON_VERTICES: usize = 3;
/// Most vertices [`tessellate_polygon_prism`] will ever triangulate: ear-clipping is `O(n^3)`
/// in the worst case (each of up to `n` ear removals re-checks up to `n` remaining vertices for
/// containment), so this bounds that against a hostile/huge outline before doing any of that
/// work — well below [`crate::MAX_MESH_VERTICES`] on its own, chosen for CPU time, not memory.
pub const MAX_POLYGON_PRISM_VERTICES: usize = 400;

/// Twice the signed area of `poly` (the shoelace formula without the final `/2` — only the
/// sign and relative magnitude matter here), positive for a counter-clockwise loop. Returns
/// `0.0` (not a panic) for fewer than 3 points.
fn signed_area2(poly: &[Vec2]) -> f64 {
    if poly.len() < 3 {
        return 0.0;
    }
    let n = poly.len();
    (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            poly[i].x * poly[j].y - poly[j].x * poly[i].y
        })
        .sum()
}

/// `true` when `p` lies inside (or extremely close to an edge/vertex of) triangle `(a, b, c)`,
/// via the standard barycentric-sign test — used by [`tessellate_polygon_prism`]'s ear-clipping
/// to reject a candidate ear that would wrongly cut off another still-remaining vertex.
/// Deliberately generous (treats near-boundary as "inside") so a numerically marginal case is
/// rejected as a non-ear rather than risking an incorrect clip.
fn point_in_or_on_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let d1 = (p.x - b.x) * (a.y - b.y) - (a.x - b.x) * (p.y - b.y);
    let d2 = (p.x - c.x) * (b.y - c.y) - (b.x - c.x) * (p.y - c.y);
    let d3 = (p.x - a.x) * (c.y - a.y) - (c.x - a.x) * (p.y - a.y);
    const EPS: f64 = 1e-9;
    let has_neg = d1 < -EPS || d2 < -EPS || d3 < -EPS;
    let has_pos = d1 > EPS || d2 > EPS || d3 > EPS;
    !(has_neg && has_pos)
}

/// Ear-clipping triangulation of a simple (non-self-intersecting), planar polygon `poly` into
/// `poly.len() - 2` triangles, each a triple of indices into `poly` — the standard, textbook
/// "repeatedly clip a convex vertex whose triangle contains no other remaining vertex" recipe
/// (clean-room; this is the well-known general algorithm, not adapted from any specific
/// codebase). Bounded by [`MAX_POLYGON_PRISM_VERTICES`] before this is ever called, and by its
/// own iteration budget here (`O(n^2)` ear-removal steps, each re-scanning the remaining list),
/// so a numerically degenerate or genuinely self-intersecting input fails cleanly (`None`)
/// rather than looping forever or ever panicking on an out-of-range index.
fn ear_clip(poly: &[Vec2]) -> Option<Vec<[usize; 3]>> {
    let n = poly.len();
    if !(MIN_POLYGON_VERTICES..=MAX_POLYGON_PRISM_VERTICES).contains(&n) {
        return None;
    }
    let area2 = signed_area2(poly);
    if !area2.is_finite() || area2.abs() < 1e-12 {
        return None; // degenerate (zero-area) polygon: no sensible triangulation.
    }
    let ccw = area2 > 0.0;
    let mut remaining: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n.saturating_sub(2));
    let mut stall_guard = 0usize;
    // Each successful clip shrinks `remaining` by one; a full pass with no ear found means the
    // input can't be triangulated this way (degenerate/self-intersecting) — stop rather than loop.
    let max_stalls = n.saturating_mul(n).saturating_add(8);
    while remaining.len() > 3 {
        let m = remaining.len();
        let mut clipped = false;
        for k in 0..m {
            let (ip, ic, inx) = (remaining[(k + m - 1) % m], remaining[k], remaining[(k + 1) % m]);
            let (a, b, c) = (poly.get(ip)?, poly.get(ic)?, poly.get(inx)?);
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            let convex = if ccw { cross > 1e-12 } else { cross < -1e-12 };
            if !convex {
                continue;
            }
            let mut contains_other = false;
            for &idx in &remaining {
                if idx == ip || idx == ic || idx == inx {
                    continue;
                }
                let &p = poly.get(idx)?;
                if point_in_or_on_triangle(p, *a, *b, *c) {
                    contains_other = true;
                    break;
                }
            }
            if contains_other {
                continue;
            }
            tris.push([ip, ic, inx]);
            remaining.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            stall_guard += 1;
            if stall_guard > max_stalls {
                return None;
            }
            // No convex, uncontained ear found anywhere this pass: cannot progress further.
            return None;
        }
    }
    if remaining.len() == 3 {
        tris.push([remaining[0], remaining[1], remaining[2]]);
    }
    Some(tris)
}

/// Exact tessellation of a simple (non-self-intersecting), planar polygon `outline` (in WCS XY,
/// any consistent winding) extruded vertically from `z0` to `z1`: ear-clipping triangulates the
/// flat cap once ([`ear_clip`]), reused for both the bottom and top cap (wound oppositely so
/// each faces outward), and each boundary edge becomes one vertical quad side wall (2
/// triangles, same winding convention [`tessellate_quad_prism`] already uses). No curvature
/// approximation of any kind — every vertex sits exactly on the true solid's own boundary.
/// `None` (not a panic) for fewer than 3 points, a degenerate (zero-area) outline, more than
/// [`MAX_POLYGON_PRISM_VERTICES`] points, or an outline [`ear_clip`] can't triangulate (e.g.
/// genuinely self-intersecting input).
pub fn tessellate_polygon_prism(outline: &[Vec2], z0: f64, z1: f64) -> Option<TriMesh> {
    if !outline.iter().all(|p| p.is_finite()) || !z0.is_finite() || !z1.is_finite() {
        return None;
    }
    let tris = ear_clip(outline)?;
    let lift = |p: Vec2, z: f64| Vec3::new(p.x, p.y, z);
    let mut mesh = TriMesh::new();
    let mut faces = Vec::with_capacity(tris.len() * 2 + outline.len() * 2);
    for t in &tris {
        let (a, b, c) = (outline[t[0]], outline[t[1]], outline[t[2]]);
        // Bottom cap: reversed order faces -Z outward. Top cap: original order faces +Z outward.
        faces.push([lift(a, z0), lift(c, z0), lift(b, z0)]);
        faces.push([lift(a, z1), lift(b, z1), lift(c, z1)]);
    }
    let n = outline.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let (p0, p1) = (outline[i], outline[j]);
        faces.push([lift(p0, z0), lift(p1, z0), lift(p1, z1)]);
        faces.push([lift(p0, z0), lift(p1, z1), lift(p0, z1)]);
    }
    mesh.push_triangles(&faces);
    (!mesh.triangles.is_empty()).then_some(mesh)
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

    // ---------------- WEDGE ----------------

    #[test]
    fn wedge_mesh_is_valid_and_has_exact_volume() {
        // A right-triangular-prism wedge: half the bounding box's volume, exactly (the taper
        // is a straight line, so a wedge's volume is always exactly half its bounding box's).
        let m = tessellate_wedge(Vec3::ZERO, Vec3::new(2.0, 3.0, 4.0));
        assert!(m.is_valid());
        assert_eq!(m.triangles.len(), 8);
        let expected = 0.5 * 2.0 * 3.0 * 4.0;
        assert!((m.volume() - expected).abs() < 1e-9, "wedge volume {} should be exactly {}", m.volume(), expected);
    }

    #[test]
    fn hostile_wedge_inputs_never_panic() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = tessellate_wedge(Vec3::new(bad, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
            let _ = m.is_valid();
        }
    }

    // ---------------- QUAD PRISM (POLYSOLID building block) ----------------

    #[test]
    fn quad_prism_mesh_is_valid_and_has_exact_volume_for_a_rectangle() {
        // A unit-square footprint extruded from z=0 to z=2 is just a 1x1x2 box.
        let p0 = Vec3::new(0.0, 0.0, 0.0);
        let p1 = Vec3::new(1.0, 0.0, 0.0);
        let p2 = Vec3::new(1.0, 1.0, 0.0);
        let p3 = Vec3::new(0.0, 1.0, 0.0);
        let m = tessellate_quad_prism(p0, p1, p2, p3, 0.0, 2.0);
        assert!(m.is_valid());
        assert_eq!(m.triangles.len(), 12);
        assert!((m.volume() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn hostile_quad_prism_inputs_never_panic() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = tessellate_quad_prism(Vec3::new(bad, 0.0, 0.0), Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, bad, 1.0);
            let _ = m.is_valid();
        }
    }

    // ---------------- SPHERE ----------------

    #[test]
    fn sphere_mesh_volume_approaches_analytic_value_as_segments_grow() {
        let r = 2.0;
        let analytic = 4.0 / 3.0 * std::f64::consts::PI * r * r * r;
        let coarse = tessellate_sphere(Vec3::ZERO, r, 8, 4);
        let fine = tessellate_sphere(Vec3::ZERO, r, SPHERE_LON_SEGMENTS, SPHERE_LAT_SEGMENTS);
        assert!(coarse.is_valid() && fine.is_valid());
        let err_coarse = (coarse.volume() - analytic).abs() / analytic;
        let err_fine = (fine.volume() - analytic).abs() / analytic;
        assert!(err_fine < err_coarse, "more segments must approximate the true sphere better");
        assert!(err_fine < 0.04, "default sphere tessellation should be within 4% of the analytic volume, got {err_fine}");
    }

    #[test]
    fn hostile_sphere_inputs_never_panic_and_stay_bounded() {
        for n in [0, 1, u32::MAX] {
            let m = tessellate_sphere(Vec3::ZERO, 1.0, n, n);
            assert!(m.is_valid());
        }
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = tessellate_sphere(Vec3::new(bad, 0.0, 0.0), bad, 16, 8);
            let _ = m.is_valid();
        }
    }

    // ---------------- CONE ----------------

    #[test]
    fn cone_mesh_volume_approaches_analytic_true_cone_value() {
        let (r, h) = (2.0, 5.0);
        let analytic = std::f64::consts::PI * r * r * h / 3.0;
        let coarse = tessellate_cone(Vec3::ZERO, r, h, 0.0, 8);
        let fine = tessellate_cone(Vec3::ZERO, r, h, 0.0, 128);
        assert!(coarse.is_valid() && fine.is_valid());
        let err_coarse = (coarse.volume() - analytic).abs() / analytic;
        let err_fine = (fine.volume() - analytic).abs() / analytic;
        assert!(err_fine < err_coarse);
        assert!(err_fine < 0.001, "128-gon cone should be within 0.1% of the analytic volume, got {err_fine}");
    }

    #[test]
    fn cone_frustum_mesh_volume_matches_analytic_frustum_formula() {
        let (r1, r2, h) = (2.0, 1.0, 3.0);
        let analytic = std::f64::consts::PI * h / 3.0 * (r1 * r1 + r1 * r2 + r2 * r2);
        let m = tessellate_cone(Vec3::ZERO, r1, h, r2, CONE_SEGMENTS);
        assert!(m.is_valid());
        let err = (m.volume() - analytic).abs() / analytic;
        assert!(err < 0.01, "frustum volume {} should be near analytic {}, err {}", m.volume(), analytic, err);
    }

    #[test]
    fn hostile_cone_inputs_never_panic() {
        for n in [0, 1, u32::MAX] {
            let m = tessellate_cone(Vec3::ZERO, 1.0, 1.0, 0.0, n);
            assert!(m.is_valid());
        }
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = tessellate_cone(Vec3::new(bad, 0.0, 0.0), bad, bad, bad, 16);
            let _ = m.is_valid();
        }
    }

    // ---------------- PYRAMID ----------------

    #[test]
    fn pyramid_mesh_volume_is_exact_for_a_true_apex_pyramid() {
        // A regular n-gon pyramid's volume is exactly (base area) * height / 3, with no
        // tessellation error at all (flat-faced, see the function's own doc comment).
        let (n, r, h) = (6u32, 2.0, 5.0);
        let base_area = 0.5 * (n as f64) * r * r * (std::f64::consts::TAU / n as f64).sin();
        let analytic = base_area * h / 3.0;
        let m = tessellate_pyramid(Vec3::ZERO, n, r, 0.0, h);
        assert!(m.is_valid());
        assert!((m.volume() - analytic).abs() / analytic < 1e-9, "pyramid volume {} should exactly match {}", m.volume(), analytic);
    }

    #[test]
    fn pyramid_frustum_mesh_volume_is_exact() {
        let (n, r1, r2, h) = (4u32, 2.0, 1.0, 3.0);
        let area = |r: f64| 0.5 * (n as f64) * r * r * (std::f64::consts::TAU / n as f64).sin();
        let (a1, a2) = (area(r1), area(r2));
        // Standard frustum-volume formula for similar polygons: h/3 * (A1 + A2 + sqrt(A1*A2)).
        let analytic = h / 3.0 * (a1 + a2 + (a1 * a2).sqrt());
        let m = tessellate_pyramid(Vec3::ZERO, n, r1, r2, h);
        assert!(m.is_valid());
        assert!((m.volume() - analytic).abs() / analytic < 1e-9);
    }

    #[test]
    fn hostile_pyramid_inputs_never_panic_and_stay_bounded() {
        for n in [0, 1, 2, u32::MAX] {
            let m = tessellate_pyramid(Vec3::ZERO, n, 1.0, 0.0, 1.0);
            assert!(m.is_valid());
            assert!(m.triangles.len() <= 4 * MAX_TESS_PYRAMID_SIDES as usize);
        }
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = tessellate_pyramid(Vec3::new(bad, 0.0, 0.0), 5, bad, bad, bad);
            let _ = m.is_valid();
        }
    }

    // ---------------- TORUS ----------------

    #[test]
    fn torus_mesh_volume_approaches_analytic_value_as_segments_grow() {
        let (r1, r2) = (3.0, 1.0);
        let analytic = 2.0 * std::f64::consts::PI * std::f64::consts::PI * r1 * r2 * r2;
        let coarse = tessellate_torus(Vec3::ZERO, r1, r2, 8, 8);
        let fine = tessellate_torus(Vec3::ZERO, r1, r2, TORUS_PATH_SEGMENTS, TORUS_TUBE_SEGMENTS);
        assert!(coarse.is_valid() && fine.is_valid());
        let err_coarse = (coarse.volume() - analytic).abs() / analytic;
        let err_fine = (fine.volume() - analytic).abs() / analytic;
        assert!(err_fine < err_coarse, "more segments must approximate the true torus better");
        assert!(err_fine < 0.04, "default torus tessellation should be within 4% of the analytic volume, got {err_fine}");
    }

    #[test]
    fn torus_mesh_handles_self_intersecting_case_without_panicking() {
        // radius2 > radius1: a legitimate self-intersecting AutoCAD torus with no centre hole.
        let m = tessellate_torus(Vec3::ZERO, 1.0, 2.0, 32, 16);
        assert!(m.is_valid());
        assert!(m.volume() > 0.0);
    }

    #[test]
    fn hostile_torus_inputs_never_panic_and_stay_bounded() {
        for n in [0, 1, u32::MAX] {
            let m = tessellate_torus(Vec3::ZERO, 1.0, 0.5, n, n);
            assert!(m.is_valid());
            assert!(m.triangles.len() <= 2 * MAX_TORUS_SEGMENTS as usize * MAX_TORUS_SEGMENTS as usize * 2);
        }
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = tessellate_torus(Vec3::new(bad, 0.0, 0.0), bad, bad, 16, 8);
            let _ = m.is_valid();
        }
    }

    // ---------------- POLYGON PRISM (POLYSOLID footprint extrusion) ----------------

    #[test]
    fn polygon_prism_square_has_exact_box_volume() {
        let outline = vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let m = tessellate_polygon_prism(&outline, 0.0, 2.0).expect("a square must triangulate");
        assert!(m.is_valid());
        assert!((m.volume() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn polygon_prism_l_shape_ribbon_has_exact_volume() {
        // An L-shaped outline: a 2x2 square with its top-right 1x1 corner missing, extruded.
        // Exact area = 2*2 - 1*1 = 3.
        let outline =
            vec![Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0), Vec2::new(2.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 2.0), Vec2::new(0.0, 2.0)];
        let m = tessellate_polygon_prism(&outline, 0.0, 3.0).expect("an L-shape must triangulate");
        assert!(m.is_valid());
        assert!((m.volume() - 3.0 * 3.0).abs() < 1e-9, "L-shape prism volume {} should be exactly 9.0", m.volume());
    }

    #[test]
    fn polygon_prism_accepts_either_winding_direction() {
        let ccw = vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let mut cw = ccw.clone();
        cw.reverse();
        let m_ccw = tessellate_polygon_prism(&ccw, 0.0, 1.0).expect("CCW must triangulate");
        let m_cw = tessellate_polygon_prism(&cw, 0.0, 1.0).expect("CW must triangulate");
        assert!((m_ccw.volume() - 1.0).abs() < 1e-9);
        assert!((m_cw.volume() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn hostile_polygon_prism_inputs_never_panic() {
        // Too few points, degenerate (collinear/zero-area), oversized, and non-finite.
        assert!(tessellate_polygon_prism(&[Vec2::ZERO, Vec2::new(1.0, 0.0)], 0.0, 1.0).is_none());
        assert!(
            tessellate_polygon_prism(&[Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(2.0, 0.0)], 0.0, 1.0).is_none(),
            "collinear (zero-area) triangle has no sensible triangulation"
        );
        let huge: Vec<Vec2> = (0..(MAX_POLYGON_PRISM_VERTICES + 1)).map(|i| Vec2::new(i as f64, (i % 2) as f64)).collect();
        assert!(tessellate_polygon_prism(&huge, 0.0, 1.0).is_none());
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let outline = vec![Vec2::new(bad, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
            let _ = tessellate_polygon_prism(&outline, bad, 1.0);
        }
    }
}
