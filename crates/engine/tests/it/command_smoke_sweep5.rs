//! Fifth-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Same harness and conventions as `command_smoke_sweep.rs`/`command_smoke_sweep2.rs`/
//! `command_smoke_sweep3.rs`/`command_smoke_sweep4.rs`: every command is invoked through
//! [`Session::execute`] with its own documented trivial/minimal params and asserted `Ok`
//! (`Session::execute`'s own `catch_unwind` guard — `crates/engine/src/guard.rs` — means a
//! regression here would surface as an `Err`/state corruption, not a process abort). This file
//! adds commands the first four batches left open:
//!
//! 1. **Draw-menu creation commands the first batch didn't reach** (`draw_menu_creation_remainder`):
//!    POINT, `point.multiple`, POLYGON (centre form), RAY, XLINE (base/through form), DONUT,
//!    ELLIPSE (centre/major/ratio), `ellipse.axis`, `ellipse.arc`, MTEXT, 3DPOLY, HELIX,
//!    `spline.cv`, MLINE — 14 commands.
//! 2. **CIRCLE/ARC point-based variants** (`circle_and_arc_point_variants`): the eight ARC
//!    three-value variants the Draw ▸ Arc submenu offers beyond 3 Points/Continue
//!    (`arc.sce`/`.sca`/`.scl`/`.sea`/`.sed`/`.ser`/`.cse`/`.csa`/`.csl`) and the three CIRCLE
//!    point-based variants (`circle.cd`/`.2p`/`.3p`) — 12 commands.
//! 3. **Text/Dimension style CRUD remainder** (`style_and_dimstyle_crud_remainder`): STYLE's
//!    `style.list`/`.rename`/`.delete`/`.current` and DIMSTYLE's `dimstyle.dimension`
//!    (same JSON form as `dimstyle` under its Dimension-menu id)/`.list`/`.rename`/`.delete`/
//!    `.current`/`.override` — 10 commands.
//! 4. **Layer States Manager remainder** (`layer_states_manager_remainder`): LAYERSTATE's
//!    `layerstate.save`/`.restore`/`.list`/`.delete`/`.rename` — 5 commands.
//! 5. **View-menu zoom/pan/regen remainder** (`view_menu_zoom_pan_regen_remainder`): the ZOOM
//!    submenu entries beyond Extents/Window/Previous (`zoom`, `zoom.in`, `zoom.out`, `zoom.all`,
//!    `zoom.object`), PAN and its four directional shortcuts (`pan`, `pan.left`/`.right`/`.up`/
//!    `.down`), and REGEN/REGENALL/REDRAW — 12 commands.
//!
//! Total: 53 more commands, all driven purely in-memory (no dialogs, no file I/O, no external
//! references) — same exclusion the first four batches already document for OPEN/SAVEAS/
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

/// A dimlinear fixture, returning its handle.
fn add_dimlinear(s: &mut Session) -> String {
    let r = exec(s, "dimlinear", json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, -2] }));
    r["handle"].as_str().unwrap_or_else(|| panic!("dimlinear result has no handle: {r}")).to_string()
}

/// Group 1: Draw-menu creation commands with only trivial point/number parameters, none of
/// which the first batch's "Draw-menu creation commands" group reached. 14 commands.
#[test]
fn draw_menu_creation_remainder() {
    let mut s = Session::new();
    assert_ok(&mut s, "point", json!({ "at": [0, 0] }));
    assert_ok(&mut s, "point.multiple", json!({ "points": [[1, 0], [2, 0]] }));
    assert_ok(&mut s, "polygon", json!({ "sides": 5, "center": [0, 0], "radius": 3.0 }));
    assert_ok(&mut s, "ray", json!({ "base": [0, 0], "through": [10, 0] }));
    assert_ok(&mut s, "xline", json!({ "base": [0, 0], "through": [10, 0] }));
    assert_ok(&mut s, "donut", json!({ "center": [0, 0], "inside": 0.5, "outside": 1.0 }));
    assert_ok(&mut s, "ellipse", json!({ "center": [0, 0], "major": [5, 0], "ratio": 0.5 }));
    assert_ok(&mut s, "ellipse.axis", json!({ "p1": [0, 0], "p2": [5, 0], "distance": 2.0 }));
    assert_ok(&mut s, "ellipse.arc", json!({ "center": [0, 0], "major": [5, 0], "ratio": 0.5, "start": 0, "end": 180 }));
    assert_ok(&mut s, "mtext", json!({ "at": [0, 0], "text": "Hello" }));
    assert_ok(&mut s, "3dpoly", json!({ "points": [[0, 0, 0], [5, 0, 1], [5, 5, 2]] }));
    assert_ok(&mut s, "helix", json!({ "center": [0, 0], "baseRadius": 2.0, "topRadius": 1.0, "height": 5.0, "turns": 3.0 }));
    assert_ok(&mut s, "spline.cv", json!({ "control": [[0, 0], [2, 3], [5, 0], [7, 3]] }));
    assert_ok(&mut s, "mline", json!({ "points": [[0, 0], [10, 0], [10, 10]] }));
}

/// Group 2: the ARC three-value variants beyond 3 Points/Continue, and the CIRCLE point-based
/// variants beyond Center,Radius/TTR/TTT (already covered). 12 commands.
#[test]
fn circle_and_arc_point_variants() {
    let mut s = Session::new();
    assert_ok(&mut s, "arc.sce", json!({ "start": [0, 0], "center": [5, 0], "end": [5, 5] }));
    assert_ok(&mut s, "arc.sca", json!({ "start": [0, 0], "center": [5, 0], "angle": 90 }));
    assert_ok(&mut s, "arc.scl", json!({ "start": [0, 0], "center": [5, 0], "length": 5 }));
    assert_ok(&mut s, "arc.sea", json!({ "start": [0, 0], "end": [10, 0], "angle": 90 }));
    assert_ok(&mut s, "arc.sed", json!({ "start": [0, 0], "end": [10, 0], "direction": 45 }));
    assert_ok(&mut s, "arc.ser", json!({ "start": [0, 0], "end": [10, 0], "radius": 10 }));
    assert_ok(&mut s, "arc.cse", json!({ "center": [5, 0], "start": [0, 0], "end": [5, 5] }));
    assert_ok(&mut s, "arc.csa", json!({ "center": [5, 0], "start": [0, 0], "angle": 90 }));
    assert_ok(&mut s, "arc.csl", json!({ "center": [5, 0], "start": [0, 0], "length": 5 }));
    assert_ok(&mut s, "circle.cd", json!({ "center": [0, 0], "diameter": 10 }));
    assert_ok(&mut s, "circle.2p", json!({ "p1": [0, 0], "p2": [10, 0] }));
    assert_ok(&mut s, "circle.3p", json!({ "p1": [0, 0], "p2": [10, 0], "p3": [5, 5] }));
}

/// Group 3: STYLE and DIMSTYLE CRUD commands beyond the first batch's trivial `style`/`dimstyle`
/// create-or-update. Each works on a style freshly created/renamed within its own session; none
/// touch the built-in Standard style (refused everywhere). 10 commands.
#[test]
fn style_and_dimstyle_crud_remainder() {
    {
        let mut s = Session::new();
        exec(&mut s, "style", json!({ "name": "Smoke5Style" }));
        assert_ok(&mut s, "style.list", json!({}));
        assert_ok(&mut s, "style.current", json!({ "name": "Smoke5Style" }));
        assert_ok(&mut s, "style.rename", json!({ "from": "Smoke5Style", "to": "Smoke5Style2" }));
        assert_ok(&mut s, "style.current", json!({ "name": "Standard" }));
        assert_ok(&mut s, "style.delete", json!({ "name": "Smoke5Style2" }));
    }
    {
        let mut s = Session::new();
        exec(&mut s, "dimstyle", json!({ "name": "Smoke5DimStyle", "current": false }));
        assert_ok(&mut s, "dimstyle.dimension", json!({ "name": "Smoke5DimStyle", "current": false }));
        assert_ok(&mut s, "dimstyle.list", json!({ "name": "Smoke5DimStyle" }));
        assert_ok(&mut s, "dimstyle.rename", json!({ "from": "Smoke5DimStyle", "to": "Smoke5DimStyle2" }));
        assert_ok(&mut s, "dimstyle.delete", json!({ "name": "Smoke5DimStyle2" }));
    }
    {
        let mut s = Session::new();
        exec(&mut s, "dimstyle", json!({ "name": "Smoke5DimStyleCur" }));
        assert_ok(&mut s, "dimstyle.current", json!({ "name": "Standard" }));
    }
    {
        let mut s = Session::new();
        let h = add_dimlinear(&mut s);
        assert_ok(&mut s, "dimstyle.override", json!({ "handles": [h], "textHeight": 0.5 }));
    }
}

/// Group 4: the Layer States Manager (save/restore/list/delete/rename), each on a fresh
/// named state the test itself creates. 5 commands.
#[test]
fn layer_states_manager_remainder() {
    let mut s = Session::new();
    add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "layerstate.save", json!({ "name": "Smoke5State" }));
    assert_ok(&mut s, "layerstate.list", json!({}));
    assert_ok(&mut s, "layerstate.restore", json!({ "name": "Smoke5State" }));
    assert_ok(&mut s, "layerstate.rename", json!({ "from": "Smoke5State", "to": "Smoke5State2" }));
    assert_ok(&mut s, "layerstate.delete", json!({ "name": "Smoke5State2" }));
}

/// Group 5: the View ▸ Zoom entries and View ▸ Pan entries the first four batches didn't reach
/// (ZOOM Extents/Window/Previous and the tiled-viewport commands are already covered), plus
/// REGEN/REGENALL/REDRAW. 12 commands.
#[test]
fn view_menu_zoom_pan_regen_remainder() {
    let mut s = Session::new();
    add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
    assert_ok(&mut s, "zoom", json!({ "mode": "extents" }));
    assert_ok(&mut s, "zoom.in", json!({}));
    assert_ok(&mut s, "zoom.out", json!({}));
    assert_ok(&mut s, "zoom.all", json!({}));
    let h = add_line(&mut s, [20.0, 20.0], [30.0, 20.0]);
    assert_ok(&mut s, "zoom.object", json!({ "handles": [h] }));
    assert_ok(&mut s, "pan", json!({ "delta": [5, 5] }));
    assert_ok(&mut s, "pan.left", json!({}));
    assert_ok(&mut s, "pan.right", json!({}));
    assert_ok(&mut s, "pan.up", json!({}));
    assert_ok(&mut s, "pan.down", json!({}));
    assert_ok(&mut s, "regen", json!({}));
    assert_ok(&mut s, "regenall", json!({}));
    assert_ok(&mut s, "redraw", json!({}));
}
