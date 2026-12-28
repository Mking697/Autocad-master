//! Real canvas-driven authoring for the four `BPARAMETER*`/`BACTIONTOOL` shapes left unproven
//! by `bedit_canvas_place_parameter.rs` (Point/Linear), `bedit_canvas_place_more_parameters.rs`
//! (Rotation/Flip/Base Point) and `bedit_canvas_place_xy_parameter.rs` (XY): Polar, Alignment,
//! Lookup (parameter + its paired Lookup action) and Visibility. `block_authoring_palette.rs`
//! already proved the palette's own buttons for these four start the real interactive command
//! (`parameter_and_action_tabs_start_existing_prompt_machines`,
//! `lookup_action_row_editor_add_remove_edit_and_save_table_update_the_pending_action`), but
//! every one of those tests finishes placement with typed command-line text (`cmdline("1,2")`)
//! or `accesskit` actions, never a mouse click on the actual canvas widget. These tests finish
//! with real `PointerMoved`/`PointerButton` events instead, through the full app (`CadApp::ui`),
//! proving the same generic "a running command's point prompt accepts any canvas click" path
//! (`crates/ui-egui/src/canvas.rs`'s `app.session.prompting()` branch) already carries these
//! four parameter/action shapes end-to-end too — no BEDIT-specific gate and no new engine logic
//! needed, same conclusion as every parameter type proven before this file.
use cadcraft_doc::dynblock::{self, ParameterKind};
use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Event, Modifiers, PointerButton, Pos2, accesskit::Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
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

/// A plain click (press then release at the same spot), the same gesture every other
/// `bedit_canvas_place_*` file's own `click_canvas` performs.
fn click_canvas(h: &mut Harness<'_, CadApp>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// Placing a brand-new Polar parameter with the palette's own "Polar" button plus two real
/// clicks on the BEDIT canvas (base, then the point setting distance/angle), then BSAVE commits
/// it into the block's actual dynamic-block graph.
#[test]
fn clicking_polar_then_two_canvas_points_authors_and_saves_a_real_polar_parameter() {
    let mut h = harness("CanvasPolar");
    h.get_by_role_and_label(Role::Button, "Polar").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bparameter.polar"),
        "the palette button started the real interactive command"
    );

    let xf = h.state().canvas.xf.unwrap();
    let base = cadcraft_engine::geom::Vec2::new(4.0, 1.0);
    let end = cadcraft_engine::geom::Vec2::new(9.0, 7.0);
    click_canvas(&mut h, xf.to_screen(base));
    assert!(h.state().session.running.is_some(), "the first click only sets the base; the command keeps prompting for the endpoint");
    click_canvas(&mut h, xf.to_screen(end));
    assert!(h.state().session.running.is_none(), "the second click finishes Polar placement (Step::Done)");

    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(cadcraft_engine::blockedit::PendingParam::Polar(p)) = &be.pending_param else {
        panic!("expected a pending Polar parameter placed by the two canvas clicks, got {:?}", be.pending_param)
    };
    assert!((p.base.x - base.x).abs() < 1e-2 && (p.base.y - base.y).abs() < 1e-2, "{:?} expected near {base:?}", p.base);
    assert!((p.end.x - end.x).abs() < 1e-2 && (p.end.y - end.y).abs() < 1e-2, "{:?} expected near {end:?}", p.end);

    h.state_mut().run("bsave", json!({})).unwrap();
    h.run_steps(2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "CanvasPolar").expect("a readable dynamic-block graph after BSAVE");
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Polar { base: saved_base, end: saved_end, .. } = &graph.parameters[0].kind else {
        panic!("expected the saved parameter to be Polar, got {:?}", graph.parameters[0].kind)
    };
    assert!((saved_base.x - base.x).abs() < 1e-2 && (saved_base.y - base.y).abs() < 1e-2, "{saved_base:?} expected near {base:?}");
    assert!((saved_end.x - end.x).abs() < 1e-2 && (saved_end.y - end.y).abs() < 1e-2, "{saved_end:?} expected near {end:?}");
}

/// Placing a brand-new Alignment parameter with the palette's own "Alignment" button plus two
/// real clicks on the BEDIT canvas (base, then the direction point), then BSAVE commits it into
/// the block's actual dynamic-block graph. Alignment pairs with no action
/// (`AlignmentParameterM`'s own doc comment), so there is no further action-pairing step.
#[test]
fn clicking_alignment_then_two_canvas_points_authors_and_saves_a_real_alignment_parameter() {
    let mut h = harness("CanvasAlignment");
    h.get_by_role_and_label(Role::Button, "Alignment").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bparameter.alignment"),
        "the palette button started the real interactive command"
    );

    let xf = h.state().canvas.xf.unwrap();
    let base = cadcraft_engine::geom::Vec2::new(0.0, 0.0);
    let end = cadcraft_engine::geom::Vec2::new(6.0, 0.0);
    click_canvas(&mut h, xf.to_screen(base));
    assert!(h.state().session.running.is_some(), "the first click only sets the base; the command keeps prompting for the direction point");
    click_canvas(&mut h, xf.to_screen(end));
    assert!(h.state().session.running.is_none(), "the second click finishes Alignment placement (Step::Done)");

    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(cadcraft_engine::blockedit::PendingParam::Alignment(p)) = &be.pending_param else {
        panic!("expected a pending Alignment parameter placed by the two canvas clicks, got {:?}", be.pending_param)
    };
    assert!((p.base.x - base.x).abs() < 1e-2 && (p.base.y - base.y).abs() < 1e-2, "{:?} expected near {base:?}", p.base);
    assert!((p.end.x - end.x).abs() < 1e-2 && (p.end.y - end.y).abs() < 1e-2, "{:?} expected near {end:?}", p.end);

    h.state_mut().run("bsave", json!({})).unwrap();
    h.run_steps(2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "CanvasAlignment").expect("a readable dynamic-block graph after BSAVE");
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Alignment { base: saved_base, end: saved_end } = &graph.parameters[0].kind else {
        panic!("expected the saved parameter to be Alignment, got {:?}", graph.parameters[0].kind)
    };
    assert!((saved_base.x - base.x).abs() < 1e-2 && (saved_base.y - base.y).abs() < 1e-2, "{saved_base:?} expected near {base:?}");
    assert!((saved_end.x - end.x).abs() < 1e-2 && (saved_end.y - end.y).abs() < 1e-2, "{saved_end:?} expected near {end:?}");
}

/// Placing a brand-new Lookup parameter with one real canvas click, then pairing it with its
/// Lookup action (`LookupActionM`, the BACTIONTOOL machine `Some(PendingParam::Lookup(_))`
/// dispatches to) with two more real canvas clicks -- no command-line text and no `accesskit`
/// action, only pointer events -- then BSAVE commits both the parameter and its action, plus the
/// automatically-authored minimal default table, into the block's actual dynamic-block graph.
#[test]
fn clicking_lookup_then_canvas_clicks_for_parameter_and_action_author_and_save_a_real_lookup_pair() {
    let mut h = harness("CanvasLookup");
    h.get_by_role_and_label(Role::Button, "Lookup").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bparameter.lookup"),
        "the palette button started the real interactive command"
    );

    let xf = h.state().canvas.xf.unwrap();
    let at = cadcraft_engine::geom::Vec2::new(0.0, -2.0);
    click_canvas(&mut h, xf.to_screen(at));
    assert!(h.state().session.running.is_none(), "a single click finishes Lookup parameter placement (Step::Done)");
    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(cadcraft_engine::blockedit::PendingParam::Lookup(p)) = &be.pending_param else {
        panic!("expected a pending Lookup parameter placed by the canvas click, got {:?}", be.pending_param)
    };
    assert!((p.at.x - at.x).abs() < 1e-2 && (p.at.y - at.y).abs() < 1e-2, "{:?} expected near {at:?}", p.at);

    // Switch to the Actions tab and click the real "Lookup Table" action button.
    h.get_by_label("Actions").click();
    h.run_steps(3);
    let button = h.get_by_role_and_label(Role::Button, "Lookup Table");
    assert!(!button.accesskit_node().is_disabled());
    button.click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bactiontool"),
        "the Actions tab's own button started the real BACTIONTOOL command"
    );

    let base = cadcraft_engine::geom::Vec2::new(0.0, 0.0);
    let end = cadcraft_engine::geom::Vec2::new(4.0, 0.0);
    click_canvas(&mut h, xf.to_screen(base));
    assert!(h.state().session.running.is_some(), "the first click only sets the input Linear parameter's base");
    click_canvas(&mut h, xf.to_screen(end));
    assert!(h.state().session.running.is_none(), "the second click finishes the Lookup action with its automatic default table");

    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    assert!(
        matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Lookup(_))),
        "the two canvas clicks authored a pending Lookup action, got {:?}",
        be.pending_action
    );

    h.state_mut().run("bsave", json!({})).unwrap();
    h.run_steps(2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "CanvasLookup").expect("a readable dynamic-block graph after BSAVE");
    assert_eq!(graph.parameters.len(), 2, "the Lookup parameter plus its paired input Linear parameter");
    assert_eq!(graph.actions.len(), 1);
    let found_lookup = graph.parameters.iter().any(|p| {
        matches!(&p.kind, ParameterKind::Lookup { at: saved_at, .. }
        if (saved_at.x - at.x).abs() < 1e-2 && (saved_at.y - at.y).abs() < 1e-2)
    });
    assert!(found_lookup, "expected a saved Lookup parameter near {at:?}, got {:?}", graph.parameters);
    assert!(matches!(&graph.actions[0].kind, dynblock::ActionKind::Lookup { rows, .. } if rows.len() == 2));
}

/// Placing a brand-new Visibility parameter with one real canvas click (a controlled line
/// already selected) then BSAVE commits it -- with the automatically-authored two-state minimal
/// pair -- into the block's actual dynamic-block graph. Visibility pairs with no action
/// (`VisibilityParameterM`'s own doc comment).
#[test]
fn clicking_visibility_with_a_selection_then_the_canvas_authors_and_saves_a_real_visibility_parameter() {
    let mut h = harness("CanvasVisibility");
    h.state_mut().run("line", json!({"points": [[0.0, 0.0], [10.0, 0.0]]})).unwrap();
    let line = h.state().session.doc().unwrap().model.last().unwrap().handle;
    h.state_mut().session.set_selection(vec![line]);
    h.run_steps(2);

    h.get_by_role_and_label(Role::Button, "Visibility").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bparameter.visibility"),
        "the palette button started the real interactive command"
    );

    let xf = h.state().canvas.xf.unwrap();
    let at = cadcraft_engine::geom::Vec2::new(5.0, -1.0);
    click_canvas(&mut h, xf.to_screen(at));
    assert!(h.state().session.running.is_none(), "a single click finishes Visibility placement (Step::Done)");

    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(cadcraft_engine::blockedit::PendingParam::Visibility(p)) = &be.pending_param else {
        panic!("expected a pending Visibility parameter placed by the canvas click, got {:?}", be.pending_param)
    };
    assert!((p.at.x - at.x).abs() < 1e-2 && (p.at.y - at.y).abs() < 1e-2, "{:?} expected near {at:?}", p.at);
    assert_eq!(p.controlled, vec![line], "the click used the selection active before it was clicked");
    assert_eq!(p.states.len(), 2, "a minimal, immediately-usable states pair is authored by the click");

    h.state_mut().run("bsave", json!({})).unwrap();
    h.run_steps(2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "CanvasVisibility").expect("a readable dynamic-block graph after BSAVE");
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Visibility { at: saved_at, controlled, states, .. } = &graph.parameters[0].kind else {
        panic!("expected the saved parameter to be Visibility, got {:?}", graph.parameters[0].kind)
    };
    assert!((saved_at.x - at.x).abs() < 1e-2 && (saved_at.y - at.y).abs() < 1e-2, "{saved_at:?} expected near {at:?}");
    assert_eq!(controlled, &vec![line]);
    assert_eq!(states.len(), 2);
}

/// Escape while a canvas-placed Polar parameter is mid-placement (base set, waiting for the
/// endpoint) cancels the whole pending parameter, same as `escape_mid_*_placement_*` proves for
/// every other two-point parameter type in the other `bedit_canvas_place_*` files -- confirming
/// the cancel path is generic across parameter types, not special-cased per command.
#[test]
fn escape_mid_polar_placement_cancels_the_pending_parameter() {
    let mut h = harness("CanvasPolarEscape");
    h.get_by_role_and_label(Role::Button, "Polar").click();
    h.run_steps(3);

    let xf = h.state().canvas.xf.unwrap();
    click_canvas(&mut h, xf.to_screen(cadcraft_engine::geom::Vec2::new(1.0, 1.0)));
    assert!(h.state().session.running.is_some(), "still prompting for the endpoint");
    h.event(Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);

    assert!(h.state().session.running.is_none(), "Escape cancelled the running command");
    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    assert!(be.pending_param.is_none(), "no pending parameter survives a cancelled placement");
}
