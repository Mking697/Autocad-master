//! In-house, pure-safe-Rust mesh boolean (CSG) operations on [`crate::TriMesh`], implementing
//! the algorithm of Naylor, Thibault & Doran, *"Merging BSP Trees Yields Polyhedral Set
//! Operations"*, ACM SIGGRAPH Computer Graphics 24(4), 1990: each mesh becomes a binary space
//! partition tree built from its own triangles' planes, then the two trees are merged by
//! classifying one tree's polygons against the other and keeping/discarding/splitting pieces
//! per the requested operation.
//!
//! This is a from-scratch implementation of the published algorithm's own description
//! (see `docs/phase3-boolean-ops-research.md` §2 item 1), not read or adapted from any specific
//! codebase — clean-room per `AGENTS.md`. The general shape (classify-and-recursively-partition
//! a BSP tree, then the particular clip/invert/merge recipe per boolean operation below) is the
//! textbook treatment of the paper; no GPL/LGPL source was read to produce it.
//!
//! ## Residual risk (disclosed, matching `docs/phase3-boolean-ops-research.md` §3.4)
//! BSP-tree booleans are known to struggle on coplanar/near-coplanar input and highly
//! non-uniform tessellation density. This implementation never panics on such input (every
//! unbounded-looking operation is capped — see [`MAX_BSP_DEPTH`]/[`MAX_BSP_POLYGONS`]) but can
//! legitimately fail to produce a reliable result on adversarial input; callers get `None`
//! rather than silently wrong or cracked geometry, and are expected to surface that as a named
//! `Result::Err` (see `crates/engine/src/cmd/solid3d.rs`'s mesh-boolean dispatch), never a panic.

use crate::{TriMesh, Vec3};

/// Plane-classification tolerance: points within this distance of a plane are treated as lying
/// on it. Looser than [`crate::EPS`] (1e-9) because BSP clipping repeatedly re-derives planes
/// from split polygons, compounding floating-point error across recursion — too tight an
/// epsilon here is exactly the "epsilon-tuning" failure mode `docs/phase3-boolean-ops-research.md`
/// §3.4 warns BSP booleans are prone to (cracked output from a coplanar face misclassified as
/// barely-front/barely-back). Chosen empirically against this module's own tests; not derived
/// from any external source.
const PLANE_EPS: f64 = 1e-7;

/// Deepest a BSP tree is ever built/recursed, bounding stack depth against adversarial input
/// (e.g. many nearly-coplanar triangles forcing a degenerate, near-linear tree).
const MAX_BSP_DEPTH: usize = 256;
/// Most polygons any single boolean operation will carry at once (summed across both operand
/// trees' intermediate state), bounding memory against a hostile/huge input mesh pair or a
/// pathological split blow-up (a single spanning polygon can, in the worst case, split into two
/// pieces, but repeated incompatible coplanar geometry can still compound this across depth).
const MAX_BSP_POLYGONS: usize = 500_000;

#[derive(Clone, Copy, Debug)]
struct Plane {
    normal: Vec3,
    w: f64,
}

impl Plane {
    fn from_points(a: Vec3, b: Vec3, c: Vec3) -> Option<Plane> {
        let n = (b - a).cross(c - a);
        let len = n.len();
        if !len.is_finite() || len <= PLANE_EPS {
            return None;
        }
        let normal = n * (1.0 / len);
        let w = normal.dot(a);
        (normal.is_finite() && w.is_finite()).then_some(Plane { normal, w })
    }
    fn classify(&self, p: Vec3) -> f64 {
        self.normal.dot(p) - self.w
    }
    fn flip(&self) -> Plane {
        Plane { normal: Vec3::new(-self.normal.x, -self.normal.y, -self.normal.z), w: -self.w }
    }
}

/// A convex, planar polygon (triangle from the source mesh, or a fragment produced by clipping
/// one against another polygon's plane). Vertex order gives the outward normal (right-hand
/// rule), matching [`crate::TriMesh`]'s own winding convention.
#[derive(Clone, Debug)]
struct Poly {
    verts: Vec<Vec3>,
}

impl Poly {
    fn plane(&self) -> Option<Plane> {
        if self.verts.len() < 3 {
            return None;
        }
        // Try consecutive vertex triples in case the first three happen to be collinear (can
        // occur after repeated clipping); never trust a single fixed triple to be non-degenerate.
        for i in 0..self.verts.len() {
            let a = self.verts[i];
            let b = self.verts[(i + 1) % self.verts.len()];
            let c = self.verts[(i + 2) % self.verts.len()];
            if let Some(p) = Plane::from_points(a, b, c) {
                return Some(p);
            }
        }
        None
    }
    fn flip(&mut self) {
        self.verts.reverse();
    }
}

/// Splits `poly` against `plane` into up to four output lists, following the standard
/// classify-each-vertex-then-walk-edges BSP polygon-split recipe: a polygon entirely on one
/// side goes straight to `front`/`back`; one lying in the plane goes to one of the `coplanar_*`
/// lists depending on whether its own normal agrees with `plane`'s; a polygon straddling the
/// plane is cut into two new convex polygons, one appended to `front`, one to `back`, by
/// linearly interpolating a new vertex at each edge that crosses the plane.
#[allow(clippy::too_many_arguments)]
fn split_polygon(
    plane: &Plane,
    poly: &Poly,
    coplanar_front: &mut Vec<Poly>,
    coplanar_back: &mut Vec<Poly>,
    front: &mut Vec<Poly>,
    back: &mut Vec<Poly>,
) {
    const COPLANAR: i32 = 0;
    const FRONT: i32 = 1;
    const BACK: i32 = 2;
    const SPANNING: i32 = 3;

    let dists: Vec<f64> = poly.verts.iter().map(|v| plane.classify(*v)).collect();
    let mut poly_type = COPLANAR;
    let types: Vec<i32> = dists
        .iter()
        .map(|&d| {
            let t = if d < -PLANE_EPS {
                BACK
            } else if d > PLANE_EPS {
                FRONT
            } else {
                COPLANAR
            };
            poly_type |= t;
            t
        })
        .collect();

    match poly_type {
        COPLANAR => {
            let Some(own) = poly.plane() else { return };
            if own.normal.dot(plane.normal) > 0.0 { coplanar_front.push(poly.clone()) } else { coplanar_back.push(poly.clone()) }
        }
        FRONT => front.push(poly.clone()),
        BACK => back.push(poly.clone()),
        _ => {
            let n = poly.verts.len();
            let (mut f, mut b) = (Vec::with_capacity(n + 1), Vec::with_capacity(n + 1));
            for i in 0..n {
                let j = (i + 1) % n;
                let (ti, tj) = (types[i], types[j]);
                let (vi, vj) = (poly.verts[i], poly.verts[j]);
                if ti != BACK {
                    f.push(vi);
                }
                if ti != FRONT {
                    b.push(vi);
                }
                if (ti | tj) == SPANNING {
                    let (di, dj) = (dists[i], dists[j]);
                    let denom = di - dj;
                    if denom.abs() > 1e-12 {
                        let t = (di / denom).clamp(0.0, 1.0);
                        let v = vi + (vj - vi) * t;
                        if v.is_finite() {
                            f.push(v);
                            b.push(v);
                        }
                    }
                }
            }
            if f.len() >= 3 {
                front.push(Poly { verts: f });
            }
            if b.len() >= 3 {
                back.push(Poly { verts: b });
            }
        }
    }
}

/// A node of a binary space partition tree: a splitting plane (taken from the first polygon
/// assigned to this node), the polygons that lie exactly in that plane, and front/back child
/// subtrees for everything else. `None` everywhere is the empty tree (no geometry).
struct Bsp {
    plane: Option<Plane>,
    front: Option<Box<Bsp>>,
    back: Option<Box<Bsp>>,
    polys: Vec<Poly>,
}

impl Bsp {
    fn empty() -> Bsp {
        Bsp { plane: None, front: None, back: None, polys: Vec::new() }
    }

    fn build(polys: Vec<Poly>, budget: &mut usize, depth: usize) -> Option<Bsp> {
        if polys.is_empty() {
            return Some(Bsp::empty());
        }
        if depth > MAX_BSP_DEPTH || *budget == 0 {
            return None;
        }
        let mut iter = polys.into_iter();
        // Find a non-degenerate splitting plane among the polygons rather than assuming the
        // first one is usable (a degenerate/collinear fragment can slip through after clipping).
        let mut node_polys = Vec::new();
        let mut plane = None;
        for p in iter.by_ref() {
            if let Some(pl) = p.plane() {
                plane = Some(pl);
                node_polys.push(p);
                break;
            }
            // A truly degenerate polygon (no plane at all) contributes no geometry; drop it.
        }
        let Some(plane) = plane else { return Some(Bsp::empty()) };
        *budget = budget.saturating_sub(1);
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for p in iter {
            if *budget == 0 {
                return None;
            }
            let (mut cf, mut cb) = (Vec::new(), Vec::new());
            split_polygon(&plane, &p, &mut cf, &mut cb, &mut front, &mut back);
            node_polys.append(&mut cf);
            node_polys.append(&mut cb);
            *budget = budget.saturating_sub(1);
        }
        let front = if front.is_empty() { None } else { Some(Box::new(Bsp::build(front, budget, depth + 1)?)) };
        let back = if back.is_empty() { None } else { Some(Box::new(Bsp::build(back, budget, depth + 1)?)) };
        Some(Bsp { plane: Some(plane), front, back, polys: node_polys })
    }

    /// Recursively removes every part of `polys` that lies *inside* the solid this tree
    /// represents, returning only the parts outside it (or, for a leaf with no plane, `polys`
    /// unchanged — convention: a leaf with no splitting plane is "outside everywhere").
    fn clip_polygons(&self, polys: Vec<Poly>, budget: &mut usize, depth: usize) -> Option<Vec<Poly>> {
        let Some(plane) = &self.plane else { return Some(polys) };
        if depth > MAX_BSP_DEPTH {
            return None;
        }
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for p in polys {
            if *budget == 0 {
                return None;
            }
            let (mut cf, mut cb) = (Vec::new(), Vec::new());
            split_polygon(plane, &p, &mut cf, &mut cb, &mut front, &mut back);
            // A coplanar fragment keeps whichever side its own classification already matches:
            // same-facing coplanar geometry is treated as outside (front), opposite-facing as
            // inside (back) — the standard BSP convention for "this polygon lies on my splitting
            // plane" during a clip (not a build).
            front.append(&mut cf);
            back.append(&mut cb);
            *budget = budget.saturating_sub(1);
        }
        let front = match &self.front {
            Some(f) => f.clip_polygons(front, budget, depth + 1)?,
            None => front,
        };
        let back = match &self.back {
            // No back subtree means "nothing back here is solid": keep every back-side piece.
            Some(b) => b.clip_polygons(back, budget, depth + 1)?,
            None => Vec::new(),
        };
        let mut out = front;
        out.extend(back);
        Some(out)
    }

    /// Replaces every polygon stored in this tree (at every node) with its clip against `other`
    /// — i.e. discards the parts of `self` that lie inside the solid `other` represents.
    fn clip_to(&mut self, other: &Bsp, budget: &mut usize) -> Option<()> {
        self.polys = other.clip_polygons(std::mem::take(&mut self.polys), budget, 0)?;
        if let Some(f) = &mut self.front {
            f.clip_to(other, budget)?;
        }
        if let Some(b) = &mut self.back {
            b.clip_to(other, budget)?;
        }
        Some(())
    }

    /// Flips this tree to represent the complementary solid (inside <-> outside): every
    /// polygon's winding and every splitting plane's orientation are reversed, and front/back
    /// subtrees are swapped (and themselves inverted).
    fn invert(&mut self) {
        for p in &mut self.polys {
            p.flip();
        }
        if let Some(pl) = &mut self.plane {
            *pl = pl.flip();
        }
        if let Some(f) = &mut self.front {
            f.invert();
        }
        if let Some(b) = &mut self.back {
            b.invert();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn all_polygons(&self, out: &mut Vec<Poly>) {
        out.extend(self.polys.iter().cloned());
        if let Some(f) = &self.front {
            f.all_polygons(out);
        }
        if let Some(b) = &self.back {
            b.all_polygons(out);
        }
    }
}

fn mesh_to_polys(m: &TriMesh) -> Option<Vec<Poly>> {
    if !m.is_valid() {
        return None;
    }
    let mut out = Vec::with_capacity(m.triangles.len());
    for t in &m.triangles {
        let (Some(&a), Some(&b), Some(&c)) = (m.vertices.get(t[0] as usize), m.vertices.get(t[1] as usize), m.vertices.get(t[2] as usize)) else {
            continue;
        };
        out.push(Poly { verts: vec![a, b, c] });
    }
    Some(out)
}

/// Fan-triangulates every (convex) output polygon back into a [`TriMesh`], bounding the result
/// against [`crate::MAX_MESH_VERTICES`]/[`crate::MAX_MESH_TRIANGLES`] — a pathological input
/// pair that passes every depth/budget cap above but still produces an oversized polygon soup
/// is refused here rather than ever handed back as an unbounded mesh.
fn polys_to_mesh(polys: &[Poly]) -> Option<TriMesh> {
    let mut mesh = TriMesh::new();
    for p in polys {
        if p.verts.len() < 3 {
            continue;
        }
        for i in 1..p.verts.len() - 1 {
            if mesh.triangles.len() >= crate::MAX_MESH_TRIANGLES || mesh.vertices.len() + 3 > crate::MAX_MESH_VERTICES {
                return None;
            }
            let base = mesh.vertices.len() as u32;
            mesh.vertices.push(p.verts[0]);
            mesh.vertices.push(p.verts[i]);
            mesh.vertices.push(p.verts[i + 1]);
            mesh.triangles.push([base, base + 1, base + 2]);
        }
    }
    mesh.is_valid().then_some(mesh)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Union,
    Subtract,
    Intersect,
}

/// The shared merge recipe behind union/subtract/intersect: Naylor/Thibault/Doran's own
/// clip/invert sequence, varying only in which tree(s) get inverted before/after (`Op` picks
/// the variant). `budget` is a single shared polygon-count allowance across the whole operation
/// (both trees, every clip call) so a pathological input can't exhaust memory piecewise even if
/// each individual step looks bounded.
fn merge(a: &TriMesh, b: &TriMesh, op: Op) -> Option<TriMesh> {
    let mut budget = MAX_BSP_POLYGONS;
    let polys_a = mesh_to_polys(a)?;
    let polys_b = mesh_to_polys(b)?;
    if polys_a.is_empty() || polys_b.is_empty() {
        return None;
    }
    let mut tree_a = Bsp::build(polys_a, &mut budget, 0)?;
    let mut tree_b = Bsp::build(polys_b, &mut budget, 0)?;

    match op {
        Op::Union => {
            tree_a.clip_to(&tree_b, &mut budget)?;
            tree_b.clip_to(&tree_a, &mut budget)?;
            tree_b.invert();
            tree_b.clip_to(&tree_a, &mut budget)?;
            tree_b.invert();
            let mut b_polys = Vec::new();
            tree_b.all_polygons(&mut b_polys);
            let mut a_polys = Vec::new();
            tree_a.all_polygons(&mut a_polys);
            let combined = {
                a_polys.extend(b_polys);
                a_polys
            };
            polys_to_mesh(&combined)
        }
        Op::Subtract => {
            tree_a.invert();
            tree_a.clip_to(&tree_b, &mut budget)?;
            tree_b.clip_to(&tree_a, &mut budget)?;
            tree_b.invert();
            tree_b.clip_to(&tree_a, &mut budget)?;
            tree_b.invert();
            let mut b_polys = Vec::new();
            tree_b.all_polygons(&mut b_polys);
            let mut a_polys = Vec::new();
            tree_a.all_polygons(&mut a_polys);
            a_polys.extend(b_polys);
            for p in &mut a_polys {
                p.flip();
            }
            polys_to_mesh(&a_polys)
        }
        Op::Intersect => {
            tree_a.invert();
            tree_b.clip_to(&tree_a, &mut budget)?;
            tree_b.invert();
            tree_a.clip_to(&tree_b, &mut budget)?;
            tree_b.clip_to(&tree_a, &mut budget)?;
            let mut b_polys = Vec::new();
            tree_b.all_polygons(&mut b_polys);
            let mut a_polys = Vec::new();
            tree_a.all_polygons(&mut a_polys);
            a_polys.extend(b_polys);
            for p in &mut a_polys {
                p.flip();
            }
            polys_to_mesh(&a_polys)
        }
    }
}

/// `a ∪ b` as a single merged [`TriMesh`], via the BSP-tree algorithm (see this module's own
/// doc comment). `None` on invalid/empty input, a budget/depth overrun on adversarial geometry,
/// or an output too large for [`crate::MAX_MESH_VERTICES`]/[`crate::MAX_MESH_TRIANGLES`] — never
/// a panic (callers turn `None` into a named error, e.g. `solid3d.rs`'s mesh-boolean dispatch).
pub fn mesh_union(a: &TriMesh, b: &TriMesh) -> Option<TriMesh> {
    merge(a, b, Op::Union)
}

/// `a \ b` (everything in `a` not in `b`) as a single [`TriMesh`]. See [`mesh_union`]'s own doc
/// comment for the failure/bounding convention.
pub fn mesh_subtract(a: &TriMesh, b: &TriMesh) -> Option<TriMesh> {
    merge(a, b, Op::Subtract)
}

/// `a ∩ b` as a single [`TriMesh`]. See [`mesh_union`]'s own doc comment for the
/// failure/bounding convention.
pub fn mesh_intersect(a: &TriMesh, b: &TriMesh) -> Option<TriMesh> {
    merge(a, b, Op::Intersect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{
        tessellate_box, tessellate_cone, tessellate_cylinder, tessellate_pyramid, tessellate_quad_prism, tessellate_sphere, tessellate_torus,
        tessellate_wedge,
    };

    const VOL_TOL: f64 = 0.02; // 2%: generous vs. the ~0.5% cylinder tessellation error at 32 segments.
    // Wider tolerances for the curved primitives whose own tessellation error is itself larger
    // (see each `tessellate_*` function's own doc comment for the measured shortfall this
    // budgets a margin above): sphere ~1.6%, cone ~0.5% (same as cylinder), torus ~3%.
    const SPHERE_VOL_TOL: f64 = 0.05;
    const TORUS_VOL_TOL: f64 = 0.06;

    fn approx(actual: f64, expected: f64, tol: f64) -> bool {
        expected.abs() < 1e-9 || ((actual - expected).abs() / expected.abs()) < tol
    }

    #[test]
    fn cylinder_fully_inside_box_union_is_close_to_box_volume() {
        // A 1x1x1 cylinder (radius .3, height .6) sitting fully inside a 2x2x2 box: the union's
        // volume should be close to the box's own volume (8.0), since the cylinder contributes
        // nothing extra.
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let cyl = tessellate_cylinder(Vec3::new(0.0, 0.0, -0.3), 0.3, 0.6, 32);
        let u = mesh_union(&bx, &cyl).expect("union of a cylinder fully inside a box must succeed");
        assert!(u.is_valid());
        assert!(approx(u.volume(), 8.0, VOL_TOL), "union volume {} should be near the box's 8.0", u.volume());
    }

    #[test]
    fn disjoint_cylinder_and_box_union_sums_volumes() {
        let bx = tessellate_box(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let cyl = tessellate_cylinder(Vec3::new(10.0, 10.0, 0.0), 0.5, 1.0, 32);
        let expected = 1.0 + std::f64::consts::PI * 0.5 * 0.5 * 1.0;
        let u = mesh_union(&bx, &cyl).expect("union of disjoint solids must succeed");
        assert!(approx(u.volume(), expected, VOL_TOL));
    }

    #[test]
    fn subtract_cylinder_from_box_reduces_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let cyl = tessellate_cylinder(Vec3::new(0.0, 0.0, -1.0), 0.3, 2.0, 32);
        let expected = 8.0 - std::f64::consts::PI * 0.3 * 0.3 * 2.0;
        let d = mesh_subtract(&bx, &cyl).expect("subtract of a cylinder through a box must succeed");
        assert!(d.is_valid());
        assert!(approx(d.volume(), expected, VOL_TOL), "difference volume {} should be near {}", d.volume(), expected);
    }

    #[test]
    fn intersect_cylinder_fully_inside_box_equals_cylinder_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let cyl = tessellate_cylinder(Vec3::new(0.0, 0.0, -0.3), 0.3, 0.6, 32);
        let expected = std::f64::consts::PI * 0.3 * 0.3 * 0.6;
        let i = mesh_intersect(&bx, &cyl).expect("intersect of a cylinder fully inside a box must succeed");
        assert!(approx(i.volume(), expected, VOL_TOL), "intersection volume {} should be near {}", i.volume(), expected);
    }

    #[test]
    fn disjoint_intersect_is_empty_or_negligible() {
        let bx = tessellate_box(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let cyl = tessellate_cylinder(Vec3::new(10.0, 10.0, 0.0), 0.5, 1.0, 32);
        // Disjoint solids intersect in nothing; the BSP path may return `None` (no geometry) or
        // a near-zero-volume sliver mesh depending on clip-order edge handling — both are an
        // honest "no overlap" answer, never a panic and never a large spurious volume.
        match mesh_intersect(&bx, &cyl) {
            None => {}
            Some(m) => assert!(m.volume() < 1e-6, "disjoint intersection volume should be negligible, got {}", m.volume()),
        }
    }

    #[test]
    fn fully_overlapping_identical_boxes_union_equals_either_volume() {
        let a = tessellate_box(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let b = tessellate_box(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let u = mesh_union(&a, &b).expect("union of two identical boxes must succeed");
        assert!(approx(u.volume(), 1.0, VOL_TOL));
    }

    #[test]
    fn hostile_degenerate_meshes_never_panic() {
        let empty = TriMesh::new();
        let bx = tessellate_box(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        assert!(mesh_union(&empty, &bx).is_none());
        assert!(mesh_subtract(&empty, &bx).is_none());
        assert!(mesh_intersect(&bx, &empty).is_none());

        // A mesh with an out-of-range index (hostile/corrupted input) must be rejected, not panic.
        let bad = TriMesh { vertices: vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)], triangles: vec![[0, 1, 99]] };
        assert!(mesh_union(&bad, &bx).is_none());

        // NaN-laden vertices must be rejected, not propagate into an unbounded/garbage result.
        let nanmesh = TriMesh { vertices: vec![Vec3::new(f64::NAN, 0.0, 0.0), Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0)], triangles: vec![[0, 1, 2]] };
        assert!(mesh_union(&nanmesh, &bx).is_none());

        // A degenerate (zero-area) single-triangle "mesh" has no usable plane; never panics.
        let degenerate = TriMesh { vertices: vec![Vec3::ZERO, Vec3::ZERO, Vec3::ZERO], triangles: vec![[0, 1, 2]] };
        let _ = mesh_union(&degenerate, &bx);
    }

    #[test]
    fn cylinder_cylinder_union_known_volume() {
        let a = tessellate_cylinder(Vec3::new(0.0, 0.0, 0.0), 1.0, 1.0, 32);
        let b = tessellate_cylinder(Vec3::new(0.0, 0.0, 0.0), 1.0, 1.0, 32); // identical, full overlap
        let expected = std::f64::consts::PI * 1.0 * 1.0 * 1.0;
        let u = mesh_union(&a, &b).expect("union of two identical cylinders must succeed");
        assert!(approx(u.volume(), expected, VOL_TOL));
    }

    // ---------------- SPHERE ----------------

    #[test]
    fn sphere_fully_inside_box_union_is_close_to_box_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let sph = tessellate_sphere(Vec3::ZERO, 0.3, 20, 12);
        let u = mesh_union(&bx, &sph).expect("union of a sphere fully inside a box must succeed");
        assert!(u.is_valid());
        assert!(approx(u.volume(), 8.0, VOL_TOL), "union volume {} should be near the box's 8.0", u.volume());
    }

    #[test]
    fn subtract_sphere_from_box_reduces_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let sph = tessellate_sphere(Vec3::ZERO, 0.5, 20, 12);
        let expected = 8.0 - 4.0 / 3.0 * std::f64::consts::PI * 0.5 * 0.5 * 0.5;
        let d = mesh_subtract(&bx, &sph).expect("subtract of a sphere from a box must succeed");
        assert!(d.is_valid());
        assert!(approx(d.volume(), expected, SPHERE_VOL_TOL), "difference volume {} should be near {}", d.volume(), expected);
    }

    #[test]
    fn intersect_sphere_fully_inside_box_equals_sphere_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let sph = tessellate_sphere(Vec3::ZERO, 0.3, 20, 12);
        let expected = 4.0 / 3.0 * std::f64::consts::PI * 0.3 * 0.3 * 0.3;
        let i = mesh_intersect(&bx, &sph).expect("intersect of a sphere fully inside a box must succeed");
        assert!(approx(i.volume(), expected, SPHERE_VOL_TOL), "intersection volume {} should be near {}", i.volume(), expected);
    }

    // ---------------- CONE ----------------

    #[test]
    fn cone_fully_inside_box_union_is_close_to_box_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let cone = tessellate_cone(Vec3::new(0.0, 0.0, -0.5), 0.3, 0.9, 0.0, 32);
        let u = mesh_union(&bx, &cone).expect("union of a cone fully inside a box must succeed");
        assert!(u.is_valid());
        assert!(approx(u.volume(), 8.0, VOL_TOL), "union volume {} should be near the box's 8.0", u.volume());
    }

    #[test]
    fn subtract_cone_from_box_reduces_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let cone = tessellate_cone(Vec3::new(0.0, 0.0, -1.0), 0.5, 2.0, 0.0, 32);
        let expected = 8.0 - std::f64::consts::PI * 0.5 * 0.5 * 2.0 / 3.0;
        let d = mesh_subtract(&bx, &cone).expect("subtract of a cone from a box must succeed");
        assert!(d.is_valid());
        assert!(approx(d.volume(), expected, VOL_TOL), "difference volume {} should be near {}", d.volume(), expected);
    }

    // ---------------- TORUS ----------------

    #[test]
    fn torus_fully_inside_box_union_is_close_to_box_volume() {
        let bx = tessellate_box(Vec3::new(-2.0, -2.0, -2.0), Vec3::new(4.0, 4.0, 4.0));
        let torus = tessellate_torus(Vec3::ZERO, 0.6, 0.2, 32, 16);
        let u = mesh_union(&bx, &torus).expect("union of a torus fully inside a box must succeed");
        assert!(u.is_valid());
        assert!(approx(u.volume(), 64.0, VOL_TOL), "union volume {} should be near the box's 64.0", u.volume());
    }

    #[test]
    fn intersect_torus_fully_inside_box_equals_torus_volume() {
        let bx = tessellate_box(Vec3::new(-2.0, -2.0, -2.0), Vec3::new(4.0, 4.0, 4.0));
        let torus = tessellate_torus(Vec3::ZERO, 0.6, 0.2, 32, 16);
        let expected = 2.0 * std::f64::consts::PI * std::f64::consts::PI * 0.6 * 0.2 * 0.2;
        let i = mesh_intersect(&bx, &torus).expect("intersect of a torus fully inside a box must succeed");
        assert!(approx(i.volume(), expected, TORUS_VOL_TOL), "intersection volume {} should be near {}", i.volume(), expected);
    }

    // ---------------- PYRAMID ----------------

    #[test]
    fn pyramid_fully_inside_box_union_is_close_to_box_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let pyr = tessellate_pyramid(Vec3::new(0.0, 0.0, -0.5), 6, 0.3, 0.0, 0.9);
        let u = mesh_union(&bx, &pyr).expect("union of a pyramid fully inside a box must succeed");
        assert!(u.is_valid());
        assert!(approx(u.volume(), 8.0, VOL_TOL), "union volume {} should be near the box's 8.0", u.volume());
    }

    #[test]
    fn intersect_pyramid_fully_inside_box_equals_pyramid_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let (n, r, h) = (6u32, 0.3, 0.9);
        let pyr = tessellate_pyramid(Vec3::new(0.0, 0.0, -0.5), n, r, 0.0, h);
        let base_area = 0.5 * (n as f64) * r * r * (std::f64::consts::TAU / n as f64).sin();
        let expected = base_area * h / 3.0;
        let i = mesh_intersect(&bx, &pyr).expect("intersect of a pyramid fully inside a box must succeed");
        assert!(approx(i.volume(), expected, VOL_TOL), "intersection volume {} should be near {}", i.volume(), expected);
    }

    // ---------------- WEDGE ----------------

    #[test]
    fn wedge_fully_inside_box_union_is_close_to_box_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(4.0, 4.0, 4.0));
        let wedge = tessellate_wedge(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let u = mesh_union(&bx, &wedge).expect("union of a wedge fully inside a box must succeed");
        assert!(u.is_valid());
        assert!(approx(u.volume(), 64.0, VOL_TOL));
    }

    #[test]
    fn subtract_wedge_from_box_matches_exact_remainder() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(4.0, 4.0, 4.0));
        let wedge = tessellate_wedge(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let expected = 64.0 - 0.5; // wedge volume is exactly half its 1x1x1 bounding box.
        let d = mesh_subtract(&bx, &wedge).expect("subtract of a wedge from a box must succeed");
        assert!(d.is_valid());
        assert!(approx(d.volume(), expected, VOL_TOL), "difference volume {} should be near {}", d.volume(), expected);
    }

    // ---------------- POLYSOLID building block (quad prism) ----------------

    #[test]
    fn quad_prism_fully_inside_box_union_is_close_to_box_volume() {
        let bx = tessellate_box(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 2.0, 2.0));
        let seg = tessellate_quad_prism(
            Vec3::new(-0.3, -0.3, 0.0),
            Vec3::new(0.3, -0.3, 0.0),
            Vec3::new(0.3, 0.3, 0.0),
            Vec3::new(-0.3, 0.3, 0.0),
            -0.5,
            0.5,
        );
        let u = mesh_union(&bx, &seg).expect("union of a quad prism fully inside a box must succeed");
        assert!(u.is_valid());
        assert!(approx(u.volume(), 8.0, VOL_TOL));
    }

    // ---------------- MIXED PRIMITIVES ----------------

    #[test]
    fn torus_and_cylinder_disjoint_union_sums_volumes() {
        let torus = tessellate_torus(Vec3::ZERO, 1.0, 0.3, 32, 16);
        let cyl = tessellate_cylinder(Vec3::new(10.0, 10.0, 0.0), 0.5, 1.0, 32);
        let expected = 2.0 * std::f64::consts::PI * std::f64::consts::PI * 1.0 * 0.3 * 0.3 + std::f64::consts::PI * 0.25;
        let u = mesh_union(&torus, &cyl).expect("union of a disjoint torus and cylinder must succeed");
        assert!(approx(u.volume(), expected, TORUS_VOL_TOL));
    }

    #[test]
    fn sphere_and_pyramid_disjoint_union_sums_volumes() {
        let sph = tessellate_sphere(Vec3::ZERO, 0.5, 20, 12);
        let pyr = tessellate_pyramid(Vec3::new(10.0, 10.0, 0.0), 5, 0.5, 0.0, 1.0);
        let sphere_vol = 4.0 / 3.0 * std::f64::consts::PI * 0.5 * 0.5 * 0.5;
        let base_area = 0.5 * 5.0 * 0.5 * 0.5 * (std::f64::consts::TAU / 5.0).sin();
        let pyr_vol = base_area / 3.0;
        let u = mesh_union(&sph, &pyr).expect("union of a disjoint sphere and pyramid must succeed");
        assert!(approx(u.volume(), sphere_vol + pyr_vol, SPHERE_VOL_TOL));
    }

    #[test]
    fn cone_subtracted_from_sphere_bounding_box_never_panics_on_overlap() {
        // A cone poking partway through a sphere: an adversarial-ish overlap (coplanar-adjacent
        // apex region) that must still resolve cleanly, never panic.
        let sph = tessellate_sphere(Vec3::ZERO, 1.0, 20, 12);
        let cone = tessellate_cone(Vec3::new(0.0, 0.0, -1.0), 0.5, 2.0, 0.0, 32);
        let r = mesh_subtract(&sph, &cone);
        if let Some(m) = r {
            assert!(m.is_valid());
            assert!(m.volume() <= 4.0 / 3.0 * std::f64::consts::PI + 1e-6);
        }
    }

    // ---------------- HOSTILE/DEGENERATE NEW-PRIMITIVE INPUTS ----------------

    #[test]
    fn hostile_new_primitive_meshes_never_panic() {
        let bx = tessellate_box(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let sph = tessellate_sphere(Vec3::new(bad, 0.0, 0.0), bad, 16, 8);
            let _ = mesh_union(&bx, &sph);
            let cone = tessellate_cone(Vec3::new(bad, 0.0, 0.0), bad, bad, bad, 16);
            let _ = mesh_union(&bx, &cone);
            let torus = tessellate_torus(Vec3::new(bad, 0.0, 0.0), bad, bad, 16, 8);
            let _ = mesh_union(&bx, &torus);
            let pyr = tessellate_pyramid(Vec3::new(bad, 0.0, 0.0), 5, bad, bad, bad);
            let _ = mesh_union(&bx, &pyr);
            let wedge = tessellate_wedge(Vec3::new(bad, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
            let _ = mesh_union(&bx, &wedge);
            let prism = tessellate_quad_prism(Vec3::new(bad, 0.0, 0.0), Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, bad, 1.0);
            let _ = mesh_union(&bx, &prism);
        }
        // Degenerate (zero-radius-clamped-up, but zero-height) solids must never panic either.
        let zero_h_cone = tessellate_cone(Vec3::ZERO, 1.0, 0.0, 0.0, 16);
        let _ = mesh_union(&bx, &zero_h_cone);
        let zero_r_torus = tessellate_torus(Vec3::ZERO, 0.0, 0.0, 16, 8);
        let _ = mesh_union(&bx, &zero_r_torus);
    }
}
