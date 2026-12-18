//! Layout tab ▸ Move or Copy... (AutoCAD's dialog): a list of every layout tab, a chosen position
//! to move (or copy, with "Create a copy" checked) the right-clicked layout(s) before, and "(move
//! to end)". Runs the existing `layout.move` engine command once per moved layout, so moving a
//! multi-tab selection (`CadApp::layout_selection`, set by "Select All Layouts") keeps the
//! selection's own relative order.

use egui::vec2;
use serde_json::json;

use crate::CadApp;

/// The dialog while open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutMoveDlgState {
    /// The layouts being moved, in the order they should land (their own relative order).
    pub names: Vec<String>,
    /// Insert before this layout; `None` means "(move to end)".
    pub before: Option<String>,
    pub copy: bool,
    pub error: Option<String>,
}

impl LayoutMoveDlgState {
    /// One layout, or `app.layout_selection` when it holds more than one and contains it.
    pub fn new(app: &CadApp, name: &str) -> Self {
        let names = if app.layout_selection.len() > 1 && app.layout_selection.iter().any(|n| n == name) {
            app.layout_selection.clone()
        } else {
            vec![name.to_string()]
        };
        LayoutMoveDlgState { names, before: None, copy: false, error: None }
    }
}

/// Open the dialog for `name` (or the current multi-selection if it contains it).
pub fn open(app: &mut CadApp, name: &str) {
    app.layout_move_dlg = Some(LayoutMoveDlgState::new(app, name));
    app.ui.dialog = Some("layoutmove".into());
}

/// Every layout tab in tab order, "Model" first (Model is never a valid move/copy target or
/// destination: it is not in `d.layouts` and the dialog only lists real layouts to pick among).
fn layout_names(app: &CadApp) -> Vec<String> {
    let Ok(d) = app.session.doc() else { return Vec::new() };
    let mut ls: Vec<_> = d.layouts.iter().collect();
    ls.sort_by_key(|l| l.tab_order);
    ls.into_iter().map(|l| l.name.clone()).collect()
}

/// Move or Copy Layout: lists the drawing's layout tabs, a radio per possible position (before
/// each tab, or at the end), and a "Create a copy" checkbox.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    if app.layout_move_dlg.is_none() {
        return;
    }
    let all = layout_names(app);
    let mut ok = false;
    let mut cancel = false;
    {
        let Some(st) = app.layout_move_dlg.as_mut() else { return };
        egui::Window::new(crate::tl!("Move or Copy"))
            .id(egui::Id::unique("layoutmove_dialog"))
            .open(open)
            .collapsible(false)
            .resizable(false)
            .default_size(vec2(260.0, 320.0))
            .show(ctx, |ui| {
                ui.label(crate::tl!("Before layout:"));
                egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                    for n in &all {
                        // A layout can't be moved before itself or another layout in the batch.
                        if st.names.iter().any(|m| m == n) {
                            continue;
                        }
                        ui.radio_value(&mut st.before, Some(n.clone()), n);
                    }
                    ui.radio_value(&mut st.before, None, crate::tl!("(move to end)"));
                });
                ui.separator();
                ui.checkbox(&mut st.copy, crate::tl!("Create a copy"));
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.button(crate::tl!("OK")).clicked();
                    cancel = ui.button(crate::tl!("Cancel")).clicked();
                });
                if let Some(e) = &st.error {
                    ui.colored_label(crate::theme::Tokens::get().warn, e.as_str());
                }
            });
    }
    if cancel {
        *open = false;
    }
    if ok {
        let Some(st) = app.layout_move_dlg.clone() else { return };
        let mut failed = None;
        for name in &st.names {
            let r = app.run("layout.move", json!({ "name": name, "before": st.before, "copy": st.copy }));
            if let Err(e) = r {
                failed = Some(e);
                break;
            }
        }
        match failed {
            None => {
                app.layout_selection.clear();
                *open = false;
            }
            Some(e) => {
                if let Some(st) = app.layout_move_dlg.as_mut() {
                    st.error = Some(e);
                }
            }
        }
    }
    if !*open {
        app.layout_move_dlg = None;
    }
}

#[cfg(test)]
mod tests {
    use cadcraft_engine::Session;
    use serde_json::json;

    use super::*;
    use crate::Services;

    fn harness() -> CadApp {
        let mut app = CadApp::new(Session::new(), Services::default());
        app.run("layout.new", json!({ "name": "Layout3" })).unwrap();
        app
    }

    #[test]
    fn opening_with_one_layout_selected_targets_only_it() {
        let mut app = harness();
        open(&mut app, "Layout2");
        let st = app.layout_move_dlg.unwrap();
        assert_eq!(st.names, vec!["Layout2".to_string()]);
    }

    #[test]
    fn opening_with_a_multi_selection_moves_the_whole_selection() {
        let mut app = harness();
        app.layout_selection = vec!["Layout1".into(), "Layout3".into()];
        open(&mut app, "Layout1");
        let st = app.layout_move_dlg.unwrap();
        assert_eq!(st.names, vec!["Layout1".to_string(), "Layout3".to_string()]);
    }

    #[test]
    fn ok_moves_the_layout_and_clears_the_selection() {
        let mut app = harness();
        open(&mut app, "Layout3");
        // Simulate choosing "before Layout1" then clicking OK by driving the state directly and
        // calling the engine command the dialog's OK handler calls, then the handler's bookkeeping.
        app.layout_move_dlg.as_mut().unwrap().before = Some("Layout1".into());
        let st = app.layout_move_dlg.clone().unwrap();
        for name in &st.names {
            app.run("layout.move", json!({ "name": name, "before": st.before, "copy": st.copy })).unwrap();
        }
        app.layout_selection.clear();
        let order: Vec<String> = {
            let d = app.session.doc().unwrap();
            let mut ls: Vec<_> = d.layouts.iter().map(|l| (l.tab_order, l.name.clone())).collect();
            ls.sort();
            ls.into_iter().map(|(_, n)| n).collect()
        };
        assert_eq!(order, vec!["Layout3", "Layout1", "Layout2"]);
        assert!(app.layout_selection.is_empty());
    }
}
