//! Sixth-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Same harness and conventions as `command_smoke_sweep.rs` through `command_smoke_sweep5.rs`:
//! every command is invoked through [`Session::execute`] with its own documented trivial/minimal
//! params and asserted `Ok` (`Session::execute`'s own `catch_unwind` guard —
//! `crates/engine/src/guard.rs` — means a regression here would surface as an `Err`/state
//! corruption, not a process abort). This file adds commands the first five batches left open:
//!
//! 1. **Annotative Object Scale commands** (`annotative_object_scale_commands`): OBJECTSCALE,
//!    `aiobjectscaleadd`/`.remove` (Add/Delete Current Scale), ANNORESET, ANNOUPDATE and the
//!    three `annovisible.*` (ANNOALLVISIBLE) View-menu entries, each on a real line fixture —
//!    8 commands.
//! 2. **Parametric constraints remainder** (`parametric_constraints_remainder`): GEOMCONSTRAINT
//!    and DIMCONSTRAINT's own JSON forms (the `gc*`/`dc*` per-type aliases are already exercised
//!    by `constraint_geometry.rs`), `dclinear`, CONSTRAINTBAR and its Show/Hide All, DCDISPLAY and
//!    its Show/Hide All, CONSTRAINTINFER, CONSTRAINTSETTINGS, DELCONSTRAINT and AUTOCONSTRAIN, all
//!    driven on a small real geometry fixture — 15 commands.
//! 3. **Dimension-menu edit remainder** (`dimension_edit_remainder`): DIMEDIT's Oblique shortcut,
//!    DIMJOGGED (on a real circle), DIMREASSOCIATE, DIMSTYLE's Update shortcut, and DIMTEDIT plus
//!    its four Align Text shortcuts (Home/Angle/Left/Center/Right), each on a real dimlinear
//!    fixture — 10 commands.
//! 4. **Grip-editing JSON commands** (`grip_editing_commands`): the scriptable
//!    grip.move/.stretch/.rotate/.scale/.mirror/.option forms GRIP's own interactive prompt
//!    sequence documents as the JSON alternative, each on a real line or polyline fixture's own
//!    grip index — 6 commands.
//! 5. **Edit-menu clipboard base-point commands** (`clipboard_base_point_commands`): Copy/Cut with
//!    Base Point and Paste as Block, chained on the same fixture within one session — 3 commands.
//! 6. **Session/inquiry/drafting-settings remainder** (`session_inquiry_and_settings_remainder`):
//!    `document.bytes` and `document.switch` (the in-memory DXF-bytes and single-document-switch
//!    forms, no real file path), `drawing.inspect`, `groups.list`, `hatch.patterns`, HYPERLINK,
//!    ISODRAFT, DSETTINGS and `blocks.list` — 9 commands.
//!
//! Total: 51 more commands, all driven purely in-memory (no dialogs, no file I/O, no external
//! references) — same exclusion the first five batches already document for OPEN/SAVEAS/
//! IMPORT/EXPORT/INSERT-with-`file`/XREF attach/IMAGE attach/PLOT/PUBLISH/Run Script.

use cadcraft_engine::Session;
use cadcraft_engine::cmd::file::{IoHooks, set_io};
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

fn add_pline(s: &mut Session, vertices: &[[f64; 2]]) -> String {
    let r = exec(s, "pline", json!({ "vertices": vertices }));
    r["handle"].as_str().unwrap_or_else(|| panic!("pline result has no handle: {r}")).to_string()
}

fn add_circle(s: &mut Session, center: [f64; 2], radius: f64) -> String {
    let r = exec(s, "circle", json!({ "center": center, "radius": radius }));
    r["handle"].as_str().unwrap_or_else(|| panic!("circle result has no handle: {r}")).to_string()
}

/// A dimlinear fixture, returning its handle.
fn add_dimlinear(s: &mut Session) -> String {
    let r = exec(s, "dimlinear", json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, -2] }));
    r["handle"].as_str().unwrap_or_else(|| panic!("dimlinear result has no handle: {r}")).to_string()
}

/// Group 1: the Annotative Object Scale family (Modify menu) and the View ▸ Show Annotative
/// Objects entries, each given a real (non-annotative) line handle: the commands' own target
/// resolution still succeeds (reporting zero annotative objects changed) rather than erroring,
/// since "nothing selected" is the only targets-related failure mode. 8 commands.
#[test]
fn annotative_object_scale_commands() {
    let mut s = Session::new();
    let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "objectscale", json!({ "handles": [h] }));
    let h = add_line(&mut s, [0.0, 5.0], [10.0, 5.0]);
    assert_ok(&mut s, "aiobjectscaleadd", json!({ "handles": [h] }));
    assert_ok(&mut s, "aiobjectscaleremove", json!({ "handles": [h] }));
    assert_ok(&mut s, "annoreset", json!({ "handles": [h] }));
    assert_ok(&mut s, "annoupdate", json!({ "handles": [h] }));
    assert_ok(&mut s, "annovisible.current", json!({}));
    assert_ok(&mut s, "annovisible.all", json!({}));
    assert_ok(&mut s, "annovisible.toggle", json!({}));
}

/// Group 2: the Tools ▸ Parametric commands the existing `constraint_geometry.rs` unit tests
/// don't reach through the smoke harness's own trivial-params convention: GEOMCONSTRAINT and
/// DIMCONSTRAINT's generic JSON forms, `dclinear`, the constraint-bar/dynamic-dimension display
/// toggles, CONSTRAINTINFER, CONSTRAINTSETTINGS, DELCONSTRAINT and AUTOCONSTRAIN. 15 commands.
#[test]
fn parametric_constraints_remainder() {
    let mut s = Session::new();
    let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    let h2 = add_line(&mut s, [0.0, 5.0], [10.0, 5.0]);
    let c = exec(&mut s, "geomconstraint", json!({ "type": "parallel", "h1": h1, "h2": h2 }));
    assert!(c["id"].as_u64().is_some() || c["type"].is_string(), "{c}");
    let h3 = add_line(&mut s, [0.0, 0.0], [0.0, 10.0]);
    assert_ok(&mut s, "dimconstraint", json!({ "type": "linear", "h1": h3, "p1": "start", "p2": "end", "value": 10.0 }));
    let h4 = add_line(&mut s, [20.0, 0.0], [20.0, 8.0]);
    assert_ok(&mut s, "dclinear", json!({ "h1": h4, "p1": "start", "p2": "end", "value": 8.0 }));
    assert_ok(&mut s, "constraintbar", json!({ "mode": "showall" }));
    assert_ok(&mut s, "constraintbar.showall", json!({}));
    assert_ok(&mut s, "constraintbar.hideall", json!({}));
    assert_ok(&mut s, "dcdisplay", json!({ "mode": "showall" }));
    assert_ok(&mut s, "dcdisplay.showall", json!({}));
    assert_ok(&mut s, "dcdisplay.hideall", json!({}));
    assert_ok(&mut s, "constraintinfer", json!({ "value": 1 }));
    assert_ok(&mut s, "constraintsettings", json!({ "infer": true, "distanceTolerance": 0.01 }));
    let h5 = add_line(&mut s, [30.0, 0.0], [40.0, 0.0]);
    assert_ok(&mut s, "autoconstrain", json!({ "handles": [h5] }));
    assert_ok(&mut s, "delconstraint", json!({ "handles": [h1, h2] }));
}

/// Group 3: Dimension-menu edit commands beyond the generic DIMEDIT/DIMTEDIT/DIMSTYLE already
/// covered — each driven on a real dimlinear (or circle, for DIMJOGGED) fixture. 10 commands.
#[test]
fn dimension_edit_remainder() {
    let mut s = Session::new();
    let d = add_dimlinear(&mut s);
    assert_ok(&mut s, "dimedit.oblique", json!({ "handles": [d.clone()], "angle": 15 }));
    let c = add_circle(&mut s, [0.0, 0.0], 5.0);
    assert_ok(&mut s, "dimjogged", json!({ "handle": c, "centerOverride": [2.0, 2.0], "at": [5.0, 0.0] }));
    let d2 = add_dimlinear(&mut s);
    assert_ok(&mut s, "dimreassociate", json!({ "handles": [d2.clone()] }));
    assert_ok(&mut s, "dimstyle.update", json!({ "handles": [d2.clone()] }));
    assert_ok(&mut s, "dimtedit", json!({ "handles": [d2.clone()], "mode": "home" }));
    assert_ok(&mut s, "dimtedit.home", json!({ "handles": [d2.clone()] }));
    assert_ok(&mut s, "dimtedit.angle", json!({ "handles": [d2.clone()], "angle": 30 }));
    assert_ok(&mut s, "dimtedit.left", json!({ "handles": [d2.clone()] }));
    assert_ok(&mut s, "dimtedit.center", json!({ "handles": [d2.clone()] }));
    assert_ok(&mut s, "dimtedit.right", json!({ "handles": [d2] }));
}

/// Group 4: the scriptable `grip.*` JSON forms GRIP's own interactive prompt sequence documents
/// as the non-interactive alternative, each on a real line or polyline's own grip index. 6
/// commands.
#[test]
fn grip_editing_commands() {
    let mut s = Session::new();
    let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "grip.stretch", json!({ "handle": h, "index": 0, "to": [-5.0, 0.0] }));
    let h2 = add_line(&mut s, [0.0, 10.0], [10.0, 10.0]);
    assert_ok(&mut s, "grip.move", json!({ "handles": [h2], "base": [0.0, 10.0], "to": [0.0, 20.0] }));
    let h3 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "grip.rotate", json!({ "handles": [h3], "base": [0.0, 0.0], "angle": 45 }));
    let h4 = add_line(&mut s, [20.0, 0.0], [30.0, 0.0]);
    assert_ok(&mut s, "grip.scale", json!({ "handles": [h4], "base": [20.0, 0.0], "factor": 2.0 }));
    let h5 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "grip.mirror", json!({ "handles": [h5], "base": [0.0, 0.0], "to": [0.0, 10.0] }));
    let p = add_pline(&mut s, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
    assert_ok(&mut s, "grip.option", json!({ "handle": p, "index": 0, "option": "addVertex", "to": [-5.0, 0.0] }));
}

/// Group 5: Copy/Cut with Base Point and Paste as Block (Edit menu), chained on the same
/// fixture within one session so pasteblock has a real clip to work from. 3 commands.
#[test]
fn clipboard_base_point_commands() {
    let mut s = Session::new();
    let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "copybase", json!({ "handles": [h], "base": [0.0, 0.0] }));
    assert_ok(&mut s, "pasteblock", json!({ "at": [20.0, 20.0] }));
    let h2 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "cutbase", json!({ "handles": [h2], "base": [0.0, 0.0] }));
}

/// Group 6: session/inquiry/drafting-settings commands with trivial in-memory defaults —
/// `document.bytes`/`document.switch` (no real file path), `drawing.inspect`, `groups.list`,
/// `hatch.patterns`, HYPERLINK, ISODRAFT, DSETTINGS and `blocks.list`. 9 commands.
#[test]
fn session_inquiry_and_settings_remainder() {
    // `document.bytes` writes through the same IoHooks a real app installs; a plain stub
    // in-memory writer is enough here (no real file ever touches disk).
    set_io(IoHooks { read: |_, _| Err("no reader in this test".into()), write: |_, _| Ok(b"0\nEOF\n".to_vec()), plot: None });
    let mut s = Session::new();
    add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "document.bytes", json!({ "format": "dxf" }));
    assert_ok(&mut s, "document.switch", json!({ "index": 0 }));
    assert_ok(&mut s, "drawing.inspect", json!({}));
    assert_ok(&mut s, "groups.list", json!({}));
    assert_ok(&mut s, "hatch.patterns", json!({}));
    let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "hyperlink", json!({ "handles": [h], "url": "https://example.com" }));
    assert_ok(&mut s, "isodraft", json!({ "on": true, "plane": "left" }));
    assert_ok(&mut s, "dsettings", json!({ "snapunit": [1.0, 1.0], "gridunit": [1.0, 1.0] }));
    assert_ok(&mut s, "blocks.list", json!({}));
}
