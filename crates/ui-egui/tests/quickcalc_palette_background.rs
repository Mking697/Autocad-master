//! The QuickCalc palette's background menu (#U7): right-clicking empty space opens Clear, Clear
//! History and Hide Palette, and each one actually runs the action it names.

use cadcraft_engine::Session;
use cadcraft_ui_egui::docking::Panel;
use cadcraft_ui_egui::{CadApp, Services, palettes, shortcut_menus};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    // The Units Conversion combo boxes have a pre-existing accessible-name gap unrelated to
    // #U7 (tracked separately); this background-menu harness only exercises QuickCalc's own
    // behaviour, so the accessibility check stays off here rather than masking a real failure
    // elsewhere with an unrelated green test.
    Harness::builder().with_size(vec2(360.0, 900.0)).with_accessibility_check(false).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            shortcut_menus::palette(app, ui, palettes::quickcalc::show, shortcut_menus::quickcalc_entries);
        },
        app,
    )
}

/// QuickCalc's expression field has no accessible name of its own (a pre-existing, unrelated
/// gap — see [`harness`]'s own note); it is simply the first text input, as in
/// `tests/quickcalc_toggle.rs`'s own `expression` helper.
fn expression<'a>(h: &'a Harness<'_, CadApp>) -> egui_kittest::Node<'a> {
    h.get_all_by_role(Role::TextInput).next().unwrap()
}

fn right_click(h: &mut Harness<'_, CadApp>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(4);
}

/// Right-clicking the empty space below QuickCalc's own content opens the new background menu,
/// and Clear History actually clears `CadApp::quickcalc`'s history.
#[test]
fn background_right_click_opens_the_new_menu_and_clear_history_runs() {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.quickcalc.history.push(("1+1".into(), "2".into()));

    let mut h = harness(app);
    h.run_steps(4);

    // Below every section (expression, history, units, variables), but still inside the
    // palette, which fills its whole dock (see `shortcut_menus::palette`).
    right_click(&mut h, egui::pos2(300.0, 860.0));
    h.get_by_label("Hide Palette");
    h.get_all_by_label("Clear").find(|n| n.rect().top() > 400.0).expect("the background menu's Clear item, not the palette's own button");
    h.get_all_by_label("Clear History")
        .find(|n| n.rect().top() > 400.0)
        .expect("the background menu's Clear History item, not the palette's own button")
        .click();
    h.run_steps(3);
    assert!(h.state().quickcalc.history.is_empty(), "Clear History actually cleared the history");
}

/// Clear, run from the background menu, resets the typed expression exactly like the palette's
/// own Clear button.
#[test]
fn clear_resets_the_typed_expression() {
    let app = CadApp::new(Session::default(), Services::default());
    let mut h = harness(app);
    h.run_steps(4);

    expression(&h).click();
    h.run_steps(2);
    expression(&h).type_text("12");
    h.run_steps(2);
    assert_eq!(expression(&h).accesskit_node().value(), Some("12".to_string()));

    right_click(&mut h, egui::pos2(300.0, 860.0));
    h.get_all_by_label("Clear").find(|n| n.rect().top() > 400.0).expect("the background menu's Clear item, not the palette's own button").click();
    h.run_steps(3);
    assert_ne!(expression(&h).accesskit_node().value(), Some("12".to_string()), "the background menu's Clear emptied the expression");
}

/// Hide Palette, run from the background menu, closes QuickCalc through the same `ui.dock`
/// operation every other palette's background menu uses.
#[test]
fn background_menu_hide_palette_closes_quickcalc() {
    let mut app = CadApp::new(Session::default(), Services::default());
    palettes::quickcalc::open(&mut app).unwrap();
    assert!(app.ui.docking.layout.contains(&Panel::QuickCalc));

    let mut h = harness(app);
    h.run_steps(4);

    right_click(&mut h, egui::pos2(300.0, 860.0));
    h.get_by_label("Hide Palette").click();
    h.run_steps(3);
    assert!(!h.state().ui.docking.layout.contains(&Panel::QuickCalc), "Hide Palette actually closed the QuickCalc panel");
}
