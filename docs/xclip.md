# XCLIP — clipping and native normal-boundary persistence

`xclip` is a single registered engine command reached by the command line, scripts,
menus, CLI, control channel and MCP. It works on one block or external-reference
INSERT in the current space, supplied by `handle` or the current selection.

Canvas and plot/export geometry use the shared reference-clipping renderer, including
in-session inversion. Normal boundaries now persist through native `SPATIAL_FILTER`
objects in DXF/DWG/DWT 2000 or later. ON/OFF and depth metadata survive save/reopen;
transformed, independent, nested and paper-space references are covered by synthetic tests.

Checked native saves reject inverted boundaries and clipped R12/R14 output before writing
bytes. Inversion remains available in-session, undo/redo and JSON, but is not native-file
interoperability. Import rejects filter extension graphs (including potentially inverted
ones), tilted planes and nonzero clipping-plane origins instead of showing the wrong clip.
Depth remains metadata only, not 3D clipping.

P1-004 (2026-12-04) fixes an in-session filled-primitive containment defect: a triangle
whose vertices and edges are all outside the excluded polygon could still paint over a
hole entirely inside its fill. Such triangles now use the existing hole-aware clipping
path. Enclosure, transformed/mirrored/scaled winding cases and exact unchanged-geometry
fast paths are regression-tested. Fresh native Model/Layout1 canvas and actual Plot
Preview, PDFium-rendered Model/polygonal-paper/transformed-paper outputs, eight real-copy
exports and source-attributed seven-stage CI passed. This does not add native-file
inversion, viewport twist or independent AutoCAD fidelity. Evidence is recorded in
`docs/autocad-parity-programme.md` and `dist/verification-real-dwg-2026-12-03/p1-004/`.

The legacy infallible `cadcraft_io::write_dxf -> String` does not validate unsupported
clipping and may omit inversion; user-facing code must use checked `write`/`write_with`.
No real AutoCAD-reader, customer-file or target-hardware acceptance is implied.

## JSON form

- Rectangle: `{"handle":"AB","p1":[0,0],"p2":[10,5]}`.
- Polygon: `{"handle":"AB","points":[[0,0],[10,0],[5,5]],"invert":true}`.
- Polyline: `{"handle":"AB","object":"CD"}`. An open or closed straight-segment
  LWPOLYLINE is accepted; its points are copied, without changing the source entity.
- Existing boundary: `{"handle":"AB","option":"on"}` / `"off"` / `"delete"`.
- Invert: `{"handle":"AB","option":"invert"}` toggles; `"invert":false` sets it.
- Generate an independent, editable polyline: `{"handle":"AB","option":"polyline"}`.
  It uses the current layer/color/linetype/lineweight, not the reference's properties.
- Clip-depth **metadata**: `{"handle":"AB","option":"clipdepth","front":3,"back":2}`;
  `"remove":true` removes both distances. Distances are nonnegative drawing units;
  full UCS/3D plane picking and depth rendering are not implemented.
- Inspect: `{"handle":"AB","option":"?"}` returns the reference and its clip data.

Boundary inputs are drawing-space coordinates. The reference owns a closed
`LwPolyline` in block-definition coordinates, so copying, moving, rotating or scaling
an INSERT carries its boundary. Other instances of the same block are independent.
New boundary replaces the previous boundary (including its depth metadata).
Delete removes both boundary and depth, whereas Off preserves both.

Boundaries have 3–1024 vertices, finite coordinates within ±10¹², no zero-length
edges, no self-intersections, and nonzero area. Arc-segment polylines are rejected
rather than silently flattening them. Invalid requests do not mutate the drawing.

## Typed form

Preselect one reference or pick it after `XCLIP`, then choose
`ON / OFF / Clipdepth / Delete / Polyline / New` (default New).
New offers `Select / Polygonal / Rectangular / Invert` (default Rectangular).
Polygonal accepts successive points, Undo, then Enter. Escape cancels without
changing the reference. Rectangle and polygon stages provide rubber-band previews.

## Clean-room references and follow-up boundary

Behavior was checked against Autodesk's public **XCLIP (Command)** reference,
GUID `104EDB9F-F025-4F67-B5C9-B3F174CFE2F3`.
The public **SPATIAL_FILTER (DXF)** reference, GUID
`34F179D8-2030-47E4-8D49-F87B6538A05A`, specifies a SPATIAL_FILTER object,
point count (70), boundary points (10/20), enabled flag (71), clipping-plane flags
and distances (72/40 and 73/41), and two 4×3 transformation matrices (repeated 40).
The public **Clip Blocks and Xrefs (.NET)** documentation, GUID
`72029044-0840-4187-9A58-F2A4518E3A23`, confirms the reference extension dictionary's
`ACAD_FILTER` dictionary and its `SPATIAL` entry. No proprietary implementation or
reference-application drawing was used.

The native object/dictionary ownership graph and column-major transforms are implemented
in `crates/io/src/dxf_xclip.rs`; no custom/fake clipping encoding was added. Tests include
literal unequal input matrices, native CLASS/reactor ownership and actual clipped geometry
after DXF/DWG reopen, rather than only round-tripping the codec's own typed fields.

Remaining work includes inverted-file interoperability, unsupported native clipping planes,
3D depth rendering, and PDF real-text glyph substitution for a clipped glyph's outline (it
still draws as plain geometry, the same fallback a layout viewport clip already uses for a cut
glyph). Clipped block content's own plot-style end/join/fill pen (CTB/STB) is applied the same
way unclipped content's is: `crates/render/src/lib.rs::append_insert_clipped` carries
`DisplayList::pens` through the clip, replicated per clipped piece, so `pen::apply` bakes it
into the right geometry once the final paper scale is known (`crates/render/tests/it/xclip.rs`,
`crates/io/tests/it/xclip_plot_style.rs`). The legacy serializer is explicitly unchecked as
described above. Full native-file acceptance still requires a licensed production corpus and
independent reader verification.
