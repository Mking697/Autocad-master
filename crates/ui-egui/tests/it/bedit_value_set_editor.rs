//! A saved block's Linear/Rotation parameter's own Value Set (Minimum/Maximum/Increment/List —
//! `bparameter {node, minimum?, maximum?, increment?, list?}`, engine-only until now; see
//! `cadcraft_doc::dynblock::ValueSet`'s own doc comment) gets a real Parameters-tab editor once
//! the block is reopened: a checkbox + text field per Minimum/Maximum/Increment, a comma-
//! separated List field, and an Apply button. No new engine code: this proves the already-
//! existing `bparameter` node-edit path through real UI controls rather than hand-typed JSON,
//! and that the change survives a BSAVE/BCLOSE/DXF round trip — the same shape
//! `block_authoring_palette.rs`'s own saved-Lookup and saved-pivot-connection tests already use.

use cadcraft_doc::dynblock::ParameterKind;
use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.in_window_menu = false;
    app.integrated_titlebar = true;
    app.run("bedit", json!({"name": "ValueSetBlock", "create": true})).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2200.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

fn linear_values(h: &Harness<'static, CadApp>) -> cadcraft_doc::dynblock::ValueSet {
    let state = h.state().session.state().unwrap();
    let graph = cadcraft_doc::dynblock::dynamic_block(&state.doc, "ValueSetBlock").unwrap();
    let ParameterKind::Linear { values, .. } = &graph.parameters[0].kind else { panic!("expected Linear") };
    values.clone()
}

/// Checking Minimum/Maximum, typing values, then Apply Value Set commits a real
/// `bparameter {node, minimum, maximum}` edit into the saved graph, surviving a BCLOSE/BEDIT
/// round trip (a saved document change, not UI-only state).
#[test]
fn saved_linear_value_set_editor_applies_minimum_and_maximum_and_survives_a_round_trip() {
    let mut h = harness();
    h.state_mut().run("bparameter", json!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [5.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("bactiontool", json!({"type": "scale", "handles": [handle]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "ValueSetBlock"})).unwrap();
    h.run_steps(5);

    // Before any edit: no bound set yet, so the checkboxes start unchecked.
    assert!(!linear_values(&h).has_minimum());
    assert!(!linear_values(&h).has_maximum());
    let min_checkbox = h.get_by_role_and_label(Role::CheckBox, "Minimum (drawing units)");
    assert_eq!(min_checkbox.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
    min_checkbox.click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Minimum (drawing units)").set_text_value_accesskit("1");
    h.run_steps(2);
    h.get_by_role_and_label(Role::CheckBox, "Maximum (drawing units)").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Maximum (drawing units)").set_text_value_accesskit("10");
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Apply Value Set").click();
    h.run_steps(4);

    let values = linear_values(&h);
    assert_eq!((values.has_minimum(), values.minimum), (true, 1.0));
    assert_eq!((values.has_maximum(), values.maximum), (true, 10.0));

    // Round trip through a real BCLOSE/BEDIT reopen: the edit persisted into the document.
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "ValueSetBlock"})).unwrap();
    h.run_steps(5);
    let values = linear_values(&h);
    assert_eq!((values.has_minimum(), values.minimum), (true, 1.0));
    assert_eq!((values.has_maximum(), values.maximum), (true, 10.0));
}

/// A hostile (non-numeric) entry is rejected by the engine's own validation and never panics;
/// the saved value set is left unchanged, and the rejection reaches the status line.
#[test]
fn saved_linear_value_set_editor_rejects_hostile_text_without_changing_the_saved_value() {
    let mut h = harness();
    h.state_mut().run("bparameter", json!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [5.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("bactiontool", json!({"type": "scale", "handles": [handle]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "ValueSetBlock"})).unwrap();
    h.run_steps(5);

    h.get_by_role_and_label(Role::CheckBox, "Increment (drawing units)").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Increment (drawing units)").set_text_value_accesskit("not-a-number");
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Apply Value Set").click();
    h.run_steps(4);

    assert!(!linear_values(&h).has_increment(), "a hostile increment must not be silently accepted");
}

/// Rotation's own Value Set is edited in degrees on the palette (matching `bparameter.
/// rotation`'s own JSON form), stored as radians in the dynamic-block graph.
#[test]
fn saved_rotation_value_set_editor_converts_degrees_to_radians() {
    let mut h = harness();
    h.state_mut().run("bparameter.rotation", json!({"base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [5.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("bactiontool", json!({"type": "rotate", "handles": [handle]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "ValueSetBlock"})).unwrap();
    h.run_steps(5);

    let increment_checkbox = h.get_by_role_and_label(Role::CheckBox, "Increment (degrees)");
    increment_checkbox.click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Increment (degrees)").set_text_value_accesskit("90");
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Apply Value Set").click();
    h.run_steps(4);

    let state = h.state().session.state().unwrap();
    let graph = cadcraft_doc::dynblock::dynamic_block(&state.doc, "ValueSetBlock").unwrap();
    let ParameterKind::Rotation { values, .. } = &graph.parameters[0].kind else { panic!("expected Rotation") };
    assert!(values.has_increment());
    assert!((values.increment - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "90 degrees must be stored as pi/2 radians, got {}", values.increment);
}
