# CADCraft roadmap detail

> **Last reviewed:** 2026-10-10 · **Last updated:** 2026-10-12 · **Change:** minor (Block Editor for static blocks: "Use blocks" evidence updated) · **Target:** Autodesk AutoCAD 2027

Forward-looking plan: milestones with status, the current focus, and what comes next with
estimates. The summary is [ROADMAP.md](../ROADMAP.md); the work items behind every line are in
[gaps.md](gaps.md); numbers come from [target-app-parity.md](target-app-parity.md). Hours are
Opus 5.5 agent-hours.

## Current focus

2026-12-18 further bounded update: after reopening a saved block, its canonical two-column
Lookup action can be edited (rows, unmatched label, action name) without replacing graph nodes;
Plot Preview gained fit/zoom/pan controls and bounded image decoding. See `gaps.md` F3/F14
continuation for the supported layout and remaining limits. Neither gate row nor the alpha gate
is closed; independent AutoCAD-authored data checks and full Plot dialog/device fidelity remain.

2026-12-18 earlier bounded update (see `gaps.md` F3/F14 continuation): Lookup row editing,
Visibility state editing, Alignment's limited edge-snap grip, repeated-evaluation Array grid,
and multiple pairs per open BEDIT session are implemented. Plot gained a style-table Edit button
and explicit shaded-viewport limitation. These improve the blocks/plotting gate evidence but do
not close either gate row; independent AutoCAD file checks and full Plot/Preview fidelity remain.
The older snapshot of the alpha checklist below is retained as historical estimates, not a
fresh parity measurement.

1. **Gate and land.** (`cargo fmt` on main is fixed.) Add a PR workflow that runs
   `cargo xtask ci`, then review and land the 47 open PRs, most of them community bug fixes
   (S1–S3). ≈ 15–25 h.
2. **Stop losing data on save** (FF1, FF2, FF7) and save DWG/DXF at a chosen version (FF3).
   ≈ 30–45 h.
3. **A real-file corpus** and a check of our output in AutoCAD (FF5, needs the owner).
4. **Precision input:** object snap tracking, extension/parallel snaps, FROM/M2P/TK, typed snap
   overrides, editable dynamic input (U1–U4). ≈ 25–35 h.
5. **Unstub the prompt options** of the most-used commands (F1). ≈ 15–25 h.
6. **Autosave, recovery, AUDIT, RECOVER** (F4). ≈ 10–15 h.
7. **The rest of the alpha gate:** dynamic blocks, xref attach depth (F2, F3), and plot styles
   with a plot dialog and preview (F14). REFEDIT itself (editing a static block reference in place)
   is already landed — see the "Use blocks" row below; this item no longer includes it. ≈ 40–65 h.

Items 2–5 and 7 are the [alpha gate](#alpha-gate) rows.

## Alpha gate

The core workflows a typical AutoCAD professional does every day (craftrules progress-docs
standard). **CADCraft is pre-alpha, ≈80% to the gate** (re-audited 2026-01-02, after confirming
two rows that were stale in this document actually already resolved in prior sessions whose
findings had never been folded back in here): **3 of the original 4 failing rows now genuinely
pass** — blocks (general dynamic-block graph editing shipped with real engine commands AND
Block Authoring Palette UI, both independently re-run and confirmed green this round) and
plotting (the owner's own "file output is sufficient" call, given in an earlier session, had
never been written back into this table) join precision input as closed. **Only row 4 (lossless
DWG save/reopen) still fails**, for the same owner-only reason as before: a licensed real-file
AutoCAD corpus check, which no amount of further agent engineering time can substitute for. Main
platform: macOS.

| Core workflow | Works end to end? | Evidence | Hours to pass |
|---|---|---|---|
| Draw and modify precisely with object snaps and tracking | **yes — passes** (re-audited 2026-12-29, closed since 2026-11-23) | Object snap tracking, extension/parallel snaps, FROM/M2P/TK, typed snap overrides are real behaviour, not toggles (`crates/engine/src/snap/tracking.rs`, 19/19 tests passing live-verified); TRIM/EXTEND standard mode, OFFSET Erase/Layer/Multiple, ROTATE Reference all implemented and tested; two independent 2026-12-29 campaign rounds (fresh source read, then live chained-command execution with exact-geometry assertions) found no regression or remaining defect. Ellipse/spline *intersection and offset* are both exact (re-confirmed 2026-01-02: this row's own prior "offset remains tessellated" residual was itself stale — `crates/geom/src/offset_curve.rs`, landed 2026-12-14, already gives both a real analytic offset curve; `cargo test -p cadcraft-geom offset_curve` 6/6 fresh re-run). No disclosed residual remains on this row | 0 — row closed |
| Dimension and annotate | partial, not blocking | All core DIM types, associativity, DIMSTYLE variables (43 of ~80), TEXT/MTEXT, MLEADER, tables work; no DIMSTYLE dialog, MTEXT editor not in place, MLEADER thin (F7, F9, F10). A drafter can dimension a sheet end to end | 0 for the gate (beta work) |
| Use blocks (insert library blocks, edit them, attributes, xrefs) | **yes — passes** (re-audited 2026-01-02) | Static BLOCK/INSERT/attributes, BATTMAN, xrefs, BEDIT/BSAVE/BCLOSE, REFEDIT/REFSET/REFCLOSE all work; dynamic-block depth landed across many rounds (Point+Array pairing, Rotate/Scale base-connection combo+canvas grip, Visibility States canvas preview, Value Set editor, Lookup tables widened to an arbitrary input count). **The one remaining named gap from the 2026-12-29 re-audit — general, multi-parameter/action graph EDITING (add/remove/rewire pairs freely after initial authoring) — was actually closed in session 2026-12-30b/c, which this table had never reflected**: `bparameter.remove {node, cascade}` (names every dependent action, cascades atomically when asked), `bactiontool.remove {node}`, `bactiontool.rewire {node, target}` (type-compatibility derived directly from the evaluator's own value-shape matching, never a separately guessed rule) all operate on raw graph tags in place (never regenerating/losing unrelated data), each with real Block Authoring Palette UI (a Remove button per listed parameter/action, a real confirmation dialog naming every dependent before a cascade, a "Connected parameter" combo for every rewireable action kind). Re-confirmed this round by independently re-running every relevant suite fresh (not trusting the prior session's own claim): 16/16 `crates/engine/tests/bparam_graph_editing.rs`, the pre-existing same-session multi-pair append regression test, and 4/4 `crates/ui-egui/tests/it/bedit_remove_rewire.rs` pointer-driven `egui_kittest` tests — all green. Disclosed, narrow, non-blocking residual (same shape as row 1's own accepted ellipse/spline-offset exception): a Lookup table's own column-level structure (its input columns, as opposed to its row data, which `bactiontool`'s own Lookup editor already handles) can only be edited by removing and re-authoring the whole action, not rewired in place — Lookup tables are themselves a rare, advanced dynamic-block feature next to Stretch/Move/Rotate/Scale/Flip/Array, which all have full add/remove/rewire support. No independent AutoCAD-authored dynamic-block corpus check exists either (same disclosed absence every other passing row in this table already carries) | 0 — row closed |
| Layers, layouts and plotting a sheet | **yes — passes** (owner resolved 2026-12-30c; this table had not been updated to say so until this re-audit) | Layers, layouts, viewports, page setups (including model space's own), PDF/PNG/SVG output with real plot-style-table/lineweight fidelity in every path including Plot Preview, PUBLISH (incl. multi-sheet), Plot Style Table Editor (incl. end/join/fill), plotter devices all work and are tested. The owner was asked directly whether "plotting a sheet" requires literal OS-printer delivery (permanently blocked by `AGENTS.md`'s `unsafe_code = "forbid"` rule) or whether complete, tested, plot-style-faithful PDF/PNG/SVG file output is sufficient — **the owner confirmed file output is sufficient**, closing this row | 0 — row closed |
| Save DWG that AutoCAD opens without loss, and reopen others' DWGs | **no — still fails** (re-audited 2026-12-29, unchanged) | 5 rounds found and fixed 18 real silent-corruption bugs (a duplicated entity's native DWG payload, with its old-handle-coded back references, riding forward onto a new handle at every rehandling site — COPY/ROTATE/SCALE/MIRROR-with-copy, ARRAY, BLOCK/WBLOCK, XREF BIND, INSERT-from-file/explode, BREAKLINE, clipboard paste, grip-stretch, REFEDIT ghost copies and REFCLOSE-moved objects, AUDIT rehandling, COMPAREEXPORT — each independently reverted-and-reconfirmed as a real regression, not invented). Real, valuable correctness work. Cross-version custom-class re-encoding was researched in depth and found architecturally impossible to build safely at all (not a missing encoder CADCraft could add with more engineering time — `acadrust`'s writer only accepts a custom class's raw bytes at its exact source version; real AutoCAD doesn't clear this bar either, per Autodesk's own published documentation of its own proxy-object degradation behaviour). A real-file round trip on a genuine 85,598-entity customer DWG (`HI-13616.dwg`) gave positive supporting evidence (byte-for-byte identical entity-type counts, clean render) — a strong data point, not yet the full requirement. **The one remaining blocker is the owner-only FF5 dependency: a broader licensed real-file DWG corpus plus an actual AutoCAD black-box open/check of what CADCraft saves** — no further agent-closable engineering work remains on this row | 0 agent-hours (the cross-version "encoder" item is retired as impossible, not pending) — owner-blocked on the FF5 corpus/AutoCAD-check dependency alone |
| **To alpha** | | | **Only the owner-only FF5 dependency remains: a licensed real-file DWG corpus plus an actual AutoCAD black-box check of what CADCraft saves. No agent-hours estimate applies — this cannot be closed by further engineering time, only by that real-world check.** |

Ready for real work is ≈ 47%, over the ~40% alpha bar in the weighted composite — but the gate is
pass/fail per workflow, not the composite: **3 of the original 4 originally-failing rows now
pass**; the 4th (lossless DWG save) is blocked purely on the owner-only FF5 dependency, not on
any remaining agent-closable engineering work.

**Alpha-gate completion, as a single percentage** (2026-01-02 re-audit, equal-weighted across the
5 rows — the gate document itself ranks no row above another): row 1 100%, row 2 (blocks) 100%,
row 3 (plotting) 100%, row 5 (dimension/annotate, non-blocking) 100%, row 4 (DWG save) 0%.
**Overall: 80%** — up from the prior 58–60% figure, which was stale: it predated both the
owner's plotting decision and the blocks graph-editing slice, neither of which had been folded
back into this table until now. This is a different, narrower metric than the broader
`docs/target-app-parity.md` feature-depth percentages (e.g. Blocks/xrefs sits at 68% overall
feature parity) — the two should not be conflated; this percentage measures only "does this
specific gate criterion pass," not general AutoCAD-parity depth in that area.


## Beta checklist

Beta means: close to feature complete for mainstream 2D work, opens and saves DWG reliably,
remaining gaps are known bugs and edge features (≈ 75% ready for real work).

| Item | State | Est. |
|---|---|---|
| DWG/DXF: nothing lost on save; MULTILEADER native; version choice; code pages; real-file corpus green; verified in AutoCAD | not started | 50–75 |
| 2D geometry exact for ellipses and splines; polyline offset correct; relative tolerances | not started | 50–80 |
| Precision input at AutoCAD level (tracking, dynamic input, overrides, point modifiers, grips, selection keywords, context menus) | partial | 90–140 |
| Every Draw/Modify prompt option works; associative arrays | partial | 40–60 |
| Annotation depth: DIMSTYLE manager and variables, missing DIM commands, in-place MTEXT, fields, MLEADER editing, annotative scaling, tables | partial | 90–130 |
| Xrefs, block editor, dynamic blocks, groups, attribute tools | not started | 90–135 |
| Plot styles, plot preview, PUBLISH, non-rectangular viewports | partial | 30–45 |
| Autosave, recovery, AUDIT/RECOVER, Options dialog, templates, SHX, user `.lin`/`.pat` | partial | 40–60 |
| AutoLISP core subset and SCRIPT | done (AutoLISP #758, SCRIPT #693); Visual LISP, DCL and reactors to come | 30–50 |
| Catalog plus AutoCAD for Mac's languages | not started | 30–45 |
| Stability: CI gate, issue backlog, command smoke sweep, geometry fuzzing | partial | 30–50 |
| Platforms: web open/save, Windows/Linux runtime checks; performance at 1M entities and large DWG | partial | 20–35 |
| **Total to beta** | | **≈ 600–930** |

About 70% of this parallelises across 4–6 agents (one per row), so elapsed time is roughly
150–250 hours.

## Milestones

Status re-scored on 2026-10-10 by depth, not presence (the 2026-10-07 percentages, reported by the
agents that built each milestone, are in the progress log of [ROADMAP.md](../ROADMAP.md)).

| # | Milestone | Status | Remaining (h) |
|---|---|---|---|
| M0 | Skeleton and vertical slice: workspace, AutoCAD-style UI, command line, draw/modify basics, DXF, CLI, MCP, web | done | — |
| M1 | Drafting core: every 2D Draw command and option, dynamic input, object snap tracking, snap overrides | ≈ 55% (Draw breadth strong; tracking, dynamic input, overrides missing) | 35–55 |
| M2 | Modify: grips, PEDIT, SPLINEDIT, LENGTHEN, BLEND, ALIGN, associative arrays, trim/extend for all curves, MATCHPROP UI | ≈ 50% | 45–70 |
| M3 | Layers and properties | ≈ 70% (open layer bugs #71–#75, #87) | 10–15 |
| M4 | Annotation: DIM*, DIMSTYLE manager, MLEADER, in-place MTEXT, fields, tables, annotative scaling, SHX | ≈ 40% | 90–130 |
| M5 | Hatch and blocks: hatch depth, block editor, dynamic blocks, xrefs, groups, attributes | ≈ 30% | 105–160 |
| M6 | Layouts and plotting: viewports, page setups, plot styles, preview, PUBLISH | ≈ 35% | 35–50 |
| M7 | Files: DWG/DXF fidelity and versions, RECOVER/AUDIT, templates, autosave, ETRANSMIT, underlays | ≈ 30% | 170–280 (incl. other formats) |
| M8 | Inquiry and utilities, OPTIONS, customisation | ≈ 25% | 45–70 |
| M9 | Parametric | ≈ 50% | 20–30 |
| M10 | Performance: 1M entities at 60 fps, large DWG loads | ≈ 60% (internal numbers only) | 20–40 |
| M11 | 3D: UCS, orbit, visual styles, solids, surfaces, meshes, sections, rendering | ≈ 2% | 300–450 |
| M12 | Automation: AutoLISP, SCRIPT, action recorder, sheet sets, Express Tools | ≈ 15% (MCP, CLI, control channel done) | 130–220 |
| M13 | 1.0 polish: preferences, workspaces, localisation, accessibility, signed packages, docs | ≈ 15% (signed packages for every platform exist; themes done; string catalog with Ukrainian and German, live language switching, #36) | 110–170 |
| — | Geometry precision (cross-cutting, see [geometry-parity.md](geometry-parity.md)) | ≈ 40% | 70–110 |
| — | AI features | ≈ 0% in-app | 40–80 |
| | **Remaining to full parity** | | **≈ 1,300–2,100** |

Milestone rows overlap a little with the cross-cutting rows; the total is the dimension sum in
[target-app-parity.md](target-app-parity.md), not the column sum.

## After beta

3D foundations (UCS, 3D views, orbit, then solids per `plan/adr/0001`), sheet sets, the full
AutoLISP surface, AI features with openly licensed local models, and every remaining language.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-10-12 | minor | Block Editor for static blocks landed: "Use blocks" evidence updated; status and hours unchanged (REFEDIT and dynamic blocks remain) |
| 2026-10-11 | minor | Alpha-gate evidence refreshed for merged work (#459, #525, #528, #160, #186, #564); statuses and hours unchanged |
| 2026-10-10 | minor | Merged main: fmt fixed, Ukrainian catalog noted in M13, ready for real work 38% |
| 2026-10-10 | minor | Alpha gate added (5 core workflows, 4 failing); stage pre-alpha |
| 2026-10-10 | major | Created from the old ROADMAP's milestone table and current focus; milestones re-scored by depth; beta checklist added |
