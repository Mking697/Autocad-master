//! Dock content for BEDIT authoring. The buttons start the engine's existing interactive
//! commands; geometry, selection and persistence remain entirely in the engine.
//!
//! The Lookup action is the one exception that needs more than a button: its table (`rows`,
//! `unmatched`, `name`) is edited here with real add/remove-row controls and per-cell text
//! fields, staged in [`LookupTableForm`] (`CadApp::lookup_table`) and committed to the engine's
//! pending Lookup action or one unambiguous previously-saved Lookup action by "Save Table".
//! Saved tables require BCLOSE/BEDIT reopen; multiple saved Lookup actions require an explicit
//! node via BACTIONTOOL's JSON form. The saved path admits only the canonical two-column layout
//! and refuses opaque native DWG action payloads rather than guessing how to rewrite them.
//! The pending path calls `bactiontool` (type "lookup") with no `input`,
//! the in-place edit path `cmd::blocks::bparam`'s own doc comment documents. **Scope disclosed
//! explicitly** (matches the already-disclosed Lookup action scope that module documents):
//! exactly one input-value column and one output-value column per row, each a plain text field
//! — no numeric widgets, no reordering, no renaming the input/output parameters themselves
//! (their own `label`s stay JSON-only). Row count is clamped to
//! [`cadcraft_doc::dynblock::MAX_LOOKUP_ROWS`]; "Save Table" is refused (with the engine's own
//! error shown as the palette's status) on fewer than 1 row or any other hostile input the
//! engine itself rejects.

use cadcraft_doc::Handle;
use cadcraft_doc::dynblock::{ActionKind, LookupAction, MAX_LOOKUP_ROWS, dynamic_block};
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

/// A parameter tool is always an existing interactive CommandSpec, not a JSON shortcut. Read by
/// the palette's own buttons ([`show`]) and by its background menu's Place Parameter submenu
/// ([`crate::shortcut_menus::authoring_entries`]).
pub(crate) const PARAMETERS: &[(Icon, &str, &str)] = &[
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
    source: Option<(String, i32)>,
}

impl LookupTableForm {
    fn from_action(a: &LookupAction) -> Self {
        LookupTableForm { rows: a.rows.clone(), unmatched: a.unmatched.clone(), name: a.name.clone(), source: None }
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

/// Matches `bparameter.visibility.states`'s own cap (`MAX_VISIBILITY_STATES` in
/// `crates/engine/src/cmd/blocks/bparam.rs`) so the Add button simply stops working, rather than
/// firing requests the engine will reject anyway, once the sane ceiling is reached.
const MAX_VISIBILITY_STATES: usize = 64;

/// A states-list editor for the pending Visibility parameter in this BEDIT session (shown while
/// `be.pending_param` is `Some(PendingParam::Visibility(_))`): add/remove/rename states and
/// toggle which of its already-controlled handles show in each one. Edits after BSAVE can be
/// saved again before BCLOSE to update this same pair.
///
/// Scope: no newly-controlled objects can be added after placement, and this does not edit
/// older saved graph parameters that are no longer pending (the node-based BPARAMETER editor
/// does not support editing states).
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
    let current_preview = app.session.state().ok().and_then(|st| st.block_edit.as_ref()).and_then(|be| be.visibility_preview.clone());
    ui.horizontal(|ui| {
        ui.label(crate::tl!("Preview state:"));
        let label = current_preview.clone().unwrap_or_else(|| crate::i18n::t("Show all").to_string());
        egui::ComboBox::from_id_salt("bedit-visibility-preview").selected_text(label).show_ui(ui, |ui| {
            if ui.selectable_label(current_preview.is_none(), crate::tl!("Show all")).clicked()
                && current_preview.is_some()
                && let Err(e) = app.run("bparameter.visibility.preview", json!({"state": Value::Null}))
            {
                app.session.echo(e);
            }
            for (name, _) in states {
                if ui.selectable_label(current_preview.as_deref() == Some(name.as_str()), name).clicked()
                    && current_preview.as_deref() != Some(name.as_str())
                    && let Err(e) = app.run("bparameter.visibility.preview", json!({"state": name}))
                {
                    app.session.echo(e);
                }
            }
        });
    });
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
    let saved_lookups = if !has_pending && !has_action {
        let block = if be.current { "*Model_Space" } else { &be.name };
        app.session
            .state()
            .ok()
            .and_then(|s| dynamic_block(&s.doc, block))
            .map(|graph| {
                graph
                    .actions
                    .into_iter()
                    .filter_map(|a| match a.kind {
                        ActionKind::Lookup { rows, columns } if columns.len() == 2 && rows.iter().all(|r| r.len() == 2) => {
                            Some((a.node, a.name, rows, columns[1].unmatched.clone()))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let saved_lookup = if saved_lookups.len() == 1 { saved_lookups.first() } else { None };
    if pending_lookup.is_none() && saved_lookup.is_none() {
        app.lookup_table = None;
    }
    // A reopened block's own saved Rotate/Scale actions, each with its optional base-point
    // connection (a pivot tied to another parameter's own point — `ActionKind::Scale`'s own doc
    // comment gives the evaluation-time algorithm). Until now this field was JSON-only
    // (`bactiontool {node, baseConnection}`, already supported by the engine); this is its first
    // canvas-adjacent UI, a combo box per saved action rather than a draggable grip (a real pivot
    // grip is a larger, separate addition). Parameter names used as combo labels come from the
    // same graph read, each paired with its node id to disambiguate same-named parameters.
    let (saved_pivots, graph_params): (Vec<(i32, String, Option<i32>)>, Vec<(i32, String)>) = if !has_pending && !has_action {
        let block = if be.current { "*Model_Space" } else { &be.name };
        app.session
            .state()
            .ok()
            .and_then(|s| dynamic_block(&s.doc, block))
            .map(|graph| {
                let pivots = graph
                    .actions
                    .iter()
                    .filter_map(|a| match &a.kind {
                        ActionKind::Rotate { base_connection, .. } => Some((a.node, a.name.clone(), *base_connection)),
                        ActionKind::Scale { base_connection, .. } => Some((a.node, a.name.clone(), *base_connection)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let params = graph.parameters.iter().map(|p| (p.node, p.element.clone())).collect::<Vec<_>>();
                (pivots, params)
            })
            .unwrap_or_default()
    } else {
        (Vec::new(), Vec::new())
    };

    ui.add_space(6.0);
    ui.label(RichText::new(name.clone()).color(t.text).strong());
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
    let mut pivot_edit: Option<(i32, Option<i32>)> = None;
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
            if let Some(action) = &pending_lookup {
                if app.lookup_table.as_ref().is_some_and(|form| form.source.is_some()) {
                    app.lookup_table = None;
                }
                sync_lookup_form(&mut app.lookup_table, action);
                ui.separator();
                if let Some(form) = app.lookup_table.as_mut() {
                    run_table_edit = lookup_table_editor(ui, &t, form);
                }
            } else if let Some((node, action_name, rows, unmatched)) = saved_lookup {
                let source = (name.clone(), *node);
                if app.lookup_table.as_ref().is_none_or(|form| form.source.as_ref() != Some(&source)) {
                    app.lookup_table = Some(LookupTableForm {
                        rows: rows.iter().filter_map(|r| Some((r.first()?.clone(), r.get(1)?.clone()))).collect(),
                        unmatched: unmatched.clone(),
                        name: action_name.clone(),
                        source: Some(source),
                    });
                }
                ui.separator();
                ui.label(crate::tl!("Saved Lookup table (reopened block)"));
                if let Some(form) = app.lookup_table.as_mut() {
                    run_table_edit = lookup_table_editor(ui, &t, form);
                }
            } else if saved_lookups.len() > 1 {
                ui.label(crate::tl!("Multiple saved Lookup tables: edit by node through BACTIONTOOL."));
            } else if has_action {
                ui.label(crate::tl!("Action added. Save the block, then place another parameter to author the next pair."));
            } else if !has_pending {
                ui.label(crate::tl!("Place a parameter first."));
            } else if !supported {
                ui.label(crate::tl!("This parameter has no interactive action tool."));
            } else {
                ui.label(crate::tl!("Select objects in the drawing when prompted. Linear offers Stretch or Scale."));
            }
            if !saved_pivots.is_empty() {
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new(crate::tl!("Base point connection (reopened block)")).color(t.text).strong());
                for (node, action_name, connection) in &saved_pivots {
                    ui.horizontal(|ui| {
                        ui.label(action_name.as_str());
                        let current_text = connection
                            .and_then(|n| graph_params.iter().find(|(pn, _)| *pn == n))
                            .map(|(pn, element)| format!("{element} (node {pn})"))
                            .unwrap_or_else(|| crate::tl!("Fixed").to_string());
                        egui::ComboBox::from_id_salt(("pivot-connection", *node)).selected_text(current_text).show_ui(ui, |ui| {
                            if ui.selectable_label(connection.is_none(), crate::tl!("Fixed")).clicked() && connection.is_some() {
                                pivot_edit = Some((*node, None));
                            }
                            for (pnode, element) in &graph_params {
                                let label = format!("{element} (node {pnode})");
                                if ui.selectable_label(*connection == Some(*pnode), label).clicked() && *connection != Some(*pnode) {
                                    pivot_edit = Some((*node, Some(*pnode)));
                                }
                            }
                        });
                    });
                }
            }
        }
    }
    if let Some(id) = clicked {
        app.cmd.buffer.clear();
        app.start(id);
    }
    if let Some((node, connection)) = pivot_edit
        && let Err(e) = app.run("bactiontool", json!({"node": node, "baseConnection": connection}))
    {
        app.set_status(e);
    }
    if let Some(mut params) = run_table_edit {
        if params.is_null() {
            // Discard Changes: drop the staged form, resynced from the engine on the next frame.
            app.lookup_table = None;
        } else {
            if let Some((_, node)) = app.lookup_table.as_ref().and_then(|form| form.source.as_ref())
                && let Some(map) = params.as_object_mut()
            {
                map.remove("type");
                map.insert("node".into(), json!(node));
            }
            if let Err(e) = app.run("bactiontool", params) {
                app.set_status(e);
            } else {
                app.lookup_table = None;
            }
        }
    }
}
