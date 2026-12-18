//! BEDIT owns an on-demand dock panel; its buttons use the actual interactive commands.
use cadcraft_engine::{
    Input, Session,
    blockedit::{PendingAction, PendingParam},
};
use cadcraft_ui_egui::{CadApp, Services, UiState, docking::Panel};
use egui::{accesskit::Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.in_window_menu = false;
    app.integrated_titlebar = true;
    app.run("bedit", json!({"name":"PaletteBlock", "create":true})).unwrap();
    let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

#[test]
fn editor_opens_dockable_palette_and_closing_it_stays_closed_until_explicit_reopen() {
    let mut h = harness();
    if let Ok(directory) = std::env::var("CRAFT_UI_DOCKING_DIR") {
        std::fs::create_dir_all(&directory).unwrap();
        h.render().unwrap().save(format!("{directory}/block-authoring-palette.png")).unwrap();
    }
    let workspace = &h.state().ui.docking;
    assert!(workspace.layout.contains(&Panel::BlockAuthoring));
    assert!(workspace.layout.floating.is_empty());
    assert_eq!(workspace.layout.location(&Panel::BlockAuthoring).unwrap().anchor, Some(Panel::Properties));
    h.state_mut().run("ui.dock", json!({"operation":"close", "panel":"blockAuthoring"})).unwrap();
    h.run_steps(4);
    assert!(!h.state().ui.docking.layout.contains(&Panel::BlockAuthoring), "a close must not auto-reopen each frame");
    h.state_mut().run("ui.panel.blockauthoring", json!({})).unwrap();
    h.run_steps(3);
    assert!(h.state().ui.docking.layout.contains(&Panel::BlockAuthoring));
    // The tab and dock arrangement persist in the same UI state as the other palettes.
    h.get_by_label("Actions").click();
    h.run_steps(3);
    let saved = serde_json::to_string(&h.state().ui).unwrap();
    let restored: UiState = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored.authoring_tab, cadcraft_ui_egui::authoring_palette::Tab::Actions);
    assert!(restored.docking.layout.contains(&Panel::BlockAuthoring));
    h.state_mut().run("ui.dock.reset", json!({})).unwrap();
    h.run_steps(3);
    assert!(h.state().ui.docking.layout.contains(&Panel::BlockAuthoring), "reset retains the editor's palette");
    h.state_mut().run("bclose", json!({"save":false})).unwrap();
    h.run_steps(4);
    assert!(!h.state().ui.docking.layout.contains(&Panel::BlockAuthoring));
    assert!(h.state_mut().run("ui.panel.blockauthoring", json!({})).is_err());
}

#[test]
fn restored_editor_palette_is_hidden_when_the_drawing_is_not_in_bedit() {
    let state = harness().state().ui.clone();
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui = state;
    app.ui.in_window_menu = false;
    app.integrated_titlebar = true;
    let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    assert!(!h.state().ui.docking.layout.contains(&Panel::BlockAuthoring));
}

#[test]
fn parameter_and_action_tabs_start_existing_prompt_machines() {
    let mut h = harness();
    // "Linear" also appears in the drafting Dimension tools, so check the uniquely named
    // authoring buttons here and exercise actual dispatch below.
    for label in ["Point", "Rotation", "XY", "Polar", "Flip", "Alignment", "Base Point", "Lookup", "Visibility"] {
        let button = h.get_by_role_and_label(Role::Button, label);
        assert!(!button.accesskit_node().is_disabled(), "{label} must be an interactive parameter tool");
    }
    h.get_by_role_and_label(Role::Button, "Point").click();
    h.run_steps(3);
    assert_eq!(h.state().session.running.as_ref().map(|run| run.id.as_str()), Some("bparameter.point"));
    assert!(h.state().session.state().unwrap().block_edit.as_ref().unwrap().pending_param.is_none());
    assert_eq!(h.state_mut().cmdline("1,2"), None);
    assert!(matches!(h.state().session.state().unwrap().block_edit.as_ref().unwrap().pending_param, Some(PendingParam::Point(_))));
    h.state_mut().run("line", json!({"points":[[0,0],[10,0]]})).unwrap();
    let line = h.state().session.doc().unwrap().model.last().unwrap().handle;
    h.get_by_label("Actions").click();
    h.run_steps(3);
    let button = h.get_by_role_and_label(Role::Button, "Move Action");
    assert!(!button.accesskit_node().is_disabled());
    button.click();
    h.run_steps(3);
    assert_eq!(h.state().session.running.as_ref().map(|run| run.id.as_str()), Some("bactiontool"));
    h.state_mut().session.input(Input::Pick(vec![line])).unwrap();
    h.state_mut().session.input(Input::Enter).unwrap();
    assert!(matches!(h.state().session.state().unwrap().block_edit.as_ref().unwrap().pending_action, Some(PendingAction::Move(_))));
    h.run_steps(3);
    assert!(h.get_by_role_and_label(Role::Button, "Move Action").accesskit_node().is_disabled());
    // A fresh editor is needed for another parameter; the pending Point belongs to
    // this editing session until it is saved/closed.
    let mut h = harness();
    h.get_by_role_and_label(Role::Button, "Base Point").click();
    h.run_steps(2);
    assert_eq!(h.state().session.running.as_ref().map(|run| run.id.as_str()), Some("bparameter.basepoint"));
    assert_eq!(h.state_mut().cmdline("3,4"), None);
    h.get_by_label("Actions").click();
    h.run_steps(3);
    assert!(h.get_by_role_and_label(Role::Button, "Action Tool").accesskit_node().is_disabled());
}

/// The Lookup action's row editor: placing a Lookup parameter, pairing it with a Lookup action
/// (two point picks, same as the interactive engine test), then exercising the actual
/// add-row/remove-row/edit-cell/Save Table buttons the Actions tab now shows. The row editor's
/// own buttons/fields are driven through `click_accesskit()`/`set_text_value_accesskit()` (an
/// `accesskit::Action::Click`/`SetValue`, the same path assistive tech uses) rather than a
/// simulated pointer click: those controls sit deep in a docked, scrolled panel, where a raw
/// pointer event's absolute position is unreliable in this harness, unlike the panel's own
/// top-level tab/parameter buttons above (already exercised with ordinary `click()` elsewhere in
/// this file). Saving commits the edited table to the engine's pending Lookup action in place
/// (no re-picked points); the real DXF round trip for this same edit is covered at the engine
/// level (`crates/engine/tests/bactiontool_interactive.rs`'s own in-place-edit tests).
#[test]
fn lookup_action_row_editor_add_remove_edit_and_save_table_update_the_pending_action() {
    let mut h = harness();
    h.get_by_role_and_label(Role::Button, "Lookup").click();
    h.run_steps(3);
    assert_eq!(h.state().session.running.as_ref().map(|run| run.id.as_str()), Some("bparameter.lookup"));
    assert_eq!(h.state_mut().cmdline("0,-2"), None);
    h.get_by_label("Actions").click();
    h.run_steps(3);
    let button = h.get_by_role_and_label(Role::Button, "Lookup Table");
    assert!(!button.accesskit_node().is_disabled());
    button.click_accesskit();
    h.run_steps(3);
    assert_eq!(h.state().session.running.as_ref().map(|run| run.id.as_str()), Some("bactiontool"));
    assert_eq!(h.state_mut().cmdline("0,0"), None);
    assert_eq!(h.state_mut().cmdline("4,0"), None);
    h.run_steps(3);
    assert!(
        matches!(h.state().session.state().unwrap().block_edit.as_ref().unwrap().pending_action, Some(PendingAction::Lookup(_))),
        "the two point picks authored the minimal default table"
    );
    // The row editor now shows the minimal default table: 0 -> State1, 4 -> State2.
    let input_row1 = h.get_by_role_and_label(Role::TextInput, "Row 1 input value");
    assert_eq!(input_row1.accesskit_node().value().as_deref(), Some("0"));
    // Add Row: a third, empty row appears.
    h.get_by_role_and_label(Role::Button, "Add Row").click_accesskit();
    h.run_steps(3);
    let row3_input = h.get_by_role_and_label(Role::TextInput, "Row 3 input value");
    assert_eq!(row3_input.accesskit_node().value().as_deref(), Some(""));
    row3_input.set_text_value_accesskit("8");
    h.run_steps(2);
    let row3_output = h.get_by_role_and_label(Role::TextInput, "Row 3 output value");
    row3_output.set_text_value_accesskit("State3");
    h.run_steps(2);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Row 3 input value").accesskit_node().value().as_deref(), Some("8"));
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Row 3 output value").accesskit_node().value().as_deref(), Some("State3"));
    // Remove row 2 ("4" -> "State2"), leaving row 1 and the edited former row 3.
    h.get_by_role_and_label(Role::Button, "Remove row 2").click_accesskit();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::TextInput, "Row 3 input value").is_none(), "only two rows remain after removal");
    // Edit the action's own name too.
    h.get_by_label("Action name").set_text_value_accesskit("SizeLookup");
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Save Table").click_accesskit();
    h.run_steps(4);
    let be = h.state().session.state().unwrap().block_edit.clone().unwrap();
    let Some(PendingAction::Lookup(action)) = &be.pending_action else { panic!("expected a pending Lookup action") };
    assert_eq!(action.rows, vec![("0".to_string(), "State1".to_string()), ("8".to_string(), "State3".to_string())]);
    assert_eq!(action.name, "SizeLookup");
    h.state_mut().session.execute("bsave", &json!({})).unwrap();
    assert!(!h.state().session.state().unwrap().block_unsaved());
}
