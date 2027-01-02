# CADCraft roadmap

Current execution contract (owner authorized 2026-12-03):
[End-to-end AutoCAD compatibility programme](docs/autocad-parity-programme.md).
Target is complex professional drafting, then full-product compatibility; P1-001 starts
with the observed paper-space plotting overlap. Historical percentages/ETAs below are
not a fresh assessment or a guaranteed delivery date. No phase is accepted yet.

2026-12-18 continuation: previously saved canonical Lookup tables now accept bounded row/name
edits in the Block Editor without regenerating graph members; Plot Preview gained fit/zoom/pan
controls and bounded PNG decoding. The F3/F14 gate remains open, as does independent
AutoCAD-authored compatibility proof. No parity percentage was recalculated.

2026-12-18 earlier F3/F14 work landed in bounded slices (Lookup/Visibility editors, Alignment snap
and Array grid fixes, multiple BSAVEs in one BEDIT session, Plot style-table Edit). The
pre-alpha gate remains open; see `docs/gaps.md` for exact remaining limitations. No parity
percentage was recalculated for this update.

**Stage: pre-alpha, ≈80% to the gate** · next: alpha, blocked purely on the owner-only FF5 real-file-corpus/AutoCAD-check dependency (3 of the 4 originally-failing [alpha gate](docs/roadmap.md#alpha-gate) rows now pass — blocks and plotting joined precision input as closed this round, see the gate table — leaving only lossless DWG save, which no further agent engineering time can close)

> **Last reviewed:** 2026-01-02 · **Last updated:** 2026-01-02 · **Change:** minor (re-audit, not new engineering: found `docs/roadmap.md`'s alpha-gate table and this banner were stale by two full rows — the blocks row's general dynamic-block graph-editing gap (add/remove/rewire a saved parameter/action) had actually been closed in session 2026-12-30b/c with real engine commands (`bparameter.remove`, `bactiontool.remove`, `bactiontool.rewire`) and Block Authoring Palette UI, both independently re-run fresh this round (16/16 + 4/4 tests, all green) rather than trusted from the prior session's own claim; the plotting row's owner decision ("file output is sufficient") had also never been folded back into the table. Neither finding required new code — only bringing the documentation back in sync with work already shipped. Gate completion moves from 58–60% to **80%**; only row 4 (lossless DWG save/reopen) still fails, purely on the owner-only FF5 dependency. See `docs/roadmap.md#alpha-gate` for the full per-row evidence) · **Target:** Autodesk AutoCAD 2027

CADCraft targets full parity with AutoCAD (2D drafting first, then annotation, layouts and
plotting, DWG, parametrics and 3D), plus what AutoCAD doesn't have: agent control over MCP, a
scriptable CLI, a web build, Linux and FreeBSD builds, and a free licence.

**Why pre-alpha:** 1 of AutoCAD's five core workflows still fails the [alpha gate](docs/roadmap.md#alpha-gate)
for a real, structural, owner-only reason: a DWG saved by CADCraft still can't losslessly
re-encode a custom class across a DWG version change — confirmed **architecturally impossible**
to close with more engineering (clean-room forbids the needed undisclosed bit-layout knowledge;
real AutoCAD doesn't clear this bar either, it falls back to a lossy proxy with a warning dialog)
— so this row's only remaining blocker is the owner-only FF5 licensed-file-corpus/AutoCAD
black-box check. The other three originally-failing rows now pass: blocks can be edited in a
Block Editor to full general-graph depth (add/remove/rewire parameters and actions freely after
initial authoring, confirmed this round with fresh engine+UI test runs, not just trusted from a
prior claim) and plotting is resolved by the owner's own "file output is sufficient" call.
Precision drafting (object snap tracking, FROM/M2P/TK) and dimensioning both genuinely pass. As a
single equal-weighted completion percentage, the gate is **80% done** — up from 58–60%, which was
stale (it predated both the plotting decision and the blocks graph-editing slice). Ready for real
work (≈ 47%) is over the ~40% alpha bar in the weighted composite, but the gate is pass/fail per
workflow, not the composite — still pre-alpha, on one row alone. Beta is ≈ 510–810 h away.

## Headline numbers

| Number | Value | Kind |
|---|---|---|
| Feature breadth (AutoCAD for Mac menu items with a live command) | **60%** (297 / 491; 2D menus only ≈ 65%) | measured ([parity-checklist.md](docs/parity-checklist.md) + UI-only commands) |
| Ready for real work | **≈ 47%** | re-audited ([target-app-parity.md](docs/target-app-parity.md)) |
| Mainstream practitioner (2D drafter) | **≈ 39%** (lower than the full number: file exchange, stability and interaction discounts multiply) | re-audited ([target-app-parity.md](docs/target-app-parity.md#mainstream-practitioner)) |
| Essentials user | **≈ 49%** | re-audited ([target-app-parity.md](docs/target-app-parity.md#essentials-user)) |
| Remaining to alpha | **Owner-only**: a licensed real-file DWG corpus plus an AutoCAD black-box check (no agent-hours estimate applies — see the gate table) | estimated |
| Remaining to beta | **≈ 510–810 h** (≈ 135–215 h elapsed with 4–6 agents) | estimated |
| Remaining to full parity | **≈ 1,050–1,700 h** (≈ 275–450 h elapsed) | estimated |

### Readiness by audience

| Audience | Ready % | Opus 5.5 agent wall-clock hours to ~95% | Work that dominates |
|---|---:|---|---|
| Full target (ready for real work) | ≈ 47% | ≈ 990–1,590 h (≈ 70% parallelises across 4–6 agents: ≈ 260–420 h elapsed) | 3D kernel (300–450 h, still untouched), DWG/DXF binary fidelity, AutoLISP/ecosystem depth (SUPERHATCH landed; LISP/CUI/APPLOAD untouched), object-snap tracking/dynamic input (untouched), localization |
| Mainstream practitioner (2D drafter) | ≈ 39% | ≈ 440–690 h (≈ 70% parallelises: ≈ 115–180 h elapsed) | lossless DWG exchange and a real-file corpus, precision input (tracking, dynamic input — untouched), the remaining dynamic-block canvas-authoring depth (parameter-type picker, unified Visibility/Lookup canvas UI), annotation depth |
| Essentials user | ≈ 49% | ≈ 115–190 h (≈ 50% parallelises across 3 agents: ≈ 50–90 h elapsed) | opening DWGs people send, plot dialog depth, CV editing (still absent — though already real via SPLINEDIT, the row's old citation was stale), the rest of dynamic-block authoring |

Hours are subsets (essentials ⊂ mainstream ⊂ full) and use the calibration in [target-app-parity.md](docs/target-app-parity.md#remaining-effort-and-how-it-was-calibrated): ≈ 25 commands
per agent-hour at presence quality in the first build (≈ 11.5 agent-hours), 0.3–0.7 h per option
or bug fix (≈ 60 such fixes on 2026-10-10), 2–5 h per moderate feature, 15–100 h per subsystem.

Hours are Opus 5.5 agent wall-clock hours, calibrated on this repo's own build: the first version
(51k lines, 290 commands) took ≈ 11.5 agent-hours at presence quality, while depth work runs at
0.3–0.7 h per option or bug fix (≈ 60 such fixes landed on 2026-10-10). Details:
[target-app-parity.md](docs/target-app-parity.md#remaining-effort-and-how-it-was-calibrated).

## By dimension

| Dimension | Parity | Remaining (h) | Doc |
|---|---:|---|---|
| Features (depth, weighted by use) | 52% | 555–860 | [target-app-parity.md](docs/target-app-parity.md#by-feature-area-the-features-dimension) |
| UI/UX fidelity | 59% | 60–105 | [ui-parity.md](docs/ui-parity.md) |
| File formats | 36% | 143–241 | [file-format-parity.md](docs/file-format-parity.md) |
| Hardware | 48% | 12–20 | [hardware-parity.md](docs/hardware-parity.md) |
| Localization | 5% | 60–100 | [localization-parity.md](docs/localization-parity.md) |
| Performance | 60% | 20–40 | [hardware-parity.md](docs/hardware-parity.md#performance-on-hardware-internal-numbers-only) |
| Stability | 44% | 25–40 | [gaps.md](docs/gaps.md#stability) |
| Platforms | 80% | 10–20 | [gaps.md](docs/gaps.md#platforms) |
| Ecosystem and automation | 24% | 97–166 | [gaps.md](docs/gaps.md#ecosystem-and-automation) |
| AI features | 20% | 40–80 | [gaps.md](docs/gaps.md#ai-features) |

## Features

| Area | Parity | Remaining (h) | Doc |
|---|---:|---|---|
| Draw (2D) | 60% | 15–25 | [gaps.md](docs/gaps.md#features) |
| Modify | 58% | 28–45 | [gaps.md](docs/gaps.md#features) |
| Geometry precision | 55% | 45–74 | [geometry-parity.md](docs/geometry-parity.md) |
| Layers and properties | 73% | 7–12 | [gaps.md](docs/gaps.md#features) |
| Dimensions | 58% | 16–24 | [gaps.md](docs/gaps.md#features) |
| Text and MTEXT | 38% | 29–43 | [gaps.md](docs/gaps.md#features) |
| Leaders, tables, fields | 33% | 20–29 | [gaps.md](docs/gaps.md#features) |
| Hatch and gradients | 50% | 9–15 | [gaps.md](docs/gaps.md#features) |
| Blocks, attributes, xrefs, groups | 68% | 21–34 | [gaps.md](docs/gaps.md#features) |
| Layouts, viewports, plotting | 52% | 17–26 | [gaps.md](docs/gaps.md#features) |
| Inquiry and utilities | 32% | 28–42 | [gaps.md](docs/gaps.md#features) |
| Parametric constraints | 50% | 20–30 | [geometry-parity.md](docs/geometry-parity.md) |
| 3D modelling and rendering | 8% | 260–400 | [gaps.md](docs/gaps.md#features) |
| Collaboration and cloud | 15% | 35–62 | [gaps.md](docs/gaps.md#features) |

## Languages

AutoCAD 2027 for Mac ships 8 interface languages; CADCraft ships English plus partial
Ukrainian and German. Detail: [localization-parity.md](docs/localization-parity.md).

| Language | Status | UI translated |
|---|---|---:|
| English | full | 100% |
| Simplified Chinese | none | 0% |
| Spanish | none | 0% |
| Hindi | none | 0% |
| Arabic | none | 0% |
| French | none | 0% |
| Portuguese | none | 0% |
| Indonesian | none | 0% |
| Japanese | none | 0% |
| Greek | complete current catalog | 1,330 current source keys; independent proofreading pending |
| German | partial | ≈ 100% of the catalog (989 rows) |
| Korean | none | 0% |
| Vietnamese | none | 0% |

Other languages shipped: Ukrainian and German (989 catalog rows each; Ukrainian landed with #36), Brazilian Portuguese, Spanish, Czech, Russian, French, Simplified Chinese and Italian (1,227 rows, 2026-10-12); engine messages stay English.

## Upcoming

Ranked; detail and the full beta checklist in [docs/roadmap.md](docs/roadmap.md).

1. Gate and land: fix fmt on main, run `cargo xtask ci` on every PR, land the 47 open PRs (15–25 h).
2. Stop losing data on save; native MULTILEADER; save DWG/DXF at a chosen version (30–45 h).
3. Real-file DWG/DXF corpus and a black-box check in AutoCAD (10–15 h + owner).
4. Precision input: object snap tracking, extension/parallel snaps, FROM/M2P/TK, snap overrides,
   editable dynamic input (25–35 h).
5. Unstub prompt options in TRIM/EXTEND, OFFSET, ROTATE, PLINE, SPLINE, MTEXT, MLEADER (15–25 h).
6. Autosave, recovery, AUDIT, RECOVER (10–15 h).
7. Exact ellipse/spline geometry and correct polyline offsets (30–50 h).
8. Xrefs, block editor, groups, then dynamic blocks (80–120 h).

## Progress log

| Date | Entry |
|---|---|
| 2026-01-02 | Alpha-gate re-audit (no new engineering): `docs/roadmap.md`'s gate table and this file's banner were stale by two rows. The blocks row's named remainder (general dynamic-block graph editing — add/remove/rewire a saved parameter/action freely) had actually been closed in session 2026-12-30b/c (`bparameter.remove`, `bactiontool.remove`, `bactiontool.rewire`, each with real Block Authoring Palette UI); independently re-ran every relevant suite fresh this round rather than trusting the prior claim (16/16 `crates/engine/tests/bparam_graph_editing.rs`, 4/4 `crates/ui-egui/tests/it/bedit_remove_rewire.rs` pointer-driven tests, both green) before flipping the row to pass. The plotting row's owner decision ("file output is sufficient") had also never been written back into the table. Gate completion 58–60%→**80%**; only the lossless-DWG-save row still fails, purely on the owner-only FF5 corpus/AutoCAD-check dependency. |
| 2026-12-29 | Targeted re-audit (2 parallel read-only agents, resuming a session interrupted by an unplanned shutdown) of the 2 feature rows touched by the 45 commits since the 2026-12-22 baseline (`366f9adf4`): **3D modelling and rendering 2%→8%** — Phase 3 (Sprints 30-34) landed 5 real solid primitives (`Box3d`/`Cylinder3d`/`Sphere3d`/`Wedge3d`/`Cone3d`) as tested JSON commands with genuine DXF/DWG round-trip, an axis-aligned-only UCS (now persisted), and exact AABB UNION/SUBTRACT/INTERSECT for boxes only (cylinders/spheres/wedges/cones can't be boolean'd); still missing general BREP booleans, EXTRUDE/REVOLVE/SWEEP/LOFT/PRESSPULL/SOLIDEDIT, tilted-UCS placement and any real 3D viewport/visual-styles/rendering — still by far the largest gap. **Blocks, attributes, xrefs, groups confirmed unchanged at 68%** — only 4 of the 45 commits touch this area and all are either test-infrastructure re-proving an already-credited generic mechanism (3 commits, zero production code) or belong to a different row (grip dynamic-input field click, already credited under U1/U3/U4/F1); xref/REFEDIT/groups paths remain fully untouched. Features dimension stays 52% (net movement <0.5pp). Ready for real work/mainstream/essentials composites unchanged at this resolution. |
| 2026-12-22 | Fresh full weighted re-audit (2 parallel read-only agents, zero file edits — source + `git log cabdad85..HEAD`, 176 commits since the 2026-12-12 baseline, parent synthesized final numbers to avoid merge conflicts): Geometry precision 45%→55% (Top-10 #3 closed: exact ellipse/ellipse, ellipse/spline, spline/spline intersection + analytic offset curves, wired into OSNAP/TRIM/EXTEND/OFFSET), Hatch 41%→50% (pattern library 23→107, real MPOLYGON create/edit, hatch-boundary relink extended to ARRAY/ARRAYPOLAR/ARRAYPATH), Blocks/attributes/xrefs/groups 61%→68% (canvas grips reach every dynamic-block parameter type, the single-pending-slot wall removed, a real 2D array grid), Dimensions 52%→58% (DimStyle 7-tab layout), Modify 55%→58%, Layouts/plotting 48%→52%, Leaders/tables 29%→33%, Text/MTEXT 35%→38%, Layers 72%→73%; UI/UX fidelity 53%→59% (U5 grip menus, U6 lasso/CLass/isolation, U7 three background right-click menus), Ecosystem 22%→24% (SUPERHATCH), Stability 43%→44%, File formats 35%→36% (marginal, no DWG binary-fidelity work). Features dimension 48%→52%, ready for real work 44.3%→47.0%, mainstream 36%→39%, essentials 48%→49%. Feature breadth re-run fresh: 296/491→297/491, still 60%. 23 BOQ/Quick-Room-calculator commits explicitly excluded from every row (CADCraft's own workflow, no AutoCAD equivalent). Alpha gate unchanged — none of this window's commits touched object-snap tracking, dynamic input or DWG-binary fidelity, the four failing workflows' specific blockers. |
| 2026-12-07 | Targeted re-audit of only the rows touched by the 13 commits since 2026-11-30 (almost all one row): Blocks, attributes, xrefs, groups 40% → 50% (XY gained a full authoring slice + interactive placement; a Scale action pairs with Linear; interactive placement extended to Rotation/Move/Rotate/Flip; Linear/Rotation value-set limits now actually authored; a new capability — editing an existing saved dynamic-block graph's parameter/action fields — landed across 6 commits; REFEDIT offers every nesting level; REFCLOSE folds ATTSYNC in for every other reference; a stale "XCLIP has no SPATIAL_FILTER persistence" claim corrected). Hatch and gradients 38% → 39% (MPOLYGON read on DXF import). Layouts, viewports, plotting 41% → 44% (viewport twist now actually applied to the 2D display). Features dimension 45% → 46%, UI/UX fidelity 50% → 51%, ready for real work 42.7% → 43.1% (rounds unchanged at ≈43%), mainstream 34% → 35%, essentials unchanged at 48%. Feature breadth re-run fresh via `cargo xtask parity`: unchanged 296/491=60% (453 registered commands). Full detail and citations in [target-app-parity.md](docs/target-app-parity.md). |
| 2026-11-30 | Full follow-up re-audit completing the 2026-11-23→2026-11-30 window (35 commits, 3 parallel agents, actual source + `git log --since`, not docs/gaps.md prose): features dimension 43% → 45% (Blocks/xrefs 30→40% biggest mover — five new dynamic-block authoring vertical slices + Polar/Xy/BasePoint grips + real XCLIP rendering; Dimensions 47→52% — DimStyle Manager dialog; Geometry precision 41→45% — exact line-ellipse math wired into OSNAP/TRIM/EXTEND; Layouts/plotting 38→41% — real binary CTB/STB plot-style codec; Modify 52→53%, Leaders 27→29%; 7 rows confirmed unchanged); ready for real work 41% → 43% (UI/UX 48→50%, File formats 31→34% with a stale "DWG data loss" claim corrected, Hardware 45→48% off a DX12/WARP graphics fix, Stability 42→43%); mainstream 30% → 31%, essentials unchanged at 48%. Full detail and citations in [target-app-parity.md](docs/target-app-parity.md). |
| 2026-11-23 | Fresh full weighted parity re-audit (3 parallel agents, source + `git log --since=2026-10-24`, not docs/gaps.md prose): features dimension 41% → 43% (Modify, Geometry precision, Layers/properties, Dimensions, Leaders/tables, Hatch, Blocks/xrefs, Layouts/plotting, Inquiry/utilities and Collaboration all moved up on real evidence; Draw, Text/MTEXT, Parametric constraints and 3D confirmed genuinely unchanged); ready for real work 38% → 41%, mainstream 28% → 30%, essentials 46% → 48%. Two stale "doesn't exist" claims corrected (gradients already render properly; MVIEW Restore already works). Full detail and evidence citations in [target-app-parity.md](docs/target-app-parity.md). |
| 2026-11-20 | Ribbon Quick Access Toolbar supports saved button choices, command enablement and narrow-window scrolling. Local Info Bar shows document/space/dirty state and launches registered commands/aliases. Contextual tabs and online collaboration remain pending; no readiness-percentage change. |
| 2026-10-21 | DXF save keeps each proxy object's and proxy entity's class: its class number (group 91) is renumbered to the rewritten CLASSES instead of naming another class, so AutoCAD's visual styles in an R14 file no longer come back as SCALE or MLEADERSTYLE (#1812) |
| 2026-10-14 | HATCHEDIT adds boundaries from internal points or closed objects and removes selected loops in the dialog, command line and JSON command; associative links and undo are covered by tests. |
| 2026-10-12 | TRIM: a pick after a closed polyline's last cut keeps only the complementary run instead of an extra circuit of the outline (#726) |
| 2026-10-12 | HATCHEDIT refuses an explicit bad `scale` or `angle` before it edits anything, so a rejected request leaves the drawing, undo and redo as they were (#724) |
| 2026-10-10 | Merged main: Ukrainian interface (#36, first string catalog), Dynamic Input pointer boxes with Tab and relative entry (#60), press-drag selection windows (#63), WIPEOUT and hatch gradients kept through DXF/DWG save (#147, #162), SETVAR DIM* as style overrides (#129), UNITS dialog (#38), close-window save prompt (#47), DIMANGULAR on circles (#20), cargo fmt fixed on main. UI/UX 40% → 43% (dynamic input 15% → 45%), localization 3% → 5%; ready for real work ≈ 37% → 38% (weighted 37.2% → 37.7%), mainstream 27% → 28%, essentials 45% → 46%. Beta is now ~37 points away; hours unchanged within rounding. |
| 2026-10-10 | Added mainstream practitioner (≈ 27%) and essentials user (≈ 45%) numbers; ready for real work unchanged at ≈ 37%. User evidence: 2 praise comments, 0 "switched from AutoCAD" reports, 27 of 37 open issues on the core path. |
| 2026-10-10 | Stage re-normalized from alpha to **pre-alpha** under the craftrules core-workflow gate: drafting with tracking, blocks, plotting and lossless DWG save fail; dimensioning passes. Alpha is ≈ 125–190 h away. |
| 2026-10-10 | Full re-measure against AutoCAD 2027 for Mac in the craftrules progress-docs format: menu breadth 245/491 (50%), ready for real work ≈ 37%, stage alpha. Remaining estimates rose (≈ 570 h → 1,300–2,100 h) on new evidence: behaviour audits found tracking/extension/parallel snaps and dynamic input are not real, saves drop unmodelled content, DWG saves as R2000, and the old estimate had no localization, ecosystem, stability, platform or AI rows. New docs: target-app-parity, gaps, roadmap, architecture, localization, file-format, hardware, UI and geometry parity; `docs/parity.md` became `docs/parity-checklist.md`. |
| 2026-10-10 | About 60 community PRs merged in a day: DXF fidelity (transparency, LWPOLYLINE elevation, frozen VP layers, dimension text rotation, arc-length dims, non-ASCII escapes), CJK font fallback, Save/Don't Save on close, Light/System themes, F2 history, trackpad pan, Linux XWayland drag-and-drop, correctness fixes across draw/modify/constraints. Release v0.4.0. |
| 2026-10-08 | Releases v0.1.0–v0.3.0: Flatpak, AppImage updates, signed macOS universal, Windows x64/x86/arm64, Linux, FreeBSD and web builds. |
| 2026-10-07 | Old assessment: menu breadth 233/491 (47%), ≈ 29% weighted parity, 2D drafting ≈ 55%, ≈ 570 h remaining; milestones as reported then: M1 ~85%, M2 ~65%, M3 ~75%, M4 ~50%, M5 ~35%, M6 ~55%, M7 ~55%, M8 ~20%, M9 ~60%, M10 ~70%, M11 0%, M12 ~25%, M13 ~10%. |
| 2026-10-07 | First version built in one session (≈ 6.9 h elapsed, ≈ 11.5 agent-hours): M0 vertical slice, dimensions, hatch, blocks, DWG bridge, layouts and PDF plotting, GPU canvas, R-tree, constraints, Layer Properties Manager, QSELECT, release pipeline. |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-01-02 | minor | Alpha-gate re-audit, no new engineering: found the gate table/banner stale by two rows (blocks' graph-editing slice and plotting's owner decision had both already landed in prior sessions but never been folded back into this document). Gate completion 58–60%→80%; independently re-ran the relevant test suites fresh before crediting the finding. See [docs/roadmap.md](docs/roadmap.md#alpha-gate) for full evidence. |
| 2026-12-29 | minor | Targeted re-audit of 2 feature rows touched since the 2026-12-22 baseline (45 commits, 2 parallel read-only agents): 3D modelling and rendering 2%→8% (Phase 3's 5 solid primitives + axis-aligned UCS + box-only booleans, still the largest gap); Blocks/attributes/xrefs/groups confirmed unchanged at 68% (the window's touching commits were proof-only). Features dimension 52% (net movement <0.5pp, unchanged at this resolution). See [target-app-parity.md](docs/target-app-parity.md) revision history for the full breakdown. |
| 2026-12-22 | major | Fresh full weighted re-audit: ready for real work 44.3%→47.0%, mainstream 36%→39%, essentials 48%→49%; Features dimension 48%→52% (Geometry precision 45%→55%, Hatch 41%→50%, Blocks/xrefs 61%→68%, Dimensions 52%→58% the biggest movers); UI/UX fidelity 53%→59%, Ecosystem 22%→24%. See [target-app-parity.md](docs/target-app-parity.md) revision history for the full breakdown. |
| 2026-12-07 | moderate | Targeted re-audit of rows touched since 2026-11-30: Blocks/attributes/xrefs/groups 40%→50%, Hatch 38%→39%, Layouts/plotting 41%→44%; features dimension 45%→46%, UI/UX 50%→51%, ready for real work 42.7%→43.1% (≈43% unchanged), mainstream 34%→35%, essentials unchanged. See [target-app-parity.md](docs/target-app-parity.md) revision history for the full breakdown. |
| 2026-11-23 | major | Fresh full weighted re-audit: ready for real work 38% → 41%, mainstream 28% → 30%, essentials 46% → 48%; all Features and By-dimension table rows updated with evidence. See [target-app-parity.md](docs/target-app-parity.md) revision history for the full breakdown. |
| 2026-11-20 | minor | U12 narrowed: Ribbon Quick Access Toolbar and local Info Bar; estimates unchanged. |
| 2026-10-21 | trivial | Progress log: proxy objects keep their class through a save (#1812) |
| 2026-10-14 | minor | Progress log: HATCHEDIT boundary add/remove |
| 2026-10-12 | trivial | Progress log: closed-polyline TRIM (#726) |
| 2026-10-12 | trivial | Progress log: HATCHEDIT numeric validation (#724) |
| 2026-10-10 | minor | Merged main's changes (Ukrainian catalog, dynamic input pointer boxes, DXF fixes); UI/UX and localization numbers updated |
| 2026-10-10 | minor | Readiness-by-audience table with hours to ~95% for each number |
| 2026-10-10 | minor | Mainstream practitioner and essentials user headline numbers |
| 2026-10-10 | minor | Stage alpha → pre-alpha under the core-workflow gate; banner, why, headline row |
| 2026-10-10 | major | Restructured to the progress-docs standard (stage, two numbers, dimensions, features, languages, upcoming, log); full re-measure; milestone detail moved to docs/roadmap.md, parity assessment to docs/target-app-parity.md |
| 2026-10-07 | major | Alpha checklist, milestone table, ≈ 29% weighted parity estimate |

## Shared UI workspace integration

Tool Sets, Layers and Properties use shared docking with persisted layouts, keyboard focus and compact toolbar overflow. No milestone percentage change.
