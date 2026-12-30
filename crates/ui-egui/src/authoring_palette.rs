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
use cadcraft_doc::dynblock::{Action, ActionKind, LookupAction, MAX_LOOKUP_ROWS, Parameter, ParameterKind, ValueSet, dynamic_block};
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
    /// `a`'s own rows staged for editing, when it has exactly one input parameter (the only
    /// shape this editor's add/remove-row UI shows a single input/output column pair for) and
    /// every row is the expected width; `None` otherwise — a Lookup action authored with more
    /// than one input through the JSON API (see `cadcraft_doc::dynblock::LookupAction`'s own
    /// doc comment) reads back and evaluates correctly, it just has no row-editor UI here yet
    /// (disclosed in this module's own doc comment).
    fn from_action(a: &LookupAction) -> Option<Self> {
        if a.inputs.len() != 1 {
            return None;
        }
        let rows = a.rows.iter().map(|r| (r.first().cloned().unwrap_or_default(), r.get(1).cloned().unwrap_or_default())).collect();
        Some(LookupTableForm { rows, unmatched: a.unmatched.clone(), name: a.name.clone(), source: None })
    }
}

/// Keep `form` matching `action` the first time it is seen (a fresh editor, or after "Discard
/// Changes" / a reopened editor), without clobbering edits already staged for the same action.
/// Leaves `form` at `None` (no row-editor UI shown) for a multi-input Lookup action — see
/// [`LookupTableForm::from_action`]'s own doc comment.
fn sync_lookup_form(form: &mut Option<LookupTableForm>, action: &LookupAction) {
    if form.is_none() {
        *form = LookupTableForm::from_action(action);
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

/// A reopened block's saved Linear/Rotation parameter's own Value Set, staged for editing here
/// before "Apply" calls `bparameter` with `{node, minimum?, maximum?, increment?, list?}` (the
/// node-edit path `cmd::blocks::bparam::edit_existing_parameter` already supports — see its own
/// doc comment). Kept in [`CadApp::value_set_forms`], one per node, for as long as that node's
/// section stays open; resynced from the engine's own saved value whenever the editor is
/// reopened on a different block (see `show`'s own `value_set_forms.retain`/`entry` use).
///
/// Scope, matching the engine command's own additive-only shape (see
/// `cmd::blocks::bparam::value_set_param`'s doc comment): a field already set on the saved
/// parameter can be widened or changed here, but not cleared back to "not set" — there is no
/// engine call that un-sets a flag once written, so this editor doesn't pretend one exists. Each
/// field's checkbox starts matching whatever the saved parameter already has; unchecking one
/// that was already set simply leaves it alone (not sent this Apply), it does not clear it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValueSetForm {
    /// The block this form was staged for; a stale form from a different reopened block (same
    /// node id, different block) is dropped rather than shown (see `show`'s own
    /// `value_set_forms.retain`).
    block: String,
    pub minimum_on: bool,
    pub minimum: String,
    pub maximum_on: bool,
    pub maximum: String,
    pub increment_on: bool,
    pub increment: String,
    pub list_on: bool,
    pub list: String,
}

impl ValueSetForm {
    /// `v`'s own flags/numbers as editable text for block `block`, already in whatever unit the
    /// caller's own `degrees` flag means (Rotation's value set is edited in degrees; Linear's
    /// in drawing units — see [`value_set_editor`]'s own doc comment).
    fn from_values(block: &str, v: &ValueSet) -> Self {
        ValueSetForm {
            block: block.to_string(),
            minimum_on: v.has_minimum(),
            minimum: format_number(v.minimum),
            maximum_on: v.has_maximum(),
            maximum: format_number(v.maximum),
            increment_on: v.has_increment(),
            increment: format_number(v.increment),
            list_on: v.is_list(),
            list: v.list.iter().map(|n| format_number(*n)).collect::<Vec<_>>().join(", "),
        }
    }
}

fn format_number(n: f64) -> String {
    let mut s = format!("{n:.6}");
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

/// A Rotation parameter's stored (radians) value set, converted to the degrees its
/// `bparameter` command edits (and this editor shows) — the inverse of the engine's own
/// `degrees_to_radians` in `cmd::blocks::bparam`, duplicated here rather than shared across the
/// `ui-egui`/`engine` crate boundary for so small a conversion.
fn radians_value_set_to_degrees(v: &ValueSet) -> ValueSet {
    ValueSet {
        flags: v.flags,
        minimum: v.minimum.to_degrees(),
        maximum: v.maximum.to_degrees(),
        increment: v.increment.to_degrees(),
        list: v.list.iter().map(|n| n.to_degrees()).collect(),
    }
}

/// A text field's current value, parsed to a finite `f64` when the text is valid; otherwise
/// `serde_json::Value::String(text)`, deliberately invalid for the engine's own `as_f64()` check
/// so `bparameter`'s existing "must be a finite number" rejection fires with the real reason
/// instead of this palette silently dropping or guessing at a bad entry.
fn parsed_or_raw(text: &str) -> Value {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite()).map_or_else(|| Value::String(text.to_string()), |n| json!(n))
}

/// The Value Set editor for one saved Linear/Rotation parameter's `form`: a checkbox + text
/// field per Minimum/Maximum/Increment, then a comma-separated List field, then "Apply Value
/// Set". Returns the `{minimum?, maximum?, increment?, list?}` fields object for a `bparameter`
/// call (the caller adds `node`) once Apply is clicked — `None` otherwise. `degrees` labels the
/// fields in degrees (Rotation) instead of drawing units (Linear); the value actually sent is
/// always in whatever unit `cmd::blocks::bparam::edit_existing_parameter` expects for that
/// parameter kind (degrees for Rotation, same as its own JSON form already documents).
fn value_set_editor(ui: &mut egui::Ui, degrees: bool, form: &mut ValueSetForm) -> Option<Value> {
    let unit = if degrees { crate::tl!("degrees") } else { crate::tl!("drawing units") };
    // The checkbox itself carries the field's own visible+accessible name ("Minimum (…)"); the
    // text field beside it is labelled by that same checkbox rather than a bare unlabelled
    // control — the same accessibility rule `lookup_table_editor`'s own rows already follow
    // (see this module's own doc comment).
    let field = |ui: &mut egui::Ui, on: &mut bool, text: &mut String, label: String| {
        ui.horizontal(|ui| {
            let cb = ui.checkbox(on, label);
            ui.add_enabled(*on, egui::TextEdit::singleline(text).desired_width(80.0)).labelled_by(cb.id);
        });
    };
    field(ui, &mut form.minimum_on, &mut form.minimum, crate::tf!("Minimum ({unit})", unit = unit));
    field(ui, &mut form.maximum_on, &mut form.maximum, crate::tf!("Maximum ({unit})", unit = unit));
    field(ui, &mut form.increment_on, &mut form.increment, crate::tf!("Increment ({unit})", unit = unit));
    ui.horizontal(|ui| {
        let cb = ui.checkbox(&mut form.list_on, crate::tl!("List (comma-separated)"));
        ui.add_enabled(form.list_on, egui::TextEdit::singleline(&mut form.list).desired_width(160.0)).labelled_by(cb.id);
    });
    let mut apply = false;
    ui.horizontal(|ui| {
        if ui.button(crate::tl!("Apply Value Set")).clicked() {
            apply = true;
        }
    });
    if !apply {
        return None;
    }
    let mut obj = serde_json::Map::new();
    if form.minimum_on {
        obj.insert("minimum".into(), parsed_or_raw(&form.minimum));
    }
    if form.maximum_on {
        obj.insert("maximum".into(), parsed_or_raw(&form.maximum));
    }
    if form.increment_on {
        obj.insert("increment".into(), parsed_or_raw(&form.increment));
    }
    if form.list_on {
        let list: Vec<Value> = form.list.split(',').map(parsed_or_raw).collect();
        obj.insert("list".into(), Value::Array(list));
    }
    Some(Value::Object(obj))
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

/// The Block Authoring Palette's "remove this parameter?" confirmation ([`show`]'s Parameters
/// tab): opened only when the parameter has dependent actions (a dependent-free removal commits
/// at once with no dialog). Lists every dependent so the user sees exactly what else will be
/// deleted before choosing "Remove with dependents" (cascade) or Cancel (changes nothing) —
/// never cascades silently. Stored in [`CadApp::remove_param_confirm`].
#[derive(Clone, Debug, PartialEq)]
pub struct RemoveParamConfirm {
    pub node: i32,
    /// `(node, name)` of every action still connected to the parameter — the same set the
    /// engine's own `bparameter.remove` error would name, computed here first so the dialog can
    /// show it before ever calling the engine (see [`dependents_of_node`]).
    pub dependents: Vec<(i32, String)>,
}

/// Every action in `actions` still connected to parameter node `node`: its own driving
/// connection(s) (`Action::connections`), a Rotate/Scale action's optional base-point
/// connection, or a Lookup action's table columns. Mirrors
/// `cadcraft_doc::dynblock::edit::dependents_of` exactly (that function is private to the doc
/// crate; duplicated here, the same "too small to share across the crate boundary" call this
/// module's own `radians_value_set_to_degrees` already makes) so the confirmation dialog can
/// show the real dependent list *before* calling `bparameter.remove`, rather than parsing it out
/// of that command's own human-readable error text.
fn dependents_of_node(actions: &[Action], node: i32) -> Vec<(i32, String)> {
    actions
        .iter()
        .filter(|a| {
            a.connections.iter().any(|(n, _)| *n == node)
                || matches!(&a.kind, ActionKind::Rotate { base_connection: Some(n), .. } if *n == node)
                || matches!(&a.kind, ActionKind::Scale { base_connection: Some(n), .. } if *n == node)
                || matches!(&a.kind, ActionKind::Lookup { columns, .. } if columns.iter().any(|c| c.node == node))
        })
        .map(|a| (a.node, a.name.clone()))
        .collect()
}

/// Whether action kind `action` has its own main data-connection rewiring exposed in this
/// palette at all (the "Connected parameter" combo) — every kind BACTIONTOOL.rewire supports
/// (Stretch/Move/Array/PolarStretch/Rotate/Scale/Flip), never Lookup (its table has its own
/// separate input columns, edited by the Lookup row editor instead) or an unmodelled `Other`.
fn supports_rewire(action: &ActionKind) -> bool {
    !matches!(action, ActionKind::Lookup { .. } | ActionKind::Other { .. })
}

/// Whether parameter kind `target` may drive action kind `action` through its own main data
/// connection(s) — mirrors `cadcraft_doc::dynblock::edit::connection_compatible` exactly (also
/// private to the doc crate; duplicated for the same reason as [`dependents_of_node`]), so the
/// "Connected parameter" combo only ever lists candidates the engine's own `bactiontool.rewire`
/// would actually accept.
fn connection_compatible(action: &ActionKind, target: &ParameterKind) -> bool {
    let is_point = matches!(target, ParameterKind::Point { .. } | ParameterKind::BasePoint { .. });
    let is_points = matches!(
        target,
        ParameterKind::Linear { .. }
            | ParameterKind::Rotation { .. }
            | ParameterKind::Polar { .. }
            | ParameterKind::Xy { .. }
            | ParameterKind::Alignment { .. }
    );
    match action {
        ActionKind::Flip => matches!(target, ParameterKind::Flip { .. }),
        ActionKind::Rotate { .. } | ActionKind::Scale { .. } => is_points,
        ActionKind::Stretch { .. } | ActionKind::Move { .. } | ActionKind::Array { .. } | ActionKind::PolarStretch { .. } => is_point || is_points,
        _ => false,
    }
}

/// The single parameter node `action`'s own main data connection(s) all name right now, when
/// they all agree on one (the shape every action this build's own `author` module ever writes
/// has) — `None` for no connection at all, or a mixed/multi-parameter shape this palette's combo
/// doesn't attempt to show a single pre-selected target for (BACTIONTOOL.rewire would refuse a
/// rewire on it too, "connections don't already all name one single parameter").
fn current_connection_target(action: &Action) -> Option<i32> {
    let first = action.connections.first()?.0;
    action.connections.iter().all(|(n, _)| *n == first).then_some(first)
}

/// The "Remove parameter?" modal while [`CadApp::remove_param_confirm`] holds one open: lists
/// every dependent action by name and node, then "Remove with dependents" (retries
/// `bparameter.remove` with `cascade: true`) or "Cancel" (closes the dialog, changing nothing).
pub fn remove_param_confirm_prompt(app: &mut CadApp, ctx: &egui::Context) {
    let Some(confirm) = app.remove_param_confirm.clone() else { return };
    let t = Tokens::get();
    let mut choice: Option<bool> = None;
    crate::modal::instant(ctx, egui::Id::unique("cc_remove_param_confirm")).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.label(RichText::new(crate::tl!("Remove parameter?")).color(t.text).strong());
        ui.add_space(4.0);
        ui.label(crate::tf!(
            "Parameter node {node} is still connected to {count} {noun}:",
            node = confirm.node,
            count = confirm.dependents.len(),
            noun = if confirm.dependents.len() == 1 { crate::tl!("action") } else { crate::tl!("actions") }
        ));
        for (node, name) in &confirm.dependents {
            ui.label(format!("• {name} (node {node})"));
        }
        ui.label(RichText::new(crate::tl!("Removing with dependents deletes the parameter and all of them together.")).color(t.text_dim));
        ui.add_space(10.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let size = vec2(160.0, 22.0);
            if ui.add(egui::Button::new(RichText::new(crate::tl!("Remove with dependents")).color(t.text)).fill(t.accent).min_size(size)).clicked() {
                choice = Some(true);
            }
            if ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(vec2(84.0, 22.0))).clicked() {
                choice = Some(false);
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            choice = Some(false);
        }
    });
    if let Some(cascade) = choice {
        app.remove_param_confirm = None;
        if cascade && let Err(e) = app.run("bparameter.remove", json!({"node": confirm.node, "cascade": true})) {
            app.set_status(e);
        }
        ctx.request_repaint();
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
    // A reopened block's own saved Linear/Rotation parameters' Value Set (Minimum/Maximum/
    // Increment/List): until now this was JSON-only (`bparameter {node, minimum?, maximum?,
    // increment?, list?}`, already supported by `cmd::blocks::bparam::edit_existing_parameter`)
    // with zero palette surface, the same "engine-complete, no UI yet" shape this palette has
    // already closed for Visibility preview and the pivot-connection combo below. Rotation's
    // own value set is stored (and edited) in radians internally but in DEGREES through the
    // command's own JSON form, so it is converted here for display/edit and converted back by
    // `edit_existing_parameter` on the far side — never sent in radians.
    let saved_value_sets: Vec<(i32, String, bool, ValueSet)> = if !has_pending && !has_action {
        let block = if be.current { "*Model_Space" } else { &be.name };
        app.session
            .state()
            .ok()
            .and_then(|s| dynamic_block(&s.doc, block))
            .map(|graph| {
                graph
                    .parameters
                    .iter()
                    .filter_map(|p| match &p.kind {
                        ParameterKind::Linear { values, label, .. } => Some((p.node, label.clone(), false, values.clone())),
                        ParameterKind::Rotation { values, label, .. } => Some((p.node, label.clone(), true, radians_value_set_to_degrees(values))),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    if has_pending || has_action {
        app.value_set_forms.clear();
    } else {
        let nodes: std::collections::BTreeSet<i32> = saved_value_sets.iter().map(|(node, ..)| *node).collect();
        app.value_set_forms.retain(|node, form| form.block == name && nodes.contains(node));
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
    // Every saved parameter and action node in the reopened block, for the Remove buttons
    // ([`run_bparameter_remove`]/[`run_bactiontool_remove`]) and the Actions tab's "Connected
    // parameter" rewire combo ([`run_bactiontool_rewire`]) below — general graph editing, not
    // append-only authoring, so (unlike `saved_value_sets`/`saved_pivots` above) every kind is
    // listed, not only the ones with their own dedicated editor.
    let (all_params, all_actions): (Vec<Parameter>, Vec<Action>) = if !has_pending && !has_action {
        let block = if be.current { "*Model_Space" } else { &be.name };
        app.session.state().ok().and_then(|s| dynamic_block(&s.doc, block)).map(|graph| (graph.parameters, graph.actions)).unwrap_or_default()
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
    let mut value_set_apply: Option<(i32, serde_json::Value)> = None;
    let mut remove_param_clicked: Option<i32> = None;
    let mut remove_action_clicked: Option<i32> = None;
    let mut rewire_edit: Option<(i32, i32)> = None;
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
            if !saved_value_sets.is_empty() {
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new(crate::tl!("Value Set (reopened block)")).color(t.text).strong());
                for (node, label, degrees, values) in &saved_value_sets {
                    ui.push_id(("value-set", *node), |ui| {
                        ui.label(label.as_str());
                        let form = app.value_set_forms.entry(*node).or_insert_with(|| ValueSetForm::from_values(&name, values));
                        if let Some(fields) = value_set_editor(ui, *degrees, form) {
                            value_set_apply = Some((*node, fields));
                        }
                        ui.add_space(4.0);
                    });
                }
            }
            if !all_params.is_empty() {
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new(crate::tl!("Saved parameters (reopened block)")).color(t.text).strong());
                for p in &all_params {
                    ui.push_id(("remove-param", p.node), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(crate::tf!("{element} (node {node})", element = p.element, node = p.node));
                            // Named by its own node id, the same "every row names itself"
                            // discipline `lookup_table_editor`'s own "Remove row N" already
                            // follows, so a query for one specific Remove button is unambiguous.
                            if ui.button(crate::tf!("Remove node {node}", node = p.node)).clicked() {
                                remove_param_clicked = Some(p.node);
                            }
                        });
                    });
                }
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
                        egui::ComboBox::from_id_salt(("pivot-connection", *node))
                            .selected_text(current_text)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(connection.is_none(), crate::tl!("Fixed")).clicked() && connection.is_some() {
                                    pivot_edit = Some((*node, None));
                                }
                                for (pnode, element) in &graph_params {
                                    let label = format!("{element} (node {pnode})");
                                    if ui.selectable_label(*connection == Some(*pnode), label).clicked() && *connection != Some(*pnode) {
                                        pivot_edit = Some((*node, Some(*pnode)));
                                    }
                                }
                            })
                            .response
                            .accessible_name(crate::tl!("Base point connection"));
                    });
                }
            }
            if !all_actions.is_empty() {
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new(crate::tl!("Saved actions (reopened block)")).color(t.text).strong());
                for a in &all_actions {
                    ui.push_id(("saved-action", a.node), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(crate::tf!("{name} (node {node})", name = a.name, node = a.node));
                            if ui.button(crate::tf!("Remove node {node}", node = a.node)).clicked() {
                                remove_action_clicked = Some(a.node);
                            }
                        });
                        if supports_rewire(&a.kind) {
                            let current = current_connection_target(a);
                            let candidates: Vec<&Parameter> = all_params.iter().filter(|p| connection_compatible(&a.kind, &p.kind)).collect();
                            if !candidates.is_empty() {
                                ui.horizontal(|ui| {
                                    ui.label(crate::tl!("Connected parameter:"));
                                    let current_text = current
                                        .and_then(|n| candidates.iter().find(|p| p.node == n))
                                        .map(|p| format!("{} (node {})", p.element, p.node))
                                        .unwrap_or_else(|| crate::tl!("(none)").to_string());
                                    egui::ComboBox::from_id_salt(("connected-parameter", a.node))
                                        .selected_text(current_text)
                                        .show_ui(ui, |ui| {
                                            for p in &candidates {
                                                let label = format!("{} (node {})", p.element, p.node);
                                                if ui.selectable_label(current == Some(p.node), label).clicked() && current != Some(p.node) {
                                                    rewire_edit = Some((a.node, p.node));
                                                }
                                            }
                                        })
                                        .response
                                        .accessible_name(crate::tl!("Connected parameter"));
                                });
                            }
                        }
                        ui.add_space(4.0);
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
    if let Some(node) = remove_param_clicked {
        let dependents = dependents_of_node(&all_actions, node);
        if dependents.is_empty() {
            if let Err(e) = app.run("bparameter.remove", json!({"node": node})) {
                app.set_status(e);
            }
        } else {
            app.remove_param_confirm = Some(RemoveParamConfirm { node, dependents });
        }
    }
    if let Some(node) = remove_action_clicked
        && let Err(e) = app.run("bactiontool.remove", json!({"node": node}))
    {
        app.set_status(e);
    }
    if let Some((node, target)) = rewire_edit
        && let Err(e) = app.run("bactiontool.rewire", json!({"node": node, "target": target}))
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
    if let Some((node, mut fields)) = value_set_apply {
        if let Some(map) = fields.as_object_mut() {
            map.insert("node".into(), json!(node));
        }
        if let Err(e) = app.run("bparameter", fields) {
            app.set_status(e);
        } else {
            // Resync from the engine's own (now-updated) value on the next frame, the same
            // "drop the staged form on a successful commit" rule the Lookup editor uses.
            app.value_set_forms.remove(&node);
        }
    }
}
