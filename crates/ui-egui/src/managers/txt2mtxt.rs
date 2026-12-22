//! Standalone settings for the next typed TXT2MTXT, not interception of its keyword prompt.
//!
//! Follows the same pattern as [`super::matchprop`]'s Match Properties Settings dialog: a thin
//! front-end that reads and writes `Session.last_used.txt2mtxt` only through the real
//! `txt2mtxt.settings` command, so every change is validated exactly as the command-line
//! Settings sub-prompt validates it (no second, weaker copy of that check in the UI).

use super::{Action, CadApp, json};

/// Changes apply immediately through a command, like Match Properties Settings. Session
/// preferences are not drawing data and do not create document undo steps. Closing leaves them
/// remembered.
pub(super) fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let o = app.session.last_used.txt2mtxt.clone();
    let mut change: Option<serde_json::Map<String, serde_json::Value>> = None;
    let set = |m: &mut Option<serde_json::Map<String, serde_json::Value>>, k: &str, v: serde_json::Value| {
        m.get_or_insert_with(serde_json::Map::new).insert(k.to_string(), v);
    };
    let mut close = false;
    egui::Window::new("Convert Text to Mtext Settings").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label("Settings for the next typed TXT2MTXT (also its own Settings sub-prompt).");
        ui.label("Changes apply immediately and are remembered for this session.");
        ui.separator();
        let mut combine = o.combine;
        if ui.checkbox(&mut combine, "Combine text into a single MTEXT").changed() {
            set(&mut change, "combine", json!(combine));
        }
        ui.add_enabled_ui(o.combine, |ui| {
            let mut top_down = o.top_down;
            if ui.checkbox(&mut top_down, "Sort text top-down").changed() {
                set(&mut change, "topDown", json!(top_down));
            }
            let mut wrap = o.wrap;
            if ui.checkbox(&mut wrap, "Word-wrap text").changed() {
                set(&mut change, "wrap", json!(wrap));
            }
            let mut uniform = o.uniform_spacing;
            if ui.checkbox(&mut uniform, "Use uniform line spacing").changed() {
                set(&mut change, "uniformSpacing", json!(uniform));
            }
            ui.add_enabled_ui(o.uniform_spacing, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Line spacing factor");
                    if let Some(v) = super::num_field(ui, "txt2mtxt_spacing", o.spacing, None) {
                        // Hostile/non-positive input is rejected by `txt2mtxt.settings` itself
                        // (the same check the command-line Settings sub-prompt applies); a
                        // rejected value here simply leaves the setting unchanged.
                        set(&mut change, "spacing", json!(v));
                    }
                });
            });
        });
        ui.separator();
        close = ui.button("Close").clicked();
    });
    if close {
        *open = false;
    }
    change.map(|properties| ("txt2mtxt.settings", serde_json::Value::Object(properties)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_engine::Session;

    fn frame(app: &mut CadApp, ctx: &egui::Context, events: Vec<egui::Event>) -> (egui::FullOutput, Action) {
        let mut action = None;
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0))),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| action = dialog(app, ui.ctx(), &mut true),
        );
        (out, action)
    }

    fn click(app: &mut CadApp, ctx: &egui::Context, label: &str) -> Action {
        for _ in 0..3 {
            frame(app, ctx, Vec::new()).0.drop_without_applying_deltas();
        }
        let (out, _) = frame(app, ctx, Vec::new());
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing widget label {label}"));
        out.drop_without_applying_deltas();
        frame(app, ctx, vec![egui::Event::PointerMoved(pos)]).0.drop_without_applying_deltas();
        let (out, action) = frame(
            app,
            ctx,
            [true, false]
                .into_iter()
                .map(|pressed| egui::Event::PointerButton { pos, pressed, button: egui::PointerButton::Primary, modifiers: Default::default() })
                .collect(),
        );
        out.drop_without_applying_deltas();
        action
    }

    /// Reading current settings, changing one checkbox and confirming the real TXT2MTXT
    /// command's own state changes, mirroring `matchprop_dialog_checkboxes_and_bulk_buttons...`.
    #[test]
    fn txt2mtxt_dialog_checkboxes_round_trip_through_the_real_command() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        assert!(app.session.last_used.txt2mtxt.combine, "default settings");
        assert!(!app.session.last_used.txt2mtxt.wrap);

        let (cmd, params) = click(&mut app, &ctx, "Word-wrap text").expect("checkbox action");
        assert_eq!(cmd, "txt2mtxt.settings");
        assert_eq!(params, json!({"wrap": true}));
        app.run(cmd, params).unwrap();
        assert!(app.session.last_used.txt2mtxt.wrap, "the real command's state changed");

        let (cmd, params) = click(&mut app, &ctx, "Combine text into a single MTEXT").expect("checkbox action");
        assert_eq!(params, json!({"combine": false}));
        app.run(cmd, params).unwrap();
        assert!(!app.session.last_used.txt2mtxt.combine);

        // Reopening uses engine state, not a stale dialog-local copy.
        app.ui.dialog = None;
        app.run("ui.dialog.txt2mtxt", json!(null)).unwrap();
        assert_eq!(app.ui.dialog.as_deref(), Some("txt2mtxt"));
    }

    #[test]
    fn txt2mtxt_dialog_dispatch_does_not_start_or_replace_the_running_command() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.start("line");
        app.run("ui.dialog.txt2mtxt", json!(null)).unwrap();
        let ctx = egui::Context::default();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| crate::dialogs::show(&mut app, ui.ctx()));
        out.drop_without_applying_deltas();
        assert_eq!(app.ui.dialog.as_deref(), Some("txt2mtxt"));
        let (cmd, params) = click(&mut app, &ctx, "Word-wrap text").unwrap();
        app.run(cmd, params).unwrap();
        assert!(app.session.last_used.txt2mtxt.wrap);
        assert_eq!(app.session.running.as_ref().unwrap().id, "line");
        assert_eq!(app.session.doc().unwrap().model.len(), 0);
    }

    /// Mirrors `hostile_spacing_value_is_rejected_not_panicking` on the engine side: the
    /// command the dialog calls rejects an out-of-range spacing the same way the command-line
    /// Settings sub-prompt does, never applying it.
    #[test]
    fn hostile_spacing_value_through_the_backing_command_is_rejected() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let before = app.session.last_used.txt2mtxt.spacing;
        for bad in [json!(0), json!(-5.0), json!("nope"), json!(null)] {
            assert!(app.run("txt2mtxt.settings", json!({"spacing": bad})).is_err());
            assert_eq!(app.session.last_used.txt2mtxt.spacing, before, "rejected input never applies");
        }
        // A valid value still works, proving the path isn't broken end to end.
        app.run("txt2mtxt.settings", json!({"spacing": 3.0})).unwrap();
        assert_eq!(app.session.last_used.txt2mtxt.spacing, 3.0);
    }
}
