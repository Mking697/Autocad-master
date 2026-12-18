//! End-to-end UI coverage for the layout tab's right-click menu (inline rename, Select All
//! Layouts) and the command line's right-click Paste, clicking real widgets through
//! `egui_kittest` rather than calling the menu functions directly (see `shortcut_menus.rs` for
//! the logic-level coverage of every item, and `layout.rs`/`layout_move_dialog.rs` for the
//! engine and dialog coverage of Move or Copy).

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness() -> Harness<'static, CadApp> {
    let app = CadApp::new(Session::new(), Services::default());
    let mut h = Harness::builder().with_size(vec2(1280.0, 760.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

/// Right-clicking a layout tab and choosing "Rename Layout" turns the tab itself into an
/// editable field; typing a new name and pressing Enter renames the layout (#U7).
#[test]
fn renaming_a_layout_tab_in_place_through_its_context_menu() {
    let mut h = harness();
    h.get_by_role_and_label(Role::Tab, "Layout1").click_secondary();
    h.run_steps(3);
    h.get_by_label("Rename Layout").click();
    h.run_steps(3);
    // The tab is now an editable text field, not a plain Tab label.
    assert!(h.query_by_role_and_label(Role::Tab, "Layout1").is_none(), "the label is replaced by a text field");

    // The field opens with the old name selected, so typing replaces it outright.
    for ch in "Sheet A".chars() {
        h.event(egui::Event::Text(ch.to_string()));
    }
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);

    let names: Vec<String> = h.state().session.doc().unwrap().layouts.iter().map(|l| l.name.clone()).collect();
    assert!(names.contains(&"Sheet A".to_string()), "{names:?}");
    assert!(!names.contains(&"Layout1".to_string()), "{names:?}");
    // The renamed tab is selectable again under its new name.
    assert!(h.query_by_role_and_label(Role::Tab, "Sheet A").is_some());
}

/// Select All Layouts (chosen from any layout tab's menu) highlights every layout tab, visible
/// as every one of them getting the same fill the active tab gets.
#[test]
fn select_all_layouts_highlights_every_layout_tab() {
    let mut h = harness();
    h.state_mut().run("layout.new", serde_json::json!({})).unwrap();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Tab, "Layout1").click_secondary();
    h.run_steps(3);
    h.get_by_label("Select All Layouts").click();
    h.run_steps(3);
    let mut selection = h.state().layout_selection.clone();
    selection.sort();
    let mut expected: Vec<String> = h.state().session.doc().unwrap().layouts.iter().map(|l| l.name.clone()).collect();
    expected.sort();
    assert_eq!(selection, expected);

    // Clicking a single tab to switch to it drops the multi-selection.
    h.get_by_role_and_label(Role::Tab, "Layout2").click();
    h.run_steps(3);
    assert!(h.state().layout_selection.is_empty());
}

/// Right-clicking the command line and choosing Paste asks the OS clipboard for text
/// (`ViewportCommand::RequestPaste`); when it arrives it lands in the command line's buffer
/// instead of running PASTECLIP on the drawing (#U7).
#[test]
fn command_line_paste_fills_the_buffer_not_the_drawing_clipboard() {
    let mut h = harness();
    // The command line sits centred near the bottom of the canvas (see `cmdline::show`).
    let canvas = h.state().canvas.rect.unwrap_or(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 700.0)));
    let at = egui::pos2(canvas.center().x, canvas.bottom() - 20.0);
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::default() });
    }
    h.run_steps(3);
    h.get_by_label("Paste").click();
    h.run_steps(1);
    assert!(h.state().cmd.pending_paste, "Paste asked for the clipboard and is waiting for it");

    // The backend delivers the paste as an ordinary event on a later frame.
    h.event(egui::Event::Paste("hello from the clipboard".into()));
    h.run_steps(2);
    assert_eq!(h.state().cmd.buffer, "hello from the clipboard");
    assert!(!h.state().cmd.pending_paste);
    assert_ne!(h.state().session.running.as_ref().map(|r| r.id.as_str()), Some("pasteclip"), "the paste stayed on the command line");
}
