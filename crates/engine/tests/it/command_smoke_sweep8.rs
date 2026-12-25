//! Eighth-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Same harness and conventions as `command_smoke_sweep.rs` through `command_smoke_sweep7.rs`:
//! every command is invoked through [`Session::execute`] with its own documented trivial/minimal
//! params and asserted `Ok` (`Session::execute`'s own `catch_unwind` guard —
//! `crates/engine/src/guard.rs` — means a regression here would surface as an `Err`/state
//! corruption, not a process abort). Commands found by dumping every registered `CommandSpec` id
//! from `crates/engine/src/cmd/**/*.rs` and diffing against the ids already exercised by the
//! first seven sweep files; this file adds commands left open, excluding the same categories the
//! prior rounds already excluded (a real file path/external resource: OPEN, SAVEAS, IMPORT/
//! EXPORT, INSERT-with-`file`, XREF/image attach, PLOT/PUBLISH/PDF export, Run Script with a real
//! path, DATALINK, DWG Compare, recovery/drawing-repair, appload with a real `.lsp`), plus a few
//! that are not file-dependent but don't fit a success-only smoke sweep (`3dorbit` and bare
//! `grip` always return `Err` by design; `share` is a disclosed unsupported stub):
//!
//! 1. **Session/file lifecycle without a real file** (`session_lifecycle_without_files`): NEW,
//!    CLOSE, CLOSE ALL, SCRIPT (inline `data`, not a path), REINIT and ALIASEDIT (inline `set`/no
//!    file) — 6 commands.
//! 2. **Plot style/page setup without a device file** (`plot_style_and_page_setup`): PLOTSTYLE's
//!    report form and PAGESETUP on the drawing's own Layout1 — 2 commands.
//! 3. **Data extraction without a CSV file** (`data_extraction_without_a_file`): DATAEXTRACTION
//!    returning its rows/columns in the JSON result instead of writing to disk — 1 command.
//! 4. **Parametric manager/inspection** (`parametric_manager_and_inspection`): PARAMETERS,
//!    `constraints.inspect`, `constraints.dof` — 3 commands.
//! 5. **QuickCalc pick and interactive Zoom variants** (`quickcalc_and_zoom_variants`):
//!    `quickcalc.pick`, Zoom Realtime, Zoom Dynamic — 3 commands.
//! 6. **Layer dialog and LISP** (`layer_dialog_and_lisp`): the bare LAYER report form, `lisp` — 2
//!    commands.
//! 7. **XCLIP on a real block reference** (`xclip_on_a_reference`) — 1 command.
//! 8. **Multileader edit family** (`mleaderedit_family`): MLEADEREDIT, its Add/Remove Leader
//!    shortcuts, on a real multileader fixture — 3 commands.
//! 9. **Associative array count/angle grips** (`array_reference_grip_commands`): on a real
//!    ARRAYRECT fixture — 2 commands.
//! 10. **Single attribute edit** (`attedit_on_a_real_attribute`): ATTEDIT on a block reference
//!     with a real attribute, via INSERT's `attribs` — 1 command.
//! 11. **Reference editing in place** (`refedit_refset_refclose`): REFEDIT, REFSET, REFCLOSE
//!     (Discard, so no on-disk write is implied) on a real block reference — 3 commands.
//! 12. **BASE** (`base_command`) — 1 command.
//! 13. **Paste to Original Coordinates** (`pasteorig_into_another_drawing`): copies from one
//!     in-session drawing and pastes into a second, real multi-document use — 1 command.
//! 14. **Bill of Quantities without export paths** (`boq_without_export_paths`): BOQ's own report
//!     form — 1 command.
//! 15. **BOQPUF insertion templates** (`boqpuf_insert_templates`): Meta/Door/Flashing template
//!     placement, each a self-contained block definition, no room setup required — 3 commands.
//! 16. **Every BPARAMETER type and BACTIONTOOL** (`bparameter_linear_and_stretch`,
//!     `bparameter_rotation_and_rotate`, `bparameter_xy_and_move`, `bparameter_polar_and_move`,
//!     `bparameter_flip_and_flip`, `bparameter_point_and_move`,
//!     `bparameter_alignment_pairs_with_no_action`, `bparameter_basepoint_pairs_with_no_action`,
//!     `bparameter_visibility_and_its_states_editor`, `bparameter_lookup_and_its_paired_action`):
//!     each parameter/action pair authored into its own fresh block — the same single-pair shape
//!     `bactiontool_existing.rs`'s own `editor_for` helper already proves — rather than this
//!     sweep's own multi-pair-per-BEDIT-session append path, which needs a BSAVE/BCLOSE/reopen
//!     cycle between pairs to compose correctly and isn't this smoke test's concern — 12
//!     commands (`bparameter`, its 9 typed variants, `bparameter.visibility.states`,
//!     `bactiontool`).
//! 17. **Dynamic-block-reference query family** (`dynamic_block_reference_query_family`):
//!     `blocks.dynamic`, `blocks.reference`, `blocks.reference.set`, `blocks.reference.grips`,
//!     `blocks.reference.grip`, on one real Linear+Stretch dynamic block, authored, saved and
//!     inserted — 5 commands.
//! 18. **Options without a reset** (`options_report_form`) — 1 command.
//!
//! Total: 51 more commands, all driven purely in-memory (no dialogs, no real file I/O, no
//! external references) — same exclusion the first seven batches already document.

use cadcraft_engine::Session;
use serde_json::{Value, json};

fn assert_ok(s: &mut Session, id: &str, params: Value) {
    match s.execute(id, &params) {
        Ok(_) => {}
        Err(e) => panic!("{id} {params} unexpectedly failed: {e}"),
    }
}

fn exec(s: &mut Session, id: &str, params: Value) -> Value {
    s.execute(id, &params).unwrap_or_else(|e| panic!("fixture {id} failed: {e}"))
}

fn add_line(s: &mut Session, a: [f64; 2], b: [f64; 2]) -> String {
    let r = exec(s, "line", json!({ "points": [a, b] }));
    r["handles"][0].as_str().unwrap_or_else(|| panic!("line result has no handle: {r}")).to_string()
}

/// Group 1: NEW/CLOSE/CLOSE ALL/SCRIPT (inline data)/REINIT/ALIASEDIT, none needing a real file
/// on disk. 6 commands.
#[test]
fn session_lifecycle_without_files() {
    let mut s = Session::new();
    assert_ok(&mut s, "new", json!({}));
    assert_ok(&mut s, "script", json!({ "data": "TGluZSAwLDAgMTAsMTAgRW50ZXI=" })); // "Line 0,0 10,10 Enter"
    assert_ok(&mut s, "aliasedit", json!({ "set": { "smk8": "line" } }));
    assert_ok(&mut s, "reinit", json!({})); // no alias file loaded yet: reports 0, doesn't error
    add_line(&mut s, [0.0, 0.0], [1.0, 1.0]);
    assert_ok(&mut s, "close", json!({})); // closes the active (only) drawing
    let mut s2 = Session::new();
    assert_ok(&mut s2, "new", json!({}));
    assert_ok(&mut s2, "closeall", json!({}));
}

/// Group 2: PLOTSTYLE's report form and PAGESETUP on the drawing's own Layout1 (no device file,
/// no .ctb/.stb path). 2 commands.
#[test]
fn plot_style_and_page_setup() {
    let mut s = Session::new();
    assert_ok(&mut s, "plotstyle", json!({})); // no name: reports the current style and named styles
    assert_ok(&mut s, "pagesetup", json!({ "layout": "Layout1", "paper": "A4", "landscape": true }));
}

/// Group 3: DATAEXTRACTION without a `file` path — rows/columns come back in the JSON result.
/// 1 command.
#[test]
fn data_extraction_without_a_file() {
    let mut s = Session::new();
    add_line(&mut s, [0.0, 0.0], [5.0, 0.0]);
    assert_ok(&mut s, "dataextraction", json!({}));
}

/// Group 4: the Parameters Manager and the parametric constraint inspection commands, each with
/// their trivial no-op/report default. 3 commands.
#[test]
fn parametric_manager_and_inspection() {
    let mut s = Session::new();
    assert_ok(&mut s, "parameters", json!({}));
    assert_ok(&mut s, "constraints.inspect", json!({}));
    assert_ok(&mut s, "constraints.dof", json!({}));
}

/// Group 5: QuickCalc's programmatic pick form and the Zoom Realtime/Dynamic shortcuts (their
/// own JSON forms, not the interactive mouse drag). 3 commands.
#[test]
fn quickcalc_and_zoom_variants() {
    let mut s = Session::new();
    assert_ok(&mut s, "quickcalc.pick", json!({ "mode": "point", "points": [[1.0, 2.0]] }));
    assert_ok(&mut s, "zoom.realtime", json!({ "factor": 1.5 }));
    assert_ok(&mut s, "zoom.dynamic", json!({ "center": [0.0, 0.0], "height": 10.0 }));
}

/// Group 6: the bare LAYER report form (not -LAYER's typed prompts, already covered) and `lisp`'s
/// programmatic evaluator. 2 commands.
#[test]
fn layer_dialog_and_lisp() {
    let mut s = Session::new();
    assert_ok(&mut s, "layer", json!({}));
    assert_ok(&mut s, "lisp", json!({ "code": "(+ 1 2)" }));
}

/// Group 7: XCLIP on a real block reference. 1 command.
#[test]
fn xclip_on_a_reference() {
    let mut s = Session::new();
    let l = add_line(&mut s, [0.0, 0.0], [4.0, 4.0]);
    exec(&mut s, "block", json!({ "name": "SMOKE8XCLIP", "base": [0.0, 0.0], "handles": [l], "keep": "retain" }));
    let r = exec(&mut s, "insert", json!({ "name": "SMOKE8XCLIP", "at": [20.0, 0.0] }));
    let h = r["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {r}")).to_string();
    assert_ok(&mut s, "xclip", json!({ "handle": h, "option": "new", "points": [[19.0, -1.0], [25.0, -1.0], [25.0, 5.0], [19.0, 5.0]] }));
}

/// Group 8: MLEADEREDIT and its Add/Remove Leader menu shortcuts, on a real multileader. 3
/// commands.
#[test]
fn mleaderedit_family() {
    let mut s = Session::new();
    let r = exec(&mut s, "mleader", json!({ "points": [[0.0, 0.0], [5.0, 5.0]], "text": "Note" }));
    let h = r["handle"].as_str().unwrap_or_else(|| panic!("mleader result has no handle: {r}")).to_string();
    assert_ok(&mut s, "mleaderedit", json!({ "handle": h.clone(), "mode": "add", "points": [[2.0, 0.0]] }));
    assert_ok(&mut s, "mleaderedit.add", json!({ "handle": h.clone(), "points": [[3.0, 0.0]] }));
    assert_ok(&mut s, "mleaderedit.remove", json!({ "handle": h, "index": 0 }));
}

/// Group 9: an associative rectangular array's own count/angle grip query and drag forms. 2
/// commands.
#[test]
fn array_reference_grip_commands() {
    let mut s = Session::new();
    let l = add_line(&mut s, [0.0, 0.0], [1.0, 0.0]);
    let r = exec(&mut s, "arrayrect", json!({ "handles": [l], "rows": 2, "cols": 2, "rowSpacing": 3.0, "colSpacing": 3.0, "associative": true }));
    let h = r["handle"].as_str().unwrap_or_else(|| panic!("arrayrect result has no handle: {r}")).to_string();
    let grips = exec(&mut s, "array.reference.grips", json!({ "handle": h.clone() }));
    let grips = grips.as_array().unwrap_or_else(|| panic!("array.reference.grips did not return a list: {grips}"));
    assert!(!grips.is_empty(), "a fresh associative array should have count grips");
    let g = &grips[0];
    let which = g["which"].as_str().unwrap_or_else(|| panic!("grip has no `which`: {g}")).to_string();
    let at = g["at"].clone();
    let (ax, ay) = (at["x"].as_f64().unwrap_or(0.0), at["y"].as_f64().unwrap_or(0.0));
    assert_ok(&mut s, "array.reference.grip", json!({ "handle": h, "which": which, "to": [ax + 1.0, ay + 1.0] }));
}

/// Group 10: ATTEDIT on one block reference's real attribute value (via INSERT's own `attribs`,
/// not the ATTDEF prompt sequence). 1 command.
#[test]
fn attedit_on_a_real_attribute() {
    let mut s = Session::new();
    let a = exec(&mut s, "attdef", json!({ "tag": "SMOKE8", "default": "A", "at": [0.0, 0.0] }));
    let ah = a["handle"].as_str().unwrap_or_else(|| panic!("attdef result has no handle: {a}")).to_string();
    exec(&mut s, "block", json!({ "name": "SMOKE8ATT", "base": [0.0, 0.0], "handles": [ah], "keep": "retain" }));
    let r = exec(&mut s, "insert", json!({ "name": "SMOKE8ATT", "at": [10.0, 0.0], "attribs": { "SMOKE8": "B" } }));
    let h = r["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {r}")).to_string();
    assert_ok(&mut s, "attedit", json!({ "handle": h, "values": { "SMOKE8": "C" } }));
}

/// Group 11: REFEDIT/REFSET/REFCLOSE on a real block reference, ending in Discard (so no on-disk
/// write is implied). 3 commands.
#[test]
fn refedit_refset_refclose() {
    let mut s = Session::new();
    let l = add_line(&mut s, [0.0, 0.0], [2.0, 0.0]);
    exec(&mut s, "block", json!({ "name": "SMOKE8REF", "base": [0.0, 0.0], "handles": [l], "keep": "retain" }));
    let r = exec(&mut s, "insert", json!({ "name": "SMOKE8REF", "at": [30.0, 0.0] }));
    let h = r["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {r}")).to_string();
    assert_ok(&mut s, "refedit", json!({ "handle": h }));
    assert_ok(&mut s, "refset", json!({}));
    assert_ok(&mut s, "refclose", json!({ "option": "discard" }));
}

/// Group 12: BASE (Draw > Block > Base), the drawing's own insertion base point. 1 command.
#[test]
fn base_command() {
    let mut s = Session::new();
    assert_ok(&mut s, "base", json!({ "at": [1.0, 2.0] }));
}

/// Group 13: Paste to Original Coordinates, a real two-drawing round trip: copy from the first
/// in-session drawing, switch to a second (NEW), paste there. 1 command.
#[test]
fn pasteorig_into_another_drawing() {
    let mut s = Session::new();
    let l = add_line(&mut s, [0.0, 0.0], [3.0, 3.0]);
    exec(&mut s, "select", json!({ "handles": [l] }));
    assert_ok(&mut s, "copyclip", json!({}));
    assert_ok(&mut s, "new", json!({}));
    assert_ok(&mut s, "pasteorig", json!({}));
}

/// Group 14: BOQ's own report form (no `exportCsv`/`exportXlsx` path). 1 command.
#[test]
fn boq_without_export_paths() {
    let mut s = Session::new();
    add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "boq", json!({}));
}

/// Group 15: BOQPUF's three Insert Template commands, each a self-contained block definition and
/// placement needing no room/meta setup first. 3 commands.
#[test]
fn boqpuf_insert_templates() {
    let mut s = Session::new();
    assert_ok(&mut s, "boqpuf.inserttemplate", json!({ "at": [0.0, 0.0] }));
    assert_ok(&mut s, "boqpuf.insertdoortemplate", json!({ "at": [5.0, 0.0] }));
    assert_ok(&mut s, "boqpuf.insertflashingtemplate", json!({ "at": [10.0, 0.0] }));
}

/// Group 17: Tools > Options' JSON form with no settings given (a clean no-op report, not RESET).
/// 1 command.
#[test]
fn options_report_form() {
    let mut s = Session::new();
    assert_ok(&mut s, "options", json!({}));
}

/// Group 16: every BPARAMETER type and BACTIONTOOL, each authored into its own fresh block (one
/// parameter/action pair per block — the simplest proven shape, matching `editor_for`'s own
/// pattern in `bactiontool_existing.rs` rather than this sweep's own multi-pair append path,
/// which needs BCLOSE/reopen between pairs to compose correctly and isn't this test's concern).
/// 12 commands (`bparameter`, its 9 typed variants, `bparameter.visibility.states`, `bactiontool`).
fn one_param_block(s: &mut Session, block: &str, a: [f64; 2], b: [f64; 2]) -> (String, String) {
    let l1 = add_line(s, a, b);
    let l2 = add_line(s, [a[0] + 10.0, a[1]], [b[0] + 10.0, b[1]]);
    exec(s, "block", json!({ "name": block, "base": [a[0], a[1]], "handles": [l1, l2], "keep": "retain" }));
    exec(s, "bedit", json!({ "name": block }));
    let working: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    (working[0].clone(), working.get(1).cloned().unwrap_or_else(|| working[0].clone()))
}

#[test]
fn bparameter_linear_and_stretch() {
    let mut s = Session::new();
    let (l1, _) = one_param_block(&mut s, "SMOKE8LINEAR", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter", json!({ "type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Distance1" }));
    assert_ok(&mut s, "bactiontool", json!({ "type": "stretch", "handles": [l1], "frame": [[-1.0, -1.0], [3.0, 1.0]] }));
    assert_ok(&mut s, "bsave", json!({}));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_rotation_and_rotate() {
    let mut s = Session::new();
    let (l1, _) = one_param_block(&mut s, "SMOKE8ROTATION", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter.rotation", json!({ "base": [0.0, 0.0], "end": [2.0, 0.0] }));
    assert_ok(&mut s, "bactiontool", json!({ "type": "rotate", "handles": [l1] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_xy_and_move() {
    let mut s = Session::new();
    let (l1, _) = one_param_block(&mut s, "SMOKE8XY", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter.xy", json!({ "base": [0.0, 0.0], "end": [2.0, 0.0] }));
    assert_ok(&mut s, "bactiontool", json!({ "type": "move", "handles": [l1] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_polar_and_move() {
    let mut s = Session::new();
    let (l1, _) = one_param_block(&mut s, "SMOKE8POLAR", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter.polar", json!({ "base": [0.0, 0.0], "end": [2.0, 0.0] }));
    assert_ok(&mut s, "bactiontool", json!({ "type": "move", "handles": [l1] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_flip_and_flip() {
    let mut s = Session::new();
    let (l1, _) = one_param_block(&mut s, "SMOKE8FLIP", [0.0, 0.0], [0.0, 2.0]);
    assert_ok(&mut s, "bparameter.flip", json!({ "base": [0.0, 0.0], "end": [0.0, 2.0] }));
    assert_ok(&mut s, "bactiontool", json!({ "type": "flip", "handles": [l1] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_point_and_move() {
    let mut s = Session::new();
    let (l1, _) = one_param_block(&mut s, "SMOKE8POINT", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter.point", json!({ "at": [0.0, 0.0] }));
    assert_ok(&mut s, "bactiontool", json!({ "type": "move", "handles": [l1] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_alignment_pairs_with_no_action() {
    let mut s = Session::new();
    one_param_block(&mut s, "SMOKE8ALIGN", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter.alignment", json!({ "base": [0.0, 0.0], "end": [2.0, 0.0] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_basepoint_pairs_with_no_action() {
    let mut s = Session::new();
    one_param_block(&mut s, "SMOKE8BASEPT", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter.basepoint", json!({ "at": [0.0, 0.0] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_visibility_and_its_states_editor() {
    let mut s = Session::new();
    let (l1, l2) = one_param_block(&mut s, "SMOKE8VIS", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(
        &mut s,
        "bparameter.visibility",
        json!({
            "at": [0.0, 0.0], "label": "Vis1", "handles": [l1.clone(), l2.clone()],
            "states": [{"name": "On", "visible": [l1.clone(), l2.clone()]}, {"name": "Off", "visible": []}],
        }),
    );
    assert_ok(&mut s, "bparameter.visibility.states", json!({ "states": [{"name": "On", "visible": [l1, l2]}, {"name": "Off2", "visible": []}] }));
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

#[test]
fn bparameter_lookup_and_its_paired_action() {
    let mut s = Session::new();
    one_param_block(&mut s, "SMOKE8LOOKUP", [0.0, 0.0], [2.0, 0.0]);
    assert_ok(&mut s, "bparameter.lookup", json!({ "at": [5.0, 5.0] }));
    assert_ok(
        &mut s,
        "bactiontool",
        json!({ "type": "lookup", "input": {"base": [0.0, 0.0], "end": [4.0, 0.0]}, "rows": [["0", "Small"], ["4", "Large"]] }),
    );
    assert_ok(&mut s, "bclose", json!({ "save": true }));
}

/// Group 17: the dynamic-block-reference query family, on one real authored, saved and inserted
/// dynamic block (Linear + Stretch, `editor_for`'s own proven single-pair shape). 5 commands.
#[test]
fn dynamic_block_reference_query_family() {
    let mut s = Session::new();
    let a = add_line(&mut s, [0.0, 0.0], [2.0, 0.0]);
    exec(&mut s, "block", json!({ "name": "SMOKE8QUERY", "base": [0.0, 0.0], "handles": [a], "keep": "retain" }));
    let inserted = exec(&mut s, "insert", json!({ "name": "SMOKE8QUERY", "at": [50.0, 0.0] }));
    let ref_handle = inserted["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {inserted}")).to_string();

    exec(&mut s, "bedit", json!({ "name": "SMOKE8QUERY" }));
    let l1 = s.doc().unwrap().model.iter().next().unwrap_or_else(|| panic!("the working copy has no entities")).handle.hex();
    exec(&mut s, "bparameter", json!({ "type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Distance1" }));
    exec(&mut s, "bactiontool", json!({ "type": "stretch", "handles": [l1], "frame": [[-1.0, -1.0], [3.0, 1.0]] }));
    exec(&mut s, "bclose", json!({ "save": true }));

    let dynamic = exec(&mut s, "blocks.dynamic", json!({ "name": "SMOKE8QUERY" }));
    assert!(dynamic.is_object(), "blocks.dynamic should report a real dynamic block: {dynamic}");
    let reference = exec(&mut s, "blocks.reference", json!({ "handle": ref_handle.clone() }));
    let properties = reference["properties"].as_array().unwrap_or_else(|| panic!("blocks.reference has no properties: {reference}"));
    assert!(!properties.is_empty(), "a reference to a dynamic block should report custom properties");
    let grips = exec(&mut s, "blocks.reference.grips", json!({ "handle": ref_handle.clone() }));
    let grips = grips.as_array().unwrap_or_else(|| panic!("blocks.reference.grips did not return a list: {grips}"));
    let draggable = grips.first().unwrap_or_else(|| panic!("the authored Linear parameter should contribute a grip"));
    let node = draggable["node"].as_i64().unwrap_or_else(|| panic!("grip has no `node`: {draggable}"));
    let part = draggable["part"].as_str().unwrap_or_else(|| panic!("grip has no `part`: {draggable}")).to_string();
    let at = draggable["at"].as_array().unwrap_or_else(|| panic!("grip has no `at`: {draggable}"));
    let (ax, ay) = (at[0].as_f64().unwrap_or(0.0), at[1].as_f64().unwrap_or(0.0));
    assert_ok(&mut s, "blocks.reference.grip", json!({ "handle": ref_handle.clone(), "node": node, "part": part, "to": [ax + 0.1, ay + 0.1] }));

    // Round-trips one property back to its own current value: a safe no-op `set` that still
    // exercises the real command.
    let name = properties[0]["name"].as_str().unwrap_or_else(|| panic!("property has no `name`: {}", properties[0])).to_string();
    let value = match properties[0]["value"].clone() {
        Value::String(v) => Value::String(v),
        Value::Number(n) => Value::Number(n),
        other => panic!("property value is neither a string nor a number: {other}"),
    };
    assert_ok(&mut s, "blocks.reference.set", json!({ "handle": ref_handle, "name": name, "value": value }));
}
