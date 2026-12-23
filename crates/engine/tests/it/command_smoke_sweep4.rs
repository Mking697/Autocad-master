//! Fourth-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Same harness and conventions as `command_smoke_sweep.rs`/`command_smoke_sweep2.rs`/
//! `command_smoke_sweep3.rs`: every command is invoked through [`Session::execute`] with its own
//! documented trivial/minimal params and asserted `Ok` (`Session::execute`'s own `catch_unwind`
//! guard — `crates/engine/src/guard.rs` — means a regression here would surface as an
//! `Err`/state corruption, not a process abort). This file adds commands the first three batches
//! left open:
//!
//! 1. **Drawing Utilities and Inquiry remainder** (`utilities_and_inquiry_remainder`): AUDIT,
//!    MEASUREGEOM, RADIUS (`radius.measure`), ANGLE (`angle.measure`), VOLUME (`volume.measure`),
//!    COUNTTABLE — 6 commands.
//! 2. **Attribute display and named-view commands** (`attdisp_and_named_views`): ATTDISP plus its
//!    three View-menu shortcuts (`attdisp.normal`/`.on`/`.off`), `view.set`, `view.get` — 6 commands.
//! 3. **View-menu zoom/viewport remainder** (`view_menu_remainder`): `zoom.extents`,
//!    `zoom.window`, `zoom.previous`, `-vports`, `vports.activate` — 5 commands.
//! 4. **Insert-menu block lifecycle commands** (`block_lifecycle_commands`): BEDIT/BSAVE/BCLOSE
//!    (a fresh block's edit session), BSAVEAS (a second session saved under a new name),
//!    BATTMAN, ATTSYNC, BURST, BLOCKREPLACE — 8 commands.
//! 5. **Dimension/Multileader-menu remainder** (`dimension_and_multileader_remainder`): DIMBREAK,
//!    DIMSPACE, DIMJOGLINE, DIMINSPECT, DIMEDIT, DIMOVERRIDE, DIMDISASSOCIATE, MLEADERALIGN,
//!    MLEADERCOLLECT, MLEADERSTYLE — 10 commands.
//! 6. **Modify-menu remainder** (`modify_menu_remainder_two`): GROUPEDIT, HATCHEDIT, HATCHTOBACK,
//!    SCALELISTEDIT, `matchprop.settings`, `properties.set` — 6 commands.
//! 7. **Draw-menu and Express Tools remainder** (`draw_and_express_tools_remainder`): MPOLYGON,
//!    MPOLYGONEDIT, SUPERHATCH, GRADIENT, BLEND, BREAKLINE, TXT2MTXT, `txt2mtxt.settings` —
//!    8 commands.
//! 8. **Layout-menu lifecycle** (`layout_menu_lifecycle`): `layout.new`, `layout.set`,
//!    `layout.list`, `layout.rename`, `layout.delete` — 5 commands.
//!
//! Total: 54 more commands, all driven purely in-memory (no dialogs, no file I/O, no external
//! references) — same exclusion the first three batches already document for OPEN/SAVEAS/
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

fn add_circle(s: &mut Session, center: [f64; 2], radius: f64) -> String {
    let r = exec(s, "circle", json!({ "center": center, "radius": radius }));
    r["handle"].as_str().unwrap_or_else(|| panic!("circle result has no handle: {r}")).to_string()
}

/// A block named `name` built from a fresh line, and one reference to it at `at`.
fn add_block_and_insert(s: &mut Session, name: &str, at: [f64; 2]) -> (String, String) {
    let h = add_line(s, [0.0, 0.0], [1.0, 0.0]);
    exec(s, "block", json!({ "name": name, "base": [0, 0], "handles": [h] }));
    let r = exec(s, "insert", json!({ "name": name, "at": at }));
    (name.to_string(), r["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {r}")).to_string())
}

/// A dimlinear fixture, returning its handle.
fn add_dimlinear(s: &mut Session) -> String {
    let r = exec(s, "dimlinear", json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, -2] }));
    r["handle"].as_str().unwrap_or_else(|| panic!("dimlinear result has no handle: {r}")).to_string()
}

/// Group 1: Drawing Utilities (AUDIT) and the Inquiry commands the first three batches left open.
/// COUNTTABLE needs at least one block reference in scope. 6 commands.
#[test]
fn utilities_and_inquiry_remainder() {
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "audit", json!({}));
        assert_ok(&mut s, "audit", json!({ "fix": true }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "measuregeom", json!({ "mode": "distance", "p1": [0, 0], "p2": [10, 0] }));
    }
    {
        let mut s = Session::new();
        let h = add_circle(&mut s, [0.0, 0.0], 5.0);
        assert_ok(&mut s, "radius.measure", json!({ "handle": h }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "angle.measure", json!({ "vertex": [0, 0], "p1": [10, 0], "p2": [0, 10] }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "volume.measure", json!({ "points": [[0, 0], [10, 0], [10, 10], [0, 10]], "height": 5 }));
    }
    {
        let mut s = Session::new();
        add_block_and_insert(&mut s, "SMOKE4COUNT", [0.0, 0.0]);
        assert_ok(&mut s, "counttable", json!({ "at": [20, 20] }));
    }
}

/// Group 2: ATTDISP plus its three View-menu shortcuts, and the named-view set/get pair. 6 commands.
#[test]
fn attdisp_and_named_views() {
    {
        let mut s = Session::new();
        assert_ok(&mut s, "attdisp", json!({ "mode": "normal" }));
        assert_ok(&mut s, "attdisp.normal", json!({}));
        assert_ok(&mut s, "attdisp.on", json!({}));
        assert_ok(&mut s, "attdisp.off", json!({}));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "view.set", json!({ "center": [5, 5], "height": 20 }));
        assert_ok(&mut s, "view.get", json!({}));
    }
}

/// Group 3: View-menu zoom and tiled-viewport commands the first three batches didn't reach. 5
/// commands.
#[test]
fn view_menu_remainder() {
    {
        let mut s = Session::new();
        add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "zoom.extents", json!({}));
        assert_ok(&mut s, "zoom.window", json!({ "p1": [0, 0], "p2": [10, 10] }));
        assert_ok(&mut s, "zoom.previous", json!({}));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "-vports", json!({ "option": "2", "arrangement": "horizontal" }));
        assert_ok(&mut s, "vports.activate", json!({ "index": 1 }));
    }
}

/// Group 4: the Block Editor lifecycle (BEDIT/BSAVE/BCLOSE, and BSAVEAS in its own session),
/// BATTMAN, ATTSYNC, BURST (an attributed block reference exploded to text) and BLOCKREPLACE (two
/// independent blocks, one replacing the other). 8 commands.
#[test]
fn block_lifecycle_commands() {
    // BEDIT (create a new block) / BSAVE / BCLOSE.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "bedit", json!({ "name": "SMOKE4BEDIT", "create": true }));
        assert_ok(&mut s, "bsave", json!({}));
        assert_ok(&mut s, "bclose", json!({ "save": true }));
    }
    // BSAVEAS: a second, independent Block Editor session saved under a new name.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "bedit", json!({ "name": "SMOKE4BSAVEAS1", "create": true }));
        assert_ok(&mut s, "bsaveas", json!({ "name": "SMOKE4BSAVEAS2" }));
        assert_ok(&mut s, "bclose", json!({ "save": true }));
    }
    // BATTMAN: a block with one attribute definition, listed.
    {
        let mut s = Session::new();
        let r = exec(&mut s, "attdef", json!({ "tag": "name", "prompt": "Name", "default": "John", "at": [0, 0], "height": 0.2 }));
        let h = r["handle"].as_str().unwrap_or_else(|| panic!("attdef result has no handle: {r}")).to_string();
        exec(&mut s, "block", json!({ "name": "SMOKE4BATTMAN", "base": [0, 0], "handles": [h] }));
        assert_ok(&mut s, "battman", json!({ "name": "SMOKE4BATTMAN", "action": "list" }));
    }
    // ATTSYNC: the same shape of fixture, synchronized by block name alone.
    {
        let mut s = Session::new();
        let r = exec(&mut s, "attdef", json!({ "tag": "name", "prompt": "Name", "default": "John", "at": [0, 0], "height": 0.2 }));
        let h = r["handle"].as_str().unwrap_or_else(|| panic!("attdef result has no handle: {r}")).to_string();
        exec(&mut s, "block", json!({ "name": "SMOKE4ATTSYNC", "base": [0, 0], "handles": [h] }));
        assert_ok(&mut s, "attsync", json!({ "name": "SMOKE4ATTSYNC" }));
    }
    // BURST: a reference of a block with an attribute, exploded to text.
    {
        let mut s = Session::new();
        let r = exec(&mut s, "attdef", json!({ "tag": "name", "prompt": "Name", "default": "John", "at": [0, 0], "height": 0.2 }));
        let h = r["handle"].as_str().unwrap_or_else(|| panic!("attdef result has no handle: {r}")).to_string();
        exec(&mut s, "block", json!({ "name": "SMOKE4BURST", "base": [0, 0], "handles": [h] }));
        let ins = exec(&mut s, "insert", json!({ "name": "SMOKE4BURST", "at": [20, 20] }));
        let insert_h = ins["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {ins}")).to_string();
        assert_ok(&mut s, "burst", json!({ "handles": [insert_h] }));
    }
    // BLOCKREPLACE: two independent blocks, one replacing the other's references.
    {
        let mut s = Session::new();
        add_block_and_insert(&mut s, "SMOKE4REPLACEOLD", [0.0, 0.0]);
        let h2 = add_line(&mut s, [5.0, 5.0], [6.0, 5.0]);
        exec(&mut s, "block", json!({ "name": "SMOKE4REPLACENEW", "base": [0, 0], "handles": [h2] }));
        assert_ok(&mut s, "blockreplace", json!({ "block": "SMOKE4REPLACEOLD", "with": "SMOKE4REPLACENEW" }));
    }
}

/// Group 5: Dimension-menu and Multileader-menu commands the first three batches didn't reach,
/// each given a real dimension or multileader fixture (empty selections are not exercised here).
/// 10 commands.
#[test]
fn dimension_and_multileader_remainder() {
    {
        let mut s = Session::new();
        let h = add_dimlinear(&mut s);
        assert_ok(&mut s, "dimbreak", json!({ "handles": [h], "mode": "auto" }));
    }
    {
        let mut s = Session::new();
        let base = add_dimlinear(&mut s);
        let r = exec(&mut s, "dimlinear", json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, 4] }));
        let other = r["handle"].as_str().unwrap_or_else(|| panic!("dimlinear result has no handle: {r}")).to_string();
        assert_ok(&mut s, "dimspace", json!({ "base": base, "handles": [other] }));
    }
    {
        let mut s = Session::new();
        let h = add_dimlinear(&mut s);
        assert_ok(&mut s, "dimjogline", json!({ "handle": h }));
    }
    {
        let mut s = Session::new();
        let h = add_dimlinear(&mut s);
        assert_ok(&mut s, "diminspect", json!({ "handles": [h], "shape": "round", "label": "Smoke" }));
    }
    {
        let mut s = Session::new();
        let h = add_dimlinear(&mut s);
        assert_ok(&mut s, "dimedit", json!({ "handles": [h], "mode": "home" }));
    }
    {
        let mut s = Session::new();
        let h = add_dimlinear(&mut s);
        assert_ok(&mut s, "dimoverride", json!({ "handles": [h], "text": "OVR" }));
    }
    {
        let mut s = Session::new();
        let h = add_dimlinear(&mut s);
        assert_ok(&mut s, "dimdisassociate", json!({ "handles": [h] }));
    }
    {
        let mut s = Session::new();
        let r1 = exec(&mut s, "mleader", json!({ "points": [[0, 0], [5, 5]], "text": "A" }));
        let h1 = r1["handle"].as_str().unwrap_or_else(|| panic!("mleader result has no handle: {r1}")).to_string();
        let r2 = exec(&mut s, "mleader", json!({ "points": [[0, 10], [5, 15]], "text": "B" }));
        let h2 = r2["handle"].as_str().unwrap_or_else(|| panic!("mleader result has no handle: {r2}")).to_string();
        assert_ok(&mut s, "mleaderalign", json!({ "handles": [h2], "to": h1, "option": "current", "direction": [[0, 0], [10, 0]] }));
    }
    {
        let mut s = Session::new();
        let (block_name, _) = add_block_and_insert(&mut s, "SMOKE4MLBLOCK", [50.0, 50.0]);
        let r1 = exec(&mut s, "mleader", json!({ "points": [[0, 0], [5, 5]], "block": block_name }));
        let h1 = r1["handle"].as_str().unwrap_or_else(|| panic!("mleader result has no handle: {r1}")).to_string();
        let r2 = exec(&mut s, "mleader", json!({ "points": [[0, 10], [5, 15]], "block": block_name }));
        let h2 = r2["handle"].as_str().unwrap_or_else(|| panic!("mleader result has no handle: {r2}")).to_string();
        assert_ok(&mut s, "mleadercollect", json!({ "handles": [h1, h2], "at": [30, 30] }));
    }
    {
        let mut s = Session::new();
        assert_ok(&mut s, "mleaderstyle", json!({ "name": "SmokeMLeaderStyle4" }));
    }
}

/// Group 6: Modify-menu commands needing a real fixture the first three batches left open.
/// 6 commands.
#[test]
fn modify_menu_remainder_two() {
    // GROUPEDIT: a freshly created group, renamed.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let r = exec(&mut s, "group", json!({ "name": "SMOKE4GROUP", "handles": [h] }));
        let name = r["name"].as_str().unwrap_or_else(|| panic!("group result has no name: {r}")).to_string();
        assert_ok(&mut s, "groupedit", json!({ "name": name, "rename": "SMOKE4GROUP2" }));
    }
    // HATCHEDIT / HATCHTOBACK: a real hatch fixture, same boundary-trace pattern as HATCH.
    {
        let mut s = Session::new();
        add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        let r = exec(&mut s, "hatch", json!({ "points": [[5, 5]] }));
        let h = r["handle"].as_str().unwrap_or_else(|| panic!("hatch result has no handle: {r}")).to_string();
        assert_ok(&mut s, "hatchedit", json!({ "handles": [h], "scale": 2.0 }));
        assert_ok(&mut s, "hatchtoback", json!({}));
    }
    // SCALELISTEDIT: list-only call (no parameters changes nothing).
    {
        let mut s = Session::new();
        assert_ok(&mut s, "scalelistedit", json!({}));
    }
    // matchprop.settings: a partial update of its session-only settings.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "matchprop.settings", json!({ "properties": { "color": true, "layer": false } }));
    }
    // properties.set: a real line's layer and color.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "properties.set", json!({ "handles": [h], "color": "red" }));
    }
}

/// Group 7: Draw-menu construction commands and Express Tools commands the first three batches
/// didn't reach. SUPERHATCH needs a block/xref reference with a closed boundary inside; BLEND
/// needs two open curves and the endpoints to join. 8 commands.
#[test]
fn draw_and_express_tools_remainder() {
    // MPOLYGON / MPOLYGONEDIT: same internal-point boundary trace as HATCH, but its own entity kind.
    {
        let mut s = Session::new();
        add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        let r = exec(&mut s, "mpolygon", json!({ "points": [[5, 5]] }));
        let h = r["handle"].as_str().unwrap_or_else(|| panic!("mpolygon result has no handle: {r}")).to_string();
        assert_ok(&mut s, "mpolygonedit", json!({ "handles": [h], "scale": 2.0 }));
    }
    // SUPERHATCH: a block reference whose own geometry (a closed rectangle) becomes the boundary.
    {
        let mut s = Session::new();
        let rect_h = add_rectang(&mut s, [0.0, 0.0], [5.0, 5.0]);
        exec(&mut s, "block", json!({ "name": "SMOKE4SUPERHATCH", "base": [0, 0], "handles": [rect_h] }));
        let ins = exec(&mut s, "insert", json!({ "name": "SMOKE4SUPERHATCH", "at": [20, 20] }));
        let insert_h = ins["handle"].as_str().unwrap_or_else(|| panic!("insert result has no handle: {ins}")).to_string();
        assert_ok(&mut s, "superhatch", json!({ "handle": insert_h }));
    }
    // GRADIENT: same internal-point boundary trace as HATCH.
    {
        let mut s = Session::new();
        add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        assert_ok(&mut s, "gradient", json!({ "points": [[5, 5]], "name": "LINEAR" }));
    }
    // BLEND: two open lines, joined between their nearest endpoints.
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [10.0, 5.0], [20.0, 5.0]);
        assert_ok(&mut s, "blend", json!({ "h1": h1, "p1": [10, 0], "h2": h2, "p2": [10, 5] }));
    }
    // BREAKLINE: a break-line symbol between two points.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "breakline", json!({ "p1": [0, 0], "p2": [10, 0] }));
    }
    // TXT2MTXT / txt2mtxt.settings: a real TEXT fixture, converted to its own MTEXT.
    {
        let mut s = Session::new();
        let r = exec(&mut s, "text", json!({ "at": [0, 0], "text": "Hi" }));
        let h = r["handle"].as_str().unwrap_or_else(|| panic!("text result has no handle: {r}")).to_string();
        assert_ok(&mut s, "txt2mtxt", json!({ "handles": [h], "combine": false }));
        assert_ok(&mut s, "txt2mtxt.settings", json!({ "wrap": true }));
    }
}

/// Group 8: the Layout-menu lifecycle (new, switch, list, rename, delete), ending back on the
/// Model tab so nothing is left mid-switch. 5 commands.
#[test]
fn layout_menu_lifecycle() {
    let mut s = Session::new();
    assert_ok(&mut s, "layout.new", json!({ "name": "Smoke4Layout" }));
    assert_ok(&mut s, "layout.set", json!({ "name": "Smoke4Layout" }));
    assert_ok(&mut s, "layout.list", json!({}));
    assert_ok(&mut s, "layout.rename", json!({ "from": "Smoke4Layout", "to": "Smoke4Layout2" }));
    assert_ok(&mut s, "layout.set", json!({ "name": "Model" }));
    assert_ok(&mut s, "layout.delete", json!({ "name": "Smoke4Layout2" }));
}
