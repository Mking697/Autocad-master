# Target-app parity: CADCraft vs AutoCAD 2027

> **Last reviewed:** 2026-11-30 · **Last updated:** 2026-11-30 · **Change:** major (full follow-up re-audit completing the 2026-11-23 → 2026-11-30 window: 3 parallel agents covered the remaining 7 feature-area rows plus all 8 non-Features cross-cutting dimensions, on top of the 7 feature-area rows a prior pass in this same window already corrected. Features dimension 43% → **≈ 45%** (Modify 52→53%, Geometry precision 41→45%, Dimensions 47→52%, Leaders/tables/fields 27→29%, Blocks/attrs/xrefs 30→40%, Layouts/plotting 38→41%; Draw/Layers/Text/Hatch/Inquiry/Constraints/3D/Collaboration confirmed unchanged — no commits touched them). Ready for real work 41% → **≈ 43%** (UI/UX 48→50%, File formats 31→34% with a stale-claim correction, Stability 42→43%, Hardware 45→48% reclassified off a DX12/WARP graphics fix; Performance/Ecosystem/Platforms/Localization/AI confirmed unchanged). Mainstream practitioner 30% → **≈ 34%** — a SECOND, separate correction found right after this pass: the "exchanging files with AutoCAD users" discount (×0.80) cited several already-fixed losses as current; a real regression test (`dwg_does_not_yet_keep_custom_class_entities`) confirms only custom-class entities/objects are genuinely still lost through DWG, not the broader list — discount corrected to ×0.88. Essentials user unchanged at **≈ 48%** (none of the touched rows are essentials-tier commands). Feature breadth unchanged at 296/491=60% (450 registered commands, up from 445, measured via the routine `cargo xtask parity` refresh). Remaining to full parity ≈ 1,220–1,970h → **≈ 1,165–1,889h**) · **Target:** Autodesk AutoCAD 2027

The authoritative assessment of how close CADCraft is to AutoCAD, and how much Opus 5.5 work
remains. [ROADMAP.md](../ROADMAP.md) summarises it, [gaps.md](gaps.md) lists every shortfall,
and the deep checklists are [geometry-parity.md](geometry-parity.md),
[ui-parity.md](ui-parity.md), [file-format-parity.md](file-format-parity.md),
[hardware-parity.md](hardware-parity.md) and [localization-parity.md](localization-parity.md).

## Headline

| Number | Value | Kind |
|---|---|---|
| **Feature breadth** (AutoCAD for Mac menu items with a live command) | **296 / 491 = 60%** by `cargo xtask parity` (measured 2026-11-21; unchanged this pass, 450 registered commands up from 445; mechanical source scan, UI-only items not included) | measured ([parity-checklist.md](parity-checklist.md), `cargo xtask parity`) |
| Feature breadth, 2D menus only (excluding 150 3D items) | **≈ 65%** (222 / 341 by `cargo xtask parity`'s rule) | measured (source scan, 2026-10-10) |
| Feature depth, weighted by use (features dimension) | **≈ 45%** | re-audited (table below) |
| **Ready for real work** | **≈ 43%** | re-audited (dimension table below; weighted 42.7%) |
| Mainstream practitioner (2D drafter, weekly tools) | **≈ 34%** | re-audited ([below](#mainstream-practitioner)) |
| Essentials user (core tools, default settings) | **≈ 48%** | re-audited ([below](#essentials-user)) |
| Remaining to alpha (gate rows) | **≈ 100–160 Opus 5.5 hours** | estimated (not independently re-derived this pass) |
| Remaining to beta | **≈ 560–880 Opus 5.5 hours** | estimated (not independently re-derived this pass) |
| Remaining to full parity | **≈ 1,165–1,889 Opus 5.5 hours** | estimated (sum of the re-audited per-dimension ranges below) |

Stage: **pre-alpha**. Four of the five core workflows fail the [alpha gate](roadmap.md#alpha-gate) (precise drafting with tracking, blocks, plotting, lossless DWG save), and ready for real work is under the ~40% alpha bar (now just over it in the weighted composite, but the gate is pass/fail per workflow, not the composite — still pre-alpha). Alpha is ≈ 100–160 h away.

## Readiness by audience

| Audience | Ready % | Opus 5.5 agent wall-clock hours to ~95% | Work that dominates |
|---|---:|---|---|
| Full target (ready for real work) | ≈ 41% | ≈ 1,070–1,720 h (≈ 70% parallelises across 4–6 agents: ≈ 280–450 h elapsed) | 3D kernel (300–450 h, still the largest single gap, untouched since 2026-10-24), DWG/DXF binary fidelity, AutoLISP/ecosystem depth (now 22%, up from 10%), blocks/xrefs/dynamic blocks, localization |
| Mainstream practitioner (2D drafter) | ≈ 30% | ≈ 530–820 h (≈ 70% parallelises: ≈ 140–220 h elapsed) | lossless DWG exchange and a real-file corpus, precision input (tracking, dynamic input — unchanged this pass), 2D geometry precision, blocks/xrefs/dynamic-block authoring, annotation depth |
| Essentials user | ≈ 48% | ≈ 130–210 h (≈ 50% parallelises across 3 agents: ≈ 55–105 h elapsed) | stubbed options in basic draw/modify commands (array grips, CV editing), opening DWGs people send, plot dialog, dynamic-block authoring |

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
| Modify | 18% | 53% | 9.5 |
| Precision input (snaps, tracking, coordinate entry, dynamic input) | 13% | 40% | 5.2 |
| Layers and properties | 8% | 72% | 5.8 |
| Dimensions | 10% | 52% | 5.2 |
| Text and MTEXT | 6% | 35% | 2.1 |
| Leaders and tables | 3% | 29% | 0.9 |
| Hatch | 5% | 38% | 1.9 |
| Blocks, attributes, xrefs | 8% | 40% | 3.2 |
| Layouts and plotting | 8% | 41% | 3.3 |
| Inquiry and utilities (incl. autosave) | 3% | 32% | 1.0 |
| Command line and navigation | 3% | 58% | 1.7 |
| **Average depth** | 100% | | **≈ 48.8%** |

Depths re-audited 2026-11-30 against actual source and `git log --since=2026-11-23`: Modify
(exact line-ellipse TRIM/EXTEND), Dimensions (DimStyle Manager dialog), Leaders/tables (MLeader
block-content fields), Blocks/xrefs (five dynamic-block authoring slices, Polar/Xy/BasePoint
grips, real XCLIP rendering) and Layouts/plotting (real binary CTB/STB codec) all got real bumps
this window; Draw, Precision input, Layers, Text, Hatch, Inquiry and Command line/navigation
found no direct evidence of movement and are confirmed unchanged. File I/O is not an area here;
it is counted once, as the file-exchange discount.

| Discount | Factor | Evidence |
|---|---:|---|
| Interaction fidelity (beyond the precision-input area) | ×0.90 | hot-grip options ignored (array grips still explicitly unimplemented, `array.rs:574,948,677,1057`), no context menus, selection keywords W/C/F/WP/CP rejected (#224), transparent 'ZOOM cancels the running command (#220), ELLIPSE/BREAK keywords ignored (#219) — confirmed unchanged this pass |
| Stability on real machines | ×0.88 | CI gate unchanged this window; a real cross-crate `GripShape` non-exhaustive-match regression was found and fixed, and a self-corrected false "DWG data loss" finding (Top-10 #1) — both evidence the gate chain works, not new gate changes; no full-command UI smoke test yet (S5 open) |
| Exchanging files with AutoCAD users | ×0.88 | **corrected 2026-11-30**: most of the previously-cited "entity colour books/reactors/table-record xdata through DWG" losses turned out to be a stale claim — a new regression test (`dwg_keeps_extension_dictionaries_xrecords_and_entity_xdata`) proves these already round-trip losslessly. Real remaining friction: whole custom-class entities/objects are still genuinely dropped through DWG (acadrust gap, now covered by its own test, `dwg_does_not_yet_keep_custom_class_entities`), R12 binary DXF/DWG are rejected, raster images have no attach/display path (FF10), 3D-adjacent entities (3DSOLID/BODY/SURFACE/MESH/proxy) are dropped by DWG; a 10 MB DWG failed (#57), never checked in AutoCAD |

**Mainstream practitioner ≈ 48.8% × 0.90 × 0.88 × 0.88 ≈ 34%** (re-audited 2026-11-30, file-exchange discount corrected). It is lower than
ready for real work (≈ 43%) for CADCraft, unlike most apps: the full number credits additively
what CADCraft does well beyond 2D drafting (platforms 80%, performance 60%, ecosystem 22%), while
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
| OFFSET, TRIM (quick), EXTEND, FILLET | 10% | 50% | 5.0 |
| Running object snaps, ortho, polar | 10% | 55% | 5.5 |
| Basic dimensions (linear, aligned, radius) | 8% | 62% | 5.0 |
| TEXT and MTEXT | 5% | 55% | 2.8 |
| Layers (create, colour, on/off) | 7% | 77% | 5.4 |
| Pan, zoom, picking and window selection | 5% | 65% | 3.3 |
| Undo, redo | 3% | 85% | 2.6 |
| Save and reopen own drawings | 4% | 75% | 3.0 |
| Print or export to PDF | 3% | 47% | 1.4 |
| **Average depth** | 100% | | **≈ 65.5%** |

Re-audited 2026-11-30: confirmed unchanged since 2026-11-23 — none of this window's 35 commits
(dynamic-block authoring, exact line-ellipse math, DimStyle dialog, MLeader fields, CTB/STB codec,
DX12/WARP graphics fix) touch an essentials-tier command or discount; carried forward unchanged.

| Discount | Factor | Evidence |
|---|---:|---|
| Launch and stability | ×0.92 | startup crash on Intel UHD graphics (#33, fixed in 0.4.0), lines not visible (#44, confirmed already fixed 2026-11-23), Linux mouse delay (#25), web open/save fixed (#55, #133, confirmed already fixed); CI now gates every PR with `cargo xtask ci` |
| Discoverability and UI clarity | ×0.93 | no right-click menus still (dynamic input got real pointer boxes in #60); a standalone Match Properties Settings dialog and a Geometric Tolerance dialog landed since 2026-10-24, but Print still has no plot dialog (#160) |
| Opening files people send them | ×0.85 | DWGs from others untested on real files; a 10 MB DWG failed (#57); `.dxf` from Finder fails (#158); pre-2007 CJK/Cyrillic DXF garbled (no code pages); no binary-DWG-fidelity work landed since 2026-10-24 |

**Essentials user ≈ 65.5% × 0.92 × 0.93 × 0.85 ≈ 48%** (re-audited 2026-11-23).

## By feature area (the features dimension)

Weights are the share of a typical AutoCAD user's working time (2D drafters and detailers are
the large majority; 3D modelling and cloud features are a minority). Percentages are depth, not
presence: an option that prints "not available yet" doesn't count.

| Area | Weight | Parity | Remaining (Opus 5.5 h) | Evidence and main gaps | Doc |
|---|---:|---:|---|---|---|
| Draw (2D) | 13% | 60% | 15–25 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits touching `draw.rs`/`draw2/*`. `draw.rs:1323` still returns "CV: not available yet" for control-vertex editing. ARC 11/11, CIRCLE 6/6, RECTANG all options, REVCLOUD, WIPEOUT, XLINE, PLINE/SPLINE options done; MLINE, REGION and HELIX are objects; isometric drafting done | [gaps](gaps.md#features) |
| Modify | 15% | 52% → **53%** | 35–55 → **33–53** | Up slightly (re-audited): TRIM/EXTEND gained exact line–ellipse crossing math (commit `314d0518`, `cmd/modify.rs::line_ellipse_params`/`edge_segments_ex`, lines ~940–1012/1207) replacing tessellated chord candidates for a LINE trimmed/extended across an ELLIPSE edge — narrow, one primitive pair. Array grip-editing still explicitly unimplemented, confirmed unchanged: `cmd/array.rs:574,948,677,1057` all still return "...not available yet" | [gaps](gaps.md#features) |
| Geometry precision | 10% | 41% → **45%** | 65–105 → **55–90** | Up (re-audited): real new exact math, not tessellated — `crates/geom/src/intersect.rs::line_ellipse` (affine-map derivation, 3 new tests) and `Ellipse::closest` (Newton's method) are wired into OSNAP INT/APP/NEA and XLINE/RAY (`crates/engine/src/snap.rs:347`) and TRIM/EXTEND (`cmd/modify.rs`), closing the prior row's cited ellipse gap. Spline intersection, offset and closest-point remain tessellated/untouched | [geometry-parity](geometry-parity.md) |
| Layers and properties | 7% | 72% | 8–13 | **Confirmed unchanged since 2026-11-23** (re-audited): the only touching commit (`d0ceb716`, F19) wires the already-existing MATCHPROP Settings dialog (landed 2026-11-21, already counted) to the running command's own "Settings" keyword — a UX-routing convenience, not new dialog depth. Linetype count (19 of ~45) and transparency/Quick Properties unchanged | [gaps](gaps.md#features) |
| Dimensions | 9% | 47% → **52%** | 22–32 → **18–27** | Up (re-audited): a real Dimension Style Manager dialog landed (`ui-egui/src/managers.rs::dimstyle`, ~214 lines: style list, Set Current/New, ~45 of DimStyle's ~65 fields), routed through the already-complete `run_dimstyle`/`apply_fields` — closes the prior audit's cited gap verbatim. Still no pickers for 11 colour/block-name/linetype/lineweight fields, no 7-tab AutoCAD layout | [gaps](gaps.md#features) |
| Text and MTEXT | 6% | 35% | 30–45 | **Confirmed unchanged since 2026-11-23** (re-audited): zero commits touch any text/mtext files in the window. No FIELD command exists anywhere in `crates/engine/src/cmd/*.rs`; editor still a dialog not in-place; no SHX | [gaps](gaps.md#features) |
| Leaders, tables, fields | 4% | 27% → **29%** | 23–33 → **21–31** | Up slightly (re-audited): MLEADERSTYLE's already-engine-modeled block-content fields (`annotative`/`block`/`blockScale`/`blockCenter`) are now exposed in `managers.rs::mleader_style`, which previously showed only 5 of 11 fields — the engine (`cmd/props.rs::run_mleaderstyle`) was already complete, only the dialog lagged. `blockAttribs` key/value UI and FIELD remain absent | [gaps](gaps.md#features) |

| Hatch and gradients | 5% | 38% | 13–22 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits touching `cmd/hatch`, `render/src/hatch.rs` or `doc/src/library.rs`; still 23 of ~85 patterns, no new claims to correct | [gaps](gaps.md#features) |
| Blocks, attributes, xrefs, groups | 9% | 30% → **40%** | 70–108 → **48–75** | Up substantially (re-audited, 9 commits touch this row): dynamic-block **authoring** went from fully absent to five real vertical slices — Linear+Stretch, Point+Move, Visibility, Rotation+Rotate, Flip, each via `bparameter`/`bactiontool` JSON commands (`crates/doc/src/dynblock/author.rs:44-404`) with its own BSAVE→DXF-byte-round-trip engine test (`crates/engine/tests/bparameter_bactiontool.rs`, 334 lines, 5 `#[test]`s). The old claim that `cmd/blocks/bedit.rs:123-126` "explicitly refuses to edit dynamic parameters/actions" is now **false** and corrected: it only echoes a (stale) hint mentioning just Linear/Stretch (`bedit.rs:126`) while BPARAMETER/BACTIONTOOL already author all five kinds. Also landed: Polar/Xy parameters read from other programs' files are no longer inert — they get draggable grips and Properties-palette entries (`crates/doc/src/dynblock/grips.rs:233,256`), and BasePoint parameter gained a grip too (`grips.rs:296`, commit f980e3cb). XCLIP rendering is real now: clipped block/xref geometry is genuinely hidden on canvas *and* in plot/export, not just in the data model (`crates/render/src/clip.rs` `PolyClip`/`new_inverted`, `crates/render/src/lib.rs:1784-1819`, proven by `crates/render/tests/it/xclip.rs`'s 6 tests including invert and plot-parity). Still missing: authoring is JSON-command-only with no draggable Block Editor UI graphics; XCLIP still has no DXF/DWG `SPATIAL_FILTER` persistence (confirmed current, `docs/xclip.md:7-10`); MINSERT array copies still share one clip boundary | [gaps](gaps.md#features) |
| Layouts, viewports, plotting | 9% | 38% → **41%** | 30–45 → **26–40** | Up slightly (re-audited, 1 commit touches this row): plot styles moved from "unchanged" to real — a genuine binary CTB/STB codec (60-byte header, zlib-DEFLATE body, full key/value grammar) now backs `STYLESMANAGER`'s load/save (`crates/doc/src/ctb.rs`, 368 lines, wired at `cmd/layout/plotstyle.rs:301-352`), not a stub. PUBLISH, polygonal/object/clipped-viewport authoring, and everything else in the row unchanged | [gaps](gaps.md#features) |
| Inquiry and utilities | 4% | 32% | 28–42 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits under `crates/engine/src/cmd/inquiry`; the COMPARE/BOQ polish cited in the prior audit was from the *previous* window (2026-10-24→2026-11-23), not this one — no new movement to report | [gaps](gaps.md#features) |
| Parametric constraints | 2% | 50% | 20–30 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits touching `crates/constraints`; still all 12 geometric and dimensional constraints, own LM solver, DOF report, CONSTRAINTINFER | [geometry-parity](geometry-parity.md#constraint-solver--50) |
| 3D modelling, visualisation, rendering | 5% | 2% | 300–450 | **Confirmed unchanged since 2026-11-23** (re-audited): direct search still finds no `*3d*` files anywhere under `crates/`, no UCS/3dorbit/extrude/solid-modelling commands, and no commits in the window touch anything 3D-shaped — still the largest single remaining gap | [gaps](gaps.md#features) |
| Collaboration and cloud (Sheet Set Manager, Share, Traces, Markup Import, Activity Insights, DWG Compare) | 2% | 15% | 35–62 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits under `cmd/file/compare`; the COMPARE/COMPAREEXPORT completeness noted previously was from the *prior* window — no new movement, and `sheetset`/`SheetSet` still has zero references anywhere in `crates/` | [gaps](gaps.md#features) |
| **Features dimension** | 100% | **≈ 45%** | **658–1,018** | | |

## By dimension (ready for real work)

| Dimension | Weight | Parity | Remaining (h) | Kind | Doc |
|---|---:|---:|---|---|---|
| Features (table above) | 35% | 45% | 658–1,018 | re-audited | this file |
| UI/UX fidelity (point entry, snaps, tracking, dynamic input, grips, selection, command line, chrome) | 15% | 48% → **50%** | 90–150 → **80–140** | Up (re-audited): dynamic-block authoring grew five new BPARAMETER/BACTIONTOOL vertical slices this window (Point+Move, Visibility, Rotation+Rotate, Flip, plus consumer-side Polar/Xy/BasePoint grips) and a real cross-crate `GripShape` non-exhaustive-match regression (silently broke native+wasm builds after the Rotation/Flip work) was found and fixed with genuine distinct grip shapes, not a stub | [ui-parity](ui-parity.md) |
| File formats (DWG/DXF fidelity first) | 20% | 31% → **34%** | 165–275 → **150–250** | Up, with two stale-claim corrections verified by real tests (not assumed): entity xdata/xdict/reactors/colour-book colours DO round-trip losslessly through DWG (`crates/io/tests/it/roundtrip_audit.rs::dwg_keeps_extension_dictionaries_xrecords_and_entity_xdata`, which already existed and passes — the old row's claim that these were lost was wrong). Whole custom-class entities/objects genuinely do NOT survive DWG (acadrust gap) — this is real, confirmed with a brand-new regression test (`dwg_does_not_yet_keep_custom_class_entities`) added 2026-11-30 specifically because an earlier audit pass had wrongly claimed this was *also* fixed; don't trust that claim without it. FF3 is genuinely new: R12 ASCII DXF write (`crates/io/src/dxf_write_r12.rs`) and R14 DWG read/write newly exposed (`crates/dwg/src/lib.rs`, `crates/dxf/src/version.rs`), now reflected in `file-format-parity.md`'s version table (it previously still said "no"); binary R12 DXF and R12 DWG remain explicitly rejected | [file-format-parity](file-format-parity.md) |
| Stability and correctness | 10% | 42% → **43%** | 25–40 | Slight up: `.github/workflows/` itself is unchanged this window (the PR-gating change predates 2026-11-23); the `GripShape` regression above is itself evidence the existing gate chain (`cargo check`/`cargo xtask wasm`) catches real cross-crate breaks, and a self-corrected false "DWG data loss" finding (Top-10 #1) is a good-practice example. `crates/engine/src/guard.rs` untouched — no new `catch_unwind` coverage | [gaps](gaps.md#stability) |
| Performance | 5% | 60% | 20–40 | **Confirmed unchanged since 2026-11-23**: no commits touch perf/bench paths | [hardware-parity](hardware-parity.md#performance-on-hardware-internal-numbers-only) |
| Ecosystem and automation (AutoLISP/Visual LISP, .NET/ObjectARX, CUI, APPLOAD, Express Tools, App Store) | 5% | 22% | 100–170 | **Confirmed unchanged since 2026-11-23**: zero commits touch any LISP/CUI/APPLOAD/Express-Tools path | [gaps](gaps.md#ecosystem-and-automation) |
| Hardware | 3% | 45% → **48%** | 15–25 → **12–20** | Up (reclassified from Platforms): `2311fffb` (`apps/cadcraft/src/graphics.rs`) makes `graphics::configure` detect a DX12 software ("WARP") adapter on older iGPUs (e.g. Intel HD 4600) and fall back to GL — a hardware-compatibility fix for a specific real-world GPU class | [hardware-parity](hardware-parity.md) |
| Platforms | 3% | 80% | 10–20 | **Confirmed unchanged since 2026-11-23** (the DX12/WARP fix above is Hardware, not an OS-target change; the web Ribbon-default parity tweak is cosmetic) | [gaps](gaps.md#platforms) |
| Localization | 3% | 5% | 60–100 | **Confirmed unchanged since 2026-11-23**: `crates/ui-egui/src/i18n/mod.rs` untouched | [localization-parity](localization-parity.md) |
| AI features (Autodesk Assistant, Smart Blocks, Markup Assist) | 1% | 20% | 40–80 | **Confirmed unchanged since 2026-11-23**: no in-app-AI commits | [gaps](gaps.md#ai-features) |
| **Ready for real work** | 100% | **≈ 43%** (weighted 42.7%) | **≈ 1,165–1,889** | | |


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
| 2026-11-30 | unchanged (296/491, 450 commands) | ready ≈ 43% (42.7%), mainstream ≈ 31%, essentials ≈ 48% | 1,165–1,889 h | full follow-up re-audit completing the 2026-11-23→2026-11-30 window (3 parallel agents): features dimension 43% → 45% (Blocks/xrefs 30→40% the biggest mover — five new dynamic-block authoring slices; Dimensions 47→52% — DimStyle dialog; Geometry precision 41→45% — exact line-ellipse math; Layouts/plotting 38→41% — real CTB/STB codec; Modify 52→53%, Leaders 27→29%; 7 rows confirmed unchanged); ready for real work 41% → 43% (UI/UX 48→50%, File formats 31→34% with a stale "DWG data loss" claim corrected, Hardware 45→48% off a DX12/WARP graphics fix, Stability 42→43%); mainstream 30%→31% |
| 2026-11-23 | unchanged (296/491) | ready ≈ 41% (40.8%), mainstream ≈ 30%, essentials ≈ 48% | 1,220–1,970 h | fresh full weighted re-audit (3 parallel agents, source + `git log --since=2026-10-24`): features dimension 41% → 43% (12 of 14 areas moved or were confirmed unchanged with evidence; 2 stale "doesn't exist" claims corrected — gradients already render properly, MVIEW Restore already works); UI/UX 43% → 48% (Ribbon landed for real); stability 35% → 42% (CI now gates PRs); ecosystem 10% → 22% (AutoLISP/APPLOAD/CUI depth already in gaps.md, not yet reflected here); platforms 75% → 80% (web autosave) |
| 2026-10-10 (merge) | unchanged (233/491 re-scanned) | ready ≈ 38% (37.7%), mainstream ≈ 28%, essentials ≈ 46% | unchanged within rounding | main landed dynamic input pointer boxes (#60), the Ukrainian catalog (#36), WIPEOUT/gradient DXF fixes (#147, #162): UI/UX 40% → 43%, localization 3% → 5% |
| 2026-10-10 (later) | unchanged | ready for real work ≈ 37% (unchanged: already built from the written dimension weights, no hidden judgement); mainstream practitioner ≈ 27%; essentials user ≈ 45% | unchanged | mainstream and essentials numbers added (craftrules standard) |
| 2026-10-10 | 245/491 (50%), engine-only 233/491 | features ≈ 41%, ready for real work ≈ 37% | 1,300–2,100 h | full re-measure in this format (this file) |
| 2026-10-07 | 233/491 (47%) | ≈ 29% overall, 2D ≈ 55% | ≈ 570 h | old ROADMAP: milestone percentages reported by the building agents |

## Revision history

| Date | Change | Summary |
|---|---|---|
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
