//! The Tool Sets palette's background menu (#U7): right-clicking the empty space below its tool
//! groups opens Hide Palette, which actually closes the panel.

use cadcraft_engine::Session;
use cadcraft_ui_egui::docking::Panel;
use cadcraft_ui_egui::{CadApp, Services, palettes, shortcut_menus};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    Harness::builder().with_size(vec2(260.0, 1600.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            shortcut_menus::palette(app, ui, palettes::toolsets, shortcut_menus::toolsets_entries);
        },
        app,
    )
}

/// Right-clicking well below the Drafting/Modeling tool groups opens the new background menu
/// (not any tool button's own behaviour), and Hide Palette actually closes Tool Sets.
#[test]
fn background_right_click_opens_hide_palette_and_it_closes_toolsets() {
    let app = CadApp::new(Session::default(), Services::default());
    assert!(app.ui.docking.layout.contains(&Panel::ToolSets));

    let mut h = harness(app);
    h.run_steps(4);

    let pos = egui::pos2(130.0, 1560.0);
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(4);

    h.get_by_label("Hide Palette").click();
    h.run_steps(3);
    assert!(!h.state().ui.docking.layout.contains(&Panel::ToolSets), "Hide Palette actually closed the Tool Sets panel");
}
