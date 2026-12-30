# Phase 3 research: boolean ops for cylinder/sphere/wedge/cone/torus

> **Status:** research only — no code changes. Companion to [geometry-parity.md](geometry-parity.md)'s
> "3D geometry doesn't exist" / M11 line and to `plan/STATUS.md`'s repeated "non-AABB geometry,
> budget research time before implementation" flag on this exact gap. Written from a full read of
> `crates/doc/src/entity.rs` (all of `EntityKind`, `Box3d`/`BoxUnion`/`Cylinder3d`/`Sphere3d`/
> `Wedge3d`/`Cone3d`/`Torus3d`) and `crates/engine/src/cmd/solid3d.rs` (the only existing boolean
> path, box-only) as they exist on disk today, not from memory of CAD kernels in general.
>
> **Note on `plan/adr/0001-geometry-libraries.md`:** this checkout's `plan/` directory (gitignored,
> local-only per `AGENTS.md`) does not currently contain an `adr/` subdirectory — only
> `STATUS.md`, `execution-plan.md`, `2d-full-parity-plan.md` and `ordered-continuation.md` exist
> locally. The ADR `AGENTS.md` points to for pre-approved/rejected geometry libraries was not
> found and so could not be consulted here. **Before adding any new crate dependency for this
> work, create or locate that ADR and get the library decision recorded there** — this document
> only recommends *algorithms and a data model*, in pure safe Rust, that do not strictly require
> an external geometry-kernel crate at all (see §3). Treat any crate suggestion below as something
> to vet against that ADR (once it exists) and against `AGENTS.md`'s clean-room rule, not as a
> pre-cleared dependency.

## 1. What `EntityKind` actually has today, and what a non-box boolean *result* needs

### 1.1 The current shape (grounded in the source)

- `Box3d { corner, size }` — axis-aligned, 6 flat rectangular faces. `BoxUnion { boxes: Vec<Box3d> }`
  is the **only** boolean result kind that exists: it stores the exact list of source boxes rather
  than a merged boundary, and its `volume()` uses pairwise inclusion-exclusion (exact for 2 boxes,
  a disclosed under/over-count for 3+). `union`/`intersect`/`subtract` in `solid3d.rs` only accept
  `Box3d`/`BoxUnion` operands (`boxes_of()` returns `None` for anything else, which the call sites
  turn into a named error, not a silent skip).
- `Cylinder3d { base_center, radius, height }`, `Sphere3d { center, radius }`,
  `Cone3d { base_center, base_radius, height, top_radius }`, `Torus3d { center, radius1, radius2 }`
  — all **curved-surface** primitives represented purely by their defining scalars, with no
  tessellation, face list, or boundary data anywhere in the struct. `prims()` only gives their 2D
  top-down footprint (a `Circle`) for selection/snap/rendering purposes; there is no 3D surface
  representation at all today, curved or flat.
- `Wedge3d { corner, size }` — unlike the four above, this one is **flat-faced**: a right-triangular
  prism (5 planar faces: 2 triangles, a rectangle, and two more rectangles), geometrically a
  polytope exactly like `Box3d` is, just non-rectangular. It has no curved surface.
- DXF/DWG round-trip for all of these is already a deliberate simplification: every one of them
  writes as a synthetic `3DSOLID` whose actual payload is a `3DFACE`/`CIRCLE` footprint plus
  `CADCRAFT` xdata carrying the real parameters (see `dxf_name()`'s match arms and their comments) —
  not a real ACIS BREP. Any new result kind should keep following that same honest-simplification
  convention rather than attempting a real ACIS-compatible BREP (which would also require reading
  ACIS's binary format, independently out of scope per `AGENTS.md`'s clean-room rule).

### 1.2 Can common non-box cases be special-cased exactly, the way `subtract_box` special-cases box-box?

`subtract_box`'s 6-slab decomposition works because two AABBs always intersect in another AABB (or
not at all), so the *difference* decomposes into axis-aligned slabs with no curved boundary ever
appearing. That property does not carry over to any pair involving a curved primitive:

- **Cylinder ∩ cylinder** (parallel, non-coaxial axes): the intersection boundary is a general
  quartic/space curve (two circular cylinders intersecting off-axis — the classic "Steinmetz
  solid" family only has an exact closed form in the coaxial-or-perpendicular-equal-radius special
  cases). The generic case has no simple closed-form polyhedron or scalar-parameterised shape.
- **Cylinder ∩ box / cylinder − box**: even restricted to CADCraft's upright-axis-aligned-only
  cylinders and boxes, the horizontal cross-section is the intersection of a disc and a rectangle —
  a shape with a circular-arc boundary, not expressible as a `Box3d`/`BoxUnion`-style AABB list,
  and the vertical extent on top of that can vary per sub-region if the box doesn't fully straddle
  the cylinder's height. Not degenerate-free the way box–box is.
- **Sphere ∩ sphere**: the intersection *volume* has a classical closed form (the "spherical cap"
  formula), but the intersection *boundary* is a circle lying on a plane perpendicular to the
  centre line — representable as a scalar formula for volume/area queries, but not as a solid
  `EntityKind` you can then further boolean against a third primitive or render as a boundary.
- **Cone/torus against anything**: cones add a linearly-varying radius (no constant cross-section to
  exploit) and tori add a doubly-curved surface; neither reduces to a flat-faced decomposition.
- **The one real exception is `Wedge3d`**: being flat-faced, `Wedge3d`-`Wedge3d` and `Wedge3d`-`Box3d`
  booleans are, in principle, amenable to an *exact* flat-faced polyhedron boolean (same family of
  algorithm as box–box, generalised from axis-aligned slabs to arbitrary convex/non-convex planar
  polyhedra) without ever needing curved-surface math. This is worth keeping distinct in any
  implementation plan: it is strictly easier than the other four primitives and could in principle
  ship before them.

**Conclusion:** beyond `Wedge3d`'s flat-faced special case, chasing exact closed-form special-casing
per pair (cylinder–cylinder, cylinder–box, cylinder–sphere, cone–torus, …) does not scale the way
`subtract_box` scaled for box–box — each pair needs its own derivation, several have no closed
boundary form at all, and the combinatorics (5 curved + box + wedge, union/subtract/intersect, each
pair) would multiply that cost many times over for diminishing, increasingly obscure coverage
(who needs an exact cone-minus-torus formula?). A general-purpose path needs a real boundary
representation that isn't limited to AABBs — i.e. a mesh, which is the subject of §2–§3.

## 2. Clean-room-compatible CSG approaches on triangulated meshes

All of the following are general, published algorithms/ideas, described here from their public
papers/textbook treatments, not read or adapted from any specific (GPL/LGPL or otherwise)
codebase's source. None require reading OpenCASCADE/FreeCAD's planegcs/SolveSpace/LibreDWG/etc.

1. **BSP-tree mesh booleans** (Naylor, Thibault & Doran, *"Merging BSP Trees Yields Polyhedral Set
   Operations"*, ACM SIGGRAPH Computer Graphics 24(4), 1990). Build a binary space partition tree
   from each mesh's own triangles (each triangle's plane splits space; triangles are recursively
   clipped against other triangles' planes), then merge two BSP trees by classifying each tree's
   polygons against the other tree and keeping/discarding/splitting pieces according to in/out
   classification for union/intersect/subtract. This is the textbook approach most general-purpose
   mesh-boolean implementations (open and closed source, in many languages) are *some* variant of;
   describing and implementing the paper's algorithm from scratch is clean-room regardless of what
   any particular project did with it.
2. **Mesh arrangement / exact-arithmetic approaches** (e.g. Zhou, Grinspun, Zorin & Jacobson,
   *"Mesh Arrangements for Solid Geometry"*, ACM TOG (SIGGRAPH) 2016; Cherchi, Livesu, Scateni &
   Attene, *"Fast and Robust Mesh Arrangements using Floating-point Arithmetic"*, ACM TOG (SIGGRAPH
   Asia) 2020, and the follow-up *"Interactive and Robust Mesh Booleans"*, 2022). These compute the
   full arrangement of the input triangle soup (all pairwise intersections as new vertices/edges),
   then label each resulting cell inside/outside each input solid and reassemble the requested
   boolean's boundary. They are the state of the art for *robustness* (watertight output even on
   degenerate/coplanar/self-intersecting input) because they use exact or certified (interval +
   exact fallback) arithmetic instead of fixed epsilons, at the cost of being substantially more
   code to implement correctly than a BSP tree.
3. **Robust geometric predicates** (Shewchuk, *"Adaptive Precision Floating-Point Arithmetic and
   Fast Robust Geometric Predicates"*, Discrete & Computational Geometry 18, 1997). Orientation and
   in-circle/in-sphere tests computed with adaptive-precision floating point so the *sign* of a
   determinant is always correct even near-degenerate — the standard underpinning for any of the
   above when they need to avoid epsilon-tuning bugs (cracks, slivers, non-manifold output). There
   exists a permissively-licensed (dual MIT/Apache-2.0) Rust crate, `robust`, that is an independent
   reimplementation of this public algorithm — not derived from any GPL geometry kernel — were a
   dependency to be approved via the ADR; the algorithm itself can equally be hand-implemented.
4. **Parametric/implicit surface-intersection tracing** (classical solid-modelling BREP
   construction, surveyed in Requicha & Voelcker's 1980s BREP papers and in standard CAD-kernel
   textbooks such as Hoffmann's *Geometric and Solid Modeling*): for curved-primitive pairs,
   directly computing the intersection curve between two implicit/parametric surfaces (e.g. two
   cylinders' axes) and building a true curved-boundary BREP face from it. This is the *exact*,
   non-approximating route real ACIS-class kernels take — and exactly the work the codebase has
   so far declined to reproduce clean-room (no public ACIS/BREP spec, and it is a much larger
   effort: a proper curved-surface BREP kernel with trimmed NURBS faces, which is what AutoCAD's
   own 3DSOLID actually is). Noted for completeness, but **not** recommended as the MVP target
   (see §3) given the effort gap vs. mesh-based CSG.

**Recommendation for CADCraft:** given the existing codebase's own conventions — no geometry-kernel
crate dependency anywhere today (`crates/geom` is hand-rolled `Vec2`/`Vec3`/`Mat3` with a single
absolute `EPS`, per `geometry-parity.md`'s own numbers-and-tolerances table), and a strong
preference for disclosed, bounded approximations over unbounded scope (`BoxUnion::volume`'s own
3+-overlap disclosure, `Box3d`/`Wedge3d`'s "not a real 3DSOLID" doc comments) — a **BSP-tree mesh
boolean implemented in-house in pure safe Rust** (approach 1) is the better MVP fit than chasing
full exact-arithmetic mesh arrangements (approach 2) out of the gate: it is the smaller amount of
new, hand-rolled geometry code, it is well-documented in a single accessible paper, and its known
weakness (epsilon-sensitivity on coplanar/near-degenerate input, occasional non-manifold output on
adversarial cases) can be handled the same way the rest of this codebase handles unfinished-feature
edges — a named `Result::Err` ("boolean result could not be computed reliably"), never a panic —
rather than needing to be solved perfectly on day one. Approach 2's exact-arithmetic robustness is
a legitimate "v2" target once the mesh representation and BSP path exist and real usage reveals
which inputs actually break it.

## 3. MVP scope recommendation

### 3.1 New data model

- **`EntityKind::Mesh3d(TriMesh)`**, a new result kind alongside `BoxUnion`, where `TriMesh` is an
  indexed triangle mesh (`vertices: Vec<Vec3>`, `triangles: Vec<[u32; 3]>`, each triangle's winding
  giving its outward normal — the same "explicit, inspectable, serialisable" shape every other
  `EntityKind` payload already has, no external mesh-crate type leaking into the public API).
  Bounding box, `prims()` (project every triangle edge or a wireframe outline, same top-down-only
  disclosed scope the existing curved primitives already use), `grips()` (bounding-box corners,
  move-only, matching `Wedge3d`'s own precedent) and `transform()` (apply the 2D-affine + same
  "re-fit footprint" convention as `Box3d`) all need new, disclosed-scope arms, same shape as every
  existing arm in `entity.rs`.
- DXF/DWG: follow the established simplification — write as a `3DSOLID`/`POLYFACE MESH` whose
  actual payload is the triangle list (or a bounded subset plus `CADCRAFT` xdata for anything that
  doesn't fit), exactly the same honest-approximation pattern `Box3d`'s own `dxf_name()` comment
  already uses, not a new kind of lossless round-trip promise.
- **Tessellation functions**, one per curved primitive, each with a bounded segment/ring count
  derived from a tolerance parameter (never unbounded from hostile input, same `MAX_*` convention
  `solid3d.rs` already uses for box fragment counts):
  - `Cylinder3d` → two N-gon caps + N side quads (split into 2N triangles) — straightforward and
    already an exact-at-the-limit polygon approximation of a circle, same shape `geom`'s existing
    circle tessellation (used for ellipse/spline approximations per `geometry-parity.md`) already
    produces.
  - `Cone3d`/frustum → N-gon base cap (+ top cap if a frustum) + N side triangles (or quads for a
    frustum), same N-gon approach.
  - `Sphere3d` → a UV grid (rings × segments) or an icosphere subdivision; either is standard and
    well-documented, no exotic literature needed.
  - `Torus3d` → a 2D ring of rings (major × minor segment counts), the standard torus
    parametrisation; `is_self_intersecting()` tori still tessellate fine (self-intersection is a
    property of the *result*, not a blocker for building the mesh itself).
  - `Wedge3d`/`Box3d` → already exactly flat-faced: emit their existing corner lists as triangle
    fans/quads directly, no approximation at all — these two keep **exact** mesh vertices even
    though they now also have a `TriMesh` form available for mixed-primitive booleans.
- **Boolean dispatch**: `union`/`intersect`/`subtract` in `solid3d.rs` keep today's `boxes_of`/
  `Box3d`-only fast exact path completely untouched when every operand is `Box3d`/`BoxUnion` (no
  regression risk, no precision loss for the case that works today). When any operand is
  `Cylinder3d`/`Sphere3d`/`Cone3d`/`Torus3d`/`Wedge3d`/`Mesh3d`, tessellate every operand into a
  `TriMesh` and run the new BSP-based mesh boolean, producing an `EntityKind::Mesh3d` result.

### 3.2 Accepted degradation (disclosed, not silent)

- Volumes/areas on a `Mesh3d` result become **approximate**, computed from the tessellated mesh via
  the divergence-theorem signed-tetrahedron-volume sum (standard, exact *for the mesh as given* —
  the only error is the mesh's own tessellation error vs. the true curved surface, which shrinks
  with segment count and is boundable/testable against the primitives' own analytic volume
  formulas, e.g. πr²h for a cylinder). This mirrors `BoxUnion::volume`'s own precedent of a
  disclosed, bounded limitation rather than a silently wrong general solver.
- Rendering/selection of a `Mesh3d` gets the same top-down-only disclosed scope every curved
  primitive already has today (no 3D viewport exists yet per `STATUS.md`), plus visible faceting on
  any curved boundary at whatever tessellation density was used — an honest trade disclosed exactly
  like `Box3d`'s "not a real 3DSOLID" comment already is.
- A `Mesh3d` boolean result cannot currently be booleaned again against a *new* cylinder/sphere/etc.
  without re-tessellating it (it already *is* a mesh, so that direction is actually easy — compose
  again through the same BSP path); this is a feature not a limitation worth disclosing further.

### 3.3 Rough agent-hour estimate (first bounded implementation slice)

| Piece | Scope | Est. hours |
|---|---|---|
| `EntityKind::Mesh3d` scaffolding | struct, `prims`/`grips`/`transform`, DXF/DWG 3DFACE-list+xdata round-trip (following `Box3d`'s precedent), tests | 10–15 |
| Per-primitive tessellation | cylinder, cone/frustum, sphere, torus, wedge/box-as-mesh; configurable, bounded segment counts; watertightness/manifold tests per primitive | 15–20 |
| BSP-tree mesh boolean core | Naylor/Thibault/Doran-style polygon split/classify/merge in pure safe Rust; hostile-input fuzz tests (never panic — `Result::Err` on unreliable output) | 30–45 |
| Dispatch wiring | extend `union`/`intersect`/`subtract` to route non-box operands through the mesh path; keep the existing box-only fast path byte-for-byte unchanged; regression tests proving the box-only path is untouched | 8–12 |
| Approximate volume/property reporting | divergence-theorem volume on `Mesh3d`; known-answer tests against analytic cylinder/cone/sphere/torus volume formulas within a stated tolerance | 8–12 |
| **Total, all 5 non-box primitives** | | **≈ 70–105 agent-hours** |

A narrower **proof-of-concept first slice** — cylinder-only (`Cylinder3d`-`Cylinder3d` and
`Cylinder3d`-`Box3d` UNION/SUBTRACT/INTERSECT via the mesh/BSP path, deferring sphere/cone/torus/
wedge) — would validate the whole pipeline (tessellation → BSP → `Mesh3d` → approximate volume) at
roughly **35–50 agent-hours**, with the remaining primitives then following the established
pattern at a fraction of that per primitive (tessellation function + test, no new boolean-engine
work) once the BSP core exists and is trusted.

### 3.4 Residual risk, disclosed up front

- BSP-tree booleans are known to struggle on coplanar/near-coplanar faces and highly non-uniform
  tessellation density (e.g. a 64-segment cylinder against a 6-segment cone) — expect to spend real
  time on epsilon tuning and to ship with a documented "falls back to a named error rather than
  wrong/cracked geometry" behaviour for inputs that trigger it, not a promise of universal
  robustness on day one.
- `Torus3d::is_self_intersecting()` and extreme aspect-ratio frustums are exactly the kind of
  degenerate-adjacent cases most likely to stress the BSP path first; budget extra fuzz-testing
  time specifically on those two before calling any primitive "done".
- This plan deliberately does not attempt a curved-surface BREP (§2 item 4) — if CADCraft later
  needs AutoCAD-parity trimmed-NURBS solids (SOLIDEDIT, PRESSPULL, EXTRUDE along a path with exact
  boundaries), that is a substantially larger, separate effort this document does not estimate.
