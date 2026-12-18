//! Dock content for BEDIT authoring. The buttons start the engine's existing interactive
//! commands; geometry, selection and persistence remain entirely in the engine.

use cadcraft_doc::Handle;
use cadcraft_engine::blockedit::PendingParam;
use egui::{RichText, vec2};
use serde::{Deserialize, Serialize};

use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    #[default]
    Parameters,
    Actions,
}

/// A parameter tool is always an existing interactive CommandSpec, not a JSON shortcut.
const PARAMETERS: &[(Icon, &str, &str)] = &[
    (Icon::DimLinear, "bparameter", "Linear"),
    (Icon::Point, "bparameter.point", "Point"),
    (Icon::Rotate, "bparameter.rotation", "Rotation"),
    (Icon::Polar, "bparameter.xy", "XY"),
    (Icon::Polar, "bparameter.polar", "Polar"),
    (Icon::Mirror, "bparameter.flip", "Flip"),
    (Icon::AlignLeaders, "bparameter.alignment", "Alignment"),
    (Icon::BlockEdit, "bparameter.basepoint", "Base Point"),
    (Icon::Table, "bparameter.lookup", "Lookup"),
    (Icon::Layers, "bparameter.visibility", "Visibility"),
];

fn tool(ui: &mut egui::Ui, icon: Icon, label: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
            icons::paint(ui.painter(), rect, icon, !enabled);
            ui.add_sized([ui.available_width().max(90.0), 24.0], egui::Button::new(crate::i18n::t(label))).clicked()
        })
        .inner
    })
    .inner
}

/// Matches `bparameter.visibility.states`'s own cap (`MAX_VISIBILITY_STATES` in
/// `crates/engine/src/cmd/blocks/bparam.rs`) so the Add button simply stops working, rather than
/// firing requests the engine will reject anyway, once the sane ceiling is reached.
const MAX_VISIBILITY_STATES: usize = 64;

/// A states-list editor for a pending, unsaved Visibility parameter (shown only while
/// `be.pending_param` is `Some(PendingParam::Visibility(_))`, i.e. after BPARAMETER (type
/// "visibility") placed it but before BSAVE writes it): add a state, remove a state, rename a
/// state, and toggle which of the parameter's own already-controlled handles show in each one.
///
/// Scope, disclosed explicitly: this only edits which of the parameter's ALREADY-controlled
/// handles each state shows. It cannot add newly-controlled objects after the parameter was
/// placed (that needs a fresh BPARAMETER (type "visibility") placement with a different
/// selection); and it never touches an already-SAVED parameter — that is a separate,
/// already-shipped feature reached through the BPARAMETER node-based editor (see
/// `edit_existing_parameter` in `crates/engine/src/cmd/blocks/bparam.rs`).
///
/// Every edit sends the FULL updated `states` array to the engine through
/// `bparameter.visibility.states`, which re-validates it from scratch (at least 2 states, at
/// most `MAX_VISIBILITY_STATES`, no empty/duplicate names, `visible` handles already in
/// `controlled`) and never panics on a hostile result; a rejected edit is echoed to the command
/// line and the on-screen state simply doesn't change until a valid edit is made.
fn visibility_states_editor(app: &mut CadApp, ui: &mut egui::Ui, controlled: &[Handle], states: &[(String, Vec<Handle>)]) {
    let t = Tokens::get();
    ui.add_space(6.0);
    ui.separator();
    ui.label(RichText::new(crate::tl!("Visibility states")).color(t.text).strong());
    if controlled.is_empty() {
        ui.label(crate::tl!("No controlled objects; place Visibility with a selection first."));
        return;
    }
    let mut edited: Option<Vec<(String, Vec<Handle>)>> = None;
    for (i, (name, visible)) in states.iter().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                let mut text = name.clone();
                if ui.add(egui::TextEdit::singleline(&mut text).desired_width(120.0)).changed() && !text.trim().is_empty() {
                    let mut next = states.to_vec();
                    if let Some(entry) = next.get_mut(i) {
                        entry.0 = text;
                    }
                    edited = Some(next);
                }
                if states.len() > 2 && ui.button(crate::tl!("Remove")).clicked() {
                    let mut next = states.to_vec();
                    next.remove(i);
                    edited = Some(next);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for h in controlled {
                    let mut on = visible.contains(h);
                    if ui.checkbox(&mut on, h.hex()).changed() {
                        let mut next = states.to_vec();
                        if let Some(entry) = next.get_mut(i) {
                            if on {
                                if !entry.1.contains(h) {
                                    entry.1.push(*h);
                                }
                            } else {
                                entry.1.retain(|x| x != h);
                            }
                        }
                        edited = Some(next);
                    }
                }
            });
        });
        ui.add_space(4.0);
    }
    ui.add_enabled_ui(states.len() < MAX_VISIBILITY_STATES, |ui| {
        if ui.button(crate::tl!("Add state")).clicked() {
            let mut next = states.to_vec();
            let n = next.len() + 1;
            next.push((format!("Visible{n}"), Vec::new()));
            edited = Some(next);
        }
    });
    if let Some(next) = edited {
        let payload = serde_json::json!({
            "states": next
                .iter()
                .map(|(name, visible)| serde_json::json!({
                    "name": name,
                    "visible": visible.iter().map(|h| h.hex()).collect::<Vec<_>>(),
                }))
                .collect::<Vec<_>>(),
        });
        if let Err(e) = app.run("bparameter.visibility.states", payload) {
            app.session.echo(e);
        }
    }
}

pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let Some(be) = app.session.state().ok().and_then(|state| state.block_edit.as_ref()) else {
        ui.label(crate::tl!("Open the Block Editor (BEDIT) to author a block."));
        return;
    };
    let name = be.name.clone();
    let has_pending = be.pending_param.is_some();
    // BACTIONTOOL selects its existing prompt machine from the pending parameter. Show
    // that action's actual name instead of an ambiguous generic button.
    let action_label = be.pending_param.as_ref().and_then(|param| match param {
        PendingParam::Linear(_) => Some("Stretch / Scale Action"),
        PendingParam::Point(_) | PendingParam::Xy(_) | PendingParam::Polar(_) => Some("Move Action"),
        PendingParam::Rotation(_) => Some("Rotate Action"),
        PendingParam::Flip(_) => Some("Flip Action"),
        PendingParam::Lookup(_) => Some("Lookup Table"),
        PendingParam::Visibility(_) | PendingParam::Alignment(_) | PendingParam::BasePoint(_) => None,
    });
    let supported = action_label.is_some();
    let has_action = be.pending_action.is_some();

    ui.add_space(6.0);
    ui.label(RichText::new(name).color(t.text).strong());
    ui.horizontal(|ui| {
        for (tab, label) in [(Tab::Parameters, "Parameters"), (Tab::Actions, "Actions")] {
            if ui.selectable_label(app.ui.authoring_tab == tab, crate::i18n::t(label)).clicked() {
                app.ui.authoring_tab = tab;
            }
        }
    });
    ui.separator();
    let mut clicked = None;
    match app.ui.authoring_tab {
        Tab::Parameters => {
            ui.label(RichText::new(crate::tl!("Place a parameter on the drawing")).color(t.text_dim));
            for &(icon, id, label) in PARAMETERS {
                if tool(ui, icon, label, true) {
                    clicked = Some(id);
                }
            }
            if let Some(PendingParam::Visibility(v)) = be.pending_param.as_ref() {
                let controlled: Vec<Handle> = v.controlled.clone();
                let states: Vec<(String, Vec<Handle>)> = v.states.iter().map(|st| (st.name.clone(), st.visible.clone())).collect();
                visibility_states_editor(app, ui, &controlled, &states);
            }
        }
        Tab::Actions => {
            ui.label(RichText::new(crate::tl!("Pair an action with the current parameter")).color(t.text_dim));
            if tool(ui, Icon::Stretch, action_label.unwrap_or("Action Tool"), supported && !has_action) {
                clicked = Some("bactiontool");
            }
            if has_action {
                ui.label(crate::tl!("Action added. Save and close the block, then reopen it to author another pair."));
            } else if !has_pending {
                ui.label(crate::tl!("Place a parameter first."));
            } else if !supported {
                ui.label(crate::tl!("This parameter has no interactive action tool."));
            } else {
                ui.label(crate::tl!("Select objects in the drawing when prompted. Linear offers Stretch or Scale."));
            }
        }
    }
    if let Some(id) = clicked {
        app.cmd.buffer.clear();
        app.start(id);
    }
}
