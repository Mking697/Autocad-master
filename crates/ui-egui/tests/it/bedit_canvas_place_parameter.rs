//! Real canvas-driven authoring of a brand-new dynamic-block parameter (#F3's "single biggest
//! UX gap"): clicking the Block Authoring Palette's own Place Parameter buttons already starts
//! the real interactive BPARAMETER* command (`block_authoring_palette.rs`'s own
//! `parameter_and_action_tabs_start_existing_prompt_machines` proves that much, but finishes the
//! placement with typed command-line text, `cmdline("1,2")`, not a mouse click on the canvas).
//! These tests drive the *actual* full-app UI — ribbon, docked palette and canvas together, via
//! `CadApp::ui` — and place the point(s) with real `PointerMoved`/`PointerButton` events on the
//! canvas widget itself (the same mechanism `pickdrag.rs`/`bedit_grip_drag.rs` use), proving the
//! existing generic "a running command's point prompt accepts any canvas click"
//! (`crates/ui-egui/src/canvas.rs`'s own `app.session.prompting()` branch) already carries
//! BPARAMETER's interactive machinery end-to-end with no new engine logic: palette button click
//! -> canvas click(s) -> BSAVE -> a real saved parameter in the dynamic-block graph.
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

/// A plain click (press then release at the same spot), the same gesture `pickdrag.rs`'s own
/// `button()` performs on the canvas, used here both for the palette's accesskit-free canvas
/// area and to disambiguate from a drag.
fn click_canvas(h: &mut Harness<'_, CadApp>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// Placing a brand-new Point parameter with the palette's own "Point" button plus a single real
/// click on the BEDIT canvas -- no command-line text anywhere -- then BSAVE commits it into the
/// block's actual dynamic-block graph.
#[test]
fn clicking_point_then_the_canvas_authors_and_saves_a_real_point_parameter() {
    let mut h = harness("CanvasPoint");
    h.get_by_role_and_label(Role::Button, "Point").click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bparameter.point"),
        "the palette button started the real interactive command"
    );

    let xf = h.state().canvas.xf.unwrap();
    let world = cadcraft_engine::geom::Vec2::new(3.0, 4.0);
    let screen = xf.to_screen(world);
    click_canvas(&mut h, screen);

    assert!(h.state().session.running.is_none(), "a single click finishes Point placement (Step::Done)");
    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(cadcraft_engine::blockedit::PendingParam::Point(p)) = &be.pending_param else {
        panic!("expected a pending Point parameter placed by the canvas click, got {:?}", be.pending_param)
    };
    assert!((p.at.x - world.x).abs() < 1e-2 && (p.at.y - world.y).abs() < 1e-2, "{:?} expected near {world:?}", p.at);

    h.state_mut().run("bsave", json!({})).unwrap();
    h.run_steps(2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "CanvasPoint").expect("a readable dynamic-block graph after BSAVE");
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Point { at, .. } = &graph.parameters[0].kind else {
        panic!("expected the saved parameter to be a Point, got {:?}", graph.parameters[0].kind)
    };
    assert!((at.x - world.x).abs() < 1e-2 && (at.y - world.y).abs() < 1e-2, "{at:?} expected near {world:?}");
}

/// Placing a brand-new Linear parameter with the palette's own "Linear" button plus two real
/// clicks on the BEDIT canvas (base, then end) -- the palette's "Linear" label collides with the
/// ribbon's own Dimension tool of the same name, so the Block Authoring panel's own button is
/// found by column with the (uniquely labelled) "Point" button directly below it in the same
/// Parameters list.
#[test]
fn clicking_linear_then_two_canvas_points_authors_and_saves_a_real_linear_parameter() {
    let mut h = harness("CanvasLinear");
    let point_rect = h.get_by_role_and_label(Role::Button, "Point").rect();
    let linear = h
        .get_all_by_role_and_label(Role::Button, "Linear")
        .find(|n| (n.rect().left() - point_rect.left()).abs() < 2.0 && n.rect().top() < point_rect.top())
        .expect("the Block Authoring panel's own Linear tool button, directly above Point");
    linear.click();
    h.run_steps(3);
    assert_eq!(
        h.state().session.running.as_ref().map(|r| r.id.as_str()),
        Some("bparameter"),
        "the palette button started the real interactive command"
    );

    let xf = h.state().canvas.xf.unwrap();
    let base = cadcraft_engine::geom::Vec2::new(1.0, 1.0);
    let end = cadcraft_engine::geom::Vec2::new(6.0, 1.0);
    click_canvas(&mut h, xf.to_screen(base));
    assert!(h.state().session.running.is_some(), "the first click only sets the base point; the command keeps prompting for the endpoint");
    click_canvas(&mut h, xf.to_screen(end));
    assert!(h.state().session.running.is_none(), "the second click finishes Linear placement (Step::Done)");

    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(cadcraft_engine::blockedit::PendingParam::Linear(p)) = &be.pending_param else {
        panic!("expected a pending Linear parameter placed by the two canvas clicks, got {:?}", be.pending_param)
    };
    assert!((p.base.x - base.x).abs() < 1e-2 && (p.base.y - base.y).abs() < 1e-2, "{:?} expected near {base:?}", p.base);
    assert!((p.end.x - end.x).abs() < 1e-2 && (p.end.y - end.y).abs() < 1e-2, "{:?} expected near {end:?}", p.end);

    h.state_mut().run("bsave", json!({})).unwrap();
    h.run_steps(2);
    let doc = h.state().session.state().unwrap().doc.clone();
    let graph = dynblock::dynamic_block(&doc, "CanvasLinear").expect("a readable dynamic-block graph after BSAVE");
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Linear { base: saved_base, end: saved_end, .. } = &graph.parameters[0].kind else {
        panic!("expected the saved parameter to be Linear, got {:?}", graph.parameters[0].kind)
    };
    assert!((saved_base.x - base.x).abs() < 1e-2 && (saved_base.y - base.y).abs() < 1e-2, "{saved_base:?} expected near {base:?}");
    assert!((saved_end.x - end.x).abs() < 1e-2 && (saved_end.y - end.y).abs() < 1e-2, "{saved_end:?} expected near {end:?}");
}

/// Escape while a canvas-placed Linear parameter is mid-placement (base set, waiting for the
/// endpoint) cancels the whole pending parameter, same as typing Escape at the command line --
/// proving the canvas path is the real interactive command, not a bespoke shortcut.
#[test]
fn escape_mid_placement_cancels_the_pending_parameter() {
    let mut h = harness("CanvasLinearEscape");
    let point_rect = h.get_by_role_and_label(Role::Button, "Point").rect();
    let linear = h
        .get_all_by_role_and_label(Role::Button, "Linear")
        .find(|n| (n.rect().left() - point_rect.left()).abs() < 2.0 && n.rect().top() < point_rect.top())
        .expect("the Block Authoring panel's own Linear tool button");
    linear.click();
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
