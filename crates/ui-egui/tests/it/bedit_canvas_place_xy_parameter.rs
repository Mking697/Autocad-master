//! Real canvas-driven authoring for the `BPARAMETER XY` type, left unproven by
//! `bedit_canvas_place_more_parameters.rs` (Sprint27, Rotation/Flip/BasePoint). Same mechanism:
//! the Block Authoring Palette's own "XY" button already starts the real interactive command;
//! these tests finish the placement with real `PointerMoved`/`PointerButton` events on the
//! actual canvas widget through the full app (`CadApp::ui`), proving the generic "a running
//! command's point prompt accepts any canvas click" path (`crates/ui-egui/src/canvas.rs`'s
//! `app.session.prompting()` branch) already carries this parameter type end-to-end too, with no
//! BEDIT-specific gate and no new engine logic needed.
use cadcraft_doc::dynblock::{self, ParameterKind};
use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Event, Modifiers, PointerButton, Pos2, accesskit::Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(block_name: &str) -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.in_window_menu = false;
    app.integrated_titlebar = true;
    app.run("bedit", json!({"name": block_name, "create": true})).unwrap();
    app.run("view.set", json!({"center": [5.0, 5.0], "height": 40.0})).unwrap();
    app.canvas.zoom_pending = false;
    let mut h = Harness::builder().with_size(vec2(1600.0, 1100.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

/// A plain click (press then release at the same spot), the same gesture
/// `bedit_canvas_place_parameter.rs`'s own `click_canvas` performs.
fn click_canvas(h: &mut Harness<'_, CadApp>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// Placing a brand-new XY parameter with the palette's own "XY" button plus two real clicks on
/// the BEDIT canvas (base, then the point setting the X/Y distances) -- no command-line text
/// anywhere -- then BSAVE commits it into the block's actual dynamic-block graph.
#[test]
fn clicking_xy_then_two_canvas_points_authors_and_saves_a_real_xy_parameter() {
    let mut h = harness("CanvasXy");
    h.get_by_role_and_label(Role::Button, "XY").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bparameter.xy"),
        "the palette button started the real interactive command"
    );

    let xf = h.state().canvas.xf.unwrap();
    let base = cadcraft_engine::geom::Vec2::new(3.0, 1.0);
    let end = cadcraft_engine::geom::Vec2::new(8.0, 6.0);
    click_canvas(&mut h, xf.to_screen(base));
    assert!(h.state().session.running.is_some(), "the first click only sets the base; the command keeps prompting for the X/Y point");
    click_canvas(&mut h, xf.to_screen(end));
    assert!(h.state().session.running.is_none(), "the second click finishes XY placement (Step::Done)");

    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(cadcraft_engine::blockedit::PendingParam::Xy(p)) = &be.pending_param else {
        panic!("expected a pending XY parameter placed by the two canvas clicks, got {:?}", be.pending_param)
    };
    assert!((p.base.x - base.x).abs() < 1e-2 && (p.base.y - base.y).abs() < 1e-2, "{:?} expected near {base:?}", p.base);
    assert!((p.end.x - end.x).abs() < 1e-2 && (p.end.y - end.y).abs() < 1e-2, "{:?} expected near {end:?}", p.end);

    h.state_mut().run("bsave", json!({})).unwrap();
    h.run_steps(2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "CanvasXy").expect("a readable dynamic-block graph after BSAVE");
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Xy { base: saved_base, end: saved_end, .. } = &graph.parameters[0].kind else {
        panic!("expected the saved parameter to be Xy, got {:?}", graph.parameters[0].kind)
    };
    assert!((saved_base.x - base.x).abs() < 1e-2 && (saved_base.y - base.y).abs() < 1e-2, "{saved_base:?} expected near {base:?}");
    assert!((saved_end.x - end.x).abs() < 1e-2 && (saved_end.y - end.y).abs() < 1e-2, "{saved_end:?} expected near {end:?}");
}

/// Escape while a canvas-placed XY parameter is mid-placement (base set, waiting for the X/Y
/// point) cancels the whole pending parameter, same as `escape_mid_rotation_placement_...`
/// proves for Rotation in `bedit_canvas_place_more_parameters.rs` -- confirming the cancel path
/// is generic across parameter types, not special-cased per command.
#[test]
fn escape_mid_xy_placement_cancels_the_pending_parameter() {
    let mut h = harness("CanvasXyEscape");
    h.get_by_role_and_label(Role::Button, "XY").click();
    h.run_steps(3);

    let xf = h.state().canvas.xf.unwrap();
    click_canvas(&mut h, xf.to_screen(cadcraft_engine::geom::Vec2::new(1.0, 1.0)));
    assert!(h.state().session.running.is_some(), "still prompting for the X/Y point");
    h.event(Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);

    assert!(h.state().session.running.is_none(), "Escape cancelled the running command");
    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    assert!(be.pending_param.is_none(), "no pending parameter survives a cancelled placement");
}
