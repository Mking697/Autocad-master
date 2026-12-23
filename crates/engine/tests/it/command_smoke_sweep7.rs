//! Seventh-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Same harness and conventions as `command_smoke_sweep.rs` through `command_smoke_sweep6.rs`:
//! every command is invoked through [`Session::execute`] with its own documented trivial/minimal
//! params and asserted `Ok` (`Session::execute`'s own `catch_unwind` guard —
//! `crates/engine/src/guard.rs` — means a regression here would surface as an `Err`/state
//! corruption, not a process abort). This file adds commands the first six batches left open:
//!
//! 1. **Layouts and viewports** (`layout_and_viewport_commands`): LAYOUT's own dispatcher plus
//!    its Copy/Move options, MVIEW and its polygonal variant, VPCLIP, the View ▸ Viewports
//!    forms (VPORTS and 1/2/3/4 Viewport, which share MVIEW's own JSON form), viewport scale/
//!    lock/layer properties (`viewport.set`), VPLAYER, MSPACE and PSPACE, on the drawing's own
//!    default layouts — 15 commands.
//! 2. **Table family** (`table_commands`): TABLE itself, cell/row/column edits, merge/unmerge,
//!    cell styles, formulas, recalculation, TABLEDIT, TABLEEXPORT (without a file path) and
//!    TABLEBREAK, all on one real table fixture — 15 commands.
//! 3. **Draw/Modify remainder** (`draw_and_modify_remainder`): REVCLOUD and its Polygonal/
//!    Freehand variants, REVERSE, CHSPACE and HATCHPICK, each on a real fixture — 6 commands.
//! 4. **Drafting-settings toggles remainder** (`drafting_settings_toggles_remainder`):
//!    SELECTIONCYCLING, Quick Properties, LTSCALE, LWDISPLAY, Transparency display and
//!    THICKNESS — 6 commands.
//! 5. **Bring annotations to front, by class** (`texttofront_class_commands`): the four
//!    Tools ▸ Draw Order ▸ Bring Annotations to Front submenu entries — 4 commands.
//! 6. **Selection/view/undo remainder** (`selection_view_and_undo_remainder`): UNDO's own JSON
//!    form, Deselect All, QSELECT and its Properties dialog, SYSVARS and VIEW (Named Views) —
//!    6 commands.
//! 7. **Plot style manager and multiline edit** (`stylesmanager_and_mledit`): STYLESMANAGER's
//!    list form and MLEDIT's Add Vertex tool on a real multiline — 2 commands.
//!
//! Total: 54 more commands, all driven purely in-memory (no dialogs, no file I/O, no external
//! references) — same exclusion the first six batches already document for OPEN/SAVEAS/
//! IMPORT/EXPORT/INSERT-with-`file`/XREF attach/IMAGE attach/PLOT/PUBLISH/Run Script.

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

fn add_rectang(s: &mut Session, p1: [f64; 2], p2: [f64; 2]) -> String {
    let r = exec(s, "rectang", json!({ "p1": p1, "p2": p2 }));
    r["handle"].as_str().unwrap_or_else(|| panic!("rectang result has no handle: {r}")).to_string()
}

/// Group 1: LAYOUT/viewport commands, on the drawing's own default Layout1/Layout2 (every fresh
/// `Session` starts with two layouts already, so no LAYOUT.NEW fixture is needed). VPORTS and
/// its 1-4 Viewport forms tile the Model tab itself; the rest need a layout to be current.
/// 15 commands.
#[test]
fn layout_and_viewport_commands() {
    let mut s = Session::new();
    // VPORTS and its 1/2/3/4 Viewport forms share MVIEW's own JSON form (its interactive-only
    // Model-tab tiling is a different code path), so they need a layout too, like MVIEW.
    exec(&mut s, "layout.set", json!({ "name": "Layout1" }));
    assert_ok(&mut s, "vports", json!({ "p1": [10.0, 5.0], "p2": [14.0, 8.0] }));
    assert_ok(&mut s, "vports.1", json!({ "p1": [10.0, 5.0], "p2": [14.0, 8.0] }));
    assert_ok(&mut s, "vports.2", json!({ "p1": [10.0, 5.0], "p2": [14.0, 8.0] }));
    assert_ok(&mut s, "vports.3", json!({ "p1": [10.0, 5.0], "p2": [14.0, 8.0] }));
    assert_ok(&mut s, "vports.4", json!({ "p1": [10.0, 5.0], "p2": [14.0, 8.0] }));
    assert_ok(&mut s, "layout", json!({ "option": "list" }));
    assert_ok(&mut s, "layout.copy", json!({ "from": "Layout1" }));
    assert_ok(&mut s, "layout.move", json!({ "name": "Layout1 (2)", "before": "Layout2" }));
    let r = exec(&mut s, "mview", json!({ "p1": [1.0, 1.0], "p2": [5.0, 4.0] }));
    let vp = r["viewports"][0].as_str().unwrap_or_else(|| panic!("mview result has no viewport: {r}")).to_string();
    assert_ok(&mut s, "mview.polygonal", json!({ "points": [[6.0, 1.0], [9.0, 1.0], [9.0, 4.0], [6.0, 4.0]] }));
    assert_ok(&mut s, "vpclip", json!({ "handle": vp.clone(), "points": [[1.5, 1.5], [4.0, 1.5], [4.0, 3.0], [1.5, 3.0]] }));
    assert_ok(&mut s, "viewport.set", json!({ "handle": vp.clone(), "scale": "1:10" }));
    assert_ok(&mut s, "vplayer", json!({ "handle": vp.clone(), "freeze": ["0"] }));
    assert_ok(&mut s, "mspace", json!({ "handle": vp }));
    assert_ok(&mut s, "pspace", json!({}));
}

/// Group 2: the TABLE family, on one real table (a 2-data-row, 2-column table with a header).
/// 15 commands.
#[test]
fn table_commands() {
    let mut s = Session::new();
    let r = exec(&mut s, "table", json!({ "at": [0.0, 0.0], "rows": 2, "cols": 2, "header": ["A", "B"] }));
    let h = r["handle"].as_str().unwrap_or_else(|| panic!("table result has no handle: {r}")).to_string();
    assert_ok(&mut s, "table.set", json!({ "handle": h, "row": 1, "col": 0, "text": "X" }));
    assert_ok(&mut s, "table.insertrow", json!({ "handle": h })); // appends row 3
    assert_ok(&mut s, "table.insertcol", json!({ "handle": h })); // appends col 2
    assert_ok(&mut s, "table.merge", json!({ "handle": h, "row": 1, "col": 0, "rows": 1, "cols": 2 }));
    assert_ok(&mut s, "table.unmerge", json!({ "handle": h, "row": 1, "col": 0 }));
    assert_ok(&mut s, "table.deletecol", json!({ "handle": h, "col": 2 })); // the inserted one
    assert_ok(&mut s, "table.deleterow", json!({ "handle": h, "row": 3 })); // the inserted one
    assert_ok(&mut s, "table.cellstyle", json!({ "handle": h, "style": "Data", "row": 0, "col": 0 }));
    assert_ok(&mut s, "table.formula", json!({ "handle": h, "row": 2, "col": 0, "function": "cell", "cell": "A1" }));
    assert_ok(&mut s, "table.recalc", json!({ "handle": h }));
    assert_ok(&mut s, "tabledit", json!({ "handle": h, "row": 0, "col": 0, "text": "Y" }));
    assert_ok(&mut s, "tableexport", json!({ "handle": h })); // no `path`: csv comes back in the result
    assert_ok(&mut s, "table.break", json!({ "handle": h, "height": 1.0 }));
    assert_ok(&mut s, "tablestyle.cellstyle", json!({ "name": "SmokeCell", "textHeight": 3.0 }));
}

/// Group 3: Draw/Modify commands the earlier batches left open. 6 commands.
#[test]
fn draw_and_modify_remainder() {
    let mut s = Session::new();
    assert_ok(&mut s, "revcloud", json!({ "p1": [0.0, 0.0], "p2": [10.0, 5.0] }));
    assert_ok(&mut s, "revcloud.polygonal", json!({ "points": [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]] }));
    assert_ok(&mut s, "revcloud.freehand", json!({ "freehand": [[0.0, 0.0], [2.0, 1.0], [4.0, 0.0], [6.0, 2.0], [8.0, 0.0]] }));
    let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "reverse", json!({ "handles": [h] }));
    let h2 = add_line(&mut s, [20.0, 0.0], [30.0, 0.0]);
    assert_ok(&mut s, "chspace", json!({ "handles": [h2], "to": "Layout1" }));
    add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
    assert_ok(&mut s, "hatchpick", json!({ "points": [[5.0, 5.0]] }));
}

/// Group 4: drafting-settings toggles the earlier batches left open (same pattern as the
/// ORTHO/GRID/SNAP toggles those batches already cover). 6 commands.
#[test]
fn drafting_settings_toggles_remainder() {
    let mut s = Session::new();
    assert_ok(&mut s, "selectioncycling", json!({}));
    assert_ok(&mut s, "qpmode", json!({}));
    assert_ok(&mut s, "ltscale", json!({ "scale": 2.0 }));
    assert_ok(&mut s, "lwdisplay", json!({}));
    assert_ok(&mut s, "transparencydisplay", json!({}));
    assert_ok(&mut s, "thickness", json!({ "thickness": 5.0 }));
}

/// Group 5: Tools > Draw Order > Bring Annotations to Front, by object class. 4 commands.
#[test]
fn texttofront_class_commands() {
    let mut s = Session::new();
    assert_ok(&mut s, "texttofront.text", json!({}));
    assert_ok(&mut s, "texttofront.dimensions", json!({}));
    assert_ok(&mut s, "texttofront.leaders", json!({}));
    assert_ok(&mut s, "texttofront.all", json!({}));
}

/// Group 6: selection/view/undo commands the earlier batches left open. 6 commands.
#[test]
fn selection_view_and_undo_remainder() {
    let mut s = Session::new();
    add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "undo", json!({}));
    let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "select", json!({ "handles": [h] }));
    assert_ok(&mut s, "ai_deselect", json!({}));
    assert_ok(&mut s, "qselect", json!({ "type": "Line" }));
    assert_ok(&mut s, "qselect.info", json!({}));
    assert_ok(&mut s, "sysvars", json!({}));
    assert_ok(&mut s, "view", json!({ "option": "save", "name": "SmokeView" }));
}

/// Group 7: the Plot Style Manager's list form and MLEDIT's Add Vertex tool on a real
/// multiline. 2 commands.
#[test]
fn stylesmanager_and_mledit() {
    let mut s = Session::new();
    assert_ok(&mut s, "stylesmanager", json!({ "action": "list" }));
    let r = exec(&mut s, "mline", json!({ "points": [[0.0, 0.0], [10.0, 0.0]] }));
    let h = r["handle"].as_str().unwrap_or_else(|| panic!("mline result has no handle: {r}")).to_string();
    assert_ok(&mut s, "mledit", json!({ "tool": "AV", "handle": h, "point": [5.0, 0.0] }));
}
