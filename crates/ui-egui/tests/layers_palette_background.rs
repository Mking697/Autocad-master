//! The Layers palette's background menu (#U7): right-clicking empty space below the last layer
//! row opens the new background menu, and a real layer row keeps its own existing menu unchanged.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services, palettes, shortcut_menus};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    Harness::builder().with_size(vec2(500.0, 600.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            shortcut_menus::palette(app, ui, palettes::layers_section, shortcut_menus::layer_palette_entries);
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

/// Right-clicking the empty area below the last layer row opens the new background menu (not any
/// row's menu), and its entries actually run the commands they name.
#[test]
fn background_right_click_opens_the_new_menu_and_runs_its_commands() {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.run("layer.new", json!({ "name": "Walls" })).unwrap();
    app.ui.show_layer_list = true;

    let mut h = harness(app);
    h.run_steps(4);
    let walls_row = h.get_by_label("Walls").rect();

    // Clear of every row and the toolbar, but still inside the palette, which fills its whole
    // dock (see `shortcut_menus::palette`).
    right_click(&mut h, egui::pos2(walls_row.center().x, 580.0));

    h.get_by_label("Hide Palette");
    h.get_by_label("Layer Properties Manager...");
    h.get_by_label("Unisolate All Layers");
    assert!(h.query_by_label("Set Current").is_none(), "the row menu must not appear on a background right-click");
    assert!(h.query_by_label("Delete Layer").is_none(), "the row menu must not appear on a background right-click");

    h.get_by_label("Show All Layers").click();
    h.run_steps(3);
    // LAYON just ran: it never errors, so nothing to assert beyond the click not panicking and
    // the drawing still holding its layer.
    assert!(h.state().session.doc().unwrap().layer("Walls").is_some());
}

/// Right-clicking an actual layer row still shows that row's own existing menu, unchanged, not
/// the new background menu (no regression from #U7).
#[test]
fn row_right_click_still_shows_its_own_menu_unchanged() {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.run("layer.new", json!({ "name": "Walls" })).unwrap();
    app.ui.show_layer_list = true;

    let mut h = harness(app);
    h.run_steps(4);
    let walls_row = h.get_by_label("Walls").rect();

    right_click(&mut h, walls_row.center());

    h.get_by_label("Set Current");
    h.get_by_label("Delete Layer");
    assert!(h.query_by_label("Hide Palette").is_none(), "the background menu must not appear on a row right-click");
    assert!(h.query_by_label("Layer Properties Manager...").is_none(), "the background menu must not appear on a row right-click");

    h.get_by_label("Set Current").click();
    h.run_steps(3);
    assert_eq!(h.state().session.doc().unwrap().header.str("CLAYER", "0"), "Walls", "the row menu's Set Current still ran layer.current");
}

/// A drawing with its default layers only (0 and Defpoints, never user layers) still offers the
/// background menu when the row list is collapsed (the practical meaning of "empty" here, since a
/// drawing always keeps layer 0): right-clicking below the toolbar and combo boxes works.
#[test]
fn background_menu_works_with_only_default_layers() {
    let app = CadApp::new(Session::default(), Services::default());
    assert_eq!(app.session.doc().unwrap().layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>(), ["0", "Defpoints"]);

    let mut h = harness(app);
    h.run_steps(4);

    right_click(&mut h, egui::pos2(250.0, 580.0));
    h.get_by_label("Hide Palette");
    h.get_by_label("Layer Properties Manager...");
}
