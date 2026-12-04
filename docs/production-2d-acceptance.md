# Production 2D continuation

Updated: 2026-12-04. This is an acceptance tracker, not an AutoCAD-parity score.

## P1-004 resumed completion — 2026-12-04

Bounded in-session inverted-fill clipping arc accepted. Recovered the actual interrupted
RED/GREEN/review/build/CI results; all 750 recorded build-input hashes match current source.
All seven CI stages passed: 2,928 normal tests and separately executed i18n diagnostic.
Parent fresh focused clip tests: 8/8. No new production edit needed in this continuation.
Before/after Model, polygonal-paper and transformed-reference paper PDFs independently
rendered via PDFium and visually inspected; holes appear without extra surrounding ink.
Fresh native Model/Layout1 canvas and actual toolbar Plot Preview widgets inspected;
native PDF raster pixels equal CLI controls. Eight fresh fitted-real-copy exports passed,
all four text/geometry overlap controls clean. Private profile created, owner profile and
source hashes unchanged; native exit 0 and port closed. No active task worker.
Evidence: dist/verification-real-dwg-2026-12-03/p1-004/resume-acceptance.json, native/,
real-copy-regression/ and harnesses/. P1 overall remains open: viewport twist, independent
source layout fidelity, package rebuild and actual target-hardware acceptance are not
closed. December 2 installers are unchanged; no commit/push/install or original edits.


## P1-001 follow-up — 2026-12-03 (bounded source fix accepted)

The oversized-mark finding below was isolated to extremely tiny embedded PDF glyphs at
low zoom, not established annotation scaling. PDF export now keeps projected transverse
ems below 0.01 point as unchanged outline geometry; normal text remains searchable.
Original synthetic regression RED then GREEN (pdf_text 9/9), fresh development CLI build,
eight real-copy exports, PDFium raster checks and parent visual before/after passed.
All four fixed Model/Layout1 text-vs-geometry controls had zero dark ink outside a
2-pixel-expanded geometry mask. HI-15604 before/fixed overlap metric: 12,429 -> 0 pixels.
Independent scoped source review accepted, no blockers. Fresh full seven-stage CI exited
0: 2,922 normal tests passed; i18n diagnostic separately passed. The December 2 MSI/ZIP
is unchanged and DOES NOT contain this fix. Whole paper-space acceptance, original viewport
placement fidelity and independent AutoCAD/target-machine checks remain open. Evidence:
`dist/verification-real-dwg-2026-12-03/p1-fixed/` and `p1-fixed-ci.log`.

## Native-path and profile follow-up — 2026-12-03

P1-002 coverage strengthened: exact fallback/geometry content equality and model-space
threshold/shear cases; full pdf_text target 10/10. P1-003 isolates eframe preferences for
explicit nonempty CADCRAFT_CONFIG_DIR via <profile>/egui.ron, preserving ordinary defaults.
All 58 native-app tests passed; independent scoped source review accepted. Fresh native
build and latest full CI passed all seven stages, 2,925 normal tests / zero failures;
i18n diagnostic separately passed. Real fitted-copy native-path preview/PDF exports and
actual toolbar Plot Preview UI were exercised and inspected. PDF retains 6,475 selectable
characters and zero extra dark ink versus geometry control. Parent verified private storage
creation, unchanged owner storage/source-copy/Downloads hashes, app exit 0 and closed port.
No task workers active. Evidence: p1-native/ under the same verification directory. Existing
MSI/ZIP remain unchanged. Full P1 and independent AutoCAD/target-machine acceptance open.

## Expanded native verification — 2026-12-03 (not all-clear)

Fresh seven-stage CI passed: 2,921 normal tests, zero failures, one ignored diagnostic
then explicitly passed by i18n. Package source manifest: all 782 build-input hashes match.
Native harness initial 48 assertions: 42 passed / 6 flagged, despite process exit 0.
Two pan expectations had the wrong sign; recorded view-center deltas correctly equal
-[123,45]. Harness corrected to use that contract and fail process exit on false acceptance;
no whole-harness rerun claimed. Four strict Model geometry comparisons remain different:
automatic dimension text midpoint recomputation (24 dimensions in HI-14770; 595 in HI-15604)
and DWG anonymous-block renaming. These are not a complete raw-data-preservation pass.
Native edit/undo/redo/save/reopen and model pixel stability passed. Both layouts in each
file were switched, inspected and plotted. Eight PDFs (six original Model/layout plots,
two fitted-copy Layout1 plots) independently parsed and rendered; contact sheet inspected.

OPEN: imported original layouts show border only; viewport centers are outside model extents.
Fitting disposable copies produces geometry, but HI-15604 fitted paper-space PDF visibly
contains oversized green/black annotation-like overlaps obscuring sheet bottoms. Root cause
not established. Paper-space visual acceptance FAILS pending isolated reproduction/fix;
PDF generation success alone does not close it. Next: minimize to an original synthetic
fixture and trace annotation/viewport scaling before changing production code.

Evidence: `dist/verification-real-dwg-2026-12-03/verification-summary.json`,
`native-acceptance.json`, `native-requests.jsonl`, `pdf-validation.json` and
`pdf-contact-sheet.png`. Originals unchanged by SHA-256. Native QA quit exit 0 and its
control port closed; no task-owned build/test remains. Local host: 16 GB / UHD 630;
AutoCAD/TrueView not found by installed-app discovery. Independent fidelity and actual
8 GB/HD 4600 acceptance remain unavailable, not passed. No production-code edits, commit,
push, install or preference reset performed in this verification pass.

## Operating boundaries

Finish one bounded gap through implementation, executed regression tests, parent verification
and review before moving to the next. Do not count metadata-only support as working behavior.
Preserve inherited uncommitted raster work. No commit, push, installation, preference reset or
change to user drawings is authorized by this tracker. Release artifacts built before a source
change do not contain that change until explicitly rebuilt.

## Windows artifact gate ACCEPTED — 2026-12-02

Owner-approved x64 static-CRT MSI/portable package and actual extracted-binary synthetic
acceptance passed (package/acceptance processes exited 0). Output:
`dist/release/2026-12-02-xclip/`; both 0.13.0 artifacts, SHA256SUMS, release notes and durable
acceptance logs/scripts/source manifest. Dirty source inputs unchanged during packaging;
HEAD is not the full build identity. Old release/installed app untouched; binaries unsigned,
no optional craft-fonts. Parent recomputed package hashes and matched extracted EXEs to ZIP.
14 general CLI invocations + 3 additional CLI invocations + 18 native requests passed,
including expected custom-DWG/inverted-save errors without destination changes, native normal
clip save/reopen, undo/re-save and exit 0 (no forced cleanup). Headless PNGs before/after DWG
reopen byte-identical and visually inspected; NOT a native-window screenshot/widget claim.
Source CI: all seven stages passed, 2,921 normal tests plus the explicit i18n report.
No active build/test worker. Licensed drawing folder and actual target-machine access remain
missing; no real-corpus/hardware pass. No commit/push/install/preference reset performed.

## Active ordered continuation — 2026-12-02

Owner authorized completing DWG unsupported-content safety, XCLIP persistence, then remaining
bounded dynamic-block/annotation/plotting gaps, followed by real-file and target-hardware acceptance.

1. SAFETY SUBSET ACCEPTED (not native preservation): removed the bridge's `drop_unwritable`
   deletion path. Parent observed both custom-entity and owned-custom-object rejection tests
   fail before the fix, then pass; supported metadata still round-trips twice (3 IO tests).
   Earlier 3 IO + 1 engine regressions passed. Independent review found no production blocker,
   but requested stronger validation-vs-panic, DXF payload/ownership and pathless-QSAVE assertions.
   Strengthened tests now PASS: 3 IO regressions plus 1 engine regression executing all 16
   entity/object × entry-point cases (SAVEAS default/version, DWT, explicit and pathless QSAVE,
   document.bytes, EXPORT file/bytes), checking native validation text rather than caught-panic
   errors and actual fallback payload/dictionary ownership rather than CLASS declarations.
   Earlier complete scoped DWG/IO/engine tests passed. Final seven-stage workspace CI PASSED
   on frozen corrected source: 2,906 tests passed, zero failures, one normal-stage report ignored.
   Logs: `cadcraft-dec02-dwg-reviewed-focused.log`, `cadcraft-dec02-dwg-ci.log` in Hermes scratch.
   Source-only acceptance; old MSI/ZIP do not include the fix.
   WBLOCK constructs a new drawing without all foreign objects; it is explicitly outside this
   safety subset, not covered by a blanket all-save-path claim. Formatting and initial scoped
   strict clippy passed before these test-only changes. Logs: Hermes scratch
   `cadcraft-dec02-dwg-{red,green,gates}.log` and `cadcraft-dec02-dwg-engine-{red,green}.log`.
   Native arbitrary custom-DWG preservation REMAINS OPEN: locked acadrust 0.6.6 cannot infer
   class-specific binary payloads from DXF tags. DWG-origin raw payload/class/handle context
   is not retained by the current DXF bridge. No private XRECORD workaround or compatibility
   claim. This safety subset is not completion of native preservation.
2. SOURCE SUBSET ACCEPTED — NORMAL XCLIP (2026-12-02): owner chose
   normal SPATIAL_FILTER DXF/DWG persistence and explicit rejection of inverted saves;
   inverted-file interoperability remains separate. Worker implemented the native graph,
   matrices/ownership, CLASS/reactors, ON/OFF/depth metadata and repeated-save/delete handling.
   Parent independently reran all original 13 IO regressions: PASS. Worker reported complete IO
   suite 404 passed and strict IO clippy/fmt passing; those precede the parent correction below.
   Parent source review found a real hostile-input bug: ASCII integer recovery silently repaired
   invalid group 71 to zero, disabling clipping. New regression observed RED for `garbage`, then
   original-token admission was extended to integer groups 70–73 (including fractional tokens).
   Parent also added engine-command acceptance for normal DXF/DWG/DWT save/reopen and inverted
   refusal through supported SAVEAS/version, pathless QSAVE, document.bytes and EXPORT paths,
   checking destination bytes, document/saved snapshot identity, dirty state and undo/re-save.
   Initial harness incorrectly offered DWT to EXPORT (unsupported); corrected the case matrix,
   retaining template coverage through real native save APIs, not changing EXPORT's contract.
   Corrected parent runs PASS: all 14 IO regressions + engine lifecycle test covering normal
   DXF/DWG/DWT save/reopen, 16 supported inverted-refusal cases and undo/re-save. Seven-stage
   workspace CI completed exit 0; parent checked all seven stages PASS (fmt, strict workspace
   clippy, tests, i18n, assets, layers, wasm). Summed log: 2,922 passing test results, zero
   failures, one report ignored in normal test stage and explicitly exercised by i18n.
   Parent source review and final verification complete; no independent-agent approval claimed.
   Scratch logs: `xclip-dec02-{integer-red,parent-corrected-focused,engine-lifecycle-final,parent-ci}.log`.
   Independent delegated review hit provider rate limits and produced no approval; parent owns
   review and final gates. No implementation/review worker is currently active.
   Limits: clipped output 2000+ only (R12/R14 refused), zero-origin XY native planes only,
   depth metadata not 3D clipping; filter extension graphs refused as potentially inverted.
   Legacy infallible `write_dxf -> String` remains unchecked; real apps use checked write hooks.
   No invented group 290/private xdata, independent AutoCAD-reader check, corpus/hardware pass,
   updated installer, commit or push is claimed.
3. PENDING: select and close independently testable dynamic-block, annotation and plotting gaps
   against current code; do not interpret one accepted subset as completion of those domains.
4. OWNER INPUT REQUIRED: licensed DWG/DXF corpus path and actual 8 GB / Intel HD 4600 machine
   access. Synthetic/development-host tests cannot close these gates.

Preserve inherited image/F7 changes. Parent owns builds and final CI; no commit/push/install or
preference reset. Prior CI and release acceptance remain historical, not verification of new edits.

## Bounded real-file CLI gate — 2026-12-03

Owner supplied Downloads files HI-14770.dwg and HI-15604 (1).dwg. Disposable copies tested
with the actual December 2 packaged CLI; original SHA-256 values unchanged. Initial opens
succeeded with 427 and 2,614 total model+paper entities respectively, zero reported skipped records.
All 26 subsequent CLI invocations exited 0: original PNG/PDF export, non-fixing audit,
DXF/DWG save/reopen/render and circle edit/undo/redo/save/reopen through both formats.
Both audits report zero errors. Compared inspection fields match (entity/type counts,
block names, layers, layout names and style inventories); added circle survives both saves.
Model-space PNGs before/after unedited roundtrip are byte-identical in both formats for
both files. Parent visually inspected both original renders. Evidence and outputs:
`dist/verification-real-dwg-2026-12-03/acceptance.json`.

This closes only these bounded real-file CLI checks. It does not prove initial import
fidelity against AutoCAD, every entity/property, paper-space plotting or physical-widget
behavior. Expected reference PDFs remain needed for independent visual comparison;
actual 8 GB / Intel HD 4600 acceptance still requires that machine. Other software gaps
remain open in `docs/gaps.md`. No implementation worker or build/test process is active.

## Accepted item — three-dropdown subset only

F7 labelled dropdowns for three existing numeric enums: linear units (DIMLUNIT), text
justification (DIMJUST), and fit policy (DIMATFIT).

- State: ACCEPTED as a bounded source feature and included in the new Windows artifacts.
  Parent executed all 7 real-widget regressions and final seven-stage CI: 2,905 tests passed,
  zero failures, one normal-stage translation report ignored. Independent review found the
  code-6 locale limitation; parent confirmed it, observed the clarified-label regression fail,
  then labelled it Windows desktop (decimal fallback), preserving integer 6.
- Updated x64 static-CRT MSI and portable ZIP built successfully. Actual extracted binaries
  passed 14 CLI invocations and 9 native requests (dialog open, screenshot, enum/style readback,
  normal exit 0). Parent inspected both unobscured native top-row screenshot and the harness
  screenshot showing all 3 enum controls and the fallback label. Hashes checked; QA exe bytes
  still match ZIP. Evidence/logs/scripts: `dist/release/2026-12-01-f7/acceptance/`.
- Final test-only capture adjustment was followed by another full CI pass. It did not change
  packaged production code. No source commit/push or MSI installation performed.
- QA caution: an earlier blind popup-dismiss click activated the update flow. That QA instance
  was closed; no updater/MSI process remained, QA exe still matched ZIP, and installed exe mtime
  predated the attempt. Final native run suppressed startup update checks using child-only blank
  CADCRAFT_CONFIG_DIR and APPDATA after reading config_dir_from; LOCALAPPDATA retained for token.
  No claim of complete eframe preference isolation is made.
- Scope: replace only these three numeric widgets with readable choices; keep exact integer
  command values, preserve unsupported stored values without edits on open, and retain the
  accepted picker controls below.
- Acceptance: actual widget choices -> exact JSON integer payload -> engine readback, all
  valid values, non-current style, reopening and unsupported-value preservation.
- Gates: observed RED/GREEN, all focused and full UI tests, fmt/clippy, then parent rerun,
  independent review and full CI/native verification. No new installer yet.

## Accepted item — picker subset only

F7 Dimension Style Manager missing picker controls.

- State: ACCEPTED as a bounded source feature (2026-12-01), not full F7 completion.
  Added 13 picker fields (4 colors, 4 built-in arrow names, 3 linetypes, 2 lineweights)
  plus text-fill mode. Parent executed all 5 focused widget regressions, then full
  seven-stage CI: 2,903 tests passed, zero failures, one normal-stage translation report
  ignored. Native rebuild succeeded. Independent follow-up review approved the corrected
  implementation with no blocking findings.
- Parent ran the rebuilt native app: 10 successful control requests, actual dialog open,
  unobscured screenshot inspection, command-level style readback and normal exit 0.
  Evidence: `dist/verification-f7-2026-12-01/`. Native screenshot verifies visible top rows;
  all picker mutations are covered by the real-widget harness rather than claimed as
  manually clicked native acceptance. Existing MSI/portable ZIP still predate this feature.
- Parent observed the custom-arrow regression fail for the intended reason, then restricted
  offered heads to implemented built-ins and added a visible limitation warning. Existing
  stored custom names are preserved. Tests now select supported built-ins/custom linetypes;
  a fifth widget regression covers custom-arrow exclusion and preservation.
- Corrected-source logs: `f7-parent-corrected-focused.log`, `f7-parent-corrected-ci.log`,
  `f7-parent-native-build.log` in Hermes scratch. These final runs supersede the initial
  pre-review CI pass. Source changes remain uncommitted and not shipped in a new installer.
- Limitations retained: flat scrollable manager, other numeric enum controls, unsupported
  custom-arrow rendering, and remaining dimension/annotation gaps. This closes only the
  picker-control subset; no product-wide parity score increased.
- Original verified gap: `managers.rs::dimstyle` built numeric/boolean fields and text-style
  choice only; color, arrow/block, linetype and lineweight pickers were absent.
- Scope: expose this set through the existing `dimstyle` command; no seven-tab redesign.
- Acceptance: real widget interaction, exact shared payload and engine style readback; preserve
  empty/inherited defaults and DXF lineweight units; reopen/custom-choice/accessibility tests.
- Gates: RED/GREEN, full UI crate tests, fmt/strict clippy, parent rerun/review, workspace CI and
  visual inspection of the new binary. Older release artifacts do not include these changes.

## Blocked item — not implemented

Dynamic-block Scale action consumer (part of F3).

- State: blocked at clean-room format-evidence gate; no source changes and no RED/GREEN run.
- Research worker reported conflicting interpretations of fixed-base/offset fields 1011 vs
  1012 between permissive ACadSharp and the existing unmodified acadrust dependency; no public
  authoritative corroboration resolved the pivot/dependent-base mapping. This is a reported
  evidence conflict, not a verified claim that either library is defective.
- Do not guess a pivot or treat self-authored fixtures as independent compatibility evidence.
- Verified gap: `ActionKind::Scale` has no data, `BLOCKSCALEACTION` yields no connections,
  and the evaluator has no Scale arm.
- Scope: a clean-room, documented fixed-base Scale action driven by a supported distance
  parameter; actual geometry, not a new authoring UI or inert BPARAMETER metadata.
- Evidence requirement: confirm public behavior and byte-format fields before implementing.
- Acceptance: selected geometry scales about a nonzero pivot; other geometry stays unchanged;
  repeated updates do not drift; malformed/zero-distance input does not panic or corrupt geometry;
  synthetic DXF write/reopen then property or grip edit produces correct geometry.
- Gates: observed RED then GREEN, full doc-crate tests, formatting and strict clippy;
  downstream UI check if public shapes change; parent rerun/review and final workspace CI.
- Explicit exclusions: Scale authoring UI, moving-base connections, other action kinds unless
  source evidence requires a narrowly scoped prerequisite. Report any limitation honestly.

## Subsequent sequence (not started)

1. Reconcile the next dynamic-block consumer/authoring gap against actual source before picking
   it; do not rebuild already-completed Point/Move, Rotation/Rotate, Visibility or Flip slices.
2. Annotation, layouts and plotting: choose a bounded actual missing behavior from `docs/gaps.md`
   and test the real command/UI/persisted output rather than its menu registration alone.
3. Real-file exchange: use an owner-provided licensed corpus and black-box AutoCAD comparisons.
   Synthetic fixtures alone cannot close this acceptance.
4. Large-drawing and physical-input checks on the actual 8 GB / Intel HD Graphics 4600 machine.
   Development-host tests cannot substitute for this gate.

## Preserved verified baseline

The 2026-12-01 inherited image implementation passed the full seven-stage CI before this
continuation. The extracted portable build passed 14 CLI invocations and 18 native control
requests, with actual image screenshot inspection and synthetic DWG save/reopen readback.
Artifacts/evidence: `dist/release/2026-12-01-8gb/`. The MSI is unsigned and has not been installed.
These results do not establish general customer-DWG fidelity or full production readiness.

No new composite percentage is assigned here. The historical professional-2D estimate is
approximately 34% from the 2026-11-30 assessment; it requires a separate scoped re-audit to update.
