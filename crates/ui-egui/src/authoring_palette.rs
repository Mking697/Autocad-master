//! Dock content for BEDIT authoring. The buttons start the engine's existing interactive
//! commands; geometry, selection and persistence remain entirely in the engine.
//!
//! The Lookup action is the one exception that needs more than a button: its table (`rows`,
//! `unmatched`, `name`) is edited here with real add/remove-row controls and per-cell text
//! fields, staged in [`LookupTableForm`] (`CadApp::lookup_table`) and committed to the engine's
//! pending Lookup action only by "Save Table" — `bactiontool` (type "lookup") with no `input`,
//! the in-place edit path `cmd::blocks::bparam`'s own doc comment documents. **Scope disclosed
//! explicitly** (matches the already-disclosed Lookup action scope that module documents):
//! exactly one input-value column and one output-value column per row, each a plain text field
//! — no numeric widgets, no reordering, no renaming the input/output parameters themselves
//! (their own `label`s stay JSON-only). Row count is clamped to
//! [`cadcraft_doc::dynblock::MAX_LOOKUP_ROWS`]; "Save Table" is refused (with the engine's own
//! error shown as the palette's status) on fewer than 1 row or any other hostile input the
//! engine itself rejects.

use cadcraft_doc::dynblock::{LookupAction, MAX_LOOKUP_ROWS};
use cadcraft_engine::blockedit::{PendingAction, PendingParam};
use egui::{RichText, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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

/// A pending (unsaved) Lookup action's table, staged here for editing before "Save Table" calls
/// `bactiontool` with the final `rows`/`unmatched`/`name`. Kept in [`CadApp::lookup_table`] for
/// as long as the row editor is open; dropped (and resynced from the engine's own pending
/// action) whenever the Block Editor's pending action stops being a Lookup one — see
/// [`sync_lookup_form`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LookupTableForm {
    pub rows: Vec<(String, String)>,
    pub unmatched: String,
    pub name: String,
}

impl LookupTableForm {
    fn from_action(a: &LookupAction) -> Self {
        LookupTableForm { rows: a.rows.clone(), unmatched: a.unmatched.clone(), name: a.name.clone() }
    }
}

/// Keep `form` matching `action` the first time it is seen (a fresh editor, or after "Discard
/// Changes" / a reopened editor), without clobbering edits already staged for the same action.
fn sync_lookup_form(form: &mut Option<LookupTableForm>, action: &LookupAction) {
    if form.is_none() {
        *form = Some(LookupTableForm::from_action(action));
    }
}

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

/// The Lookup action's row editor: add/remove-row buttons, a text field per input/output cell,
/// the `unmatched` and `name` fields, then Save Table / Discard Changes. Returns the JSON
/// params for a `bactiontool` call when Save Table was clicked (the caller runs it once `app`
/// is free to borrow mutably again).
fn lookup_table_editor(ui: &mut egui::Ui, t: &Tokens, form: &mut LookupTableForm) -> Option<serde_json::Value> {
    let mut save = None;
    ui.label(RichText::new(crate::tl!("Lookup table")).color(t.text).strong());
    ui.horizontal(|ui| {
        let label = ui.label(crate::tl!("Action name"));
        ui.text_edit_singleline(&mut form.name).labelled_by(label.id);
    });
    ui.horizontal(|ui| {
        ui.strong(crate::tl!("Input value"));
        ui.strong(crate::tl!("Output value"));
    });
    let mut remove = None;
    let row_count = form.rows.len();
    for (i, (input, output)) in form.rows.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            // Each cell gets its own compact row/column label: egui's `Grid` has no built-in
            // way to associate a column header with a specific row's cell for assistive tech,
            // and a generic unlabelled text field fails this build's own accessibility check
            // (see `tests/accessibility_names.rs`), so every row/column pair names itself.
            ui.label(crate::tf!("{n}.", n = i + 1));
            let input_label = ui.label(crate::tf!("Row {n} input value", n = i + 1));
            ui.text_edit_singleline(input).labelled_by(input_label.id);
            let output_label = ui.label(crate::tf!("Row {n} output value", n = i + 1));
            ui.text_edit_singleline(output).labelled_by(output_label.id);
            // At least one row must remain: "Save Table" always has something to send, and the
            // engine itself refuses an empty table.
            if ui.add_enabled(row_count > 1, egui::Button::new(crate::tf!("Remove row {n}", n = i + 1))).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        form.rows.remove(i);
    }
    ui.horizontal(|ui| {
        if ui.add_enabled(form.rows.len() < MAX_LOOKUP_ROWS, egui::Button::new(crate::tl!("Add Row"))).clicked() {
            form.rows.push((String::new(), String::new()));
        }
        ui.label(crate::tf!("{count}/{max} rows", count = form.rows.len(), max = MAX_LOOKUP_ROWS));
    });
    ui.horizontal(|ui| {
        let label = ui.label(crate::tl!("Unmatched"));
        ui.text_edit_singleline(&mut form.unmatched).labelled_by(label.id);
    });
    ui.horizontal(|ui| {
        if ui.button(crate::tl!("Save Table")).clicked() {
            let rows: Vec<[String; 2]> = form.rows.iter().map(|(i, o)| [i.clone(), o.clone()]).collect();
            save = Some(json!({"type": "lookup", "rows": rows, "unmatched": form.unmatched, "name": form.name}));
        }
        if ui.button(crate::tl!("Discard Changes")).clicked() {
            // Handled by the caller: clearing `app.lookup_table` resyncs it from the engine's
            // own pending action on the next frame (see `sync_lookup_form`).
            save = Some(Value::Null);
        }
    });
    save
}

pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let Some(be) = app.session.state().ok().and_then(|state| state.block_edit.as_ref()) else {
        ui.label(crate::tl!("Open the Block Editor (BEDIT) to author a block."));
        app.lookup_table = None;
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
    // Cloned out (not a reference) so the Actions tab can stage edits in `app.lookup_table`
    // without holding `be`'s borrow of `app.session` across that mutation.
    let pending_lookup = match be.pending_action.as_ref() {
        Some(PendingAction::Lookup(a)) => Some(a.clone()),
        _ => None,
    };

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
    let mut run_table_edit: Option<serde_json::Value> = None;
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
            if let Some(action) = &pending_lookup {
                sync_lookup_form(&mut app.lookup_table, action);
                ui.separator();
                if let Some(form) = app.lookup_table.as_mut() {
                    run_table_edit = lookup_table_editor(ui, &t, form);
                }
            } else if has_action {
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
    if let Some(params) = run_table_edit {
        if params.is_null() {
            // Discard Changes: drop the staged form, resynced from the engine on the next frame.
            app.lookup_table = None;
        } else if let Err(e) = app.run("bactiontool", params) {
            app.set_status(e);
        }
    }
}
