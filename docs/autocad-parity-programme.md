# End-to-end AutoCAD compatibility programme

Owner authorization: 2026-12-03. Target is complex professional drafting, NOT an essentials-only release. Full-product compatibility remains the objective after the complex-2D release. This programme orders and gates work; it does not certify existing features or replace the detailed inventories in gaps.md and the *-parity.md documents.

## Contract and boundaries

- Primary delivery: CADCraft on Windows, with native GUI, command line, scripts/control/MCP sharing the command engine. Preserve Rust, native cross-platform and WASM builds.
- Behavioural reference: AutoCAD 2027 desktop. Compare Windows workflows first; distinguish Mac-only/Windows-only differences in the inventory. The existing 491-item Mac menu catalogue measures breadth only, not the complete Windows scope.
- "Exact" means verified observable behaviour, numerical results and interoperable files for an enumerated compatibility contract. It does not mean Autodesk code/assets copied, identical binary bytes, identical anonymous handles, or an untested 100% claim.
- Professional 2D is an intermediate milestone, not a substitution for 3D, automation, ecosystem and full-product work. No phase silently waives another phase.
- Clean-room implementation only; no Autodesk assets, bundle internals, fonts, icons, templates or copyrighted help copied. No GPL/LGPL/AGPL sources. Use public specifications and independently created synthetic fixtures.
- Keep originals immutable; use disposable drawing copies with before/after hashes. No install, preference reset, overwrite of owner drawings, commit/push or external publication is implied by implementation authorization.
- Unknown/unsupported destructive save content must be preserved or refused clearly and atomically. Safe refusal is not a completed preservation feature.
- Preserve inherited uncommitted changes. Shared craftrules checkout and local plan/execution-plan.md / architecture.md are absent here; follow repository AGENTS.md and committed architecture/backlog docs until available.

## Phase sequence

| Phase | Deliverable | Required exit evidence | Current state |
|---|---|---|---|
| P0 | Reconciled inventory and reproducible acceptance | Map observed behaviours to commands/options/widgets, persistence, existing tests, reference evidence and open gaps; freeze representative workflows and supported file-version matrix; distinguish historical assessments | Programme established; full inventory audit open |
| P1 | Correct sheets and annotations through viewport/plot pipeline | Reproduce current real-file overlap using an original synthetic fixture; resolve confirmed root cause; rotated/scaled/clipped viewports, annotative and nonannotative dimensions/text; plot-style/lineweight checks; preview/PDF/native parity with visual inspection | P1-001/002/003/004 bounded arcs accepted; viewport twist and independent layout fidelity remain open; whole phase open |
| P2 | Trustworthy DWG/DXF exchange and recovery | Supported entity/object/property/version matrix, unsupported-content admission, xdata/dictionaries/proxies/anonymous references, cross-directory resources, edit-save-reopen, undo/redo, recovery/autosave; independent AutoCAD open/edit/save comparison and broader real-file corpus | Partial implementation; native fidelity not certified |
| P3 | Precision complex geometry and complete Draw/Modify behaviour | Every offered prompt option, absolute/relative/polar input, snaps/tracking, UCS and coordinates, tolerances, ellipse/spline intersections/offsets/trim/extend, polyline and associative array edits; numerical oracle plus UI workflows | Audit actual code before each gap; open |
| P4 | Blocks, dynamic blocks, attributes and xrefs | End-to-end Block Editor canvas authoring, supported parameter/action matrix, value sets and constraints, nested/xref edit/reload/path handling, XCLIP, arrays, attributes and updates across every instance; save/reopen in independent reader | Existing slices retained; advanced coverage open |
| P5 | Full complex annotation and drawing standards | Dimension styles/overrides/associativity, annotative contexts, MTEXT editing/fonts/fallback, leaders, tables/fields, hatch/gradient/linetype depth, layers/properties and viewport overrides; persisted and printed results | Partial; full acceptance open |
| P6 | Multi-sheet professional production | Page setups, units/scales/margins/orientation, CTB/STB behaviour, publish/batch plot, sheet sets and title-block/field updates, underlays/raster, external-resource packaging, printer path; independent final-sheet comparisons | Partial; P1 defect blocks acceptance |
| P7 | Large-project reliability and real GUI usability | Complete user-path UI/command consistency; selection/context menus/grips, keyboard workflows, performance fixtures at increasing entity/resource sizes, cancellation, memory budgets, hostile-file/fuzz/soak/recovery; actual target-hardware run | Recent CI/2 real drawings are a baseline, not acceptance |
| P8 | Professional 2D release candidate | Integrated complex drawing from creation/import through nested edits, annotations, multi-sheet plots, independent DWG round trip and recovery; every P1-P7 blocking case green, release-package/native/target-hardware acceptance | BLOCKED on prior gates; not production certified |
| P9 | 3D modelling and visualization | Lawful geometry-kernel decision, 3D coordinates/UCS/views/navigation, solids/surfaces/meshes/booleans, sections/projections, materials/lights/rendering and persisted 3D exchange; reference behaviour and robustness corpus | Open; not replaced by 2D milestone |
| P10 | Automation, customization and ecosystem | Required AutoLISP/Visual LISP/DCL/reactor/Express Tools behaviours, macros/actions, API/plugin compatibility strategy, customization/workspaces, data links, collaboration and remaining desktop feature families; exercise actual integrations, not command stubs | Existing core retained; full compatibility open |
| P11 | Full-product release acceptance | Complete Windows reference inventory including features outside Mac menu catalogue; every required case accepted or explicitly unresolved, all cross-platform gates, accessible/localized UI, packaging/signing/update/recovery and sustained field validation | Open; only here can full-contract parity be claimed |

P1 starts first because an observed production-path defect outranks feature breadth. P2-P7 are dependency groups, not permission to ignore blocking issues in earlier groups. Narrow independent tests/reviews may run in parallel, with one owner for shared contracts and final builds. Reorder a slice only when its dependency or safety priority requires it and record why.

## Definition of done for every slice

1. Recheck the claimed gap against current source and executed tests; stale documentation is not a missing feature.
2. Define observable expected behaviour and the numerical/visual/persistence oracle. Record independent-reference requirements separately.
3. Add the smallest original failing regression and execute it (RED) before production changes. Investigative harnesses are not production acceptance tests.
4. Implement the root-cause fix through the established command/model/render layers; no production panic/unsafe, unbounded input allocation or new architecture shortcuts.
5. Run focused GREEN, the full touched-crate suites, fmt check, strict touched-crate clippy, affected integration tests and UI tests/screenshots where relevant. Check downstream consumers on public model changes.
6. Independent scoped source review, followed by parent rerun/inspection of claims. Run full cargo xtask ci on settled source before a release or accepted integrated arc; preserve logs and exact source attribution.
7. Exercise the freshly built/package binary, original synthetic scenario and disposable representative real files. Read actual PDF/raster/native outputs. Check failure atomicity and original hashes.
8. Update this tracker, docs/gaps.md and affected parity docs with exact supported scope and remaining cases. No automatic overall-percent increase for a test count or command addition.

Acceptance states: queued -> investigated -> RED reproduced -> implemented -> focused verified -> integrated verified -> independently compared -> accepted. External reference/hardware unavailable means blocked at that gate, never implicitly passed. A phase is complete only when every required case is accepted.

## Active slice: P1-005 paper-viewport twist — 2026-12-04

Scope: plan-view rotation of paper-space VIEWPORT contents, not global/named model-view
rotation or 3D projection. Retain native WCS target, convert native DCS center and group-51
degrees to the effective WCS center/radian model, and share checked forward/inverse matrices.
Cover static rendering/culling, paper snaps/deferred arcs, MSPACE input/CPU/GPU previews,
quiet navigation/cache motion, screen-window selection, zoom fitting, VPCLIP recenter,
CHSPACE both ways, MATCHPROP, command validation/lock/undo and native formats.

Executed RED: literal off-origin DXF geometry was culled; all three engine checks failed
on their intended behavior; headless native-UI harness showed horizontal input coordinates
against a vertical rotated view. Parent GREEN: IO 3/3, engine 6/6, MSPACE UI 5/5, Xf 1/1
and rebased GPU/CPU math 1/1. Scoped read-only reviewer reported no actionable findings.
An additional MATCHPROP regression awaits integrated execution. Full cargo xtask ci and
fresh native/CLI build running against 753 recorded inputs. Actual native/output acceptance and
release packaging remain gates; no completion or target-hardware claim yet.

## Accepted slice: P1-004 inverted-fill clipping — completed 2026-12-04

The original regression `clip::tests::inverted_clip_removes_a_hole_enclosed_by_one_triangle`
failed for the intended assertion: retained area 200, expected 196. Triangle vertices and
edges alone cannot certify an inverted kept region: a whole excluded polygon can be inside
one triangle. The fast path now also checks excluded-boundary containment; enclosing fills
use the existing hole-aware triangulation. Normal clipping and unaffected triangles retain
the unchanged-geometry fast path. Three new tests cover enclosure, transformed/mirrored/
scaled geometry with both windings and exact preservation of unaffected triangles.

- [x] Parent focused rerun: 8/8 clipping tests. Prior full render suite and strict render
  clippy passed; fresh CLI/native builds passed. Read-only independent review approved with
  no blockers. Optional degenerate/nonfinite and geometric-exclusion assertions remain
  coverage suggestions, not completed new tests.
- [x] Prior tracked integrated job proc_842ecad70692 exited 0: all seven CI stages passed,
  2,928 normal tests / zero failures; one ignored diagnostic separately passed in i18n.
  All 750 recorded source build-input hashes still match on December 4; this establishes
  attribution without repeating a settled full build. No subsequent production edits.
- [x] Actual before/after Model, polygonal paper-viewport and transformed-reference paper
  PDFs rendered independently via PDFium and parent visually inspected. Excluded-hole ink
  removed: 7,396 / 4,096 / 324 pixels; no extra ink outside two-pixel-expanded originals.
  CPU previews also changed. These are original synthetic cases, not AutoCAD comparisons.
- [x] Fresh native app's Model/Layout1 canvases and actual toolbar Plot Preview widgets
  exercised and visually inspected. Native exported PDFium rasters equal the fresh CLI
  controls exactly in both spaces. Private storage created, owner profile/source hashes
  unchanged, normal exit 0, control port closed. Startup updater deferred, not installed.
- [x] Eight new exports from two fitted disposable real drawings (Model/Layout1,
  text/geometry) passed. All four text controls have zero extra dark ink outside the
  dilated geometry masks; HI-15604 Layout1 visually inspected. Source-copy hashes unchanged.

Evidence: `dist/verification-real-dwg-2026-12-03/p1-004/`, including `resume-acceptance.json`,
`raster-validation.json`, `before-after-pdfium.png`, `native/`, `real-copy-regression/`
and durable original harness copies under `harnesses/`. Some earlier files named `layout`
are investigative predecessors; accepted polygonal paper cases are named `paper`.

P1-004 bounded source/native arc accepted; the whole P1 phase remains open. Native inverted
save interoperability remains unsupported. Viewport twist is the active P1-005 continuation;
its model/IO/render/command and editing paths are implemented but not yet accepted.
Independent imported-layout fidelity, package rebuild and actual target-machine acceptance
remain separate gates. December 2 packages and original drawings/preferences untouched.
At P1-004 completion no task worker remained active; P1-005 now has focused tests and a
bounded read-only correctness review completed; integrated CI/build are in flight.

## Accepted slice: P1-001 paper-space overlap

Observed evidence: dist/verification-real-dwg-2026-12-03/pdf-contact-sheet.png and HI-15604 (1)/native/Layout1-fitted-plot.pdf-render.png. Model plot does not show the large overlaps seen in fitted Layout1. Fitting a copy was diagnostic, not proof the source viewport is incorrect. Root cause was not established in the verification pass.

Investigation checklist:
- [x] Trace model -> viewport -> primitive generation -> PDF with annotation/dimension state.
- [x] Rank/falsify scale, transform, clipping and imported-state hypotheses: text-geometry output clears the issue regardless of lineweights; high-DPI embedded output is clean; removing only pathological tiny embedded text also clears it. Hint removal and equivalent transform normalization do not. This isolates a low-zoom tiny embedded-glyph rendering interaction, not a proven annotation-scale error or upstream cache implementation diagnosis.
- [x] Original synthetic RED: one tiny-scale viewport with AB plus normal paper B produced 3 text operators where only 1 should be embedded; test exited 101 for the intended assertion.
- [x] Implement projected-em admission in PDF export: glyphs below 0.01 point transverse em keep existing outline triangles, with no deletion/resizing; normal text remains embedded. Focused pdf_text suite: 9/9 GREEN. Fresh development CLI built and exported eight model/layout and text/geometry controls.
- [x] Parent rasterized all eight actual PDFs through PDFium and visually inspected before/after; all four fixed text/geometry comparisons have zero dark pixels outside a two-pixel-expanded geometry control. Original HI-15604 overlap control: 12,429 extra dark pixels -> zero. These metrics are not an independent AutoCAD comparison.
- [x] Independent scoped read-only review accepted the bounded fix with no blockers: actual emission uses unchanged triangle/color/transparency fallback; nonfinite/degenerate transforms fail closed without panic/allocation. Coverage limitation retained: structural regression checks fills, not each glyph's exact extent; threshold/shear boundary cases are not yet explicit.
- [x] Integrated cargo xtask ci on settled source exited 0: all seven stages passed, 2,922 normal tests passed / zero failed / one ignored diagnostic then explicitly passed in i18n. Independent source review accepted the bounded fix. P1-001 source/integrated arc accepted, NOT the entire P1 phase. Existing December 2 packages do NOT include this fix; release/native-preview validation remains separate.
- [ ] Original imported viewport placement still needs an independent source-reader reference; do not change owner layout centers automatically or close general paper-space acceptance.

Baseline: full CI on 2026-12-03 passed all seven stages (2,921 normal tests, one ignored diagnostic then run by i18n). Packaged real-file CLI basic gate passed; native strict geometry comparisons and paper-space visual gate did not achieve all-clear. This historical CI does not verify subsequent code edits.

## P1-002 coverage follow-up

After the P1-001 integrated pass and review, tests were strengthened without further production edits:
- Exact decoded PDF content equality with geometry mode proves both tiny viewport glyphs retain identical paths and placement, instead of checking only a nonempty fill.
- Model-space cases just below/above the admission floor (0.009 / 0.011 point transverse em), with ordinary and 80-degree sheared text, verify final plot scaling and selective embedding/fallback. Fallback model content also equals geometry mode exactly.
- Parent-executed full pdf_text target: 10 passed, zero failures. Full integrated follow-up CI exited 0 (`p1-coverage-ci.log`): all seven stages passed, 2,923 normal tests passed / zero failed; one ignored diagnostic explicitly passed in i18n. P1-002 coverage follow-up integrated accepted. No production edits after P1-001 source review.
- Existing first-pass CI has 196 name-selected plot/viewport/annotative/glyph/paper/margin-related result rows with no failures; inventory is supporting evidence, NOT an exhaustive or unique behaviour count (`p1-fixed/plot-related-ci-inventory.json`).

## P1-003 native-path prerequisite

Fresh native build started after coverage CI finished; no concurrent Cargo build owners.
Before launching the app for native-path export, source inspection of pinned eframe
native/file_storage.rs established that Windows storage uses SHGetKnownFolderPath for
RoamingAppData; APPDATA overrides do not isolate eframe profile/prefs. Existing
CADCRAFT_CONFIG_DIR isolates workspace/log/autosave but is not passed as
NativeOptions.persistence_path. No new QA app has been launched in this follow-up.
Resolve a source-tested private persistence path before GUI automation so owner settings
are not accidentally overwritten. This prerequisite is not another plotting defect or
proof earlier runs reset preferences.

Implementation: explicit nonempty CADCRAFT_CONFIG_DIR now also configures
NativeOptions.persistence_path to <profile>/egui.ron. Ordinary launches, empty override
and APPDATA-only changes retain existing eframe defaults. Initial test-first RED was a
missing-helper compiler diagnostic (not a behavioural assertion); all 58 cadcraft binary
tests then passed, including two new profile tests. Fresh native rebuild passed, and latest
full CI (p1-profile-ci.log) reports all seven stages passed: 2,925 normal tests, zero failures;
one ignored diagnostic subsequently passed in i18n. Independent read-only review ACCEPTED,
no blockers. Parent runtime verified private storage creation, unchanged actual OS-resolved
owner storage hash and unchanged source-copy/Downloads original hashes. Native app quit
normally with exit 0; port 54259 closed. No task worker remains.

Actual fresh native app opened the fitted copy, generated preview PNG and text/geometry
PDFs through its engine hooks. PDFium control: zero extra dark pixels; 6,475 selectable
characters remain. Parent used the actual toolbar Plot Preview button through UIA and
visually inspected the resulting dialog. Evidence: p1-native/PlotPreview-physical.png,
pdf-raster-validation.json and parent-lifecycle-verification.json. First screenshot included
a startup update prompt, subsequently deferred with the observed Later button; no update
installed. P1-003 bounded source/native acceptance complete. This does not complete general
P1, certify imported original viewport centers, or update the December 2 installers.

## Measurement and reporting

Do not promise a completion date until required behaviour count, dependencies and accepted throughput are measured. Historical 43% composite / 34% professional / 48% essentials assessments are not a new measurement and are not the programme's acceptance denominator. Generate fresh command breadth cheaply when reporting breadth, but keep it separate from end-to-end correctness.

Each checkpoint reports: current phase/slice; implemented changes; exact executed evidence; outstanding defects; independent reference/hardware blockers; active worker/test ownership; next bounded slice. A plan written, child dispatched or process exiting zero is not an accepted feature.

## Execution log

- 2026-12-03: Owner authorized full complex-drafting and end-to-end parity programme. P1-001 started with read-only root-cause investigation; parent owns implementation, source preservation and builds. All phases remain incomplete.
- 2026-12-03: P0 implementation baseline extracted from the actual packaged CLI: 451 unique engine commands, CSV readback count verified. Evidence: dist/verification-real-dwg-2026-12-03/programme-baseline/{packaged-command-registry.json,command-acceptance-inventory.csv,README.txt}. Option-level behaviour, fidelity and independent-reference fields are deliberately unassessed, not inferred from presence; UI-only and missing Windows-specific features require separate inventory.
