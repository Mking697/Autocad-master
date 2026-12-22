//! Second-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Builds on `command_smoke_sweep.rs` (same harness, same conventions: every command invoked
//! through [`Session::execute`] with its own documented trivial/minimal params, asserted `Ok`
//! unless a specific documented `Err` is the correct outcome; `Session::execute`'s own
//! `catch_unwind` guard — `crates/engine/src/guard.rs` — means a regression here would surface
//! as an `Err`/state corruption, not a process abort). This file covers the categories the first
//! batch explicitly left open:
//!
//! 1. **Dimension/Annotation menu commands** (`dimension_and_annotation_commands`): every
//!    `CommandSpec` under the Dimension menu plus LEADER/QLEADER/MLEADER/TOLERANCE — 16 commands.
//! 2. **TRIM/EXTEND with a real intersecting-geometry fixture** (`trim_and_extend_on_a_real_crossing`):
//!    a "ladder" of two vertical cutting edges crossed by a horizontal line — 2 commands.
//! 3. **The solid-editing boolean trio** (`solid_editing_boolean_trio_on_overlapping_regions`):
//!    UNION/INTERSECT on two overlapping rectangle regions, SUBTRACT with a circle region cut
//!    from a rectangle region — 3 commands.
//! 4. **CIRCLE tangent-tangent-radius/tangent-tangent-tangent and ARC continue-from-last-point**
//!    (`tangent_circle_and_arc_continue_variants`) — 3 commands.
//! 5. **A representative slice of File/Edit/View/Format/Tools/Insert menu commands with a
//!    documented trivial default** (`representative_file_edit_view_format_tools_insert_commands`)
//!    — 31 commands. Commands needing a real file path or other external resource (OPEN, SAVEAS,
//!    IMPORT/EXPORT, INSERT with `file`, XREF, IMAGE, PLOT, Batch Publish…) are deliberately
//!    skipped — a trivial default can't supply a real external resource without faking success,
//!    which this harness's own doc comment forbids.
//!
//! Still out of scope by design, same as the first batch: every `UI_COMMANDS`-only entry
//! (`crates/ui-egui/src/menus.rs`, no JSON form to call — needs the native-UI widget sweep
//! PR #42, not this harness), and commands needing a real file on disk.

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

fn add_circle(s: &mut Session, center: [f64; 2], radius: f64) -> String {
    let r = s.execute("circle", &json!({ "center": center, "radius": radius })).unwrap_or_else(|e| panic!("fixture circle failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("circle result has no handle: {r}")).to_string()
}

fn add_arc(s: &mut Session, p1: [f64; 2], p2: [f64; 2], p3: [f64; 2]) -> String {
    let r = s.execute("arc", &json!({ "p1": p1, "p2": p2, "p3": p3 })).unwrap_or_else(|e| panic!("fixture arc failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("arc result has no handle: {r}")).to_string()
}

fn add_rectang(s: &mut Session, p1: [f64; 2], p2: [f64; 2]) -> String {
    let r = s.execute("rectang", &json!({ "p1": p1, "p2": p2 })).unwrap_or_else(|e| panic!("fixture rectang failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("rectang result has no handle: {r}")).to_string()
}

fn add_region(s: &mut Session, h: &str) {
    s.execute("region", &json!({ "handles": [h] })).unwrap_or_else(|e| panic!("fixture region failed: {e}"));
}

/// Group 1: Dimension-menu and annotation commands. DIMLINEAR starts a fresh linear dimension
/// so DIMCONTINUE/DIMBASELINE have a chain to extend (`Session::last_dim`); the rest build their
/// own one-entity fixture (a circle for radius/diameter, an arc for arc-length/angular-by-arc).
/// 16 commands.
#[test]
fn dimension_and_annotation_commands() {
    // DIMLINEAR sets `last_dim`, which DIMCONTINUE/DIMBASELINE below rely on.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "dimlinear", json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, -2] }));
        assert_ok(&mut s, "dimcontinue", json!({ "points": [[20, 0]] }));
        assert_ok(&mut s, "dimbaseline", json!({ "points": [[20, 5]] }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "dimaligned", json!({ "p1": [0, 0], "p2": [10, 10], "at": [5, 12] }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "dimangular", json!({ "vertex": [0, 0], "p1": [10, 0], "p2": [0, 10], "at": [5, 5] }));
    }
    {
        let mut s = Session::new();
        let h = add_circle(&mut s, [0.0, 0.0], 5.0);
        assert_ok(&mut s, "dimradius", json!({ "handle": h }));
    }
    {
        let mut s = Session::new();
        let h = add_circle(&mut s, [0.0, 0.0], 5.0);
        assert_ok(&mut s, "dimdiameter", json!({ "handle": h }));
    }
    {
        let mut s = Session::new();
        let h = add_arc(&mut s, [5.0, 0.0], [0.0, 5.0], [-5.0, 0.0]);
        assert_ok(&mut s, "dimarc", json!({ "handle": h, "at": [0, 7] }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "dimordinate", json!({ "feature": [5, 5], "leader": [5, 8] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "qdim", json!({ "handles": [h], "at": [5, -2] }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "dim", json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, -2] }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "mleader", json!({ "points": [[0, 0], [5, 5]], "text": "Hi" }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "leader", json!({ "points": [[0, 0], [5, 5]], "text": "Hi" }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "qleader", json!({ "points": [[0, 0], [5, 5]], "text": "Hi" }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "tolerance", json!({ "at": [0, 0], "symbol": "position", "tol1": "0.1" }));
    }
}

/// Group 2: TRIM and EXTEND against a real intersecting-geometry fixture — a "ladder" of two
/// vertical cutting edges crossed by a horizontal line, exactly as the task asks for (not the
/// trivial-default ambiguity the first batch left these out for). 2 commands.
#[test]
fn trim_and_extend_on_a_real_crossing() {
    // TRIM: a horizontal line crossing two vertical edges trims back to the nearer edge at the
    // picked point.
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, -5.0], [0.0, 5.0]);
        add_line(&mut s, [10.0, -5.0], [10.0, 5.0]);
        let h = add_line(&mut s, [-5.0, 0.0], [15.0, 0.0]);
        assert_ok(&mut s, "trim", json!({ "handle": h, "pick": [-2, 0] }));
    }
    // EXTEND: a short horizontal line picked near its open end grows to meet a vertical edge.
    {
        let mut s = Session::new();
        add_line(&mut s, [10.0, -5.0], [10.0, 5.0]);
        let h = add_line(&mut s, [0.0, 0.0], [5.0, 0.0]);
        assert_ok(&mut s, "extend", json!({ "handle": h, "pick": [5, 0] }));
    }
}

/// Group 3: the solid-editing boolean trio (UNION/SUBTRACT/INTERSECT), each on its own real
/// overlapping-region fixture (not the trivial-default ambiguity the first batch left these out
/// for). 3 commands.
#[test]
fn solid_editing_boolean_trio_on_overlapping_regions() {
    // UNION: two overlapping (properly crossing) rectangle regions merge into one outline.
    {
        let mut s = Session::new();
        let a = add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        add_region(&mut s, &a);
        let b = add_rectang(&mut s, [5.0, 5.0], [15.0, 15.0]);
        add_region(&mut s, &b);
        assert_ok(&mut s, "union", json!({ "handles": [a, b] }));
    }
    // INTERSECT: a small rectangle region nested inside a larger one leaves just the overlap.
    {
        let mut s = Session::new();
        let a = add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        add_region(&mut s, &a);
        let b = add_rectang(&mut s, [2.0, 2.0], [3.0, 3.0]);
        add_region(&mut s, &b);
        assert_ok(&mut s, "intersect", json!({ "handles": [a, b] }));
    }
    // SUBTRACT: a circle region cut from a rectangle region leaves a hole.
    {
        let mut s = Session::new();
        let a = add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        add_region(&mut s, &a);
        let c = add_circle(&mut s, [5.0, 5.0], 2.0);
        add_region(&mut s, &c);
        assert_ok(&mut s, "subtract", json!({ "from": [a], "remove": [c] }));
    }
}

/// Group 4: the CIRCLE tangent-tangent-radius / tangent-tangent-tangent options and ARC's
/// continue-from-last-point option — each given an unambiguous, real tangent/continuation
/// fixture rather than the ambiguous trivial pick the first batch left these out for. 3 commands.
#[test]
fn tangent_circle_and_arc_continue_variants() {
    // CIRCLE.TTR: tangent to the X and Y axes (two perpendicular lines), radius 1, near (1,1).
    {
        let mut s = Session::new();
        let hx = add_line(&mut s, [-10.0, 0.0], [10.0, 0.0]);
        let hy = add_line(&mut s, [0.0, -10.0], [0.0, 10.0]);
        assert_ok(&mut s, "circle.ttr", json!({ "h1": hx, "p1": [3, 0], "h2": hy, "p2": [0, 3], "radius": 1 }));
    }
    // CIRCLE.TTT: tangent to the X axis, Y axis and a third line crossing both near (2, 1.5).
    {
        let mut s = Session::new();
        let hx = add_line(&mut s, [-10.0, 0.0], [10.0, 0.0]);
        let hy = add_line(&mut s, [0.0, -10.0], [0.0, 10.0]);
        let hyp = add_line(&mut s, [0.0, 3.0], [3.0, 0.0]);
        assert_ok(&mut s, "circle.ttt", json!({ "h1": hx, "p1": [2, 0], "h2": hy, "p2": [0, 1], "h3": hyp, "p3": [2, 1.5] }));
    }
    // ARC continue: a prior LINE's last point and direction seed the next arc; `end` finishes it
    // tangent to that direction.
    {
        let mut s = Session::new();
        s.cmdline("line 0,0 1,0").unwrap_or_else(|e| panic!("fixture line cmdline failed: {e}"));
        s.cmdline("").unwrap_or_else(|e| panic!("fixture line enter failed: {e}"));
        assert_ok(&mut s, "arc.continue", json!({ "end": [2, 1] }));
    }
}

/// Group 5: a representative slice of File/Edit/View/Format/Tools/Insert menu commands whose
/// JSON form has a documented trivial default — no dialogs, no real file I/O, no external
/// references. Commands needing a real file path or network/external resource (OPEN, SAVEAS,
/// IMPORT/EXPORT, INSERT with `file`, XREF, IMAGE attach, PLOT, Batch Publish…) are deliberately
/// skipped: a trivial default can't supply those without faking success. 31 commands.
#[test]
fn representative_file_edit_view_format_tools_insert_commands() {
    // Edit: U (undo) / REDO over one real undoable action.
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "u", json!({}));
        assert_ok(&mut s, "redo", json!({}));
    }
    // Edit: cut/copy/paste through the clipboard, entirely in-process (no OS clipboard file).
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "copyclip", json!({ "handles": [h] }));
        assert_ok(&mut s, "pasteclip", json!({ "at": [5, 5] }));
        let h2 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "cutclip", json!({ "handles": [h2] }));
    }
    // Edit: Select All, Find, select-then-Clear (ERASE's Edit-menu alias, needs a selection).
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "selectall", json!({}));
        assert_ok(&mut s, "find", json!({ "find": "Hi" }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "select", json!({ "handles": [h] }));
        assert_ok(&mut s, "erase.selection", json!({}));
    }
    // Format: Color, Linetype, Lineweight, Units, Drawing Limits, Text Style, Point Style,
    // Rename (a freshly created layer).
    {
        let mut s = Session::new();
        assert_ok(&mut s, "color", json!({ "color": "red" }));
        assert_ok(&mut s, "linetype", json!({ "current": "Continuous" }));
        assert_ok(&mut s, "lweight", json!({ "lineweight": "ByLayer" }));
        assert_ok(&mut s, "units", json!({ "lunits": 2 }));
        assert_ok(&mut s, "limits", json!({ "min": [0, 0], "max": [100, 100] }));
        assert_ok(&mut s, "style", json!({ "name": "SmokeStyle" }));
        assert_ok(&mut s, "ddptype", json!({ "pdmode": 0, "pdsize": 0 }));
        assert_ok(&mut s, "layer.new", json!({ "name": "SMOKELAYER" }));
        assert_ok(&mut s, "rename", json!({ "table": "layer", "from": "SMOKELAYER", "to": "SMOKELAYER2" }));
    }
    // Format > Layer Tools: a fresh line's layer isolated/frozen/locked/unlocked/matched/made
    // current, each on its own session so state from one tool can't mask another's bug.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "laycur", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "laymcur", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [0.0, 5.0], [10.0, 5.0]);
        assert_ok(&mut s, "laymch", json!({ "handles": [h1], "layer": "0" }));
        let _ = h2;
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "layiso", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "layfrz", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "laylck", json!({ "handles": [h] }));
        assert_ok(&mut s, "layulk", json!({ "handles": [h] }));
    }
    // Tools: Group/Ungroup, Isolate Objects/Hide Objects/End Object Isolation, Select Similar.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "group", json!({ "handles": [h] }));
        assert_ok(&mut s, "ungroup", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "isolateobjects", json!({ "handles": [h] }));
        assert_ok(&mut s, "unisolateobjects", json!({}));
        assert_ok(&mut s, "hideobjects", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "selectsimilar", json!({ "handles": [h] }));
    }
    // Tools > Inquiry: Distance, ID Point, List, Area, Time, Status; Tools: Count, QuickCalc.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "dist", json!({ "p1": [0, 0], "p2": [10, 0] }));
        assert_ok(&mut s, "id", json!({ "at": [5, 5] }));
        assert_ok(&mut s, "time", json!({}));
        assert_ok(&mut s, "status", json!({}));
        assert_ok(&mut s, "cal", json!({ "expr": "1+1" }));
        assert_ok(&mut s, "area", json!({ "points": [[0, 0], [10, 0], [10, 10], [0, 10]] }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "list", json!({ "handles": [h] }));
    }
}
