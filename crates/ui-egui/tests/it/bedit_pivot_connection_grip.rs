//! A real click (press+release, no drag) on a saved Scale action's own moving-pivot marker
//! (`GripShape::Connection` — `docs/gaps.md`'s F3 row, the pivot's canvas affordance the prior
//! sprint deliberately left combo-only), proving it appears at the connected parameter's own
//! current point and that clicking it really cycles the engine's saved `base_connection`
//! afterward — not just that a function ran. Mirrors `bedit_grip_drag.rs`'s own `button()`
//! helper and `selection_cycling.rs`'s own click-without-drag `click()` helper.
use cadcraft_engine::Session;
use cadcraft_engine::doc::dynblock::{self, ActionKind, GripPart, GripShape};
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use serde_json::json;

fn click(h: &mut Harness<'_, CadApp>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// The Linear parameter's, the Point parameter's and the Scale action's own graph node ids, in
/// the editor's currently readable, reopened graph.
fn node_ids(app: &CadApp) -> (i32, i32, i32) {
    let doc = app.session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "B").expect("a readable dynamic-block graph");
    let linear_node = graph.parameters.iter().find(|p| matches!(p.kind, dynblock::ParameterKind::Linear { .. })).unwrap().node;
    let point_node = graph.parameters.iter().find(|p| matches!(p.kind, dynblock::ParameterKind::Point { .. })).unwrap().node;
    let scale_node = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Scale { .. })).unwrap().node;
    (linear_node, point_node, scale_node)
}

/// A Block Editor open on block "B" with a Linear parameter (paired with the Scale action, so
/// the action has a real ratio to follow) and a separate Point parameter ("Position1", at
/// (5,0)) authored afterward with no action of its own — each BSAVEd (so both can be
/// edited/connected through the existing-node paths afterward), then the Scale action's own
/// `base_connection` wired to the Point parameter's node through the already-shipped
/// BACTIONTOOL JSON form (`authoring_palette.rs`'s own combo-box commit), before any canvas
/// interaction: this harness starts from an already-connected pivot.
fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    let line = app.run("line", json!({"points": [[0.0, 0.0], [2.0, 0.0]]})).unwrap();
    let h = line["handles"][0].as_str().unwrap().to_string();
    app.run("block", json!({"name": "B", "base": [0.0, 0.0], "handles": line["handles"], "keep": "retain"})).unwrap();
    app.run("bedit", json!({"name": "B"})).unwrap();
    app.run("bparameter", json!({"type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0]})).unwrap();
    app.run("bactiontool", json!({"type": "scale", "handles": [h]})).unwrap();
    app.run("bsave", json!({})).unwrap();
    app.run("bclose", json!({"save": true})).unwrap();
    app.run("bedit", json!({"name": "B"})).unwrap();
    // A second, separate parameter with no action of its own — a connection target, not paired
    // with Scale's own ratio.
    app.run("bparameter", json!({"type": "point", "at": [5.0, 0.0]})).unwrap();
    app.run("bsave", json!({})).unwrap();
    app.run("bclose", json!({"save": true})).unwrap();
    app.run("bedit", json!({"name": "B"})).unwrap();
    let doc = app.session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "B").expect("a readable dynamic-block graph");
    let point_node = graph.parameters.iter().find(|p| matches!(p.kind, dynblock::ParameterKind::Point { .. })).unwrap().node;
    let scale_node = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Scale { .. })).unwrap().node;
    app.run("bactiontool", json!({"node": scale_node, "baseConnection": point_node})).unwrap();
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

/// The connected pivot shows the distinct `Connection` marker at the connected Point
/// parameter's own current position (5,0) — not the Scale action's own stale/unused stored
/// `base` (the origin) — and it is NOT a free move grip: a press-drag-release gesture on it
/// commits nothing (no `bedit_grip_drag` state ever opens for it).
#[test]
fn the_connected_pivot_shows_a_distinct_marker_at_the_connected_parameters_point_not_a_free_move_grip() {
    let mut h = harness();
    let (_, point_node, scale_node) = node_ids(h.state());
    let grips = h.state().bedit_grips();
    let pivot = grips.iter().find(|g| g.node == scale_node && g.part == GripPart::Base).expect("a pivot grip");
    assert_eq!(pivot.shape, GripShape::Connection, "{pivot:?}");
    assert!((pivot.at.x - 5.0).abs() < 1e-6 && pivot.at.y.abs() < 1e-6, "{pivot:?} expected (5,0), the connected parameter's point");

    // A real press/drag/release on it changes nothing: the ActionKind::Scale geometry is
    // untouched (not even the base field gets dragged to a new independent value).
    let xf = h.state().canvas.xf.unwrap();
    let start = xf.to_screen(cadcraft_engine::geom::Vec2::new(5.0, 0.0));
    let end = xf.to_screen(cadcraft_engine::geom::Vec2::new(9.0, 9.0));
    h.event(Event::PointerMoved(start));
    h.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    assert!(!h.state().canvas.bedit_grip_dragging(), "a Connection marker is never dragged");
    h.event(Event::PointerMoved(end));
    h.run_steps(2);
    h.event(Event::PointerButton { pos: end, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);

    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "B").expect("a readable dynamic-block graph");
    let scale = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Scale { .. })).unwrap();
    let ActionKind::Scale { base, base_connection } = &scale.kind else { panic!("a scale action") };
    assert_eq!(*base_connection, Some(point_node), "the connection survives the no-op drag attempt");
    assert!((base.x - 0.0).abs() < 1e-6 && base.y.abs() < 1e-6, "{base:?} (the stale fixed base is untouched either way)");
}

/// Clicking the connected pivot's marker (a real press+release, no movement) cycles the saved
/// action's own `base_connection` to the block's NEXT candidate — the candidates are [Fixed,
/// the Linear parameter, the Point parameter], in that graph order; starting connected to the
/// Point parameter (the last candidate), one click wraps to Fixed. Once Fixed, the marker is
/// gone — the grip is now the ordinary draggable move-grip (`GripShape::Point`, proved above),
/// not a `Connection` marker any more — so a second plain click on it is NOT a cycle (nothing
/// in this build treats a plain click on an ordinary move-grip as "reconnect"); reconnecting is
/// the Authoring Palette's own combo box (`authoring_palette.rs`), already shipped. Read back
/// from the engine's saved graph after each click, proving a real commit, not merely that a
/// function was invoked.
#[test]
fn clicking_the_pivot_marker_cycles_its_connection_through_the_real_engine_command() {
    let mut h = harness();
    let (_, _, scale_node) = node_ids(h.state());
    let xf = h.state().canvas.xf.unwrap();
    let at = xf.to_screen(cadcraft_engine::geom::Vec2::new(5.0, 0.0));
    click(&mut h, at);

    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "B").expect("a readable dynamic-block graph");
    let scale = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Scale { .. })).unwrap();
    let ActionKind::Scale { base_connection, .. } = &scale.kind else { panic!("a scale action") };
    assert_eq!(*base_connection, None, "one click past the last candidate wraps to Fixed");

    // The grip now shows the ordinary draggable move-grip shape at the action's own `base`
    // field (the origin, in this fixture) — no connection left to resolve.
    let grips = h.state().bedit_grips();
    let pivot = grips.iter().find(|g| g.node == scale_node && g.part == GripPart::Base).expect("a pivot grip");
    assert_eq!(pivot.shape, GripShape::Point, "{pivot:?}");
    assert!(pivot.at.x.abs() < 1e-6 && pivot.at.y.abs() < 1e-6, "{pivot:?} expected the origin (the action's own fixed base)");

    // A second plain click on the now-ordinary move-grip is not a cycle: the connection stays
    // Fixed (dragging it, proved by `scale_action_gets_one_draggable_base_grip_routed_through_
    // bactiontool` in `bedit_grips.rs`'s own suite, is the only way to change it further).
    let at2 = xf.to_screen(cadcraft_engine::geom::Vec2::new(0.0, 0.0));
    click(&mut h, at2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "B").expect("a readable dynamic-block graph");
    let scale = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Scale { .. })).unwrap();
    let ActionKind::Scale { base_connection, .. } = &scale.kind else { panic!("a scale action") };
    assert_eq!(*base_connection, None, "a plain click on the ordinary move-grip is not a reconnect gesture");
}
