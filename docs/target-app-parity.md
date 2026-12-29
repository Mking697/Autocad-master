# Target-app parity: CADCraft vs AutoCAD 2027

> **Last reviewed:** 2026-12-26 · **Last updated:** 2026-12-26 · **Change:** minor (Sprint17-24 re-audit against the 2026-12-22 baseline — 2 dimensions nudged narrowly, composites round unchanged: mainstream ≈39%, ready for real work ≈47%, feature breadth 297/491=60% — see revision history below; File-formats row flagged as likely under-stated pending a dedicated re-audit)

The authoritative assessment of how close CADCraft is to AutoCAD, and how much Opus 5.5 work
remains. [ROADMAP.md](../ROADMAP.md) summarises it, [gaps.md](gaps.md) lists every shortfall,
and the deep checklists are [geometry-parity.md](geometry-parity.md),
[ui-parity.md](ui-parity.md), [file-format-parity.md](file-format-parity.md),
[hardware-parity.md](hardware-parity.md) and [localization-parity.md](localization-parity.md).

2026-12-18 targeted F3/F14 evidence check: saved canonical Lookup table editing now works
through the BEDIT palette and Plot Preview supports interactive zoom/pan. Both are bounded
improvements to the blocks and plotting rows below, not evidence that either full workflow
passes the alpha gate; the older row prose is a dated audit snapshot. No percentage, hour
estimate or gate status has been remeasured for these slices; see [gaps.md](gaps.md) for current
capability and the missing independent AutoCAD-authored corpus verification.

2026-12-19 precision-input re-audit (U1/U3/U4/F1): independently re-verified object snap
tracking, Extension/Parallel snaps, FROM/M2P/TK point modifiers, editable dynamic input and the
W/C/F/WP/CP selection keywords against actual source and the test suite, not against this file's
or `gaps.md`'s own prose. All five were already real and already covered by passing tests —
`crates/engine/src/snap/tracking.rs` (`Tracker`, `candidate_from_prims`, `extension_near`) plus
`crates/engine/tests/it/snap_tracking.rs` (`extension_runs_on_from_a_line_end_and_round_an_arc`,
`parallel_path_through_the_base_point`, `extension_toggle_off_disables_the_extension_snap`,
`parallel_toggle_off_disables_the_parallel_snap`); `crates/engine/src/pointmod.rs` (`Frame::From`,
`Frame::Mid`, `Frame::Track`, `parse_modifier`) with its own unit tests
(`from_resolves_to_base_plus_offset`, `m2p_resolves_to_midpoint`,
`tracking_modifier_delivers_last_orthogonal_point`); `crates/ui-egui/src/dyninput.rs` (its own
tests, e.g. `clicking_second_box_edits_it_without_placing_a_point`); and
`crates/engine/src/select.rs`'s `SelectKind::{Window,Crossing,Fence,WPolygon,CPolygon}` with
`crates/engine/tests/it/selection_modes.rs` (present since the initial import). No code gap was
found in this area; the only defect was this file's own interaction-fidelity discount row still
citing the long-closed "#224" selection-keyword rejection — corrected in place, no percentage
change (the discount factor itself was already accounting for other, still-real stubs).

## Headline

| Number | Value | Kind |
|---|---|---|
| **Feature breadth** (AutoCAD for Mac menu items with a live command) | **297 / 491 = 60%** by `cargo xtask parity` (re-run fresh 2026-12-22: +1 since 2026-12-12; 453 registered commands unchanged — the 176-commit window was almost entirely depth, not new menu coverage) | measured ([parity-checklist.md](parity-checklist.md), `cargo xtask parity`) |
| Feature breadth, 2D menus only (excluding 150 3D items) | **≈ 65%** (222 / 341 by `cargo xtask parity`'s rule) | measured (source scan, 2026-10-10) |
| Feature depth, weighted by use (features dimension) | **≈ 52%** | re-audited (table below) |
| **Ready for real work** | **≈ 47%** | re-audited (dimension table below; weighted 47.0%) |
| Mainstream practitioner (2D drafter, weekly tools) | **≈ 39%** | re-audited ([below](#mainstream-practitioner)) |
| Essentials user (core tools, default settings) | **≈ 49%** | re-audited ([below](#essentials-user)) |
| Remaining to alpha (gate rows) | **≈ 90–145 Opus 5.5 hours** | estimated (gate is per-workflow, not the composite — unchanged this pass, see below) |
| Remaining to beta | **≈ 510–810 Opus 5.5 hours** | estimated (scaled from the ready-for-real-work move) |
| Remaining to full parity | **≈ 1,050–1,700 Opus 5.5 hours** | estimated (sum of the re-audited per-dimension ranges below) |

Stage: **pre-alpha**. Four of the five core workflows still fail the [alpha gate](roadmap.md#alpha-gate) (precise drafting with tracking, blocks, plotting, lossless DWG save) — the gate is pass/fail per workflow, not the composite, and none of the 176 commits since the 2026-12-12 baseline touched object-snap tracking, dynamic input or DWG-binary fidelity, so this hasn't changed despite the composite moving. Ready for real work is over the ~40% alpha bar in the weighted composite regardless. Alpha is ≈ 90–145 h away (unchanged).

## Readiness by audience

| Audience | Ready % | Opus 5.5 agent wall-clock hours to ~95% | Work that dominates |
|---|---:|---|---|
| Full target (ready for real work) | ≈ 47% | ≈ 990–1,590 h (≈ 70% parallelises across 4–6 agents: ≈ 260–420 h elapsed) | 3D kernel (300–450 h, still the largest single gap, untouched), DWG/DXF binary fidelity (no movement this window), AutoLISP/ecosystem depth (SUPERHATCH landed, LISP/CUI/APPLOAD untouched), object-snap tracking/dynamic input (untouched), localization |
| Mainstream practitioner (2D drafter) | ≈ 39% | ≈ 440–690 h (≈ 70% parallelises: ≈ 115–180 h elapsed) | lossless DWG exchange and a real-file corpus, precision input (tracking, dynamic input — still untouched), the remaining dynamic-block canvas-authoring depth (parameter-type picker, unified Visibility/Lookup canvas UI), annotation depth (indent/column live layout, general-text FIELD) |
| Essentials user | ≈ 49% | ≈ 115–190 h (≈ 50% parallelises across 3 agents: ≈ 50–90 h elapsed) | opening DWGs people send (still untested on real files), plot dialog depth, CV editing (still absent), the rest of dynamic-block authoring |

Hours are subsets (essentials ⊂ mainstream ⊂ full) and use the calibration in [Remaining effort](#remaining-effort-and-how-it-was-calibrated): ≈ 25 commands
per agent-hour at presence quality in the first build (≈ 11.5 agent-hours), 0.3–0.7 h per option
or bug fix (≈ 60 such fixes on 2026-10-10), 2–5 h per moderate feature, 15–100 h per subsystem.

The full number is an additive weighted sum over the dimensions (table below); only the
mainstream and essentials numbers use multiplicative discounts.

## Target and how it was measured

- **Target:** Autodesk AutoCAD 2027 for Mac, version 26.0 (installed under
  `/Applications/Autodesk/AutoCAD 2027`), and AutoCAD 2027 for Windows from Autodesk's
  documentation where the two differ (Ribbon, Sheet Set Manager, Express Tools, .NET).
- **Clean room:** the installed bundle was inspected by **listing names only**: localizations
  (`Base`, `de`, `es`, `fr`, `it`, `ja`, `ko`, `zh_CN` `.lproj` folders), `Contents/PlugIns`
  module names (AcSolids, AcDim, AcTable, AcSection, AcSubD, AcPublish, AcETransmit, AcXDiff /
  DWG Compare, AcCounting, AcMarkupAssist, AcTrace, AcSmartCenter, AcSpeller, Vlide …, about 130
  modules), and `Resources/Support` file names. Nothing inside a file was read, nothing was
  copied, AutoCAD was not launched in this pass.
- **Menu oracle:** `xtask/data/menu-catalog.txt` (feature names only, 491 leaf items, recorded from
  the running AutoCAD 2027 for Mac) against the command registry.
- **Behaviour reference:** `plan/autocad/01-observed-ui.md` and local reference screenshots (black
  box, never committed); Autodesk's public command reference.
- **CADCraft:** the source on `main` at bd2412f (2026-10-10/11), read by four agents in
  parallel: command-by-command option audits (prompts that print "not available yet"), the
  geometry kernel, DXF/DWG paths, interaction code. Plus the 88 GitHub issues and 47 open PRs.
  Disk was nearly full, so nothing was built or run: `cargo xtask parity` was reproduced by a
  Python scan of `CommandSpec` menus with the xtask's matching rule, which gives exactly the same
  uncovered list as the last generated report (233 / 491). Re-run `cargo xtask parity` to
  confirm.

## Mainstream practitioner

The typical AutoCAD professional is a 2D drafter or detailer: draw, modify, dimension, use
blocks, manage layers, plot sheets, and exchange DWGs with colleagues, every week. Excluded per
the standard: 3D, AutoLISP and plug-ins, cloud/AI (Autodesk Assistant, Smart Blocks, Traces,
Share), Sheet Set Manager administration, specialist hardware, languages other than English.

| Area (weekly use) | Weight | Depth | Weighted |
|---|---:|---:|---:|
| Draw (2D) | 15% | 60% | 9.0 |
| Modify | 18% | 55% → **58%** | 10.4 |
| Precision input (snaps, tracking, coordinate entry, dynamic input) | 13% | 42% (unchanged — zero commits touch snap tracking/dynamic input this window) | 5.5 |
| Layers and properties | 8% | 72% → **73%** | 5.8 |
| Dimensions | 10% | 52% → **58%** | 5.8 |
| Text and MTEXT | 6% | 35% → **38%** | 2.3 |
| Leaders and tables | 3% | 29% → **33%** | 1.0 |
| Hatch | 5% | 41% → **50%** | 2.5 |
| Blocks, attributes, xrefs | 8% | 61% → **68%** | 5.4 |
| Layouts and plotting | 8% | 48% → **52%** | 4.2 |
| Inquiry and utilities (incl. autosave) | 3% | 32% (unchanged) | 1.0 |
| Command line and navigation | 3% | 58% (unchanged) | 1.7 |
| **Average depth** | 100% | | **≈ 51.8% → ≈ 54.6%** |

Depths re-audited 2026-12-22 against actual source and `git log cabdad85..HEAD` (176 commits since the 2026-12-12 baseline, 2 parallel read-only audit agents). Biggest real movers: Geometry precision (exact ellipse/ellipse, ellipse/spline, spline/spline intersection + analytic offset curves, wired into OSNAP/TRIM/EXTEND/OFFSET — Top-10 #3), Hatch (pattern library 23→107 patterns, real MPOLYGON create/edit, associative hatch-boundary relink through COPY/MOVE/ROTATE/SCALE/MIRROR *and* ARRAY/ARRAYPOLAR/ARRAYPATH), Blocks/xrefs (canvas grips now on every parameter type — Xy/Polar/Alignment/BasePoint/Lookup/Visibility, not just Linear/Rotation/Point/Flip; the single-pending-parameter-slot wall removed; a real independent-axis 2D array grid replacing the disclosed 1D simplification), Dimensions (DimStyle 7-tab AutoCAD layout, grip context menu). Precision input, Inquiry and Command line/navigation had zero commits touching their paths and carry forward unchanged — object-snap tracking, dynamic input and FROM/M2P/TK remain toggles/stubs. File I/O is not an area here; it is counted once, as the file-exchange discount (unchanged this window — no DWG/DXF binary-fidelity commits).

| Discount | Factor | Evidence |
|---|---:|---|
| Interaction fidelity (beyond the precision-input area) | ×0.92 | **Corrected 2026-12-22**: "no context menus" is now stale — three real palette background right-click menus landed (External References, Layers, layout tabs; U7), plus a hover-trigger/Ctrl-cycle multifunctional-grip system (U5) and dimension-grip Ctrl-cycle reaching Continue/Baseline. Factor nudged 0.90→0.92 for this real closure; plenty of other interaction-fidelity stubs remain open (hot-grip options on most other commands, ZOOM cancelling the running command #220, ELLIPSE/BREAK keywords ignored #219) |
| Stability on real machines | ×0.88 | Unchanged: only one command-smoke-sweep batch exists (S5, 66 JSON-level commands, no bugs found) — not two, and not the native-UI widget sweep PR #42 proposed. `crates/engine/src/guard.rs`'s `catch_unwind` layer is untouched |
| Exchanging files with AutoCAD users | ×0.88 | Unchanged: no DWG binary-fidelity commits this window. DXF-origin custom classes still can't be encoded as DWG (reported error, not silent loss); binary R12 DXF now writes/reads through CADCraft's own encoder (FF13), R12 DWG still rejected; raster image attach (FF10) and 3D-adjacent entities still drop on DWG; a 10 MB DWG still never checked in AutoCAD |

**Mainstream practitioner ≈ 54.6% × 0.92 × 0.88 × 0.88 ≈ 39%** (re-audited 2026-12-22: average depth rose 51.8%→54.6% from the Geometry-precision-driven Modify move, Hatch, Dimensions, Blocks/xrefs and Layouts/plotting; the interaction-fidelity discount loosened 0.90→0.92 on the real context-menu closure — the other two discounts are unchanged, no commits touch their evidence). It is lower than
ready for real work (≈ 47%) for CADCraft, unlike most apps: the full number credits additively
what CADCraft does well beyond 2D drafting (platforms 80%, performance 60%, ecosystem 24%), while
here the three blockers a working drafter hits every day multiply.


**User evidence** (GitHub issues, PRs and comments, excluding maintainers, counted 2026-10-10):
97 issues filed (60 closed, 37 open) and 127 PRs from 19 outside authors. Praise: 2 (#65:
"I was looking for Autocad replacement for years"; #18), plus thanks on a translation PR (#218).
"Switched from AutoCAD" reports: 0. Open issues: 27 core-path bugs (file data loss, plotting,
selection, layers, web open/save, large DWG), 6 niche requests (ViewCube drag, preferences, SVG
icon, magnifier, constraint edge case, macOS window controls), 4 other (icon offer, trademark,
"Revitcraft", dynamic-block help offer). Interest is real; the open issues are about the core
path, which matches the discounts.

## Essentials user

A casual user who sticks to the essential features: start a drawing, the common draw and modify tools with default
settings, undo, save, print a PDF. Excluded: advanced options, sheet sets, xrefs, plot styles,
annotation styles, exchange edge cases and everything excluded above.

| Core feature | Weight | Depth | Weighted |
|---|---:|---|---:|
| Launch, Start tab, new/open drawing | 10% | 72% | 7.2 |
| LINE, PLINE, CIRCLE, ARC, RECTANG | 20% | 70% | 14.0 |
| MOVE, COPY, ROTATE, SCALE, MIRROR, ERASE | 15% | 70% | 10.5 |
| OFFSET, TRIM (quick), EXTEND, FILLET | 10% | 52% → **55%** | 5.5 |
| Running object snaps, ortho, polar | 10% | 55% | 5.5 |
| Basic dimensions (linear, aligned, radius) | 8% | 62% → **64%** | 5.1 |
| TEXT and MTEXT | 5% | 55% → **56%** | 2.8 |
| Layers (create, colour, on/off) | 7% | 77% | 5.4 |
| Pan, zoom, picking and window selection | 5% | 65% | 3.3 |
| Undo, redo | 3% | 85% | 2.6 |
| Save and reopen own drawings | 4% | 75% | 3.0 |
| Print or export to PDF | 3% | 47% | 1.4 |
| **Average depth** | 100% | | **≈ 65.7% → ≈ 66.2%** |

Re-audited 2026-12-22 (176 commits since the 2026-12-12 baseline): OFFSET/TRIM/EXTEND/FILLET 52%→55% (real exact ellipse/spline math now reaches TRIM/EXTEND/OFFSET — Top-10 #3 — plus OFFSET's Erase/Layer/Multiple options and ROTATE's Reference option landed as genuinely tested behaviour, not stubs). Basic dimensions 62%→64% (DimStyle 7-tab manager, dimension grip context menu — Flip Arrow, Continue/Baseline). TEXT/MTEXT 55%→56% (SHX font reader wired into real rendering; MTEXT in-place canvas re-editing). The rest of this table's rows (Launch, draw/modify primitives, snaps, Layers, Pan/zoom, Undo/redo, Save/reopen, Print/PDF) had no commits touching essentials-tier behaviour this window and carry forward unchanged.

| Discount | Factor | Evidence |
|---|---:|---|
| Launch and stability | ×0.92 | Unchanged: no new crash/startup evidence this window; CI still gates every PR with `cargo xtask ci` |
| Discoverability and UI clarity | ×0.95 | **Corrected 2026-12-22**: "no right-click menus still" is now stale — External References, Layers and layout-tab background right-click menus all landed (U7); factor loosened 0.93→0.95. Print still has no plot-style-aware dialog depth beyond what already existed |
| Opening files people send them | ×0.85 | Unchanged: DWGs from others still untested on real files; a 10 MB DWG still fails (#57); `.dxf` from Finder still fails (#158); no binary-DWG-fidelity work landed this window |

**Essentials user ≈ 66.2% × 0.92 × 0.95 × 0.85 ≈ 49%** (re-audited 2026-12-22: average depth rose 65.7%→66.2% from the OFFSET/TRIM/EXTEND/FILLET, Basic-dimensions and TEXT/MTEXT moves above; the discoverability discount loosened 0.93→0.95 on the real right-click-menu closure — the other two discounts are unchanged, no commits touch their evidence).

## By feature area (the features dimension)

Weights are the share of a typical AutoCAD user's working time (2D drafters and detailers are
the large majority; 3D modelling and cloud features are a minority). Percentages are depth, not
presence: an option that prints "not available yet" doesn't count.

| Area | Weight | Parity | Remaining (Opus 5.5 h) | Evidence and main gaps | Doc |
|---|---:|---:|---|---|---|
| Draw (2D) | 13% | 60% | 15–25 | **Confirmed unchanged since cabdad85** (re-audited): zero commits touch `draw.rs`/`draw2/*` drawing-creation logic this window (the only `draw.rs` touch, `bc0f4ffe`, is MTEXT justification, credited to Text/MTEXT). ARC 11/11, CIRCLE 6/6, RECTANG all options, REVCLOUD, WIPEOUT, XLINE, PLINE/SPLINE options done; CV editing via `spline.cv`/SPLINEDIT was already real (the row's old "CV: not available yet" citation was dead unreachable code, now corrected) | [gaps](gaps.md#features) |
| Modify | 15% | 55% → **58%** | 30–48 → **28–45** | Up (re-audited): `e7811082` adds ARRAYEDIT item deletion/key-point move as live JSON+interactive commands; `ad84ff09` adds ROTATE's Reference option plus tested OFFSET Erase/Layer/Multiple; `eab17631` wires exact ellipse/spline intersection+offset math into TRIM/EXTEND/OFFSET — real precision upgrades to everyday Modify commands | [gaps](gaps.md#features) |
| Geometry precision | 10% | 45% → **55%** | 55–90 → **45–74** | Up substantially (re-audited): `1189b00a` lands the remaining Top-10 #3 primitives — exact ellipse/ellipse, ellipse/spline and spline/spline intersection (recursive Bezier subdivision + Newton polish) and analytic `Ellipse::offset_curve`/`Spline::offset_curve` — and `eab17631` wires all of it into OSNAP INT/APP, TRIM/EXTEND and OFFSET, closing the prior row's cited spline gap. Closest-point for spline remains open | [geometry-parity](geometry-parity.md) |
| Layers and properties | 7% | 72% → **73%** | 8–13 | Small bump: `fc8da6d5` adds a general-entity Properties-palette plot-style picker and a new `hyperlink` command. Linetype count (19/~45) and transparency/Quick Properties remain the row's dominant gaps | [gaps](gaps.md#features) |
| Dimensions | 9% | 52% → **58%** | 18–27 → **16–24** | Up (re-audited): `7df2bc8a` restructures the Dimension Style Manager into AutoCAD's real 7-tab layout (Lines/Symbols&Arrows/Text/Fit/Primary Units/Alternate Units/Tolerances), closing the prior row's cited gap verbatim; `fc8da6d5` closes essentially all of the previously-cited 11 colour/block-name/linetype/lineweight fields; `4cc12cce` adds a grip context menu (Flip Arrow, Continue/Baseline) | [gaps](gaps.md#features) |
| Text and MTEXT | 6% | 35% → **38%** | 30–45 → **29–43** | Up moderately: `29dc453f` wires the SHX font reader into real text rendering (closes the row's cited "no SHX" gap); `2845b063` adds MTEXT in-place canvas re-editing (DDEDIT/MTEDIT) with real overline strokes, stacked-fraction geometry and live justification. General-text FIELD and live indent/tab/column layout remain open | [gaps](gaps.md#features) |
| Leaders, tables, fields | 4% | 29% → **33%** | 21–31 → **20–29** | Up: `7029d1a9` writes/reads table formula cells as real AutoCAD FIELD-object DXF text (`%<\AcExpr (...) \f "...">%`), proven by round-trip tests including a hand-authored foreign field code — closes the table/FIELD interop gap specifically (general-text FIELD elsewhere is still absent, unchanged). `blockAttribs` key/value UI for MLEADERSTYLE also landed | [gaps](gaps.md#features) |
| Hatch and gradients | 5% | 41% → **50%** | 11–18 → **9–15** | Up substantially (re-audited): pattern library grew 23→107 named patterns across five original-authorship batches, closing the row's cited "Pattern count (23/~85)" gap by exceeding it; `e7811082` adds real MPOLYGON create/edit commands; `5a576dda`/`622e3d70` make associative hatch-boundary relinking correct through COPY/MOVE/ROTATE/SCALE/MIRROR *and* ARRAY/ARRAYPOLAR/ARRAYPATH (previously only non-associative copies relinked correctly) | [gaps](gaps.md#features) |
| Blocks, attributes, xrefs, groups | 9% | 61% → **68%** | 25–42 → **21–34** | Up substantially (re-audited): canvas grips now exist on every parameter type (Xy, Polar, Alignment, BasePoint, Lookup, Visibility — on top of 2026-12-12's Linear/Rotation/Point/Flip), closing most of the "JSON-only" gap for *existing* graphs; new-parameter authoring also went interactive for Point/Flip/BasePoint/Visibility/Lookup, not just JSON calls; the single-pending-parameter-slot wall was removed (multiple parameter/action pairs per block, BEDIT reopen appends); Array's disclosed 1D-rectangular simplification was replaced by a genuine independent-axis 2D grid (capped, hostile-input tested); plus Alignment grip + bounded snap-to-geometry, Stretch-frame grips + selection add/remove, base-point connection ("dependent"/moving-pivot) modes, and DATAEXTRACTION now walks nested blocks (F17). Still short of alpha: no parameter-type palette/picker, Visibility-states and Lookup-table UI are separate dialog surfaces rather than unified canvas authoring; xref/REFEDIT/groups paths had zero commits this window | [gaps](gaps.md#features) |
| Layouts, viewports, plotting | 9% | 48% → **52%** | 18–28 → **17–26** | Up (re-audited): a new engine-backed Plotter Manager dialog landed, the Plot dialog gained an Edit-style-table button and a custom-paper-size row, and U7 added layout-tab inline rename, a Move/Copy dialog, Select-All-Layouts and command-line Paste. Polygonal/object/clipped-viewport authoring remains the row's dominant open item | [gaps](gaps.md#features) |
| Inquiry and utilities | 4% | 32% | 28–42 | **Confirmed unchanged**: the only `cmd/inquiry/*` commits this window are a narrow region-boolean collinear-overlap correctness fix credited to Modify/Hatch, not this row; DIST/AREA/LIST/ID/QUICKCALC/autosave — the row's dominant remaining weight — had zero commits | [gaps](gaps.md#features) |
| Parametric constraints | 2% | 50% | 20–30 | **Confirmed unchanged**: zero commits touch `crates/constraints` this window | [geometry-parity](geometry-parity.md#constraint-solver--50) |
| 3D modelling, visualisation, rendering | 5% | 2% → **8%** | 300–450 → **260–400** | Up from near-zero (re-audited, 45 commits `366f9adf4..8706c4dfe`): Phase 3 adds 5 real solid primitives (`EntityKind::Box3d/Cylinder3d/Sphere3d/Wedge3d/Cone3d`) as tested JSON commands with DXF/DWG round-trip and an axis-aligned-only UCS (persisted). But UNION/SUBTRACT/INTERSECT are exact AABB math for Box3d/BoxUnion only — cylinders/spheres/wedges/cones can't be boolean'd at all, let alone general BREP; a tilted UCS is explicitly refused for every solid; the "canvas-render proof" is 2D top-down footprints via the existing flat raster pipeline, not a 3D viewport. Zero commits touch EXTRUDE/REVOLVE/SWEEP/LOFT/PRESSPULL/SOLIDEDIT/3DORBIT/visual-styles/materials/mesh/solid-edge fillet-chamfer/interference/3D array-mirror-align — still the largest remaining gap by a wide margin | [gaps](gaps.md#features) |
| Collaboration and cloud (Sheet Set Manager, Share, Traces, Markup Import, Activity Insights, DWG Compare) | 2% | 15% | 35–62 | **Confirmed unchanged**: zero commits under `cmd/file/compare`; `sheetset`/`SheetSet` still has zero references anywhere in `crates/`. Note: the 23 BOQ/Quick-Room-calculator commits this window are CADCraft's own custom workflow with no AutoCAD menu equivalent — correctly excluded from this row and every other row in this table | [gaps](gaps.md#features) |
| **Features dimension** | 100% | **≈ 48% → ≈ 52%** (re-audited: 3D 2%→8%, Blocks confirmed unchanged at 68% — net movement <0.5pp, rounds the same) | 595–940 → **555–860** | | |

## By dimension (ready for real work)

| Dimension | Weight | Parity | Remaining (h) | Kind | Doc |
|---|---:|---:|---|---|---|
| Features (table above) | 35% | 48% → **52%** (re-audited, net <0.5pp) | 555–860 | re-audited | this file |
| UI/UX fidelity (point entry, snaps, tracking, dynamic input, grips, selection, command line, chrome) | 15% | 53% → **59%** | 70–120 → **60–105** | Up substantially (re-audited): canvas grips now reach every dynamic-block parameter type (not just Linear/Rotation/Point/Flip); a real multifunctional hover-trigger/Ctrl-cycle grip system landed (U5); freehand lasso selection, the CLass keyword and drawing-persisted object isolation landed (U6); three palette background right-click menus landed (External References, Layers, layout tabs — U7) | [ui-parity](ui-parity.md) |
| File formats (DWG/DXF fidelity first) | 20% | 35% → **36%** | 145–245 → **143–241** | Marginal: no core DWG/DXF binary-fidelity work landed (still R2000-only, same `MAX_NATIVE` cap, same custom-class/R12 limits); only narrow additions (isolation-state XRECORD, CENTERMARK/CENTERLINE associativity both round-trip through DXF/DWG) | [file-format-parity](file-format-parity.md) |
| Stability and correctness | 10% | 43% → **44%** | 25–40 | Slight up: one JSON-level command-smoke-sweep batch (S5, 66 commands, zero bugs found) is real test-infrastructure proving existing robustness, not a new gate; `crates/engine/src/guard.rs` untouched | [gaps](gaps.md#stability) |
| Performance | 5% | 60% | 20–40 | **Confirmed unchanged**: no commits touch perf/bench paths | [hardware-parity](hardware-parity.md#performance-on-hardware-internal-numbers-only) |
| Ecosystem and automation (AutoLISP/Visual LISP, .NET/ObjectARX, CUI, APPLOAD, Express Tools, App Store) | 5% | 22% → **24%** | 100–170 → **97–166** | Up slightly: Express Tools SUPERHATCH landed (block/xref-outline-as-boundary case; image/wipeout-edge-tracing variant explicitly still out of scope). Zero commits touch AutoLISP/Visual LISP, CUI, APPLOAD or .NET/ObjectARX paths | [gaps](gaps.md#ecosystem-and-automation) |
| Hardware | 3% | 48% | 12–20 | **Confirmed unchanged** | [hardware-parity](hardware-parity.md) |
| Platforms | 3% | 80% | 10–20 | **Confirmed unchanged** | [gaps](gaps.md#platforms) |
| Localization | 3% | 5% | 60–100 | **Confirmed unchanged**: `crates/ui-egui/src/i18n/mod.rs` untouched | [localization-parity](localization-parity.md) |
| AI features (Autodesk Assistant, Smart Blocks, Markup Assist) | 1% | 20% | 40–80 | **Confirmed unchanged**: no in-app-AI commits | [gaps](gaps.md#ai-features) |
| **Ready for real work** | 100% | **≈ 44% → ≈ 47%** (weighted 47.0%) | **≈ 1,050–1,700** | | |


The dimension weights describe what decides whether a professional can switch: features and
file compatibility dominate.

## Remaining effort and how it was calibrated

**Calibration.** The Claude Code transcripts of the session that built CADCraft show its whole
first version (about 51,000 lines, 290 commands, 47% menu breadth) took **about 11.5 Opus 5.5
agent-hours**: 6.9 hours of the lead agent (2026-10-07 02:16–09:08 UTC) plus about 4.6 hours of
eight sub-agents, some in parallel. (Git commit dates were rewritten earlier than that session
and can't be used.) That is about 25 commands per agent-hour **at presence quality**. Depth costs
far more: the next day external contributors found and fixed about 60 correctness bugs, each a
small PR with a regression test, and the audits in this pass found dozens of prompt options that
only print "not available yet". The rates used here are: an option or bug fix 0.3–0.7 h; a
moderate feature (object snap tracking, editable dynamic input, a dialog) 2–5 h; a subsystem
(xrefs, dynamic blocks, AutoLISP, plot styles) 15–100 h; the 3D kernel 300–450 h; then a 1.3×
tail factor for verification against AutoCAD.

**Why the total went up.** The 2026-10-07 roadmap put full parity at ≈ 29% with ≈ 570 h left,
from agent-reported milestone percentages. This pass audited behaviour instead of presence and
found new evidence: object snap tracking, extension, parallel and apparent snaps are toggles;
dynamic input is read-only; saves drop every entity the reader doesn't model; DWG always saves as
R2000; tolerances are absolute; and the old estimate had no rows for localization, ecosystem,
platforms, stability or AI. The weighted figure rose (29% → 41% features) because breadth and
depth both grew since 2026-10-07 and the weights are now written down; the hours rose because
the remaining work is depth and 3D.

**Parallelism.** About 70% of the work splits across 4–6 agents by area (each feature area,
file formats, UI precision, localization per language), so elapsed time is roughly a quarter of
the agent-hours. Needs a human: native-speaker review of every translation; a licensed real-file
DWG/DXF corpus (files from people who own them); black-box checks in AutoCAD of what we save;
3D mouse and tablet hardware; an owner decision on plug-in hosting and on DGN.

## History of this assessment

| Date | Feature breadth | Weighted parity | Remaining | Note |
|---|---|---|---|---|
| 2026-12-22 | 297/491 (60%, +1), 453 commands unchanged | ready ≈ 47% (47.0%), mainstream ≈ 39%, essentials ≈ 49% | 1,050–1,700 h | fresh full weighted re-audit (2 parallel read-only agents, source + `git log cabdad85..HEAD`, 176 commits since the 2026-12-12 baseline). Biggest movers: Geometry precision 45%→55% (Top-10 #3 closed — exact ellipse/ellipse, ellipse/spline, spline/spline intersection + analytic offset curves, wired into OSNAP/TRIM/EXTEND/OFFSET); Hatch 41%→50% (pattern library 23→107, real MPOLYGON, hatch-boundary relink extended to ARRAY/ARRAYPOLAR/ARRAYPATH); Blocks/xrefs 61%→68% (canvas grips on every parameter type, multi-parameter-pair authoring, real 2D array grid); Dimensions 52%→58% (DimStyle 7-tab layout); UI/UX fidelity 53%→59% (U5 grip menus, U6 lasso/CLass/isolation, U7 three background context menus); Modify 55%→58%, Layouts/plotting 48%→52%, Leaders/tables 29%→33%, Text/MTEXT 35%→38%, Layers 72%→73%, Ecosystem 22%→24% (SUPERHATCH), Stability 43%→44% (S5 smoke-sweep, one batch not two). 23 BOQ/Quick-Room-calculator commits explicitly excluded from every row (CADCraft's own workflow, no AutoCAD equivalent). Precision input, Inquiry, Draw, Parametric constraints, 3D and Collaboration confirmed unchanged — zero commits touched their paths |
| 2026-12-12 | unchanged (296/491, 453 commands) | ready ≈ 44% (44.3%), mainstream ≈ 36%, essentials ≈ 48% | 1,100–1,800 h | targeted re-audit of the rows touched by 38 commits since the 2026-12-07 baseline, almost all in Blocks/attributes/xrefs/groups 50%→61% (every remaining dynamic-block parameter/action type now has some authoring support — Polar+Move, PolarStretch, Alignment, Array, BasePoint, Lookup; xref editing in place landed; first slice of a draggable Block Editor canvas UI landed); Modify 53%→55% (ARRAYRECT/ARRAYPOLAR grip editing), Hatch 39%→41% (HATCHEDIT real REGION boundary loops), Layouts/plotting 44%→48% (real PUBLISH dialog, Plot Scale preset dropdown), UI/UX fidelity 51%→53% (first draggable authoring graphics, Shift TRIM/EXTEND swap + FILLET/CHAMFER corner), File formats 34%→35% (DWG native-content capture disclosure) also moved; the owner-specific Palen-Suite PUF-panel BOQ engine (5 commits) is excluded — no AutoCAD menu equivalent; every other row/dimension carries forward unchanged |
| 2026-12-07 | unchanged (296/491, 453 commands) | ready ≈ 43% (43.1%), mainstream ≈ 35%, essentials ≈ 48% | 1,140–1,860 h | targeted re-audit of only the rows touched by 13 commits since 2026-11-30 (almost all in Blocks/attributes/xrefs/groups 40%→50% — XY full authoring+placement, Scale action, Rotation/Move/Rotate/Flip interactive placement, real value-set authoring, editing an existing saved graph, REFEDIT nested picking, REFCLOSE's ATTSYNC fold-in, and a corrected XCLIP SPATIAL_FILTER persistence claim); Hatch 38%→39% (MPOLYGON import) and Layouts/plotting 41%→44% (viewport twist now applied to the 2D display) also moved; every other row/dimension carries forward unchanged, zero commits touched them |
| 2026-11-30 | unchanged (296/491, 450 commands) | ready ≈ 43% (42.7%), mainstream ≈ 31%, essentials ≈ 48% | 1,165–1,889 h | full follow-up re-audit completing the 2026-11-23→2026-11-30 window (3 parallel agents): features dimension 43% → 45% (Blocks/xrefs 30→40% the biggest mover — five new dynamic-block authoring slices; Dimensions 47→52% — DimStyle dialog; Geometry precision 41→45% — exact line-ellipse math; Layouts/plotting 38→41% — real CTB/STB codec; Modify 52→53%, Leaders 27→29%; 7 rows confirmed unchanged); ready for real work 41% → 43% (UI/UX 48→50%, File formats 31→34% with a stale "DWG data loss" claim corrected, Hardware 45→48% off a DX12/WARP graphics fix, Stability 42→43%); mainstream 30%→31% |
| 2026-11-23 | unchanged (296/491) | ready ≈ 41% (40.8%), mainstream ≈ 30%, essentials ≈ 48% | 1,220–1,970 h | fresh full weighted re-audit (3 parallel agents, source + `git log --since=2026-10-24`): features dimension 41% → 43% (12 of 14 areas moved or were confirmed unchanged with evidence; 2 stale "doesn't exist" claims corrected — gradients already render properly, MVIEW Restore already works); UI/UX 43% → 48% (Ribbon landed for real); stability 35% → 42% (CI now gates PRs); ecosystem 10% → 22% (AutoLISP/APPLOAD/CUI depth already in gaps.md, not yet reflected here); platforms 75% → 80% (web autosave) |
| 2026-10-10 (merge) | unchanged (233/491 re-scanned) | ready ≈ 38% (37.7%), mainstream ≈ 28%, essentials ≈ 46% | unchanged within rounding | main landed dynamic input pointer boxes (#60), the Ukrainian catalog (#36), WIPEOUT/gradient DXF fixes (#147, #162): UI/UX 40% → 43%, localization 3% → 5% |
| 2026-10-10 (later) | unchanged | ready for real work ≈ 37% (unchanged: already built from the written dimension weights, no hidden judgement); mainstream practitioner ≈ 27%; essentials user ≈ 45% | unchanged | mainstream and essentials numbers added (craftrules standard) |
| 2026-10-10 | 245/491 (50%), engine-only 233/491 | features ≈ 41%, ready for real work ≈ 37% | 1,300–2,100 h | full re-measure in this format (this file) |
| 2026-10-07 | 233/491 (47%) | ≈ 29% overall, 2D ≈ 55% | ≈ 570 h | old ROADMAP: milestone percentages reported by the building agents |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-29 | minor | Targeted re-audit of the 2 rows touched by the 45 commits since the `366f9adf4` baseline (2 parallel read-only agents, source/diff evidence, resuming a prior session interrupted mid-dispatch). **3D modelling, visualisation, rendering 2%→8%**: Phase 3 (Sprints 30-34) landed 5 real solid primitives (`Box3d`/`Cylinder3d`/`Sphere3d`/`Wedge3d`/`Cone3d`) as tested JSON commands with genuine DXF/DWG round-trip, plus an axis-aligned-only UCS (now DXF/DWG-persisted) and exact AABB UNION/SUBTRACT/INTERSECT for boxes only — still missing general BREP booleans (cylinders/spheres/wedges/cones can't be boolean'd at all), EXTRUDE/REVOLVE/SWEEP/LOFT/PRESSPULL/SOLIDEDIT, any tilted-UCS placement, and any real 3D viewport/visual-styles/rendering/sectioning/mesh (the "canvas-render proof" is 2D top-down footprints only) — still by far the largest gap. **Blocks, attributes, xrefs, groups confirmed unchanged at 68%**: of the 45 commits, only 4 touch this row's area and all 4 are either pure test-infrastructure (3 commits, zero production-code diff, re-proving the already-credited generic canvas-click mechanism against previously-untested parameter types) or real code credited to a different row (`14360f753`'s grip dynamic-input field click, already counted under U1/U3/U4/F1); xref/REFEDIT/REFCLOSE/groups paths remain fully untouched. Features dimension 52% (net movement <0.5pp, rounds the same); ready-for-real-work/mainstream/essentials composites unchanged at this resolution |
| 2026-12-26 | minor | Re-audit of Sprint17-24 (2026-12-23 to 2026-12-25, ~22 distinct work items) against the 2026-12-22 baseline: 2 parallel read-only agents, source/commit evidence only. Fresh `cargo xtask parity`: unchanged 297/491 = 60% (registered commands 453 to 455). Of the 12 Mainstream-practitioner dimensions, 10 unchanged; Leaders/tables 33% to 36% (FF2's real MLeader per-object overrides -- leader colour/linetype/arrowhead/text-frame, DXF group codes 91/341/342/292 -- plus F10's new MLEADERALIGN live preview) and Command line/navigation 58% to 59% (U10's 12 more genuinely real-behaviour-backed SETVAR/GETVAR: ACADVER, HANDSEED, XFADECTL, etc.); Precision input nudged 42% to 43% (F20's AUTOSNAP magnet/tooltip checkboxes) but object-snap tracking/dynamic input remain untouched. Recomputed: mainstream practitioner approx 39% (unchanged, rounds identically), ready for real work approx 47% (unchanged). S5's command-smoke-sweep rounds and F13's hatch-pattern growth (107 to 191 patterns, more than this file previously credited) are test-infrastructure/library-size growth, not new depth, so correctly uncredited. Alpha gate unchanged: all 4 failing workflows (precision drafting/tracking, blocks canvas UI, plotting, lossless DWG save) had zero Sprint17-24 commits touching `crates/engine/src/snap/`, `crates/doc/src/dynblock/` or `crates/dwg/`. "Basic dimensions" essentials-user row correctly unchanged -- FF3's radius/diameter R12 DXF export work (file-exchange fidelity, not dimension creation/editing) is DXF-export scoped (merged `194e63cf1` after this audit ran, doesn't change the reasoning). Flagged, not yet quantified: this window's real File-formats-dimension closures (R12 binary DXF, R12 MTEXT/ELLIPSE/DIMENSION degrade, FF7 foreign-handle preservation on first save, FF8 SHX big-font/CJK wiring, FF9 .pc3+SHX-shape linetypes, FF14 SVG `<use>`) are outside this audit's 12-dimension scope and likely leave the File-formats row (36%) under-stated -- queue a dedicated File-formats re-audit next session. Also flagged (pre-existing, unfixed): `docs/roadmap.md`'s alpha-gate table text for "precise drafting with tracking" still cites stale 2026-10-12 evidence contradicted by this file's own 2026-11-23+ audits -- a doc-hygiene fix, not a parity change |
| 2026-12-22 | major | Fresh full weighted re-audit: `git log cabdad85..HEAD` (176 commits since the 2026-12-12 baseline), 2 parallel read-only audit agents (no file edits, source + commit evidence only), parent synthesized the final numbers to avoid merge conflicts. Features dimension 48%→52% (Geometry precision 45%→55% off Top-10 #3's exact ellipse/spline intersection+offset math; Hatch 41%→50% off the 23→107 pattern library, real MPOLYGON and the hatch-boundary relink extended to ARRAY/ARRAYPOLAR/ARRAYPATH; Blocks/xrefs 61%→68% off canvas grips reaching every parameter type, the removed single-pending-parameter-slot wall, and a genuine 2D array grid; Dimensions 52%→58% off the DimStyle 7-tab layout; Modify 55%→58%, Layouts/plotting 48%→52%, Leaders/tables 29%→33%, Text/MTEXT 35%→38%, Layers 72%→73%); ready for real work 44.3%→47.0% (UI/UX fidelity 53%→59% off U5/U6/U7; Ecosystem 22%→24% off SUPERHATCH; Stability 43%→44%; File formats 35%→36%, marginal — no DWG/DXF binary-fidelity work); mainstream practitioner 36%→39% (interaction-fidelity discount loosened 0.90→0.92 on the real context-menu closure); essentials user 48%→49% (discoverability discount loosened 0.93→0.95). Feature breadth 296/491→297/491 (fresh `cargo xtask parity` run), still 60%. 23 BOQ/Quick-Room-calculator commits this window explicitly excluded from every parity row (CADCraft's own workflow, no AutoCAD menu equivalent). Alpha gate unchanged — the 4 failing core workflows (precision drafting/tracking, blocks, plotting, lossless DWG save) had zero commits touching the specific stubs that fail them (object-snap tracking, dynamic input, DWG-binary fidelity), so still pre-alpha despite the composite moving. See [ROADMAP.md](../ROADMAP.md) for the summary propagation |
| 2026-12-12 | moderate | Targeted re-audit of the rows touched by `git log 814da5a0..HEAD` (38 commits since the 2026-12-07 audit baseline, almost all one row). Blocks, attributes, xrefs, groups 50% → 61%: every remaining dynamic-block parameter/action type now has some authoring support — Polar gained a full Move-action slice + interactive canvas placement, PolarStretch action reader/apply (best-effort, no real sample to verify against), Alignment authoring (no action, matches real AutoCAD), Array (1D rectangular repeat, capped at 1000, disclosed simplification vs. a real 2D grid), BasePoint authoring (group codes verified against ACadSharp), Lookup parameter/action (avoids rather than removes the 2026-11-27c `BlockEdit` single-pending-slot wall by carrying the input parameter inside the paired BACTIONTOOL call, single-column scope disclosed); xref editing in place landed (REFEDIT/REFCLOSE write the xref's own source file instead of refusing, direct-reference-only); and the first real slice of a draggable Block Editor canvas UI landed (Linear/Rotation/Point/Flip parameter grips on the BEDIT canvas, drag-to-edit through the existing engine command, proved by a real multi-frame press/move/release gesture — only saved-and-reopened parameters get a grip; new-parameter authoring, action editing and Visibility/Lookup/Xy/Polar/Alignment/BasePoint grips remain JSON-only). Three smaller rows also moved: Modify 53% → 55% (ARRAYRECT/ARRAYPOLAR grip editing closes a gap this file's own evidence column had cited by exact file:line); Hatch and gradients 39% → 41% (HATCHEDIT recreates boundary loops as real REGION objects); Layouts, viewports, plotting 44% → 48% (a real PUBLISH dialog landed, closing the prior audit's own "Still open: PUBLISH" note; Plot dialog Scale preset dropdown). UI/UX fidelity 51% → 53% (first draggable authoring graphics ever; Shift genuinely swaps TRIM/EXTEND and applies a sharp FILLET/CHAMFER corner, both previously advertised in prompt text with no behaviour behind them). File formats 34% → 35% (DWG native-content capture now reports truncation past its cap instead of silently dropping it — disclosure only, not new preserved capability). Features dimension 46% → 48%, Ready for real work 43.1% → 44.3% (≈43% → ≈44%), Mainstream practitioner 35% → 36% (its own area-weighted depth 49.8% → 51.8%, discounts unchanged), Essentials user confirmed ≈48% unchanged (its own OFFSET/TRIM/EXTEND/FILLET row 50% → 52% from the Shift fix, rounds the same after discounts). One owner-specific addition — the Palen-Suite PUF-panel BOQ engine (5 commits: `aafb1cf1`, `e24b9d9d`, `79eeeed9`, `714726ff`) — is explicitly **excluded** from every row: it is a CADCraft-only workflow with no AutoCAD menu equivalent to anchor a parity score against (see `docs/gaps.md`'s own BOQ row instead). Feature breadth re-run fresh via `cargo xtask parity`: unchanged 296/491=60%, 453 registered commands. Every other row/dimension carries forward unchanged — zero commits touched them in this window |
| 2026-12-07 | moderate | Targeted re-audit of only the rows touched since 2026-11-30 (13 commits, almost all one row). Blocks, attributes, xrefs, groups 40% → 50%: XY gained a full authoring slice (parameter+Move action+interactive two-point placement, previously read-only); a Scale action now pairs with Linear; interactive BPARAMETER placement extended to Rotation and BACTIONTOOL to Move/Rotate/Flip; Linear/Rotation value-set limits are now actually authored; a new capability class — editing fields of an existing saved dynamic-block graph (parameter label/description/geometry/value-sets, a saved action's selection, a saved Rotate/Scale action's base point) without regenerating the rest — landed across 6 commits, proved by 17+14 tests; REFEDIT now offers every nesting level; REFCLOSE Save folds ATTSYNC into itself for every other reference. One stale claim corrected: XCLIP's DXF/DWG `SPATIAL_FILTER` persistence, cited as absent, actually landed (bundled into the viewport-twist commit). Hatch and gradients 38% → 39% (MPOLYGON read on DXF import). Layouts, viewports, plotting 41% → 44% (viewport twist now actually applied to the 2D display, not just stored). FF8's new SHX metrics reader is confirmed not wired into text rendering yet, so Text/MTEXT and the File-formats dimension are explicitly left unchanged rather than guessed. Features dimension 45% → 46%, UI/UX fidelity 50% → 51%, Ready for real work recomputes to 43.1% (rounds the same, ≈43%), Mainstream practitioner 34% → 35% (its own area-weighted depth 48.8%→49.8%, discounts unchanged). Essentials user confirmed unchanged at ≈48%. Feature breadth re-run fresh via `cargo xtask parity`: unchanged 296/491=60%, 453 registered commands (up from 451). Every other row/dimension carries forward unchanged — zero commits touched them, confirmed by `git log --since=2026-11-30` |
| 2026-11-30 | major | Completed the 2026-11-23→2026-11-30 re-audit (35 commits: Top-10 #1-#5 slices, F3/F4/F5/F7/F10/F14/F19/FF3/FF5/FF6, a DX12/WARP graphics fix). 3 parallel agents: Draw/Modify/Geometry precision/Layers/Dimensions/Text/Leaders (1 agent, a prior same-day pass already covered the other 7 feature-area rows and this file's own change-log for that half); the 8 non-Features cross-cutting dimensions (1 agent); both read actual source and ran targeted `git log --since` on each row's own paths rather than assuming "no commit mentions this" meant "unchanged" without checking. Features dimension 43%→45%, ready for real work 41%→43%, mainstream practitioner 30%→31%, essentials user unchanged at 48%. One stale claim corrected: "File formats" row's blanket "entity colour books/reactors/custom-class objects lost through DWG" was wrong — entity-level data already round-trips losslessly (`crates/io/tests/it/roundtrip_audit.rs`) |
| 2026-11-23 | major | Fresh full weighted re-audit per `plan/STATUS.md`'s queued task: 3 parallel subagents re-read actual source (`crates/engine/src/cmd/*`, `crates/geom`, `crates/constraints`) and `git log --since=2026-10-24` for all 14 feature-area rows and all 9 cross-cutting dimensions, rather than trusting docs/gaps.md prose (caught stale three times before this pass). Features dimension 41% → 43%, ready for real work 38% → 41%, mainstream practitioner 28% → 30%, essentials user 46% → 48%. Two stale "doesn't exist" claims corrected with evidence (gradients were never flat-rendered; MVIEW Restore already works). Feature breadth (296/491) unchanged, already fresh from 2026-11-21. docs/gaps.md itself was not rewritten in this pass — only this file's scores and evidence columns |
| 2026-11-21 | minor | Feature breadth re-measured by actually running `cargo xtask parity` against current `main`: **296/491 = 60%** engine-covered menu items (up from 233/491 = 47% on 2026-10-10). The weighted "ready for real work" (≈38%), mainstream (≈28%) and essentials (≈46%) composites below are **not re-measured** — those need a full manual per-dimension depth audit (several hours), queued for the next session (see `plan/STATUS.md`). Do not read "ready for real work" as still accurate without that re-audit; feature breadth moving 47%→60% strongly suggests it has improved, but by how much is unmeasured |
| 2026-10-22 | minor | Draw row: RECTANG gained a centre construction mode (`Center` keyword, `center: true`) beside its corner mode (#1127); parity percentages and hours not re-measured |
| 2026-10-12 | minor | Hatch row evidence: Hatch and Gradient / Hatch Edit dialogs; percentages and hours not re-measured |
| 2026-10-12 | minor | Blocks row evidence: Block Editor for static blocks (BEDIT, BSAVE, BSAVEAS, BCLOSE); percentages and hours not re-measured |
| 2026-10-11 | minor | Evidence text of the feature-area rows refreshed for merged work (#397, #406, #408, #417, #420, #433, #448, #451, #453, #459, #468, #507, #510, #525, #534, #546, #547, #558, #563, #564, #567, #571); parity percentages and hours not re-measured |
| 2026-10-10 | minor | Merged main: dynamic input pointer boxes (#60) lift UI/UX to 43%, Ukrainian catalog (#36) lifts localization to 5%; ready 37% → 38%, mainstream 27% → 28%, essentials 45% → 46% |
| 2026-10-10 | minor | Readiness-by-audience table: hours to ~95% for full (1,150–1,850 h), mainstream (570–880 h) and essentials (140–225 h); full number confirmed as an additive weighted sum, unchanged |
| 2026-10-10 | minor | Mainstream-practitioner (≈ 27%) and essentials-user (≈ 45%) numbers with written weights, discounts and user evidence |
| 2026-10-10 | minor | Stage alpha → pre-alpha under the core-workflow gate; remaining-to-alpha row |
| 2026-10-10 | major | Created from the old ROADMAP's parity section; full re-measure with weights, two numbers, per-area hours and calibration from the build session's transcripts |
