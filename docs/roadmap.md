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
standard). CADCraft is **pre-alpha, ≈60% to the gate** (file-output plotting counted as
sufficient; ≈58% if literal OS-printer delivery is required instead — see the completion-%
note below the table): a skeptical re-audit (2026-12-29, after 6 rounds/21+ real sprints of
targeted work on these exact rows) found row 1 now genuinely passes and row 3 is ambiguous
pending an owner call, but rows 2 and 4 still fail for real, structural reasons — row 2's
remaining piece (general multi-parameter graph editing) and row 4's (FF5's owner-only real-file
corpus/AutoCAD check) are now the named, specific blockers, not vague "needs more depth". Main
platform: macOS.

| Core workflow | Works end to end? | Evidence | Hours to pass |
|---|---|---|---|
| Draw and modify precisely with object snaps and tracking | **yes — passes** (re-audited 2026-12-29, closed since 2026-11-23) | Object snap tracking, extension/parallel snaps, FROM/M2P/TK, typed snap overrides are real behaviour, not toggles (`crates/engine/src/snap/tracking.rs`, 19/19 tests passing live-verified); TRIM/EXTEND standard mode, OFFSET Erase/Layer/Multiple, ROTATE Reference all implemented and tested; two independent 2026-12-29 campaign rounds (fresh source read, then live chained-command execution with exact-geometry assertions) found no regression or remaining defect. Ellipse/spline *intersection* is exact; ellipse/spline *offset* remains a disclosed tessellated-polyline approximation (narrow, non-blocking residual) | 0 — row closed |
| Dimension and annotate | partial, not blocking | All core DIM types, associativity, DIMSTYLE variables (43 of ~80), TEXT/MTEXT, MLEADER, tables work; no DIMSTYLE dialog, MTEXT editor not in place, MLEADER thin (F7, F9, F10). A drafter can dimension a sheet end to end | 0 for the gate (beta work) |
| Use blocks (insert library blocks, edit them, attributes, xrefs) | **no — still fails** (re-audited 2026-12-29) | Static BLOCK/INSERT/attributes, BATTMAN, xrefs, BEDIT/BSAVE/BCLOSE, REFEDIT/REFSET/REFCLOSE all work; 6 rounds of dynamic-block depth landed (Point+Array pairing, Rotate/Scale base-connection combo+canvas grip, Visibility States canvas preview, Value Set editor for Linear/Rotation, and — round 6 — Lookup tables widened to an arbitrary number of input parameters, matching real AutoCAD's own `BLOCKLOOKUPPARAMETER` model, fully backward-compatible). `docs/gaps.md` still correctly tags F3 **[alpha blocker]**: the one remaining named gap is general, multi-parameter/action graph EDITING (add/remove/rewire pairs freely after initial authoring, not just widen one already-general action type) — this still needs the `BlockEdit` single-pending-slot data model to hold more than one in-flight item, which round 6's own investigation confirmed is a real, separate, larger restructure (the Lookup widening itself needed zero `BlockEdit` changes, since its multiple inputs are authored atomically in one call — a different, smaller problem than general graph editing turned out to be); no independent AutoCAD-authored dynamic-block corpus check exists either | 15–30 (narrowed from 20–40 after round 6 closed the Lookup-width sub-item; the general-graph-editing restructure is the one remaining piece) |
| Layers, layouts and plotting a sheet | **ambiguous — owner judgment call needed** (re-audited 2026-12-29) | Layers, layouts, viewports, page setups (now including model space's own, round 4), PDF/PNG/SVG output with real plot-style-table/lineweight fidelity in every path including Plot Preview (round 5), PUBLISH (incl. multi-sheet), Plot Style Table Editor (incl. end/join/fill), plotter devices all work and are tested. The ONE remaining gap is real OS printer/plotter-driver delivery (H3) — and it is **permanently architecturally blocked**, not merely unfinished: `AGENTS.md`'s `unsafe_code = "forbid"` rule means Win32 Print Spooler/CUPS-IPP FFI cannot be implemented in this repo at all without relaxing that non-negotiable rule, a decision only the owner can make. **Owner call needed: does "plotting a sheet" require literal OS-printer delivery, or is complete, tested, plot-style-faithful PDF/PNG/SVG file output sufficient to call this workflow done?** If file output is sufficient, this row passes today | 0 if file output is accepted; otherwise owner-blocked indefinitely (not an hours estimate — no amount of agent work can close it without a rules change) |
| Save DWG that AutoCAD opens without loss, and reopen others' DWGs | **no — still fails** (re-audited 2026-12-29) | 5 rounds found and fixed 18 real silent-corruption bugs (a duplicated entity's native DWG payload, with its old-handle-coded back references, riding forward onto a new handle at every rehandling site — COPY/ROTATE/SCALE/MIRROR-with-copy, ARRAY, BLOCK/WBLOCK, XREF BIND, INSERT-from-file/explode, BREAKLINE, clipboard paste, grip-stretch, REFEDIT ghost copies and REFCLOSE-moved objects, AUDIT rehandling, COMPAREEXPORT — each independently reverted-and-reconfirmed as a real regression, not invented). Real, valuable correctness work. **Round 6 researched cross-version custom-class re-encoding in depth (clean-room-compliant source reading plus cited public research) and found it architecturally impossible to build safely at all** — not a missing encoder CADCraft could add with more engineering time: `acadrust`'s writer only accepts a custom class's raw bytes at its exact source version; re-encoding for a different version needs the class's actual undisclosed bit layout, which the clean-room rule forbids acquiring by design. **Real AutoCAD doesn't clear this bar either** (Autodesk's own ObjectARX Developer Guide documents AutoCAD dumping proxy bytes back out "as read in" across version changes, naming the resulting corruption by example; Autodesk's own support docs confirm SaveAs-to-an-older-version instead silently degrades a custom object to a lossy proxy with a dismissible warning dialog) — CADCraft's current hard refuse is *stricter and safer* than AutoCAD's own behaviour, not a deficiency. This narrows row 4's true remaining blocker to the **owner-only FF5 dependency alone** (a licensed real-file DWG corpus plus an actual AutoCAD black-box check of what CADCraft saves) — no further agent-closable engineering work remains on this row at all | 0 agent-hours (the cross-version "encoder" item is retired as impossible, not pending) + owner (FF5 corpus/AutoCAD check, cannot be estimated in agent-hours) — **the owner may also want to revisit whether this row's literal "without loss" wording is a stricter bar than AutoCAD itself clears, and whether an explicit-consent "drop N objects and save anyway" option (mirroring AutoCAD's own dialog) is preferable UX to a permanent hard refuse** |
| **To alpha** | | | **≈ 15–30 agent-hours (F3's graph-editing restructure) + the owner's plotting-definition call + the owner-only FF5 dependency + an optional owner UX call on row 4's refuse-vs-explicit-consent question** |

Ready for real work is ≈ 47%, over the ~40% alpha bar in the weighted composite — but the gate is
pass/fail per workflow, not the composite: 2 of 4 originally-failing rows now pass or are
owner-decidable, 2 still fail for structural/owner-dependent reasons.

**Alpha-gate completion, as a single percentage** (2026-12-29, equal-weighted across the 5 rows —
the gate document itself ranks no row above another, and weighting by "hours to pass" would
assign the 2 already-passing rows near-zero influence, which is the wrong direction): row 1
100%, row 5 100%, row 3 either 100% (file-output accepted) or ≈90% (only the literal OS-printer
driver item missing, everything else in that row done — a reasoned item-count estimate, not a
formula), row 2 and row 4 both 0% for strict gate-pass purposes (narrower named remainders than a
week ago, but still formally failing). **Overall: 60% if file-output plotting is accepted as
sufficient, 58% if literal OS-printer delivery is required.** This is a different, narrower metric
than the broader `docs/target-app-parity.md` feature-depth percentages (e.g. Blocks/xrefs sits at
68% overall feature parity) — the two should not be conflated; this percentage measures only
"does this specific gate criterion pass," not general AutoCAD-parity depth in that area.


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
