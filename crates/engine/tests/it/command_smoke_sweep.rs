//! First-batch JSON/engine-level smoke sweep for docs/gaps.md's S5 row.
//!
//! Scope — read this before adding commands or assuming this covers more than it does:
//!
//! - This is a **programmatic JSON-form** sweep: every command here is invoked through
//!   [`Session::execute`] with its own documented minimal/trivial parameters, exactly the
//!   "programmatic calls never open a dialog" path (`AGENTS.md`). It never drives the egui
//!   widgets, menus, toolbar clicks or mouse/keyboard prompts a real user would use — that is
//!   the native-UI, widget-by-widget sweep PR #42 originally proposed, and it remains open.
//!   A screenshot/pixel-level harness for that is a separate, larger piece of work.
//! - Each command is asserted to either succeed (`Ok`) or fail with a clearly-expected,
//!   documented error (e.g. a command whose trivial params still fall short of what it needs,
//!   such as a real file path) — and, by going through `Session::execute`, to never panic
//!   (`crates/engine/src/guard.rs` already wraps every call in `catch_unwind`, so a regression
//!   here would surface as an unexpected `Err`/state corruption, not a process abort).
//! - **First batch only.** It covers every `CommandSpec` in the engine's command registry
//!   (`crates/engine/src/cmd/mod.rs::command_specs`) whose menu path starts with `Draw` or
//!   `Modify` and whose JSON form needs only trivial, mechanically-chosen parameters — no
//!   dialogs, no file I/O, no external references. That is 60+ commands across three groups
//!   below. It intentionally leaves out, for a future batch: Dimension/Annotation menu
//!   commands, File/Edit/View/Format/Tools/Insert menu commands, every `UI_COMMANDS`-only
//!   entry (`crates/ui-egui/src/menus.rs`, which has no JSON form to call), commands that need
//!   a real file on disk (INSERT with `file`, XBIND, WBLOCK, IMAGE…), TRIM/EXTEND (need a
//!   fence/crossing edge setup to be meaningful), the solid-editing boolean trio
//!   (UNION/SUBTRACT/INTERSECT, which need real REGION geometry), and the CIRCLE/ARC tangent
//!   variants (TTR, TTT, ARC Continue) whose trivial params are themselves ambiguous picks.
//!
//! Three groups, by how much fixture setup their trivial params need:
//!
//! 1. **Draw-menu creation commands** (`draw_menu_creation_commands_run_ok`): pure point/number
//!    parameters against a fresh, empty `Session::new()` — nothing to select first.
//! 2. **Draw-menu commands needing one existing object** (`draw_menu_commands_on_existing_geometry`):
//!    DIVIDE, MEASURE, CENTERMARK, CENTERLINE, REGION, BOUNDARY, HATCH, ATTDEF, BLOCK. Each
//!    builds its own one- or two-entity fixture (a LINE, two LINEs, or a closed rectangle) with
//!    the JSON form itself, then runs the command under test.
//! 3. **Modify-menu commands needing a selection** (`modify_menu_commands_on_fresh_entities`):
//!    the MOVE/COPY/ERASE-style case the task names explicitly — each builds a fresh LINE (or a
//!    pair of LINEs for FILLET/CHAMFER/JOIN/CENTERLINE-style corner cases) and passes its real
//!    handle as `handles`/`h1`/`h2`/`handle`, never relying on an ambient UI selection.

use cadcraft_engine::Session;
use serde_json::{Value, json};

/// Runs `id` with `params` against a fresh session and fails the test (with the command id,
/// params and error) unless it succeeds. `Session::execute` already runs under `catch_unwind`
/// (`crates/engine/src/guard.rs`), so a panicking command would show up here as an `Err`, not a
/// process abort; this harness's job is to additionally prove the documented happy path works.
fn assert_ok(s: &mut Session, id: &str, params: Value) {
    match s.execute(id, &params) {
        Ok(_) => {}
        Err(e) => panic!("{id} {params} unexpectedly failed: {e}"),
    }
}

/// A single LINE from `a` to `b`, returning its handle as an `&str`-friendly `String`.
fn add_line(s: &mut Session, a: [f64; 2], b: [f64; 2]) -> String {
    let r = s.execute("line", &json!({ "points": [a, b] })).unwrap_or_else(|e| panic!("fixture line failed: {e}"));
    r["handles"][0].as_str().unwrap_or_else(|| panic!("line result has no handle: {r}")).to_string()
}

/// A closed rectangle (RECTANG), returning its handle: a ready-made closed boundary for
/// REGION/BOUNDARY/HATCH and a thing to ERASE/EXPLODE/FLATTEN/etc.
fn add_rectang(s: &mut Session, p1: [f64; 2], p2: [f64; 2]) -> String {
    let r = s.execute("rectang", &json!({ "p1": p1, "p2": p2 })).unwrap_or_else(|e| panic!("fixture rectang failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("rectang result has no handle: {r}")).to_string()
}

/// A CIRCLE, returning its handle (for CENTERMARK, which needs a circle or arc).
fn add_circle(s: &mut Session, center: [f64; 2], radius: f64) -> String {
    let r = s.execute("circle", &json!({ "center": center, "radius": radius })).unwrap_or_else(|e| panic!("fixture circle failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("circle result has no handle: {r}")).to_string()
}

/// A TEXT entity, returning its handle (for TEXTEDIT).
fn add_text(s: &mut Session, at: [f64; 2], value: &str) -> String {
    let r = s.execute("text", &json!({ "at": at, "text": value })).unwrap_or_else(|e| panic!("fixture text failed: {e}"));
    r["handle"].as_str().unwrap_or_else(|| panic!("text result has no handle: {r}")).to_string()
}

/// Group 1: Draw-menu commands whose JSON form needs only trivial point/number parameters
/// against a fresh, empty drawing — no selection, no fixture entity. 39 commands.
#[test]
fn draw_menu_creation_commands_run_ok() {
    let cases: &[(&str, Value)] = &[
        ("line", json!({ "points": [[0, 0], [10, 0]] })),
        ("pline", json!({ "vertices": [[0, 0], [10, 0], [10, 10]] })),
        ("circle", json!({ "center": [0, 0], "radius": 5 })),
        ("arc", json!({ "p1": [0, 0], "p2": [5, 5], "p3": [10, 0] })),
        ("rectang", json!({ "p1": [0, 0], "p2": [10, 5] })),
        ("polygon", json!({ "sides": 5, "center": [0, 0], "radius": 5 })),
        ("ellipse", json!({ "center": [0, 0], "major": [5, 0], "ratio": 0.5 })),
        ("point", json!({ "at": [0, 0] })),
        ("point.multiple", json!({ "points": [[0, 0], [1, 1]] })),
        ("xline", json!({ "base": [0, 0], "through": [10, 10] })),
        ("ray", json!({ "base": [0, 0], "through": [10, 10] })),
        ("spline", json!({ "fit": [[0, 0], [5, 5], [10, 0]] })),
        ("donut", json!({ "center": [0, 0], "inside": 0.5, "outside": 1.0 })),
        ("text", json!({ "at": [0, 0], "text": "Hi" })),
        ("mtext", json!({ "at": [0, 0], "text": "Hi" })),
        ("arc.sce", json!({ "start": [0, 0], "center": [5, 0], "end": [10, 0] })),
        ("arc.sca", json!({ "start": [5, 0], "center": [0, 0], "angle": 90 })),
        ("arc.scl", json!({ "start": [5, 0], "center": [0, 0], "length": 5 })),
        ("arc.sea", json!({ "start": [0, 0], "end": [10, 0], "angle": 90 })),
        ("arc.sed", json!({ "start": [0, 0], "end": [10, 0], "direction": [0, 1] })),
        ("arc.ser", json!({ "start": [0, 0], "end": [10, 0], "radius": 10 })),
        ("arc.cse", json!({ "center": [0, 0], "start": [5, 0], "end": [0, 5] })),
        ("arc.csa", json!({ "center": [0, 0], "start": [5, 0], "angle": 90 })),
        ("arc.csl", json!({ "center": [0, 0], "start": [5, 0], "length": 5 })),
        ("circle.cd", json!({ "center": [0, 0], "diameter": 10 })),
        ("circle.2p", json!({ "p1": [0, 0], "p2": [10, 0] })),
        ("circle.3p", json!({ "p1": [0, 0], "p2": [10, 0], "p3": [5, 10] })),
        ("ellipse.axis", json!({ "p1": [0, 0], "p2": [10, 0], "distance": 5 })),
        ("ellipse.arc", json!({ "center": [0, 0], "major": [5, 0], "ratio": 0.5, "start": 0, "end": 180 })),
        ("revcloud", json!({ "p1": [0, 0], "p2": [10, 10] })),
        ("revcloud.polygonal", json!({ "points": [[0, 0], [10, 0], [10, 10], [0, 10]] })),
        ("revcloud.freehand", json!({ "freehand": [[0, 0], [2, 2], [4, 0], [6, 2], [8, 0], [10, 2], [10, 0]] })),
        ("wipeout", json!({ "points": [[0, 0], [10, 0], [10, 10], [0, 10]] })),
        ("3dpoly", json!({ "points": [[0, 0, 0], [10, 0, 0], [10, 10, 5]] })),
        ("helix", json!({ "center": [0, 0], "baseRadius": 5, "topRadius": 5, "height": 10, "turns": 3 })),
        ("spline.cv", json!({ "control": [[0, 0], [5, 5], [10, 0], [15, 5]] })),
        ("mline", json!({ "points": [[0, 0], [10, 0], [10, 10]] })),
        ("table", json!({ "at": [0, 0], "rows": 2, "cols": 2 })),
        ("base", json!({ "at": [0, 0] })),
    ];
    assert!(cases.len() >= 35, "expected a meaningful first batch, got {}", cases.len());
    for (id, params) in cases {
        let mut s = Session::new();
        assert_ok(&mut s, id, params.clone());
    }
}

/// Group 2: Draw-menu commands whose trivial params still need one pre-existing object (or a
/// closed boundary) — each builds its own small fixture with the JSON form, then runs the
/// command under test. 9 commands.
#[test]
fn draw_menu_commands_on_existing_geometry() {
    // DIVIDE and MEASURE: point markers placed along an existing LINE.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "divide", json!({ "handle": h, "segments": 5 }));
    }
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "measure", json!({ "handle": h, "length": 2.0 }));
    }
    // CENTERMARK: a circle's center cross.
    {
        let mut s = Session::new();
        let h = add_circle(&mut s, [0.0, 0.0], 5.0);
        assert_ok(&mut s, "centermark", json!({ "handle": h }));
    }
    // CENTERLINE: two roughly-parallel lines.
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [0.0, 4.0], [10.0, 4.0]);
        assert_ok(&mut s, "centerline", json!({ "h1": h1, "h2": h2 }));
    }
    // REGION: a closed RECTANG becomes a region in place.
    {
        let mut s = Session::new();
        let h = add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        assert_ok(&mut s, "region", json!({ "handles": [h] }));
    }
    // BOUNDARY: an internal point inside a closed RECTANG traces a new polyline.
    {
        let mut s = Session::new();
        add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        assert_ok(&mut s, "boundary", json!({ "points": [[5, 5]] }));
    }
    // HATCH: same internal-point boundary trace, filled with the default built-in pattern.
    {
        let mut s = Session::new();
        add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        assert_ok(&mut s, "hatch", json!({ "points": [[5, 5]] }));
    }
    // ATTDEF: a tag definition needs no selection at all, just a tag and a point.
    {
        let mut s = Session::new();
        assert_ok(&mut s, "attdef", json!({ "tag": "TAG1", "at": [0, 0] }));
    }
    // BLOCK: wraps an existing LINE into a new block definition.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "block", json!({ "name": "SMOKEBLK1", "base": [0, 0], "handles": [h] }));
    }
}

/// Group 3: Modify-menu commands that need a selection (the task's own MOVE/COPY/ERASE
/// example) — each builds a fresh entity (or two, for the corner-join commands) and passes its
/// real handle explicitly, never an ambient UI selection. 18 commands.
#[test]
fn modify_menu_commands_on_fresh_entities() {
    // ERASE
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "erase", json!({ "handles": [h] }));
    }
    // MOVE
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "move", json!({ "handles": [h], "delta": [5, 5] }));
    }
    // COPY
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "copy", json!({ "handles": [h], "delta": [5, 5] }));
    }
    // ROTATE
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "rotate", json!({ "handles": [h], "base": [0, 0], "angle": 45 }));
    }
    // SCALE
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "scale", json!({ "handles": [h], "base": [0, 0], "factor": 2.0 }));
    }
    // MIRROR
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "mirror", json!({ "handles": [h], "p1": [0, 5], "p2": [10, 5] }));
    }
    // OFFSET
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "offset", json!({ "handle": h, "distance": 2.0, "side": [0, 5] }));
    }
    // BREAK
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "break", json!({ "handle": h, "p1": [3, 0], "p2": [7, 0] }));
    }
    // BREAKATPOINT
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "breakatpoint", json!({ "handle": h, "at": [5, 0] }));
    }
    // JOIN: two collinear lines sharing an endpoint merge into one.
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [10.0, 0.0], [20.0, 0.0]);
        assert_ok(&mut s, "join", json!({ "handles": [h1, h2] }));
    }
    // FILLET: an L-shaped corner between two lines.
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [10.0, 0.0], [10.0, 10.0]);
        assert_ok(&mut s, "fillet", json!({ "h1": h1, "p1": [5, 0], "h2": h2, "p2": [10, 5], "radius": 2.0 }));
    }
    // CHAMFER: same corner, cut by equal distances.
    {
        let mut s = Session::new();
        let h1 = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let h2 = add_line(&mut s, [10.0, 0.0], [10.0, 10.0]);
        assert_ok(&mut s, "chamfer", json!({ "h1": h1, "p1": [5, 0], "h2": h2, "p2": [10, 5], "d1": 1.0, "d2": 1.0 }));
    }
    // EXPLODE: a RECTANG's closed polyline breaks into four lines.
    {
        let mut s = Session::new();
        let h = add_rectang(&mut s, [0.0, 0.0], [10.0, 10.0]);
        assert_ok(&mut s, "explode", json!({ "handles": [h] }));
    }
    // LENGTHEN: grow the end nearest `pick` by `delta`.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "lengthen", json!({ "handle": h, "pick": [10, 0], "delta": 5.0 }));
    }
    // FLATTEN: z = 0 (already true here, but the command must still accept and report it).
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "flatten", json!({ "handles": [h] }));
    }
    // MATCHPROP: copy properties from one line to another.
    {
        let mut s = Session::new();
        let src = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        let dst = add_line(&mut s, [0.0, 5.0], [10.0, 5.0]);
        assert_ok(&mut s, "matchprop", json!({ "source": src, "targets": [dst] }));
    }
    // PROPERTIES: read-only property lookup.
    {
        let mut s = Session::new();
        let h = add_line(&mut s, [0.0, 0.0], [10.0, 0.0]);
        assert_ok(&mut s, "properties", json!({ "handles": [h] }));
    }
    // TEXTEDIT: change an existing TEXT entity's string.
    {
        let mut s = Session::new();
        let h = add_text(&mut s, [0.0, 0.0], "Hi");
        assert_ok(&mut s, "textedit", json!({ "handle": h, "text": "Bye" }));
    }
}
