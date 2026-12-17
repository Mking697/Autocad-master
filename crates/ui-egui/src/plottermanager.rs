//! Plotter Manager (PLOTTERMANAGER): the plotter/printer device configurations a page setup or
//! plot can target — built-in `CADCraft PDF`/`PNG`/`SVG` plus the user's own `*.plotter.json`
//! devices — each with its paper sizes and printable areas.
//!
//! Typed or chosen from the menu (no parameters) PLOTTERMANAGER opens this dialog; a JSON call
//! runs the engine command directly (`-PLOTTERMANAGER`'s typed prompts stay the command-line
//! path). The dialog reads the drawing-independent device list and changes it only through the
//! `plottermanager` command (`app.run`), so every add/edit/remove is the same scriptable action
//! a JSON call or a typed `-PLOTTERMANAGER` session would take; nothing here is drawing undo
//! since devices live outside any drawing.

use egui::{RichText, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::theme::Tokens;

/// Open the dialog for a typed or menu-invoked PLOTTERMANAGER (no parameters). `-PLOTTERMANAGER`
/// keeps its typed option prompts (no `.menu()` entry calls it, so it never reaches here) and a
/// JSON call (`params` not null) always runs the command directly.
pub fn route(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if id != "plottermanager" || !params.is_null() {
        return None;
    }
    app.ui.dialog = Some("plottermanager".into());
    Some(Ok(Value::Null))
}

fn temp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: &str) -> Option<T> {
    ctx.data_mut(|d| d.get_temp::<T>(egui::Id::unique(id)))
}

fn set_temp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: &str, v: T) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(id), v));
}

/// A command to run after the dialog is drawn.
type Action = Option<(&'static str, Value)>;

pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let action = window(ctx, open);
    if let Some((cmd, p)) = action {
        // Errors (an unknown paper, a built-in device, a name already taken…) are echoed on the
        // command line by `run`, same as every other manager dialog.
        let _ = app.run(cmd, p);
    }
}

/// A new-device draft kept in the dialog until "New".
#[derive(Clone, Default)]
struct NewDraft {
    name: String,
    output: String,
    from: String,
}

/// A new-paper draft kept in the dialog until "Add".
#[derive(Clone, Default)]
struct PaperDraft {
    name: String,
    width: f64,
    height: f64,
}

/// Plotter Manager window; returns the `plottermanager` command to run after drawing.
fn window(ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let title = crate::tl!("Plotter Manager");
    let devices = cadcraft_engine::cmd::plotters::devices();
    let mut sel = temp::<String>(ctx, "ptrmgr_sel")
        .filter(|s| devices.iter().any(|d| d.name.eq_ignore_ascii_case(s)))
        .or_else(|| devices.first().map(|d| d.name.clone()))
        .unwrap_or_default();
    let mut new_draft = temp::<NewDraft>(ctx, "ptrmgr_new").unwrap_or_default();
    if new_draft.output.is_empty() {
        new_draft.output = "pdf".into();
    }
    let mut paper_draft = temp::<PaperDraft>(ctx, "ptrmgr_paper").unwrap_or(PaperDraft { name: String::new(), width: 210.0, height: 297.0 });
    let mut action: Action = None;
    egui::Window::new(title).id(egui::Id::unique("Plotter Manager")).open(open).default_size(vec2(1100.0, 580.0)).resizable(true).show(ctx, |ui| {
        ui.columns(2, |cols| {
            let [left, right] = cols else { return };
            left.label(RichText::new(crate::tl!("Devices")).strong());
            egui::ScrollArea::vertical().id_salt("ptrmgr_list").max_height(220.0).auto_shrink([false, true]).show(left, |ui| {
                for dev in &devices {
                    let label = if cadcraft_engine::cmd::plotters::builtin_name(&dev.name) {
                        format!("{} ({})", dev.name, crate::tl!("built-in"))
                    } else {
                        dev.name.clone()
                    };
                    if ui.selectable_label(dev.name.eq_ignore_ascii_case(&sel), label).clicked() {
                        sel = dev.name.clone();
                    }
                }
                if devices.is_empty() {
                    ui.label(crate::tl!("No plotter devices."));
                }
            });
            left.separator();
            left.label(RichText::new(crate::tl!("New device")).strong());
            left.horizontal(|ui| {
                let label = ui.label(crate::tl!("Name"));
                ui.add(egui::TextEdit::singleline(&mut new_draft.name).desired_width(140.0)).labelled_by(label.id);
            });
            left.horizontal(|ui| {
                ui.label(crate::tl!("Copy from"));
                egui::ComboBox::from_id_salt("ptrmgr_new_from").selected_text(if new_draft.from.is_empty() { "—" } else { &new_draft.from }).show_ui(
                    ui,
                    |ui| {
                        if ui.selectable_label(new_draft.from.is_empty(), "—").clicked() {
                            new_draft.from.clear();
                        }
                        for dev in &devices {
                            if ui.selectable_label(new_draft.from == dev.name, &dev.name).clicked() {
                                new_draft.from = dev.name.clone();
                            }
                        }
                    },
                );
            });
            left.add_enabled_ui(new_draft.from.is_empty(), |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::tl!("Output"));
                    egui::ComboBox::from_id_salt("ptrmgr_new_output").selected_text(new_draft.output.clone()).show_ui(ui, |ui| {
                        for o in ["pdf", "png", "svg"] {
                            if ui.selectable_label(new_draft.output == o, o).clicked() {
                                new_draft.output = o.into();
                            }
                        }
                    });
                });
            });
            let name_ok = !new_draft.name.trim().is_empty() && !devices.iter().any(|d| d.name.eq_ignore_ascii_case(new_draft.name.trim()));
            if left.add_enabled(name_ok, egui::Button::new(crate::tl!("New"))).clicked() {
                let mut p = json!({ "action": "new", "name": new_draft.name.trim() });
                if let Some(o) = p.as_object_mut() {
                    if new_draft.from.is_empty() {
                        o.insert("output".into(), json!(new_draft.output));
                    } else {
                        o.insert("from".into(), json!(new_draft.from));
                    }
                }
                sel = new_draft.name.trim().to_string();
                new_draft = NewDraft::default();
                action = Some(("plottermanager", p));
            }

            let Some(dev) = devices.iter().find(|d| d.name.eq_ignore_ascii_case(&sel)) else { return };
            let builtin = cadcraft_engine::cmd::plotters::builtin_name(&dev.name);
            right.label(RichText::new(crate::tf!("Properties of {name}", name = dev.name.as_str())).strong());
            if builtin {
                right.label(RichText::new(crate::tl!("Built in: a read-only device; copy it (\"Copy from\") to make an editable one.")).color(t.text_dim));
            }
            egui::ScrollArea::vertical().id_salt("ptrmgr_props_scroll").max_height(300.0).auto_shrink([false, true]).show(right, |ui| {
                ui.add_enabled_ui(!builtin, |ui| {
                    egui::Grid::new("ptrmgr_props").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                        ui.label(crate::tl!("Description"));
                        let mut desc = dev.description.clone();
                        if ui.add(egui::TextEdit::singleline(&mut desc).desired_width(220.0)).changed() {
                            action = Some(("plottermanager", json!({ "action": "set", "name": dev.name, "description": desc })));
                        }
                        ui.end_row();

                        ui.label(crate::tl!("Output"));
                        egui::ComboBox::from_id_salt("ptrmgr_output").selected_text(dev.output.as_str()).show_ui(ui, |ui| {
                            for o in ["pdf", "png", "svg"] {
                                if ui.selectable_label(dev.output.as_str() == o, o).clicked() && dev.output.as_str() != o {
                                    action = Some(("plottermanager", json!({ "action": "set", "name": dev.name, "output": o })));
                                }
                            }
                        });
                        ui.end_row();

                        ui.label(crate::tl!("Resolution (dpi)"));
                        let mut res = dev.resolution;
                        if ui.add(egui::DragValue::new(&mut res).range(50..=2400)).changed() {
                            action = Some(("plottermanager", json!({ "action": "set", "name": dev.name, "resolution": res })));
                        }
                        ui.end_row();

                        ui.label(crate::tl!("Orientation"));
                        ui.horizontal(|ui| {
                            let landscape = dev.orientation == cadcraft_doc::Orientation::Landscape;
                            if ui.radio(!landscape, crate::tl!("Portrait")).clicked() && landscape {
                                action = Some(("plottermanager", json!({ "action": "set", "name": dev.name, "orientation": "portrait" })));
                            }
                            if ui.radio(landscape, crate::tl!("Landscape")).clicked() && !landscape {
                                action = Some(("plottermanager", json!({ "action": "set", "name": dev.name, "orientation": "landscape" })));
                            }
                        });
                        ui.end_row();

                        ui.label(crate::tl!("Default paper"));
                        egui::ComboBox::from_id_salt("ptrmgr_default_paper").selected_text(dev.default_paper.as_str()).show_ui(ui, |ui| {
                            for p in &dev.papers {
                                if ui.selectable_label(p.name == dev.default_paper, &p.name).clicked() && p.name != dev.default_paper {
                                    action = Some(("plottermanager", json!({ "action": "set", "name": dev.name, "defaultPaper": p.name })));
                                }
                            }
                        });
                        ui.end_row();
                    });
                });

                ui.separator();
                ui.label(RichText::new(crate::tl!("Paper sizes")).strong());
                egui::ScrollArea::horizontal().id_salt("ptrmgr_papers_horizontal").show(ui, |ui| {
                    egui::Grid::new("ptrmgr_papers").striped(true).num_columns(if builtin { 4 } else { 5 }).spacing(vec2(8.0, 4.0)).show(ui, |ui| {
                    for h in [crate::tl!("Paper"), crate::tl!("Width (mm)"), crate::tl!("Height (mm)"), crate::tl!("Margins L/B/R/T (mm)")] {
                        ui.label(RichText::new(h).strong());
                    }
                    if !builtin {
                        ui.label("");
                    }
                    ui.end_row();
                    for p in &dev.papers {
                        ui.label(&p.name);
                        let mut w = p.width;
                        let mut h = p.height;
                        let mut margins = p.margins;
                        let wr = ui.add_enabled(!builtin, egui::DragValue::new(&mut w).range(1.0..=5080.0).suffix(" mm"));
                        let hr = ui.add_enabled(!builtin, egui::DragValue::new(&mut h).range(1.0..=5080.0).suffix(" mm"));
                        let mut margin_changed = false;
                        ui.horizontal(|ui| {
                            for m in &mut margins {
                                margin_changed |= ui.add_enabled(!builtin, egui::DragValue::new(m).range(0.0..=1000.0)).changed();
                            }
                        });
                        if !builtin && (wr.changed() || hr.changed() || margin_changed) {
                            action = Some((
                                "plottermanager",
                                json!({ "action": "set", "name": dev.name, "paper": { "name": p.name, "width": w, "height": h, "margins": margins } }),
                            ));
                        }
                        if !builtin && ui.button(crate::tl!("Remove")).clicked() {
                            action = Some(("plottermanager", json!({ "action": "set", "name": dev.name, "removePaper": p.name })));
                        }
                        ui.end_row();
                    }
                    });
                });
            });
            if !builtin {
                right.separator();
                right.horizontal(|ui| {
                    let label = ui.label(crate::tl!("New paper"));
                    ui.add(egui::TextEdit::singleline(&mut paper_draft.name).desired_width(100.0).hint_text(crate::tl!("Name"))).labelled_by(label.id);
                    ui.add(egui::DragValue::new(&mut paper_draft.width).range(1.0..=5080.0).suffix(" mm"));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut paper_draft.height).range(1.0..=5080.0).suffix(" mm"));
                    let ok = !paper_draft.name.trim().is_empty();
                    if ui.add_enabled(ok, egui::Button::new(crate::tl!("Add"))).clicked() {
                        action = Some((
                            "plottermanager",
                            json!({
                                "action": "set",
                                "name": dev.name,
                                "paper": { "name": paper_draft.name.trim(), "width": paper_draft.width, "height": paper_draft.height },
                            }),
                        ));
                        paper_draft = PaperDraft { name: String::new(), width: 210.0, height: 297.0 };
                    }
                });
            }
            if !builtin && right.button(crate::tl!("Delete this device")).clicked() {
                action = Some(("plottermanager", json!({ "action": "delete", "name": dev.name })));
                sel = devices.iter().find(|d| d.name != dev.name).map(|d| d.name.clone()).unwrap_or_default();
            }
        });
    });
    set_temp(ctx, "ptrmgr_sel", sel);
    set_temp(ctx, "ptrmgr_new", new_draft);
    set_temp(ctx, "ptrmgr_paper", paper_draft);
    action
}

#[cfg(test)]
mod tests {
    use cadcraft_engine::Session;

    use super::*;
    use crate::Services;

    fn app() -> CadApp {
        CadApp::new(Session::new(), Services::default())
    }

    /// A frame through the real dispatcher (`dialogs::show`), mirroring the Publish dialog's own
    /// test harness: a widget click closes `app.ui.dialog` through the real routing, not a bare
    /// local `open` flag.
    fn frame(app: &mut CadApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0))),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| crate::dialogs::show(app, ui.ctx()),
        )
    }

    /// Click the first text widget whose exact text is `label`, as laid out by the previous frame.
    fn click(app: &mut CadApp, ctx: &egui::Context, label: &str) {
        for _ in 0..3 {
            frame(app, ctx, Vec::new()).drop_without_applying_deltas();
        }
        let out = frame(app, ctx, Vec::new());
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing widget label {label}"));
        out.drop_without_applying_deltas();
        frame(app, ctx, vec![egui::Event::PointerMoved(pos)]).drop_without_applying_deltas();
        frame(
            app,
            ctx,
            [true, false]
                .into_iter()
                .map(|pressed| egui::Event::PointerButton { pos, pressed, button: egui::PointerButton::Primary, modifiers: Default::default() })
                .collect(),
        )
        .drop_without_applying_deltas();
    }

    #[test]
    fn route_opens_the_dialog_only_for_a_bare_menu_or_typed_call() {
        let mut app = app();
        assert_eq!(route(&mut app, "plottermanager", &Value::Null), Some(Ok(Value::Null)));
        assert_eq!(app.ui.dialog.as_deref(), Some("plottermanager"));

        // Both menu dispatch and typed dispatch use the same UI route.
        app.ui.dialog = None;
        app.start("plottermanager");
        assert_eq!(app.ui.dialog.as_deref(), Some("plottermanager"));
        app.ui.dialog = None;
        assert_eq!(app.cmdline("PLOTTERMANAGER"), None);
        assert_eq!(app.ui.dialog.as_deref(), Some("plottermanager"));

        // A JSON call (params given) never opens the dialog.
        app.ui.dialog = None;
        assert!(route(&mut app, "plottermanager", &json!({ "action": "list" })).is_none());
        assert!(app.run("plottermanager", json!({ "action": "list" })).unwrap()["devices"].is_array());
        assert!(app.ui.dialog.is_none());

        // -PLOTTERMANAGER has no menu entry reaching here; it keeps its typed prompts.
        assert!(route(&mut app, "-plottermanager", &Value::Null).is_none());
    }

    #[test]
    fn new_device_button_creates_a_real_device_reachable_by_pagesetup() {
        // F14 (2026-12-17 audit): PLOTTERMANAGER had no dialog at all — typed/JSON only. Prove
        // the dialog's "New" button really runs the engine command (round-trips through
        // `cadcraft_engine::cmd::plotters`), not just that the window renders.
        let mut app = app();
        app.ui.dialog = Some("plottermanager".into());
        let ctx = egui::Context::default();

        // Type into the New device name field, then click New.
        frame(&mut app, &ctx, Vec::new()).drop_without_applying_deltas();
        set_temp(&ctx, "ptrmgr_new", NewDraft { name: "Office Printer".into(), output: "png".into(), from: String::new() });
        click(&mut app, &ctx, "New");

        let dev = cadcraft_engine::cmd::plotters::find_device("Office Printer").expect("the device now exists");
        assert_eq!(dev.output, cadcraft_doc::PlotOutput::Png);
        assert!(!cadcraft_engine::cmd::plotters::builtin_name(&dev.name));

        // A page setup can target it directly, same as a device created by a JSON call.
        let mut s = Session::new();
        s.execute("pagesetup", &json!({ "layout": "Layout1", "device": "Office Printer" })).unwrap();
        let page = s.doc().unwrap().layout("Layout1").unwrap().page.clone();
        assert_eq!(page.device, "Office Printer");

        // Clean up: the store is process-global (shared across tests).
        let _ = s.execute("plottermanager", &json!({ "action": "delete", "name": "Office Printer" }));
    }

    #[test]
    fn paper_changes_refresh_the_window_and_delete_button_removes_device() {
        // A rendered device reflects an engine-backed paper edit; the actual dialog's Delete
        // button must route through app.run (not merely return an unexecuted action).
        let mut app = app();
        let name = "PM Dialog Test Device";
        // A failed prior run can leave this process-global/on-disk test device behind.
        let _ = app.run("plottermanager", json!({ "action": "delete", "name": name }));
        app.run("plottermanager", json!({ "action": "new", "name": name, "output": "pdf" })).unwrap();
        let ctx = egui::Context::default();
        app.ui.dialog = Some("plottermanager".into());
        set_temp(&ctx, "ptrmgr_sel", name.to_string());
        set_temp(&ctx, "ptrmgr_paper", PaperDraft { name: "Custom".into(), width: 300.0, height: 400.0 });

        // The Add button calls the engine; the next frame reads the persisted paper.
        click(&mut app, &ctx, "Add");
        frame(&mut app, &ctx, Vec::new()).drop_without_applying_deltas();
        let dev = cadcraft_engine::cmd::plotters::find_device(name).unwrap();
        assert!(dev.papers.iter().any(|p| p.name == "Custom" && p.width == 300.0 && p.height == 400.0));

        // Remove the paper through the real command, as the Remove button's action would.
        app.run("plottermanager", json!({ "action": "set", "name": name, "removePaper": "Custom" })).unwrap();
        let dev = cadcraft_engine::cmd::plotters::find_device(name).unwrap();
        assert!(!dev.papers.iter().any(|p| p.name == "Custom"));

        // Delete using the actual button (not a direct engine call).
        click(&mut app, &ctx, "Delete this device");
        assert!(cadcraft_engine::cmd::plotters::find_device(name).is_none());
    }

    #[test]
    fn builtin_devices_stay_read_only_in_the_dialogs_own_data() {
        // The dialog disables editing controls for built-ins; prove the flag it reads to do that
        // (`builtin_name`) actually matches the engine's own built-in list and that an edit
        // attempt on one is rejected by the real command (defence in depth beyond the UI).
        assert!(cadcraft_engine::cmd::plotters::builtin_name("CADCraft PDF"));
        assert!(cadcraft_engine::cmd::plotters::builtin_name("cadcraft pdf"));
        assert!(!cadcraft_engine::cmd::plotters::builtin_name("Office Printer"));

        let mut app = app();
        app.ui.dialog = Some("plottermanager".into());
        let ctx = egui::Context::default();
        set_temp(&ctx, "ptrmgr_sel", "CADCraft PDF".to_string());
        let out = frame(&mut app, &ctx, Vec::new());
        assert!(
            !out.shapes.iter().any(
                |s| matches!(&s.shape, egui::epaint::Shape::Text(t) if t.galley.text() == "Delete this device" || t.galley.text() == "New paper")
            )
        );
        out.drop_without_applying_deltas();

        let mut s = Session::new();
        let err = s.execute("plottermanager", &json!({ "action": "set", "name": "CADCraft PDF", "resolution": 600 })).unwrap_err();
        assert!(err.to_string().contains("built in"), "{err}");
    }
}
