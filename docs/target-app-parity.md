# Target-app parity: CADCraft vs AutoCAD 2027

> **Last reviewed:** 2026-12-07 · **Last updated:** 2026-12-12 · **Change:** moderate (targeted re-audit of the rows touched by 38 commits since 2026-12-07's audit baseline — almost all landing in Blocks/attributes/xrefs/groups: every remaining dynamic-block parameter/action type now has some authoring support (Polar+Move, PolarStretch, Alignment, Array, BasePoint, Lookup — the last avoiding the 2026-11-27c `BlockEdit`-model wall rather than removing it), xref editing in place (REFEDIT/REFCLOSE now write the xref's own source file instead of refusing outright) landed, and the first real slice of a draggable Block Editor canvas UI landed (Linear/Rotation/Point/Flip parameter grips, drag-to-edit) — row moves 50% → **≈ 61%**. Three smaller rows also moved: Modify 53% → **≈ 55%** (ARRAYRECT/ARRAYPOLAR grip editing — "Select grip to edit array" — closes a gap this file's own evidence column cited by file:line); Hatch and gradients 39% → **≈ 41%** (HATCHEDIT now recreates boundary loops as real REGION objects instead of a narrower edit); Layouts, viewports, plotting 44% → **≈ 48%** (a real PUBLISH dialog landed, closing a gap the prior audit explicitly listed as "still open"; Plot dialog's Scale row gained AutoCAD's own preset-ratio dropdown). File formats ticked up slightly (34% → 35%: DWG native-content capture now reports truncation past its cap instead of silently dropping it — a disclosure fix, not new preserved capability). UI/UX fidelity ticked up (51% → 53%: the first draggable Block Editor authoring graphics ever, plus Shift now genuinely swaps TRIM/EXTEND and applies a sharp FILLET/CHAMFER corner — both previously advertised in prompt text with no behaviour behind them). Features dimension 46% → 48%; Ready for real work 43% → **≈ 44%**; Mainstream practitioner 35% → **≈ 36%**; Essentials user unchanged at ≈48% (its own OFFSET/TRIM/EXTEND/FILLET row ticked 50%→52% from the same Shift fix, but rounds the same after discounts). One owner-specific addition (the Palen-Suite PUF-panel BOQ engine, 5 commits) is **excluded** from every row above: it is a CADCraft-only workflow with no AutoCAD menu equivalent, so it cannot move an AutoCAD-menu-anchored parity score — see `docs/gaps.md`'s BOQ row instead. Previous change: moderate (targeted re-audit of only the rows touched by the 13 commits since 2026-11-30, almost all landing in one row: Blocks/attributes/xrefs/groups 40% → **≈ 50%** — XY parameter gained a full authoring vertical slice (parameter + paired Move action) plus interactive two-point canvas placement; a Scale action now pairs with the Linear parameter; interactive BPARAMETER placement extended to Rotation and interactive BACTIONTOOL extended to Move/Rotate/Flip; Linear/Rotation value-set limits (min/max/increment/list) are now genuinely authored, not always "none"; a wholly new capability — editing fields of an *existing saved* dynamic-block graph (parameter label/description/geometry/value-sets, a saved action's selection, a saved Rotate/Scale action's current base point) without regenerating the rest — landed across 6 commits; REFEDIT now offers every nesting level when picking a reference nested inside another; REFCLOSE Save folds ATTSYNC into itself, reconciling every *other* reference's attributes when the edit added/removed an attribute definition; and XCLIP's DXF/DWG `SPATIAL_FILTER` persistence (previously cited as absent) turned out to have landed as a bundled side-effect of the viewport-twist commit — corrected. Three smaller rows also moved: Hatch and gradients 38% → **≈ 39%** (MPOLYGON is now read on DXF import instead of silently dropped); Layouts, viewports, plotting 41% → **≈ 44%** (paper-viewport plan-view twist is now actually applied to the 2D display — DCS/WCS conversion, rotated culling, OSNAP/MATCHPROP/MSPACE pan-zoom — closing a gap U11 had flagged since 2026-11-17 as "kept but not applied"). FF8's new clean-room SHX binary metrics reader (`crates/fonts/src/shx.rs`) is confirmed **not** wired into `TextFont`/`shape_line` yet, so it changes zero user-visible depth — Text/MTEXT and the File-formats dimension are left unchanged, not bumped on a claim that can't be verified be... [truncated]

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
| **Feature breadth** (AutoCAD for Mac menu items with a live command) | **296 / 491 = 60%** by `cargo xtask parity` (re-run fresh 2026-12-12: unchanged, 453 registered commands; mechanical source scan, UI-only items not included) | measured ([parity-checklist.md](parity-checklist.md), `cargo xtask parity`) |
| Feature breadth, 2D menus only (excluding 150 3D items) | **≈ 65%** (222 / 341 by `cargo xtask parity`'s rule) | measured (source scan, 2026-10-10) |
| Feature depth, weighted by use (features dimension) | **≈ 48%** | re-audited (table below) |
| **Ready for real work** | **≈ 44%** | re-audited (dimension table below; weighted 44.3%) |
| Mainstream practitioner (2D drafter, weekly tools) | **≈ 36%** | re-audited ([below](#mainstream-practitioner)) |
| Essentials user (core tools, default settings) | **≈ 48%** | re-audited ([below](#essentials-user)) |
| Remaining to alpha (gate rows) | **≈ 90–145 Opus 5.5 hours** | estimated (not independently re-derived this pass) |
| Remaining to beta | **≈ 540–850 Opus 5.5 hours** | estimated (not independently re-derived this pass) |
| Remaining to full parity | **≈ 1,100–1,800 Opus 5.5 hours** | estimated (sum of the re-audited per-dimension ranges below) |

Stage: **pre-alpha**. Four of the five core workflows fail the [alpha gate](roadmap.md#alpha-gate) (precise drafting with tracking, blocks, plotting, lossless DWG save), and ready for real work is over the ~40% alpha bar in the weighted composite — the gate is pass/fail per workflow, not the composite, so this is still pre-alpha. Alpha is ≈ 90–145 h away.

## Readiness by audience

| Audience | Ready % | Opus 5.5 agent wall-clock hours to ~95% | Work that dominates |
|---|---:|---|---|
| Full target (ready for real work) | ≈ 44% | ≈ 1,040–1,670 h (≈ 70% parallelises across 4–6 agents: ≈ 270–440 h elapsed) | 3D kernel (300–450 h, still the largest single gap, untouched), DWG/DXF binary fidelity, AutoLISP/ecosystem depth, a real draggable Block Editor UI (first slice landed 2026-12-12 — Linear/Rotation/Point/Flip parameter grips only; new-parameter authoring and action editing/Visibility/Lookup/Xy/Polar/Alignment/BasePoint grips still JSON-only), localization |
| Mainstream practitioner (2D drafter) | ≈ 36% | ≈ 500–780 h (≈ 70% parallelises: ≈ 130–210 h elapsed) | lossless DWG exchange and a real-file corpus, precision input (tracking, dynamic input — unchanged this pass), 2D geometry precision, the rest of dynamic-block authoring (canvas UI depth, Array's full 2D grid), annotation depth |
| Essentials user | ≈ 48% | ≈ 125–205 h (≈ 50% parallelises across 3 agents: ≈ 55–100 h elapsed) | stubbed options in basic draw/modify commands (array grip editing landed 2026-12-12 for ARRAYRECT/ARRAYPOLAR; CV editing still absent), opening DWGs people send, plot dialog, dynamic-block authoring |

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
| Modify | 18% | 53% → **55%** | 9.9 |
| Precision input (snaps, tracking, coordinate entry, dynamic input) | 13% | 40% → **42%** | 5.5 |
| Layers and properties | 8% | 72% | 5.8 |
| Dimensions | 10% | 52% | 5.2 |
| Text and MTEXT | 6% | 35% | 2.1 |
| Leaders and tables | 3% | 29% | 0.9 |
| Hatch | 5% | 39% → **41%** | 2.1 |
| Blocks, attributes, xrefs | 8% | 50% → **61%** | 4.9 |
| Layouts and plotting | 8% | 44% → **48%** | 3.8 |
| Inquiry and utilities (incl. autosave) | 3% | 32% | 1.0 |
| Command line and navigation | 3% | 58% | 1.7 |
| **Average depth** | 100% | | **≈ 49.8% → ≈ 51.8%** |

Depths re-audited 2026-12-12 against actual source and `git log 814da5a0..HEAD` (38 commits since
the 2026-12-07 audit baseline, mostly one row): Blocks/xrefs is again the mover — every remaining
dynamic-block parameter/action type now has some authoring support (Polar+Move, PolarStretch,
Alignment, Array, BasePoint, Lookup), xref editing in place (REFEDIT/REFCLOSE write the xref's own
source file instead of refusing), and the first slice of a draggable Block Editor canvas UI (see
the By-feature-area table below for the full evidence). Modify ticked up (ARRAYRECT/ARRAYPOLAR grip
editing). Hatch ticked up (HATCHEDIT recreates boundary loops as real REGION objects). Layouts/
plotting ticked up (a real PUBLISH dialog, plus a Plot dialog Scale preset dropdown). Precision
input ticked up (Shift now genuinely swaps TRIM/EXTEND and applies a sharp FILLET/CHAMFER corner,
both previously advertised in prompt text with no behaviour behind them). Draw, Layers, Dimensions,
Text, Leaders/tables, Inquiry and Command line/navigation had zero commits touching their paths
this window and carry forward unchanged. File I/O is not an area here; it is counted once, as the
file-exchange discount (unchanged this window — the one touching commit, FF1's DWG native-content
capture reporting, discloses a cap being hit rather than changing what's actually preserved).

| Discount | Factor | Evidence |
|---|---:|---|
| Interaction fidelity (beyond the precision-input area) | ×0.90 | no context menus, transparent 'ZOOM cancels the running command (#220), ELLIPSE/BREAK keywords ignored (#219) — confirmed unchanged this pass. **Corrected 2026-12-19**: the "selection keywords W/C/F/WP/CP rejected (#224)" claim in this row was stale — re-verified against actual source: `crates/engine/src/select.rs` (`SelectKind::{Window,Crossing,Fence,WPolygon,CPolygon}`, parsed from `"w"/"c"/"f"/"wp"/"cp"`) and a dedicated regression file, `crates/engine/tests/it/selection_modes.rs` (present since the initial import, well before this row's own #224 citation), prove Window/Crossing/Fence/WPolygon/CPolygon selection at "Select objects" already work and are covered; `docs/gaps.md`'s U6 row already says so. This doesn't raise the discount factor itself (plenty of other interaction-fidelity stubs remain, e.g. hot-grip options on other commands), but the stale evidence citation is removed. **Corrected 2026-12-12**: the previously-cited "array grips still explicitly unimplemented" claim is now stale — ARRAYRECT/ARRAYPOLAR grip editing ("Select grip to edit array") landed (`cmd/array.rs`); this doesn't raise the discount factor itself (it's one specific stub among many under "hot-grip options ignored" more broadly, which remains true for other commands), but the old file:line citation is removed so it isn't quoted as still-open evidence |
| Stability on real machines | ×0.88 | CI gate unchanged this window; a real cross-crate `GripShape` non-exhaustive-match regression was found and fixed, and a self-corrected false "DWG data loss" finding (Top-10 #1) — both evidence the gate chain works, not new gate changes; no full-command UI smoke test yet (S5 open) |
| Exchanging files with AutoCAD users | ×0.88 | **corrected 2026-11-30**: most of the previously-cited "entity colour books/reactors/table-record xdata through DWG" losses turned out to be a stale claim — a new regression test (`dwg_keeps_extension_dictionaries_xrecords_and_entity_xdata`) proves these already round-trip losslessly. Real remaining friction: DXF-origin custom classes lacking source DWG bytes cannot be encoded as DWG (the actual regression is `dwg_rejects_unsupported_custom_entities_without_mutating_drawing`; existing `crates/dwg/src/lib.rs::capture_native`/`apply_native` already carries same-version DWG-origin unknown entities/objects). The acadrust 0.6.6 writer validates and refuses absent/mismatched raw bytes (`io/dwg/dwg_writer.rs:231-263`), so this is a reported save error, not silent deletion. Byte preservation of a real third-party custom-class DWG still needs an owner-supplied licensed fixture. R12 binary DXF/DWG are rejected, raster images have no attach/display path (FF10), 3D-adjacent entities (3DSOLID/BODY/SURFACE/MESH/proxy) are dropped by DWG; a 10 MB DWG failed (#57), never checked in AutoCAD |

**Mainstream practitioner ≈ 51.8% × 0.90 × 0.88 × 0.88 ≈ 36%** (re-audited 2026-12-12: average depth rose 49.8%→51.8% from the Blocks/xrefs, Modify, Hatch, Layouts/plotting and Precision-input moves above; discounts unchanged in factor — the interaction-fidelity evidence column was corrected for the array-grips stub closing, but the 0.90 factor itself still reflects every other still-open stub it covers). It is lower than
ready for real work (≈ 44%) for CADCraft, unlike most apps: the full number credits additively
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
| OFFSET, TRIM (quick), EXTEND, FILLET | 10% | 50% → **52%** | 5.2 |
| Running object snaps, ortho, polar | 10% | 55% | 5.5 |
| Basic dimensions (linear, aligned, radius) | 8% | 62% | 5.0 |
| TEXT and MTEXT | 5% | 55% | 2.8 |
| Layers (create, colour, on/off) | 7% | 77% | 5.4 |
| Pan, zoom, picking and window selection | 5% | 65% | 3.3 |
| Undo, redo | 3% | 85% | 2.6 |
| Save and reopen own drawings | 4% | 75% | 3.0 |
| Print or export to PDF | 3% | 47% | 1.4 |
| **Average depth** | 100% | | **≈ 65.5% → ≈ 65.7%** |

Re-audited 2026-12-12: one row moved — OFFSET/TRIM/EXTEND/FILLET 50% → 52% (Shift now genuinely
swaps TRIM for EXTEND, or EXTEND for TRIM, for that one pick, and applies a sharp FILLET/CHAMFER
corner without changing the remembered radius/distance settings; both prompts had advertised this
in their own text with no behaviour behind it until this commit). None of this window's other 37
commits (the rest of F3's dynamic-block authoring, F2's xref REFEDIT, F13's HATCHEDIT, F14's
PUBLISH/Plot-dialog work, U4's array grip editing, FF1's DWG native-content reporting, or the
owner-specific BOQ engine) touch an essentials-tier command or discount.

| Discount | Factor | Evidence |
|---|---:|---|
| Launch and stability | ×0.92 | startup crash on Intel UHD graphics (#33, fixed in 0.4.0), lines not visible (#44, confirmed already fixed 2026-11-23), Linux mouse delay (#25), web open/save fixed (#55, #133, confirmed already fixed); CI now gates every PR with `cargo xtask ci` |
| Discoverability and UI clarity | ×0.93 | no right-click menus still (dynamic input got real pointer boxes in #60); a standalone Match Properties Settings dialog and a Geometric Tolerance dialog landed since 2026-10-24, but Print still has no plot dialog (#160) |
| Opening files people send them | ×0.85 | DWGs from others untested on real files; a 10 MB DWG failed (#57); `.dxf` from Finder fails (#158); pre-2007 CJK/Cyrillic DXF garbled (no code pages); no binary-DWG-fidelity work landed since 2026-10-24 |

**Essentials user ≈ 65.7% × 0.92 × 0.93 × 0.85 ≈ 48%** (re-audited 2026-12-12: average depth rose 65.5%→65.7% from the OFFSET/TRIM/EXTEND/FILLET move above; rounds the same after discounts — discounts themselves unchanged, no commits touch their evidence this window).

## By feature area (the features dimension)

Weights are the share of a typical AutoCAD user's working time (2D drafters and detailers are
the large majority; 3D modelling and cloud features are a minority). Percentages are depth, not
presence: an option that prints "not available yet" doesn't count.

| Area | Weight | Parity | Remaining (Opus 5.5 h) | Evidence and main gaps | Doc |
|---|---:|---:|---|---|---|
| Draw (2D) | 13% | 60% | 15–25 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits touching `draw.rs`/`draw2/*`. `draw.rs:1323` still returns "CV: not available yet" for control-vertex editing. ARC 11/11, CIRCLE 6/6, RECTANG all options, REVCLOUD, WIPEOUT, XLINE, PLINE/SPLINE options done; MLINE, REGION and HELIX are objects; isometric drafting done | [gaps](gaps.md#features) |
| Modify | 15% | 53% → **55%** | 33–53 → **30–48** | Up (re-audited, 1 commit touches this row): ARRAYRECT/ARRAYPOLAR grip editing landed — "Select grip to edit array" (`cmd/array.rs`, 174 new lines) now actually drags/regenerates an array in place instead of the stub `cmd/array.rs:574,948,677,1057` all previously returning "...not available yet". This closes a gap this file's own prior evidence column cited by exact file:line | [gaps](gaps.md#features) |
| Geometry precision | 10% | 41% → **45%** | 65–105 → **55–90** | Up (re-audited): real new exact math, not tessellated — `crates/geom/src/intersect.rs::line_ellipse` (affine-map derivation, 3 new tests) and `Ellipse::closest` (Newton's method) are wired into OSNAP INT/APP/NEA and XLINE/RAY (`crates/engine/src/snap.rs:347`) and TRIM/EXTEND (`cmd/modify.rs`), closing the prior row's cited ellipse gap. Spline intersection, offset and closest-point remain tessellated/untouched | [geometry-parity](geometry-parity.md) |
| Layers and properties | 7% | 72% | 8–13 | **Confirmed unchanged since 2026-11-23** (re-audited): the only touching commit (`d0ceb716`, F19) wires the already-existing MATCHPROP Settings dialog (landed 2026-11-21, already counted) to the running command's own "Settings" keyword — a UX-routing convenience, not new dialog depth. Linetype count (19 of ~45) and transparency/Quick Properties unchanged | [gaps](gaps.md#features) |
| Dimensions | 9% | 47% → **52%** | 22–32 → **18–27** | Up (re-audited): a real Dimension Style Manager dialog landed (`ui-egui/src/managers.rs::dimstyle`, ~214 lines: style list, Set Current/New, ~45 of DimStyle's ~65 fields), routed through the already-complete `run_dimstyle`/`apply_fields` — closes the prior audit's cited gap verbatim. Still no pickers for 11 colour/block-name/linetype/lineweight fields, no 7-tab AutoCAD layout | [gaps](gaps.md#features) |
| Text and MTEXT | 6% | 35% | 30–45 | **Confirmed unchanged since 2026-11-23** (re-audited): zero commits touch any text/mtext files in the window. No FIELD command exists anywhere in `crates/engine/src/cmd/*.rs`; editor still a dialog not in-place; no SHX | [gaps](gaps.md#features) |
| Leaders, tables, fields | 4% | 27% → **29%** | 23–33 → **21–31** | Up slightly (re-audited): MLEADERSTYLE's already-engine-modeled block-content fields (`annotative`/`block`/`blockScale`/`blockCenter`) are now exposed in `managers.rs::mleader_style`, which previously showed only 5 of 11 fields — the engine (`cmd/props.rs::run_mleaderstyle`) was already complete, only the dialog lagged. `blockAttribs` key/value UI and FIELD remain absent | [gaps](gaps.md#features) |

| Hatch and gradients | 5% | 39% → **41%** | 12–20 → **11–18** | Up slightly (re-audited, 1 commit touches this row): HATCHEDIT now recreates a hatch's boundary loops as real `REGION` objects (`crates/engine/src/cmd/hatch/edit.rs`, 29 changed lines + new tests in `hatch_options.rs`) instead of a narrower prior edit path — a genuine capability upgrade to an existing command, not a new one. Pattern count (23/~85), MPOLYGON creation/edit and MPOLYGON round-trip identity remain unchanged | [gaps](gaps.md#features) |
| Blocks, attributes, xrefs, groups | 9% | 50% → **61%** | 35–58 → **25–42** | Up substantially (re-audited, 38 commits since the 2026-12-07 baseline touch this row, 10 of them squarely): every remaining dynamic-block parameter/action type now has some authoring support. **Polar** gained a full Move-action authoring slice plus an interactive two-point canvas-placement factory (mirroring XY's own prior slice); a **PolarStretch** action reader/apply arm landed (base-point rotate+stretch, disclosed best-effort since no real AutoCAD-authored sample was available to verify its exact group-code layout against); **Alignment** authoring landed (no paired action, matching real AutoCAD's own shape); **Array** (`BLOCKARRAYACTION`) landed pairing with an XY parameter — disclosed simplification: a 1D rectangular repeat only, not a real 2D grid, capped at 1000 copies against hostile input; **BasePoint** authoring landed (no paired action, group codes verified against ACadSharp's MIT-licensed reader); **Lookup** parameter/action landed (`author_lookup`), closing the gap a 2026-11-27c attempt hit and reverted — not by removing the `BlockEdit` single-pending-parameter-slot limitation, but by carrying the input Linear parameter's own definition inside the paired `BACTIONTOOL` call, disclosed as single-Linear-input/single-output-column scope only. Separately, **xref editing in place** landed: REFEDIT no longer refuses an xref outright — it reads the xref's own source DXF/DWG file, presents it as the normal working set, and REFCLOSE Save writes the edit back into *that source file on disk* (atomic, reverses the import rename, refuses rather than writing a dangling reference), proved by a dedicated byte-for-byte-unchanged Discard test; scope is direct-reference-only, nesting *into* an xref still stops. And the first real slice of a **draggable Block Editor canvas UI** landed — a saved Linear/Rotation/Point/Flip parameter shows a real grip directly on the BEDIT canvas, dragging it edits the saved parameter through the existing engine command, proved by a real multi-frame `egui_kittest` press/move/release drag; scope is narrow — only a parameter already saved and reopened gets a grip, authoring a brand-new parameter and editing/dragging an action remain JSON-only, and Visibility/Lookup/Xy/Polar/Alignment/BasePoint have no grip yet. Still open: base-point modes/moving-pivot connection edits, Array's own full 2D grid, multiple parameters/actions per block, the rest of the draggable authoring UI, independent AutoCAD compatibility (especially XY/Array/Lookup) | [gaps](gaps.md#features) |
| Layouts, viewports, plotting | 9% | 44% → **48%** | 22–34 → **18–28** | Up (re-audited, 2 commits touch this row): a real **PUBLISH dialog** landed (`ui-egui/src/managers.rs`, 252 new lines), wiring a sheet checklist to the actual engine publish command — closing the prior audit's own "Still open: PUBLISH" note verbatim. The Plot dialog's Scale row also gained AutoCAD's own preset-ratio dropdown (1:100 .. 100:1, 1:1 in the middle; Page Setup Manager shares it for free). Still open: polygonal/object/clipped-viewport authoring, and everything else in the row unchanged | [gaps](gaps.md#features) |
| Inquiry and utilities | 4% | 32% | 28–42 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits under `crates/engine/src/cmd/inquiry`; the COMPARE/BOQ polish cited in the prior audit was from the *previous* window (2026-10-24→2026-11-23), not this one — no new movement to report | [gaps](gaps.md#features) |
| Parametric constraints | 2% | 50% | 20–30 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits touching `crates/constraints`; still all 12 geometric and dimensional constraints, own LM solver, DOF report, CONSTRAINTINFER | [geometry-parity](geometry-parity.md#constraint-solver--50) |
| 3D modelling, visualisation, rendering | 5% | 2% | 300–450 | **Confirmed unchanged since 2026-11-23** (re-audited): direct search still finds no `*3d*` files anywhere under `crates/`, no UCS/3dorbit/extrude/solid-modelling commands, and no commits in the window touch anything 3D-shaped — still the largest single remaining gap | [gaps](gaps.md#features) |
| Collaboration and cloud (Sheet Set Manager, Share, Traces, Markup Import, Activity Insights, DWG Compare) | 2% | 15% | 35–62 | **Confirmed unchanged since 2026-11-23** (re-audited): `git log --since=2026-11-23` has zero commits under `cmd/file/compare`; the COMPARE/COMPAREEXPORT completeness noted previously was from the *prior* window — no new movement, and `sheetset`/`SheetSet` still has zero references anywhere in `crates/` | [gaps](gaps.md#features) |
| **Features dimension** | 100% | **≈ 48%** | 595–940 | | |

## By dimension (ready for real work)

| Dimension | Weight | Parity | Remaining (h) | Kind | Doc |
|---|---:|---:|---|---|---|
| Features (table above) | 35% | 46% → **48%** | 625–990 → **595–940** | re-audited | this file |
| UI/UX fidelity (point entry, snaps, tracking, dynamic input, grips, selection, command line, chrome) | 15% | 51% → **53%** | 75–130 → **70–120** | Up (re-audited): the first real draggable Block Editor authoring graphics landed — a saved Linear/Rotation/Point/Flip parameter shows a grip directly on the BEDIT canvas, drag-to-edit, proved with a real multi-frame press/move/release gesture — previously every authoring/edit path was JSON-command or prompt-only. Shift also now genuinely swaps TRIM/EXTEND and applies a sharp FILLET/CHAMFER corner, both previously advertised in prompt text with no behaviour behind them | [ui-parity](ui-parity.md) |
| File formats (DWG/DXF fidelity first) | 20% | 34% → **35%** | 150–250 → **145–245** | Up slightly, 1 commit touches this row: DWG native-content capture past `MAX_NATIVE` now reports how many preservable unknown records were left out, instead of silently dropping the count (same disclosure mechanism as the existing DGN-line-style/skipped-record notes) — a transparency fix, not new preserved capability; the 200k-record cap itself is unchanged. Two 2026-11-30 corrections stand: entity xdata/xdict/reactors/colour-book colours DO round-trip losslessly through DWG (`crates/io/tests/it/roundtrip_audit.rs::dwg_keeps_extension_dictionaries_xrecords_and_entity_xdata`). Whole custom-class entities/objects genuinely do NOT survive DWG (acadrust gap, `dwg_does_not_yet_keep_custom_class_entities`); binary R12 DXF and R12 DWG remain explicitly rejected | [file-format-parity](file-format-parity.md) |
| Stability and correctness | 10% | 42% → **43%** | 25–40 | Slight up: `.github/workflows/` itself is unchanged this window (the PR-gating change predates 2026-11-23); the `GripShape` regression above is itself evidence the existing gate chain (`cargo check`/`cargo xtask wasm`) catches real cross-crate breaks, and a self-corrected false "DWG data loss" finding (Top-10 #1) is a good-practice example. `crates/engine/src/guard.rs` untouched — no new `catch_unwind` coverage | [gaps](gaps.md#stability) |
| Performance | 5% | 60% | 20–40 | **Confirmed unchanged since 2026-11-23**: no commits touch perf/bench paths | [hardware-parity](hardware-parity.md#performance-on-hardware-internal-numbers-only) |
| Ecosystem and automation (AutoLISP/Visual LISP, .NET/ObjectARX, CUI, APPLOAD, Express Tools, App Store) | 5% | 22% | 100–170 | **Confirmed unchanged since 2026-11-23**: zero commits touch any LISP/CUI/APPLOAD/Express-Tools path | [gaps](gaps.md#ecosystem-and-automation) |
| Hardware | 3% | 45% → **48%** | 15–25 → **12–20** | Up (reclassified from Platforms): `2311fffb` (`apps/cadcraft/src/graphics.rs`) makes `graphics::configure` detect a DX12 software ("WARP") adapter on older iGPUs (e.g. Intel HD 4600) and fall back to GL — a hardware-compatibility fix for a specific real-world GPU class | [hardware-parity](hardware-parity.md) |
| Platforms | 3% | 80% | 10–20 | **Confirmed unchanged since 2026-11-23** (the DX12/WARP fix above is Hardware, not an OS-target change; the web Ribbon-default parity tweak is cosmetic) | [gaps](gaps.md#platforms) |
| Localization | 3% | 5% | 60–100 | **Confirmed unchanged since 2026-11-23**: `crates/ui-egui/src/i18n/mod.rs` untouched | [localization-parity](localization-parity.md) |
| AI features (Autodesk Assistant, Smart Blocks, Markup Assist) | 1% | 20% | 40–80 | **Confirmed unchanged since 2026-11-23**: no in-app-AI commits | [gaps](gaps.md#ai-features) |
| **Ready for real work** | 100% | **≈ 44%** (weighted 44.3%) | **≈ 1,100–1,800** | | |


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
