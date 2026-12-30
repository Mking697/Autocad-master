//! Real pointer-driven UI for the Block Authoring Palette's 3 general graph-editing engine
//! commands — `bparameter.remove`, `bactiontool.remove`, `bactiontool.rewire`
//! (`crates/engine/src/cmd/blocks/bparam.rs`, backed by `cadcraft_doc::dynblock::edit`) — wired
//! into real "Remove"/"Connected parameter" controls (`authoring_palette.rs`'s "Saved
//! parameters"/"Saved actions" sections), mirroring `bedit_value_set_editor.rs`'s and
//! `block_authoring_palette.rs`'s own saved-node-editor test style exactly: build a real block
//! through engine commands, click real widgets through `egui_kittest`, then read the saved
//! graph back to prove the engine actually committed the change.

use cadcraft_doc::dynblock::{ActionKind, ParameterKind};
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
    app.run("bedit", json!({"name": "RemoveRewireBlock", "create": true})).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2400.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

fn graph(h: &Harness<'_, CadApp>) -> cadcraft_doc::dynblock::DynamicBlock {
    let state = h.state().session.state().unwrap();
    cadcraft_doc::dynblock::dynamic_block(&state.doc, "RemoveRewireBlock").unwrap()
}

fn goto_actions_tab(h: &mut Harness<'_, CadApp>) {
    h.get_by_label("Actions").click();
    h.run_steps(3);
}

/// A Point parameter with no paired action: its "Remove node N" button removes it at once, no
/// confirmation dialog at all (there is nothing to cascade).
#[test]
fn removing_a_parameter_with_no_dependents_removes_it_immediately() {
    let mut h = harness();
    h.state_mut().run("bparameter.point", json!({"at": [1.0, 2.0]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "RemoveRewireBlock"})).unwrap();
    h.run_steps(5);

    let node = graph(&h).parameters[0].node;
    assert!(h.state().remove_param_confirm.is_none());

    h.get_by_role_and_label(Role::Button, format!("Remove node {node}").as_str()).click();
    h.run_steps(4);

    assert!(h.state().remove_param_confirm.is_none(), "no dependents: no confirmation dialog ever opens");
    assert!(graph(&h).parameters.is_empty(), "the parameter was removed from the saved graph");
}

/// A Linear parameter paired with a Scale action: clicking "Remove node N" opens the real
/// confirmation dialog naming the dependent Scale action; Cancel changes nothing; clicking
/// again and choosing "Remove with dependents" removes both the parameter and the action
/// together, through the real engine `cascade: true` path.
#[test]
fn removing_a_parameter_with_dependents_confirms_then_cascades_or_cancels() {
    let mut h = harness();
    h.state_mut().run("bparameter", json!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [5.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("bactiontool", json!({"type": "scale", "handles": [handle]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "RemoveRewireBlock"})).unwrap();
    h.run_steps(5);

    let g = graph(&h);
    let param_node = g.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).unwrap().node;
    let action_node = g.actions.iter().find(|a| matches!(a.kind, ActionKind::Scale { .. })).unwrap().node;

    h.get_by_role_and_label(Role::Button, format!("Remove node {param_node}").as_str()).click();
    h.run_steps(4);

    let confirm = h.state().remove_param_confirm.clone().expect("a dependent action opens the confirmation dialog");
    assert_eq!(confirm.node, param_node);
    assert_eq!(confirm.dependents, vec![(action_node, "Scale1".to_string())]);

    // Cancel: the dialog closes and nothing in the saved graph changed.
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(4);
    assert!(h.state().remove_param_confirm.is_none());
    let g = graph(&h);
    assert!(g.parameters.iter().any(|p| p.node == param_node), "Cancel must not remove the parameter");
    assert!(g.actions.iter().any(|a| a.node == action_node), "Cancel must not remove the dependent action");

    // Click Remove again, this time confirm "Remove with dependents": both go away together.
    h.get_by_role_and_label(Role::Button, format!("Remove node {param_node}").as_str()).click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::Button, "Remove with dependents").click();
    h.run_steps(4);

    assert!(h.state().remove_param_confirm.is_none());
    let g = graph(&h);
    assert!(g.parameters.iter().all(|p| p.node != param_node), "the parameter is gone");
    assert!(g.actions.iter().all(|a| a.node != action_node), "the dependent Scale action is gone too");
}

/// A saved Stretch action's own "Remove node N" button (Actions tab) removes it through
/// `bactiontool.remove`, leaving its paired parameter untouched (no cascade is possible for an
/// action — nothing else can depend on it).
#[test]
fn removing_an_action_removes_it_and_leaves_its_parameter() {
    let mut h = harness();
    h.state_mut().run("bparameter", json!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [5.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("bactiontool", json!({"type": "stretch", "handles": [handle], "frame": [[-1.0, -1.0], [3.0, 1.0]]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "RemoveRewireBlock"})).unwrap();
    h.run_steps(5);
    goto_actions_tab(&mut h);

    let g = graph(&h);
    let param_node = g.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).unwrap().node;
    let action_node = g.actions.iter().find(|a| matches!(a.kind, ActionKind::Stretch { .. })).unwrap().node;

    h.get_by_role_and_label(Role::Button, format!("Remove node {action_node}").as_str()).click();
    h.run_steps(4);

    let g = graph(&h);
    assert!(g.actions.iter().all(|a| a.node != action_node), "the action was removed");
    assert!(g.parameters.iter().any(|p| p.node == param_node), "its parameter is untouched");
}

/// A saved Rotate action's own "Connected parameter" combo (Actions tab): starts pre-selected
/// on the Rotation parameter it was authored with, lists a second, compatible Linear parameter
/// as an alternative, and picking it commits a real `bactiontool.rewire` edit — surviving a
/// BSAVE/BCLOSE reopen, the same persistence `block_authoring_palette.rs`'s own saved-pivot-
/// connection-combo test already proves for the sibling base-point combo.
#[test]
fn rotate_actions_connected_parameter_combo_rewires_and_survives_a_round_trip() {
    let mut h = harness();
    h.state_mut().run("bparameter.rotation", json!({"base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    let line = h.state_mut().run("line", json!({"points": [[0.0, 0.0], [5.0, 0.0]]})).unwrap();
    let handle = line["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("bactiontool", json!({"type": "rotate", "handles": [handle]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "RemoveRewireBlock"})).unwrap();
    // A second, separate Linear parameter with no action of its own — a rewire target.
    h.state_mut().run("bparameter", json!({"type": "linear", "base": [0.0, 0.0], "end": [9.0, 0.0]})).unwrap();
    h.state_mut().run("bsave", json!({})).unwrap();
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "RemoveRewireBlock"})).unwrap();
    h.run_steps(5);
    goto_actions_tab(&mut h);

    let g = graph(&h);
    let rotation = g.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Rotation { .. })).unwrap();
    let linear = g.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).unwrap();
    let rotate_node = g.actions.iter().find(|a| matches!(a.kind, ActionKind::Rotate { .. })).unwrap().node;
    let rotation_label = format!("{} (node {})", rotation.element, rotation.node);
    let linear_label = format!("{} (node {})", linear.element, linear.node);
    let linear_node = linear.node;

    // Two combo boxes are visible (the sibling base-point-connection combo defaults to
    // "Fixed"); the "Connected parameter" one is named distinctly for assistive tech.
    let combo = h.get_by_role_and_label(Role::ComboBox, "Connected parameter");
    assert_eq!(combo.accesskit_node().value().as_deref(), Some(rotation_label.as_str()), "starts on the authored Rotation parameter");
    combo.click();
    h.run_steps(2);
    h.get_by_label(linear_label.as_str()).click();
    h.run_steps(4);

    let rotate = graph(&h).actions.into_iter().find(|a| a.node == rotate_node).unwrap();
    assert!(
        !rotate.connections.is_empty() && rotate.connections.iter().all(|(n, _)| *n == linear_node),
        "the combo's own selection committed a real bactiontool.rewire edit, got {:?}",
        rotate.connections
    );

    // Round trip: a real BCLOSE/BEDIT reopen reads the same rewired connection back.
    h.state_mut().run("bclose", json!({"save": true})).unwrap();
    h.run_steps(3);
    h.state_mut().run("bedit", json!({"name": "RemoveRewireBlock"})).unwrap();
    h.run_steps(5);
    let rotate = graph(&h).actions.into_iter().find(|a| a.node == rotate_node).unwrap();
    assert!(rotate.connections.iter().all(|(n, _)| *n == linear_node), "the rewire persisted across BCLOSE/BEDIT");
}
