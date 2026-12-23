//! The Block Authoring palette's background menu (#U7): right-clicking empty space opens a
//! Place Parameter submenu of its own BPARAMETER* tools, Action Tool, and Hide Palette, and each
//! one actually dispatches the command it names.

use cadcraft_engine::Session;
use cadcraft_ui_egui::docking::Panel;
use cadcraft_ui_egui::{CadApp, Services, authoring_palette, docking, shortcut_menus};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    Harness::builder().with_size(vec2(300.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            shortcut_menus::palette(app, ui, authoring_palette::show, shortcut_menus::authoring_entries);
        },
        app,
    )
}

fn right_click(h: &mut Harness<'_, CadApp>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(4);
}

/// With BEDIT open, right-clicking empty space below the Parameters tab's own tool buttons opens
/// Place Parameter, and choosing Point from it actually starts `bparameter.point` the same way
/// the tool button does.
#[test]
fn background_right_click_place_parameter_starts_the_real_command() {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.run("bedit", json!({ "name": "<Current Drawing>" })).unwrap();
    assert!(app.session.state().unwrap().block_edit.is_some());

    let mut h = harness(app);
    h.run_steps(4);

    right_click(&mut h, egui::pos2(280.0, 870.0));
    h.get_by_label("Hide Palette");
    h.get_by_label("Place Parameter").click();
    h.run_steps(2);
    h.get_all_by_label("Point").find(|n| n.rect().top() > 400.0).expect("the submenu's Point item, not the Parameters tab's own button").click();
    h.run_steps(3);

    assert_eq!(h.state().session.running.as_ref().map(|r| r.id.as_str()), Some("bparameter.point"), "Point actually started bparameter.point");
}

/// With no Block Editor open, the parameter tools are listed but disabled (same rule as the
/// palette's own buttons, driven by each command's `enabled`), and Action Tool is disabled
/// without a pending parameter -- but Hide Palette still works.
#[test]
fn background_menu_disables_tools_outside_bedit_but_hide_palette_still_works() {
    let mut app = CadApp::new(Session::default(), Services::default());
    docking::command(&mut app, false, &json!({ "operation": "open", "panel": "blockAuthoring" })).unwrap();
    assert!(app.ui.docking.layout.contains(&Panel::BlockAuthoring));

    let mut h = harness(app);
    h.run_steps(4);

    right_click(&mut h, egui::pos2(280.0, 870.0));
    h.get_by_label("Place Parameter").click();
    h.run_steps(2);
    assert!(h.get_by_label("Point").accesskit_node().is_disabled(), "Point is disabled outside BEDIT, same as the palette's own button");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    right_click(&mut h, egui::pos2(280.0, 870.0));
    assert!(
        h.get_by_label("Action Tool").accesskit_node().is_disabled(),
        "Action Tool needs a pending parameter first, same as the palette's own button"
    );
    h.get_by_label("Hide Palette").click();
    h.run_steps(3);
    assert!(!h.state().ui.docking.layout.contains(&Panel::BlockAuthoring), "Hide Palette actually closed the Block Authoring panel");
}
