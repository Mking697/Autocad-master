//! Dock content for BEDIT authoring. The buttons start the engine's existing interactive
//! commands; geometry, selection and persistence remain entirely in the engine.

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
        PendingParam::Visibility(_) | PendingParam::Alignment(_) | PendingParam::BasePoint(_) | PendingParam::Lookup(_) => None,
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
                ui.label(crate::tl!("This parameter has no interactive action tool. Lookup tables require the BACTIONTOOL JSON command."));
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
