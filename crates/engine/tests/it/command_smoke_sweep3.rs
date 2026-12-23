//! Third-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Same harness and conventions as `command_smoke_sweep.rs`/`command_smoke_sweep2.rs`: every
//! command is invoked through [`Session::execute`] with its own documented trivial/minimal
//! params and asserted `Ok` (`Session::execute`'s own `catch_unwind` guard —
//! `crates/engine/src/guard.rs` — means a regression here would surface as an `Err`/state
//! corruption, not a process abort). This file adds commands the first two batches left open:
//!
//! 1. **Drafting-settings toggles and view transparent commands** (`drafting_settings_and_view_toggles`):
//!    GRID, SNAP, ORTHO, OSNAP, OTRACK, POLAR, ISOPLANE, DYNMODE, PICKSTYLE, MREDO — 10 commands.
//! 2. **Layer Tools the first two batches didn't reach** (`layer_tools_round_two`): LAYOFF, LAYON,
//!    LAYTHW, LAYUNISO, LAYERP, LAYDEL, LAYMRG, LAYER.SET, LAYER.CURRENT, LAYER.DELETE,
//!    LAYERSTATE.SAVE, LAYERSTATE.RESTORE — 12 commands.
//! 3. **Inquiry commands with no-selection trivial defaults** (`inquiry_commands_with_trivial_defaults`):
//!    ENTITIES, USAGE, SHAPES, LOOPS, COUNT, COUNTLIST, TEXTS, MASSPROP (on a real region fixture)
//!    — 8 commands.
//! 4. **The ARRAY command family, including the lifecycle the first two batches left out**
//!    (`array_command_family`): ARRAY, ARRAYRECT, ARRAYPOLAR, ARRAYPATH, ARRAYEDIT, ARRAYCLOSE —
//!    6 commands.
//! 5. **Modify-menu commands needing a real fixture not yet covered** (`modify_menu_round_two`):
//!    PEDIT, SPLINEDIT, MOCORO, ALIGN, NCOPY (on a real block reference), STRETCH, OVERKILL —
//!    7 commands.
//! 6. **Draw Order and Bring Annotations to Front** (`draw_order_and_text_to_front`): DRAWORDER,
//!    DRAWORDER.FRONT, DRAWORDER.BACK, DRAWORDER.ABOVE, DRAWORDER.UNDER, TEXTTOFRONT — 6 commands.
//! 7. **Format-menu style/variable/cleanup commands** (`style_variable_and_cleanup_commands`):
//!    DIMSTYLE, MLSTYLE, TABLESTYLE, SETVAR, GETVAR, PURGE — 6 commands.
//!
//! Total: 55 more commands, all driven purely in-memory (no dialogs, no file I/O, no external
//! references) — same exclusion the first two batches already document for OPEN/SAVEAS/
//! IMPORT/EXPORT/INSERT-with-`file`/XREF attach/IMAGE attach/PLOT/PUBLISH/Run Script.

use cadcraft_engine::Session;
use serde_json::{Value, json};

fn assert_ok(s: &mut Session, id: &str, params: Value) {
    match s.execute(id, &params) {
        Ok(_) => {}
        Err(e) => panic!("{id} {params} unexpectedly failed: {e}"),
    }
}

fn add_line(s: &mut Session, a: [f64; 2], b: [f64; 2]) -> String {
    let r = s.execute("line", &json!({ "points": [a, b] })).unwrap_or_else(|e| panic!("fixture line failed: {e}"));
    r["handles"][0].as_str().unwrap_or_else(|| panic!("line result has no handle: {r}")).to_string()
}

fn add_pline(s: &mut Session, vertices: &[[f64; 2]]) -> String {
    let r = s.execute("pline", &json!({ "vertices": vertices })).unwrap_or_else(|e| panic!("fixture pline failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("pline result has no handle: {r}")).to_string()
}

fn add_rectang(s: &mut Session, p1: [f64; 2], p2: [f64; 2]) -> String {
    let r = s.execute("rectang", &json!({ "p1": p1, "p2": p2 })).unwrap_or_else(|e| panic!("fixture rectang failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("rectang result has no handle: {r}")).to_string()
}

fn add_region(s: &mut Session, h: &str) {
    s.execute("region", &json!({ "handles": [h] })).unwrap_or_else(|e| panic!("fixture region failed: {e}"));
}

/// Group 1: drafting-settings toggles (GRID/SNAP/ORTHO/OSNAP/OTRACK/POLAR/ISOPLANE/DYNMODE/
/// PICKSTYLE) and transparent view commands (MREDO after a real undo). 10 commands.
#[test]
fn drafting_settings_and_view_toggles() {
    {
        let mut s = Session::new();
        assert_ok(&mut s, "grid", json!({ "on": true }));
        assert_ok(&mut s, "snap", json!({ "on": true }));
        assert_ok(&mut s, "ortho", json!({ "on": true }));
        assert_ok(&mut s, "osnap", json!({ "on": true, "modes": ["end", "mid"] }));
        assert_ok(&mut s, "otrack", json!({ "on": true }));
        assert_ok(&mut s, "polar", json!({ "on": true }));
        assert_ok(&mut s, "isoplane", json!({ "plane": "top" }));
        assert_ok(&mut s, "dynmode", json!({ "on": true }));
        assert_ok(&mut s, "pickstyle", json!({ "value": 1 }));
    }
    // MREDO: a real undo must exist before there is anything to redo.
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "u", json!({}));
        assert_ok(&mut s, "mredo", json!({}));
    }
}

/// Group 2: Layer Tools commands the first two batches didn't reach. LAYISO (already covered)
/// seeds the LAYERP/LAYISO snapshot LAYERP/LAYUNISO restore. 12 commands.
#[test]
fn layer_tools_round_two() {
    // LAYOFF / LAYON / LAYTHW: whole-layer visibility, no per-object state to race.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "layoff", json!({ "handles": [h] }));
        assert_ok(&mut s, "layon", json!({}));
        assert_ok(&mut s, "laythw", json!({}));
    }
    // LAYERP / LAYUNISO: LAYISO seeds both the LAYERP and LAYISO snapshots they restore.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "layiso", json!({ "handles": [h] }));
        assert_ok(&mut s, "layerp", json!({}));
        assert_ok(&mut s, "layiso", json!({ "handles": [h] }));
        assert_ok(&mut s, "layuniso", json!({}));
    }
    // LAYDEL: a freshly created, unused layer.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "layer.new", json!({ "name": "SMOKE3LAYDEL" }));
        assert_ok(&mut s, "laydel", json!({ "names": ["SMOKE3LAYDEL"] }));
    }
    // LAYMRG: two freshly created layers, one line on the `from` layer, merged into `to`.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "layer.new", json!({ "name": "SMOKE3FROM" }));
        assert_ok(&mut s, "layer.new", json!({ "name": "SMOKE3TO" }));
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "laymch", json!({ "handles": [h], "layer": "SMOKE3FROM" }));
        assert_ok(&mut s, "laymrg", json!({ "from": ["SMOKE3FROM"], "to": "SMOKE3TO" }));
    }
    // LAYER.SET / LAYER.CURRENT / LAYER.DELETE: a fresh, unused layer's own properties.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "layer.new", json!({ "name": "SMOKE3PROPS" }));
        assert_ok(&mut s, "layer.set", json!({ "name": "SMOKE3PROPS", "color": "red" }));
        assert_ok(&mut s, "layer.current", json!({ "name": "SMOKE3PROPS" }));
        assert_ok(&mut s, "layer.current", json!({ "name": "0" }));
        assert_ok(&mut s, "layer.delete", json!({ "name": "SMOKE3PROPS" }));
    }
    // LAYERSTATE.SAVE / LAYERSTATE.RESTORE: a named snapshot of the current layer table.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "layerstate.save", json!({ "name": "SMOKE3STATE" }));
        assert_ok(&mut s, "layerstate.restore", json!({ "name": "SMOKE3STATE" }));
    }
}

/// Group 3: Inquiry commands whose JSON form is all-optional (empty object is a valid trivial
/// default) except MASSPROP, which needs a real region. 8 commands.
#[test]
fn inquiry_commands_with_trivial_defaults() {
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "entities", json!({}));
        assert_ok(&mut s, "usage", json!({}));
        assert_ok(&mut s, "shapes", json!({}));
        assert_ok(&mut s, "loops", json!({}));
        assert_ok(&mut s, "count", json!({}));
        assert_ok(&mut s, "countlist", json!({}));
        assert_ok(&mut s, "texts", json!({}));
    }
    {
        let mut s = Session::new();
        let h = add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        add_region(&mut s, &h);
        assert_ok(&mut s, "massprop", json!({ "handles": [h] }));
    }
}

/// Group 4: the ARRAY command family — the one-shot dispatcher (ARRAY) plus its three concrete
/// forms (ARRAYRECT, ARRAYPOLAR, ARRAYPATH) and the associative-array edit lifecycle
/// (ARRAYEDIT/ARRAYCLOSE) on a freshly created rectangular array. 6 commands.
#[test]
fn array_command_family() {
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [1.0, 0.0]);
        assert_ok(&mut s, "array", json!({ "type": "rectangular", "handles": [h], "rows": 2, "cols": 2, "rowSpacing": 2, "colSpacing": 2 }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [1.0, 0.0]);
        assert_ok(&mut s, "arrayrect", json!({ "handles": [h], "rows": 2, "cols": 2, "rowSpacing": 2, "colSpacing": 2, "associative": false }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [1.0, 0.0], [2.0, 0.0]);
        assert_ok(&mut s, "arraypolar", json!({ "handles": [h], "center": [0, 0], "count": 4, "associative": false }));
    }
    {
        let mut s = Session::new();
        let path = add_line(&mut s, [0.0, 0.0], [20.0, 0.0]);
        let h = add_line(&mut s, [-0.5, 1.0], [0.5, 1.0]);
        assert_ok(&mut s, "arraypath", json!({ "handles": [h], "path": path, "count": 4, "associative": false }));
    }
    // ARRAYEDIT / ARRAYCLOSE: an associative rectangular array, resized in place, then closed.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [1.0, 0.0]);
        let r = s
            .execute("arrayrect", &json!({ "handles": [h], "rows": 2, "cols": 2, "rowSpacing": 2, "colSpacing": 2, "associative": true }))
            .unwrap_or_else(|e| panic!("fixture arrayrect failed: {e}"));
        let array_handle = r["handle"].as_str().unwrap_or_else(|| panic!("arrayrect result has no handle: {r}")).to_string();
        assert_ok(&mut s, "arrayedit", json!({ "handle": array_handle, "cols": 3 }));
        // ARRAYCLOSE only ends something: `source` places the source objects for editing first.
        assert_ok(&mut s, "arrayedit", json!({ "handle": array_handle, "source": {} }));
        assert_ok(&mut s, "arrayclose", json!({ "save": true }));
    }
}

/// Group 5: Modify-menu commands needing a real fixture the first two batches didn't build.
/// NCOPY needs a real block reference (not just any entity); the rest need their own real
/// geometry. 7 commands.
#[test]
fn modify_menu_round_two() {
    // PEDIT: close an open 3-vertex polyline.
    {
        let mut s = Session::new();
        let h = add_pline(&mut s, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
        assert_ok(&mut s, "pedit", json!({ "handle": h, "option": "close" }));
    }
    // SPLINEDIT: reverse a fit-point spline's direction.
    {
        let mut s = Session::new();
        let r =
            s.execute("spline", &json!({ "fit": [[0.0, 0.0], [5.0, 5.0], [10.0, 0.0]] })).unwrap_or_else(|e| panic!("fixture spline failed: {e}"));
        let h = r["handle"].as_str().unwrap_or_else(|| panic!("spline result has no handle: {r}")).to_string();
        assert_ok(&mut s, "splinedit", json!({ "handle": h, "option": "reverse" }));
    }
    // MOCORO: move then rotate a fresh line about a given base point, in one call.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "mocoro", json!({ "handles": [h], "base": [0, 0], "ops": [{ "move": [5, 5] }, { "rotate": 45 }] }));
    }
    // ALIGN: a single source/destination point pair moves a fresh line (2D, no scale).
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "align", json!({ "handles": [h], "s1": [0, 0], "d1": [5, 5] }));
    }
    // NCOPY: a real block reference, copying its one nested entity out in place.
    {
        let mut s = Session::new();
        let line_h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        s.execute("block", &json!({ "name": "SMOKE3NCOPY", "base": [0, 0], "handles": [line_h] }))
            .unwrap_or_else(|e| panic!("fixture block failed: {e}"));
        let r = s.execute("insert", &json!({ "name": "SMOKE3NCOPY", "at": [20, 20] })).unwrap_or_else(|e| panic!("fixture insert failed: {e}"));
        let insert_h = r["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {r}")).to_string();
        assert_ok(&mut s, "ncopy", json!({ "handle": insert_h, "delta": [1, 1] }));
    }
    // STRETCH: a window fully containing a fresh line (so the whole line moves, a valid case).
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "stretch", json!({ "window": [[-1, -1], [11, 1]], "delta": [5, 5] }));
    }
    // OVERKILL: two exactly duplicate lines collapse to one.
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "overkill", json!({ "handles": [h1, h2] }));
    }
}

/// Group 6: Draw Order and Bring Annotations to Front, each on its own fresh pair of entities
/// (or a TEXT, for the annotations command). 6 commands.
#[test]
fn draw_order_and_text_to_front() {
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [0.0, 1.0], [10.0, 1.0]);
        assert_ok(&mut s, "draworder", json!({ "handles": [h1], "order": "above", "reference": [h2] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "draworder.front", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "draworder.back", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [0.0, 1.0], [10.0, 1.0]);
        assert_ok(&mut s, "draworder.above", json!({ "handles": [h1], "reference": [h2] }));
    }
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [0.0, 1.0], [10.0, 1.0]);
        assert_ok(&mut s, "draworder.under", json!({ "handles": [h1], "reference": [h2] }));
    }
    {
        let mut s = Session::new();
        s.execute("text", &json!({ "at": [0, 0], "text": "Hi" })).unwrap_or_else(|e| panic!("fixture text failed: {e}"));
        assert_ok(&mut s, "texttofront", json!({ "objects": "text" }));
    }
}

/// Group 7: Format-menu style/variable/cleanup commands with documented trivial defaults.
/// 6 commands.
#[test]
fn style_variable_and_cleanup_commands() {
    {
        let mut s = Session::new();
        assert_ok(&mut s, "dimstyle", json!({ "name": "SmokeDimStyle3" }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "mlstyle", json!({}));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "tablestyle", json!({ "name": "SmokeTableStyle3" }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "setvar", json!({ "name": "PDMODE", "value": 0 }));
        assert_ok(&mut s, "getvar", json!({ "name": "PDMODE" }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "purge", json!({ "type": "zerolength" }));
    }
}
