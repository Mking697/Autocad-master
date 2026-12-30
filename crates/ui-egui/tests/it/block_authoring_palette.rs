//! BEDIT owns an on-demand dock panel; its buttons use the actual interactive commands.
use cadcraft_engine::{
    Input, Session,
    blockedit::{PendingAction, PendingParam},
};
use cadcraft_ui_egui::{CadApp, Services, UiState, docking::Panel};
use egui::{Event, Modifiers, PointerButton, accesskit::Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.in_window_menu = false;
    app.integrated_titlebar = true;
    app.run("bedit", json!({"name":"PaletteBlock", "create":true})).unwrap();
    let mut h = Harness::builder().with_size(vec2(1280.0, 2200.0)).build_ui_state(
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
    assert_eq!(action.rows, vec![vec!["0".to_string(), "State1".to_string()], vec!["8".to_string(), "State3".to_string()]]);
    assert_eq!(action.name, "SizeLookup");
    h.state_mut().session.execute("bsave", &json!({})).unwrap();
    assert!(!h.state().session.state().unwrap().block_unsaved());
}

#[test]
fn saved_lookup_table_button_edits_reopened_graph_without_new_nodes() {
    let mut h = harness();
    h.state_mut().run("bparameter.lookup", json!({"at":[1,2]})).unwrap();
    h.state_mut().run("bactiontool", json!({"type":"lookup", "input":{"base":[0,0],"end":[4,0]},"rows":[["0","Small"],["4","Large"]]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save":true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name":"PaletteBlock"})).unwrap();
    h.run_steps(5);
    h.get_by_label("Actions").click();
    h.run_steps(3);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Row 2 output value").accesskit_node().value().as_deref(), Some("Large"));
    h.get_by_role_and_label(Role::TextInput, "Row 2 output value").set_text_value_accesskit("Huge");
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Save Table").click_accesskit();
    h.run_steps(3);
    let state = h.state().session.state().unwrap();
    let graph = cadcraft_doc::dynblock::dynamic_block(&state.doc, "PaletteBlock").unwrap();
    assert_eq!(graph.actions.len(), 1);
    assert_eq!(graph.parameters.len(), 2);
    assert!(matches!(&graph.actions[0].kind, cadcraft_doc::dynblock::ActionKind::Lookup { rows, .. } if rows[1][1] == "Huge"));
}

/// The states-list editor (Parameters tab, shown only while a Visibility parameter is pending
/// and unsaved) through its own real add/remove/rename/toggle buttons — not just the engine
/// command it calls. A single controlled line, placed with the JSON form's default two-state
/// pair, so a fresh harness has both a rename target and a visibility checkbox to click.
fn pending_visibility(h: &mut Harness<'static, CadApp>) -> String {
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [10.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut()
        .run(
            "bparameter.visibility",
            json!({
                "at": [1.0, 1.0],
                "handles": [handle.clone()],
                "states": [{"name": "Visible1", "visible": [handle.clone()]}, {"name": "Visible2", "visible": []}],
            }),
        )
        .unwrap();
    h.run_steps(3);
    handle
}

fn visibility_states(h: &Harness<'static, CadApp>) -> Vec<(String, Vec<String>)> {
    let be = h.state().session.state().unwrap().block_edit.as_ref().unwrap().clone();
    let Some(PendingParam::Visibility(p)) = &be.pending_param else { panic!("expected a pending Visibility parameter") };
    p.states.iter().map(|s| (s.name.clone(), s.visible.iter().map(|h| h.hex()).collect())).collect()
}

/// Select-all (Ctrl/Cmd+A) then type, replacing a TextEdit's whole contents — the same two-step
/// kittest can drive a real egui text field with, since `type_text` alone only appends at the
/// existing cursor position.
fn retype(h: &mut Harness<'static, CadApp>, node_index: usize, text: &str) {
    let pos = h.get_all_by_role(Role::TextInput).nth(node_index).expect("state name field").rect().center();
    h.event(Event::PointerMoved(pos));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(Event::Text(text.into()));
    h.run_steps(3);
}

#[test]
fn visibility_states_editor_add_remove_rename_and_toggle_through_real_buttons() {
    let mut h = harness();
    let handle = pending_visibility(&mut h);

    // The default pair starts exactly as the JSON form authored it.
    assert_eq!(visibility_states(&h), vec![("Visible1".to_string(), vec![handle.clone()]), ("Visible2".to_string(), vec![])]);

    // Toggle: check the second state's checkbox for the controlled handle on.
    let checkbox = h.get_all_by_label(&handle).nth(1).expect("Visible2's own checkbox");
    assert_eq!(checkbox.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
    checkbox.click();
    h.run_steps(3);
    assert_eq!(visibility_states(&h), vec![("Visible1".to_string(), vec![handle.clone()]), ("Visible2".to_string(), vec![handle.clone()])]);

    // Add: a third state appears, empty, past the sane-cap button staying enabled.
    h.get_by_label("Add state").click();
    h.run_steps(3);
    assert_eq!(
        visibility_states(&h),
        vec![("Visible1".to_string(), vec![handle.clone()]), ("Visible2".to_string(), vec![handle.clone()]), ("Visible3".to_string(), vec![]),]
    );

    // Rename: retype the first state's own name field.
    retype(&mut h, 0, "Shown");
    assert_eq!(visibility_states(&h)[0].0, "Shown");

    // Remove: the newly added third state goes away; the remaining pair is left untouched.
    let remove_buttons: Vec<_> = h.get_all_by_label("Remove").collect();
    assert_eq!(remove_buttons.len(), 3, "Remove is offered on every row while more than 2 states remain");
    remove_buttons.into_iter().next_back().unwrap().click();
    h.run_steps(3);
    assert_eq!(visibility_states(&h), vec![("Shown".to_string(), vec![handle.clone()]), ("Visible2".to_string(), vec![handle.clone()])]);

    // Down to 2 states: Remove disappears everywhere (the engine's own >= 2 floor), and the
    // Add button never fired an invalid request along the way.
    assert!(h.query_all_by_label("Remove").next().is_none());
}

/// A hostile rename (typing an empty name) is rejected by the engine and never panics; the
/// on-screen state list simply keeps its last valid value, matching the `bparameter.visibility.
/// states` command's own validation.
#[test]
fn visibility_states_editor_rejects_an_empty_rename_without_changing_the_saved_state() {
    let mut h = harness();
    let handle = pending_visibility(&mut h);
    retype(&mut h, 0, "");
    assert_eq!(visibility_states(&h), vec![("Visible1".to_string(), vec![handle.clone()]), ("Visible2".to_string(), vec![])]);
}

/// The "Preview state" combo box (Parameters tab, next to the states-list editor) actually
/// toggles the canvas's own `hidden_objects`, AutoCAD's Block Editor Visibility States ribbon
/// control: picking "Visible2" (which shows nothing) hides the controlled line, picking
/// "Visible1" (which shows it) shows it again, and "Show all" clears the preview — all through
/// the real combo box and selectable items, not the bare engine command.
#[test]
fn visibility_preview_combo_box_toggles_hidden_objects_through_real_clicks() {
    use cadcraft_doc::Handle;
    let mut h = harness();
    let handle = pending_visibility(&mut h);
    let handle_h = Handle::parse_hex(&handle).unwrap();

    let combo = h.get_by_role(Role::ComboBox);
    assert_eq!(combo.accesskit_node().value().as_deref(), Some("Show all"), "no preview chosen yet");
    combo.click();
    h.run_steps(2);
    h.get_by_label("Visible2").click();
    h.run_steps(3);

    assert!(h.state().session.doc().unwrap().hidden_objects.contains(&handle_h), "Visible2 shows nothing, so the controlled line is hidden");
    assert_eq!(h.get_by_role(Role::ComboBox).accesskit_node().value().as_deref(), Some("Visible2"));

    h.get_by_role(Role::ComboBox).click();
    h.run_steps(2);
    h.get_by_label("Visible1").click();
    h.run_steps(3);
    assert!(!h.state().session.doc().unwrap().hidden_objects.contains(&handle_h), "Visible1 shows the controlled line again");

    h.get_by_role(Role::ComboBox).click();
    h.run_steps(2);
    h.get_by_label("Show all").click();
    h.run_steps(3);
    assert!(h.state().session.doc().unwrap().hidden_objects.is_empty(), "clearing the preview shows everything");
    assert_eq!(h.get_by_role(Role::ComboBox).accesskit_node().value().as_deref(), Some("Show all"));
}

/// A saved block's Rotate action base-point connection (`bactiontool {node, baseConnection}`,
/// engine-only until now — see `cadcraft_doc::dynblock::ActionKind::Rotate`'s own doc comment)
/// gets a real Actions-tab combo box once the block is reopened: default "Fixed", pick a
/// parameter to make the pivot dependent on it, pick "Fixed" again to clear it. No new engine
/// code: this proves the already-existing `bactiontool` edit path through a real UI control
/// rather than hand-typed JSON, and that the change survives a BSAVE/BCLOSE/DXF round trip.
#[test]
fn saved_rotate_action_base_connection_combo_edits_reopened_graph_and_survives_a_round_trip() {
    let mut h = harness();
    h.state_mut().run("bparameter.rotation", json!({"base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [5.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("bactiontool", json!({"type": "rotate", "handles": [handle]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "PaletteBlock"})).unwrap();
    h.run_steps(5);
    h.get_by_label("Actions").click();
    h.run_steps(3);

    let (rotation_node, rotation_element) = {
        let state = h.state().session.state().unwrap();
        let graph = cadcraft_doc::dynblock::dynamic_block(&state.doc, "PaletteBlock").unwrap();
        let p = graph.parameters.iter().find(|p| matches!(p.kind, cadcraft_doc::dynblock::ParameterKind::Rotation { .. })).unwrap();
        (p.node, p.element.clone())
    };
    let pivot_label = format!("{rotation_element} (node {rotation_node})");

    let combo = h.get_by_role_and_label(Role::ComboBox, "Base point connection");
    assert_eq!(combo.accesskit_node().value().as_deref(), Some("Fixed"), "no connection authored yet");
    combo.click();
    h.run_steps(2);
    h.get_by_label(pivot_label.as_str()).click();
    h.run_steps(3);

    {
        let state = h.state().session.state().unwrap();
        let graph = cadcraft_doc::dynblock::dynamic_block(&state.doc, "PaletteBlock").unwrap();
        let rotate = graph.actions.iter().find(|a| matches!(a.kind, cadcraft_doc::dynblock::ActionKind::Rotate { .. })).unwrap();
        assert!(
            matches!(rotate.kind, cadcraft_doc::dynblock::ActionKind::Rotate { base_connection, .. } if base_connection == Some(rotation_node)),
            "the combo's own selection committed a real baseConnection edit, got {:?}",
            rotate.kind
        );
    }
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Base point connection").accesskit_node().value().as_deref(), Some(pivot_label.as_str()));

    // Round trip through a real BCLOSE/BEDIT reopen: the edit is a saved document change (it
    // went through `edited_action_fields`'s own `ForeignObject` write, the same path the saved
    // Lookup editor above already proves persists across a close), not UI-only state.
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "PaletteBlock"})).unwrap();
    h.run_steps(5);
    let state = h.state().session.state().unwrap();
    let graph = cadcraft_doc::dynblock::dynamic_block(&state.doc, "PaletteBlock").unwrap();
    let rotate = graph.actions.iter().find(|a| matches!(a.kind, cadcraft_doc::dynblock::ActionKind::Rotate { .. })).unwrap();
    assert!(matches!(rotate.kind, cadcraft_doc::dynblock::ActionKind::Rotate { base_connection, .. } if base_connection == Some(rotation_node)));
    h.get_by_label("Actions").click();
    h.run_steps(3);

    // Clearing it back to "Fixed" through the combo removes the connection again.
    h.get_by_role_and_label(Role::ComboBox, "Base point connection").click();
    h.run_steps(2);
    h.get_by_label("Fixed").click();
    h.run_steps(3);
    let state = h.state().session.state().unwrap();
    let graph = cadcraft_doc::dynblock::dynamic_block(&state.doc, "PaletteBlock").unwrap();
    let rotate = graph.actions.iter().find(|a| matches!(a.kind, cadcraft_doc::dynblock::ActionKind::Rotate { .. })).unwrap();
    assert!(
        matches!(rotate.kind, cadcraft_doc::dynblock::ActionKind::Rotate { base_connection: None, .. }),
        "selecting Fixed again cleared the connection, got {:?}",
        rotate.kind
    );
}
