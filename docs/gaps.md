# Where CADCraft falls short of AutoCAD

> **Last reviewed:** 2026-11-25 · **Last updated:** 2026-12-29 · **Change:** major (round 5 of the
> alpha-gate rotation, 3 real fixes, PLUS a skeptical independent re-audit of all 5 alpha-gate rows
> against `docs/roadmap.md`'s own exact criteria — the first genuinely conclusive status check
> after 5 rounds. **F3**: Block Authoring Palette gets a real Value Set editor for saved Linear/
> Rotation parameters (Minimum/Maximum/Increment/List), engine-complete, previously zero UI.
> **FF1**: exhaustive `new_handle()` grep across the whole engine crate found 4 more genuinely
> missing `detach_duplicated_native_dwg()` sites (EXPLODE/BURST, INSERT explode, REFEDIT ghost
> copies, AUDIT rehandle, COMPAREEXPORT) — 18 total sites fixed across 3 rounds now. **F14**: Plot
> Preview never resolved a plot style table at all (in Model OR a layout) and still ignored
> round 4's model-space page setup — fixed to mirror the real plotter. **The audit** (read-only,
> `docs/roadmap.md`'s own stale Oct-12 gate table corrected): precision input **now passes**
> (closed 2026-11-23, independently re-confirmed twice this campaign); plotting is **ambiguous —
> owner call** (every agent-closable item done; the sole remainder, OS-printer delivery, is
> permanently blocked by `unsafe_code = "forbid"`, not an hours problem); blocks and lossless DWG
> save **still fail** for real, named reasons (F3 needs a `BlockEdit` data-model restructure; FF1
> needs a cross-version encoder plus the owner-only FF5 corpus/AutoCAD-check dependency).
> `docs/roadmap.md`'s Alpha gate table and `ROADMAP.md`'s banner corrected with these findings —
> "Hours to pass" revised from the stale ≈95-150h to ≈60-100h + 2 owner decisions. See
> `plan/STATUS.md`'s 2026-12-29f entry for full detail; previous change: moderate (round 4 of
> the alpha-gate rotation, 3 real fixes + 2 independent "found nothing broken" confirmations:
> **F3** — AutoCAD's Visibility States ribbon control (seeing the canvas as each state would look
> while still authoring) had no CADCraft equivalent; new `bparameter.visibility.preview` (session-
> only, via the existing `hidden_objects`/ISOLATEOBJECTS mechanism, never persisted) plus a real
> Preview-state combo box in the Block Authoring Palette. **FF1** — a 14th rehandling site found by
> the same method round 3 used (reading actual duplication code paths): REFSET sweeping an
> ordinary drawing object into a block reference's working set, then REFCLOSE Save moving it
> permanently into the block definition under a brand-new handle, carried the object's native DWG
> payload forward unchanged — the identical silent-corruption shape as round 3's 12 sites, just one
> `detach_duplicated_native_dwg()` call short. **F14** — the real, structural gap behind 3 rounds
> of narrower fixes: model space had no page setup of its own at all (`Drawing` had no
> `model_page`) — the DXF reader actively discarded the `Model` LAYOUT object's own
> `AcDbPlotSettings` on read, PAGESETUP outright errored on it, and the Plot dialog's "Apply to
> Layout" button was hard-disabled for Model. Added `Drawing::model_page`, wired through DXF read/
> write, PAGESETUP (now accepts `layout: "Model"` or the current Model tab, with model-appropriate
> `plotArea` options including View), `pdf::page_for`, and the Plot dialog's now-working "Apply to
> Model" button. **Precision input** — a second, independent, different-method pass (live chained
> command sequences with exact-geometry assertions: Dynamic Input boxes through nested FROM+OSNAP-
> override, OFFSET-then-Fence-TRIM) found no engine defects, only 2 bugs in the test author's own
> setup (fixed) — strengthens confidence the row is solid rather than closing it. All 3 real fixes
> landed in disjoint files, zero merge conflicts, re-verified on the merged tree (`cargo fmt
> --check`/`clippy -D warnings` clean across `cadcraft-doc`/`-engine`/`-ui-egui`/`-dwg`/`-io`; full
> `cargo test` across all 5 crates, 0 failures). See `plan/STATUS.md`'s 2026-12-29e entry for full
> detail; previous change: moderate (round 3 of
> the alpha-gate rotation, 3 real fixes + 1 honest exhaustion disclosure: **F3** — closed a real
> documented-but-unimplemented gap: `ActionKind::Array`'s own doc comment names "the connected
> Point or XY parameter", but only the XY pairing (`author_xy_array`) was ever implemented —
> pairing a Point parameter with an Array action was silently rejected at BSAVE. New
> `author_point_array` closes it (both displacement connections name the same Point node, the
> generic reader already handles it). **FF1** — a genuinely important correctness fix found by
> reading the duplication code paths rather than more variant enumeration: every command that
> clones an entity under a NEW handle (COPY, ROTATE/SCALE/MIRROR-with-copy, ARRAY, BLOCK/WBLOCK,
> XREF BIND, INSERT-from-file, BREAKLINE's import, clipboard paste, grip-stretch copies — 12 call
> sites) carried the original's opaque native DWG payload (with its handle-coded back references)
> onto the duplicate verbatim; a DWG save would have silently reattached those bytes under a
> DIFFERENT record's identity — not data loss but active, undetected corruption. New
> `Entity::detach_duplicated_native_dwg()`, called at every rehandling site; a native-less
> duplicate now hits the existing loud DWG-save rejection instead. **F14** — `PlotStyle::end`/
> `join`/`fill` (Line End/Join/Fill Style) were engine-complete and already honoured by
> `cadcraft_render::pen` when plotting, but the Plot Style Table Editor dialog never rendered them
> — 3 new ComboBox columns close the UI gap. **Precision input** — after a careful fresh
> investigation (every "not available yet" grep hit read in context, dynamic-input click/Tab
> editability re-verified, object-snap tracking combinations re-checked, FROM/M2P/TK edge cases
> live-tested), found NO further genuine gap — honestly disclosed as likely near its agent-
> discoverable ceiling via this search pattern, no code changed for that row this round. All 3
> real fixes landed in disjoint files, zero merge conflicts, re-verified on the merged tree
> (`cargo fmt --check`/`clippy -D warnings` clean across `cadcraft-doc`/`-engine`/`-ui-egui`/
> `-dwg`/`-io`; full `cargo test` across all 5 crates, 0 failures). See `plan/STATUS.md`'s
> 2026-12-29d entry for full detail; previous change: moderate (round 2 of
> the alpha-gate rotation, 4 more parallel sprints: **F3** — the pivot-connection combo box (last
> round) now also has a canvas grip: a saved Rotate/Scale action's moving pivot shows as a
> distinct hexagon marker at the connected parameter's live point; a free drag is deliberately not
> offered (a dependent pivot has no position of its own), clicking cycles the connection through
> the block's parameters instead, same safe commit the combo box makes. **U1/U3/U4/F1** —
> ARRAYEDIT's own "Key point" option (editing an *already-built* array's base, distinct from
> ARRAYRECT/ARRAYPOLAR's creation-time version closed last round) now snaps to the array's own
> source-block key points, correctly mapped through the array's placement transform; REPlace's own
> Key point reuses the creation-time path directly (its objects are ordinary drawing handles).
> **FF1** — a real cross-collection handle-collision hardening: `capture_native` keyed entities and
> objects in one flat map by handle alone, so a hostile/corrupted file with a colliding handle
> across the two collections would let one record's bytes silently clobber another's map slot and
> then get reattached under the WRONG record's identity on the next save (corruption, not just
> loss) — every colliding record is now dropped instead of mixed. **F14** — PUBLISH gained
> AutoCAD's own "Multi-sheet File" Publish Option: every chosen sheet as one combined PDF instead
> of one file per sheet, reusing `plot`'s existing `layouts` combining, now exposed as a Publish
> dialog checkbox. All 4 landed in disjoint files, zero merge conflicts, re-verified on the merged
> tree (`cargo fmt --check`/`clippy -D warnings` clean across `cadcraft-doc`/`-engine`/`-ui-egui`/
> `-dwg`/`-io`; full `cargo test` across all 5 crates, 0 failures). See `plan/STATUS.md`'s
> 2026-12-29c entry for full detail. Alpha gate still not fully closed — real remaining scope in
> each row persists (F3: no reconnect-to-Fixed-then-back canvas gesture beyond cycling; FF1: no
> further unmodeled native-content case was found after a systematic enumeration — that sub-item
> may be near its practical ceiling; F14: shaded-viewport plotting still blocked on Phase 3);
> previous change: moderate (4 parallel
> alpha-gate sprints, each closing one of the remaining Phase 1 rows for real: **F3** — a saved
> Rotate/Scale action's base-point "connection" (dependent/moving-pivot pairing with another
> parameter, engine-complete but JSON-only since an earlier session) now has a real Actions-tab
> combo box in the Block Authoring Palette. **U1/U3/U4/F1** — ARRAYRECT/ARRAYPOLAR's "Key point"
> base-point option was a declared-but-stubbed keyword ("Key points are not available yet"); now a
> real point-identity-restricted key-point search (Endpoint/Midpoint/Center/Geometric
> Center/Node/Quadrant/Insertion of the array's own source objects only) backs it, rejecting an
> off-object pick instead of silently accepting it. **FF1** — `CSACDOCUMENTOPTIONS`
> (`ClassObjectData::CsacDocumentOptions`) was a still-unmodeled native-content case in the same
> family as the already-fixed `LayoutPrintConfig`/`Format`; now captured/reattached/version-locked
> the same way. **F14** — a layout's SVG plot (`plot`/`exportpdf{output:"svg"}`) silently used
> screen-export semantics (no plot-style table, no lineweights, kept "do not plot" layers) while
> the identical layout plotted to PDF/PNG already applied them correctly; SVG now matches. All 4
> landed in disjoint files, zero merge conflicts, independently diff-reviewed and re-verified on
> the merged tree (`cargo fmt --check`/`clippy -D warnings` clean across `cadcraft-doc`/`-engine`/
> `-ui-egui`/`-dwg`/`-io`; full `cargo test` across all 5 crates, 0 failures). See
> `plan/STATUS.md`'s 2026-12-29 entry for full detail. None of the 4 alpha-gate workflows are
> fully closed yet — each still has real remaining scope disclosed by its own subagent (F3: no
> draggable canvas grip for the pivot, Scale's variant untested by name; precision input:
> ARRAYEDIT's own Key-point option for an *existing* array remains stubbed; FF1: re-encoding a
> payload across DWG versions remains out of scope, no licensed real-file corpus proof yet; F14:
> shaded-viewport plotting stays blocked on the still-absent Phase 3 3D renderer); previous change:
> moderate (Sprint34:
> Phase 3 grew its 5th solid primitive — CONE/frustum, real AutoCAD geometry, same clean-room DXF
> convention as the other 4 — and UCS-aware placement (axis-aligned current UCS honoured, a
> tilted one cleanly refused) now covers all of box/cylinder/sphere/wedge uniformly. See
> `plan/STATUS.md`'s Sprint34 entry for full detail; previous change: moderate (Sprint33:
> Phase 3 grew its 4th solid primitive — WEDGE, AutoCAD's own real taper geometry, same clean-room
> DXF convention as Box3d/Cylinder3d/Sphere3d — and BOX now honours the session's current UCS when
> it's axis-aligned (World or a 90°-rotation/axis-flip of it), cleanly refusing a genuinely tilted
> UCS rather than faking rotated geometry `Box3d` can't represent. See `plan/STATUS.md`'s Sprint33
> entry for full detail; previous change: moderate (Sprint32:
> Phase 3's UCS now persists through real DXF and DWG save/reopen (the current UCS as
> `$UCSNAME`/`$UCSORG`/`$UCSXDIR`/`$UCSYDIR` header variables, the named table through DXF's real
> `UCS` symbol table, which already existed in the writer/reader and just needed engine-side
> wiring) — closes Sprint30's own disclosed gap. Also proved (zero bugs, zero code changes
> needed) that the existing 2D canvas already renders Box3d/Cylinder3d/Sphere3d/BoxUnion
> footprints correctly through its generic `prims()` fallback. See `plan/STATUS.md`'s Sprint32
> entry for full detail; previous change: moderate (Sprint31:
> Phase 3 grew its 2nd/3rd solid primitives — CYLINDER and SPHERE, following Box3d's exact
> pattern (DXF round trip as a real CIRCLE + CADCRAFT xdata, never fabricated ACIS) — and real
> exact SUBTRACT/INTERSECT for axis-aligned boxes (6-slab box-difference for SUBTRACT, pairwise
> AABB distribution for INTERSECT, both wired into the existing union/intersect/subtract commands,
> no new command ids). Cylinder/sphere don't yet participate in boolean ops (disclosed). See
> `plan/STATUS.md`'s Sprint31 entry for full detail; Phase 3 remains a small single-digit % of its
> full scope; previous change: moderate (Sprint30:
> F14's system-printer item landed — real OS printer names now enumerate (read-only, no unsafe
> code) into the Plot/Page Setup device list, closing F14's one remaining non-3D-blocked item
> (actual OS print-spooler delivery still needs unsafe Win32/CUPS FFI this repo forbids, disclosed
> not attempted); and Phase 3 (3D kernel) has its **first real slice**: UCS (session-only),
> Box3d (axis-aligned solid primitive, real DXF/DWG round trip via the REGION-style clean-room
> 3DFACE+xdata convention) and box UNION (exact AABB CSG). See `plan/STATUS.md`'s Sprint30 entry
> for full detail; Phase 3 remains almost entirely open (2% → low single digits); previous change:
> minor (Phase 1 round 3:
> FF1 now preserves `LayoutPrintConfig`/`Format` native DWG bytes, not just `Unknown` records, a
> real DWG→DXF→DWG silent-content-loss case closed; every selection-based command's own "Select
> objects:" prompt now honours Shift+click-to-deselect, not just TRIM/EXTEND's Shift-swap; F14's
> PLOTSTAMP now draws identically on PNG/SVG, not PDF only. See `plan/STATUS.md`'s Sprint29 entry
> for full detail; F3/FF1/U1,U3,U4,F1/F14 and the alpha gate are still not fully closed); previous
> change: minor (F3: real
> canvas-click proof added for the last 4 unproven parameter/action shapes — Polar, Alignment,
> Lookup (parameter + its paired Lookup action) and Visibility — `egui_kittest` multi-frame tests
> drive real `PointerMoved`/`PointerButton` events through the full app, same as Point/Linear/
> Rotation/Flip/BasePoint/XY before them; zero bugs found, the generic canvas-click path already
> carried all 10 parameter types end to end. This closes the "still unproven by a canvas-click
> test" checklist item for every BPARAMETER/BACTIONTOOL type; F3's other disclosed scope — the
> Lookup action row editor/Visibility states editor/Array action's own bounded limitations — is
> unchanged, and F3/the alpha gate are still not closed); previous change: minor (F14: PLOT
> gained a plot stamp — `plotStamp: {on, drawingName?, layout?, device?, paperSize?, scale?,
> corner?, height?}` draws a small line of identifying text in a sheet corner, independent of
> model/paper scale, using CADCraft's own single-stroke font (no TrueType dependency); the Plot
> dialog's own "Plot stamp on" checkbox and field/corner/height controls build the same option;
> PDF only for now (PNG/SVG don't carry it yet); engine + UI + real-plotted-bytes tests prove it;
> F14 itself is not closed — system printers/plotter drivers and shaded-viewport plotting remain
> open); previous change: minor (F14: PLOT's
> "What to plot" gained the View plot area — `plotArea: "view"` resolves a named model-space view
> into the same window Extents/Display/Limits/Window already use, with the Plot dialog's own combo
> listing the drawing's model-space named views; paper-space views of the same name are excluded;
> engine + UI dialog-interaction tests prove it against real plotted bytes; F14 itself is not
> closed — system printers/plotter drivers and shaded-viewport plotting remain open);
> previous change: minor (FF9 closed: its
> `.pc3` plotter-configuration half turned out to already be fully implemented, clean-room, since
> the initial import — `cadcraft_doc::PlotterConfig`/PLOTTERMANAGER/PAGESETUP's `device` reference,
> found by reading the real Page Setup/Plot code before assuming the row's stale wording; added the
> DXF/DWG round-trip and hostile-input tests that were missing, no other code change needed; its
> other half, linetype SHAPE elements drawing their real SHX glyph, landed in the prior session);
> previous change: minor (F21: re-audited —
> boundary-touch/proper-crossing region booleans were already real from a prior commit, not a stale
> gap; added vertex-touch, self-intersecting-input and zero-area-sliver hostile tests, doc corrected); limitations re-verified against current source — the 200,000-record truncation cap already reports a real user-facing note, landed before this session by `86420400`; a SAVEAS to a different DWG version already rejects the save loudly instead of silently dropping native bytes, by `acadrust`'s own writer-side validation — neither code change nor doc rewrite was needed beyond correcting this row's stale wording; two new regressions prove both through the real `cadcraft_io::write_with`/`read` path; F3: Rotate/Scale base-point connection "dependent"/moving-pivot modes implemented and tested — additive `ActionKind::Rotate`/`Scale.base_connection: Option<i32>`, `apply.rs::resolved_base` re-derivation, `BACTIONTOOL` `baseConnection` JSON field, 5 new tests, zero regressions; no canvas affordance yet)); previous change: moderate (F3: Stretch-frame canvas editing and action-selection add/remove on the BEDIT canvas landed; base-point modes/moving-pivot connection edits deliberately deferred as a data-model change too large for this session); previous change: moderate (F3: Lookup parameter/action authoring landed, avoiding the 2026-11-27c `BlockEdit` model wall by carrying the input parameter on the action; first slice of a draggable Block Editor canvas UI landed — Linear/Rotation/Point/Flip parameter grips on the BEDIT canvas, dragging edits the saved parameter through the existing engine command); previous change: moderate (F3: interactive XY parameter placement — canvas two-point factory paired with the existing XY+Move authoring — landed; F2: REFCLOSE Save now folds ATTSYNC into itself, reconciling every *other* reference's attributes, and REFEDIT offers every nesting level when a pick lands on a reference nested inside another; both remain open rows); previous change: moderate (F3 interactive Scale, saved-action selection/current-base editing and shared point-order safety verified; F3 remains open; prior saved-parameter value-set slice `226f6819` now recorded); previous change: moderate (P1-004 bounded clipping/native acceptance complete; whole P1 and reference/hardware gates remain open); previous change: moderate (F7 dimension-style picker subset accepted with parent CI/native checks; native raster pixel rendering and packaged smoke checks also passed; target-machine acceptance pending); previous change: moderate (Top-10 #4 /
> F3 narrowed: BPARAMETER/BACTIONTOOL author one Linear parameter + one paired Stretch action per
> block — DXF `ACAD_ENHANCEDBLOCK`/`ACAD_EVALUATION_GRAPH` data, proved by a real byte round trip
> and a working stretch grip afterwards; the rest of F3 (other parameter/action types, a real
> Block Editor authoring UI) remains open; previously: F4 closed: re-verified against actual source that both sub-items — autosave's DXF-vs-DWG format and a RECOVER mode separate from OPEN — were already landed by earlier commits (`11e0107d`, `fb756b06`); row removed, hostile/corrupt-input unit tests added to `io/src/recovery.rs` that were missing at the crate level; previously: Row 1/precision input closed: re-audit against actual source found most of it already landed — stale docs, not stale code — with one genuine gap, `'CAL` not answering the prompt it interrupted, now fixed; F5 (rectangular array count grips) and FF3 (command-line `-SAVEAS` prompt) also landed this session; previously: F20 narrowed: autosave interval, default save version and time-sensitive right-click already real in Options, stale row corrected; previously: S4/P1 narrowed: browser plot's "raw PDF bytes" issue, #134, checked and found already fixed; previously: FF4 narrowed: Johab/DOS code pages already round-trip on save, proved by a test, stale row corrected; previously: F1 narrowed: colour books on -LAYER/-ATTEDIT Color now resolve real colours through an originally-named swatch library; previously: U12 narrowed: named UI Workspaces; previously real block/text/table contextual Ribbon tabs; previously customizable Quick Access Toolbar and local document/command Info Bar; S3 corrected: 1 open PR (gh api paginated count, 2026-11-20); U12 narrowed: Manage, Output and Express Tools ribbon tabs now have real panels; previously: F7 narrowed: DIMALTTD/DIMALTTZ format the alternate units' own tolerance, landed; previously: F16 removed: GROUPDISPLAYMODE system variable (bounding box and/or single centroid grip replacing per-member grips on a whole, selectable group selection, matching AutoCAD's 0/1/2) and the Object Grouping dialog (list, New/Rename/Describe, toggle Selectable, Add/Remove Selected, Delete, driving the existing GROUP/GROUPEDIT/UNGROUP commands) landed, closing the row; previously: F13 narrowed: the Hatch and Gradient dialog's Preview button landed, hiding the dialog and really committing the hatch — any key or click undoes it and brings the dialog back, like AutoCAD; previously: U12 narrowed further: the Ribbon's Insert, Annotate, Parametric and View tabs now have real pane... [truncated]

> **2026-12-18 continuation update:** A previously saved, canonical two-column Lookup
> action can now have its rows, unmatched label and action name edited in the Block Editor
> without rebuilding graph nodes or handles; malformed/opaque native layouts refuse the edit.
> Plot Preview now has fit/zoom/pan controls (including wheel zoom), with bounded PNG decoding.
> The older implementation note below describes the earlier pending-only Lookup editor; it is
> not the current limit. F3/F14 and the alpha gate remain open; no parity percentage was raised.

> **2026-12-18 implementation update:** F3 Lookup table rows/name/unmatched and Visibility
> states/controlled-handle toggles now have Block Authoring Palette editors; Alignment has a
> bounded LINE/LWPOLYLINE snap grip; Array regenerates a 2D grid across separate X/Y edits;
> multiple parameter/action pairs persist across BSAVEs in one BEDIT session. F14 Plot gained
> a style-table Edit button (opens STYLESMANAGER) and an explicitly disabled 3D shaded-viewport
> option. These are bounded slices, not closure of F3/F14 or the alpha gate; details below.

Every known shortfall, one row each, ranked within each section by user impact. This is the work
list: agents pick from here (top of a section first), and remove or update a row in the same PR
that closes it. Numbers and weights live in [target-app-parity.md](target-app-parity.md); hours
are Opus 5.5 agent-hours, calibrated as explained there. "Est." means a judgement from the cited
evidence. Rows marked **[alpha blocker]** are what fails the [alpha gate](roadmap.md#alpha-gate);
do them first.

## Phase plan to full (100%) parity — owner-set 2026-12-07

Owner's target is every metric in [target-app-parity.md](target-app-parity.md) at 100%, not just
the 2D-relevant rows — 3D, ecosystem, localization and AI are no longer deferred. The full
phase-by-phase order (with hour estimates and which rows each phase closes) lives in
`plan/execution-plan.md` (gitignored, local-only — `AGENTS.md`'s "start every session here" file).
Summary:

1. **Close the alpha gate** (≈95–150 h): F3 remainder (Alignment/Lookup parameters, remaining
   actions, a real draggable Block Editor canvas UI), FF1 remainder, precision input (U1/U3/U4/
   F1), F14 remainder (Plot dialog/Preview/PUBLISH).
2. **2D full depth / beta** (≈600–930 h cumulative): exact ellipse/ellipse and spline
   intersection, annotation depth (F8–F11), file-format depth (FF7–FF11, FF14), UI/UX leftovers
   (U5–U7, U12–U13), hatch/attrs/arrays (F5, F17), ecosystem part 1 (E1, E3, E5), full command
   smoke sweep (S5), DWG/DXF beta bar, precision input at full AutoCAD level.
3. **3D kernel and modelling** (≈300–450 h): UCS/navigation, solids/booleans, surfaces/meshes,
   sectioning, visual styles/rendering. Largest single remaining gap (2% depth today).
4. **Ecosystem and automation full depth** (≈100–170 h): Visual LISP/DCL/reactors, a
   .NET/ObjectARX-equivalent API, CUI customization UI, APPLOAD, Express Tools.
5. **Localization full catalog** (≈60–100 h + owner-dependent native-speaker review): the
   remaining 6 of AutoCAD for Mac's 8 shipped languages.
6. **AI features** (≈40–80 h): Assistant/Smart Blocks/Markup Assist equivalents on openly
   licensed local models.
7. **File-format and stability 100%, then owner-dependent verification**: custom-class DWG
   entities *without same-version native bytes* (readable DWG-origin unknown classes already
   retain bytes). New DXF-origin classes still need an encoder (unrelated to version). **Cross-
   version re-encoding of an unknown custom class's raw bytes is not an encoder CADCraft is
   missing — it is architecturally impossible to build safely at all, clean-room or not**
   (2026-12-29g finding, `plan/ff1-cross-version-encoder-finding.md`): `acadrust`'s own writer
   accepts a custom class's raw bytes only at the exact source version (`dwg_writer.rs`'s
   `validate_unknown_records`); re-encoding them for a different version would require knowing
   the class's actual bit layout, which is exactly the undisclosed proprietary knowledge the
   clean-room rule forbids acquiring — this is not a gap an encoder closes, it is a permanent
   boundary. Real AutoCAD doesn't solve this generically either: Autodesk's own ObjectARX guide
   documents that AutoCAD dumps a proxy's raw bytes back out "as it was read in" even across a
   version change, and names the resulting corruption risk by example (`AcDbDictionaryWithDefault`
   losing a data member); Autodesk's own support docs confirm SaveAs-to-older-version instead
   converts custom objects to lossy proxy objects with a warning dialog ("These objects cannot be
   saved to a previous version"), not a real re-encode. CADCraft's current hard refuse is safer
   than AutoCAD's own silent-after-a-dismissible-dialog degrade; the open question is a UX one for
   the owner (add an explicit-consent "drop these N objects and continue" option mirroring
   AutoCAD's dialog, or keep refusing permanently) — not an hours-of-engineering gap, and the
   alpha-gate's "without loss" wording for this one case may be a stricter bar than AutoCAD itself
   clears, worth the owner revisiting.
   R12 binary, remaining exchange formats; full stability gate; then the real licensed
   DWG/DXF corpus + AutoCAD black-box check (FF5) and real target-hardware acceptance — these two
   need the owner, not just agent hours, and can't be marked done without the owner's evidence.
8. **1.0 polish and release**: preferences/workspaces, accessibility, signed packages per
   platform, docs, final full `cargo xtask ci` + packaged acceptance pass.

This supersedes `plan/2d-full-parity-plan.md`'s 2D-only scope (that file's content is absorbed
into phases 1–2 above). Pick the top open item in the CURRENT phase before moving to a later
phase's easier item.

### A narrower goal: "2D production parity" (set 2026-12-12)

The user's immediate, narrower target is phases **1–2 only** — exact AutoCAD 2D drafting/
annotation/layout/plotting/DWG-exchange parity, so CADCraft is usable for real 2D production
drafting. Phases 3–6 (3D kernel, ecosystem/AutoLISP depth, localization, AI features) don't block
this goal and are explicitly **deferred**, not abandoned — the owner's phase 1-8 order above still
applies when/if the broader 100% target is resumed.

This maps directly onto `target-app-parity.md`'s **mainstream practitioner** calibration (the
audience number already scoped to exactly this: draw/modify/dimension/blocks/layers/plot/exchange,
excluding 3D/AutoLISP/cloud/Sheet-Set/hardware/localization) — re-audited 2026-12-12 at **≈36%**,
≈440–690 agent-hours remaining to ~95% (≈70% parallelises across 4–6 agents → ≈115–180 h elapsed).
Breakdown by what's left, cheapest/most-blocking first:

1. **Finish closing the alpha gate** (≈8–20 h left): the rest of the draggable Block Editor
   canvas UI — new-parameter authoring and the rest of action editing (selection, Stretch
   frames); every parameter kind, Rotate/Scale's own base-point grip, and now multiple
   parameter/action pairs per block (author via BEDIT/BSAVE/BCLOSE, then BEDIT the same block
   again for the next pair) all landed 2026-12-12; F14's remaining Plot dialog depth beyond
   Scale/Preview/PUBLISH; TRIM/EXTEND standard-mode options not yet covered by the Shift-swap
   landed 2026-12-12 (OFFSET Erase/Layer/Multiple and ROTATE Reference's command-line keywords,
   plus the JSON-form `erase`/`layer`/`reference` params, landed 2026-12-15 with cmdline-driven
   prompt-machine tests, DXF round-trip and hostile-input coverage).
2. **Exact 2D geometry** (≈55–90 h, correctness-critical, each needs its own dedicated session per
   `docs/gaps.md`'s Top-10 #3 entry): ellipse∩ellipse and ellipse∩spline/spline∩spline exact
   intersection (currently tessellated chord approximations); ellipse/spline OFFSET as a real
   curve, not a tessellated polyline. Line∩ellipse is already exact (closed 2026-11-24).
3. **Annotation depth** (≈45–70 h): MTEXT in-place editing + FIELD; MLEADER collection block model +
   `blockAttribs` key/value UI; table formulas as real FIELD objects. (DimStyle's 7-tab layout —
   Lines, Symbols and Arrows, Text, Fit, Primary Units, Alternate Units, Tolerances, matching
   AutoCAD's real dialog — landed 2026-12-14, verified with 7 widget tests incl. a dedicated
   `seven_tabs_render_and_switching_shows_only_that_tabs_fields` test and a native screenshot; all
   13 colour/block/linetype/lineweight pickers were already landed 2026-12-01, per the F7 row
   below; the Geometric Tolerance dialog and LEADER/QLEADER GD&T annotation also landed 2026-12-14
   — see F8, re-verified the same day.)
4. **Hatch, arrays, attributes depth** (≈18–25 h): ARRAYPATH associativity landed 2026-12-14
   (`cmd/array/path.rs`, same associative-array block scheme as ARRAYRECT/ARRAYPOLAR — see F13);
   pattern-library breadth grew from 23 to 41 (still short of AutoCAD's ~85, ours stays original —
   see F13); ARRAYEDIT item deletion/key-point editing landed 2026-12-14
   (array grip editing itself landed 2026-12-12), and MPOLYGON creation/edit (a real
   `mpolygon`/`mpolygonedit` command pair, not just DXF-import-as-Hatch) landed the same day.
5. **File-exchange depth for 2D files specifically** (≈100–160 h + owner): newly-authored
   DXF custom-class entities and DWG version conversion when no matching native bytes exist
   (the unmodified acadrust writer requires same-version raw bytes; readable DWG-origin unknown
   classes already keep them through `crates/dwg/src/lib.rs::capture_native`/`apply_native` and
   `crates/io/src/dwg_native.rs`; `dwg_rejects_unsupported_custom_entities_without_mutating_drawing`
   proves a DXF-origin class fails safely instead of disappearing). A real licensed DWG/DXF
   corpus and AutoCAD black-box comparison still need the owner's files/acceptance; without a
   valid custom-class DWG fixture, byte-identical round-tripping is not independently proven.
   Also SHX font metrics wired into real text rendering (the reader already exists, unwired),
   multileader DWG overrides, pre-R13/PDF import exchange paths.
6. **UI/UX and stability polish for daily 2D use** (≈45–70 h): `.dxf`-from-Finder open (#158),
   named profile import/export, a full command smoke-test sweep (S5), remaining precision-input
   discoverability gaps (no context menus, rejected selection keywords W/C/F/WP/CP).

**Time estimate, plainly**: ≈440–690 agent-hours of actual implementation+verification work,
≈115–180 h of that elapsed if several bounded slices run in parallel per session (this file's own
history shows 1–4 slices landing per session, each needing its own fmt/clippy/full-test/merge
gate — not a number than can be rushed without the gate, since a skipped gate is exactly how past
sessions caught real regressions). At the pace of real sessions logged in `plan/STATUS.md` to
date, that is realistically **several weeks to a few months of active session time**, not a fixed
calendar date — there is no shortcut around running the actual gate on every slice. Items 2 and 5
are the ones most likely to blow past their estimate (correctness-risk and owner-dependency
respectively); everything else is bounded, incremental, and safe to parallelize.


## F13 active update — 2026-12-07c (HATCHEDIT recreates region boundaries)

`-HATCHEDIT`/`HATCHEDIT`'s `recreate: "region"` previously refused outright ("region boundaries
are not available yet; use \"polyline\""), even though `REGION`-from-a-closed-loop already
existed elsewhere in the engine (`cmd/hatch.rs::run_region` uses `cadcraft_doc::Region::from_loop`
for the standalone REGION command). `recreate` now carries a real `RecreateKind` (Polyline |
Region) instead of a bare bool; recreating as Region builds a real `EntityKind::Region` per
boundary loop via the same `Region::from_loop`, and `associate: true` links the hatch to it the
same way the existing Polyline path already did. `crates/engine/tests/it/hatch_options.rs`'s
`hatchedit_refuses_unknown_patterns_and_region_boundaries` renamed to
`..._and_recreates_region_boundaries`, now proving a real REGION object is created and linked
(previously only asserted the call errored); an unrelated-value refusal case (`"triangle"`) added
to keep that coverage. Verified: `cargo test -p cadcraft-engine --test it hatch` (45/45),
`cargo fmt --check` clean, `cargo clippy -p cadcraft-engine --all-targets -- -D warnings` clean,
full `cargo test -p cadcraft-doc -p cadcraft-engine` (0 failures across every suite) and
`cargo test -p cadcraft-cli --tests` (21/21) run independently green. The combined
`cargo xtask ci`'s single `cargo test --workspace --lib --bins --tests` step hit a persistent
`LNK1104` (\"cannot open file\") linking `cadcraft-cli`'s own `it` test binary on this host this
session, reproduced across 3 retries and a `cargo clean -p cadcraft-cli` — a Windows linker/AV
file-lock environment issue unrelated to this change (proved by every affected crate's tests
passing when run individually, including `cadcraft-cli`'s own suite). Full `cargo xtask ci`
(fmt/clippy/i18n/assets/layers/wasm stages) still needs a clean rerun once that clears.

## Phase 1 (alpha gate) update — 2026-12-08b (4 parallel agents: F3 Alignment, FF1 native-content preservation, U4 array grip editing, F14 PUBLISH dialog)

Owner's machine powered off mid-session (subagents in flight); recovered the complete,
uncommitted Polar canvas-placement slice (see entry below) and verified/committed it first, then
dispatched 4 fresh parallel subagents into separate `git worktree`s (own branch + own
`CARGO_TARGET_DIR` each) across Phase 1's remaining disjoint areas. Two of the four hit a
transient Anthropic API rate-limit mid-build (not a code defect) after already writing real,
mostly-complete diffs; each was re-dispatched as a narrow "finish verifying, don't redesign" task
rather than redone from scratch. Every slice was independently re-verified by the parent (fresh
`cargo fmt --check`/`clippy -D warnings`/full crate test runs in the parent's own session, not
taken on any subagent's self-report) before merging and pushing:

1. **F3: Alignment parameter authoring** (`crates/doc/src/dynblock/author.rs`'s `AlignmentParam`/
   `alignment_object`/`author_alignment`, `crates/engine/src/blockedit.rs`'s `PendingParam::Alignment`,
   `crates/engine/src/cmd/blocks/bparam.rs`'s `bparameter.alignment` + `AlignmentParameterM`
   interactive two-point factory). Matches real AutoCAD's shape: no Properties-palette entry, no
   paired action (same "parameter with no action" pattern as Visibility). 3 new doc-crate tests.
   Real grip display/drag and geometry-snap alignment behaviour remain unimplemented (reader-only
   shape so far) — a future increment, documented in the new code's own doc comments.
2. **FF1: unsupported-DWG-content preservation** (`crates/io/src/dwg_native.rs` new; `ForeignObject`
   gained a `native_dwg: Option<...>` field capturing/reattaching opaque native DWG bytes for object
   classes CADCraft doesn't model, matched by handle + exact DWG version string). New hostile-input
   regression (`malformed_native_payload_does_not_panic`): garbage bytes, an out-of-range handle and
   an empty payload all return `Err`, never panic, via the existing `catch_unwind` guard in
   `convert()`. Known, disclosed limitations (not regressions): a SAVEAS to a different DWG version or
   a handle renumbering silently drops the preserved native bytes with no user-facing note; a
   `MAX_NATIVE` cap (200,000) silently truncates further records past that count, unlike the existing
   skipped-records notification path elsewhere in the codebase — both are candidates for a future
   follow-up, not fixed this slice.
3. **U4 (part of Phase 1 item 3, precision input): array grip editing** (`crates/engine/src/cmd/
   array.rs`'s `RectM::grip_pick`/`PolarM::grip_pick`, `array/grip.rs`'s newly-`pub(super)` helpers),
   replacing ARRAYRECT/ARRAYPOLAR's "Select grip to edit array" prompt-stage stub: dragging the
   Cols/Rows count grips or the Items/Angle-Between grips on a finished array now actually changes
   the array, via the same `rounded_count`/`stepped_items`/`fill_from_between` math the rest of the
   array machinery already used. 3 new tests including a hostile NaN/Inf/huge-value regression.
4. **F14: PUBLISH dialog** (`crates/ui-egui/src/managers.rs`'s `publish_dialog`/`publish_sheets`/
   `PublishState`): a real dialog listing every sheet (Model + layouts in tab order) with checkboxes,
   Select All/Clear All, wired to the engine's already-existing `publish` command (`{path, layouts}`).
   The engine-side PUBLISH command itself already existed (`crates/engine/src/cmd/exchange.rs`) —
   only the UI was missing. 5 new tests. Plot dialog full depth, Plot Preview polish and
   plotter-device depth beyond CTB/STB (already landed) remain open.

**A real integration break found only by the parent's own merge verification, not by any single
subagent** (each slice passed its own isolated gate in its own worktree): F3's Alignment slice and
FF1's `native_dwg` field both touched `crates/doc/src/dynblock/author.rs` in different regions: git's
textual auto-merge combined them with no conflict markers, but the combination was semantically
incomplete — `alignment_object()`'s `ForeignObject { .. }` literal predated FF1's new required field,
so the merged tree failed to compile (`E0063: missing field \`native_dwg\``) even though every
individual branch built clean alone. Fixed with one line (`native_dwg: None`, matching every other
call site's default) after grepping the whole tree for any other missed `ForeignObject` literal.
**Lesson for `parallel-codebase-delegation`**: a clean, no-conflict-marker git merge across
disjoint-looking regions of a shared file is not proof the combined tree compiles — always rerun the
full gate on the actual merged HEAD, not just each branch's own isolated pass, before pushing.

All 4 slices plus the one-line integration fix verified together on the final merged tree: fresh
`cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p cadcraft-dwg -p cadcraft-io -p
cadcraft-engine -p cadcraft-ui-egui --all-targets -- -D warnings` clean, full `cargo test` across
those 5 crates — 96 test binaries, 0 failures. Committed and pushed to `main` (commits `589bb938`,
`88953eb0`/`d7c4ca91`, `4e3cbf2a`/`96d90cd5`/`726b034d`, `ef1f997e`/`6d220829`, `2d971aa6`).

Remaining in each row (none fully closed by this update): F3 — Alignment's own real
align-to-geometry grip behaviour, Visibility/Lookup canvas placement beyond a minimal default,
no draggable Block Editor canvas UI for editing an existing graph's structure. FF1 — the two limitations disclosed just above were re-verified 2026-12-17 and found
already not silent (see the FF1 row and its 2026-12-17 changelog entry below); real, still-open
work is reconstructing a payload's bytes across a version change rather than refusing. A second
2026-12-17 audit corrected the separate "whole custom-class entities are dropped" claim:
`acadrust` 0.6.6's `io/dwg/dwg_document_builder.rs:5581-5599` constructs `UnknownEntity` with
`raw_dwg_data` and source version; `crates/dwg/src/lib.rs:207-247,273-299` and
`crates/io/src/dwg_native.rs:28-100` already capture and carry those bytes through the DXF bridge.
What the dependency actually cannot write is a *new DXF-origin* unknown class without source raw
bytes or a class at a different DWG version (`acadrust`'s `io/dwg/dwg_writer.rs:231-263` rejects
both). The existing `dwg_rejects_unsupported_custom_entities_without_mutating_drawing` and
`dwg_native_payload_at_the_matching_version_never_blocks_a_save_and_a_mismatch_is_rejected_not_dropped`
tests both passed on 2026-12-17. A third-party licensed custom-class DWG fixture is still required
to verify real byte-for-byte preservation; no such production-fidelity claim is made. U1/U3/U4/F1
— object snap tracking/extension/parallel snaps and FROM/M2P/TK point modifiers were already
implemented (the previous "not touched" claim was wrong); `pointmod.rs` now adds command-level
regressions proving FROM/M2P geometry, nested prompts, cancel, non-point rejection, and TK. The
on-canvas dynamic input was already keyboard-editable through the command-line buffer; its value
boxes can now be clicked without placing a point (`dyninput.rs`, `canvas.rs` tests). TRIM/EXTEND
standard mode remains open. F14 — Plot dialog full depth, Plot Preview polish, plotter-device depth
remain open even though a new engine-backed PLOTTERMANAGER dialog provides device/paper editing.
The F3 Block Authoring Palette now docks with Layers/Properties while BEDIT is open
(`authoring_palette.rs`, `docking.rs`, `block_authoring_palette` UI tests), exposes Parameters
and Actions tabs, and starts existing BPARAMETER/BACTIONTOOL interactive commands. The action
button reflects the pending parameter (Move, Rotate, Flip, Stretch/Scale, or Lookup Table); Array
still needs its existing JSON flow and is not misrepresented as canvas-interactive. This
closes the missing *dockable panel* gap, not all dynamic-block-authoring parity. (OFFSET
Erase/Layer/Multiple and ROTATE Reference landed 2026-12-15.)

**2026-12-26 re-audit (U1/U3/U4/F1, dynamic input depth):** re-verified against actual source,
not the row's own prior summary. `dyninput.rs`'s pointer-input boxes were already genuinely
editable end to end — typing goes straight into the command-line buffer the boxes are a view of,
Tab types the format separator and cycles X→Y / distance→angle exactly as real AutoCAD dynamic
input does, a locked second value pins the cursor, clicking a box moves editing into it, and
Escape cancels the whole command — all already covered by `dyninput.rs`'s own
`typing_into_the_box_tabs_and_enter_commits_through_cmdline`,
`clicking_second_box_edits_it_without_placing_a_point` and
`escape_while_editing_the_box_cancels_the_whole_command` tests (landed earlier, `e0524bf3a`).
The real, bounded gap found by this audit: `grip_dyn.rs`'s *other* dynamic-input field set — the
one-field distance box a radius/length prompt shows (CIRCLE's radius, a polyline arc's) and the
multi-field length/angle boxes a stretched grip shows — had the same typing-and-Tab editing but
no click support at all; a mouse click on one of those boxes fell through to the plain canvas
click handler and placed/finished the grip wherever the box happened to be drawn, instead of
moving editing into it. Closed: `GripDyn` gained `field_rects` (last frame's on-screen field
boxes, set by `draw()`, mirroring `CmdLine::input_boxes`) and a new `grip_dyn::click(app, idx)`
(locks the field being left, same as Tab, then makes `idx` active; clicking an already-locked
field lifts the lock and returns its text to the buffer for re-editing, exactly like clicking a
locked pointer-input box); `canvas.rs` gained a `grip_box_press`/`editing_grip_field` press-then-
release interception paralleling the existing `input_box_press`/`editing_box` one, so a press on
a field box never reaches the point-placement path. Proven by a real `egui_kittest`-style test
driving actual `PointerButton` events into a live LINE endpoint stretch (two fields: length and
length change), not by calling the field functions directly:
`clicking_a_grip_field_edits_it_without_placing_the_grip` (`grip_dyn.rs`) — clicking the second
field locks the first's typed value and moves focus without placing/finishing the grip, clicking
a locked field lifts the lock and restores its text, and the command still finishes normally on a
later Enter. `cargo fmt --check`, `cargo clippy -p cadcraft-ui-egui -p cadcraft-engine
--all-targets -- -D warnings` and `cargo test -p cadcraft-ui-egui -p cadcraft-engine` all clean.
Still genuinely open in this area: TRIM/EXTEND standard-mode's own prior "remains open" note above
was *not* re-audited this session (out of scope here; `trimextend.rs` reading during this audit
suggested it may also already be fully wired — Quick/Standard, cutting/boundary edge selection,
Fence, Crossing, mOde, Project, Edge, eRase and Undo all present and reachable from `Stage::Pick`
— but that needs its own dedicated verification pass before the row is changed, so it is left
untouched pending that check, not claimed closed here).

**2026-12-29 (U1/U3/U4/F1, dynamic input depth — ARRAY's "Key point" option):** re-audited
against actual source rather than the row's own prior summaries, which had already closed
tracking/snaps/FROM/M2P/TK/dyninput-click-editability and the `grip_dyn.rs` field-click gap. The
one genuinely new, still-stubbed Draw/Modify prompt option found: ARRAYRECT's and ARRAYPOLAR's
"Specify base point or [Key point] <centroid>:" prompt declared the `Key point` keyword (visible,
clickable, matches AutoCAD's real wording) but every stage that reached it
(`RStage::Base`/`PStage::Base`/`PStage::CenterBase`) only echoed "Key points are not available
yet; specify a point." and stayed put — a real, user-reachable dead end, not a cosmetic gap.
AutoCAD's own ARRAYRECT help: "Key point — … specifies a valid constraint (or key point) on the
source objects to align with [the array's base point]." Closed for ARRAYRECT and ARRAYPOLAR's own
interactive base-point prompt: a new `RStage::KeyPoint`/`PStage::KeyPoint` stage requires the next
point to land (within the usual pick aperture) on an actual key point — Endpoint, Midpoint,
Center, Geometric Center, Node, Quadrant or Insertion — of the array's own selected source
objects, not merely be typed near one; `crate::snap::key_points_of` (new, `snap.rs`) gathers those
key points restricted to exactly the given handles (reusing the existing per-entity `Sink`
candidate extraction `osnap`/`gather` already share, but without their nearby-anything aperture
search, since "on the source objects" is an identity check, not a proximity one);
`array::nearest_key_point` picks the closest one within tolerance. A point that lands on no key
point of the selection is rejected with "Pick a point on one of the array's source objects." and
the prompt asks again, exactly like a typed keyword AutoCAD doesn't recognise — it never silently
accepts an arbitrary location as if it were a key point. PolarM's `CenterBase` (Key point reached
while specifying the center) correctly returns to the Center prompt afterwards, not to Main,
mirroring the existing Base-point return behaviour. Proven against the real `Session`/`Interactive`
prompt machine, not JSON happy paths: `arrayrect_key_point_snaps_to_an_endpoint_of_the_source_objects`
(a point typed near, not on, a line's far endpoint resolves the array's stored base to the exact
endpoint — proving a snap, not literal use of the typed point), `arrayrect_key_point_rejects_a_point_off_the_source_objects`
(a point nowhere near the selection is rejected and the command keeps asking, then a real key
point is accepted normally), `arraypolar_center_base_key_point_snaps_then_returns_to_center`
(PolarM's CenterBase variant, confirming the correct return stage and the resulting array's base).
`cargo fmt --check`, `cargo clippy -p cadcraft-engine -p cadcraft-ui-egui --all-targets -- -D
warnings` and `cargo test -p cadcraft-engine -p cadcraft-ui-egui` (948 + 171 lib tests across the
two crates, plus every integration test binary) all clean. Still genuinely open: ARRAYEDIT's own
`Base`/`RepBase` Key point option (editing an *existing* associative array's base point, or a
REPlace item's) keeps the same "Key points are not available yet" message — restricting it to the
array's own placed, already-built item geometry (rather than pre-array selection handles like
ARRAYRECT/ARRAYPOLAR have) is a materially different, larger problem left for its own session, not
attempted here; TRIM/EXTEND standard-mode's "remains open" note above is unchanged (still not
independently re-verified).

## F3 active update — 2026-12-29d (Point parameter paired with the Array action)

After 2 rounds of F3 sprints (saved-graph canvas-click proof for all 10 parameter types,
Lookup/Visibility inline editors, Array's bounded cap, Rotate/Scale base-point "connection"
combo box + canvas grip), a fresh re-read of `crates/doc/src/dynblock/author.rs` against
`ActionKind::Array`'s own doc comment in `crates/doc/src/dynblock.rs` found one real, narrow,
still-open gap: that doc comment explicitly says the Array action follows "the connected Point
or XY parameter's own X/Y displacement independently", but `author.rs` only ever had
`author_xy_array` — pairing a **Point** parameter with an Array action (`BACTIONTOOL
{type:"array"}` while a Point parameter is pending) reached BSAVE successfully (nothing earlier
rejected the combination) and then hit `blockedit.rs`'s own catch-all "That action type doesn't
pair with the authored parameter type." error, silently discarding the whole pending
parameter+action pair. Not a hypothetical: AutoCAD's own Point parameter supports pairing with
an Array action for a real single-grip 2D-tiling dynamic block (e.g. a repeating fixture at one
draggable point), same as XY.

Closed with `author_point_array` (`crates/doc/src/dynblock/author.rs`), re-exported from
`dynblock.rs`, wired into `blockedit.rs`'s BSAVE match and removed from its "doesn't pair"
catch-all: mirrors `author_xy_array` exactly (same validation, same `array_object` writer, same
fresh-vs-append rule), except both of the Array action's `DisplacementX`/`DisplacementY`
connections now name the SAME parameter node (a Point parameter has only the one point, unlike
XY's separate base/end) — the identical shape `author_point_move` already uses for its own
`PosXDelta`/`PosYDelta` pair. `apply.rs`'s generic `delta()` already reads a single-point
`Val::Point` correctly for either axis; this was purely a write-side gap, no reader change
needed. 2 new engine-level tests in `crates/engine/tests/bparameter_bactiontool.rs`: a real DXF
byte round trip then a genuine 3×3 grid tiled via two separate `set_property` calls (the
Properties-panel path, not a single combined grip drag) on a Point-paired Array action; and a
regression proving BSAVE no longer hits the "doesn't pair" catch-all for this exact combination
(with a hostile negative `columnSpacing` still cleanly refused, same as every other action
type). `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p cadcraft-engine -p
cadcraft-ui-egui --all-targets -- -D warnings` clean, `cargo test -p cadcraft-doc -p
cadcraft-engine` — every suite "0 failed", including both new tests confirmed passing by name.

Still genuinely open in F3: Array action pairings beyond Point/XY are not real AutoCAD behaviour
(Linear/Rotation/Flip/Polar/Lookup correctly stay refused — Array only ever follows Point or XY,
confirmed from the same doc comment, not guessed); Lookup/Visibility editor depth beyond what
prior rounds landed (multi-column Lookup tables, cell/row reordering) was checked this round and
found to need a materially larger `BlockEdit` data-model change (see `LookupParam`'s own doc
comment) — not attempted here, correctly left open rather than faked; base-point "connection"
(dependent/moving-pivot) is Rotate/Scale-only in real AutoCAD, confirmed no other action kind
carries `AcDbBlockActionWithBasePt` in the public DXF Reference, so no further action kind needs
it.

## F3/F14 continuation — 2026-12-18 (saved Lookup editing and Plot Preview navigation)

- F3: after BSAVE/BCLOSE and BEDIT reopen, the Actions tab edits an existing canonical Lookup
  action's rows, unmatched value and name through `BACTIONTOOL {node, rows?, unmatched?, name?}`.
  It modifies only that action's raw tags, preserving nodes, handles, other graph objects and
  dictionaries. Both row growth and shrinkage survive DXF round trips. Ambiguous/malformed,
  non-two-column or opaque native-DWG action data is refused rather than guessed at; the palette
  selects a saved action only when exactly one Lookup action exists (use an explicit node otherwise).
  Older saved Visibility graphs and broader graph structural editing remain open. No independent
  AutoCAD-authored corpus check has been performed.
- F14: Plot Preview now supports Zoom in/out, Fit page, scroll-wheel zoom and drag-to-pan without
  changing the selected Plot settings or the existing Print/Close round-trip. PNG dimension and
  allocation caps reject malformed/oversized previews. Full Plot dialog depth, system printers,
  plotter configurations and shaded 3D viewport plotting remain open.

The older 2026-12-18 entry below is historical: its statement that saved Lookup table editing
is unsupported was true before this continuation, not after it. F3 and F14 are not closed.

## F3 active update — 2026-12-26 (canvas-driven new-parameter placement proven real, not newly built)

Re-read `authoring_palette.rs`, `canvas.rs` and `cmd/blocks/bparam.rs` before assuming the stale
"real Block Editor authoring UI remains open" wording still applied. It did not for Linear/Point
(the two simplest types): the palette's Parameters tab already called `app.start(id)` for every
`BPARAMETER*` type (`PARAMETERS` table, already present), which runs the exact same generic
interactive-command machinery LINE/CIRCLE use — and `canvas.rs`'s own `app.session.prompting()`
branch already turns *any* canvas click into `Input::Point(...)` for whatever command is running,
with no BEDIT-specific gate blocking it. So clicking "Linear" or "Point" in the Block Authoring
Palette, then clicking (Linear: twice) directly on the BEDIT canvas, already carried the full
engine's `LinearParameterM`/`PointParameterM` prompt sequence end to end, including the live
rubber-band preview and dynamic-input prompt — no new engine or UI wiring was required. What was
missing was *proof*: every existing test that exercised these buttons (`block_authoring_palette.
rs`'s `parameter_and_action_tabs_start_existing_prompt_machines`) finished placement by typing
`cmdline("1,2")`, never by a real pointer click on the canvas widget, so the claim in this file
("a real Block Editor authoring UI remains open") was never actually re-verified against a canvas
click and stayed stale.
- Added `crates/ui-egui/tests/it/bedit_canvas_place_parameter.rs`: three `egui_kittest` tests
  driving the *full* app UI (ribbon + docked palette + canvas together, via `CadApp::ui`) with
  real `PointerMoved`/`PointerButton` events — not accesskit clicks — on the canvas itself.
  `clicking_point_then_the_canvas_authors_and_saves_a_real_point_parameter` clicks the palette's
  "Point" button then a single canvas point, and checks the resulting `PendingParam::Point` and,
  after BSAVE, the real saved `ParameterKind::Point` read back from `dynblock::dynamic_block`.
  `clicking_linear_then_two_canvas_points_authors_and_saves_a_real_linear_parameter` does the same
  for Linear's two-click base/end placement (disambiguating the palette's "Linear" button from the
  ribbon's same-named Dimension tool by column position next to "Point"). A third test proves
  Escape mid-placement cancels the pending parameter, same as the command line. All three passed
  on first write with zero engine/UI code changes — only the test file and `tests/it/main.rs`'s
  module list were touched.
- **Disclosed remainder, unchanged in kind**: this proves the canvas path for exactly Linear and
  Point, the two simplest parameter types, as the task required. Rotation/XY/Polar/Flip/Alignment/
  BasePoint/Lookup/Visibility use the same generic palette-button + canvas-click mechanism (their
  `*ParameterM` factories are structurally identical two-point or one-point `Interactive` impls),
  so they are very likely already equally real on canvas, but **no test exercises their canvas
  click path yet** — treat that as open, not confirmed, until each gets its own
  `bedit_canvas_place_parameter.rs`-style test. The Action Tool side (pairing a placed parameter
  with Stretch/Move/Rotate/Flip/Lookup) is also untested through real canvas clicks here; only its
  palette-button dispatch was already covered. Older saved-graph structural/canvas edits beyond
  parameter grips, broader Alignment/Array/base-point-connection depth and a real Block Editor
  authoring UI for anything past Linear/Point's canvas-click proof remain open, as before.

## F3/F14 continuation — 2026-12-18 (six dispatched slices integrated)

- Lookup: the Actions tab now edits the pending table's rows (add/remove, both text cells),
  unmatched value and action name before BSAVE. `bactiontool type:"lookup"` can replace an
  already-pending table without re-picking its input points; the engine rejects blank cells
  and >2,000 rows. Scope: one input and one output column; editing an older saved table after
  BCLOSE remains unsupported. Real UI-button tests and DXF round-trip tests cover the path.
- Visibility: the Parameters tab adds/removes/renames states and toggles visibility of the
  parameter's existing controlled handles. `bparameter.visibility.states` validates the whole
  pending list (2–64 states, unique nonempty names, no foreign handles); BSAVE can be repeated
  in the same editor to replace that pair. It cannot add new controlled objects or edit an older
  saved graph's states. UI-button, DXF and state-switch tests cover it.
- Alignment: a reference now has an End rotation grip. Dragging near a Model-space LINE or
  straight LWPOLYLINE segment (within 0.5 drawing units and 10 degrees) rotates the reference
  to the nearest qualified edge; otherwise the raw drag angle wins. No nested geometry,
  arc/spline edge, mirrored or nonuniform-scale support. Synthetic snap/fallback/hostile tests
  pass; an independent AutoCAD-authored alignment sample is still needed for parity proof.
- Array: the two-axis grid already existed for a *single* diagonal edit, but separate X then Y
  property edits regenerated from only the latest delta and let old copies contaminate the new
  grid. It now uses the authored home displacement and stable element tags, dropping stale
  copies when regenerating; a DXF round trip, repeated separate edits and hostile count caps
  are tested. AutoCAD-authored connection layouts remain unverified independently.
- Same-session authoring: consecutive BPARAMETER/BACTIONTOOL + BSAVE pairs in one open BEDIT
  now append rather than overwrite. The editor carries committed foreign data and handseed
  forward, and re-saving the *same* pending pair replaces it instead of duplicating it.
  Two- and three-pair DXF round-trip tests cover this; no BCLOSE/reopen workaround is required.
- Plot: "Edit style table…" opens the existing Plot Style Manager on the selected table and
  returns to Plot when closed; the unavailable shaded-viewport options are now visibly disabled.
  The existing Window pick, Center the plot, selected-settings preview and layout plotting
  already existed. These two bounded additions do **not** complete full Plot dialog/Preview
  depth, system printers/plotter devices, or 3D shaded plotting.

F3 and F14 stay open. The historical 2026-12-18 Lookup subsection below records what was
true *before* this continuation; do not treat its "still JSON-only" paragraph as current.

## F3 active update — 2026-12-18 (interactive Lookup action)

Closed the one `bactiontool` type this build still refused interactively: a pending Lookup
parameter now gets a real `LookupActionM` canvas factory (`crates/engine/src/cmd/blocks/
bparam.rs`) instead of "no interactive prompt is available yet". Two point picks author the
paired input Linear parameter (base/end, same shape `LinearParameterM` already uses), and a
minimal 2-row default table is authored automatically (distance 0 -> "State1", the picked
distance -> "State2", unmatched "Custom") — the same "interactive click-to-place authors a
sensible minimal default; full customization (more rows, renaming, a non-Linear input) still
needs the JSON form" pattern already established for Visibility. The JSON form's own `bactiontool`
params doc also gained the previously-undocumented `input`/`rows`/`unmatched` fields for
`type:"lookup"` (a pre-existing doc gap, not new scope). `authoring_palette.rs`'s Action Tool
button now shows "Lookup Table" instead of treating Lookup as unsupported.

3 new tests in `crates/engine/tests/bactiontool_interactive.rs`: authoring + DXF round trip
(2 parameters, 1 action, 2-row table read back), cancellation at either point-pick stage,
same-point-twice handling (the shared duplicate-pick layer silently keeps the prompt up, same as
every other two-point parameter/action factory in this file — confirmed by running the test
rather than assumed). Verified: `cargo fmt` clean, `cargo clippy -p cadcraft-doc -p
cadcraft-engine -p cadcraft-ui-egui --all-targets -- -D warnings` clean, full `cargo test -p
cadcraft-doc -p cadcraft-engine -p cadcraft-ui-egui` (80 "test result: ok" blocks, 0 failures).

Still open in F3 (unchanged in kind): Lookup's table is JSON-only beyond this minimal 2-row
default (no row-editing table UI); Visibility's interactive placement is similarly minimal (a
states-list UI for renaming/adding states beyond the starting two is still JSON-only); Alignment's
real align-to-geometry grip behaviour; Array's own 2D grid connection-layout caveat; no draggable
canvas UI for editing an existing graph's structure (adding a new parameter/action to an already-
saved graph, editing connections) — authoring a brand-new pair still requires reopening BEDIT.

## FF1 active update — 2026-12-17 (both disclosed limitations re-verified, found already non-silent)

Re-verified, against current source and new tests rather than the 2026-12-08b prose, whether the
two "known, unfixed" limitations that session disclosed are still real:

1. **200,000-record (`MAX_NATIVE`) truncation cap**: already reports a real note, landed by
   commit `86420400` (2026-12-09, before this session) — `capture_native`
   (`crates/dwg/src/lib.rs`) returns the count left out past the cap, `native_truncation_note`
   turns it into a `"DWG: … record(s) … left out …"` note, and it reaches the user through the
   same `read_notes`/`s.echo` mechanism every other skipped-records note already uses. Proven by
   the pre-existing `native_capture_past_the_cap_is_reported_not_silent` test. Stale row wording
   corrected; no code change needed for this half.
2. **SAVEAS to a different DWG version**: does not silently drop a preserved native payload.
   `apply_native` only reattaches a payload whose recorded version matches the save's target, and
   `acadrust`'s own writer (`dwg_writer.rs`'s `validate`) then refuses to encode any `Unknown`
   entity/object still missing compatible raw data for that version — the whole save is rejected
   with "compatible raw DWG data is required" rather than quietly succeeding without the bytes.
   New regression `crates/io/tests/it/roundtrip_audit.rs::
   dwg_native_payload_at_the_matching_version_never_blocks_a_save_and_a_mismatch_is_rejected_not_dropped`
   proves this through the real `cadcraft_io::write_with`/`read` path: a payload at the matching
   version never blocks the save; a payload that can't actually decode back on reopen still only
   ever surfaces as a `read_notes` entry, never a silent loss; a version mismatch is rejected with
   the live drawing left unmutated (retrying at the matching version, or DXF, still works
   afterwards). A second new test, `hostile_native_payload_through_the_full_io_path_never_panics`,
   extends the existing `malformed_native_payload_does_not_panic` hostile-input coverage through
   the same full `write_with`/`read` path (garbage bytes, extreme handle-bit counts, an
   out-of-range type code, empty payload/version).

Audited the row's own "other unknown-data edit/remapping limits remain to be audited" phrase for
the handle-renumbering path specifically: CADCraft's own DXF/DWG bridge writer does not renumber
entity handles (`dxf_raw.rs::unknown_entity` writes `e.handle.hex()` verbatim; `dwg_native::
collect`/`read` key by that same live handle), so no reachable renumbering-drop case was found —
FF7's table/object-handle renumbering (a separate, narrower row) was closed in a later session.
**Real remaining gap, not closed by this session**: CADCraft cannot
*reconstruct* a payload's bytes across a version change (AutoCAD-grade re-encoding); it can only
keep them verbatim at their own version or safely refuse — that reconstruction is genuine,
unimplemented future work, not a safety bug. Verified: `cargo fmt --check` clean; `cargo clippy -p
cadcraft-io -p cadcraft-dwg -p cadcraft-dxf -p cadcraft-engine --all-targets -- -D warnings`
clean; full `cargo test -p cadcraft-io -p cadcraft-dwg -p cadcraft-engine -p cadcraft-dxf` green
(0 failures across every suite, including the 2 new regressions above).

## F3 active update — 2026-12-08 (Polar parameter authoring, paired with Move)

`crates/doc/src/dynblock/author.rs` now authors a fresh Polar parameter (`PolarParam`: base/end
distance+angle) paired with a Move action (`author_polar_move`), the same gap just closed for
Rotation and Xy: the reader (`dynblock.rs`'s `BLOCKPOLARPARAMETER` case), `apply.rs`'s
`current()`/`set_property`/`drag_grip` and `reference.rs`'s `custom_properties` already fully
supported a Polar parameter authored by another program; only writing one was missing.
`polar_object` writes `AcDbBlock2PtParameter` + `AcDbBlockPolarParameter` (grip ids `0`/`60`,
label/description at 305/306, no value set — matching the reader's current narrow scope, see
`ParameterKind::Polar`'s own doc comment); the paired Move action reuses `move_object` unchanged,
since `apply.rs`'s `comp`/`delta` read a Move action's two connections generically off whichever
two-point parameter they name, picking the x or y component of how its `end` point changed — a
Polar parameter's `end` already carries both the dragged distance and angle (see
`dynblock::drag_grip`'s existing Polar handling), so the same "PosXDelta"/"PosYDelta" connection
names Point and Xy already use work here unchanged, with no new action-writing code needed.

Wired in exactly like Xy was: `PendingParam::Polar` (`crates/engine/src/blockedit.rs`), dispatch
arms pairing it only with `None` or `PendingAction::Move` (every other action type refuses with
"That action type doesn't pair with the authored parameter type", changing nothing, same as every
other mismatched pairing already refused here); `bparameter`'s `type:"polar"` (`base`/`end`,
`label` default "Distance1") and `bactiontool`'s default-type inference
(`crates/engine/src/cmd/blocks/bparam.rs`). No dedicated canvas-placement interactive factory
(`bparameter.polar`) was added this slice — JSON-only, like Xy before its own 2026-12-07b update;
BPARAMETER's existing Rotation/XY interactive factories are the template if that follow-up lands.

New coverage: `crates/doc/src/dynblock/author.rs::tests::
authored_polar_move_data_reads_back_and_a_dragged_grip_moves_the_selected_line` (in-memory
author → read back as `ParameterKind::Polar` → drag the grip → selection moves, mirroring the
existing Rotation unit test) and three engine integration tests in
`crates/engine/tests/bparameter_bactiontool.rs`
(`bparameter_polar_move_round_trip_moves_selected_geometry_after_a_grip_drag`,
`invalid_polar_parameter_requests_leave_the_editor_drawing_unchanged`,
`polar_incompatible_action_save_is_atomic_and_can_be_corrected`), the last two mirroring Xy's own
hostile-request and atomic-mismatched-pairing tests: BPARAMETER(polar) + BACTIONTOOL(move) +
BSAVE + BCLOSE, a real `cadcraft_io::write_dxf`/`read_dxf` byte round trip, then
`dynblock::drag_grip` on the *reopened* reference's grip, asserting real moved coordinates.
Verified: `cargo test -p cadcraft-doc` (92+9 passed, 0 failed), `cargo test -p cadcraft-engine`
(1490 passed, 0 failed), `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p
cadcraft-engine --all-targets -- -D warnings` clean (dedicated `CARGO_TARGET_DIR`).

Still open for F3: Alignment/Lookup/BasePoint parameters remain entirely unauthored; Array/
PolarStretch actions remain unmodelled in `apply.rs`; Linear+Move/Rotate/Flip and every other
mismatched parameter/action pairing are still correctly refused rather than supported;
multi-parameter graphs remain unsupported (one parameter/action pair per block); no real
draggable Block Editor canvas UI exists yet for any parameter/action type (JSON-command-only).

## F3 active update — 2026-12-07b (interactive XY parameter placement); F2 active update (REFCLOSE attribute sync, REFEDIT nested picking)

BPARAMETER's XY parameter now has a canvas-placement interactive factory, mirroring Linear's and
Rotation's own two-point-pick/rubber-band-preview/Enter-Escape-cancel machine, paired with the
existing `author_xy_move` (XY+Move) authoring path (`crates/doc/src/dynblock/author.rs:109-404,
658-663`) — previously XY authoring existed only as a JSON command with no interactive placement.
New engine-only regressions (`crates/engine/tests/bparameter_interactive.rs`) cover the two-point
placement/preview/cancel paths and JSON `type` defaulting for the new menu id.

Separately: REFEDIT's reference picking now walks the whole nesting chain under the pick point,
not just the outermost reference (`nested_levels`, `crates/engine/src/cmd/blocks/refedit.rs:100-
163`); a pick that lands on more than one nesting level prompts for which one to edit (default 1,
the outermost — unchanged behaviour when there is no ambiguity). And REFCLOSE Save now folds
ATTSYNC into itself: when the edited reference's block gained or lost an attribute definition,
`sync_except` (`crates/engine/src/cmd/blocks/attribs.rs:213-232`) reconciles every *other*
reference of that block's attributes on save, rather than leaving them stale until an explicit
ATTSYNC. Both are covered by `crates/engine/tests/it/refedit.rs`.

Still open: no draggable Block Editor canvas UI for any parameter/action type; Alignment/Lookup
parameters and Array/PolarStretch actions remain entirely absent; multi-parameter graphs remain
unsupported (one parameter/action pair per block); editing an xref's own source drawing in place
(not just REFEDIT's working-set model) remains open.

## F3 active update — 2026-12-07 (interactive Rotation parameter placement)

BPARAMETER's Rotation parameter now has a canvas-placement interactive factory
(`bparameter.rotation`, menu Tools ▸ Block Editor ▸ Parameter ▸ Rotation, `RotationParameterM`
in `cmd/blocks/bparam.rs`), mirroring Linear's own two-point-pick/rubber-band-preview/
Enter-Escape-cancel machine exactly and writing through the same `run_bparameter` JSON path
(`type:"rotation"`) rather than duplicating its validation/defaults. Re-verified against current
source that BACTIONTOOL's `SelectOnlyActionM` already offered Rotate selection for a pending
Rotation parameter before this change (`bactiontool`'s interactive factory already matched
`PendingParam::Rotation(_)` to `SelectOnlyActionM::new("rotate")`) — nothing there needed fixing;
this slice is parameter-placement only. New engine-only regressions cover real two-point canvas
placement and preview, Escape/Enter cancellation at both stages, same-point/hostile-input
rejection, outside-Block-Editor refusal, JSON `type` defaulting for the new menu id, and a full
arc: canvas placement paired with BACTIONTOOL's interactive Rotate selection, BSAVE/BCLOSE, a
real `cadcraft_io::write_dxf`/`read_dxf` byte round trip, then a real grip drag and a real
`set_property("Angle1", …)` call on the reopened reference, each proving only the selected
geometry actually rotates. Still open: Rotation has no draggable Block Editor authoring UI
(same as every other parameter type), and the rest of F3's open scope (other parameter/action
placement UIs, multi-parameter graphs, base-point modes, independent compatibility, installer)
is unchanged by this slice.

## F3 active update — 2026-12-05i (interactive Linear+Scale choice)

After selecting entities for a pending Linear parameter, BACTIONTOOL's first Stretch-frame prompt
now offers `Scale` (`S`), which authors a Scale action immediately without frame picks. Pickfirst
selection works; ordinary point input retains default Stretch. The choice disappears after the
first frame corner. JSON defaults remain unchanged, and both branches use the shared action
command implementation. No persistent/draggable authoring graphics were added.

Parent observed behavioral RED before implementing the keyword branch. All 13 interactive tests
now pass, covering real window selection, DXF reopen and selected-only scale geometry,
case/shortcut/pickfirst, late-keyword refusal, existing cancellation/default Stretch behavior and
hostile input. Independent source review found no blockers. Final parent `cargo xtask ci` passed
all seven stages (3,025 normal workspace tests passed; one diagnostic ignored there and executed
separately in i18n). Native GUI pixels, reference compatibility and a new installer were not tested.

## F3 active update — 2026-12-05h (saved Rotate/Scale current base point)

BACTIONTOOL JSON `{node, base:[x,y,z?], handles? | handle?}` now supports changing a saved
Rotate/Scale action's current fixed pivot. Base-only requests preserve the stored selection,
regardless of current UI selection. Combined edits apply sequentially onto one clone and install
only after all validation succeeds. Only current-point tags 1011/1021/1031 in the unique
`AcDbBlockActionWithBasePt` subclass change; 1012/1022/1032, 280, connections, glyph coordinates
and opaque data remain exact. This does not implement dependent/independent modes or moving pivots.

Independent review found a coordinate-order admission defect, reproduced by the parent as a
failing regression. The shared validator now refuses unreadable X/Y/Z ordering without reordering
raw data, including the sibling saved-parameter geometry path and end-before-base layouts.
Parent-executed suites passed 14 action and 17 parameter tests, including real DXF reopen with
changed Rotate/Scale geometry, exact combined-edit preservation, no-op numeric spelling and
undo/redo history, recovery/discard and malformed-input atomicity. Follow-up independent review
found no remaining blocker. Final parent `cargo xtask ci` passed all seven stages after cleaning
the affected cadcraft-doc build cache: 3,022 workspace tests passed (one diagnostic ignored in
the normal test stage and run separately by i18n), plus fmt, Clippy, i18n, assets, layers and wasm.
Native mode interoperability, connection editing, draggable UI and installer acceptance remain open.

## F3 active update — 2026-12-05g (saved-action selection edits)

BACTIONTOOL JSON `{node, handles? | handle?}` replaces a saved Stretch/Move/Rotate/Scale/Flip
action's selection (or uses the current selection) after reopening BEDIT. The raw graph is
not regenerated: only the validated `AcDbBlockAction` group-71 count and its contiguous
330-handle list may change length. Node ids, handles, connections, base/glyph points, frames,
vertex restrictions and opaque subclasses remain untouched. Identical selection is a clean
no-op. Selection is restricted to 1–10000 distinct live entities of the edited block; malformed
raw counts/layouts, ambiguous graph identities, pending authoring and unsupported edit fields
refuse before mutation. Unsupported common-subclass layouts are refused rather than guessed.

Eight regression tests (`crates/engine/tests/bactiontool_existing.rs`) exercise real DXF
save/reopen followed by actual Move/Stretch/Scale/Rotate/Flip coordinates, whole-Foreign exact
preservation outside the selection region (including grow/shrink and an opaque subclass),
current-selection defaults, no-op dirty state, undo/redo, recovery, discard and hostile requests.
The resumed parent also verified newly-created/erased live BEDIT entities and a Stretch action
with nonempty vertex restrictions, a nondefault multiplier and angle offset. Independent review
found no blockers; parent-executed final `cargo xtask ci` passed all seven stages after these
additions. This is source verification, not a rebuilt installer or native compatibility claim.
This is a JSON-command slice, not a draggable saved-action UI. Saved action base-point and
connection editing remain open, alongside additional types, multi-parameter graphs,
independent compatibility and installer acceptance. F3 is not closed.

## F3 active update — 2026-12-05f (existing-graph value-set edits)

Commit `226f6819` extended BPARAMETER's saved-node edits to Linear/Rotation
`minimum`/`maximum`/`increment`/`list` limits. Rotation command values are degrees,
stored as radians. Omitted fields preserve existing limits. Only the validated value-set
region is replaced (its list length can change); every other raw graph field remains exact,
without regenerating the graph. Sixteen existing-parameter regression tests include real DXF
reopen followed by typed-property clamping and geometry assertions. Full doc/engine tests,
fmt/clippy and all seven `cargo xtask ci` stages passed for that commit.
Remaining saved-graph scope includes action selection/base-point/connection editing; additional
parameter/action types, multiple-parameter graphs and draggable authoring graphics remain open.

## F3 active update — 2026-12-05e (existing-graph geometry edits)

BPARAMETER JSON `{node, base?, end?, at?}` (alongside the previous slice's `label?`/
`description?`) now edits a saved parameter's own definition geometry in place — base/end for
Linear/Rotation/Flip, at for Point. Only the specific coordinate tags in the parameter's own
subclass change; a reference's own recorded override value is untouched (a separate XRECORD).
11 tests, full CI (7/7), independent read-only review with no blockers found. Committed
`b70f6763`, pushed to main. Still open: parameter value-set editing and action/connection edits
on a saved graph, other parameter/action types, multi-parameter authoring, draggable canvas UI.

## F3 active update — 2026-12-05d (existing-graph metadata edits)

BPARAMETER JSON `{node, label?, description?}` now edits a saved Linear, Rotation, Point or
Flip parameter in place after reopening BEDIT. Only the requested metadata fields in the
correct subclass change; graph objects, handles, connections, dictionaries and opaque tags
are not regenerated. Structural requests and malformed/ambiguous metadata refuse atomically.
Identical edits are no-ops. Pending authoring must be closed/reopened before using this path.

Executed focused acceptance: seven tests in `bparameter_existing.rs` cover raw-data preservation,
DXF save/reopen, working Scale behavior after rename, all four metadata types, undo/redo,
discard, recovery composition, no-op identity and malformed/ambiguous input. Full CI is
pending. Follow-up independent read-only review found both raw-identity blockers resolved
and no new concrete blocker. Parent reproduced both (RED), then validated all raw member identities
including grips/opaque members (GREEN). Duplicate object handles anywhere in the drawing
conservatively refuse editing. No native UI or AutoCAD-reference acceptance claimed.

This is metadata editing only, not full graph editing. Still open: parameter geometry/limits
and action/connection edits on saved graphs, additional parameter/action types (including
Lookup/Array/Polar Stretch), multi-parameter authoring, persistent/draggable authoring graphics,
independent native compatibility and a rebuilt installer. Earlier claims that implementing
Linear/Rotation value sets closed all remaining type/value-set depth were too broad: they only
cover the two currently modelled ValueSet-bearing types, not the full AutoCAD target.

## F3 bounded update — 2026-12-04

This update supersedes the older JSON-only wording below for Linear parameter placement,
not the remaining graphical Block Editor scope. BPARAMETER now supports interactive Linear
placement with two canvas point picks, a live rubber-band preview and Enter/Escape cancellation;
programmatic JSON remains immediate. XY + Move authoring also works internally, with separate
`<label> X` / `<label> Y` properties; native XY interoperability is not independently verified.

Pending parameter/action changes now participate in Block Editor dirty/save/close detection.
Recovery composes pending authoring without mutating live state, and autosave scheduling notices
pending-only changes after a previous write or adoption. Parent reran 43 focused tests across
four targets and full seven-stage CI; all passed. Independent settled safety review found no
new actionable defect. Fresh native app acceptance exercised the menu invocation route, real
egui canvas clicks/preview, Save Block enabled then clean after its button click, and the
BCLOSE save prompt following another parameter-only edit. Native-saved DXF reopened with the
same parameter semantics; foreign object handles may be remapped. Private profile verified,
normal app exit 0. Evidence: local `dist/verification-f3-2026-12-04/`.

Still open: persistent/draggable authoring graphics, editing an existing graph, multiple
parameter/action graphs, remaining type/value-set depth, independent AutoCAD compatibility, and a
rebuilt installer. This bounded work does not close F3 or change whole-product parity.

## F3 further bounded update — 2026-12-05

Interactive action authoring extended past Stretch: BACTIONTOOL's canvas-driven machine now
picks the right kind from the pending parameter — Move for Point/Xy, Rotate for Rotation, Flip
for Flip (Linear keeps its own two-point Stretch frame; Linear+Scale and Visibility, which pairs
with no action, remain JSON-only) — each a plain "Select objects", Enter-to-finish machine
(`crates/engine/src/cmd/blocks/bparam.rs`'s new `SelectOnlyActionM`, mirroring `cmd::machines`'
own `SelectRun` shape but authoring rather than running a registered command). A pickfirst
selection finishes it at once, same as `SelectRun` already does. 4 new/rewritten tests in
`crates/engine/tests/bactiontool_interactive.rs` (one per newly-interactive type, plus pickfirst
and empty-selection refusal cases), each a real `Session`/`cmdline` drive, not a JSON shortcut,
ending in an actual DXF byte round trip and (for the pre-existing Stretch case) a grip drag.
Verified: `cargo test -p cadcraft-doc -p cadcraft-engine` all green (1000+ tests), `cargo fmt
--check` and `cargo clippy -p cadcraft-doc -p cadcraft-engine --all-targets -- -D warnings` clean.

Still open, unchanged in kind: persistent/draggable authoring graphics (the canvas still shows no
parameter/action icons — authoring is still command-line/menu-tool driven, just with better
canvas feedback for placement/selection than before), editing an existing graph, multiple
parameter/action graphs per block, remaining type/value-set depth (min/max/increment/list),
independent AutoCAD compatibility, a rebuilt installer. **Owner-set expectation**: this whole
remaining scope was estimated at ~50-85h for the draggable-UI piece alone in earlier sessions
(see the 2026-11-24/-27c/-28 entries below) — it is not closable in one further session; pick the
next bounded slice from this list rather than re-attempting "close F3" as a single unit.

## F3 further bounded update — 2026-12-05b (Linear value-set depth)

BPARAMETER's Linear type now authors real value-set limits instead of always writing "none":
`minimum`/`maximum` (either alone, or both), `increment` (> 0), and `list` (a nonempty array,
which takes precedence, matching `ValueSet::is_list`'s own precedence in `dynblock/apply.rs`'s
pre-existing `allowed()` helper). The reader and apply code (`set_property`/`drag_grip`'s clamping
via `allowed()`) already fully supported this for a parameter authored by another program —
authoring a nonzero value set here was the only missing piece
(`crates/doc/src/dynblock/author.rs`'s new `LinearParam::values` field and `value_set_tags`
writer; `crates/engine/src/cmd/blocks/bparam.rs`'s new `value_set_param` parser, with validation:
minimum ≤ maximum, finite bounds, a positive increment, a numeric list). 2 new tests in
`crates/engine/tests/bparameter_bactiontool.rs`: a real DXF byte round trip proving the limits
read back correctly and a typed Properties value actually clamps/snaps to them (confirmed via
the moved swing line's real coordinates, not just the stored number), and a hostile-input test
(malformed minimum/maximum/increment/list each refuse BPARAMETER without touching pending
authoring, then a valid call afterwards still works). Verified: `cargo test -p cadcraft-doc -p
cadcraft-engine` all green (1000+ tests), `cargo fmt --check`/`cargo clippy --all-targets -D
warnings` clean, full `cargo xtask ci` (7/7 stages) passed.

Still open, unchanged from the note above: persistent/draggable authoring graphics, editing an
existing graph, multiple parameter/action graphs per block, independent AutoCAD compatibility, a
rebuilt installer. Rotation's own value set is still always written as "none" too (not touched
this slice — same shape of gap, smaller scope, a reasonable next pick).

## F3 further bounded update — 2026-12-05c (Rotation value-set depth)

BPARAMETER's Rotation type now authors real value-set limits too (the same follow-up as Linear's
own, just above): `minimum`/`maximum`/`increment`/`list` are given in degrees — matching every
other angle this command line takes — and converted to radians before being stored
(`crates/engine/src/cmd/blocks/bparam.rs`'s new `degrees_to_radians` helper), since `allowed()`
(`dynblock/apply.rs`) clamps a typed Properties value against the stored set only after its own
`to_radians()` conversion of that typed value. `RotationParam` gained a `values: ValueSet` field
(`crates/doc/src/dynblock/author.rs`), with a doc comment on the unit convention so a future
reader doesn't assume degrees. New test: a real DXF byte round trip confirming the stored radians
(not the degrees given), then a typed Properties angle snapping to the nearest increment and
actually rotating the selection by only that clamped amount (checked via the moved line's real
coordinates). Verified: `cargo test -p cadcraft-doc -p cadcraft-engine` all green (1000+ tests),
`cargo fmt --check`/`cargo clippy --all-targets -D warnings` clean, full `cargo xtask ci` (7/7
stages) passed.

Remaining F3 scope unchanged: persistent/draggable authoring graphics, editing an existing graph,
multiple parameter/action graphs per block, independent AutoCAD compatibility, a rebuilt
installer. No other parameter type's value set remains to extend (only Linear and Rotation ever
carry one in this build's model — Point/Xy/Flip/Visibility don't).

## Current owner programme — 2026-12-03

Owner now explicitly requires complex professional drafting followed by full end-to-end
AutoCAD compatibility. Follow [autocad-parity-programme.md](autocad-parity-programme.md)
for the phase sequence and acceptance contract. P1-001/002/003 and the bounded P1-004
inverted-fill clipping arc are accepted; the latest completion checkpoint is 2026-12-04.
P1-004 has source-attributed seven-stage CI (2,928 normal tests plus the separate i18n
report), fresh native canvas/Plot Preview and independent PDFium output checks. Viewport
twist, independent original-layout fidelity, rebuilt release packages and target-machine
acceptance remain open. Preserve the detailed existing rows as the implementation inventory
and recheck each against current code. No basic-only completion or inflated parity claim. The historical
priority order below is retained as context, superseded where the new programme differs.

## Historical owner priority order — 2026-11-25

Owner's stated goal: a user can draft a **complete 2D drawing end to end and save the file**,
with everything behaving as close to real AutoCAD as possible. Owner set this explicit priority
order for upcoming sessions, ranked above the general phased plan below (which still applies to
anything not covered here). Status notes are from this session's re-check of the actual rows, not
assumption — some items the owner named are already closed; don't redo closed work, move to the
next unchecked one.

1. **Block editor / dynamic blocks — F3 [alpha blocker, genuinely open, largest item]**. BEDIT/
   BSAVE/BCLOSE for *static* blocks already work. Dynamic-block *authoring* is only a vertical
   slice so far (Top-10 #4, `9a882adf`): one Linear parameter + one paired Stretch action,
   JSON-command-only (`bparameter`/`bactiontool`), no draggable Block Editor UI. Still needed:
   - Every other parameter type (Point, Polar, XY, Rotation, Alignment, Flip, Visibility, Lookup,
     Base Point) and action type (Move, Scale, Rotate, Flip, Array, Polar Stretch, Lookup).
   - A real Block Editor authoring UI (draggable parameter/action graphics on the canvas) — the
     command-only slice has no palette/canvas tool yet.
   - Editing/extending a graph a block already has (currently refused outright, not merged).
   - Value sets/lists (min/max/increment, allowed-values) on parameters.
   - REFEDIT (editing a block in place in the drawing, not just via the Block Editor) and xref
     attach depth are the other half of this row — see the F2/F3 rows below for xref specifics.
   Est. 40–65 h for the rest of F3's scope.

2. **DWG/DXF file exactness and lossless save [alpha blocker on the real-file/corpus half]**.
   Top-10 #1 (lossless save mechanics through acadrust) was re-verified 2026-11-24 as **already
   done** (`8aba3068`) — don't re-litigate that. What's genuinely still open:
   - Top-10 #2 / FF5: a real-file corpus check (`cargo xtask corpus` exists and runs, `15092543`)
     still needs the owner to provide a real `storytold/cadcraft-corpus` checkout with licensed
     third-party DWG/DXF files, and an actual AutoCAD black-box open-and-compare pass.
   - FF3: no R14 DWG / R12 DXF output (our own `dxf_write.rs` stops at R2000 — a real new
     version-gating subsystem, not a quick fix, ~20–30h).
   - F1 remainder: materials -RENAME needs a minimal material table first.
   Est. 50–75h beyond the corpus/owner-blocked half.

3. **Plot styles — F14 [landed 2026-11-28, closed]**. Plot dialog, preview, PUBLISH, plotter
   devices and PDF/PNG/SVG output all work. CTB/STB **binary** style-table reading AND writing now
   work too (`crates/doc/src/ctb.rs`, a thin adapter over the `acadrust` crate's own CTB/STB codec,
   MPL-2.0, used unmodified exactly like `crates/dwg` already does — never the GPL'd `ctbtool`),
   wired into `STYLESMANAGER`'s `load`/`save` (`cmd/layout/plotstyle.rs`): a real `.ctb`/`.stb`
   path is detected by its binary header or extension and decoded/encoded as actual bytes, not
   CADCraft's own JSON text format; `cadcraft-doc` tested round-trip, hostile-input and engine
   integration tests (real file on disk) all pass. One real, documented limitation found and
   handled, not silently wrong: `acadrust` 0.6.6/0.6.8's own writer only serializes
   colour-dependent (`.ctb`) tables (its `to_text()` always reads from `aci_entries`, never
   `named_entries`) — writing a named (`.stb`) table is refused with a clear error rather than
   producing a garbage file; reading an existing `.stb` still works fully. Real system-printer
   output still duplicates H3 in `hardware-parity.md` (not this row's remaining work).

4. **Object snap tracking — Row 1 [already closed 2026-11-23, verify only if something looks
   wrong]**. Re-audited against actual source, not docs: tracking, extension/parallel snaps,
   FROM/M2P/TK, typed overrides and dimensional input on grips were already landed; stale docs
   were the only bug, fixed. If the owner finds a concrete tracking behaviour that's actually
   broken in the running app, treat that as a new bug report, not a reopening of this whole row.

5. **DWG/DXF binary fidelity beyond file exactness (ecosystem depth)**: AutoLISP/plugin-system
   depth (Visual LISP, DCL, reactors — core AutoLISP + SCRIPT already done per `docs/roadmap.md`),
   further blocks/xrefs depth beyond item 1 above, and localization (5% done, ~60–100h, lowest
   priority of this list — only matters once the English-only workflow is solid).

Work the unchecked rows above in order; each still links to its full row (by code: F3, FF5/Top-10
#2, FF3, F14, Row 1) further down this file and in `plan/STATUS.md` for implementation detail.

## Phased execution plan

Working order for the whole backlog, decided 2026-11-21. Each phase gates the next one for a
typical user's trust (small stuff first within a phase, since it compounds fastest); within a
phase, pick the smallest unchecked row first and verify scope by reading the code before trusting
the Est. hours (some are stale). Mark a row `[x]` **in this list** the session it actually lands
(commit SHA in parentheses) — the row itself may still carry extra detail or get removed from its
section below once fully closed. Don't reorder phases; narrowing an estimate or re-ranking inside
a phase is fine.

### Phase 0 — before resuming feature work (do this first)
- [x] Fresh full parity re-audit: completed 2026-11-23 (3 parallel agents re-read actual source,
      not docs prose) — features dimension 41%→43%, ready-for-real-work 38%→41%, mainstream
      28%→30%, essentials 46%→48%. See `docs/target-app-parity.md` and `plan/STATUS.md`. Phase 0
      closed; resuming Phase 1/2/3 work below

### Pending owner requirements (blocked on the owner, not sized yet)
- [x] BOQ (Bill of Quantities) custom workflow: owner's method landed as the `crates/engine/src/boq/`
      PUF sandwich-panel fabrication engine (port of the owner's own `Palen-Suite` repo) plus the
      `BOQPUF` command (`aafb1cf1`, `e24b9d9d`). The "no drawing-geometry reader" gap — a room's
      outline/doors had to be hand-typed as JSON even when already drawn — is closed by
      `crates/engine/src/boq/from_drawing.rs` (2026-12-11, `79eeeed9`/`714726ff`): `BOQPUF`'s
      `room`/`job.rooms[i]` JSON accepts `fromDrawing: {boundary, meta?, doors?, doorTol?, scale?,
      edgeOverrides?, vertexOverrides?}` to read the outline from a closed LWPOLYLINE and the
      room/door numbers from attributed block references, auto-detecting doors by proximity to a
      wall edge when not given explicitly; `edgeOverrides`/`vertexOverrides` state what the drawing
      still can't (shared walls, butt joints, cut corners, through-wall choice, per-edge splits) by
      index, merged onto whatever the boundary/doors produced, without retyping the whole outline;
      any other key alongside `fromDrawing` still overrides that one field. See that file's own doc
      comment for the full drawing convention (CADCraft's own — BOQ has no AutoCAD equivalent to
      follow). This is the original (generic layer-wise) `boq` command's own separate, pre-existing
      area and is unaffected.
- [x] "BOQ Check & Export" button: the owner asked for a click-to-check table plus a one-click
      CSV/Excel export, for cross-checking a BOQ before using it. Landed for the generic `boq`
      command (2026-12-12): `boq`/`boqpuf` both gained `exportXlsx?: path` (a real .xlsx workbook,
      `crates/engine/src/xlsx_export.rs`, `rust_xlsxwriter`, MIT OR Apache-2.0, pure Rust,
      native-only — same disclosed web-build limitation `exportCsv` already had) alongside the
      existing `exportCsv`. Tools ▸ Bill of Quantities (and typing bare `BOQ`) now opens a live
      "BOQ Check & Export" dialog (`crates/ui-egui/src/managers/boq.rs`, wired through
      `managers::route`/`managers::dialog` the same way Dimension Style Manager etc. already work)
      showing the current drawing's layer/length/area/block/cost breakdown in a table, with an
      Export row (path field, CSV/Excel radio, Export button) that just calls `boq` again with
      `exportCsv`/`exportXlsx` — no dialog-local file writing. `BOQPUF` keeps its JSON-only
      workflow (it needs a room/meta/door setup first, not a one-click table); its own CSV/XLSX
      export columns are unchanged otherwise. No AutoCAD precedent for this dialog (BOQ itself has
      none) — original UI, no clean-room citation needed.
- [x] BOQPUF got the same Check & Export dialog (2026-12-12): Tools ▸ PUF Panel BOQ... (and typing
      bare `BOQPUF`) now opens a dialog too, but it cannot run with zero input the way `boq` does
      (a room needs its boundary/meta/door entities first) — it classifies the CURRENT SELECTION
      by entity shape instead (the one closed LWPOLYLINE is `boundary`, the one INSERT with a
      `WALLTH` attribute is `meta`, every other INSERT with a `CLEARW` attribute is a door),
      same AutoCAD convention as "select objects, then run the command". Shows the real shop
      table per block (desc/panel/blank W×L/qty/PPGI/PLY/thk/area/chem weight/skin, same columns
      `insert_tables`/CSV print) and the same Export row as `boq`'s dialog
      (`crates/ui-egui/src/managers/boqpuf.rs`).
- [x] Multi-room/combined BOQPUF (owner: "Jitne rooms ya panels hone, ya combined rooms, to
      sbka bnna chahiye" — whatever rooms/panels exist, combined, must all be in the BOQ):
      the dialog now pairs EVERY closed-polyline boundary in the selection with its own meta
      block (point-in-polygon, nearest centroid as a fallback) and builds one `job.rooms[]` with
      one room per pair — selecting 1, 2 or 20 rooms together produces one combined BOQ across
      all of them (one `blocks[]` entry per room, same as the engine always did for `job`; only
      the dialog's room-discovery was single-room before). A boundary with no matching meta (or
      vice versa) is reported by count, not silently dropped. Doors are never read from the
      selection at all now — `fromDrawing`'s own per-room proximity auto-detect already finds
      the right doors for every room independently, which is simpler and more robust than
      requiring door blocks in the selection too.
- [x] Room Meta Template insert command (2026-12-18): the owner still had to hand-author the
      `meta` block's 8 ATTDEFs (`NAME, H, WALLTH, CEILTH, MODULE, CORNERLEG, MINPANELWIDTH,
      MAXSPLITPIECES`) one at a time before a room could override the shop defaults. New command
      `boqpuf.inserttemplate` (`crates/engine/src/cmd/boqpuf.rs`, Tools ▸ PUF Panel BOQ ▸ Insert
      Meta Template...) defines the block (first use only — later calls just place another
      instance of the same definition) and inserts one reference with every ATTRIB already
      carrying the exact shop default (`crate::boq::default_meta_attribs()`, one source of truth
      shared with `from_drawing`'s own fallback values, so a newly authored block is never out of
      step with what an absent block already means); an optional `attribs` override works the
      same as the plain `insert` command's own. JSON form `{"at": [x,y]}` (immediate, no dialog)
      and a one-click interactive placement factory for menu/toolbar use, mirroring `draw::PointM`.
      Out of scope: only the `meta` block is covered — door blocks (`CLEARW`/`CLEARH`/`MODULEW`,
      etc.) still have no equivalent one-click template and are still hand-authored per the
      drawing convention in `from_drawing.rs`'s own doc comment; a future slice could add a
      `boqpuf.insertdoortemplate` the same way.
- [x] Extra/typed flashing template + a real drawing-read convention for it (2026-12-18): the
      estimator's "extra flashing" escape hatch (`RoomSpec.extra_flashing: Vec<ExtraFlashing>` —
      a gutter, a hanging flashing, a second U somewhere, anything the automatic inner/outer/U
      rule in `boq::flashing::room_flashing` doesn't already cover) previously had NO drawing
      convention at all (JSON-only) and no template command. Closed both gaps:
      - New command `boqpuf.insertflashingtemplate` (`crates/engine/src/cmd/boqpuf.rs`, Tools ▸
        PUF Panel BOQ ▸ Insert Flashing Template..., alias `boqflashtemplate`), same shape as
        `boqpuf.inserttemplate` exactly: defines `BOQPUF_FLASHING` once, then every call inserts
        one more instance with all 5 ATTRIBs (`TYPE, MATERIAL, THICKNESS, WIDTH, LENGTH`)
        pre-filled from `crate::boq::default_flashing_attribs()`. Defaults, all cited from the
        owner's own `Palen-Suite` repo (ground truth, not invented): `TYPE` = "U Flashing" (first/
        most common entry of the full 7-item `FLASHING_TYPES` list now documented on
        `boq::rules::FLASHING_TYPES`, ported from that repo's `core/rules.ts`); `MATERIAL`/
        `THICKNESS` = PPGI/0.4mm, reusing the existing `boq::rules::default_skin()` (no new
        hardcoded duplicate); `WIDTH` = 80mm (`boq::rules::DEFAULT_FLASHING_WIDTH`, the shop's
        flat-strip profile's own flat face, "10x80x10"). `LENGTH` defaults to 0 **on purpose, not
        a real default** — how much flashing to buy is job-specific, measured off the real
        drawing/run, and `room_flashing` already skips any `extra_flashing` row with
        `length <= 0.0`, so an unfilled template silently contributes nothing to the printed BOQ
        instead of a bogus zero-length line; the estimator must still type in the real figure.
      - `crates/engine/src/boq/from_drawing.rs`'s `room_from_drawing` now reads extra flashing
        from the drawing too: an attributed block carrying all 5 tags, given explicitly
        (`DrawingRoomParams.flashing: Option<Vec<Handle>>`, trusted as-is like `meta`) or
        auto-detected (every 5-tag INSERT in the boundary's own space whose insertion point falls
        *inside* the room's own boundary polygon, `cadcraft_geom::point_in_polygon`) becomes one
        `extra_flashing` entry — several blocks in one room each become their own entry, never
        merged/averaged. Zero flashing blocks is not an error (`extra_flashing` stays empty, same
        philosophy as optional `meta`/doors); a present-but-malformed non-numeric THICKNESS/
        WIDTH/LENGTH is a hard `BadNumber` error, matching the existing meta-attribute pattern.
        `boqpuf`'s own `fromDrawing.flashing?: [handle]` JSON field exposes it end to end.
      - The UI's multi-room selection pairing (`crates/ui-egui/src/managers/boqpuf.rs`'s
        `classify_rooms`) was extended (small, low-risk addition, not a UI rewrite) to also
        collect selected 5-tag flashing blocks and pair each to its own best boundary
        (point-in-polygon + nearest-centroid fallback, the same mechanism `meta` already used) —
        a flashing block near 2+ selected rooms now lands in the correct room's own BOQ, not just
        whichever room happens to be first. Doors are still never collected from the UI
        selection (per-room proximity auto-detect already covers that without needing handles).
      Out of scope / explicitly not done: `LENGTH` still has to be measured/typed by the
      estimator — no auto-measurement off drawn geometry (e.g. tracing a polyline's own length)
      exists or was attempted here. `room_from_drawing`'s own single-room auto-detect has no
      "nearest other room" fallback for a flashing block outside every boundary (by design — at
      that single-room layer there is nothing else to fall back to; multi-room fallback pairing
      lives in the UI's `classify_rooms` only, verified by its own
      `flashing_blocks_near_multiple_rooms_pair_to_the_correct_room_by_geometry` test).
- [x] Door Template insert command (2026-12-18): closes the door half of the gap noted just
      above — the owner still had to hand-author a door block's 3 required + 11 optional ATTDEFs
      (`CLEARW, CLEARH, MODULEW`; `LABEL, TYPE, CORE, HAND, SWING, FROMLEFT, FROMRIGHT, FRAME,
      CHQHEIGHT, LIFTABOVEFLOOR, LIFTABOVEGROUND`) one at a time. New command
      `boqpuf.insertdoortemplate` (`crates/engine/src/cmd/boqpuf.rs`, Tools ▸ PUF Panel BOQ ▸
      Insert Door Template..., alias `boqdoortemplate`) defines the `BOQPUF_DOOR` block (first
      use only — later calls just place another instance of the same definition, same dedup as
      the meta template) and inserts one reference with every ATTRIB pre-filled from documented
      shop-standard defaults (`crate::boq::default_door_attribs()`: CLEARW 900mm, CLEARH 2100mm,
      MODULEW 1180mm matching the wall MODULE default, TYPE "Flush Door", CORE "PUF", SWING "IN",
      FRAME 60mm, CHQHEIGHT/LIFTABOVEFLOOR/LIFTABOVEGROUND 0mm; LABEL/HAND/FROMLEFT/FROMRIGHT
      blank — no universal shop default for those, left for the drafter — every number documented
      next to `DEFAULT_DOOR` in `from_drawing.rs`); an optional `attribs` override works the same
      as the meta template's own. Same JSON form `{"at": [x,y], "attribs"?: {...}}` and one-click
      interactive placement factory, generalized from the meta template's own machine
      (`InsertTemplateM` now takes the block/ensure-fn/prompt as fields instead of being a
      meta-only unit struct) rather than duplicating it. Both templates' block definitions are
      independent and coexist in the same drawing. Out of scope, unchanged from before: doors are
      still placed/positioned manually by the drafter on the correct wall — this command only
      pre-fills the ATTRIB values, it does not auto-place a door on a wall edge or detect which
      wall it belongs to (that's `from_drawing`'s own proximity auto-detect, unaffected by this);
      the 3 required tags (`CLEARW`/`CLEARH`/`MODULEW`) remain genuinely required for a real BOQ —
      this template's defaults are a starting point for the drafter to review/override per door,
      not a substitute for checking the actual door being drawn, and `room_from_drawing`'s own
      refusal-on-missing-required-attrib behaviour is unchanged (this template doesn't feed it).

### Phase 1 — small alpha-adjacent stubs (≈1–5h each, no new subsystem)
- [x] F1 (colour books only): -LAYER/-ATTEDIT Colorbook keyword (`48cea109`)
- [ ] F1 (remainder): -RENAME of materials — re-scope first: CADCraft has no material table at
      all, so this needs a minimal named-only table before RENAME can use it (bigger than 1–2h)
- [x] F19 (part): standalone MATCHPROP Settings dialog — landed 2026-11-21 (`70b71ca4`); typing
      the running command's own "Settings" keyword now opens that dialog too — landed 2026-11-24.
      Still open: material/shadow/centre-object settings (see F19 row)
- [x] F20 (part): autosave interval + default save version UI — checked 2026-11-21, already real
      (stale row). Still open: right-click per-context customization, AutoSnap magnet/tooltip
      toggles, drawing-area element colours, named profile import/export
- [x] F4: re-verified 2026-11-24 (`82fca28b`) — both sub-items were already closed by earlier
      commits, row was stale: DWG-vs-DXF autosave format is a deliberate, tested decision
      (`11e0107d`, `engine/src/autosave.rs::format_hint`/`write_file`), and RECOVER already has its
      own salvage reader strictly separate from OPEN (`fb756b06`, `io/src/recovery.rs`). Added
      hostile/corrupt-input unit tests directly in `io/src/recovery.rs` (binary DWG/DXF signatures,
      oversized input, malformed tag streams) that were missing at the crate level
- [x] FF3 (part): command-line SAVEAS format prompt (-SAVEAS) — landed `3542d622`. Still open: no
      R14 DWG / R12 DXF output; the native OS Save dialog can't pick a version per file (rfd
      doesn't report which filter the user picked; a custom in-app dialog would be needed). The
      R14/R12 remainder re-checked 2026-11-24: confirmed a genuine new subsystem (version-gating
      every entity/feature across the ~1800-line `io/src/dxf_write.rs`), not the hoped-for 1–2h
      slice — not blocked by `acadrust` (DWG bridge only needs valid R2000+ DXF in; our own DXF
      writer is what stops at R2000, see `dxf/src/version.rs`). Skipped this session per the
      owner's direction; revisit as its own sized task, not a Phase 1 stub.
- [x] FF4: Johab/DOS code pages on save — already worked (stale row; proved with a test, `e515d885`)
- [x] U10: next SETVAR batch — 16 more variables landed 2026-11-21 (`c537966a`), 167→183 of
      ~1,000. Most of what's left is genuinely 3D-only (F24), so this item is low-priority to
      revisit further
- [x] S4: remaining open correctness item (#134, browser plot shows raw PDF bytes) — checked
      2026-11-21, already fixed (see S4 row); P1 updated too
- [ ] U13: `.dxf` from Finder fails to open on macOS (#158) — diagnosed 2026-11-23 (code read, no
      Mac to verify): cold-launch argv path is correct; the gap is almost certainly the
      already-running-app Apple Event (`application:openFile:`) that nothing in this repo or its
      winit fork subscribes to. See the detailed row below for what a fix needs.

### Phase 2 — alpha-gate rows, medium (≈4–25h each)
- [x] F14 (Plot area: View): PLOT/the Plot dialog's "What to plot" offered Extents/Display/Limits/
      Window but not AutoCAD's fifth plot area, View, even though named views (VIEW/`view.save`,
      their own centre/width/height) already existed — `plotArea: "view"` now resolves a named
      model-space view by name into the same window the plotter already uses (`run_plot`'s
      `plot_window`), and the Plot dialog's own Plot area combo shows a view-name combo backed by
      the drawing's model-space named views (paper-space views of the same name are excluded, since
      a model-space PLOT must not silently pick up a layout's own saved view). Proved end to end:
      an engine test plots a real saved view's own bounds (not another saved view's) through the
      actual `plot` command, and a UI test drives the real dialog's own comboboxes — picks "View",
      then a specific named view, then OK — asserting the resulting plotted window. Re-checked
      2026-12-26, see F14 row. Still open: a dedicated system-printer/plotter-driver backend beyond
      CTB/STB (duplicates H3), and shaded/rendered-viewport plotting (disclosed
      disabled stub — this build has no 3D visual styles/renderer to back real options)
- [x] F14 (Plot stamp): AutoCAD's PLOTSTAMP (a small line of identifying text in a sheet corner,
      "Plot stamp on" plus a field/corner/height checklist) had no equivalent at all. `plot` and
      `exportpdf` gained `plotStamp: {on, drawingName?, layout?, device?, paperSize?, scale?,
      corner?, height?}`; the drawing-name/layout/device/paper-size/scale fields join into one
      line (AutoCAD's own layout), a device named "None" and an unset drawing name are simply
      omitted rather than printed blank, and the text itself is drawn directly on the plotted
      page in points (independent of model/paper scale) with CADCraft's own single-stroke font —
      no TrueType dependency, no glyph outlines to embed. The real Plot dialog's "Plot stamp on"
      checkbox reveals the same settings a user would expect (fields, a 4-corner location combo,
      text height), wired through to the real `plot` command. PDF only for this slice; PNG and
      SVG plots build their own display lists separately and don't carry it yet. Proved against
      real plotted PDF bytes (`crates/io/tests/plot_stamp.rs`: content grows only when the stamp
      has something to show, a different corner moves it, a device named "None" is skipped, hostile
      corner/height/text inputs never panic), the real `plot` command (`cmd/layout.rs`'s
      `plot_stamp_option_reaches_the_plot_hook_unchanged`), and a click-through of the real Plot
      dialog checkbox/corner combo (`managers.rs`'s `plot_stamp_checkbox_reveals_its_settings_and_
      builds_the_real_plot_option`). F14 itself is still open: a dedicated system-printer/
      plotter-driver backend beyond CTB/STB (duplicates H3), PNG/SVG plot-stamp parity, and
      shaded/rendered-viewport plotting (disclosed disabled stub) remain
- [x] F2 (part): XCLIP command/data model landed 2026-11-21 (`50800087`) — rectangular, polygonal,
      picked-polyline boundaries, ON/OFF/Delete/Invert/Generate Polyline, undo/redo and JSON.
      Still open: canvas/plot rendering of the clip, DXF/DWG `SPATIAL_FILTER` persistence (see F2
      row), plus the original REFEDIT-in-place/nested-picking/banner/ATTSYNC items below
- [x] Row 1 (precision input) **[alpha blocker]**: re-audited against actual source 2026-11-23 —
      object snap tracking/extension/parallel, FROM/M2P/TK, typed snap overrides and dimensional
      input on grips were all already landed (the docs, not the code, were stale); the one real
      gap was `'CAL` only echoing its result instead of answering the prompt it interrupted,
      fixed `43d5291b`. Row closed
- [x] F5 (part): polar array Items/Angle Between count grips confirmed already wired end to end
      (UI, engine and doc model each already had them, just never exercised together) — added
      the missing integration test and fixed the stale "no count grips" UI comment, 2026-11-24
      (see F5 row). Still open: ARRAYPATH associativity, ARRAYEDIT item deletion/key points
      (rectangular array count grips landed 0cd16276)
- [x] F7 (part): Dimension Style Manager dialog landed — style list, Set Current/New, ~45 of 65
      fields as number/checkbox/text-style controls, reusing the existing `dimstyle` command
      (engine side was already complete) — 2026-11-24 (see F7 row). Still open: colour/block-name/
      linetype/lineweight pickers (11 fields), AutoCAD's 7-tab layout instead of one flat list,
      smart DIM, DIMUPT/DIMTXTDIRECTION, jog height/break size as style settings
- [x] F10 (part): MLEADERSTYLE's dialog gained annotative/block/blockScale/blockCenter fields
      that the engine/doc model already had but the dialog never exposed — 2026-11-24, and
      blockAttribs (dynamic key/value table, `Field::KeyValueTable`) — 2026-12-15, re-verified
      2026-12-19 (see F10 row). Still open: multileader collection landing/block model

### Phase 3 — big alpha blockers (≈30–90h each; scope and split into sub-PRs before starting)
- [x] Top-10 #1 **[alpha blocker, found already done]**: lossless DWG save through acadrust.
      2026-11-24 — first attempt was wrong, corrected the same session (see below), so trust
      this version. First pass wrote a diagnostic test with hand-built `ForeignExtra`/
      `Foreign::objects` fixtures (an xdict pointing straight at a raw "XRECORD" object instead
      of a `DICTIONARY`, an orphan custom-class object with no owner/dictionary entry) and
      concluded entity xdict/reactors/colour-books/custom-class objects were lost through DWG.
      That was a false negative caused by malformed, unrealistic synthetic fixtures, not a real
      product gap — proven by `crates/io/tests/it/roundtrip_audit.rs`'s existing, much more
      careful tests (`extension_dictionaries_on_entities_and_table_records_are_kept`,
      `dwg_keeps_extension_dictionaries_xrecords_and_entity_xdata`,
      `true_colours_and_colour_books_are_kept`, `foreign_xdata_on_entities_tables_and_blocks_is_kept`,
      `unknown_objects_in_named_and_nested_dictionaries_are_kept`,
      `unknown_entities_in_model_paper_and_blocks_are_kept`), all run against BOTH a DXF and a
      DWG save of the same realistic fixture (built by parsing real DXF text, not hand-built
      structs) and all passing on today's unmodified code. An attempted "fix" (threading
      `Foreign::entities` into `dxf_write.rs`'s `common`/`common_x`/`layer_and_props`) was
      reverted after it broke 10 of these already-passing tests by double-writing data that a
      pre-existing mechanism (`dxf_raw.rs`'s `entity_extra`/`finish` raw-tag rewriting pass,
      which already threads `Foreign::entities` through after the structured writer runs) already
      handles correctly. **Net finding: this row's entity-level scope (xdata, xdict, reactors,
      colour books, custom-class objects/CLASS records) is already fully implemented and tested,
      not a real gap.** If anything is still missing here, it is narrower than the row's original
      wording suggested and needs a fresh, carefully-fixture-built test (reuse `roundtrip_audit.rs`'s
      `fixture()`/`saves()` pattern, not hand-built `ForeignExtra` literals) before any more code
      is written against it — don't trust a synthetic round-trip test that doesn't go through the
      real DXF reader first.
- [x] Top-10 #2 **[alpha blocker, agent half landed 2026-11-24]**: `cargo xtask corpus` runs a
      real open→save→reopen check (DXF and DWG) against `CADCRAFT_CORPUS_DIR`, verified against
      synthetic files — no-op when unset, never fails CI. Still needs the human owner: real
      licensed files in `storytold/cadcraft-corpus`, and the AutoCAD black-box check (see FF5)
- [ ] Top-10 #3: exact ellipse/spline geometry (intersections, offsets, closest points). Re-
      checked 2026-11-24: "bulge-aware polyline offset" in this row's own wording is stale —
      `cmd/modify.rs::offset_polyline` already offsets each polyline segment exactly (arcs via
      `Segment::offset`'s concentric-circle math, not tessellation) and converts the result back
      to an exact bulge, proven by the existing test `offset_polyline_arc_bulge_follows_joined_endpoints`
      (checks the offset arc's exact centre and radius). Confirmed NOT stale: ellipse/spline
      offset genuinely still comes out as a tessellated polyline approximation — confirmed by
      `offset_elliptical_arc_follows_picked_side`, which can only assert the result's bounds to
      within 0.05 units because it IS a polyline, not an exact ellipse. Landed 2026-11-24:
      `Ellipse::closest` (`crates/geom/src/curve.rs`) is now exact, not tessellated — Newton's
      method on the parametric angle from `param_of`'s initial guess, trimmed-arc endpoint
      fallback like `Arc::closest`, and a safe never-regress fallback to the old tessellated
      search if Newton doesn't land at least as close (3 new tests, one verified independently
      via the gradient-parallel-to-normal optimality condition, one via the trivial circle
      special case). This is used by OSNAP's nearest/closest-point queries. Landed 2026-11-24:
      `line_ellipse` (`crates/geom/src/intersect.rs`) is also now exact — an affine map (scale
      each axis to 1) turns the ellipse into a unit circle and the line into another line,
      preserving its parameter exactly, so `line_circle` on the transformed pair gives the roots
      directly; each hit's local angle IS the ellipse's own parameter, so trimming to a partial
      arc's sweep needs no re-derivation. 3 new tests (an analytic axis-aligned case, a tangent,
      an arc-sweep filter). Consumer wiring, 2026-11-24: OSNAP INT/APP now uses
      `line_ellipse` for finite line-segment/ellipse pairs in either drawing order, filtering
      the line parameter to its finite extent and retaining the ellipse's arc sweep. These
      pairs bypass chord intersections entirely so a closer approximate candidate cannot beat
      the actual crossing. Regression coverage includes both roots, INT/APP/combined modes,
      finite-segment limits, trimmed arcs, tangency and an endpoint crossing. Other primitive
      pair types still use the existing path; rays/xlines, INTERSECT and TRIM/EXTEND remain
      unwired at the time, now also closed for TRIM/EXTEND, 2026-11-24: trim()/extend()
      (`crates/engine/src/cmd/modify.rs`) use `line_ellipse` exactly for a LINE trimmed or
      extended across an ELLIPSE cutting edge. Unlike OSNAP's wiring, this one EXCLUDES the
      chord candidates for that specific pair rather than adding the exact one alongside them
      (`edge_segments_ex(..., skip_ellipses)`) -- trim/extend's own selection picks whichever
      candidate is numerically closest to the pick/ray (not cursor-distance ranked like OSNAP),
      so an additive merge let a near-duplicate chord approximation beat the exact value; a
      failing test caught this before it shipped. Also discovered, already fine, not changed:
      trimming/extending an ELLIPSE object itself against a LINE/ARC cutting edge
      (`modify2.rs`'s `hits_on`/`refine_hit`) was already effectively exact via bisection
      against the real curve and the cutting edge's exact `side_of()`. Still chord-only: an
      ellipse cutting edge against a trimmed ARC/CIRCLE, and any pair where both objects are
      curves (ellipse∩ellipse, spline∩anything). The experimental sampled ellipse-circle solver
      was removed, not shipped: a sign-change-only search is not a complete intersection solver
      (tangencies/close roots). `Ellipse::closest` is also wired into OSNAP NEA (`73547530`),
      but the additive NEA candidate path and the geometry routine's tessellated fallback still
      need review before claiming every returned hit lies on the actual ellipse. The original
      NEA regression covers one exterior cursor only. Still open: ellipse/spline offsets,
      ellipse-circle, ellipse-ellipse and spline intersections, and the remaining consumer
      wiring (rays/xlines -- now also done, `bd893497`: OSNAP INT/APP's exact line_ellipse pairing covers
      Prim::Infinite the same way as finite segments; ARC/CIRCLE-trimmed-by-ellipse and any
      curve-curve pair remain). **Session verdict, 2026-11-24: the line∩ellipse slice of Top-10
      #3 is now substantially done** (closest-point, line intersection, and wiring into OSNAP
      NEA/INT/APP for segments+xline/ray, and TRIM/EXTEND for lines) -- all additive/exclusive
      merge-strategy bugs found and fixed, full engine suite green at every landed commit. The
      user explicitly chose to stop here rather than push into the three remaining items, each
      individually large and correctness-risky enough to need its own dedicated multi-session
      effort, not a rushed add-on to this one:
      - circle∩ellipse and ellipse∩ellipse exact intersection need a robust quartic-equation
        solver (no closed form as simple as `line_ellipse`'s affine trick) -- a naive/unproven
        solver risks silently wrong intersection points, a serious correctness bug for a CAD app
        with the project's own `#![deny(clippy::unwrap_used, ...)]` and never-panic bar.
      - any spline intersection (spline vs anything) is a genuinely hard CAD-kernel problem
        (NURBS curve-curve intersection, typically recursive subdivision/clipping in real
        kernels) -- multi-day effort even in mature commercial kernels.
      - ellipse/spline OFFSET curves are a different kind of problem again (producing a new
        curve, not just intersection points) and don't reduce to the root-finding work above.
      Pick up any of these three only with dedicated session time budgeted for research,
      implementation and extensive correctness testing -- not as a quick continuation.
      **Session, 2026-12-14 (subagent/exact-geometry): all three remaining geometry primitives
      landed in `crates/geom`** -- `ellipse_ellipse`, `ellipse_spline` and `spline_spline`
      (`curve_intersect.rs`) plus `Ellipse::offset_curve`/`Spline::offset_curve`
      (`offset_curve.rs`). Approach actually used (the "Newton-refine from a tessellated
      estimate" option this row itself flagged as acceptable, not the quartic-resultant one):
      an ellipse converts losslessly to a rational quadratic B-spline (`Spline::from_ellipse`,
      already exact and already tested by `nurbs.rs`'s `conic_arcs_are_exact`), so
      ellipse∩ellipse and ellipse∩spline both reduce to the one general spline∩spline problem --
      recursive Bézier subdivision with control-polygon bounding-box rejection (an exact,
      industry-standard curve-curve intersection method, not "more segments"), converging each
      candidate to machine precision with a two-variable Newton polish on the curves' own exact
      derivatives. Proved against known analytic cases: two circles-as-ellipses at a known
      3-4-5 crossing, a tangent pair, a non-intersecting pair, two identical (coincident)
      ellipses correctly reporting no discrete intersections (same convention `circle_circle`
      already uses for identical circles), two ellipses crossing at an algebraically-checked
      point, an ellipse crossing a straight-line spline at a known point and at a tangency, and
      two crossing line-splines -- 9 new tests in `curve_intersect.rs`, all independently
      verified (e.g. each hit's recovered ellipse/spline parameter is checked to re-evaluate to
      the same point). Offsets: the true analytic offset of an ellipse is in general a quartic
      algebraic curve (not an ellipse -- a circle is the one exception, tested), and a NURBS
      offset is in general not even rational (Farouki & Neff); both are honestly documented as
      such in `offset_curve.rs`'s module doc, and both use the same adaptive-sample-the-exact-
      formula-then-fit-a-B-spline-within-tolerance approach, the accepted practice in mainstream
      CAD kernels for exactly this reason. Proved with a circle-stays-a-circle case (the offset
      of a circle *is* exact), a brute-force-angular-scan independent nearest-point check on a
      genuinely elliptical case, an elliptical arc's trimmed endpoints, a straight line spline's
      exact perpendicular offset, and a circular-arc spline's offset matching its known radius --
      6 new tests in `offset_curve.rs`. Both modules also carry a dedicated hostile-input test
      (NaN/infinite/zero-length/negative-ratio ellipses and splines, NaN weights, NaN knots,
      extreme `d`/`tol`) proving no panic, matching the project's `hostile_params_never_panic`
      pattern. All work is bounded against hostile/degenerate/coincident input: a shared node
      budget (200,000) and candidate cap (512) on the subdivision search, and a shared sample
      budget (65,536) plus depth cap (24) on the offset sampler, so pathological or fully
      overlapping curves return a capped-but-safe result rather than hanging; discovered along
      the way (not fixed, out of this row's scope and already independently tested/shipped):
      `Ellipse::closest` (landed 2026-11-24, see above) returns a measurably wrong (too-small)
      distance for at least one off-centre, non-circular, eccentric ellipse case -- confirmed by
      an independent brute-force angular scan in this session's own tests, which is why the new
      offset tests verify nearest-point distance by brute-force scan rather than by calling
      `Ellipse::closest`. **Still open, and why this row isn't closed yet:** none of the engine
      consumers (OSNAP, TRIM/EXTEND, the OFFSET command) have been wired to the new
      `ellipse_ellipse`/`ellipse_spline`/`spline_spline`/`offset_curve` functions -- they exist
      and are proven correct in `crates/geom` but nothing outside it calls them yet (deliberately
      out of scope for this session: the engine/doc crates were other agents' concurrent work);
      and the `Ellipse::closest` inaccuracy above needs its own investigation before anything
      downstream trusts it on eccentric ellipses.
- [ ] Top-10 #4 / F3 **[alpha blocker]** (partial, 2026-11-27): BPARAMETER/BACTIONTOOL author
      either a Linear parameter + paired Stretch action, a Point parameter + paired Move action,
      a Visibility parameter with named states (no action), or a Rotation parameter + paired
      Rotate action, proved by real DXF byte round trips and working grips/property switches
      afterwards. Every other parameter/action type and a real authoring UI still remain — see
      the F3 row
- [x] FF6 **[found already done]**: DWG throughput's UI-freeze half already fixed (background
      thread, `opening.rs`, issue #694); raw acadrust decode speed itself can't be improved here

### Phase 4 — beta checklist (everything else `docs/roadmap.md`'s beta section lists)
- [ ] Annotation depth: remaining F7/F9/F10/F12 items, tables (F11), fields
- [ ] Blocks/xrefs/dynamic blocks/groups/attributes: remaining F2/F3/F17 items after phase 2/3
- [ ] Plot styles/preview/PUBLISH remainder (F14 leftovers not in phase 2)
- [ ] File formats: FF2, FF7–FF14 (multileader overrides, SHX fonts, PDF import, other exchange
      formats, DWG-in-web, pre-R13)
- [ ] Stability: S5 (no command smoke sweep), broader geometry fuzzing
- [ ] Platforms: P1–P3 remainder
- [ ] UI/UX: remaining U rows not already in phase 1/2 (U1, U2/U8/U9 if any remain, U6, U7)

### Phase 5 — post-beta / full parity (largest; each is its own multi-month effort)
- [ ] M11 / 3D: UCS, orbit, visual styles, solids, surfaces, meshes, sections, rendering
      (300–450h, needs `plan/adr/0001` geometry-library decisions)
- [ ] E1/E5: AutoLISP beyond the core (Visual LISP ActiveX, DCL, reactors), CUI session
      persistence
- [ ] F23: Sheet Set Manager, eTransmit, Share, Traces, Markup Import, Activity Insights
- [ ] L1–L4: localization catalogs beyond German/Ukrainian, complex-script shaping, IME
- [ ] A1–A3: AI features (Smart Blocks equivalent, in-app assistant beyond MCP, Markup Assist)

## Top 10 across everything

| # | Gap | Why it ranks here | Est. | Doc |
|---|---|---|---|---|
| 1 | **[alpha blocker]** **Native unsupported DWG fidelity remains incomplete**. Safety subset implemented 2026-12-02: unsupported custom entities/owned objects without compatible raw DWG payload now reject serialization instead of being deleted to produce a successful save. Native preservation and losses during initial decoding remain unresolved; DXF is the custom-tag-preserving fallback. Supported xdata/dictionaries/colour-book metadata already round-trip. | Protect drawings first; rejecting a lossy save is not native interoperability | Not re-estimated | [file formats](file-format-parity.md) |
| 2 | **[alpha blocker]** **No real-file test corpus and no check in AutoCAD** | All 36 file tests are synthetic; nobody has verified a CADCraft DWG/DXF opens cleanly in AutoCAD | 10–15 + human | [file formats](file-format-parity.md#tests) |
| 3 | **[resolved 2026-12-14, re-confirmed 2026-01-02]** Ellipse and spline geometry exactness: this row's own title ("tessellated intersections/offsets/closest points; polyline offset ignores bulges") was stale. `crates/geom/src/offset_curve.rs` (`1189b00a2`) already gives ellipses and splines a real analytic offset curve (a B-spline fit to the exact offset formula, adaptively sampled — not a tessellated-polyline chord), wired into the engine's `offset_kind` (`crates/engine/src/cmd/modify.rs`) for both entity types; falls back to the old tessellate-then-chord approximation only on a genuinely degenerate curve (zero/non-finite axis), never a panic either way. Ellipse/spline *closest point* (`Curve::closest`/`closest_exact` in `crates/geom/src/curve.rs`) is Newton-refined to the true analytic minimum, with the same tessellated-search fallback only on convergence failure. Polyline offset already recomputes each arc segment's own bulge from its joined endpoints' sweep (`crates/engine/src/cmd/modify.rs::offset_polyline`), not a straight chord. Re-confirmed this round by independently re-running every relevant suite fresh: `cargo test -p cadcraft-geom offset_curve` (6/6), `cargo test -p cadcraft-engine --lib cmd::modify2::tests::offset_polyline_arc_bulge_follows_joined_endpoints` (1/1) — both green. No remaining work on this row | — | 0 — row closed | [geometry](geometry-parity.md) |
| 4 | **[resolved — alpha blocker lifted 2026-12-30b/c, re-confirmed 2026-01-02]** **Dynamic blocks, REFEDIT and in-place xref editing all work, including general graph editing** (this row's own title text was badly stale — it predates most of F3/F2's history below, which already landed: dynamic-block authoring of every parameter/action kind, saved-graph add/remove/rewire with real UI, xref REFEDIT/REFSET/REFCLOSE writing back to the source file, XCLIP persisted in DXF/DWG 2000+). See F2/F3 below for full detail; only disclosed non-blocking residuals remain (Lookup column-level editing, MINSERT shared clip boundaries, inverted-clip native interop) | — | 0 — row closed | [features](#features) |

## Features

| # | Gap | Evidence | User impact | Est. |
|---|---|---|---|---|
| F1 | **[alpha blocker]** Prompt options that still print "not available yet": -RENAME of materials (CADCraft has no material table at all yet, a 3D/F24-adjacent gap). Colour books in -LAYER/-ATTEDIT Color now resolve real colours (cadcraft_color::COLOR_BOOKS, one originally-named book since Pantone/RAL are proprietary, 2026-11-21); -ATTEDIT one-at-a-time Position, Height, Angle and Style, and -RENAME of plot styles and viewport configurations landed, 2026-11-17). SPLINEDIT Join, Edit vertex Add and Elevate order (#559), PEDIT Edit vertex and the other SPLINEDIT options (#558) done: Edit vertex Tangent directions last for the PEDIT session only (LWPOLYLINE stores none). Control-vertex (CV) editing re-verified 2026-12-19: SPLINEDIT's `vertexmove`/`vertexadd`/`vertexdelete`/`weight`/`elevate` (JSON and command-line Edit vertex submenu) and canvas grip dragging of control points were already real, not stubbed — confirmed by reading `crates/engine/src/cmd/modify2/splinedit.rs`, `crates/doc/src/entity.rs`'s `grips()`/`EntityKind::Spline` grip-move case, and `crates/io/src/dxf_{read,write}.rs`'s group 10/11/40/41 control-point/weight codes; only gap closed this session was test coverage: added `splinedit_control_vertex_edits_round_trip_through_dxf` (a move+weight+add+delete sequence proven byte-for-byte through a real DXF save/reopen, control points, weights and curve shape all checked) and two hostile-input tests, `splinedit_vertex_options_reject_out_of_range_indices_without_panicking` and `splinedit_refuses_to_shrink_a_degenerate_spline_below_its_minimum`, plus `spline_cv_caps_a_huge_control_point_array_instead_of_hanging` (200,000-point input rejected, not iterated) in `crates/engine/tests/it/pedit_splinedit.rs`. The one real remaining CV gap is that `SPLINE`'s own `Method > CV` interactive handoff (`crates/engine/src/cmd/draw.rs`'s `SplineM`) still carries a defensive `"CV: not available yet"` fallback for when `spline.cv`'s interactive factory is missing — currently dead code since `spline.cv` is registered with one, left as a last-resort guard rather than removed. MTEXT Dynamic/Static columns done (#547). SPLINE, MTEXT and MLEADER options done (#408): SPLINE Object fits the polyline's vertices (no spline frame is kept) (STRETCH polygon, CP and WP, and fence selection done; TRIM/EXTEND, PLINE arc mode and Length, XLINE done (#397); OFFSET, ROTATE and FILLET options done earlier) | `cmd/blocks/attedit.rs`, `cmd/layer/prompts.rs`, `cmd/props/rename.rs`, `crates/color/src/lib.rs` | Low: the most-used commands are done | 1–2 |
| F2 | XREF editing in place and clipping: XCLIP landed 2026-11-21 (`cmd/blocks/xclip.rs`) — rectangular, polygonal and picked-polyline boundaries, ON/OFF/Delete/Invert/Generate Polyline, clip-depth metadata, survives undo/redo and JSON round-trip; **clipped geometry is now genuinely hidden on both the canvas and plot/export (PNG/SVG/PDF), landed 2026-11-28** (`crates/render/src/clip.rs`'s `PolyClip` gained INVERT support and `crates/render/src/lib.rs::insert` clips a block reference's expanded contents through it before merging into the display list, mirroring the existing layout-viewport clip pattern per `docs/xclip.md`'s own intended-reuse note; `crates/ui-egui/src/canvas/*` needed zero changes since it already consumes the same shared `cadcraft_render::build`/`build_plot` pipeline). Rectangle and polygon boundaries, INVERT, and a degenerate/hostile boundary (falls back to drawing the reference whole, never panics) are covered; still open: MINSERT array copies share one clip boundary rather than per-copy ones (matches real AutoCAD); clipped content's plot-style end/join/fill pen (CTB/STB) now applies the same way unclipped content's does — closed this session (`crates/render/src/lib.rs::append_insert_clipped` carries `DisplayList::pens` through the clip, replicated per clipped piece, same as an unclipped primitive, proved by `crates/render/tests/it/xclip.rs` and a PDF-export test in `crates/io/tests/it/xclip_plot_style.rs` for both a whole surviving piece and one actually cut by the boundary). PDF real-text glyph substitution for XCLIP'd block-reference content — closed 2026-12-22: `append_insert_clipped` now ports the same whole/cut per-glyph tracking `take_viewport_layers` already used for a layout viewport's clip (comparing a clipped primitive's resulting vertex count and bounds against the glyph's own, recorded when it was drawn), instead of reimplementing it. A glyph the XCLIP boundary leaves untouched keeps its `DisplayList::texts` entry and so still writes as real, selectable PDF text; a glyph the boundary genuinely cuts still degrades to plain filled geometry exactly as before (the same fallback a viewport clip already used, `PlotText::CLIPPED`). Proved by three new tests in `crates/io/tests/pdf_text.rs`: `whole_glyph_inside_an_xclipped_block_reference_stays_real_text` (a glyph the boundary doesn't touch is written with `Tj`, no fallback fill), `glyph_straddling_the_xclip_boundary_still_degrades_to_geometry` (a glyph the boundary cuts through stays a filled outline, no `Tj`), and `hostile_xclip_boundary_with_text_never_panics` (a zero-area and a too-short/collinear clip boundary around text never panic, both falling back to drawing the block whole, matching `insert_clip_poly`'s existing validation). This closes only the real-text/glyph sub-item disclosed in this row; MINSERT array copies sharing one clip boundary (above) and native inverted-boundary DXF/DWG interoperability (below) are separate, still-open items this session did not touch. Native normal DXF/DWG/DWT 2000+ `SPATIAL_FILTER` persistence is implemented (2026-12-02), with transformed geometry, ON/OFF, depth metadata, ownership and repeated-save tests. Checked native saves reject inverted boundaries and clipped R12/R14 output; inverted-file interoperability, tilted/nonzero-origin planes and 3D depth rendering remain open (see `docs/xclip.md`). REFEDIT, REFSET and REFCLOSE edit a block reference in place (working set, faded rest of the block, everything else locked, save or discard; #813). Picking a reference nested inside another one landed 2026-12-07: a pick point that lands on more than one nesting level walks the chain (bounded by `MAX_BLOCK_DEPTH`, never revisiting a block already on the path), the interactive command lists the levels outermost-first and a number picks one (`cmd/blocks/refedit.rs`'s `nested_levels`/`finish_edit`, the JSON form taking an optional world `point` and 1-based `level`, defaulting to the outermost — unchanged from before); everything between the hidden top reference and the chosen level stands as permanent faded background (`RefEdit::chain_ghosts`), never part of any working set. **Editing an xref in place landed 2026-12-11**: REFEDIT no longer refuses an xref outright — it reads the xref's own source DXF/DWG file, presents it as the normal working set, and REFCLOSE Save writes the edit back into *that source file on disk* (atomic write, reverses the import-time symbol rename, refuses rather than writing a dangling block reference) before reconciling the host's own cached copy the same way an ordinary block already was; Discard leaves the source file provably untouched (`crates/engine/tests/refedit_xref.rs`'s dedicated byte-for-byte test). Scope: only direct REFEDIT of the xref reference itself — nesting *into* an xref still stops (unchanged). Left: a dimmed look for the locked drawing and a banner with Save and Discard, attribute sync of other references (ATTSYNC). XATTACH, the External References palette, -XREF (Bind/Detach/Path/Unload/Reload/Overlay), XBIND, XOPEN, overlays, relative paths and loading at open are done (#525). Unloaded state and xref-layer overrides last only for the session | `cmd/blocks/xref.rs`, `cmd/blocks/xclip.rs` | Medium: normal clips are visible and persist; inverted-file interoperability remains open | 10–18 |
| F3 | **[alpha blocker resolved 2026-12-30b/c, re-confirmed 2026-01-02 — see `docs/roadmap.md#alpha-gate`]** General dynamic-block graph editing (add/remove/rewire parameters and actions freely after initial authoring, the row's long-named remaining item) is now real: `bparameter.remove {node, cascade}`, `bactiontool.remove {node}` and `bactiontool.rewire {node, target}` operate on the saved graph in place (no `BlockEdit` data-model restructure needed after all — they bypass its single-pending-slot entirely), each with real Block Authoring Palette UI and passing tests (engine: `crates/engine/tests/bparam_graph_editing.rs`, 16/16; UI: `crates/ui-egui/tests/it/bedit_remove_rewire.rs`, 4/4 `egui_kittest` pointer-driven). Only Lookup tables' own column-level structure (vs. row data, already editable) still requires remove+re-author rather than in-place rewiring — a narrow, disclosed, non-blocking residual on an already-rare dynamic-block feature. Historical record below, predating this resolution: `ActionKind::Rotate`/`Scale` gained an additive `base_connection: Option<i32>` field (`None` for every action saved before this change, byte-identical default, proved by a dedicated regression plus the full pre-existing suite staying green unmodified): `AcDbBlockActionWithBasePt`'s own 280 flag plus its 92/301 ("X connection")/93/302 ("Y connection") pair, confirmed independently by two sources — a real, MIT-licensed `BlockActionBasePt.cs` from `DomCR/ACadSharp` on GitHub (licence confirmed via the GitHub API before reading, clean-room) and the `acadrust` crate (MPL-2.0, an existing unmodified workspace dependency)'s own `BlockActionWithBasePoint.dependent: bool` read from the same 280 group; the two sources disagree on whether 1011 or 1012 is the "current" vs. "cached" point, but agree on 280/92/93/301/302, which is all this field reads or writes (1011/1012 untouched by this change). `apply.rs`'s `resolved_base` re-derives the actual pivot at evaluation time from the connected parameter's own current point when set, else returns the stored fixed `base` unchanged — never a panic on a dangling/malformed connection, always falling back to the fixed base. `BACTIONTOOL`'s existing-node JSON form gained `baseConnection` (an i32 node id to set it, `null` to clear it, absent to leave it untouched), validated against the block's own parameter nodes. Five new engine-level tests: default-is-`None` backward-compat, a real moving-pivot evaluation proven with `cadcraft_geom`'s own rotate/scale primitives (not hand-derived numbers) including the pivot moving again after the connected point itself moves, hostile/malformed `baseConnection` input (non-integer, dangling node, non-Rotate/Scale action) refusing cleanly without mutation, and a DXF set/clear round trip. No canvas affordance yet (deferred per the task's own "only if time remains" ordering) — the JSON path and data model are the whole of what a future session would need to wire a grip to. Dynamic-block authoring remains beta overall. Parameter/action pairs per block now include Linear+Stretch/Scale, Point+Move, Rotation+Rotate, Flip+Flip, XY+Move/Array, Polar+Move/PolarStretch, Alignment (no action), BasePoint (no action), or Visibility with named states and no action. Linear placement and Stretch/Scale/Move/Rotate/Flip action selection have interactive prompt machines (Scale is a keyword at the first Stretch-frame prompt); other authoring uses JSON. 2026-12-07: Rotation placement is now also interactive (`bparameter.rotation`, `RotationParameterM`), paired with BACTIONTOOL's already-existing interactive Rotate selection; Point/Flip/XY/Visibility placement remain JSON-only (XY/Polar gained their own interactive commands/menu entries later, see below). 2026-12-17: Point, Flip and BasePoint closed the same gap — `bparameter` only ever defaulted to `type:"linear"`, so these three had no command, no menu item (`Tools > Block Editor > Parameter`) and no interactive canvas placement of their own; JSON with hand-typed coordinates was the only way to author one. `bparameter.point`/`bparameter.flip`/`bparameter.basepoint` (`PointParameterM`/`FlipParameterM`/`BasePointParameterM`, one/two-click prompt machines mirroring XY/Polar's own shape) now give each a real menu entry and canvas placement, pairing with BACTIONTOOL's existing Move/Flip select-only action tools (BasePoint pairs with none, like Alignment). 48 engine-level tests (placement/preview, BSAVE/BCLOSE, real DXF round trip, grip drag/property-set proving only the paired selection moves, escape/retry, outside-BEDIT refusal). Left in this trio: no grip-drag test for Flip's own toggle grip specifically (covered via `set_property` instead), Visibility and Lookup still have no interactive placement (they need a states-list/table UI, a materially bigger piece than a one/two-point prompt machine). 2026-12-17b: Lookup's own `at` placement is now interactive too (`bparameter.lookup`, `LookupParameterM`, single click, mirroring `PointParameterM`/`BasePointParameterM`'s shape) with a real `Tools > Block Editor > Parameter > Lookup` menu entry; its paired input Linear parameter and row table still travel only through the existing structured `BACTIONTOOL type:"lookup"` JSON call (disclosed, same scope split Array/Lookup authoring already used elsewhere in this row) — no interactive prompt machine for those yet. Visibility remains entirely JSON-only (no `bparameter.visibility` command, no menu entry, no interactive `at` placement): its `states`/`controlled` genuinely need a structured follow-on beyond a plain point click, so this slice deliberately left it for a dedicated pass rather than shipping a half-fixture. 2026-12-17c: Visibility closed that gap — `bparameter.visibility` (`VisibilityParameterM`, single click, mirroring `LookupParameterM`'s own shape) now gives it a real `Tools > Block Editor > Parameter > Visibility` menu entry and interactive canvas placement: `controlled` defaults to the current selection (same default `targets()` already applies to a bare JSON call) and the click authors a minimal, immediately usable pair of states automatically ("Visible1" showing every controlled handle, "Visible2" showing none) — renaming states, adding more of them, or editing which handles a state shows beyond that starting pair still needs the JSON `bparameter` (type "visibility") call's own explicit `states` array, the same disclosed-scope split Lookup's own slice above already used. 6 new engine-level tests cover menu-start placement+preview, a full BSAVE/BCLOSE/DXF round trip proving a real two-state Visibility parameter (with a correct visible-handle set per state) and real `set_property`-driven visibility behaviour on the reopened reference, escape/retry preserving existing authoring, outside-BEDIT refusal, and the JSON-default round trip. This closes the last "no command/menu entry/interactive placement" gap among the parameter types `run_bparameter` already supports. 6 new engine-level tests cover Lookup's own placement+preview, a full BSAVE/BCLOSE/DXF round trip proving the paired JSON Lookup action and its real input-driven table lookup (`custom_properties`/`set_property`) survive together, escape/retry preserving existing authoring, outside-BEDIT refusal, and the JSON-default round trip. 2026-12-11: `BPARAMETER type:"basepoint"` (pairs with no action, mirrors Alignment's pattern, group codes verified against ACadSharp's MIT-licensed `readBlockBasePointParameter`) and `BACTIONTOOL type:"array"` (pairs with an XY parameter; disclosed simplification — a real `BLOCKARRAYACTION` tiles a full 2D grid, this build does a 1D rectangular repeat only, capped at 1000 copies against hostile input; group codes verified against ACadSharp's MIT-licensed `BlockArrayAction.cs`, the exact `EvalConnection` layout undisclosed/best-effort since no real AutoCAD-authored sample was available, same caveat PolarStretch already carries) both landed. Linear/Rotation value-set limits are authored and saved-node edits now cover label/description/definition geometry plus value-set limits (`226f6819`, recorded above). BACTIONTOOL `{node, handles?}` (or `handle?`) now replaces an existing Stretch/Move/Rotate/Scale/Flip action's selection after reopening BEDIT, changing only its validated common count/handle region; all other raw graph fields and connections stay exact. Eight regressions include real DXF reopen followed by actual action-driven coordinates for all five kinds, grow/shrink/raw preservation, undo/redo/recovery/discard and malformed-input refusal. This conservative editor admits only this build's common action-subclass layout and selects ordinary entities in the live edited block; it does not rewrite frames/vertex restrictions or select graph parameters. Saved Rotate/Scale current fixed-base edits are also source-verified (2026-12-05h), preserving selection and every other raw field; malformed point ordering is refused in both action and parameter edits. 2026-12-12: Lookup parameter/action landed (`author_lookup`, `LookupParam`/`LookupAction`) — the 2026-11-27c `BlockEdit`-model wall was avoided rather than removed: the paired input Linear parameter's own definition travels inside the single `BACTIONTOOL type:"lookup"` call alongside the table, so `pending_param`/`pending_action` still each hold exactly one value; scope is disclosed as single-Linear-input, single-output-column only (a real multi-column/non-Linear-input table authored by another program still reads back fine via the existing reader). Also 2026-12-12: the first slice of a real draggable Block Editor canvas UI landed — a saved Linear/Rotation/Point/Flip parameter now shows a real grip directly on the BEDIT canvas (`cadcraft_doc::dynblock::authoring_grips`, `crates/ui-egui/src/bedit_grips.rs`) that can be dragged to edit the parameter's own geometry through the existing BPARAMETER existing-node command; a parameter authored but not yet BSAVEd (or BSAVEd within the same still-open session) has no grip yet, and Visibility/Lookup/Xy/Polar/Alignment/BasePoint parameters and every action type still have none — authoring a brand-new parameter and editing/dragging an action are both still JSON-only. 2026-12-12: Array's own real 2D grid landed — BACTIONTOOL's `array` type now accepts `rowSpacing` alongside `columnSpacing`, tiling the connected XY parameter's own independent X/Y displacement into a genuine cols x rows grid (fixed block-space axes, not the drag-direction vector the prior 1D build used); `rowSpacing` defaults to 0 (no row axis), so every array authored before this slice keeps its exact prior behaviour byte-for-byte; the total grid size (not just each axis) is capped against hostile/huge input. Also 2026-12-12: Xy and Polar parameters now get the same saved-geometry/metadata edit support and canvas grip as Linear/Rotation/Point/Flip (`edited_parameter_fields`/`authoring_grips` extended, `bedit_grips.rs` needed zero changes since it already dispatches generically) — only Visibility/Lookup/Alignment/BasePoint parameters and every action type still have no grip. Also 2026-12-12: Alignment and BasePoint (geometry, `base`/`end`/`at`) and Lookup (geometry and metadata) get the same existing-node edit support too; BasePoint's `at` is written three times in the raw graph and all three are now kept in sync on edit (`author::base_point_object`'s own doc comment explains why); BasePoint and Lookup also get a canvas grip (mirroring the exact reference-side `grips()` shapes); Alignment deliberately gets none — no established native grip shape to mirror (its own doc comment already discloses the real drag+geometry-snap behaviour as a future increment) — so only Visibility parameters and every action type still have no grip. Also 2026-12-12: Visibility is the last parameter kind to get the same edit support (label/description at `AcDbBlockVisibilityParameter` 301/302, geometry at the shared `AcDbBlock1PtParameter` 1010) and a canvas grip (its own saved placement, not the reference-side state-choice list `grips()` separately shows) — every parameter kind now shares the one generic edit path; only Alignment still has no canvas grip, by design. Also 2026-12-12: a saved Rotate/Scale action's own fixed base/pivot point gets the first action canvas grip (`authoring_action_grips`), committed through BACTIONTOOL's existing-node `{node, base}` form (`edited_action_fields`, already supported this, just not reachable from the canvas before) — no reference-side precedent exists to mirror for an action's own base point (actions aren't shown as a reference's own grips at all), so this shape is original UI, not DXF/DWG-derived; PolarStretch's own `base` is deliberately excluded, matching `edited_action_fields`'s own existing Rotate/Scale-only scope. Also 2026-12-12: the dynamic-block architecture item itself closed — every `author_*` function (`cadcraft-doc`'s `dynblock::author`) now APPENDS a second (or later) parameter/action pair onto a block's existing graph instead of refusing, when the graph is one this build can read (`author_target`, re-validated through `edit.rs`'s own `validate_graph_identity`); a block whose xdict holds dynamic-block-shaped data this build can't read is still refused. The real workflow is BEDIT → BPARAMETER → BACTIONTOOL → BSAVE → BCLOSE, then BEDIT the SAME block again for the next pair (graph ids continue, e.g. 3/4 after an existing 1/2) — a still-open BEDIT session's own live document doesn't carry a just-saved graph forward to a second BSAVE within the same session, only across a BCLOSE/BEDIT reopen, so that's the shape multiple pairs take. BPARAMETER/BACTIONTOOL's own JSON `node` field (previously hardcoded 1/2/3 for a fresh pair) now reports the real continuing id. 2026-12-17c: Stretch-frame canvas editing and action-selection add/remove landed. A saved Stretch action's own frame corners now get draggable grips on the Block Editor canvas (`authoring_action_grips`'s `GripPart::Frame(usize)`), committed through BACTIONTOOL's existing-node form newly extended with a `frame` field (`edited_action_fields`/`apply_action_frame` in `crates/doc/src/dynblock/edit.rs`, admitting only Stretch, validated the same way fresh-authoring's own `frame` param is — at least 2 points, finite — plus the same structural-admission discipline `apply_value_set` already uses, so the frame's own point count can change, e.g. into a polygon, without touching vertices/multiplier/angle-offset/connections). Separately, a saved action's selection (Stretch/Move/Rotate/Scale/Flip) can now be edited from the canvas too, without any new engine semantics: `crates/ui-egui/src/bedit_selection.rs` adds a right-click-a-grip-to-start, Enter-to-commit, Escape-to-cancel session that reuses the editor's ordinary click-to-select mechanism and the existing `handles`-replaces-whole-selection form BACTIONTOOL already had. 11 new regression tests (engine-level frame edits incl. hostile/degenerate inputs and a real DXF round trip, UI-level frame-grip drag and selection add/remove/round-trip). Base-point modes/moving-pivot connection edits (item 3), deliberately deferred by the prior session, are now implemented and tested (2026-12-17, see the bracketed note and lead sentence above). Still open: the rest of the draggable authoring UI (new-parameter authoring); independent AutoCAD compatibility (especially XY/Array/Lookup); xref editing in place landed 2026-12-11 (see F2 row) but nesting-into-an-xref REFEDIT still stops, unchanged; ... [truncated]
| F5 | Rectangular array count grips (cols/rows arrow grips, drag-to-regenerate, `array.reference.grips`/`.grip`, one undo step) landed (0cd16276), mirroring the dynamic-block-grip architecture. Polar Items/Angle Between count grips were already fully built (same JSON commands, `doc/src/array/grips.rs`'s `polar_grips`, `cmd/array/grip.rs`'s polar branch of `drag`) and already covered by doc-crate unit tests, but had never been exercised through the UI canvas path or a JSON-command integration test; re-checked 2026-11-24 and confirmed genuinely wired end to end (`ui-egui/src/arraygrips.rs` has no per-kind filtering) — added the missing integration test and corrected the stale "polar arrays have no count grips" comment it carried. Re-checked 2026-12-21: ARRAYEDIT item deletion/exclusion was already genuinely implemented, not a stub — `ArrayParams::deleted: Vec<(u32, u32, u32)>` (`doc/src/array.rs`) is a per-item override list `items()` skips, matching AutoCAD's own model (a suppression flag on the item list, not a by-index geometry removal): re-editing any other array parameter (spacing, count, base point, ...) rebuilds from the same override list, so a deleted item never regenerates, exactly like `AcDbAssocArrayItem`'s `isErased`/exclusion flag on a real `AcDbAssocArrayModifyActionBody`. The JSON `arrayedit` command already had `deleteItems`/`restoreItems`/`reset`, the interactive command-line already had a "Delete item" option (pick a point on the item; Enter returns to the main prompt), and the parameters already carried the override through DXF xdata (`io/src/dxf_ext.rs::array_xdata`) and undo (ordinary document-state undo, no special-casing needed). What this session closed was test coverage proving the real behaviour end to end, not just happy-path JSON: `engine/tests/it/assoc_array.rs` gained `arrayedit_deleted_item_survives_dxf_round_trip` (deletes a real item, round-trips real DXF bytes twice, and proves by walking the actual block-reference tree — not just a parameter count — that the deleted circle's geometry stays gone and a later unrelated edit after reopening still doesn't resurrect it), `arrayedit_delete_item_undo_redo` (undo restores the deleted item's real geometry, redo removes it again) and `arrayedit_delete_item_refuses_hostile_input_without_corrupting` (an out-of-range/`u32::MAX` item index, a malformed shape, a non-array value, and deleting the same item twice are all absorbed cleanly or refused with an error, never a panic, never affecting a real item) — on top of the existing `deleted_items_are_excluded_and_do_not_regenerate` and `deleted_and_moved_items_are_bounded_and_never_panic` unit tests in `doc/src/array.rs`. Left: the canvas has no raw Ctrl+click gesture that deletes an item directly off a selected array without first choosing ARRAYEDIT's "Delete item" option from the command line/toolbar — that UI gesture wiring is still open (the engine/JSON slice above is complete and independently usable through the command line); no Key point base points; levels only shift Z (no 3D view); ARRAYPATH's own associativity landed 2026-12-14, see F13 | `cmd/array.rs`, `cmd/array/edit.rs`, `cmd/array/grip.rs`, `cmd/array/path.rs`, `doc/src/array/grips.rs`, `ui-egui/src/arraygrips.rs` | Low-medium | 2–4 |
| F7 | A Dimension Style Manager dialog landed 2026-11-24 (`ui-egui/src/managers.rs::dimstyle`, routed from the bare `dimstyle`/`d`/`dst`/`ddim` command and Format ▸ Dimension Style...): style list with Set Current/New (same pattern as Text/Table/Multileader Style) and ~45 of `DimStyle`'s ~65 fields as plain number/checkbox/text-style-choice controls, all going through the existing `dimstyle` JSON command (`cmd/props.rs::run_dimstyle`, which already accepted every field — the engine side was complete, only the dialog was missing). 2026-12-01: 13 missing picker fields now exposed (4 colors including text fill, 4 built-in arrow choices, 3 loaded-linetype choices, 2 lineweights) plus text-fill activation; real-widget tests prove exact command payload/model readback, empty per-end inheritance and DXF hundredths. Unsupported custom arrow blocks are not offered; existing stored names are preserved with a visible closed-filled rendering limitation. Parent verification: 5 focused regressions, full seven-stage CI (2,903 tests, zero failures), independent review and rebuilt-native visual/smoke checks. Still a flat scrollable manager, not seven tabs. DIMLUNIT (1–6), DIMJUST (0–4), and DIMATFIT (0–3) now have labelled integer dropdowns, verified by 7 real-widget tests, final parent CI (2,905 passing tests), and a new extracted native/CLI release candidate. Unknown loaded codes remain unchanged until explicit selection; Windows-desktop mode 6 is labelled decimal fallback (OS grouping/settings not implemented). Other enum-valued controls remain numeric. Custom arrow-block geometry rendering remains unsupported. No smart DIM; DIMUPT is modelled as creation-time cursor positioning (the existing dialog checkbox); DIMTXTDIRECTION not modelled (DIMALTTD/DIMALTTZ format the alternate units' own tolerance, independent of DIMTDEC/DIMTZIN, landed 2026-11-19); jog height and break size not style settings; DIMBREAK breaks don't follow moved objects; with DIMTFILL 1 the written `*D` block and EXPLODE keep no background mask (a WIPEOUT over the text box would), and a true-color DIMTFILLCLR is written to DXF as the nearest ACI (style variables, DIMJOGGED, DIMJOGLINE, DIMBREAK, DIMEDIT, DIMINSPECT and QDIM modes done, #507; the DIMTFILL/DIMTFILLCLR text background done). 2026-12-14: the dialog's property panel is now AutoCAD's real seven-tab layout (Lines, Symbols and Arrows, Text, Fit, Primary Units, Alternate Units, Tolerances — `managers.rs::DIMSTYLE_TABS`/`dimstyle_tab`), not one flat scrollable page; every field keeps its existing JSON key and widget, grouped by tab instead of reordered, so no command payload changed. Proven by `seven_tabs_render_and_switching_shows_only_that_tabs_fields` (asserts all 7 tabs render and that switching tabs actually changes which fields are visible, not just a cosmetic header) plus the 6 pre-existing widget tests updated to select the right tab before each interaction, and a native control-channel screenshot of the running app showing the real tab bar. | `doc/src/tables.rs`, `cmd/annotate_dimedit.rs`, `cmd/annotate_qdim.rs` | Medium | 10–15 |
| F8 | TOLERANCE (feature control frames, #420): model, our own symbol drawing, DXF round-trip, command-line prompts, explode, grips, TEXTEDIT/DDEDIT in-place editing landed 2026-11-17; the Geometric Tolerance dialog (`ui-egui/src/tolerancedlg.rs`) and LEADER/QLEADER tolerance annotation (reusing TOLERANCE's own frame builder) landed 2026-11-21. Closed. | `cmd/tolerance.rs`, `ui-egui/src/tolerancedlg.rs` | — | — |
| F10 | MLEADEREDIT (add/remove leader), MLEADERALIGN and MLEADERCOLLECT landed, but a multileader has one landing and one block (a collection keeps the other blocks as block references beside it; MLEADERALIGN has no Options-menu preview). MLEADERSTYLE's engine/doc-model side was already much further along than the dialog showed: `MLeaderStyle` has 11 fields including `block`/`block_scale`/`block_center`/`block_attribs` (default content block, its scale, attach point and nonconstant-attribute defaults) and `annotative`, all settable through the real `mleaderstyle` JSON command (`cmd/props.rs::run_mleaderstyle`) — but the dialog (`ui-egui/src/managers.rs::mleader_style`) only exposed 5 of them. Added the missing `annotative`/`block`/`blockScale`/`blockCenter` fields to the dialog (2026-11-24, a new `Field::BlockChoice` variant for the block-or-MText choice) and a regression test. `blockAttribs` (arbitrary per-tag default attribute values) also landed, 2026-12-15 (`2845b063a`): a new `Field::KeyValueTable` variant (dynamic add/edit/remove rows, routed through the real `mleaderstyle` command on every change, `MAX_BLOCK_ATTRIBS`-capped same as the engine's own `valid_block_attribs`), plus a dialog test (`dialog_renders_block_attribs_table_and_round_trips_through_the_real_command`) covering an empty map, a populated one and a rejected hostile edit (empty tag) leaving the style untouched; the engine side already proved the DXF save/reopen round trip (`crates/engine/tests/it/mleader_content.rs::style_attributes_are_instantiated_and_survive_dxf`). Re-verified 2026-12-19: both fields and tests are in place and the full gate (`cargo fmt --check`, `cargo clippy -p cadcraft-doc -p cadcraft-engine -p cadcraft-ui-egui --all-targets -- -D warnings`, `cargo test` for those three crates) is clean — no further UI work needed on this sub-item. **Leader type landed 2026-12-22 (sprint15/mleader-leader-type):** `MLeaderStyle` gained a 12th field, `leader_type: LeaderType` (the same `LeaderType` enum — straight/spline/none — `mleader`'s own interactive Options prompt already used; moved to `cadcraft_doc` so both sides share one type without an engine→doc layering violation, and re-exported from `cadcraft_engine` as `pub use cadcraft_doc::LeaderType`). Default is `Straight`, matching every existing drawing's prior behaviour byte-for-byte (`mleader_style_leader_type_defaults_to_straight_for_backward_compatibility`, doc crate, including a pre-existing-JSON-without-the-field deserialize check). Settable/gettable through the real `mleaderstyle` JSON command (`cmd/props.rs::run_mleaderstyle` + `cmd/mleader_content.rs::style_leader_type`) and exposed in the Multileader Style dialog as a `Field::Choice` dropdown (`ui-egui/src/managers.rs::mleader_style`, mirroring the `block`/`blockScale`/`blockCenter` fields' own history), with a dialog test covering every value and a rejected hostile edit. `MLEADER` creation now defaults to the *current style's* `leader_type` instead of a hardcoded Straight when no per-instance override is given — both through the JSON `mleader` command (`mleader_content::json_content`) and the interactive command (`annotate.rs::MLeaderM`, which now remembers only an *explicit* Options > Leader type choice across invocations in `MLeaderOptions::leader_type: Option<LeaderType>`, falling back to the current style otherwise, as AutoCAD's own Options memory behaves) — proved against real entity geometry (`m.spline`, empty `m.leaders`), not just stored metadata (`mleaderstyle_leader_type_is_settable_and_is_the_new_mleader_default`, `interactive_mleader_leader_type_follows_style_until_explicitly_overridden`, `crates/engine/tests/it/mleader_content.rs`). DXF/DWG round-trip wired through the real MLEADERSTYLE object's own group 173 (DXF Reference: `LeaderLineType`, 0 = no leader / 1 = straight / 2 = spline) in `crates/io/src/dxf_{write,read}.rs` (previously hardcoded to `1`) and proved through acadrust's DWG bridge too (`crates/io/tests/it/mleader_content.rs`); a malformed/out-of-range group-173 value from a foreign file falls back to Straight without panicking (`crates/io/tests/it/tables_objects_roundtrip.rs::foreign_and_hostile_tables_objects`). Left unclaimed, as before: MLEADERCOLLECT's one-landing/one-block model and MLEADERALIGN's missing Options-menu preview. **Per-object overrides companion note (2026-12-23):** `MLeader`'s own per-instance override fields (leader colour/linetype, arrowhead, text frame) — this row's description of the model previously lacked them entirely — landed in the same session, see FF2 for the full writeup (fields, DXF group codes 90/91/341/342/292, rendering, JSON commands, tests); `MLeaderStyle` itself (the 12 fields this row already tracks) is unchanged by that work. **MLEADERALIGN Options-menu preview landed 2026-12-23:** the interactive `AlignM` (`crates/engine/src/cmd/mleader_edit.rs`) now implements `fn preview`, closing this row's last open sub-item. `align`'s object-collection/validation and per-mode dispatch (parallel/distribute/directional-with-spacing) were factored out, unchanged, into a new read-only `align_moves` that returns the landing deltas without calling `move_content`; `align` itself is now a two-line wrapper over `align_moves` + `move_content`, and `AlignM::preview` calls the same `align_moves`, so the preview can never compute something different from what accepting the next point would commit. The preview is **guide lines, not full recomputed `MLeader` geometry** (a disclosed scope choice, documented on `preview` itself): one line per selected multileader from its *current* landing to the landing `align_moves` says it would get, plus the direction/distribute line itself; cloning and relaying each `MLeader`'s leaders/text/block under a tentative landing was judged unnecessary cost for a per-frame rubber band when the target point is already exact. Before the "to" reference (or, for Distribute, the first point) is known there is nothing to compute, so `preview` returns `Vec::new()` — the same "no preview yet" default `annotate.rs`'s own `Interactive::preview` implementations use. Proved with a new multi-frame interactive test, `align_preview_tracks_the_cursor_without_committing` (`crates/engine/src/cmd/mleader_edit_tests.rs`): empty while still picking the align-to target, a non-empty and cursor-position-dependent (`assert_ne!` between two cursor positions) preview once the reference is known but before the first direction point, a different non-empty preview once the first point is given, the real multileader's landing provably unmoved at every preview step (`s.preview` never mutates `Session`), and the final committed landing matching the pre-existing non-interactive assertion once both points are actually accepted. Gate: `cargo fmt --check`, `cargo clippy -p cadcraft-engine --all-targets -- -D warnings`, `cargo test -p cadcraft-engine` (629 tests, 0 failures) all clean.
| F9 | MTEXT is typed in an on-canvas editor with a formatting toolbar (font, height, bold, italic, underline, overline, colour, alignment, lists, tab and special characters) and a ruler for indents and tab stops (#532); a Justification control on the toolbar now changes the box's attach point (TL..BR) live while the text is being typed, repositioning the editor and landing on the finished entity (engine: `MTextM::input` takes a justification keyword once the box is known and text entry is under way, without leaving it or asking a question; UI: a `ComboBox` reports the pick through `State::attach_request`, applied by the caller against the engine). 2026-12-19: the live editor now paints a real bar above every run of characters whose `CharFmt::overline` is set (`ui-egui/mtext_editor.rs::paint_overlines`), reusing the row/glyph positions egui's own `TextEdit` galley already computes rather than reinventing text metrics — egui's `TextFormat` has no `overline` field (only `underline`/`strikethrough`), so unlike underline this cannot be requested from the layouter and is drawn directly with the painter after `.show()`, one stroke per contiguous overlined run per row (3 new `egui_kittest`/direct-`run_ui` tests: no stroke when nothing is overlined, one stroke widening with the run, two separate strokes for two non-adjacent overlined runs). 2026-12-21: stacked fractions (`\S`) now draw real stacked geometry in the live editor instead of sitting as the opaque placeholder character `Formatted` keeps for codes it has no control for. `cadcraft_fonts::mtext` gained three reusable functions — `parse_stack_code` (the same `\S` body parser `layout_mtext_with`'s own `parse` now calls internally, factored out so there is one implementation, not two that could drift), `shape_stack_unit` and `stack_width_unit` (thin wrappers around the committed-geometry renderer's own `seg_shape`/`seg_width` at unit height) — plus `Formatted::atom_code` to recover an atom's original code from its placeholder character. `ui-egui/mtext_editor.rs::paint_fractions` reads the `\S` atoms back by character index from the shaped `TextEdit` galley's own row/glyph positions (the same technique `paint_overlines` uses for `\O`/`\o`) and paints the numerator, denominator and separator (bar, diagonal slash or tolerance stack) directly with the painter, while the layouter reserves real width for each fraction (`stack_width_unit`) and makes the placeholder character itself transparent; proven by 2 new fonts-crate unit tests (`parse_stack_code`/`shape_stack_unit` match the committed renderer exactly) and 2 new `ui-egui` direct-`run_ui` tests (real multi-stroke geometry with genuine vertical spread for `\S1/2;`; nothing extra painted for plain text). Left: no columns control in the editor; the box still does not lay the text out by the indents, tabs or columns while typing, and bold still shows wider instead of a true bold face (not reattempted this slice — a true bold weight needs an actual bold TrueType face loaded into egui's font system per chosen family, which the live editor has no system-font-discovery machinery for yet, unlike the committed-geometry renderer's `cadcraft_fonts::ttf::find`); no fields (FIELD, UPDATEFIELD) and no spell check (SPELL): open PR #551. Paragraph indents, tabs, bullets, numbering and columns landed (#547). DDEDIT/MTEDIT on an existing MTEXT landed: it reopens the same in-place canvas editor (not a bare command-line text prompt), seeded with the entity's real contents, position, height, width, attach point and style, and commits back onto that same entity/handle rather than creating a duplicate; a TOLERANCE frame (shares TEXTEDIT but uses GD&T symbol codes the editor's model doesn't understand) is explicitly excluded and still gets the plain text prompt. Covered by engine-level regressions (seeded reopen + commit, cancel leaves the entity untouched, a DXF round trip, hostile/missing-handle and no-selection refusal, TOLERANCE exclusion) | `ui-egui/mtext_editor.rs`, `engine/mtext_edit.rs`, `engine/cmd/modify2.rs` | Medium | 10–18 |
| F11 | Tables (cell styles, formulas, TABLEDIT, TABLEEXPORT, table breaking and CSV data links landed, #534). **Stale-claim correction (re-verified 2026-12-19):** this row's own prior text said "formulas aren't read from or written as AutoCAD FIELD objects" — false, found already landed 2026-12-15 (`7029d1a9`, `crates/io/src/dxf_field.rs`) and fully wired end to end, not just a standalone module: a formula cell's DXF text (ACAD_TABLE groups 1/2) is written as the real, publicly documented field-code syntax `%<\AcExpr (…) \f "%lu2%prN">%` (`dxf_write.rs:1018-1026` calls `dxf_field::field_code_text`), and read back by recognizing that syntax in the cell's own text (`dxf_read.rs:599-603` calls `dxf_field::parse_field_formula`), independent of CADCraft's own xdata cache (`TABLEX`) — a foreign/hand-authored file with a differently-formatted field code (no CADCraft xdata at all) is still understood. Proven by real tests, not just inspection: `crates/io/tests/it/table_formula_field.rs::formula_cell_is_written_as_the_real_field_code` (written DXF bytes contain the literal `%<\AcExpr (Sum(A1:A1)*2) \f "%lu2%pr2">%`), `::formula_and_value_round_trip_through_dxf` (full round trip), `::hand_authored_autocad_style_field_code_is_understood` (reads a hand-crafted field code this writer never produced, after stripping CADCraft's own xdata, so only the real field-code syntax is the source), `::hostile_field_code_text_never_panics` (malformed/truncated/oversized/nested-field text never panics), plus `dxf_field.rs`'s own unit tests and `table_cellstyle_roundtrip.rs::hostile_table_xdata_is_ignored`. Not a full native persisted form (no separate FIELD object in the OBJECTS section / group-344 hard pointer — AutoCAD's own API accepts the same direct-text form when a caller sets cell text programmatically; see `dxf_field.rs`'s doc comment for the exact documented scope and citations) but the originally-claimed gap (formulas round-tripping only as CADCraft-only baked values, invisible to another field-aware program) is closed. Remaining real gaps: number formats apply to formula results only; cell text wraps at word boundaries to the column width, growing the row to fit (2026-11-19, `render/src/table.rs`); custom cell styles, breaks and data links travel as CADCraft xdata (not through DWG); data links read CSV only (no Excel ranges, no write-back, not on the web); no cell-style tab in the Table Style dialog | `cmd/table/*`, `io/dxf_table.rs`, `io/dxf_field.rs` | Low-medium | 4–8 |
| F12 | Annotative scaling done (#468): scale list (SCALELISTEDIT), CANNOSCALE, OBJECTSCALE, ANNOALLVISIBLE/ANNOAUTOSCALE, viewport scale, DXF, status bar list. **ANNORESET closed (2026-12-22):** this row's own prior claim "ANNORESET is a no-op" was already stale (the per-scale position-offset metadata — `Common::scale_position_overrides`, a case-insensitive scale-name → offset map, plus get/set/reset helpers — and a real `annoreset` command that clears it had landed earlier, `doc/src/anno.rs`, `cmd/annoscale.rs`); re-verified and extended: a parallel `scale_rotation_overrides` map (radians) now exists alongside the position one, so an annotative object can keep a per-scale rotation offset too, and ANNORESET clears both. The one real gap closed here: there was no way to *create* an override except by poking `Common`'s fields directly from Rust (as the engine's own tests did) — no command exposed it. `properties.set` now takes `scalePosition: {name, offset?: [dx,dy], rotation?: degrees}`, which sets the named scale's position/rotation override on an annotative object that supports that scale (silently skipped on a non-annotative object or an unsupported scale name, never an error) — this is the "direct JSON API, not yet a full grip-editing UI" entry point. ANNORESET itself: selects annotative objects, for each clears `scale_position_overrides`/`scale_rotation_overrides` (undoable, zero-cost when the object already has none — no dirty entity edit is created), leaves the base position/rotation and every scale's size (text height, dimension/multileader/hatch/block scale) untouched, and never panics on a non-annotative entity, an empty selection or malformed `scalePosition` input (clear errors instead). **Still open, honestly:** the override metadata is *not yet consumed* anywhere — rendering, MOVE and ROTATE ignore it, so an object always draws and grip-edits at its single base position/rotation at every scale; there is still no grip-editing UI to nudge an annotative object's representation at one scale on screen (AutoCAD's actual day-to-day workflow for creating these offsets). Building that (consuming the offset in `anno_draw`/rendering, and a grip-editing flow to set it interactively) is real, separable follow-up work, not covered here. Also still open: a viewport annotation scale apart from its viewport scale, annotative objects inside blocks and old LEADERs, AutoCAD files' per-object scale contexts (read as not annotative) | `cmd/annoscale.rs`, `doc/src/anno.rs`, `cmd/props.rs` | Low-medium | 3–6 (rendering/grip-editing consumption of the offset, not the metadata/command plumbing, which is now done) |
| F14 | Plotting leftovers, mostly closed: binary `.ctb`/`.stb` files can now be read AND written (`crates/doc/src/ctb.rs`, a thin adapter over the vendored `acadrust` crate's own CTB/STB codec, MPL-2.0 used unmodified, never the GPL'd `ctbtool`; wired into `STYLESMANAGER`'s load/save in `cmd/layout/plotstyle.rs`, landed 2026-11-28), with one real limitation: `acadrust`'s own writer can't serialize a named (`.stb`) table (always writes colour-dependent shape regardless of `is_stb`) — writing one is refused with a clear error rather than silently producing a wrong file; reading an existing `.stb` still works. `.pc3` plotter-config files remain unread (no public spec, same blocked-by-spec situation). "Model-space PDF plots keep the default margins" (this row's own prior claim) re-checked 2026-11-24 and found already false: `crates/io/tests/plot_margins.rs::model_pdf_device_margins_match_layout_printable_area_and_content` proves a model-space PDF plot's printable area and rendered content exactly match a layout's for the same device margins (`cmd/plotters.rs::plot_options` already inserts the device paper's margins into a model-space plot's options, `pdf::PdfOptions::from_json`/`page_for` already apply them) — stale row, not a real gap. No system printers: a duplicate of H3 (`docs/hardware-parity.md`), not sized separately here — merge or remove this mention next time H3 is touched. The page setup's "Plot transparency" is not saved in DXF/DWG: the public DXF Reference genuinely has no plot layout flag for it, so this is also not fixable without inventing a non-standard group code (same blocked-by-spec situation as `.pc3`, not a sizing problem) — it correctly lasts for the session and in JSON only. The Plot dialog (#160), Plot Preview and PUBLISH (#186), plot styles (CTB and STB, [plot-styles.md](plot-styles.md), #410) with their end, join and fill styles, plotter devices with paper sizes and printable areas ([plotters.md](plotters.md), #564), and plotted transparency (page setup and Plot dialog option, PLOTTRANSPARENCYOVERRIDE) landed. Re-audited 2026-12-17 against the actual dialog code (not just this row's prose): the Plot dialog's shared `page_rows` helper (also used by the Page Setup Manager, `ui-egui/src/managers.rs`) was missing a "Display plot styles" checkbox — AutoCAD's own checkbox under the plot style table dropdown — even though `PAGESETUP`'s JSON form already took `displayPlotStyles` (only `STYLESMANAGER`'s separate dialog, `plotstyles.rs`, exposed a checkbox for it). Added the checkbox to `page_rows` (disabled when no plot style table is assigned, matching AutoCAD), wired it through `apply_page_change` and the Plot dialog's "Apply to Layout" button so both dialogs that share `page_rows` now expose it; two new tests prove it (`display_plot_styles_checkbox_reaches_page_setup_and_the_shared_page_rows`: the dialog's state plumbing reaches a real `pagesetup` call and the layout's `PageSetup.show_plot_styles`; `plot_dialog_renders_the_display_plot_styles_checkbox_enabled_only_with_a_table`: the Plot dialog renders without panicking with and without a table assigned). 2026-12-17: a real systematic field-by-field audit (every `pagesetup`/`plot` JSON parameter checked against both dialogs sharing `page_rows`) found every field covered except one: PAGESETUP's own device-less custom paper size (`width`/`height`, mm — independent of any device, already accepted by the real command) had no control in either dialog, only the standard paper list and a device's own papers — the same gap class as the just-closed Display plot styles checkbox. Added a "Custom" paper choice and width/height (mm) fields to the shared `page_rows` (enabled only with no device, mirroring AutoCAD's own device-tied paper lists), wired through `apply_page_change` (a new `customSize` dialog-only key, normalized to portrait width≤height exactly as `run_pagesetup` itself does) and a new `page_change_entries` helper that turns it into the real `width`/`height` parameters at both commit sites (Page Setup Manager's live edits and the Plot dialog's "Apply to Layout" button, which previously could not send a custom size's `paper` string at all since it isn't a name `run_pagesetup` can look up); `plot_params`'s existing no-device branch already chose `width`/`height` over `paper` for a custom size, unchanged. One new test, `custom_paper_size_reaches_page_setup_and_the_shared_page_rows`, proves the dialog's custom-size state round-trips through a real `pagesetup` call and that `plot`'s own params follow it. Also corrected two stale claims found during the same audit (not UI gaps, doc prose only): [plot-styles.md](plot-styles.md) still said binary CTB/STB files "are not read" — false since the 2026-11-28 landing already covered in this row; [plotters.md](plotters.md) still said model-space PDF plots "don't apply the paper's margins yet" — false since the 2026-11-24 fix already covered in this row's own prior text (`io/tests/plot_margins.rs`). Reviewed and found correctly out of scope rather than gaps: page-setup `margins` has no standalone dialog control anywhere (device papers' margins come from the Plotter Manager, device-less standard/custom papers don't carry editable margins in AutoCAD's own Plot dialog either — same blocked-by-spec shape as `.pc3`); PLOTTERMANAGER now has an engine-backed GUI for device/paper editing (later F14 slice); the Plot dialog's Edit style table button opens STYLESMANAGER on the selected table and returns to Plot, and unavailable 3D shaded-viewport settings are visibly disabled (2026-12-18). Still open: full Plot dialog/Preview fidelity, plotter-device depth and H3 system printers; `.pc3` needs a public spec. See the 2026-12-18 F3/F14 continuation above for tested scope. | `io/src/plotter.rs`, `cmd/plotters.rs`, `doc/src/ctb.rs`, `io/tests/plot_margins.rs`, `ui-egui/src/managers.rs` | Low-medium | TBD (remaining dialog/preview/plotter scope) |
| F13 | Hatch: pattern library grew from 23 to 191 patterns (own clean-room line-family definitions — see the 2026-12-26 changelog entry below for the latest round (174→191: AGATE, TERRACOTTA, FIELDSTONE, ASHLAR, CINDERBLOCK, KEYSTONE, CLAPBOARD, SHIPLAP, BOARDBATTEN, CORDUROY, HOPSACK, GABARDINE, DAMASKWEAVE, CHROMEPLATE, BRUSHEDALUMINUM, VERMICULITE, PERLITE added 2026-12-26); the 2026-12-25c round (157→174: CORAL, LICHEN, BARKGRAIN, PINEGRAIN, MAHOGANYGRAIN, ONYX, JASPER, SERPENTINE, TUFF, PAISLEY, BROCADE, LACEWEAVE, FLANNELWEAVE, KNURLEDMETAL, HAMMEREDMETAL, WIREMESH, SLUMPBLOCK added 2026-12-25); 23→41: TRIANGLE, DIAMOND, CHECKER, SHINGLE, MASONRY, MESH, WAVE, INSULATION, TERRAZZO, GRAVEL, PLANK, CORK, BASKETWEAVE, SCALES, STARS, CLAYTILE, FLAGSTONE, TWEED added 2026-12-14; 41→61: HERRINGBONE, PICKET, SHAKE, SOIL, ROCK, SAND, WATER, CONCRETE, ICE, FOAM, ACOUSTIC, RUBBER, GLASSBLOCK, STEELPLATE, ROOFING, COBBLE, THATCH, CARPET, WICKER, BAMBOO added 2026-12-14; 61→79: ANGLE, BOX, BRASS, STEEL, PLAST, HEX, HOUND, SWAMP, GRATE, ESCHER, DOLMIT, MUDST, TRANS, FLEX, BRSTONE, NEWBRICK, AR-HBONE, AR-PARQ1 added 2026-12-15; 79→92: LATTICE, CHAINLINK, PAVERS, SANDSTONE, GNEISS, LIMESTONE, TRAVERTINE, COPPER, OAKGRAIN, BURLAP, CORRUGATED, PEGBOARD, GABION added 2026-12-19; 92→107: RIVET, TILE3, ASPHALT, FENCE, QUILT, NETTING, SHEETMETAL, PARQUET2, MARBLEVEIN, STUCCO, RATTAN, FELT, CERAMIC, WAINSCOT, TRACKS added 2026-12-21; 107→123: GINGHAM, DENIM, TARTAN, VELVET, CANVAS, GRANITE, BASALT, SLATE, SETTS, RIPRAP, MULCH, RIVERROCK, PLYWOOD, TEAKGRAIN, DIAMONDPLATE, CHAINMAIL added 2026-12-23, `doc/src/library.rs`; still short of AutoCAD's ~85-ish named-pattern breadth in spirit (ours now exceeds that count but with wholly original names/parameters, not a like-for-like match), and remains ours to extend further) — see the 2026-12-19 changelog entry below for verification (`cargo test -p cadcraft-doc`/`cadcraft-render`/`cadcraft-io`, fmt/clippy clean). ARRAYPATH is now a real associative array (`cmd/array/path.rs`, same `*U…` array-block scheme as ARRAYRECT/ARRAYPOLAR): its items are cached `PathPoint`s on a new `ArrayKind::Path`/`PathArray`, resampled from the path curve's live geometry after every command that changes it (mirroring `cmd::hatch::assoc`'s boundary reactor) — a stretched, moved or reshaped path re-places the items without another ARRAYPATH call; a non-associative `associative: false` copy mode is kept for compatibility. The Hatch and Gradient dialog has Inherit Properties and Preview (landed 2026-11-19: HPDLGMODE 0 keeps HATCH on the command line, unaffected). MPOLYGON is read on DXF import (as a Hatch — it shares HATCH's boundary-path encoding, and AutoCAD itself implements it as a wrapper around an internal AcDbHatch) instead of being silently dropped (landed 2026-12-04), but its own entity identity, offset vector and degenerate-loop fields aren't kept on round-trip (saves back out as HATCH) and there is no MPOLYGON creation/edit command. HATCHEDIT and -HATCHEDIT add boundaries from picked points or closed objects and remove chosen loops; COPY (and ROTATE/SCALE/MIRROR's own copy modes, which share COPY's `transform_entities_mapped` core) now relinks a duplicated associative hatch to its duplicated boundary when both are selected and duplicated together (`cmd::modify::relink_copied_hatches`, tested in `engine/tests/it/hatch_assoc.rs`); a hatch duplicated alone still correctly detaches from the original boundary (regression-tested, unchanged). The former ARRAY/ARRAYPOLAR/ARRAYPATH fast-follow is now closed too, for all three: their non-associative (`associative: false`) copies reuse that same `transform_entities_mapped` core per item (`cmd::array::copy_all`), so they already relinked correctly; their associative mode (one block reference to a shared array block) goes through a different path — `cmd::array::make_assoc` clones the selected objects into a new anonymous source block with fresh handles — which did not remap a cloned hatch's loop sources to the block's own cloned boundary, leaving it pointing at the pre-array handles. Fixed with a block-local counterpart of the same remap-and-rewrite step, `cmd::array::relink_moved_hatches`, run once over the source block's entities before they are inserted (ARRAYPATH shares the same `create`/`make_assoc` core as ARRAYRECT/ARRAYPOLAR, so it is covered without any changes of its own). Proven with new tests in `engine/tests/it/hatch_assoc.rs`: non-associative ARRAYRECT/ARRAYPOLAR/ARRAYPATH each relink every copied item's hatch to that same item's own copied boundary (not the original, not another item's — checked by moving one item's boundary and confirming only that item's hatch refills); associative ARRAYRECT's source block holds a hatch correctly linked to the block's own boundary copy, surviving a DXF round trip; a hatch array'd alone (no boundary selected) is unchanged (still detaches non-associatively, exactly like COPY); hostile dangling-source hatches and degenerate (zero-clamped) array sizes never panic, in both associative modes | `doc/src/library.rs`, `doc/src/array.rs`, `cmd/array/path.rs`, `cmd/hatch.rs`, `cmd/hatch/edit.rs`, `i... [truncated]
| F17 | Attributes (ATTSYNC, global -ATTEDIT, BATTMAN editing, DATAEXTRACTION/EATTEXT and Verify/Preset/Lock position modes landed, #433): re-checked 2026-12-15 — "multiline attributes can't be created or switched in BATTMAN" is stale, already closed. BATTMAN's JSON command (`cmd/blocks/battman.rs`) and dialog (`ui-egui/src/managers/battman.rs`) both expose a `multiline` toggle and a `width` (line-wrap) field on `add` and `edit`: a new ATTDEF can be created directly as multiline, and an existing single-line ATTDEF can be switched to multiline (gaining width/line-wrap) and back to single-line (collapsing to its plain value), with existing references following through the normal ATTSYNC apply step. Nested blocks closed (2026-12-21): DATAEXTRACTION/EATTEXT now also extract block references nested inside other block references' definitions (any number of levels, bounded by the existing `MAX_BLOCK_DEPTH`/a work cap against cyclic or hostile files), not only top-level ones. Each nested occurrence's world position/rotation is composed through every level above it, and a new `Host` column (non-combined output) names the top-level reference it occurs in, so two placements of the same outer block are never confused; its own synthetic handle is a `/`-chained path of entity handles (the shared block-definition entity itself has no per-placement handle). Opt out with `nested: false`; a search cut short by the depth/work bound is flagged with `nestedTruncated: true` rather than silently under-reporting (`cmd/blocks/extract.rs`'s `walk_nested`, tests `nested_block_reference_is_extracted_and_attributed_to_its_host`, `two_levels_of_nesting_each_with_its_own_attribute`, `hostile_cyclic_block_reference_is_bounded_not_panicking`). Left: data extraction still covers block references and attribute values (CSV or a table) only — no wizard, other objects' properties, `.dxe` templates or spreadsheet output | `cmd/blocks/battman.rs`, `cmd/blocks/extract.rs`, `ui-egui/src/managers/battman.rs` | Low | 2–3 |
| F20 | OPTIONS dialog done (#23): Display, Open and Save, Drafting, Selection, User Preferences and Profiles tabs, and the user profile (object snap modes, drafting toggles, Dynamic Input, PICKBOX, APERTURE, GRIPSIZE, CURSORSIZE, PICKFIRST, PICKADD, QPMODE, model and paper background, snap marker size, system cursor) survives restarts. The Open and Save tab's autosave interval, default save version and autosave file location rows, and the Preferences tab's time-sensitive right-click toggle, checked 2026-11-21 and already real (`options/dialog.rs`'s `autosave_row`/`save_version_row`/`savefile_row`/the Preferences tab) — the row was stale. Named profiles with import and export landed: before this change the Profiles tab held exactly one unnamed profile (Reset to Defaults/Copy as JSON only — no naming, no switching, confirmed by reading `cmd/options.rs` and `options/dialog.rs` before touching anything). Now a new `ui-egui/src/profiles.rs::Registry` holds up to 16 named snapshots of the same settings the row already lists (every engine profile variable via `cmd::options::profile`/`apply`, plus the interface's model/paper background, selection colour, snap marker size, system cursor, time-sensitive right-click and interface scale), reached only through commands (`ui.profile.save/switch/delete/list/export/import`, routed in `menus.rs`, never dialog-side logic) and persisted with the rest of the profile (`options::CadApp::profile_json`/`load_profile`, new `"profiles"` key). Export writes a selected named profile to a portable clean-room JSON file (our own format, versioned, not Autodesk's `.arg`) through the same `Services::pick_save` file-dialog mechanism EXPORT/PUBLISH already use (new "CADCraft Profile (JSON)" filter in `apps/cadcraft/src/main.rs`); Import reads one back through `Services::pick_open`/`cadcraft_engine::capped_read` (bounded, so a hostile file can't exhaust memory before the size check runs) and either adds it as a new named profile or, on a name collision, is refused with a clear error until the user asks to overwrite or picks a different name — both paths validate the whole snapshot (via a scratch `Session` and `cmd::options::apply`'s own all-or-nothing check) before touching the registry, and neither Export nor Import ever changes the live/active settings or which profile is current; only an explicit Switch does. Tests: round-trip save→export→import on a fresh app (`profiles.rs`, `named_profiles.rs`), a battery of corrupt/truncated/wrong-version/oversized import files all refused with existing profiles and the active profile untouched, import never disturbing the active profile unless the user switches, and a dialog-level test driving the Profiles tab's real widgets (Save As New Profile/Set Current/Export...) through `egui_kittest`, mirroring `named_workspaces.rs`'s own style. AutoSnap magnet and tooltip toggles landed the same day: the Drafting tab now has real "Magnet" and "Display AutoSnap tooltip" checkboxes (AUTOSNAP bits 2 and 4, `Settings::osnapmagnet`/`osnaptooltip`, defaulting on as in AutoCAD), both behavior-affecting, not just stored flags. Magnet off makes `Session::snap_cursor` return the raw cursor position instead of locking onto the candidate point, even though the marker still shows the candidate exists (`snap/tracking.rs`); tooltip off stops `draw_snap_marker` from drawing the "Endpoint"/"Midpoint"/… text label near the cursor, while the marker glyph itself (already real before this row) keeps drawing (`canvas.rs::snap_tooltip_label`). Both bits round-trip through the existing AUTOSNAP sysvar/profile machinery, so they survive restarts, and malformed/out-of-range AUTOSNAP values (out of 0–63, wrong type, NaN-ish) are rejected without changing either bit. Left: full right-click **customization** (per-context Default/Edit/Command behaviour, not just the one time-sensitive toggle), colours of the other drawing-area elements | `ui-egui/src/options/`, `ui-egui/src/profiles.rs`, `ui-egui/src/canvas.rs`, `engine/src/sysvars.rs`, `engine/src/snap/tracking.rs` | Low | 1–2 |
| F21 | MLINE, REGION and HELIX are objects since #510. Re-verified 2026-12-19: "UNION/SUBTRACT/INTERSECT only combine regions whose boundaries don't meet" was stale — `694d6057`/`0986c7f5` already landed boundary-touch (shared edge or vertex) and proper-crossing merges (`inquiry/regions/region_merge.rs`: splits every crossing into a shared vertex, then traces the kept edges with the operator's result on their left into closed loops); this session added hostile-input coverage (vertex-only touch with real area assertions, self-intersecting touching boundary, near-zero-width sliver overlap — all proven not to panic, `inquiry/regions/tests.rs`). Partial collinear overlap (two boundaries running along the same line for part of their length without matching endpoint-for-endpoint) closed in a later session: `region_merge::split_crossings` now also splits each edge at the points where the other boundary's endpoints land strictly inside it, turning the overlapping run into a shared sub-segment the existing operator-result-on-the-left trace already handles the same way as a shared edge — no separate "unsupported" path remains (`has_unsupported_overlap` deleted). Proven with `collinear_partial_overlap_union_merges_correctly` (UNION/SUBTRACT/INTERSECT areas checked against the exact expected numbers: union 3.0, subtract/intersect 1.0, for two y-aligned unit-height rectangles overlapping over a unit-wide strip) and `near_zero_collinear_overlap_does_not_panic` (1e-9-wide overlap, all three ops, hostile-input only). Unrelated, deliberately out of scope (clean-room): regions are saved as closed polylines, never ACIS binary data — fabricating ACIS bytes would require proprietary format knowledge. MLEDIT tees now mitre to each element's own meeting point instead of a square cut (fixed 2026-10-27); PURGE already covers multiline styles (confirmed landed 2026-10-27, `purge_mlinestyles.rs`) | `draw2/mline.rs`, `inquiry/regions.rs`, `inquiry/regions/region_merge.rs`, `dxf_region.rs` | Low | 2–3 |
| F19 | MATCHPROP has a standalone Settings dialog since 2026-11-21 (Modify menu, Home ribbon → Properties, Drafting menu; `matchprop.settings` command backs it, `ui-egui/src/managers/matchprop.rs`) for all 15 copyable properties plus Select all/Clear all; typing the running MATCHPROP command's own "Settings" keyword now opens that same dialog mid-command too (2026-11-24, `ui-egui/src/lib.rs::cmdline`, intercepted before the engine's own text keyword-toggle loop runs — the loop itself stays for scripts/JSON/control-channel callers). Material and shadow are deliberately out of scope here (3D-adjacent, deferred with F24's whole 3D subsystem — no material table or shadow model exists). Centre-object (associative CENTERMARK/CENTERLINE) prerequisite landed 2026-12-21: both CENTERMARK and CENTERLINE are now true associative objects, mirroring `DimAssoc`'s pattern. Each arm created by `cmd/draw2.rs::center_mark`/`center_line` is still a plain `Line` (so every other reader sees an ordinary LINE on the CENTER linetype), but its associativity is tracked in a new side table, `Drawing::center_assoc: BTreeMap<Handle, CenterAssoc>` (`doc/src/entity.rs`), keyed by the line's own handle — `CenterAssoc{kind: Mark|Line, sources, axis, ext}` names the circle/arc (Mark; `axis` picks which cross arm) or the two lines (Line) it was derived from and the fixed CENTEREXE extension used at creation. A new pass, `engine/src/center_assoc.rs::update`, runs in `assoc::after_command` right next to the dimension and hatch associativity passes (so it fires after every command, interactive or JSON, that changed the drawing) and recomputes each tracked arm's endpoints from the *current* source geometry — exact same trigger mechanism associative dimensions use. Moving/resizing the source circle/arc now moves/resizes both center-mark arms exactly; moving either source line of a center line retraces it from both lines' current endpoints. An erased source detaches cleanly (the arm keeps its last-known geometry as a plain line, stops being tracked); a degenerate source (zero-radius arc, coincident/anti-parallel lines) is left unchanged rather than panicking. Persists through DXF round-trip as `CADCRAFT` xdata on the LINE entity (`dxf_ext.rs::center_assoc_xdata`/`read_center_assoc`), and through undo/redo (the side table lives on `Drawing` itself, so it rides every snapshot). Verified: `centermark_recomputes_after_circle_moves` (exact geometry, plus undo/redo), `centerline_recomputes_after_source_line_moves`, `centermark_detaches_cleanly_when_source_erased`, `centermark_zero_radius_source_does_not_panic` (`engine/src/cmd/draw2_tests.rs`), six more unit tests in `center_assoc.rs` itself, and three DXF round-trip tests including a malformed-xdata hostile case (`io/tests/center_assoc_roundtrip.rs`). Scope not covered: the side table is only consulted in model space/layouts (matching `DimAssoc`'s own scope), not inside block definitions; CENTERLINE still only derives from two lines (as it always did), not from two circles/arcs' centers (AutoCAD's CENTERLINE supports that too — a real but separate gap, not attempted here); a duplicate-handle DXF (hostile file) that gets a handle reassigned on read could silently lose its association (an existing-pattern edge case, not unique to this feature). With the prerequisite real, the natural next step is the MATCHPROP "centre object" checkbox itself: a 16th copyable property that, when set, re-runs CENTERMARK/CENTERLINE on the target using the source's own geometry — small now that `CenterAssoc` exists to check for the toggle's current state (TEXTTOFRONT and HATCHTOBACK now act on every space, not just the current one, landed 2026-11-17; OVERKILL now compares polyline segments against other objects/segments too, landed 2026-10-27; picker and Settings, DRAWORDER Above/Under, TEXTTOFRONT, HATCHTOBACK, OVERKILL tolerance/ignore/overlap/end-to-end options landed, #439) | `props/matchprop.rs`, `ui-egui/src/managers/matchprop.rs`, `ui-egui/src/lib.rs`, `draworder.rs`, `overkill.rs`, `cmd/draw2.rs`, `assoc.rs`, `center_assoc.rs`, `doc/src/entity.rs`, `io/src/dxf_ext.rs`, `io/src/dxf_read.rs`, `io/src/dxf_write.rs` | Low | 1 (settings toggle; prerequisite now landed) |
| F23 | No Sheet Set Manager, eTransmit, Share, Traces, Markup Import, Activity Insights | menu items uncovered | Low-medium (team workflows) | 40–70 |
| F24 | No 3D: UCS, 3D views, orbit, solids, surfaces, meshes, sections, visual styles, materials, lights, rendering (150 menu items). Further narrowed 2027-01-02c: the UCS mechanism itself widened to a genuinely tilted (arbitrary-orientation) current UCS, not just axis-aligned ones. `Ucs` already stored a real origin+orthonormal-basis (not an enum), so `ucs_to_wcs_point` was already a fully general affine transform — only the 5 solid-primitive commands (`box`/`cylinder`/`sphere`/`wedge`/`cone`) artificially refused a non-axis-aligned current UCS. `box`/`wedge`/`cylinder`/`cone` now tessellate locally (exactly as they already do for World) and carry every vertex into WCS via the same general transform when the current UCS is genuinely tilted, producing a true `Mesh3d` (since `Box3d`/`Wedge3d`/`Cylinder3d`/`Cone3d` themselves still can't carry a 3D rotation — unchanged); `sphere` never needs the mesh fallback at all (a sphere has no orientation, so its centre-only repositioning already worked generally) and stays a `Sphere3d`. The `ucs` command additionally grew real AutoCAD `3point` UCS-definition semantics (`origin`/`xAxisPoint`/`onPlanePoint`, confirmed from Autodesk's own UCS command reference), additive to the pre-existing `origin`+`xAxis` shape — the only input shape that can describe an arbitrary tilt (the old shape always keeps Z close to world-up). World/axis-aligned behaviour for all 5 commands is byte-identical (same code path, proven via `to_bits()` regression tests). `torus`/`pyramid`/`polysolid` (found via the same `ucs_to_wcs_point`-caller grep this widening required) still refuse a tilted UCS — disclosed, not attempted this session; see `plan/STATUS.md`'s 2027-01-02c entry for the full description and the next-candidates note. Narrowed 2026-12-30 by EXTRUDE/REVOLVE/SWEEP/LOFT landing, completing Phase 3's whole swept-solid quartet: LOFT blends 2+ closed Region/LWPOLYLINE/CIRCLE/full-ELLIPSE cross sections (single outer loop only, no holes) into a ruled Mesh3d solid — straight ("Ruled") side walls between every consecutive pair of cross sections, capped at the first and last, with mismatched per-profile point counts reconciled by arc-length resampling to a common count. Further narrowed 2027-01-02: REVOLVE's own coplanar-axis restriction widened to accept a genuinely arbitrary (non-coplanar, skew) 3D axis — the original pure-2D closed-form sweep stays the fast/exact path whenever the axis happens to be coplanar (byte-identical, same tests unmodified), and a new general axis-angle (Rodrigues) rotation path, reusing a new `cadcraft_geom::Vec3::rotate_about_axis` primitive, handles any other axis position/orientation, with the "must not cross the axis" rule generalized to 3D via the same sign-consistency idea (now the Z-component of a 3D cross product, which collapses to the original 2D check exactly when the axis is coplanar). Further narrowed 2027-01-02b: SWEEP's own `scale`/`twist` restriction (previously accepted only at their 1.0/0.0 identity defaults) now implements both for real, matching AutoCAD's own documented SWEEP Scale/Twist options (confirmed from `help.autodesk.com`'s SWEEP command reference, not guessed) — `scale` linearly interpolates the profile's own in-plane size (about its own local frame origin) from 1.0 at the path's start to the given end value at its end; `twist` linearly interpolates an additional rotation of the profile about the path's own running RMF tangent from 0 degrees at the start to the given end value at the end, reusing the same `Vec3::rotate_about_axis` primitive REVOLVE's own widening added (not a new rotation helper, per this codebase's "search before building" convention). `scale` must be finite and strictly positive (zero/negative/non-finite refused, no mirroring/collapsing convention guessed); `twist` must simply be finite (any magnitude, including many full turns). The original unscaled/untwisted sweep is kept byte-identical when both are at their identity defaults (proven by a dedicated regression test, not just "doesn't crash"). Disclosed discretization nuance (same category as the pre-existing sharp-bend-ruled-loft note): the interpolation is only piecewise-linear between the path's own tessellated samples, so a path with very few samples under-resolves a large twist rate (confirmed via a live smoke test: a 3-sample straight path with `twist=90` on a circular profile showed a measurable volume deviation from the true rotation-invariant cylinder volume that a 21-sample equivalent path converged away from to within 0.2%). Disclosed, not guessed, scope narrower than real LOFT: no guide curves, no path curve, no Smooth Fit/Normal-to/draft angle, no tilted-plane/UCS cross sections, no hole loops — exactly mirroring EXTRUDE's own Direction/Path-mode disclosure. SWEEP's own spline/helix path curves remain explicitly out of scope (unchanged disclosure — both need a materially larger curve kernel than this slice's own scope); REVOLVE's own Object/X/Y/Z axis-input modes and open/spline/3D-curve profiles remain out of scope (unchanged disclosure). Still entirely missing: 3D views/orbit/navigation, a real surface/mesh modelling toolset beyond these 4 swept-solid commands, sections, visual styles, materials, lights, rendering | [parity-checklist](parity-checklist.md) | Medium (3D users) | 270–410 |

## UI/UX

Detail and evidence: [ui-parity.md](ui-parity.md).

Outlined fill highlights now keep deterministic contour starts and directions across pointer
repaints and GPU rebuilds, preventing the dashed preview from appearing to flicker (U6).

Options ▸ Selection can now require two separate clicks for a selection window (PICKDRAG 0)
or allow clicks and drag (2, default), saved in the user profile. Drag-only mode (1) remains unavailable.
| # | Gap | User impact | Est. |
|---|---|---|---|
| U4 | Tab snap cycling for the point-like modes (Endpoint, Midpoint, Center, Geometric Center, Node, Quadrant, Insertion) and for the computed/base-dependent modes with a real multi-candidate pool (Perpendicular, Tangent, Nearest, Intersection, Apparent Intersection) now offers every distinct candidate within the aperture, not just the closest one of each mode (two overlapping endpoints at a shared corner, or two nearby lines' own perpendicular feet, both offer); Extension and Parallel are acquired through cursor-tracking state rather than a static candidate list and still offer one candidate each. Typed snap overrides (`END`, `MID` … `NON`), the Shift/Ctrl+right-click snap menu and Tab cycling landed (#393), the menu's Temporary track point in #441. Re-audited 2026-12-17 against actual source, not this row's prose: Extension (EXT) and Parallel (PAR) are real, not toggles with no behaviour — `crates/engine/src/snap/tracking.rs`'s `candidate_from_prims`/`extension_near` compute a genuine dashed extension ray/circle from an acquired line or arc endpoint, and a genuine dashed parallel ray through the base point from an acquired line's direction, both rendered by `ui-egui/src/canvas.rs::draw_tracking` and already covered by `extension_runs_on_from_a_line_end_and_round_an_arc`/`parallel_path_through_the_base_point` (`crates/engine/tests/it/snap_tracking.rs`) — so this row was stale on that point, not the code. What that pre-existing coverage genuinely lacked (added this session, same file): proof the OSMODE EXT/PAR bits are not a no-op in the *off* direction (`extension_toggle_off_disables_the_extension_snap`, `parallel_toggle_off_disables_the_parallel_snap` — with the bit off, resting near/on the geometry acquires no extension/parallel data and a point past the reference resolves to the raw cursor, not a snapped coordinate; turning the bit back on and re-acquiring reproduces the pre-existing landed behaviour) and a degenerate-geometry regression (`degenerate_geometry_finds_no_extension_or_parallel_and_never_panics` — a zero-length line still snaps its coincident endpoint but carries no direction, so EXT attaches no extension path and PAR acquires nothing, computed without panicking; a real line far outside the aperture likewise tracks nothing). Verified: `cargo fmt --check` clean, `cargo clippy -p cadcraft-engine -p cadcraft-ui-egui --all-targets -- -D warnings` clean, `cargo test -p cadcraft-engine` (765 `it`-suite tests, 0 failures) and `cargo test -p cadcraft-ui-egui` (0 failures) both pass. Left exactly as before: Extension/Parallel still offer one candidate each rather than Tab-cycling a multi-candidate pool like the other modes now do | Low | 0–1 |
| U5 | Add Vertex on an arc segment now splits the same circle into two shorter arcs through the new vertex (projected onto the original arc), preserving curvature instead of straightening it (`cadcraft_engine::grips::split_bulge_at`, tested against mathematically-derived expected bulges plus hostile near-zero-length/near-180°/degenerate-arc inputs); a non-associative hatch's own boundary multi-functional grips (Add Vertex/Convert to Arc on the boundary vertices, distinct from the control grip) aren't implemented; the GRIPMULTIFUNCTIONAL system variable (the 0/1/2/3 access-method toggle) isn't wired up — hover and Ctrl-cycle are both always on. Hot-grip options (Base point, Copy, Undo, Reference, eXit), multiple hot grips and the polyline/line/arc grip menus landed (#425). 2026-12-16: hovering a multifunctional grip for ~0.6s now opens the same menu a right-click does (`GRIP_HOVER_SECS`, drawn as its own floating menu rather than egui's click-only `context_menu`, so hover can open it too), and Ctrl cycles a hot grip's options in place (`Session::grip_ctrl_cycle`, `Interactive::ctrl_cycle`, reusing the existing `Ask::Action` state machine — no new state machine). New multifunctional grips, each with an AutoCAD precedent checked first: a radius/diameter dimension's arrowhead grip gained Flip Arrow (AutoCAD forums confirm it, reusing the linear dimension's `flip1` flag since the two kinds never share an index); single-line text's grip gained a Justify cycle through Left/Center/Right/Middle keeping the on-screen anchor fixed (AutoCAD's JUSTIFYTEXT semantics; Aligned/Fit are skipped since they need a second point); a multileader's landing grip gained Add Leader/Remove Leader, sharing `mleader_edit.rs`'s own point-pushing/nearest-leader logic with the MLEADEREDIT command instead of reimplementing it; a hatch's control grip gained Origin Point/Hatch Angle/Hatch Scale (confirmed against AutoCAD's own "Object Grips" blog post and help, which show exactly those three options on a hatch's control grip). A true UI-level test of the hover delay itself isn't practical with the existing `egui_kittest` harness (no simulated wall-clock hover), so hover is proven by code review; the underlying cycle-index/state-transition logic has an engine-level test instead (`ctrl_cycle_steps_stretch_then_each_option_then_wraps`) | Low | 0–1 |
| U6 | Selection: the status-bar isolate indicator/button (no such control exists in the status bar architecture yet — bounded only alongside a broader status-bar-button pass, deferred). Press-drag windows (#63), the W, C, F, WP and CP keywords (#226), BOX, AUto, SIngle, Multiple, Group, Add, Remove and Undo, SELECTSIMILAR, ISOLATEOBJECTS/HIDEOBJECTS/UNISOLATEOBJECTS (#428), selection cycling (#1143), freehand lasso selection (reusing the WP/CP polygon machinery, window/crossing by drag direction), the CLass selection-filter keyword, and isolation saved with the drawing (OBJECTISOLATIONMODE 1, the default; `CADCRAFT_ISOLATION` XRECORD, round-tripping through DXF and DWG) all landed | Low | 1 |
| U7 | Right-click menus: palette menus are on the Layers rows, and backgrounds for the Properties, External References and Layers palettes (External References' background menu — Attach DWG..., Reload All References, Hide Palette — landed 2026-12-21, reusing XATTACH/-XREF/UI.DOCK; the Layers palette's own background menu — Layer Properties Manager..., Show All Layers, Thaw All Layers, Previous Layer, Unisolate All Layers (enabled only once LAYISO left something to restore), Hide Palette — landed 2026-12-22, reusing existing LAYER-family commands, opening below the last row or anywhere in the list when it is collapsed to just layer 0/Defpoints; the Tool Sets, QuickCalc and Block Authoring palettes' own background menus landed 2026-12-23 (commit pending), closing out #U7's remaining item: Tool Sets' background menu offers only Hide Palette (`shortcut_menus::toolsets_entries`, reusing `ui.dock` close — there is still no CUI-equivalent tool customization UI to offer honestly, and the group/tab controls are already reachable on the strip itself); QuickCalc's offers Clear and Clear History (`shortcut_menus::quickcalc_entries`, calling the same `QuickCalc::State::clear`/`clear_history` its own Clear button and the History section's own Clear History button now share) and Hide Palette; Block Authoring's offers a Place Parameter submenu of its own Parameters tab's BPARAMETER* tools and Action Tool (`shortcut_menus::authoring_entries`, reusing `authoring_palette::PARAMETERS` and BACTIONTOOL, each enabled only by its own command's existing `enabled` closure — i.e. only inside an open BEDIT session, same rule as the palette's own buttons) and Hide Palette; all three are wired into their dock panels the same way as Layers/Properties/External References, through `shortcut_menus::palette`, and covered by `tests/toolsets_palette_background.rs`, `tests/quickcalc_palette_background.rs` and `tests/authoring_palette_background.rs` (egui_kittest: a background right-click opens the new menu and not any on-screen button of the same name, and each item actually dispatches — Hide Palette removes the panel from the dock layout, Clear/Clear History mutate `CadApp::quickcalc`, and Place Parameter's Point starts the real `bparameter.point` interactive command). In-place layout tab rename, a Move or Copy dialog (position list + Create a copy, backed by a new `layout.move` engine command that reorders/duplicates tabs), Select All Layouts (highlights every layout tab and feeds that whole selection to Move or Copy together; not yet wired into batch Plot/Page Setup) and the command line's Paste (asks the OS clipboard via `ViewportCommand::RequestPaste` and fills the command-line buffer, bounded to 100,000 characters, without touching the drawing's own Paste/PASTECLIP) landed. The command menu (held right-click: Enter, Cancel, Recent Input, options, Snap Overrides, Pan/Zoom), the selection menu with object edits, command line, drawing tab, layout tab and palette menus landed (#512) | Low | 1 |
| U10 | SETVAR covers about 205 of ~1,000 variables (UNDO options, MREDO and UNDOCTL, and header variables such as CIRCLERAD, OFFSETDIST, POLYSIDES, HPNAME and the dimension variables in SETVAR ? landed, #461; typing a bare variable name as a command runs SETVAR on it; HPGAPTOL, HPASSOC, HPSEPARATE, HPORIGIN, HPORIGINMODE, HPISLANDDETECTION, HPANNOTATIVE, ARRAYASSOCIATIVITY and DWGCODEPAGE landed 2026-10-27; ANNOALLVISIBLE, ATTMODE, CELWEIGHT, ELEVATION, FILLETRAD, PDMODE, PDSIZE and THICKNESS — all already backed by the drawing header and used by existing commands — gained validated SETVAR table entries 2026-11-20; ANGDIR, BLIPMODE, DISPSILH, FACETRES, FILLMODE, ISOLINES, MIRRTEXT, PELLIPSE, QTEXTMODE, SKPOLY, SPLINETYPE, SURFTAB1, SURFTAB2, SURFTYPE, SURFU and SURFV landed 2026-11-21, `c537966a`; of these, FILLMODE/MIRRTEXT/ANGDIR already drove real behaviour elsewhere and just gained SETVAR-side validation, while DISPSILH/FACETRES/SURFTAB1/SURFTAB2/SURFTYPE/SURFU/SURFV are get/set-only — stored but with no 3D subsystem behind them yet, same honest caveat as before; AUNITS, AUPREC, LUNITS, LUPREC and INSUNITS (the UNITS command's own fields, previously only settable/gettable through the untyped generic header fallback — no range checking against the same bounds UNITS itself clamps to), LTSCALE (the `ltscale` command's own global dash-scale factor), CELTSCALE (new objects' linetype scale, read by `Session::current_common` whenever a new entity is created), TEXTSIZE (new text's default height, read by TEXT/MTEXT/ATTDEF/BATTMAN whenever a style's own height is 0), PSLTSCALE (a real render-time toggle — `cadcraft-render`'s `lt_factor` scales model-space dashes seen through a layout viewport) and SNAPANG (the SNAP command's own grid rotation, read by `snap::grid_frame`; kept in degrees directly, unlike ANGBASE/HPANG which CADCraft holds in radians, so it is its own `Kind::AnyReal` table entry rather than `Kind::Angle`) all gained validated SETVAR table entries 2026-12-21 — every one of these ten is driven by real existing behaviour, none are get/set-only additions; LIMMIN, LIMMAX, INSBASE and SNAPBASE were checked too but turned out to already be fully exposed and validated through the pre-existing generic header-variable path (`sysvars::set`'s `Value::Array`/`Value::Object` branch already runs every point-shaped SETVAR value through the same finite-point check), so adding table entries for them would have only changed their JSON shape (array vs `{x,y,z}` object) without any real gain — left alone, confirmed by the existing `setvar_point_variables_take_point_objects` test). IMAGEFRAME (0 off/1 on/2 on-but-not-plotted; `cadcraft_render::image`'s drawing already reads it) and MEASUREMENT (the metric/imperial flag read by `library.rs`'s hatch-pattern scaling, `mline.rs`'s default CMLSCALE, `annoscale.rs`, `view.rs` and the DXF reader's unit heuristics; always set at drawing creation, so this closes the untyped generic-fallback gap rather than adding new storage) gained validated SETVAR table entries 2026-12-22; CLAYER, CELTYPE, TEXTSTYLE, DIMSTYLE, CMLSTYLE, CTABLESTYLE and CMLEADERSTYLE — the seven "current X" variables every new entity/dimension/multiline/table/leader already reads off the header (`d.header.str("CLAYER"/"CELTYPE"/...)` throughout `cmd/draw.rs`, `cmd/annotate.rs`, `cmd/hatch.rs`, `cmd/draw2/mline.rs`, `cmd/table.rs`, `cmd/mleader_content.rs`) — also gained validated entries the same day: each now requires the name to already exist (CLAYER additionally refuses a frozen layer), canonicalized to the entry's own stored name, reusing the exact lookup each variable's own "make current" command already runs (`layer.current`, the `linetype` command's `current` option, `style.current`, DIMSTYLE Restore) instead of inventing new validation; three pre-existing OFFSET tests that set CLAYER to a layer name with no `layer.new` behind it were updated to create that layer first, matching AutoCAD's own CLAYER refusal of an unknown layer. ACADVER (canonicalized and range-folded through `Version::for_acadver`, the same fold `cmd/file.rs`'s `drawing_version` already uses to pick SAVEAS's own file format from the header's `$ACADVER` when no explicit version is asked for — a code newer than CADCraft writes folds up to 2018 exactly as opening such a file already would), HANDSEED (GETVAR now reports `Drawing::handseed`, the real counter `new_handle()` allocates from, instead of the header's inert `$HANDSEED` string that only matters transiently during DXF/DWG import; SETVAR bumps it forward through the same `Drawing::bump_handseed` check import already makes to avoid a new handle colliding with one already in the file — a lower value is accepted but has no effect, matching AutoCAD's own forward-only merge semantics) and XFADECTL (REFEDIT's ghost-copy transparency was a hardcoded `GHOST_FADE` constant in `cmd/blocks/refedit.rs`; wired to a new `Settings` field, 0-90, keeping CADCraft's existing default of 70 rather than AutoCAD's 50, read directly by `refedit.rs`'s own `to_host`) gained validated SETVAR entries 2026-12-23: a from-scratch repo-wide grep of every `.header.str/i64/f64/point/get(...)` call in `crates/engine/src/**` and `crates/render/src/**` for names outside the existing table found the pool of real, header-backed, still-only-generic-fallback variables essentially exhausted after the prior sessions' work (CECOLOR_RGB is already validated as part of CECOLOR's own flow; DIMSCALE/DIMTXT/DIMCLRD/DIMDSEP/DIMJOGANG and the rest of the ~70 DIM* names are already validated through the separate, pre-existing DIMVARS style-field fallback, not this table), so XFADECTL (a Settings toggle, not a header one) was added instead as a second, equally real source the same way GRIPSIZE/CURSORSIZE/etc. already are. Most other remaining AutoCAD names with no backing state here are also 3D-only (SHADEDGE, PROXYGRAPHICS...), tracked under F24, not a real gap on their own | Low-medium | 2–4 |
| U11 | VIEW Orthographic, UCS and background settings (Zoom Realtime and Dynamic, ZOOMFACTOR, named views (VIEW), tiled model viewports with saved configurations (VPORTS) landed in #463, MVIEW Restore into a layout confirmed landed and covered by tests on 2026-10-26, and VIEW ?/list and Restore now surface a stored view twist (degrees, kept but not applied to the 2D display) instead of silently dropping it, 2026-11-17) | Low | 1 |
| U12 | Navigation bar, CUI customisation, ViewCube drag (#7) (the Command Aliases dialog landed, #1381). An opt-in AutoCAD-for-Windows style Ribbon (`ribbon.rs`, Window ▸ Ribbon, off by default; the web build turns it on) landed 2026-11-18; the Home, Insert, Annotate, Parametric and View tabs now have real panels (2026-11-19: Insert's Block/Reference/Import, Annotate's Text/Dimension/Leader/Table, Parametric's Geometric/Dimensional/Manage, View's Navigate/Viewports/Palettes); 2026-11-20: Manage (Applications/Customization/Settings: APPLOAD, ALIASEDIT, OPTIONS), Output (Plot/Export to DWF-PDF/Batch Publish: PLOT, PREVIEW, EXPORT, PUBLISH) and Express Tools (Blocks/Modify/Text/Draw/Tools: BURST, BLOCKREPLACE, NCOPY, MOCORO, TXT2MTXT, BREAKLINE, ALIASEDIT) now have real panels too, reusing existing `CommandSpec`s with no new engine work. Collaborate shows an explicit unavailable-service message (F23). A customizable Quick Access Toolbar now provides allowlisted New/Open/Save/Undo/Redo/Print actions, with saved choices, bounded input and narrow-window scrolling; a local Info Bar shows drawing/space/dirty state and launches registered commands/aliases (no online search or accounts). Contextual Block Editor, Text Editor and Table Tools tabs now follow real editor/selection state, restore the previous tab on exit and scroll into view; their controls reuse block commands, the shared MTEXT formatter and explicit-handle table commands. Table mutations are disabled during interactive editing and on a locked selected table. An Action Recorder panel (no action-recording engine yet) remains missing. It isn't the default on native builds (no test migration done to make it mutually exclusive with Tool Sets there) | Low-medium | 10–15 |
| U13 | `.dxf` from Finder fails to open on macOS (#158) (window controls fixed, #161). **Diagnostic finding, 2026-11-23 (code read, not verified on a Mac — no Mac available here):** `apps/cadcraft/src/main.rs`'s cold-launch path (`cadcraft file.dxf` from a terminal, or a fresh double-click LaunchServices spawn) already collects positional CLI args into `files` and calls `app.open_path(f)` for each (lines ~274-285, ~405-407) — that path is correct. No code anywhere in the repo (`main.rs`, `craft-window`, the vendored winit fork) subscribes to macOS's "already-running app" file-open notification (AppKit's `application:openFile:`/`application:openURLs:`, delivered as an Apple Event, not argv, when Finder opens a document while the app is already running) — a `grep` for `Opened`, `kAEOpenDocuments`, `open_urls`, `applicationOpenFile` found nothing. **Hypothesis: #158 reproduces when CADCraft is already open and the user double-clicks a second `.dxf`** (cold launch while not running should already work via argv); fixing it needs either a winit-level event this fork doesn't expose yet (upstream `storytold/winit` work, out of this repo's scope) or new AppKit binding in `craft-window` (`storytold/craft-libs`, also a separate repo). Needs a Mac to confirm the reproduction scenario before committing to either fix | Medium | 1–2 |

## File formats

Detail: [file-format-parity.md](file-format-parity.md).

| # | Gap | User impact | Est. |
|---|---|---|---|
| FF1 | **[alpha blocker; safety subset accepted 2026-12-02; both of FF1's own disclosed "known, unfixed" limitations re-verified 2026-12-17 and found already addressed, not silent]** Native unsupported-content preservation (`crates/io/src/dwg_native.rs`, `crates/dwg/src/lib.rs`) remains open for the remaining gap below, but the two limitations the 2026-12-08b session disclosed are **stale, not current bugs** — re-checked against actual source and tests, not assumed from the old prose: (1) the `MAX_NATIVE` (200,000-record) truncation cap already produces a real user-facing note through the existing skipped-records mechanism, landed by commit `86420400` (2026-12-09, before this session): `capture_native` (`crates/dwg/src/lib.rs`) returns how many eligible records were left out past the cap, and `native_truncation_note` turns that into a `"DWG: … record(s) … left out …"` note pushed into `dwg_to_dxf_noted_native`'s notes, which reach the user the same way every other read note does (`crates/io/src/lib.rs:85` → `Drawing::read_notes` → `crates/engine/src/cmd/file.rs::add_read`'s `s.echo(note)` and `opened()`'s `warnings`); proven by the pre-existing tests `native_capture_past_the_cap_is_reported_not_silent`/`native_truncation_note_is_silent_when_nothing_was_truncated`/`native_truncation_note_wording_matches_count`. (2) a SAVEAS to a different DWG version does **not** silently drop a preserved native payload: `apply_native` only reattaches a payload whose recorded `version` matches the save's target, and `acadrust`'s own writer (`dwg_writer.rs`'s `validate`, read in this session — MPL-2.0, used unmodified, no other vendor source read) then refuses to encode *any* `Unknown` entity/object still missing compatible raw data for that version, rejecting the whole save with "compatible raw DWG data is required" rather than writing a DWG quietly missing the bytes — the same guard Top-10 #1's safety subset already relies on for the no-native-data case. New regression `crates/io/tests/it/roundtrip_audit.rs::dwg_native_payload_at_the_matching_version_never_blocks_a_save_and_a_mismatch_is_rejected_not_dropped` proves, through the real `cadcraft_io::write_with`/`read` path (not just the lower-level `cadcraft_dwg` API): a native payload at the matching version never blocks the save; reopening a payload that can't actually decode back still only ever ends as a reported `read_notes` entry, never a silent loss; and a version mismatch is rejected outright with the live drawing left unmutated (retrying at the matching version, or falling back to DXF, still works). A second new test, `hostile_native_payload_through_the_full_io_path_never_panics`, extends the existing lower-level `malformed_native_payload_does_not_panic` hostile-input coverage (garbage bytes, extreme handle-bit counts, an out-of-range type code, an empty payload, an empty version string) through the same full `write_with`/`read` path. **What is still a real, open gap, not just disclosed-but-fine**: CADCraft cannot *reconstruct* an existing object class's bytes across a version change (AutoCAD-grade re-encoding) — it can only keep bytes verbatim at the exact version they were captured at, or safely refuse; recovering a payload's bytes across a version change (rather than refusing) is real, unimplemented, future work, not a safety bug. "Other unknown-data edit/remapping limits remain to be audited" (this row's own phrase) was audited this session for the handle-renumbering path specifically: entity handles are not renumbered by CADCraft's own DXF/DWG bridge writer (`dxf_raw.rs::unknown_entity` writes `e.handle.hex()` verbatim, and `dwg_native::collect`/`read` key by that same live handle), so no reachable renumbering-drop case was found in today's source; if one exists it is narrower than FF7's already-known table/object-handle renumbering (a separate, already-documented row) and needs its own concrete repro, not a restatement of this phrase. **Re-re-verified 2026-12-26** (independent re-audit, own worktree `work/ff1-version-handle-fix`): re-read `crates/dwg/src/lib.rs`/`crates/io/src/dwg_native.rs` in full and re-derived the same conclusion from the source and `acadrust`'s `validate_unknown_records` (MPL-2.0, read again, unmodified) before trusting the prior session's write-up — a version-mismatched or never-captured native payload still reaches the writer with no usable raw data and the whole save is rejected with `"compatible raw DWG data is required"`, never written quietly incomplete. Two new regression tests close the remaining untested corners the task asked for: `crates/dwg/src/lib.rs::native::tests::native_payloads_with_handles_the_document_does_not_have_are_ignored_not_panicking` (a `NativePayloads` map can carry entries for handles the document has no entity for at all — a corrupt/forged handle reference, or leftovers from an unrelated capture; proves these stray entries are inert, never panic, and never block or redirect the attachment of a real match that is present) and `crates/io/tests/it/roundtrip_audit.rs::dwg_native_payload_rejected_across_the_widest_supported_version_downgrade` (the same rejection across the single widest version gap CADCraft writes, 2018 down to 14, rather than only the previously-tested R2004→R2013 pair). No production code changed: `crates/dwg/src/lib.rs` and `crates/io/src/dwg_native.rs` already implement the correct behaviour, as the prior session found. | High | Not re-estimated |
| FF2 | Multileader leftovers (native MULTILEADER read/write landed, #459): several landings per multileader (extra leader roots are folded into the lines), per-object overrides (leader colour and linetype, arrowhead symbol, text frame), annotative scale contexts; check the text placement of our MULTILEADER output in AutoCAD. **Per-object overrides landed 2026-12-23** (own worktree, not merged to `main`): `MLeader` (`crates/doc/src/entity.rs`) gained four per-instance override fields, each `None`/`false` meaning "inherit the style default" — the same `Option<T>`-override idiom DimStyle's own per-end fields already established — `leader_color: Option<Color>`, `leader_linetype: Option<String>`, `arrowhead: Option<String>` (an arrow-block name, mirroring DimStyle's DIMBLK1/DIMBLK2; an unrecognised/custom name is stored and round-tripped faithfully but renders closed filled, the same already-documented limitation as F7's own custom arrow blocks — no new rendering invented) and `text_frame: bool`. DXF round-trip uses the real, published MULTILEADER group codes from Autodesk's own DXF Reference ("Common MLeader Group Codes"): 91 `LeaderLineColor` (AutoCAD's raw-colour 32-bit integer encoding, not plain ACI — `crates/io/src/dxf_mleader.rs::{raw_color_decode,raw_color_encode}`, gated on the entity's own group-90 `Property Override Flag` bit `0x2` so the unconditional ByBlock filler AutoCAD always writes to 91 is never mistaken for a real override), 341 `LeaderLineTypeID` (an LTYPE handle, resolved/written through the same `rx.ltypes`/`cx.ltype` handle maps DIMLTYPE already uses), 342 `Arrowhead ID` (a BLOCK_RECORD handle, resolved/written through the same `cx.arrows`/`rx.brs` mechanism DimStyle's DIMBLK1/DIMBLK2 already use — built-in names get a generated block, so e.g. "Dot" round-trips as "_Dot" and still parses to the same arrowhead), and 292 `Enable Frame Text` (a plain boolean). Rendering (`crates/render/src/lib.rs`): the leader colour/linetype overrides are resolved the same way any other entity's own `Common::color`/`linetype` override already is (`resolve_common` against a copy of the entity's `Common` with the override substituted in) and genuinely change the leader line's/arrowhead's drawn colour and dash pattern; `text_frame: true` draws a plain stroked rectangle around the MText content's own bounding box (`cadcraft_doc::entity_bounds`, no new text-wrap logic). The JSON `mleader` and `mleaderedit` commands both accept `leaderColor`/`leaderLinetype`/`arrowhead`/`textFrame` (`crates/engine/src/cmd/mleader_content.rs::{json_overrides,apply_overrides}`; `mleaderedit` applies them regardless of `mode`, including an overrides-only call that adds/removes nothing). Tests: `per_object_overrides_round_trip_and_render_differently` and `hostile_override_groups_do_not_panic` (`crates/io/tests/it/mleader_roundtrip.rs`); `mleader_leader_color_override_draws_in_the_override_colour`, `mleader_without_leader_color_override_keeps_the_layer_colour`, `mleader_text_frame_draws_a_rectangle_around_the_text` (`crates/render/src/tests.rs`); `mleader_accepts_per_object_overrides_on_create`, `mleaderedit_sets_and_clears_overrides_without_adding_or_removing_leaders`, `mleader_overrides_reject_hostile_input_cleanly` (`crates/engine/src/cmd/mleader_edit_tests.rs`). Full gate clean (`cargo fmt --check`, `cargo clippy -p cadcraft-doc -p cadcraft-engine -p cadcraft-io -p cadcraft-render --all-targets -- -D warnings`, `cargo test` for those four crates, 0 failures). Still open, deliberately left for a future session: several landings per multileader (extra leader roots still fold into the lines, one landing per multileader) and annotative scale contexts for multileaders | Medium | 2–4 (per-object overrides done; remaining: several landings per multileader, annotative scale contexts) |
| FF3 | Save-version leftovers (DXF/DWG 2000–2018, binary DXF, SAVEAS `version`/`binary`, the default save version, and now the command-line `-SAVEAS` format/version/binary prompt all landed, #421, `3542d622`): **R14 DWG and R12 ASCII DXF output landed 2026-11-28** (`crates/dxf/src/version.rs` gained `Version::R12`/`R14`; `crates/io/src/dxf_write_r12.rs` is a dedicated genuine pre-R13 ASCII writer — no subclass markers, no mandatory handles, no OBJECTS/CLASSES sections, core entities only: LINE/POINT/CIRCLE/ARC/TEXT, LWPOLYLINE degrades to POLYLINE/VERTEX/SEQEND, INSERT+BLOCKS; `crates/dwg/src/lib.rs` now exposes `AC1014` through the existing `acadrust` bridge — R14 DWG was never blocked by the vendored dependency, which already supports it, only CADCraft's own version list didn't expose it); binary R12 DXF and R12 DWG are explicitly rejected with a clear error rather than silently written wrong (neither implemented). **MTEXT and ELLIPSE R12 degrade landed** (own worktree, `sprint23/ff3-r12coverage`, not merged to `main`): MTEXT degrades to one TEXT entity per plain-text line (formatting codes stripped with the existing `cadcraft_fonts::plain_mtext`, the same helper the DXF reader already uses for unsupported-version MTEXT; lines step down the MTEXT's own `height * line_spacing * 5/3` pitch, anchored to the matching row/column of the original attachment point, bounded to 10,000 lines so hostile/huge content can't allocate without bound); ELLIPSE degrades to a POLYLINE approximation (tessellated with the existing `cadcraft_geom::Ellipse::tessellate` — the same tessellator `cadcraft-render`'s clip path and the constraint model already reuse — closing the POLYLINE and dropping the duplicated closing vertex for a full ellipse, staying open for a trimmed arc; a zero-radius or non-finite ellipse degrades to a handful of coincident points instead of panicking or exploding in size). Both covered by hand-verified-group-code tests plus hostile-input tests (2 MB MTEXT content, 50,000 `\P` breaks, NaN/Infinity height/rotation/attach, zero-radius and NaN/Infinity ellipses) proving no panic. **DIMENSION (linear and aligned only) R12 degrade landed 2026-12-25** (own worktree, `sprint24/ff3-dimension`, not merged to `main`): `dxf_write_r12.rs` gained `dimension_to_r12`, writing the real group codes the genuine AutoCAD Release 12 DXF Reference lists under "DIMENSION" — `2` (pseudo-block name, written empty, see below), `3` (dimension style name), `10`/`20`/`30` (definition point), `11`/`21`/`31` (text midpoint, computed from `cadcraft_render::dimension_geometry` unless the user moved the text), `70` (dimension type: `0` rotated/linear, `1` aligned, `| 128` if user-positioned), `1` (user text override), `13`/`23`/`33` and `14`/`24`/`34` (extension line definition points), `50` (rotation angle, linear only) and `53` (text rotation). Group `70`'s bit `32` ("block reference used only by this dimension") is deliberately never set: later editions of the same Reference state that bit is "always set in R13 and later releases", implying R12 predates it, and R12's own reference table never mentions it — not guessed at. Group `42` (actual measurement) is also omitted: it is undocumented in the R12-era Reference (only appears from R13 onward in every source checked), so rather than guess, it's left out. The pseudo-block (group `2`) that would hold the dimension's *rendered* picture (arrows, extension lines, dimension line, text glyphs) is written empty — generating that anonymous block's own geometry is a separate, bigger piece of work not attempted here; a reader that regenerates dimension graphics from the definition points alone (as AutoCAD itself does on open) displays this correctly, one that only plays back the pseudo-block's own entities would see nothing. Angular (2-line and 3-point), ordinate and arc-length dimensions are left out entirely (not guessed at): their own group codes (`16`/`26`/`36` and others) depend on a mapping this session chose not to assume without being certain which of `Dimension`'s `p13`..`p16` fields the R12 Reference's per-subtype point meanings actually correspond to. **Radius and diameter R12 degrade landed 2026-12-26** (own worktree, `work/ff3-r12-radius-diameter`, not merged to `main`): `dimension_to_r12` now also writes type `4` (radius) and `3` (diameter), with `15`/`25`/`35` as the point on the circle/arc (`Dimension::p15`) and `10`/`20`/`30` as the circle's centre (`defpt`) — Autodesk's own "Radial and Diameter Dimension Group Codes" table states this pairing explicitly, and it matches how `cadcraft_render::dimension_geometry` and the DXF *reader* already interpret those same two fields for these two kinds — plus `40` (leader length), written as the distance from that circle point to the rendered text position since CADCraft's own dimension model keeps no separate stored dog-leg/bend point (a documented approximation of the *value*, not a guess at the group code, which the spec confirms exists for exactly this purpose). Groups `13`/`14` (extension-line origins), meaningless for these two kinds, are no longer written for them. Covered by real group-code tests (type `3`/`4`, the centre/circle-point pairing, and a finite non-negative leader length) plus hostile-input tests (NaN/Infinity centre and circle point, zero-radius) proving no panic. Angular, ordinate and arc-length dimensions remain the open DIMENSION gap. Covered by real group-code tests (linear and aligned each check their own exact group codes, including that `50` is linear-only and that bit `128` plus the user's own text/position round-trip) plus hostile-input tests (NaN/Infinity definition points, rotation and text-rotation, and a degenerate zero-length aligned dimension) proving no panic, and a left-out-kinds test proving the remaining `DimKind` variants are silently skipped rather than mis-written. HATCH, SPLINE, 3D solids, tables, leaders, tolerances, viewports, ATTRIB and paper space/layouts are still not representable in the R12 writer (documented in its own module doc comment, degrade/omit per construct, never panics) — these remain the next disclosed steps, not yet attempted; SAVEAS's own menu/keyword list doesn't mention R12/R14 yet though the `version` param already accepts them. The native Save dialog still can't pick the version per file (rfd, the OS file-picker crate, doesn't report which filter the user picked; File > Default Save Format sets the version for untitled drawings instead) | Low | 1–3 (R12 DXF core entities + R14 DWG done; MTEXT/ELLIPSE R12 degrade done; DIMENSION linear/aligned/radius/diameter R12 degrade done; remaining: DIMENSION angular/ordinate/arc-length, the DIMENSION pseudo-block's own rendered geometry, HATCH/SPLINE/3D solids/tables/leaders/tolerances/viewports/ATTRIB/paper-space R12 coverage, binary R12 DXF, R12 DWG, SAVEAS menu wording, the rfd filter limitation) |
| FF4 | Code-page leftovers (pre-2007 DXF read and write their `$DWGCODEPAGE` landed, #505 and 2026-11-21: Johab/DOS 437/850/852/855/857/860–865/869 already decode correctly on read, and keep their declared page on save instead of downgrading to ANSI_1252, confirmed by `johab_and_dos_code_pages_are_also_kept_before_2007`); left: acadrust (our DWG dependency) approximates these same DOS code pages in pre-2007 **DWG** specifically (DOS437 as 866, DOS850 as 1252) — a third-party library limitation, not CADCraft's own DXF code | Low | 0–1 |
| FF5 | **[alpha blocker, agent half landed 2026-11-24]** Real-file corpus (`storytold/cadcraft-corpus`), open → save → reopen tests, black-box check in AutoCAD. `cargo xtask corpus` now runs a real open→convert(DXF)→reopen and open→convert(DWG)→reopen check (stable `entityCount`) against every file under `CADCRAFT_CORPUS_DIR` (`xtask/src/corpus.rs`) — a no-op that never fails CI when the env var/corpus isn't set up, verified end to end against synthetic sample files (`cadcraft-cli sample`). What's still missing and needs the human owner: the actual `storytold/cadcraft-corpus` repo with real, licensed third-party DWG/DXF files (an agent cannot create or license these itself), and the AutoCAD black-box check (opening CADCraft's output in real AutoCAD) | High | 0 (agent half); the rest needs the owner |
| FF6 | **[found already done, re-checked 2026-11-24]** DWG throughput: a 10 MB DWG took ~2 min to fail (#57). acadrust (used unmodified per `crates/dwg/Cargo.toml`) is the only thing slow here, so its raw decode speed genuinely cannot be improved from this repo. What CAN be fixed, and already was (`crates/ui-egui/src/opening.rs`, issue #694): OPEN now reads/decodes on a worker thread (`Opening::start`, `cmd::file::read_file` — the pre-existing "slow half of OPEN" split, `cmd::file::finish_open` is the fast half that touches the Session), the window keeps painting with an "Opening... Ns" card and spinner, and `finish_opening()` installs the drawing once ready. Wired from every real entry point (File > Open in `menus.rs`, drag-and-drop in `chrome.rs`/`docking.rs`/`lib.rs`). Tested (`opening::tests`, 2 tests, passing). The underlying file genuinely still takes ~2 minutes to parse — that part is unfixable without forking acadrust — but the UI no longer freezes or looks hung while it does. Only real remaining gap: no cancel button on the "Opening..." card (`Opening` has no `cancel`/`abort` method) | Low now (was high) | 0 (done); ~1–2 if a cancel button is wanted |
| FF7 | **[closed this session]** Table record and OBJECTS-section object handles from another program's file were always renumbered from a fresh counter, even on the very first save (entity handles were already kept via `Entity::handle`, #495). Root cause, found by reading the actual reader/writer (not assumed from the old one-liner): table records (`table_head`/`record_head` in `crates/io/src/dxf_write.rs`) and most OBJECTS-section entries (the named object dictionary and its `ACAD_GROUP`/`ACAD_MLEADERSTYLE`/`ACAD_TABLESTYLE`/`ACAD_LAYOUT` sub-dictionaries, `BLOCK_RECORD`) always called a sequential `W::h()`; nothing captured or reused a record's original file handle. Fixed by extending the same mechanism: `Drawing::preserved_handles` (`crates/doc/src/lib.rs`) is a `(kind, name) → Handle` map built unconditionally on every DXF read (`preserved_record_handles`, `crates/io/src/dxf_read.rs`) from the file's own TABLES-section records and the root dictionary's well-known entries/members; `W::h_named(kind, name)` (`crates/io/src/dxf_write.rs`) asks that map first and falls back to a fresh handle only when there is no entry or it is already spoken for. Covers LAYER, LTYPE, STYLE (named only — an unnamed shape-file STYLE record still gets a fresh handle, there is no name to key it by), VIEW, UCS, APPID, DIMSTYLE, BLOCK_RECORD (named user blocks and `*Model_Space`/`*Paper_Space*`, not the anonymous `*D`/`*A`/`*T` generated blocks, which #495 already regenerates by its own rule), the root named object dictionary, its `ACAD_GROUP`/`ACAD_MLEADERSTYLE`/`ACAD_TABLESTYLE`/`ACAD_LAYOUT` sub-dictionaries and their named members (GROUP, MLEADERSTYLE, TABLESTYLE, LAYOUT objects). **Not covered** (narrower than the row used to imply, stated honestly): VPORT (its name can repeat for a tiled configuration, so there's no unique key), MLINESTYLE and SCALE dictionary members, and the generic foreign/unmodelled-object passthrough (`crates/io/src/dxf_raw.rs`'s `Foreign::objects`, #528) still renumbers above the written handles by design — those remain open, smaller follow-ups, not blocking FF7's own close. Hostile input (two different source records claiming the same original handle) never panics and never writes a duplicate: `W::used` tracks every handle already handed out (reused or fresh) and `h()`'s fresh counter skips any value already claimed, so the second claimant silently falls back to a fresh handle instead of colliding — this same fix also closed a latent, newly-introduced general collision between a reused handle and the `$HANDSEED` header value / generated dimension-block entity handles, both of which used to read `next` directly instead of going through the collision-checked path. Tests: `crates/io/tests/it/ff7_foreign_handle_preservation.rs` — `table_records_and_dictionary_group_handles_survive_the_first_save` (a hand-authored foreign DXF with sparse AutoCAD-style handles on LAYER/STYLE/APPID/DIMSTYLE/BLOCK_RECORD and the dictionary/GROUP chain, open → save → reopen, every original handle intact, then stable from the second save on), `colliding_original_handles_never_write_a_duplicate` (two LAYER records sharing one source handle: reads without panicking, writes with no duplicate handle anywhere in the file, stable from the second save on), `entity_handles_are_still_kept_across_several_own_saves` (regression guard: entity handles unaffected). Full existing `cadcraft-io`/`cadcraft-dwg`/`cadcraft-doc`/`cadcraft-engine` suites re-run clean (0 failures) alongside the new tests. | Low | 0 (closed); 1–2 if VPORT/MLINESTYLE/SCALE/generic-foreign-object preservation is wanted too |
| FF8 | **[narrowed 2026-12-04; wired into real text rendering 2026-12-15; big-font (CJK) container landed 2026-12-22]** `crates/fonts/src/shx.rs`'s clean-room SHX binary reader parses all four container formats — "AutoCAD-86 shapes 1.0/1.1", "AutoCAD-86 unifont 1.0" and now "AutoCAD-86 bigfont 1.0" (`parse_bigfont`: a lead-byte range table plus an index of `(code, byte_len, absolute_offset)` triples pointing at the same NUL-terminated-name-then-byte-code records the other two formats use — cross-checked against independent, mutually consistent, non-GPL/LGPL/AGPL public descriptions of that byte layout, since neither Autodesk's published Customization Guide nor the MIT-licensed `ezdxf` library describe/parse this one) — and interprets a glyph's shape byte-code (vectors, displacements, octant/fractional/bulge arcs, subshapes, push/pop, scale — bounded against malformed/cyclic/truncated input, the *same* interpreter for all four formats, not reimplemented for big fonts). All four are genuinely reached by the real text pipeline, not just metrics-only: `TextFont::resolve`/`resolve_with_big_font` (`crates/fonts/src/lib.rs`) finds a user's own installed `.shx`/`.shp` file by name via `shx::find` (mirrors `ttf::find`'s installed-font search, configured by `CADCRAFT_SHX_DIRS`) and returns `TextFont::Shx(primary, big)`, linking a text style's pre-existing `TextStyle::big_font` field (`crates/doc/src/tables.rs`, already DXF-round-tripped before this change, `crates/io/src/{dxf_read,dxf_write}.rs`); a real `Outliner` draws full vector/arc glyph outlines, and `shape_line`/`text_width`/`space_width` all dispatch to `shx::shape`/`shx::width`, which now try the primary font first and the linked big font for a character the primary font doesn't define — the one chokepoint every consumer (TEXT, MTEXT wrapping, dimension text placement, PDF/SVG/canvas rendering, `crates/render/*`, `crates/io/src/dxf_write.rs`) already goes through, updated at all 8 of its `TextFont::resolve` call sites to pass the style's `big_font` through. **Still not done, disclosed in `crates/fonts/src/shx.rs`'s module doc**: a big font's characters are looked up by the drawn character's own Unicode code point, not by re-encoding it into the double-byte code page (GB2312/Big5/KSC 5601/Shift-JIS…) a real CJK big font's codes are actually numbered in, so a synthetic/Unicode-numbered big font (this module's own tests) round-trips exactly but a real DBCS-numbered one won't line up without that translation; composite ("extended") big-font characters (Autodesk's "About Defining an Extended Big Font File") are not specially interpreted; vertical text; bulge curvature on codes 12/13 is a straight-line approximation | Low (all four container formats parsed and wired; code-page translation and vertical text remain) | 0–1 (code-page translation would need a per-font code-page table; vertical text) |
| FF9 | **[closed 2026-12-22]** Both halves of this row are now done. Linetype SHAPE elements (a complex linetype's `[shapename,file.shx,S=,R=,X=,Y=]`, DXF LTYPE `74` bit 4 / `75` shape number) draw the real glyph: `crates/render/src/linetype_text.rs` (previously TEXT-only, the module doc explicitly said shapes "draw nothing") resolves the element's `340` text style to its SHX/SHP font file through the existing `cadcraft_fonts::shx::find` lookup and draws `ShxFont::glyph_outline`'s real vector/arc strokes at the element's position/scale/rotation/X-Y offset along the dashed line, reusing the clean-room SHX byte-code interpreter landed as FF8. Hostile inputs (no/unresolvable style, a missing or unparseable SHX/SHP file, an out-of-range or malformed shape number) skip that instance and draw nothing — `hostile_shape_elements_never_panic_and_draw_nothing`. **`.pc3` plotter configuration files**: re-investigated this session by reading the actual Page Setup/Plot code first, as instructed, rather than assuming the prior "remains unsupported" wording was still accurate — it was stale. CADCraft has carried a complete, clean-room `.pc3`-equivalent since the initial import, predating this row's own analysis: [`cadcraft_doc::PlotterConfig`](../crates/doc/src/plotter.rs) is a saved, named, reusable plotter/printer device (output kind PDF/PNG/SVG, raster resolution, default orientation, a named list of paper sizes each with its own printable-area margins) serialized the same way `.ctb`/`.stb` plot style tables are (`*.plotter.json`, UTF-8 JSON with a `cadcraftPlotter` format marker, `PlotterConfig::to_file_text`/`from_file_text`) and kept in the exact same kind of host-provided store (`crates/engine/src/cmd/plotters.rs`'s `PlotterStore`: the `plotters` folder of the CADCraft settings directory natively, in-memory on the web, following `PlotterStore` just like plot-style tables follow their own host store). PLOTTERMANAGER/-PLOTTERMANAGER (`CommandSpec`, menu `File > Plotter Manager...`, typed option prompts) lists, creates, edits, saves/loads (as text, for a UI file picker) and deletes named devices, with three fixed built-ins (`CADCraft PDF/PNG/SVG`) alongside the user's own; PAGESETUP's existing `device`/`paper` parameters (`crates/engine/src/cmd/plotters.rs::page_device`) already resolve a device by name and copy its chosen paper's size/margins/orientation into the layout's `PageSetup`, and PLOT/EXPORTPDF (`plot_options`) resolve a layout's or an explicit `device` the same way for the actual plot. A `PageSetup.device` holds only the device's *name*, never its fields — exactly how a real `.pc3` reference round-trips in DXF: it already wrote/read as DXF LAYOUT group `2` ("plot configuration name", `crates/io/src/dxf_write.rs`/`dxf_read.rs`, `none_device` sentinel for "no device") and survives DWG the same way the rest of a layout's `AcDbPlotSettings` fields do. **This session's contribution**: confirmed all of the above by reading the real code (not re-implementing a parallel, redundant system) and closed the one real gap — there was no test proving a layout's named device reference specifically survives a DXF (text/binary, R2000/R2018) and DWG save/reopen and still resolves to the same saved device afterward, nor a focused hostile-input test for a page setup naming a plotter config file that was never saved/has since been deleted (clean "unknown device" error, never a panic, inline page settings untouched) or for corrupt/malformed saved `.plotter.json` files (bad JSON, missing marker, a future format version — refused, and never corrupt or block a good device alongside them). Four new tests added to `crates/engine/tests/plotters.rs`: `saved_plotter_config_reloads_by_name_with_matching_fields`, `layout_plotter_config_reference_survives_dxf_and_dwg_round_trip`, `missing_plotter_config_file_never_panics_and_falls_back`, `corrupt_plotter_config_files_never_panic_and_leave_good_ones_usable`. No other code change was needed or made; a second clean-room reimplementation of the same feature would have been pure duplication. Genuinely out of scope and not claimed here: literally parsing Autodesk's binary `.pc3`/HDI driver format (never attempted, per AGENTS.md's clean-room rule — there is no clean public spec of that binary layout), and PMP-style per-printer custom media/calibration data, which no CADCraft output device (PDF/PNG/SVG) has a use for. | Low | 0 (closed) |
| FF10 | PDF import and underlays (PDFATTACH) remain unsupported. Native PNG/JPEG IMAGEATTACH and pixel rendering implemented 2026-11-30: canvas texture meshes, CPU PNG plots, shared PDF image objects and SVG embedded images; affine placement, IMAGE/XCLIP/viewport clipping, draw order, alpha and frame modes. Missing/corrupt/over-limit images retain diagnostic outlines; other raster formats and browser resource loading remain open. Existing PDF text/layers/multi-sheet/hyperlink support is unchanged | Medium | Not re-estimated |
| FF11 | DWF/DWFx, DGN, WMF, EPS, ACIS/STL and other exchange formats | Low-medium | 50–100 |
| FF12 | DWG in the web build | Medium | 6–10 |
| FF13 | R12 DWG (ASCII R12 DXF and R14 DWG landed 2026-11-28, see FF3; **binary R12 DXF landed 2026-12-22**: `crates/io/src/dxf_write_r12.rs` gained `write_r12_binary`, sharing the ASCII writer's logical section/entity builder — a new private `tags()` helper — and encoding it with the same `cadcraft_dxf::write_binary` group-code/value byte layout every other version already uses, instead of ASCII text pairs; `SaveOptions { version: R12, binary: true }` now writes it instead of erroring, wired through the existing SAVEAS JSON params and `-SAVEAS` command-line prompt with no extra code since both already call `write_with`; tests prove a real binary R12 DXF written then read back by CADCraft's own DXF reader keeps the same entity count and geometry as the ASCII R12 file for the same core entity set (LINE/POINT/CIRCLE/ARC/TEXT/LWPOLYLINE-as-POLYLINE/INSERT/BLOCKS), and that MTEXT/HATCH-style not-yet-R12-representable entities degrade/omit the same way without panicking; CADCraft's binary decoder is version-agnostic so this is read back correctly by CADCraft itself, but genuine AutoCAD-authored R12 binary files may use a distinct pre-R13 byte layout not specifically sourced/verified here — see `docs/file-format-parity.md`). **R12 (AC1009) DWG remains open** (a separate, bigger item: CADCraft's R12 support is DXF-only; the DWG bridge still rejects R12 explicitly) | Low | 4–12 |
| FF14 | SVG import leftovers (shapes, paths, groups and Inkscape layers landed, #636; rounded rectangle corners landed, 2026-11-19, `rx`/`ry` on `<rect>` become bulge-vertex polyline corners, with non-finite/negative values treated as 0 and both radii clamped to half the side; `<use>` references landed, 2026-12-22, `crates/io/src/svg_read.rs`: a one-pass pre-scan remembers every `id`-bearing element's raw XML anywhere in the document — forward or backward references, not only inside `<defs>` — and a `<use href="#id">`/`xlink:href` replays that element with its own `x`/`y`/`transform` composed on top of the current mapping; a cycle/depth guard (`MAX_USE_DEPTH`) and byte/count caps on the remembered `id`s (`MAX_DEFS`, `MAX_DEFS_BYTES`, `MAX_DEFS_SCAN_DEPTH`) bound hostile/cyclic/deeply-nested input; `<use>` targeting `<symbol>`/nested `<svg>` is left out, not mis-rendered, since their own-viewport semantics aren't implemented): still no CSS classes (`<style>`), fills and gradients, text or embedded images, and `<use>` onto `<symbol>`/`<svg>`. Opening such a file names what was left out (#627) | Low-medium | 2–3 |

## Hardware

Detail: [hardware-parity.md](hardware-parity.md).

| # | Gap | Est. |
|---|---|---|
| H1 | 3Dconnexion SpaceMouse (needs the device and 3D views) | 6–10 + human |
| H2 | Multi-monitor: floating palettes on other screens, per-monitor DPI (PR #110 for Windows 11 DPI) | 4–6 |
| H3 | Plotters and system printers (PC3 devices) beyond PDF files | 6–10 |
| H4 | Pen tablets / digitizer (TABLET) | 3–5 + human |
| H5 | Screen magnifier tracking (#39, PR #187) | 1–2 |

## Localization

Detail: [localization-parity.md](localization-parity.md).

| # | Gap | Est. |
|---|---|---|
| L1 | Catalog covers the UI (989 rows, #36) but not engine diagnostics, CLI/MCP replies or command history | 4–6 |
| L2 | AutoCAD for Mac's other languages (zh-Hans, es, fr, ja, ko, it; de landed 2026-10-11) plus pt, hi, ar, id, vi from the standard's list | 35–55 + native review |
| L3 | Complex-script shaping for Devanagari and other Indic scripts in drawing text; RTL (mirrored) UI. Arabic-script shaping and bidi in drawing text landed (#287) | 20–30 |
| L4 | IME fixes on every platform (PRs #110–#119); vertical text styles | 6–10 |

## Stability

| # | Gap | Evidence | Est. |
|---|---|---|---|
| S2 | ~~`cargo fmt --check` fails on main~~ fixed on main (8fceaaf) | — | 0 |
| S3 | 1 open PR, awaiting review | `gh pr list` | 2–4 |
| S4 | Open correctness issues (closing a tab and browser saves fixed, #76, #133; extents union of far-apart geometry (#166) and lines not visible mid-command (#44) checked and closed, see revision history). ~~browser plot shows raw PDF bytes (#134)~~ — checked 2026-11-21, already fixed: `deliver_file` sets the right MIME (`application/pdf`/`image/png`/`image/svg+xml`) and goes through the browser's `<a download>` anchor, which forces a real save instead of inline navigation (proven by `web_export_delivers_a_download_instead_of_writing_a_path`); Plot Preview never touches PDF bytes at all — it renders a PNG into an egui texture shown inside the app's own dialog. No remaining known open issue in this row | issues | 0 |
| S5 | No smoke test of every command through the UI (PR #42 proposes one). First batch landed (sprint7/smoke-sweep): a reusable JSON/engine-level smoke harness (`crates/engine/tests/it/command_smoke_sweep.rs`) drove 66 `CommandSpec`s — every Draw-menu creation command (39, trivial params on a fresh drawing), 9 Draw-menu commands needing one built fixture entity/boundary (DIVIDE, MEASURE, CENTERMARK, CENTERLINE, REGION, BOUNDARY, HATCH, ATTDEF, BLOCK) and 18 Modify-menu commands needing a real selection (MOVE/COPY/ERASE-style, each given its own fresh entity's handle) — through `Session::execute`, asserting success and (via the existing `catch_unwind` guard) no panics. Second batch landed (sprint10/smoke-sweep2): a sibling file (`crates/engine/tests/it/command_smoke_sweep2.rs`, same harness/conventions) adds 55 more commands, bringing the running total to 121 — every Dimension-menu command plus LEADER/QLEADER/MLEADER/TOLERANCE (16: DIMLINEAR, DIMALIGNED, DIMANGULAR, DIMRADIUS, DIMDIAMETER, DIMARC, DIMORDINATE, DIMCONTINUE, DIMBASELINE, QDIM, DIM, MLEADER, LEADER, QLEADER, TOLERANCE), TRIM/EXTEND on a real intersecting-geometry fixture (2), the solid-editing boolean trio on real overlapping-region fixtures (3: UNION, SUBTRACT, INTERSECT), the CIRCLE tangent-tangent-radius/tangent-tangent-tangent and ARC continue-from-last-point variants (3: `circle.ttr`, `circle.ttt`, `arc.continue`), and a representative slice of File/Edit/View/Format/Tools/Insert menu commands with a documented trivial default (31: U, REDO, CUTCLIP, COPYCLIP, PASTECLIP, SELECTALL, FIND, SELECT + ERASE.SELECTION, COLOR, LINETYPE, LWEIGHT, UNITS, LIMITS, STYLE, DDPTYPE, LAYER.NEW, RENAME, LAYCUR, LAYMCUR, LAYMCH, LAYISO, LAYFRZ, LAYLCK, LAYULK, GROUP, UNGROUP, ISOLATEOBJECTS, HIDEOBJECTS, UNISOLATEOBJECTS, SELECTSIMILAR, DIST, ID, TIME, STATUS, CAL, AREA, LIST). This is explicitly **not** the native-UI widget-by-widget sweep PR #42 proposed — no egui, no mouse/keyboard prompts, no screenshots — and it covers ~121 of 500+ registered commands. Still remaining: every `UI_COMMANDS`-only entry (`crates/ui-egui/src/menus.rs`, no JSON form — needs PR #42, not this harness), and File/Edit/View/Format/Tools/Insert commands needing a real file path or external resource (OPEN, SAVEAS, IMPORT/EXPORT, INSERT with `file`, XREF attach, IMAGE attach, PLOT, Batch Publish, Sheet Books to PDF, Run Script…), deliberately skipped rather than faked. No real bug was found by either pass (all 66 first-batch and all 55 second-batch commands succeeded on their documented trivial/fixture params on the first clean run). Third batch landed (sprint13/smoke-sweep3): a sibling file (`crates/engine/tests/it/command_smoke_sweep3.rs`, same harness/conventions) adds 55 more commands, bringing the running total to 176 — drafting-settings toggles and transparent view commands (10: GRID, SNAP, ORTHO, OSNAP, OTRACK, POLAR, ISOPLANE, DYNMODE, PICKSTYLE, MREDO), Layer Tools commands the first two batches didn't reach (12: LAYOFF, LAYON, LAYTHW, LAYUNISO, LAYERP, LAYDEL, LAYMRG, LAYER.SET, LAYER.CURRENT, LAYER.DELETE, LAYERSTATE.SAVE, LAYERSTATE.RESTORE), Inquiry commands with all-optional trivial defaults plus MASSPROP on a real region fixture (8: ENTITIES, USAGE, SHAPES, LOOPS, COUNT, COUNTLIST, TEXTS, MASSPROP), the ARRAY command family including the associative-array edit lifecycle (6: ARRAY, ARRAYRECT, ARRAYPOLAR, ARRAYPATH, ARRAYEDIT, ARRAYCLOSE), Modify-menu commands needing a real fixture (7: PEDIT, SPLINEDIT, MOCORO, ALIGN, NCOPY on a real block reference, STRETCH, OVERKILL), Draw Order and Bring Annotations to Front (6: DRAWORDER, DRAWORDER.FRONT, DRAWORDER.BACK, DRAWORDER.ABOVE, DRAWORDER.UNDER, TEXTTOFRONT), and Format-menu style/variable/cleanup commands (6: DIMSTYLE, MLSTYLE, TABLESTYLE, SETVAR, GETVAR, PURGE). One fixture bug was found and fixed during authoring (ARRAYCLOSE needs an active ARRAYEDIT `source` editing session, not just any associative array — not an engine bug, a test-fixture ordering mistake caught by the first run); all 55 third-batch commands then succeeded on their documented trivial/fixture params. Fourth batch landed (sprint16/smoke-sweep4): a sibling file (`crates/engine/tests/it/command_smoke_sweep4.rs`, same harness/conventions) adds 54 more commands, bringing the running total to 230 — Drawing Utilities and the Inquiry commands the first three batches left open (6: AUDIT, MEASUREGEOM, `radius.measure`, `angle.measure`, `volume.measure`, COUNTTABLE on a real block-reference fixture), ATTDISP plus its three View-menu shortcuts and the named-view set/get pair (6: ATTDISP, `attdisp.normal`, `attdisp.on`, `attdisp.off`, `view.set`, `view.get`), View-menu zoom and tiled-viewport commands (5: `zoom.extents`, `zoom.window`, `zoom.previous`, `-vports`, `vports.activate`), the Block Editor lifecycle and Insert-menu attribute tools (8: BEDIT, BSAVE, BCLOSE, BSAVEAS, BATTMAN, ATTSYNC, BURST, BLOCKREPLACE, each on a fresh block/attribute fixture), Dimension-menu and Multileader-menu commands needing a real dimension or multileader fixture (10: DIMBREAK, DIMSPACE, DIMJOGLINE, DIMINSPECT, DIMEDIT, DIMOVERRIDE, DIMDISASSOCIATE, MLEADERALIGN, MLEADERCOLLECT on a real block-content multileader pair, MLEADERSTYLE), Modify-menu commands needing a real fixture (6: GROUPEDIT, HATCHEDIT, HATCHTOBACK, SCALELISTEDIT, `matchprop.settings`, `properties.set`), Draw-menu construction commands and Express Tools (8: MPOLYGON, MPOLYGONEDIT, SUPERHATCH on a block reference's own boundary, GRADIENT, BLEND, BREAKLINE, TXT2MTXT, `txt2mtxt.settings`), and the Layout-menu lifecycle (5: `layout.new`, `layout.set`, `layout.list`, `layout.rename`, `layout.delete`). Two param-shape surprises were found and worked around during authoring (MLEADERALIGN's `option: "current"` still requires `to` and a two-point `direction`, not an angle, despite the params doc listing `angle?` as an alternative; `vports.activate` needs a real tiled-viewport configuration from `-vports` first, not just the session default) — not engine bugs, test-fixture param mistakes caught by the first run; all 54 fourth-batch commands then succeeded on their documented trivial/fixture params. Fifth batch landed (sprint13/smoke-sweep5): a fifth sibling file (`crates/engine/tests/it/command_smoke_sweep5.rs`, same harness/conventions) adds 53 more commands, bringing the running total to 283 — Draw-menu creation commands the first batch didn't reach (14: POINT, `point.multiple`, POLYGON, RAY, XLINE, DONUT, ELLIPSE, `ellipse.axis`, `ellipse.arc`, MTEXT, 3DPOLY, HELIX, `spline.cv`, MLINE), the CIRCLE/ARC point-based variants beyond Center-Radius/TTR/TTT/3-Points/Continue (12: `arc.sce`/`.sca`/`.scl`/`.sea`/`.sed`/`.ser`/`.cse`/`.csa`/`.csl`, `circle.cd`/`.2p`/`.3p`), Text/Dimension style CRUD beyond the trivial create-or-update already covered (10: `style.list`/`.rename`/`.delete`/`.current`, `dimstyle.dimension`, `dimstyle.list`/`.rename`/`.delete`/`.current`/`.override`), the Layer States Manager (5: `layerstate.save`/`.restore`/`.list`/`.delete`/`.rename`, each on a state the test creates), and the View-menu Zoom/Pan entries and Regen/Redraw the first four batches didn't reach (12: ZOOM, `zoom.in`/`.out`/`.all`/`.object`, PAN, `pan.left`/`.right`/`.up`/`.down`, REGEN, REGENALL, REDRAW). Sixth batch landed (sprint19/smoke-sweep6): a sixth sibling file (`crates/engine/tests/it/command_smoke_sweep6.rs`, same harness/conventions) adds 51 more commands, bringing the running total to 334 — the Annotative Object Scale family and the View ▸ Show Annotative Objects entries, each on a real line fixture (8: OBJECTSCALE, `aiobjectscaleadd`/`aiobjectscaleremove`, ANNORESET, ANNOUPDATE, `annovisible.current`/`.all`/`.toggle`), the Tools ▸ Parametric commands the existing constraint-geometry unit tests don't reach through this harness's own trivial-params convention (15: GEOMCONSTRAINT, DIMCONSTRAINT, `dclinear`, CONSTRAINTBAR plus Show/Hide All, DCDISPLAY plus Show/Hide All, CONSTRAINTINFER, CONSTRAINTSETTINGS, DELCONSTRAINT, AUTOCONSTRAIN), Dimension-menu edit commands beyond the generic DIMEDIT/DIMTEDIT/DIMSTYLE forms already covered, each on a real dimlinear or circle fixture (10: DIMEDIT's Oblique shortcut, DIMJOGGED, DIMREASSOCIATE, DIMSTYLE's Update shortcut, DIMTEDIT plus its Home/Angle/Left/Center/Right shortcuts), the scriptable `grip.*` JSON forms GRIP's own interactive prompt documents as the non-interactive alternative, each on a real line or polyline's own grip index (6: `grip.move`/`.stretch`/`.rotate`/`.scale`/`.mirror`/`.option`), Copy/Cut with Base Point and Paste as Block chained on one fixture (3: COPYBASE, CUTBASE, PASTEBLOCK), and a session/inquiry/drafting-settings remainder with trivial in-memory defaults (9: `document.bytes`/`document.switch` with a stub `IoHooks` writer installed in-process — no real file ever touches disk, `drawing.inspect`, `groups.list`, `hatch.patterns`, HYPERLINK, ISODRAFT, DSETTINGS, `blocks.list`). Two fixture-shape mistakes were found and fixed during authoring (PLINE and CIRCLE's JSON results carry a singular `handle`, not a `handles` array like LINE's — not an engine bug, a test-fixture copy-paste mistake caught by the first run); all 51 sixth-batch commands then succeeded on their documented trivial/fixture params. Seventh batch landed (smoke-sweep7): a seventh sibling file (`crates/engine/tests/it/command_smoke_sweep7.rs`, same harness/conventions) adds 54 more commands, bringing the running total to 388 — found by dumping every registered `CommandSpec` id from `crates/engine/src/cmd/**/*.rs` and diffing it against the ids already exercised by the first six sweep files, which left ~147 uncovered (close to, not exactly, the ~119 the sixth batch's own prose implied, since batch-to-batch prose counts and a literal id diff don't always agree to the digit). The seventh batch covers: LAYOUT's own dispatcher plus its Copy/Move options, MVIEW and its polygonal variant, VPCLIP, the View ▸ Viewports forms (VPORTS and 1/2/3/4 Viewport, which share MVIEW's own JSON form, not the Model-tab tiling only its interactive prompt reaches), viewport scale/lock/layer properties and VPLAYER, MSPACE and PSPACE, on the drawing's own default layouts (15), the TABLE family — creation, cell/row/column edits, merge/unmerge, cell styles, formulas, recalculation, TABLEDIT, TABLEEXPORT (without a file path, so the CSV comes back in the JSON result instead) and TABLEBREAK, on one real table fixture (15), REVCLOUD and its Polygonal/Freehand variants, REVERSE, CHSPACE and HATCHPICK on real fixtures (6), the drafting-settings toggles SELECTIONCYCLING, Quick Properties, LTSCALE, LWDISPLAY, Transparency display and THICKNESS (6), the four Tools ▸ Draw Order ▸ Bring Annotations to Front submenu entries by object class (4), UNDO's own JSON form, Deselect All, QSELECT and its Properties dialog, SYSVARS and VIEW/Named Views (6), and STYLESMANAGER's list form plus MLEDIT's Add Vertex tool on a real multiline (2). Still remaining: every `UI_COMMANDS`-only entry (`crates/ui-egui/src/menus.rs`, no JSON form — needs PR #42, not this harness), File/Edit/View/Format/Tools/Insert commands needing a real file path or external resource (OPEN, SAVEAS, IMPORT/EXPORT, INSERT with `file`, XREF attach, IMAGE attach, PLOT, Batch Publish, Sheet Books to PDF, Run Script, DATALINK/DATALINKUPDATE…), deliberately skipped rather than faked, and roughly 90+ of the ~453 registered `CommandSpec`s not yet in any of the seven sweep files (ATTEDIT and other attribute-edit prompt sequences, the per-type GC*/DC* constraint aliases and PARAMETERS, Dynamic Block parameters (`bparameter.*`, BACTIONTOOL), the Block Editor's dynamic-block-reference grip/property commands (`blocks.dynamic`, `blocks.reference.*`), Data Extraction/Data Link (need a real file), PAGESETUP/plot-adjacent commands, and more Insert/Xref-adjacent commands). Eighth batch landed (sprint22/s5-smoke8): a worktree-isolated eighth sibling file (`crates/engine/tests/it/command_smoke_sweep8.rs`, same harness/conventions) adds 51 more commands, bringing the running total to 439 of the 445 `CommandSpec::new(...)` call sites a fresh grep/diff of `crates/engine/src/cmd/**/*.rs` against the first seven sweep files actually found (close to, not exactly, the row's own prior "~453"/"~119 left" prose — literal-id counts drift slightly batch to batch, same caveat the seventh batch's own entry already flagged). The eighth batch covers: session/file lifecycle commands that need no real file on disk (6: NEW, CLOSE, CLOSE ALL, SCRIPT with inline base64 `data` instead of a path, REINIT, ALIASEDIT with an inline `set` instead of a `.pgp` file), PLOTSTYLE's report form and PAGESETUP on a real layout, neither needing a device/style-table file (2), DATAEXTRACTION returning its rows in the JSON result instead of writing a CSV (1), the Parameters Manager and constraint inspection (`parameters`, `constraints.inspect`, `constraints.dof`, 3), QuickCalc's programmatic pick form and the Zoom Realtime/Dynamic JSON shortcuts (3), the bare LAYER report form and `lisp` (2), XCLIP on a real block reference (1), the MLEADEREDIT family on a real multileader (3), an associative array's own count/angle grip query and drag (2), ATTEDIT on a real attribute (1), REFEDIT/REFSET/REFCLOSE ending in Discard on a real block reference (3), BASE (1), Paste to Original Coordinates through a real two-drawing COPYCLIP/NEW/PASTEORIG round trip (1), BOQ's own report form with no export path (1), BOQPUF's three Insert Template commands, each a self-contained block needing no room/meta setup first (3), every BPARAMETER type and BACTIONTOOL, each authored into its own fresh block — Linear, Rotation, XY, Polar, Flip, Point (each paired with its own action), Alignment and BasePoint (pairing with no action), Visibility (plus `bparameter.visibility.states`), and Lookup with its BACTIONTOOL-authored paired input/table (12), the dynamic-block-reference query family (`blocks.dynamic`, `blocks.reference`, `blocks.reference.set`, `blocks.reference.grips`, `blocks.reference.grip`) on one real authored/saved/inserted Linear+Stretch dynamic block (5), and Tools ▸ Options' report form with no `reset` (1). Two real engine behaviours were learned while authoring this batch, not engine bugs: BPARAMETER's visibility `controlled` set is actually read from the ordinary `handles`/`handle` JSON fields (`targets()`), not a `controlled` key, despite the params doc's descriptive wording; and `blocks.reference.grips`' `at`/`dir` fields serialize as a plain `[x, y]` array (`dynblock::grips.rs`'s own `point()` serializer), not an `{x, y}` object like `array.reference.grips`' own grip shape does. Authoring every BPARAMETER type into *one* shared multi-pair BEDIT session (consecutive BPARAMETER/BACTIONTOOL + BSAVE, no BCLOSE between them) was tried first and abandoned after it silently composed only the last-authored parameter's grips despite every earlier BSAVE reporting success — each type now gets its own small block instead (the same single-pair shape `bactiontool_existing.rs`'s own `editor_for` helper already proves), which is simpler and sufficient for a smoke test's "does it run, does it panic" scope; this is a possible gap in the multi-pair-without-reopening path worth its own dedicated investigation, not asserted as a confirmed bug by this smoke sweep. Still remaining: every `UI_COMMANDS`-only entry (needs PR #42, not this harness), the file/dialog/external-resource-dependent commands the first seven batches already excluded (OPEN, SAVEAS, IMPORT/EXPORT, INSERT with `file`, XREF/image attach, PLOT/PUBLISH/PDF export, Run Script with a real path, DATALINK/DATALINKUPDATE, PAGESETUP's device-file depth, DWG Compare, RECOVER/DRAWINGRECOVERY, APPLOAD with a real `.lsp`, WBLOCK/XATTACH/XBIND/XOPEN needing a real path), and a small remainder this round judged not to fit a success-only smoke sweep (`3dorbit` and bare `grip` always return `Err` by design; `share` is a disclosed unsupported stub) — roughly 6 ids left genuinely uncovered-and-coverable, the rest excluded by design. | `crates/engine/tests/it/command_smoke_sweep.rs`, `crates/engine/tests/it/command_smoke_sweep2.rs`, `crates/engine/tests/it/command_smoke_sweep3.rs`, `crates/engine/tests/it/command_smoke_sweep4.rs`, `crates/engine/tests/it/command_smoke_sweep5.rs`, `crates/engine/tests/it/command_smoke_sweep6.rs`, `crates/engine/tests/it/command_smoke_sweep7.rs`, `crates/engine/tests/it/command_smoke_sweep8.rs` | 2–4 |

## Platforms

| # | Gap | Est. |
|---|---|---|
| P1 | Web build: no DWG (File > Open and save downloads fixed, #55, #133; "plot shows raw PDF bytes", #134, checked 2026-11-21 and already fixed — see S4) | 1–2 |
| P2 | Windows and Linux get little runtime testing; Linux Mint mouse delay (#25); Windows magnifier (#39) | 6–10 |
| P3 | macOS file associations: opening `.dxf` from Finder fails (#158) | 1–2 |

## Ecosystem and automation

| # | Gap | Est. |
|---|---|---|
| E1 | AutoLISP beyond the core (#758 landed the language, `command`, entity lists, selection sets, `get…` input, APPLOAD, `(load)`, `c:` commands and `acad.lsp`/`acaddoc.lsp` at startup; #1820 gave APPLOAD its `.lsp` file picker): Visual LISP ActiveX (`vlax-`, `vla-`), DCL dialogs, reactors, an APPLOAD Startup Suite, UCS-aware `trans` | 26–46 |
| E3 | Express Tools equivalents (NCOPY, BREAKLINE, TXT2MTXT, BURST, MOCORO and now SUPERHATCH exist: BREAKLINE's Block option can now also import a block from a `.dwg`/`.dxf` file on disk (`blockFile`); TXT2MTXT's uniform line spacing option landed 2026-11-19. TXT2MTXT's own Settings (Combine, Sort top-down, Word-wrap, Uniform line spacing, Line spacing factor) now also have a real dialog (Tools ▸ Express Tools ▸ Convert Text to Mtext Settings..., following the same session-preferences pattern as Match Properties Settings): a thin front-end that only calls a new `txt2mtxt.settings` command (same shape as `matchprop.settings`), which reads/writes `Session.last_used.txt2mtxt` with the exact validation the command-line Settings sub-prompt already used (shared `spacing_ok` check: finite and positive, else refused, never a weaker duplicate) — no new engine logic, no drawing undo step. The command-line Settings sub-prompt itself is unchanged and still works (`cmdline` "se" path, still covered by its own pre-existing test). SUPERHATCH (landed an earlier session) covers only its block/xref-reference case: it hatches using a block reference's or xref insert's own geometry as the boundary — the largest closed curve among its entities (traced, DXF round trip proven) when it has one, else its bounding rectangle as a disclosed fallback (`fellBackToBoundingBox` in the result) for a block made only of open/disjoint curves. Image/wipeout-backed SUPERHATCH — tracing a raster image's own pixel edges as the boundary — remains unimplemented: it needs a raster edge-tracing pass, a separate and much larger piece of work (out of scope). Other Express Tools equivalents' own Settings dialogs (if any are still command-line-only) are untouched by this change | 20–34 |
| E4 | Plug-in API (owner decision: Rust/WASM plug-ins rather than ObjectARX/.NET) | 30–50 |
| E5 | CUI customisation (the alias editor, ALIASEDIT's Command Aliases dialog, landed, #1381; edits stay for the session) | 13–23 |

## AI features

| # | Gap | Est. |
|---|---|---|
| A1 | Smart Blocks equivalents (placement suggestions, replace, detect and convert, search), using local open models | 25–50 + model licensing |
| A2 | An in-app assistant (AutoCAD has Autodesk Assistant); CADCraft's MCP server already lets any agent drive it, including read-only structured queries of the current selection (`query_entities selected:true`) | 10–20 |
| A3 | Markup Assist (import markups from PDFs/images) | 10–20 |

## Revision history

P1 programme update 2026-12-04: P1-004 bounded in-session inverted-fill clipping accepted;
original RED (200 versus 196 area), three regressions, scoped review, source-attributed full
CI, fresh native Model/Layout1 canvas and actual Plot Preview, independent PDFium controls
and eight real-copy exports passed. No whole-phase/parity increase, native inverted-file
support, new installer or target-hardware approval implied. See autocad-parity-programme.md.

Normal XCLIP update — 2026-12-02: native DXF/DWG/DWT 2000+ persistence implemented;
13 original IO regressions independently pass. Parent found and regression-tested malformed
integer source flags disabling clipping; corrected admission and new engine file-safety
acceptance pass. Final seven-stage CI passed: 2,921 normal tests plus 1 explicit i18n report,
zero failures. See `production-2d-acceptance.md`; inversion and real-file/
hardware acceptance stay pending. No whole-product parity percentage is raised.


| Date | Change | Summary |
|---|---|---|
| 2027-01-02c | moderate | F24 narrowed further: the UCS mechanism widened to a genuinely tilted (arbitrary-orientation) current UCS for `box`/`cylinder`/`sphere`/`wedge`/`cone` — see this row's own F24 entry for the full description. `crates/engine/src/ucs.rs`: new `Ucs::from_three_points` (real AutoCAD `3point` UCS-definition semantics, cited from Autodesk's own UCS command reference). `crates/engine/src/cmd/solid3d.rs`: `run_ucs` additively accepts `{origin, xAxisPoint, onPlanePoint}`; `run_box`/`run_wedge`/`run_cylinder`/`run_cone` gained a genuinely-tilted-UCS path via a new `mesh_to_wcs` helper (tessellate locally, rotate every vertex into WCS, producing a `Mesh3d`), leaving their pre-existing World/axis-aligned code paths untouched; `run_sphere` simply drops its old refusal (a sphere's centre-only transform was already general). 17 new/replaced tests in `crates/engine/tests/it/phase3_solid3d.rs`: hand-derived rotated-corner checks for `box`/`wedge` under a 45-degree tilt, axis-rotation checks for `cylinder`/`cone` (apex/top-cap follows the UCS's own tilted Z, not world Z), an exact-centre check for `sphere`, a `to_bits()` byte-identical regression proof for World/axis-aligned behaviour across all 5 commands, 3-point UCS success/named-restore/hostile-input tests, direct `Ucs::from_three_points` hostile-input coverage, and 2 DXF round-trip volume checks for tilted solids. 4 pre-existing tests whose own premise (a tilted UCS is refused) is now false by design were replaced by tests of the new accepted behaviour (documented in-line, same convention SWEEP's own scale/twist widening used) — every other pre-existing solid3d/ucs test is unmodified and still green. `torus`/`pyramid`/`polysolid` (the other `ucs_to_wcs_point`/`ucs_aware_point` callers, found by grepping every caller first) still refuse a tilted UCS, disclosed and not attempted this session. Verified in an isolated `CARGO_TARGET_DIR`: `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p cadcraft-geom -p cadcraft-io -p cadcraft-engine --all-targets -- -D warnings` clean (0 warnings), `cargo test` across those 4 crates all green (0 failures — 1020 `cadcraft-engine` lib tests, 765 `cadcraft-geom`, 117 `cadcraft-doc`, every `cadcraft-io` integration suite). Real release `cadcraft-cli` smoke test chaining `ucs {origin, xAxisPoint, onPlanePoint}` + `box` + `cylinder`: the UCS command printed the hand-derivable yAxis of [0, 0.7071067811865475, 0.7071067811865475], both solids created successfully, and the saved/reopened DXF reported 2 "3D Mesh" entities with extents reflecting the genuine tilt (y extent reaching -3.5355339, i.e. -2.5*sqrt(2), not the untilted -2.5). |
| 2027-01-02b | moderate | F24 narrowed further: SWEEP's `scale`/`twist` restriction (previously accepted only at identity defaults) widened to implement both for real per AutoCAD's own documented SWEEP Scale/Twist options — see this row's own F24 entry for the full description. `crates/engine/src/cmd/sweep.rs`: new `arc_length_fractions`/`lerp` helpers and a `Frame.t` field give each RMF sample its own cumulative arc-length fraction; `to3` now linearly scales the profile's local 2D point and applies an additional twist rotation via `cadcraft_geom::Vec3::rotate_about_axis` (reused from the sibling REVOLVE widening, not reinvented). |
| 2027-01-02 | minor | F24 narrowed further: REVOLVE's coplanar-axis scope restriction widened to accept any non-coplanar (arbitrary 3D) axis, not just a lathe-style in-plane one. `crates/engine/src/cmd/revolve.rs`: `build_axis` now classifies the validated axis as `AxisKind::Coplanar` (unchanged original 2D closed-form path, same tests, byte-identical) or `AxisKind::General` (new axis-angle/Rodrigues 3D rotation path via a new, reusable `cadcraft_geom::Vec3::rotate_about_axis` primitive); `profile_crosses_axis_3d` generalizes the "must stay on one side of the axis" rule to 3D via the Z-component of a 3D cross product, which is mathematically identical to the original 2D check whenever the axis is coplanar (proven by a direct unit test). `build_revolve_mesh` was generalized to take a `point_at` closure so the prism/cap-triangulation wiring stays one shared implementation for both paths. 9 new REVOLVE tests (non-coplanar-but-valid, axis rotated 90 degrees off the original coplanar test with a worked Pappus-theorem check generalized for a flat XY profile under any axis orientation, a genuinely skew 3D axis, profile-crosses-a-non-coplanar-axis refusal, near-zero-length axis refusal, hostile NaN/Inf/huge-angle coverage) plus 3 new `cadcraft-geom` tests for `rotate_about_axis` itself. Verified in an isolated `CARGO_TARGET_DIR`: `cargo fmt --check`, `cargo clippy -p cadcraft-doc -p cadcraft-geom -p cadcraft-io -p cadcraft-engine --all-targets -- -D warnings`, and `cargo test` across those 4 crates all clean (0 warnings, 0 failures, every pre-existing REVOLVE test still green unmodified); a real release `cadcraft-cli` smoke test chaining `pline` + `revolve` on a genuinely skew axis matched the hand-derived Pappus volume within ~3% (mesh discretization). Object/X/Y/Z axis-input modes and open/spline/3D-curve profiles remain out of scope (unchanged disclosure). |
| 2026-12-30 | moderate | F24 narrowed: LOFT lands, completing Phase 3's whole swept-solid quartet (EXTRUDE/REVOLVE/SWEEP already done). `engine/src/cmd/loft.rs` (new): blends 2+ closed cross-section profiles (Region with a single outer loop only/LWPOLYLINE/CIRCLE/full-ELLIPSE — the same accepted set `extrude::profile_of` uses) into a single `Mesh3d` solid, connecting corresponding points around each profile's own perimeter with straight ("Ruled") side walls between every consecutive pair of cross sections, capped at the first and last via `triangulate_evenodd`. The one genuinely new geometry problem over EXTRUDE/REVOLVE/SWEEP — cross sections of different point counts — is solved by `resample_loop`: each profile's boundary is resampled to a common point count via arc-length parameterization, starting at each loop's own (CCW-normalized) first vertex; documented as a disclosed, simple default (not a full silhouette/feature-alignment heuristic). Disclosed out of scope, matching EXTRUDE's own Direction/Path-mode and SWEEP's own scale/twist/spline/helix disclosures: no guide curves, no path curve, no Smooth Fit/Normal-to/draft-angle settings, no hole/island loops, no tilted-plane/UCS cross sections. Source profiles erased on success (real AutoCAD's own LOFT `DELOBJ` default, matching EXTRUDE/REVOLVE/SWEEP). 15 new tests mirroring EXTRUDE's own density: two-equal-squares-loft-matches-exact-prism-volume, tapered-square-to-half-square-matches-frustum-volume, a 3-profile loft matching the sum of two frustum volumes, a profile-point-count-mismatch case (square to a finely tessellated circle) producing a valid non-panicking mesh, plus hostile-input coverage (too few profiles, open polyline, self-intersecting profile, a Region with a hole loop refused, zero-area profile, 100k-vertex profile, too many profiles, malformed/hostile params) and a DXF round-trip volume check. Registered in `cmd/mod.rs` (`mod loft;` + `specs()`). Verified in an isolated `CARGO_TARGET_DIR`: `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p cadcraft-geom -p cadcraft-io -p cadcraft-engine --all-targets -- -D warnings` clean (0 warnings), `cargo test -p cadcraft-geom -p cadcraft-doc -p cadcraft-io -p cadcraft-engine` green (755 cadcraft-engine lib tests alone, 0 failures, including all 15 new). Real end-to-end smoke test via `cadcraft-cli run --sample --cmd ... --cmd ... --cmd 'loft {...}'`: a 10x10-square-to-10x10-square loft (height 20) reported volume 2000.0000000000002 against the exact prism formula 2000, and a 10x10-to-4x4 tapered loft (height 15) reported exactly 780.0 against the closed-form frustum formula `h/3*(A0+A1+sqrt(A0*A1))` = 780. Left, honestly still open: guide/path/rail curves, Smooth Fit/draft angle, hole-loop cross sections, tilted-plane cross sections — each a materially larger piece of work, disclosed not guessed; F24's 3D row otherwise stays almost entirely open (3D views/orbit/navigation, a broader surface/mesh toolset, sections, visual styles, materials, lights, rendering). |
| 2026-12-26 | moderate | F13: hatch pattern library grew from 174 to 191 patterns, 17 new originally-authored line families (AGATE, TERRACOTTA, FIELDSTONE, ASHLAR, CINDERBLOCK, KEYSTONE, CLAPBOARD, SHIPLAP, BOARDBATTEN, CORDUROY, HOPSACK, GABARDINE, DAMASKWEAVE, CHROMEPLATE, BRUSHEDALUMINUM, VERMICULITE, PERLITE), each a fresh angle/origin/delta/dash tuple designed from scratch and inspired only by a generic material or motif category by name (banded agate and terracotta clay, dry-stacked fieldstone and coursed ashlar stone masonry, cinder block coursing and arch-voussoir keystone masonry, three timber siding styles clapboard/shiplap/board-and-batten, four fabric weaves corduroy/hopsack/gabardine/damask, polished chrome plate and brushed aluminum metal finishes, plus two lightweight mineral aggregates vermiculite and perlite) — never transcribed from any Autodesk `.pat` file, GPL/LGPL CAD project, or any other copyrighted pattern library; no name collides with any of the existing 174 entries (checked by hand against the full name list in `crates/doc/src/library.rs` before writing any new entry). `new_patterns_are_well_formed_and_scale_without_panicking` (`crates/doc/src/library.rs`) extended to also cover all 17 new names (exactly-once presence, finite angle/origin/delta/dash values, metric 25.4x scaling survives every new entry without panicking); the existing generic hostile/degenerate-geometry render and DXF round-trip tests already iterate `standard_patterns()` and so cover the new entries automatically. `docs/gaps.md`'s F13 row count updated 174 -> 191. Verified in an isolated `CARGO_TARGET_DIR` (`D:/autocad master/cargo-targets/f13hatch11`): `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc --all-targets -- -D warnings` clean (0 warnings), `cargo test -p cadcraft-doc` green (114 lib tests + 9 integration tests + 0 doc tests, 0 failures). Left: still short of AutoCAD's ~85-ish named-pattern breadth in spirit (ours now well exceeds that count but with wholly original names/parameters, not a like-for-like match), and remains ours to extend further. |
| 2026-12-25c | moderate | F13: hatch pattern library grew from 157 to 174 patterns, 17 new originally-authored line families (CORAL, LICHEN, BARKGRAIN, PINEGRAIN, MAHOGANYGRAIN, ONYX, JASPER, SERPENTINE, TUFF, PAISLEY, BROCADE, LACEWEAVE, FLANNELWEAVE, KNURLEDMETAL, HAMMEREDMETAL, WIREMESH, SLUMPBLOCK), each a fresh angle/origin/delta/dash tuple designed from scratch and inspired only by a generic material or motif category by name (coral/lichen natural textures, tree bark and two wood grains, three stone types onyx/jasper/serpentine plus volcanic tuff, paisley motif, three fabric weaves brocade/lace/flannel, three metal/mesh textures knurled/hammered/wire mesh, plus slump block masonry coursing), never transcribed from any Autodesk .pat file, GPL/LGPL CAD project, or any other copyrighted pattern library; no name collides with any of the existing 157 entries (checked by hand against the full name list in crates/doc/src/library.rs before writing any new entry). new_patterns_are_well_formed_and_scale_without_panicking (crates/doc/src/library.rs) extended to also cover all 17 new names (exactly-once presence, finite angle/origin/delta/dash values, metric 25.4x scaling survives every new entry without panicking); the existing generic hostile/degenerate-geometry render and DXF round-trip tests already iterate standard_patterns() and so cover the new entries automatically. docs/gaps.md's F13 row count updated 157 -> 174. Verified in an isolated CARGO_TARGET_DIR (D:/autocad master/cargo-targets/sprint24-f13hatch10): cargo fmt --check clean, cargo clippy -p cadcraft-doc --all-targets -- -D warnings clean (0 warnings), cargo test -p cadcraft-doc green (114 lib tests + 9 integration tests + 0 doc tests, 0 failures). Left: still short of AutoCAD's ~85-ish named-pattern breadth in spirit (ours now well exceeds that count but with wholly original names/parameters, not a like-for-like match), and remains ours to extend further. |
| 2026-12-25b | moderate | F13: hatch pattern library grew from 140 to 157 patterns — 17 new originally-authored line families (PUMICE, SHALE, OBSIDIAN, ANDESITE, MAPLEGRAIN, CEDARGRAIN, WALNUTGRAIN, TRUSSWORK, PERFORATEDMETAL, RIBBEDMETAL, OXFORDWEAVE, CHEVRONWEAVE, BOUCLE, CHENILLE, CRAZYPAVING, CLINKERBRICK, SISALWEAVE), each a fresh angle/origin/delta/dash tuple designed from scratch and inspired only by a generic material or building-product category by name (four distinct volcanic/sedimentary stone types, three wood grains, steel trusswork, perforated and ribbed sheet metal, three fabric weaves, crazy paving, clinker brick coursing, sisal fiber matting) — never transcribed from any Autodesk `.pat` file, GPL/LGPL CAD project, or any other copyrighted pattern library; no name collides with any of the existing 140 entries (checked by hand against the full name list in `crates/doc/src/library.rs` before writing any new entry). `new_patterns_are_well_formed_and_scale_without_panicking` (`crates/doc/src/library.rs`) extended to also cover all 17 new names (exactly-once presence, finite angle/origin/delta/dash values, metric 25.4x scaling survives every new entry without panicking); the existing generic hostile/degenerate-geometry render and DXF round-trip tests already iterate `standard_patterns()` and so cover the new entries automatically. `docs/gaps.md`'s F13 row count updated 140 -> 157. Verified in an isolated `CARGO_TARGET_DIR` (`D:/autocad master/cargo-targets/sprint23-f13hatch9`): `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc --all-targets -- -D warnings` clean (0 warnings), `cargo test -p cadcraft-doc` green (114 lib tests + 9 integration tests + 0 doc tests, 0 failures). Left: still short of AutoCAD's ~85-ish named-pattern breadth in spirit (ours now well exceeds that count but with wholly original names/parameters, not a like-for-like match), and remains ours to extend further. |
| 2026-12-25 | moderate | F13: hatch pattern library grew from 123 to 140 patterns — 17 new originally-authored line families (SEERSUCKER, JACQUARD, MOHAIR, QUARTZITE, SCHIST, GABBRO, DOLOSTONE, PAVEBRICK, COBBLEWALK, DECKBOARD, ASHGRAIN, BIRCHGRAIN, PARQUET3, GALVANIZED, EXPANDEDMESH, LOUVER, WROUGHTIRON), each a fresh angle/origin/delta/dash tuple designed from scratch and inspired only by a generic material or building-product category by name (seersucker/jacquard/mohair textile weaves, four distinct stone types, brick/cobble paving, timber decking, two wood grains, a parquet block-flooring variant, galvanized zinc sheeting, expanded metal mesh, architectural louvers, wrought-iron scrollwork) — never transcribed from any Autodesk `.pat` file, GPL/LGPL CAD project, or any other copyrighted pattern library; no name collides with any of the existing 123 entries (checked by hand against the full name list in `crates/doc/src/library.rs` before writing any new entry). `new_patterns_are_well_formed_and_scale_without_panicking` (`crates/doc/src/library.rs`) extended to also cover all 17 new names (exactly-once presence, finite angle/origin/delta/dash values, metric 25.4x scaling survives every new entry without panicking); the existing generic hostile/degenerate-geometry render and DXF round-trip tests (`crates/render`, `crates/io`) already iterate `standard_patterns()` and so cover the new entries automatically. `docs/gaps.md`'s F13 row count updated 123 -> 140. Verified in an isolated `CARGO_TARGET_DIR` (`D:/autocad master/cargo-targets/sprint22-f13hatch8`): `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc --all-targets -- -D warnings` clean (0 warnings), `cargo test -p cadcraft-doc` green (114 lib tests + 9 integration tests + 0 doc tests, 0 failures). Left: still short of AutoCAD's ~85-ish named-pattern breadth in spirit (ours now well exceeds that count but with wholly original names/parameters, not a like-for-like match), and remains ours to extend further. |
| 2026-12-19 | none (investigation) | F19 investigated for its remaining centre-object (associative CENTERMARK/CENTERLINE) item: not closed, and no MATCHPROP toggle was added. CENTERMARK/CENTERLINE (`engine/src/cmd/draw2.rs`) turn out to draw plain, independent `Line` entities on the CENTER linetype once, with no distinct entity kind, no associativity flag, and no recompute-from-source mechanism (unlike associative dimensions' real `DimAssoc` machinery in `assoc.rs`) — so there is no associativity state for MATCHPROP to copy yet. Adding a 16th checkbox that copies nothing real would be a non-functional stub, so none was added. The actual prerequisite — making CENTERMARK/CENTERLINE true associative objects that track and recompute from their source geometry — is unscoped and not attempted here. Material/shadow remain explicitly out of scope (3D-adjacent, deferred with F24). No code changed; `docs/gaps.md`'s F19 row updated to record this precisely. |
| 2026-12-19b | moderate | F2 narrowed: clipped block-reference content (XCLIP) now gets the same plot-style end/join/fill pen (CTB/STB) treatment unclipped content already had, instead of always falling back to plain geometry. `crates/render/src/lib.rs::append_insert_clipped` no longer drops `DisplayList::pens` — every piece a clipped primitive is split into (whole or cut) carries the source's own pen, index-parallel to `prims` exactly as unclipped content's pens already are, so `pen::apply` (the layout/plot path that turns a pen into real stroke-outline or pattern-fill geometry once the final paper scale is known) bakes it the same way for clipped content. New tests: `crates/render/tests/it/xclip.rs`'s `clipped_block_content_keeps_its_plot_style_pen` and `a_cut_piece_of_a_clipped_line_keeps_the_pen_too` (direct `DisplayList::pens` assertions plus a real `pen::apply` bake to filled geometry), and `crates/io/tests/it/xclip_plot_style.rs`'s `clipped_block_content_keeps_its_plot_style_pen`/`a_clipped_and_cut_piece_still_keeps_the_pen` (real PDF export: the wide-pen line prints as fill (`rg`) rather than a plain stroke (`RG`) whether or not XCLIP clips it, and whether the surviving piece is whole or actually cut by the boundary). Verified: `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p cadcraft-render -p cadcraft-io --all-targets -- -D warnings` clean, `cargo test -p cadcraft-doc -p cadcraft-render -p cadcraft-io` (0 failures across all 23 test binaries). Left, honestly still open (not attempted this session): PDF real-text glyph substitution for clipped content — a clipped glyph's filled outline still draws as plain geometry on export, the same fallback a layout viewport clip already uses for a glyph its edge actually cuts; closing it needs the same whole/cut glyph tracking `take_viewport_layers` does for viewports (matching a clipped outline's bounds against its original `PlotText` entry), ported to the INSERT XCLIP path in `append_insert_clipped`/`insert`, which this session scoped out as the larger of the two sub-items. `docs/xclip.md` updated to match |
| 2026-12-19 | minor (doc fix + hostile-input coverage) | F21 re-audited against actual source rather than trusting this row's own stale prose: UNION/SUBTRACT/INTERSECT already handle regions whose boundaries touch (shared edge or vertex) or properly cross — landed by `694d6057`/`0986c7f5`, `inquiry/regions/region_merge.rs` (split every crossing into a shared vertex, then trace the kept edges with the operator's result on their left into closed loops), already tested by `booleans_on_regions_sharing_one_edge`/`booleans_on_properly_overlapping_squares`. Added the hostile-input tests this gap's remaining disclosed scope called for, proven against the real `Session`/`combine()` path, not guessed: `booleans_on_regions_touching_at_one_vertex` (diagonal corner-only touch — UNION keeps the full combined area since there's no shared interior, SUBTRACT removes nothing, INTERSECT is empty, matching the zero-shared-area semantics already used for edge-touching regions), `self_intersecting_touching_boundary_does_not_panic` (a bowtie/self-crossing input polyline turned into a REGION, then unioned/subtracted/intersected against a normal region sharing an edge), `zero_area_overlap_touching_regions_do_not_panic_and_intersect_is_empty` (a 1e-9-wide sliver region touching a normal one) — all in `crates/engine/src/cmd/inquiry/regions/tests.rs`. Row text and remaining scope corrected: the one still-real, disclosed algorithmic gap is a partial collinear overlap not matching endpoint-for-endpoint (`region_merge::has_unsupported_overlap`, already reports "not available yet", not attempted this session); regions saved as closed polylines with no ACIS data remains a deliberate clean-room scope limit, not fabricated. Verified: `cargo fmt --check` clean, `cargo clippy -p cadcraft-geom -p cadcraft-engine --all-targets -- -D warnings` clean, `cargo test -p cadcraft-geom -p cadcraft-engine` all green (0 failures across every suite, including the 3 new tests) |
| 2026-12-19 | none (doc fix only) | Independently re-verified U1/U3/U4/F1 (object snap tracking, Extension/Parallel snaps, FROM/M2P/TK point modifiers, editable dynamic input, selection keywords W/C/F/WP/CP) against actual source and `cargo test -p cadcraft-engine -p cadcraft-ui-egui` rather than trusting this file's own prior audit entries. Confirmed all five remain real and tested as of 2026-12-17/18's entries (`crates/engine/src/snap/tracking.rs`, `crates/engine/src/pointmod.rs`, `crates/ui-egui/src/dyninput.rs`, `crates/engine/src/select.rs` + `crates/engine/tests/it/selection_modes.rs`) — no regression, no remaining gap found in this area. The one stale claim found was in `docs/target-app-parity.md`'s interaction-fidelity discount row, which still cited "selection keywords W/C/F/WP/CP rejected (#224)" even though `selection_modes.rs` has existed since the initial import; corrected there (no percentage change — the 0.90 factor already accounted for other, still-real interaction stubs). No code change in this repo; `cargo fmt --check`/clippy/tests re-run clean |
| 2026-12-19 | moderate | F13: hatch pattern library grew from 79 to 92 patterns — 13 new originally-authored line families (LATTICE, CHAINLINK, PAVERS, SANDSTONE, GNEISS, LIMESTONE, TRAVERTINE, COPPER, OAKGRAIN, BURLAP, CORRUGATED, PEGBOARD, GABION), each a fresh angle/origin/delta/dash tuple designed from scratch and inspired only by a generic material or building-product category by name (lattice/trellis screens, chain-link fencing, interlocking pavers, four distinct stone types, patinated copper, oak wood grain, burlap weave, corrugated sheet metal, perforated pegboard, gabion wire-mesh baskets) — never transcribed from any Autodesk `.pat` file, GPL/LGPL CAD project, or any other copyrighted pattern library; no name collides with any of the existing 79 entries. New tests: `new_patterns_are_well_formed_and_scale_without_panicking` (`crates/doc/src/library.rs`, exactly-once presence, finite angle/origin/delta/dash values, metric 25.4x scaling survives every new entry without panicking), `every_new_pattern_round_trips_through_dxf` (`crates/io/tests/it/hatch_pattern_def.rs`, a real DXF write/read proves the pattern name and line-family count survive a save and a second save for all 13 names), plus the existing `pattern_library_grew_well_beyond_the_original_23` (`crates/render/src/tests.rs`, now asserts >= 92 and lists the 13 new names) and the pre-existing `every_library_pattern_renders_on_edge_case_geometry_without_panicking`/`pattern_swatches_stay_in_their_square_and_show_a_few_repeats`, which already iterate `standard_patterns()` generically and so cover the 13 new entries' hostile/degenerate-geometry rendering safety automatically. Verified: `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p cadcraft-render -p cadcraft-io --all-targets -- -D warnings` clean, `cargo test -p cadcraft-doc --lib` (113 passed, 0 failed), plus targeted `cargo test -p cadcraft-render`/`-p cadcraft-io` runs of the touched tests, all green. Left: still short of AutoCAD's ~85-ish named-pattern breadth in spirit (count now exceeds it, but with wholly original names/parameters, not a like-for-like match); remains ours to extend further |
| 2026-12-17 | minor | U4 re-audited against actual source rather than trusting this row's own summary: Extension and Parallel snap tracking (`crates/engine/src/snap/tracking.rs`, `candidate_from_prims`/`extension_near`, rendered by `ui-egui/src/canvas.rs::draw_tracking`) were already real and tested (`extension_runs_on_from_a_line_end_and_round_an_arc`, `parallel_path_through_the_base_point`), not no-op toggles — stale premise, not stale code. Closed the one real gap found in that coverage: two new tests proving the OSMODE EXT/PAR bits genuinely gate the behaviour both ways (`extension_toggle_off_disables_the_extension_snap`, `parallel_toggle_off_disables_the_parallel_snap` — off, a point past the reference resolves to the raw cursor and nothing is acquired; back on, the pre-existing landed behaviour reproduces) plus a degenerate-geometry regression (`degenerate_geometry_finds_no_extension_or_parallel_and_never_panics` — zero-length line, far-off cursor, never panics, finds nothing useful), all in `crates/engine/tests/it/snap_tracking.rs`. Verified: `cargo fmt --check` clean, `cargo clippy -p cadcraft-engine -p cadcraft-ui-egui --all-targets -- -D warnings` clean, `cargo test -p cadcraft-engine` and `cargo test -p cadcraft-ui-egui` both 0 failures |
| 2026-12-16 | minor | U4 narrowed: Tab snap cycling now offers every distinct candidate for Perpendicular, Tangent, Nearest, Intersection and Apparent Intersection too (not just the point-like modes) — `snap::candidates_in` (new, shared by `osnap_in_with_prims` and `pointmod::snap_candidates`) and `snap::nearest_candidates` (new) factor the full candidate pool out of `finish` so the single-best `osnap` path and the Tab-cycling path compute it once; `finish`'s own selection logic (and so `osnap`'s single-hit behaviour) is unchanged — all pre-existing `snap.rs` unit tests pass unmodified. New tests: `tab_cycling_offers_every_nearby_intersection_not_just_the_closest`, `tab_cycling_offers_a_perpendicular_and_nearest_from_each_nearby_line`, `tab_cycling_offers_a_tangent_from_each_nearby_circle` (`crates/engine/tests/it/snap_overrides.rs`). Extension and Parallel are acquired through cursor-tracking state (`snap::tracking`), not a static candidate list near the cursor, so they are out of scope for this kind of multi-candidate list and still offer one candidate each; U4 narrowed rather than closed |
| 2026-12-14 | moderate | F13/F5: ARRAYPATH is now a real associative array — a new `ArrayKind::Path`/`PathArray` (`doc/src/array.rs`, cached `PathPoint` placements) reuses the same `*U…` array-block scheme ARRAYRECT/ARRAYPOLAR already had, and a new `cmd/array/path.rs` resamples the path curve's live geometry after every command that changed it (mirroring `cmd::hatch::assoc`'s boundary reactor), so a stretched/moved/reshaped path re-places the items without another ARRAYPATH call; `associative: false` keeps the old flat-copy behaviour. The hatch pattern library grew from 23 to 41 named patterns — TRIANGLE, DIAMOND, CHECKER, SHINGLE, MASONRY, MESH, WAVE, INSULATION, TERRAZZO, GRAVEL, PLANK, CORK, BASKETWEAVE, SCALES, STARS, CLAYTILE, FLAGSTONE, TWEED — each an originally-authored line-family definition (angle/origin/spacing/dashes) from a plain description of its generic look, never transcribed from any Autodesk `.pat` file or GPL'd project. New tests: `arraypath_associative_follows_the_path_after_it_is_edited`, `arraypath_associative_survives_the_path_being_erased` (engine), `pattern_library_grew_well_beyond_the_original_23`, `every_library_pattern_renders_on_edge_case_geometry_without_panicking` (render, degenerate/huge-scale loops, NaN pixel size). Verified: `cargo fmt --check` clean, `cargo clippy -p cadcraft-doc -p cadcraft-engine -p cadcraft-render --all-targets -- -D warnings` clean, full `cargo test -p cadcraft-doc -p cadcraft-engine -p cadcraft-render` (0 failures). Left: still short of AutoCAD's ~85 named patterns; ARRAYPATH has no ROWs/Levels option and ARRAYEDIT still can't change a path array's parameters (re-run ARRAYPATH instead) |
| 2026-12-05i | moderate | Interactive Linear+Scale: after selection, choose Scale at the first Stretch-frame prompt; pickfirst and S shortcut work, default Stretch stays unchanged. Parent 13 interactive regressions, independent review and all seven CI stages passed (3,025 normal workspace tests). Draggable authoring UI, independent compatibility and installer remain open. |
| 2026-12-05h | moderate | Saved Rotate/Scale current fixed-base edits preserve selection, connections, mode/secondary-point tags and all unrelated raw data. A review-found point-order defect was reproduced and fixed across action and parameter geometry. Parent 14 action + 17 parameter tests, follow-up review and final seven-stage CI passed (3,022 workspace tests). Moving pivots/modes, connection editing, native interoperability and installer remain open. |
| 2026-12-05g | moderate | F3 saved-action selection edit: BACTIONTOOL node+handles replaces only the validated common selection-count/handle region of saved Stretch/Move/Rotate/Scale/Flip actions; eight regressions prove reopened action-driven coordinates, exact unrelated raw data, undo/redo/recovery/discard and hostile-input refusal. Base-point/connection edits, additional types, multi-parameter authoring and draggable UI remain open; F3 is not closed. |
| 2026-12-05f | moderate | Records omitted commit `226f6819`: saved Linear/Rotation parameter value-set editing (minimum/maximum/increment/list), preserving omitted fields and all raw graph data outside the validated value-set region; real DXF reopen and clamped geometry tests, full seven-stage CI passed for that commit. |
| 2026-12-04 | minor | F13: two sub-items checked against actual source. HPGAPTOL's gap closing (`geom::region::build_gap`) already worked on the tessellated chord endpoints of any boundary curve, not just LINE — new tests prove it closes gaps between ARC, elliptic-ARC and SPLINE ends too (`gap_tolerance_closes_gaps_between_arc_ends`, `_elliptic_arc_ends`, `_spline_ends`, plus a hostile-degenerate-curves regression), so that half of the row was stale docs, not a real gap. MPOLYGON is now read on DXF import instead of silently dropped: its boundary-path encoding is documented (Autodesk's public "HATCH (DXF)" page: "The following group codes apply to hatch and MPolygon entities") as shared with HATCH, and AutoCAD's own ObjectARX reference describes `AcDbMPolygon` as a wrapper around an internal `AcDbHatch`, so importing it as a `Hatch` (with groups 70/71 read with MPolygon's own meaning: version/solid-fill flag, not solid-fill/associativity) matches the real object model rather than being a lossy shortcut; new `io/tests/it/mpolygon_import.rs`. Not done: MPOLYGON's own entity identity, offset vector and degenerate-loop fields aren't preserved on round-trip (it saves back out as HATCH), and there is no MPOLYGON creation/edit command — both are real follow-up work, not shipped here: F13 narrowed to those, plus the pre-existing dialog/HATCHEDIT-copy-linking items |
| 2026-12-01 | moderate | F7 three-dropdown subset accepted: DIMLUNIT/DIMJUST/DIMATFIT readable choices with exact integer payloads, non-current style isolation and unsupported-code preservation. Code 6 explicitly discloses decimal fallback. Parent 7 focused tests and final full CI (2,905 passing tests); updated x64 MSI/ZIP and extracted-binary checks (14 CLI, 9 native), screenshots and hashes verified. Full F7 and real-file/target-machine production acceptance remain open. |
| 2026-12-22 | minor | E3 narrowed: a real Convert Text to Mtext Settings dialog landed (Tools ▸ Express Tools menu entry), following the exact pattern of F19's Match Properties Settings dialog — a thin front-end over a new `txt2mtxt.settings` get/set command writing `Session.last_used.txt2mtxt` (combine, topDown, wrap, uniformSpacing, spacing), with the same `spacing_ok` validation the command-line Settings sub-prompt already used (shared, not duplicated). The typed TXT2MTXT command's own "SEttings" keyword sub-prompt is unchanged and still works. 3 new engine tests (settings command round-trips with the typed prompt; hostile/out-of-range spacing refused without changing state) and 3 new UI dialog tests (checkbox round-trip through the real command; dialog dispatch doesn't disturb a running command; hostile spacing value through the backing command is rejected) |
| 2026-12-22 | minor | U10 narrowed: 9 more SETVAR entries landed — IMAGEFRAME and MEASUREMENT (closing their untyped generic-fallback gap: both were already always-set, real-behaviour-backed header variables) plus CLAYER, CELTYPE, TEXTSTYLE, DIMSTYLE, CMLSTYLE, CTABLESTYLE and CMLEADERSTYLE (the "current X" variables, each validated the same way its own "make current" command already validates it — existence, canonical case, and for CLAYER a not-frozen check — instead of the untyped generic string fallback accepting any text). 193→202 of ~1,000. New `Kind::Layer`/`Kind::Ref` table-entry kinds in `sysvars/table.rs`; 3 pre-existing OFFSET tests updated to create their test layer before assigning it to CLAYER, matching the new, more correct refusal of an unknown layer name |
| 2026-12-01 | moderate | F7 picker subset accepted: 13 color/arrow/linetype/lineweight fields plus text-fill activation; 5 real-widget regressions, parent full CI (2,903 passing tests), independent review and native visual/smoke verification. Custom arrow-block geometry remains unsupported; choices restricted to implemented built-ins, saved custom names preserved. Seven-tab layout and numeric-enum UX remain open; no whole-product percentage change or new installer claimed. |
| 2026-11-27b | moderate | F3 / Top-10 #4 extended again: added a Visibility parameter (no paired action — a reference's Visibility State property drives it directly through the existing `set_property`/`drag_grip` handling, which already supported Visibility from other programs' files). `crates/doc/src/dynblock/author.rs` gained `VisibilityParam`/`VisibilityStateDef`/`author_visibility`, building `BLOCKVISIBILITYPARAMETER` (`AcDbBlock1PtParameter` + `AcDbBlockVisibilityParameter`: label/description, controlled-object count and handles, then per-state name/visible-object count and handles). `PendingParam` gained a `Visibility` variant; `save_block_editor`'s dispatch refuses any action paired with it (Visibility authors alone). `bparameter` accepts `type: "visibility"` with `at`, `states: [{name, visible: [handle,…]}, …]` (at least 2) and `controlled` via the existing `handles`/`handle`/selection convention. New doc-crate unit test (round trip + `set_property` hiding the controlled line) and a new engine integration test (real DXF round trip, then `set_property` on the reopened reference) — both green on the first run, plus the full `cadcraft-doc`/`cadcraft-engine` suites (803+ tests) and `cargo clippy --all-targets -- -D warnings` on both crates |
| 2026-11-27 | moderate | F3 / Top-10 #4 extended: added a Point parameter + Move action authoring pair alongside the existing Linear + Stretch pair. `crates/doc/src/dynblock/author.rs` gained `PointParam`/`MoveAction`/`author_point_move` (the reader already supported Point/Move from other programs; only authoring was missing), sharing the Linear/Stretch builder's graph/xdict setup through new `record_and_key`/`finish` helpers. `crates/engine/src/blockedit.rs`'s `BlockEdit::pending_param`/`pending_action` became `PendingParam`/`PendingAction` enums so a Block Editor session can author either pairing; a mismatched pairing (e.g. a Linear parameter with a Move action) is refused at BSAVE, not silently merged. `bparameter`/`bactiontool` (`crates/engine/src/cmd/blocks/bparam.rs`) accept `type: "point"`/`"move"`; `bactiontool`'s default action type now matches whichever parameter type is pending. New doc-crate unit test (in-memory round trip + working position grip) and a new engine integration test mirroring the existing Linear+Stretch one (real DXF byte round trip via `cadcraft_io::write_dxf`/`read_dxf`, then a dragged position grip moving the right line) — both green, plus the full existing `cadcraft-doc`/`cadcraft-engine` suites (793+ tests) and `cargo clippy --all-targets -- -D warnings` on both crates |
| 2026-11-23 | moderate | Row 1 (precision input) closed: re-audited against actual source rather than trusting `ui-parity.md`/`gaps.md`'s own prose, which turned out stale — TK/TT tracking, typed snap overrides (END/MID/…/NON), PolarSnap, polar angles relative to the last segment, Extension on ellipse/spline ends and dimensional input on grips were all already landed. The one real gap: `'CAL` (`cmd/utility.rs`'s `CalM`) was already a fully transparent, interactive command but only ever echoed its evaluated expression — it never fed that value back as the answer to the prompt it had interrupted, so `'cal` at LINE's "Specify first point:" printed the value and then re-asked for the point instead of using it. Fixed with a new `Session::transparent_result` (set by `CalM::input`, consumed right after `resume_suspended()` in `Session::feed`'s `Step::Done` arm) so a point expression answers a point prompt and a number expression answers a number prompt as text, the same way those prompts already receive answers; an invalid expression or an empty Enter leaves the interrupted command untouched. `docs/ui-parity.md` corrected in the same pass (several stale "no"/"missing" rows and its headline paragraph, which had drifted out of sync with its own table over multiple earlier updates) |
| 2026-11-21 | minor | U10 narrowed: 16 more SETVAR entries landed (`c537966a`) — ANGDIR, BLIPMODE, DISPSILH, FACETRES, FILLMODE, ISOLINES, MIRRTEXT, PELLIPSE, QTEXTMODE, SKPOLY, SPLINETYPE, SURFTAB1, SURFTAB2, SURFTYPE, SURFU, SURFV (167→183 of ~1,000). FILLMODE/MIRRTEXT/ANGDIR already drove real behaviour and just gained SETVAR-side range/choice validation; the 3D-flavoured ones (DISPSILH, FACETRES, SURFTAB1/2, SURFTYPE, SURFU/V) are honestly get/set-only for now — no 3D subsystem reads them yet, tracked under F24 |
| 2026-11-21 | moderate | F19: a standalone Match Properties Settings dialog landed (Modify menu, Home ribbon → Properties, Drafting menu), backed by a new `matchprop.settings` get/set command writing `Session.last_used.matchprop`; all 15 copyable-property toggles plus Select all/Clear all; verified by real native UI clicks plus 4 tests. Still open: material/shadow/centre-object settings (CADCraft has no material model and no associative center marks yet), and intercepting the running MATCHPROP command's own "Settings" keyword (this dialog is opened independently of a running command, not from mid-command) |
| 2026-12-15 | minor | F17 corrected: its "multiline attributes can't be created or switched in BATTMAN" claim was stale — re-checked against `cmd/blocks/battman.rs` and `ui-egui/src/managers/battman.rs` and found both the JSON command (`add`/`edit` actions' `multiline`/`width` params) and the dialog (a Multiline checkbox on New and on the selected attribute's edit fields, plus a Width field shown once an attribute is multiline) already fully support creating a multiline ATTDEF directly and switching an existing ATTDEF to/from multiline, with existing references following through the normal ATTSYNC apply step; covered by existing engine tests (`add_creates_a_multiline_definition_and_its_reference_follows`, `edit_switches_a_single_line_definition_to_multiline_and_back`, `multiline_edits_sync_geometry_preserve_values_and_support_undo`, `hostile_battman_params_never_panic`) and UI tests (`managers/battman_tests.rs`), plus the DXF round-trip coverage in `crates/io/tests/it/multiline_attributes.rs`. Row text updated; no code change was needed |
| 2026-11-21 | moderate | F2: XCLIP landed (`cmd/blocks/xclip.rs`) — rectangular, polygonal and picked-polyline clip boundaries on block/xref references, ON/OFF/Delete/Invert/Generate Polyline, clip-depth metadata, survives undo/redo and the entity's JSON round-trip, 8 new tests including hostile input. Explicitly deferred (documented in `docs/xclip.md`): the canvas and plot output don't yet hide the clipped-away geometry (no renderer support added), and there's no DXF/DWG `SPATIAL_FILTER` persistence, so a clip doesn't survive save/reopen yet — do not mark F2 or the Top-10 #4 row fully closed until those land |
| 2026-11-21 | minor | S4/P1 narrowed: checked the "browser plot shows raw PDF bytes" issue (#134) against current source and found it already fixed by prior work, not caught by the stale row — `cmd::exchange::deliver_file` sets the correct MIME type per extension and goes through the host's download hook (the web build's `<a download>` anchor, which forces a save instead of inline navigation), proven by the existing `web_export_delivers_a_download_instead_of_writing_a_path` test; Plot Preview separately never touches PDF bytes — it renders a PNG into an egui texture inside the app's own dialog |
| 2026-11-21 | minor | Phased execution plan added (5 phases covering the whole backlog, used to pick work order going forward); FF4 narrowed: Johab/DOS code pages already round-trip correctly on save (the row was stale from before the 694d6057 round's real decoders) — `johab_and_dos_code_pages_are_also_kept_before_2007` proves it for all 13 pages; only acadrust's DWG-side approximation remains, a third-party dependency limitation |
| 2026-11-21 | minor | F1 narrowed: colour books on -LAYER and -ATTEDIT's Color prompt (the "Colorbook" keyword, previously "not available yet") now resolve real colours through `cadcraft_color::COLOR_BOOKS` — an originally-named 16-colour swatch library (Pantone/RAL are proprietary and never shipped, clean-room rule), with book-name then colour-name sub-prompts on both commands. -RENAME of materials stays open: CADCraft has no material table at all (not a small stub; closer to F24's 3D/materials scope) |
| 2026-11-20 | minor | U12 narrowed: named Window ▸ Workspaces... save/switch/delete up to 16 interface layouts (panel docking, toolbar/ribbon/palette/Tool Sets visibility, normal Ribbon tab, QAT choices); atomic validate-before-apply save and restore (`workspaces.rs`), drawings/active commands/pending command-line input/dialogs are never touched. New `ui.workspace.list/save/switch/delete` commands and regression tests in `named_workspaces.rs`. |
| 2026-11-20 | minor | U12: real contextual Block Editor, Text Editor and Table Tools tabs with nested-context restoration, document-switch cleanup and narrow-window active-tab reveal. Existing block commands, shared MTEXT formatting/selection/caret and explicit-handle table actions are reused; interactive table input and locked selected tables are protected. |
| 2026-11-20 | minor | U12: persisted customizable QAT, command availability, bounded duplicate/unknown input and narrow-window scrolling; local Info Bar for drawing/dirty/space state and registered-command/alias launch. Full-app Enter regression prevents duplicate drafting submission. Contextual tabs and online collaboration remain open. |
| 2026-11-20 | minor | U10 narrowed: eight more AutoCAD system variables that already had real backing state here but weren't validated SETVAR table entries — ANNOALLVISIBLE (`annoscale.rs`), ATTMODE (`blocks/attribs.rs`, `blocks/attedit.rs`), CELWEIGHT (new objects' lineweight, `props.rs`), ELEVATION (`inquiry.rs`), FILLETRAD (`modify.rs`), PDMODE/PDSIZE (point style, `props.rs`/`draw.rs`), THICKNESS (extrusion thickness, `props.rs`) — gained entries in `sysvars/table.rs`'s `HEADER` array (with proper range/choice validation: new `CELWEIGHTS` and `PDMODES` const lists alongside the existing `LINEWEIGHTS`), so `SETVAR ?`/GETVAR/SETVAR now validate and round-trip them the same way as CIRCLERAD or HPGAPTOL instead of falling back to loose generic header typing. New tests `newly_added_choice_and_range_variables_roundtrip`, `fillet_uses_filletrad_set_through_setvar` and `hostile_values_for_new_variables_never_panic` in `sysvars/table.rs`: SETVAR now covers about 167 of ~1,000 variables (up from 159) |
| 2026-11-20 | minor | S3 corrected: stale "40 open PRs" figure replaced with the real count from `gh api --paginate 'repos/Mking697/Autocad-master/pulls?state=open&per_page=100' --jq '.[].number'` (and cross-checked with `gh pr list --repo Mking697/Autocad-master --state open --limit 1000`): only 1 open PR (#7) on this fork, so Est. lowered from 10–20 to 2–4 |
| 2026-11-20 | minor | U12 narrowed: the Ribbon's Manage (Applications/Customization/Settings: APPLOAD, ALIASEDIT, OPTIONS), Output (Plot/Export to DWF-PDF/Batch Publish: PLOT, PREVIEW, EXPORT, PUBLISH) and Express Tools (Blocks/Modify/Text/Draw/Tools: BURST, BLOCKREPLACE, NCOPY, MOCORO, TXT2MTXT, BREAKLINE, ALIASEDIT) tabs now have real panels, built the same way as the earlier Home/Insert/Annotate/Parametric/View tabs (`ribbon::panels_for`, reusing existing `CommandSpec`s — no new engine work). Only Collaborate still shows a placeholder: SHARE has no backing online service to wire a real panel to yet (F23); an Action Recorder panel (no action-recording engine exists) remains open |
| 2026-11-19 | minor | F7 narrowed: DIMALTTD and DIMALTTZ now format the alternate (bracketed) units' own tolerance text independently of DIMTDEC/DIMTZIN, which only ever governed the main value's tolerance. Adding `DimStyle::alt_tol_decimals`/`alt_tol_zero_suppression` (DXF groups 274/286, `dxf_ext::DIM_CODES`, round-tripped as ordinary DIMSTYLE groups like the other sub-R2000 tolerance codes) and refactoring `render::dim::linear_text`'s tolerance-string building into a shared `tolerance_suffix` helper used for both the main value (DIMTDEC/DIMTZIN) and, when DIMALT and DIMTOL are both on, the alternate value scaled by DIMALTF. New tests `alternate_units_tolerance_uses_dimalttd_and_dimalttz` (render), `alt_tolerance_vars_roundtrip_as_dimstyle_groups` (DXF), and the two variables added to the existing SETVAR/override coverage in `dim_vars.rs` |
| 2026-11-19 | minor | BREAKLINE's Block option can import a block from a `.dwg`/`.dxf` file on disk (`blockFile`, same io-hook mechanism as INSERT's `file` param): the file's model space becomes a block named after the file and is used as the break symbol; a name already in the drawing is reused as is (not re-imported), and a missing or corrupt file is a clean error, never a panic. New tests `breakline_block_file_imports_and_uses_symbol`, `breakline_block_file_missing_path_is_a_clean_error`: E3 narrowed |
| 2026-11-19 | minor | TXT2MTXT uniform line spacing: `Txt2MtxtOptions` gained `uniform_spacing`/`spacing` (JSON params `uniform_spacing`/`spacing`, and a new "Use uniform line spacing?"/"Line spacing factor" pair in the Settings sub-prompt, following the existing Combine/Sort/Wrap keyword-prompt pattern); when on, combining multiple TEXT/MTEXT objects writes the MTEXT with `line_spacing_exact: true` and the given fixed `line_spacing` factor instead of each source's natural (At least) spacing. A bad `spacing` (non-positive, non-numeric) is refused and re-prompted, never panics; new tests `uniform_spacing_overrides_natural_spacing_when_combining` and `hostile_spacing_value_is_rejected_not_panicking`: E3 narrowed (still command-line prompts, not a dialog) |
| 2026-11-18 | minor | U12 narrowed: an opt-in AutoCAD-for-Windows style Ribbon (`ribbon.rs`) landed above the title/toolbar row, with Home tab panels (Draw, Modify, Annotation, Layers, Block, Properties, Utilities) built from the same command ids as the existing Mac-style Tool Sets; off by default on native builds (keeps every existing Tool Sets test green), on by default in the web build (Window ▸ Ribbon / Window ▸ Tool Sets still toggle either independently everywhere). The other nine tabs, Quick Access Toolbar, Info Bar and contextual tabs are still open |
| 2026-11-17 | minor | F1: -ATTEDIT one-at-a-time Position, Height, Angle and Style now edit the attribute's own text (never inherited from the definition, unlike layer/colour): Position takes a point, Height and Angle a number (`units::parse_distance`/`angle_settings().direction`, same parsers as elsewhere), Style a loaded text style name, each refusing a bad answer and re-prompting; new tests cover all four and Enter leaving each unchanged. RENAME Plotstyle renames a named style in whichever attached table defines it and every layer/object naming it follows ("Normal" can't be renamed); RENAME Vport renames a saved viewport configuration ("*Active" can't be renamed): F1 narrowed to colour books and -RENAME of materials |
| 2026-11-17 | minor | F19: TEXTTOFRONT and HATCHTOBACK now walk every space (model, then every layout's paper space in tab order) instead of only the current one, matching AutoCAD; new tests cover a layout-only call moving layout entities and a model-space call leaving layout entities alone: F19 narrowed |
| 2026-11-17 | minor | F4: the web build autosaves over `window.localStorage` instead of having no autosave at all. `cadcraft_engine::autosave::StorageHooks` (installed by `apps/cadcraft-web/src/storage.rs`, same pattern as `cmd::file::IoHooks`) lets `Autosaver::tick`/`save_now`/`shutdown` run synchronously (no background thread on the web) and offers Drawing Recovery for another page load's leftover keys (there is no lock file, so every key but this load's own is offered); bytes travel as base64 with an 8-byte modified-time header (`envelope`/`un_envelope`, tested cross-platform) since `localStorage` only holds strings and there is no file mtime. S1 and Top-10 #6 removed as stale: `.github/workflows/ci.yml` already runs `cargo xtask ci` (fmt, clippy, tests, assets, layers, wasm) on every pull request: F4 narrowed to the DXF-not-DWG autosave format and no separate RECOVER mode |
| 2026-11-17 | minor | F13: HATCH's Inherit Properties button starts an object pick and copies the picked hatch's pattern/gradient, scale, angle, associativity and island style into the dialog's fill (boundaries and origin untouched), shared with edit mode's own fill copy; new test `inherit_properties_copies_an_existing_hatchs_fill_without_touching_boundaries`: F13 narrowed to Preview |
| 2026-11-17 | minor | F8: TEXTEDIT/DDEDIT now accepts a TOLERANCE feature control frame, editing its DXF group-1 text (rejecting an all-empty-compartments result, matching TOLERANCE's own validation); the shortcut menu's Edit Text and the canvas double-click now offer it too: F8 narrowed to the dialog and LEADER/QLEADER annotation |
| 2026-11-17 | minor | F22 fully closed: QuickCalc's history and variables now survive restarts through the user profile (`quickCalc` in `profile_json`/`load_profile`, bounded and validated like the rest of the profile), joining COUNT, COMPARE and MASSPROP already landed: F22 removed |
| 2026-11-17 | minor | U11: VIEW's `?`/List and `-VIEW`'s `?`/List now report a named view's stored twist angle (degrees) in the text table and JSON rows, and Restore notes it when non-zero (`... twist (N°) is kept but not applied to the 2D display.`); previously the field was read from foreign DXF VIEW records, round-tripped, and otherwise silently invisible to the user. `view.save`/VIEW Save still always write 0 (CADCraft's 2D view has no twist of its own to save); new test `twist_is_kept_and_surfaced_in_list_and_restore`. Twist is still not applied to the 2D display (that needs rotated 2D viewing, a larger job) and Orthographic/UCS/background settings remain open: U11 narrowed |
| 2026-11-17 | minor | U4: `pointmod::snap_candidates` (Tab cycling) now gathers every distinct candidate for the point-like modes (Endpoint, Midpoint, Center, Geometric Center, Node, Quadrant, Insertion) from `snap::gather` within the aperture, not just the single closest hit of each mode from `snap::osnap`; two overlapping endpoints at a shared corner, or two nearby nodes, now both show up for Tab to cycle to. The base-dependent/computed modes (Perpendicular, Tangent, Nearest, Intersection, Apparent Intersection, Extension, Parallel) are unchanged (still one candidate each — computing every apparent intersection or every perpendicular foot is a larger, separate job). New test `tab_cycling_offers_every_overlapping_endpoint_not_just_the_closest`: U4 narrowed to the remaining modes |
| 2026-11-16 | minor | F16 removed: GROUPDISPLAYMODE (0 ordinary per-member grips, 1 a single grip at the group's centroid, 2 that grip plus the group's combined bounding box) replaces per-member grips when the current selection is exactly one whole, selectable group (`cadcraft_engine::group_display`, wired into the egui canvas's grip drawing); the Object Grouping dialog (Tools ▸ Object Grouping…) lists the drawing's groups with New…, Rename/Describe…, a Selectable toggle, Add Selected, Remove Selected and Delete, all driving the existing GROUP/GROUPEDIT/UNGROUP commands via `app.run`; GROUPEDIT's JSON form grew `description` and `selectable` params for the dialog's toggle and Describe action |
| 2026-11-16 | minor | ATTDEF Verify, Preset and Lock position: `attdef`'s JSON params and -ATTDEF's command-line modes menu accept `verify`/`preset`/`lockPosition` (and `constant`), matching the existing `invisible`; INSERT's typed/-INSERT prompting skips a Preset attribute (uses its default) and re-prompts to confirm a Verify attribute's value before accepting it (the dialog-based path still only takes JSON values, which never prompt). The data model, DXF group-70/280 round trip and reference inheritance (Lock position only) were already in place: F17 narrowed to the BATTMAN/data-extraction rows |
| 2026-11-16 | minor | S4: closed the two open-correctness items checked against engine code. `extents` union of far-apart geometry (#166) — `Bounds2::union`/`Drawing::extents` reproduce and cover widely separated geometry (millions and 1e15 units apart) correctly, finite, no NaN, no dropped entity (new tests `extents_union_covers_widely_separated_geometry`, `extents_union_stays_finite_at_extreme_coordinates`, `zoom_extents_frames_widely_separated_geometry`); the GH report's real complaint is a framing/UX question already addressed by `convert --window`/`--view` (#170), not a numeric bug — not a fix, a correctness confirmation. Lines not visible mid-command (#44) — the engine already commits and redraws every LINE/PLINE segment (pre-existing `edits_while_a_command_runs_redraw`, now joined by `line_preview_and_commits_stay_populated_past_the_first_segment`): engine-level state is correct at every step; if still seen in the desktop app it is a UI/egui rendering or repaint-timing issue this crate cannot verify headlessly. S4 narrowed to #134 only |
| 2026-11-16 | minor | COMPAREEXPORT now puts each compared set of objects into its own block definition, inserted once into model space as a block reference, instead of a selection group, matching AutoCAD: F22 narrowed |
| 2026-11-16 | minor | F15 removed: MOVE, COPY, SCALE and STRETCH now couple a clipped viewport with its clip boundary (`layout::viewports::clip_partners`), moving/scaling/stretching both together from one selection without double-applying the transform when both are picked |
| 2026-10-25 | minor | DIMTFILL limits: with DIMTFILL 1 (the drawing's background color) the written `*D` block and EXPLODE keep no background mask (a WIPEOUT over the text box would), and a true-color DIMTFILLCLR is written to DXF as the nearest ACI: F7 updated |
| 2026-10-24 | minor | COMPAREEXPORT (typed, or Export on the comparison bar) opens the comparison as a new untitled drawing, `compare_<this> vs <other>.dwg`: this drawing's objects in one group and the other drawing's differing objects in a second group, in the comparison colors (green, red, gray for objects in both), block contents and style colors included: F22 narrowed |
| 2026-10-24 | minor | DIMTFILL and DIMTFILLCLR: a dimension's text background (none, the drawing's background color, or a color) hides what is drawn under the text; SETVAR, DIMOVERRIDE and style fields, DIMSTYLE groups 69 and 70 in DXF from R2007 (CADCraft xdata before), and a SOLID in the `*D` block and from EXPLODE for DIMTFILL 2: F7 narrowed |
| 2026-10-22 | minor | APPLOAD typed or from Tools ▸ Load Application opens a `.lsp` file browser starting in the last-used folder (kept in the preferences); a picked file loads interactively like a typed name (routines that ask for input wait), the web says to drop the file (no file system), and the JSON form `{path}` reads the path as given and returns the commands the file defined, never opening a dialog (#1820): E1 narrowed |
| 2026-10-16 | minor | ALIASEDIT typed or from Tools ▸ Customize opens the Command Aliases dialog (user aliases next to the built-in ones; Add, Edit, Remove; OK, Cancel, Apply), #1381: U12 and E5 narrowed |
| 2026-10-16 | minor | MOCORO (Tools ▸ Express Tools ▸ Move/Copy/Rotate): select objects and a base point once, then Move, Copy, Rotate, Scale, Base and Undo until eXit, one undo step; JSON form `{base, ops}`: E3 narrowed |
| 2026-10-16 | minor | MLEDIT Merged Tee (MT): the first multiline's outer elements stop at the second one's near side, which opens, and its inner elements run on to the second one's inner element: F21 narrowed, hours unchanged |
| 2026-10-15 | minor | BURST (Tools ▸ Express Tools ▸ Explode Attributes to Text): block references explode as EXPLODE does, visible attribute values become text with the attribute's style, height, position, layer and colour, invisible attributes and the definitions go: E3 narrowed |
| 2026-10-13 | minor | Stabilized filled-object highlight dash anchors by canonicalizing boundary traversal order; renderer, CPU pointer-frame and GPU rebuild tests cover the fix (U6) |
| 2026-10-14 | minor | HATCHEDIT adds boundary loops from internal points or closed objects and removes selected loops, in the dialog, command line and JSON command: F13 narrowed |
| 2026-10-15 | minor | `entities` / MCP `query_entities` accept `selected:true`, combined with existing filters and paging; selection, drawing and undo/redo stay unchanged. No parity estimate change. |
| 2026-10-15 | minor | BREAKLINE (Tools ▸ Express Tools ▸ Break-line Symbol): one polyline between two points with a break symbol, Block/Size/Extension options, size times DIMSCALE: E3 narrowed |
| 2026-10-15 | minor | TXT2MTXT (Tools ▸ Express Tools ▸ Convert Text to Mtext): selected TEXT, and MTEXT, combined into one MTEXT top-down or in selection order with optional word wrap, or one MTEXT per TEXT; SEttings remembered for the session: E3 narrowed |
| 2026-10-13 | minor | Selection window gesture preference (PICKDRAG 0/2) added to Options ▸ Selection and saved in the profile (U6), with Portuguese and Ukrainian labels |
| 2026-10-12 | minor | Object transparency (entity, ByLayer, ByBlock) is drawn: on screen (TRANSPARENCYDISPLAY, on by default), in PNG/SVG exports, and in plots when the page setup's "Plot transparency" is on (PDF alpha, PNG blending, SVG opacity; PLOTTRANSPARENCYOVERRIDE): F14 narrowed |
| 2026-10-12 | minor | Hatch and Gradient dialog (HATCH, GRADIENT; HPDLGMODE) and Hatch Edit dialog (HATCHEDIT, right-click, double-click a hatch): F13 narrowed to Preview, Inherit Properties and boundary add/remove in edit mode |
| 2026-10-12 | minor | A bare system variable name typed at the command line (ORTHOMODE, GRIDMODE…) runs SETVAR on that variable, as in AutoCAD; U10 narrowed |
| 2026-10-13 | minor | STRETCH takes crossing and window polygons (CP, WP), BOX and a fence (F), typed and as JSON (`polygon`, `fence`): F1 narrowed |
| 2026-10-12 | minor | Property-based and hostile-input tests for geometry numerics landed (deterministic xorshift generator, no new dependency; known answers at 1e6–1e7 coordinates): S6 removed |
| 2026-10-12 | trivial | F13: HATCHEDIT refuses a bad scale or angle before editing (#724) |
| 2026-10-12 | minor | F3: dynamic block references show their grips (distance arrows, position squares, visibility/lookup lists, per visibility state) and drag them (`blocks.reference.grips`, `blocks.reference.grip`) |
| 2026-10-17 | minor | AUDITCTL system variable and .adt log generation in AUDIT/RECOVER landed: F4 narrowed (no .adt log removed) |
| 2026-10-12 | minor | Multiline attributes read, drawn and saved (they lost their text before): F17 narrowed to creating them |
| 2026-10-13 | minor | F3: opening a dynamic block's own drawing (authoring elements in model space) offers the Block Editor on `<Current Drawing>`, as AutoCAD does |
| 2026-10-12 | minor | Edit Block Definition dialog (block list, preview, description; a new name starts a new block): F3 text updated, hours unchanged |
| 2026-10-12 | minor | Block Editor (BEDIT, BSAVE, BSAVEAS, BCLOSE) for static blocks landed: rows 4 (65–100 → 55–90 h) and F3 (50–75 → 40–65 h) narrowed to REFEDIT and dynamic blocks |
| 2026-10-12 | minor | In-place MTEXT editor with formatting toolbar and indent/tab ruler landed (#532): F9 narrowed to the editor leftovers, fields and spell check |
| 2026-10-12 | minor | SCRIPT command reading `.scr` files landed (runs a file through the same script engine as CLI/MCP; nested scripts refused): E2 removed |
| 2026-10-11 | minor | Refreshed for merged features: code pages (#505), tracking leftovers (#441), dynamic input/grip input (#519, #425) and SPLINEDIT Join/Add/Elevate (#559) closed their top-10 rows (top 10 now has 6 rows until the next review re-ranks); MULTILEADER (#459) and xrefs (#525) narrowed rows 1 and 4; F1 narrowed to the remaining stubs (#558, #559, #547); F5, F7, F9, F12, F14, F15, F17, F20, F22, U5, U7, U10, FF2, FF4, FF10 narrowed; F18, U2, U8, U9 removed (done); U13, S3, S4, P1 updated for merged fixes |
| 2026-10-11 | minor | German interface catalog landed: L1 row count 936 → 989, L2 narrowed (de done; 40–60 → 35–55 h) |
| 2026-10-11 | minor | SPLINE Knots/Tangency/toLerance/Object, MTEXT Height/Justify/Line spacing/Rotation/Style/Width/Columns, MLEADER spline and no-leader types and block content landed (#408): top-10 row 5, F1 and F10 narrowed |
| 2026-10-11 | minor | Object snap tracking, Extension, Parallel and true Apparent Intersection landed (#379): top-10 row 3 and U1 narrowed to the leftovers |
| 2026-10-10 | minor | Merged main: closed or narrowed rows for the Ukrainian catalog, UNITS dialog, shortcut display, dynamic input pointer boxes, press-drag windows, SETVAR DIM*, WIPEOUT and gradients, fmt |
| 2026-10-10 | minor | Alpha blockers marked (rows failing the core-workflow gate) |
| 2026-10-10 | major | First gaps list: ranked top 10 and every known shortfall by dimension, with evidence and estimates |
