//! A real multi-frame press/move/release drag on the Block Editor's own authored-parameter grip
//! (BEDIT canvas), proving the engine's saved parameter geometry actually changed afterward —
//! not just "no panic". Mirrors `pickdrag.rs`'s own `button()` helper pattern (a `PointerMoved`
//! then a `PointerButton` event per step, run through several frames), the real gesture egui
//! reports, rather than one batched frame.
use cadcraft_engine::Session;
use cadcraft_engine::doc::dynblock;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use serde_json::json;

fn button(h: &mut Harness<'_, CadApp>, p: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run_steps(1);
}

/// A Block Editor open on block "B", which already has a saved Linear parameter (base (0,0),
/// end (5,0)) — authored, BSAVEd, then BCLOSEd and reopened, so the engine's existing-node edit
/// path (and this canvas's own grips) can read it from the editor's own live document (see
/// `crate::bedit_grips`'s own doc comment for why a same-session author+BSAVE isn't enough).
fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("bedit", json!({"name": "B", "create": true})).unwrap();
    app.run("bparameter", json!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    app.run("bsave", json!({})).unwrap();
    app.run("bclose", json!({"save": true})).unwrap();
    app.run("bedit", json!({"name": "B"})).unwrap();
    app.run("view.set", json!({"center": [2.5, 0.0], "height": 20})).unwrap();
    app.canvas.zoom_pending = false;
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

/// Pressing, dragging and releasing on the Linear parameter's own End grip moves it in place
/// through the real engine command (BPARAMETER's existing-node `end` edit) — read back from the
/// saved graph via `cadcraft_doc::dynblock::dynamic_block`, not merely "nothing panicked".
#[test]
fn dragging_the_saved_parameters_end_grip_moves_it_in_the_saved_graph() {
    let mut h = harness();
    let xf = h.state().canvas.xf.unwrap();
    let start = xf.to_screen(cadcraft_engine::geom::Vec2::new(5.0, 0.0));
    let target = cadcraft_engine::geom::Vec2::new(5.0, 3.0);
    let end = xf.to_screen(target);
    // Mid-drag visual evidence (no GPU required; a software-rendered frame, the same mechanism
    // `pickdrag.rs`'s own `CADCRAFT_SELECTION_SHOTS` capture uses): the hot grip following the
    // cursor with its rubber band, captured by setting `CADCRAFT_BEDIT_GRIP_SHOTS`.
    button(&mut h, start, true);
    h.event(Event::PointerMoved(start + (end - start) * 0.5));
    h.run_steps(2);
    if let Some(dir) = std::env::var_os("CADCRAFT_BEDIT_GRIP_SHOTS") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        h.render().unwrap().save(dir.join("bedit-grip-mid-drag.png")).unwrap();
    }
    h.event(Event::PointerMoved(end));
    h.run_steps(2);
    button(&mut h, end, false);
    h.run_steps(2);

    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "B").expect("a readable dynamic-block graph");
    let dynblock::ParameterKind::Linear { base, end: moved, .. } = &graph.parameters[0].kind else { panic!("a linear parameter") };
    assert!((base.x - 0.0).abs() < 1e-6 && (base.y - 0.0).abs() < 1e-6, "{base:?} (base untouched)");
    assert!((moved.x - target.x).abs() < 1e-3 && (moved.y - target.y).abs() < 1e-3, "{moved:?} expected {target:?}");
    assert!(!h.state().canvas.bedit_grip_dragging(), "the drag committed and cleared");
}

/// Escape while dragging cancels it: the saved geometry is untouched, and the drag state clears.
#[test]
fn escape_while_dragging_the_grip_cancels_without_editing_anything() {
    let mut h = harness();
    let xf = h.state().canvas.xf.unwrap();
    let start = xf.to_screen(cadcraft_engine::geom::Vec2::new(5.0, 0.0));
    let mid = xf.to_screen(cadcraft_engine::geom::Vec2::new(5.0, 3.0));
    button(&mut h, start, true);
    h.event(Event::PointerMoved(mid));
    h.run_steps(1);
    assert!(h.state().canvas.bedit_grip_dragging(), "the press started a drag");
    h.event(Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(1);
    button(&mut h, mid, false);
    h.run_steps(1);

    assert!(!h.state().canvas.bedit_grip_dragging());
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "B").expect("a readable dynamic-block graph");
    let dynblock::ParameterKind::Linear { end: unmoved, .. } = &graph.parameters[0].kind else { panic!("a linear parameter") };
    assert!((unmoved.x - 5.0).abs() < 1e-6 && (unmoved.y - 0.0).abs() < 1e-6, "{unmoved:?} unchanged");
}
