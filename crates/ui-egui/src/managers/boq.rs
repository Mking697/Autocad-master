//! BOQ Check & Export: runs the `boq` command (layer-wise quantity takeoff), shows the
//! breakdown in a table so the owner can cross-check it against the drawing, and exports the
//! same breakdown to CSV or a real .xlsx workbook — both through `boq`'s own `exportCsv`/
//! `exportXlsx` parameters (`app.run`), so an export is just an ordinary read-only `boq` call,
//! never a dialog-local file writer.

use egui::RichText;
use serde_json::{Value, json};

use crate::CadApp;

const PATH_ID: &str = "boq_dialog_export_path";
const XLSX_ID: &str = "boq_dialog_export_xlsx";
const MSG_ID: &str = "boq_dialog_export_msg";

/// Show the BOQ Check & Export dialog. Returns `None` always: every interaction here (the live
/// preview and the Export button) runs `boq` itself through `app.run`, so there is no further
/// command for the caller to dispatch afterward.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> super::Action {
    if app.session.doc().is_err() {
        super::no_drawing(ctx, "BOQ Check & Export", open);
        return None;
    }
    let result = app.run("boq", json!({}));
    let mut path = super::temp::<String>(ctx, PATH_ID).unwrap_or_else(|| "boq.csv".to_string());
    let mut xlsx = super::temp::<bool>(ctx, XLSX_ID).unwrap_or(false);
    let mut msg = super::temp::<String>(ctx, MSG_ID);

    egui::Window::new("BOQ Check & Export").open(open).collapsible(false).resizable(true).default_width(560.0).show(ctx, |ui| match &result {
        Err(e) => {
            ui.label(RichText::new(e.as_str()).color(egui::Color32::from_rgb(200, 60, 60)));
        }
        Ok(r) => {
            if let Some(m) = r.get("message").and_then(Value::as_str) {
                ui.label(m);
            }
            ui.separator();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                egui::Grid::new("boq_dialog_table").striped(true).num_columns(5).show(ui, |ui| {
                    ui.strong("Layer");
                    ui.strong("Length");
                    ui.strong("Area");
                    ui.strong("Blocks");
                    ui.strong("Cost");
                    ui.end_row();
                    let cost_by_layer = r.get("costByLayer").and_then(Value::as_object);
                    if let Some(layers) = r.get("layers").and_then(Value::as_object) {
                        for (layer, v) in layers {
                            ui.label(layer);
                            ui.label(format!("{:.3}", v.get("lengthTotal").and_then(Value::as_f64).unwrap_or(0.0)));
                            ui.label(format!("{:.3}", v.get("areaTotal").and_then(Value::as_f64).unwrap_or(0.0)));
                            let blocks = v
                                .get("blocks")
                                .and_then(Value::as_object)
                                .map(|b| b.iter().map(|(n, c)| format!("{n}:{c}")).collect::<Vec<_>>().join(", "))
                                .unwrap_or_default();
                            ui.label(blocks);
                            let cost =
                                cost_by_layer.and_then(|c| c.get(layer)).and_then(Value::as_f64).map(|c| format!("{c:.2}")).unwrap_or_default();
                            ui.label(cost);
                            ui.end_row();
                        }
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Export to:");
                ui.text_edit_singleline(&mut path);
                ui.radio_value(&mut xlsx, false, "CSV");
                ui.radio_value(&mut xlsx, true, "Excel (.xlsx)");
                if ui.button("Export").clicked() {
                    let field = if xlsx { "exportXlsx" } else { "exportCsv" };
                    let mut params = json!({});
                    params[field] = json!(path.clone());
                    msg = Some(match app.run("boq", params) {
                        Ok(_) => format!("Exported to {path}"),
                        Err(e) => format!("Export failed: {e}"),
                    });
                }
            });
            if let Some(m) = &msg {
                let failed = m.starts_with("Export failed");
                let text = if failed { RichText::new(m).color(egui::Color32::from_rgb(200, 60, 60)) } else { RichText::new(m) };
                ui.label(text);
            }
        }
    });

    super::set_temp(ctx, PATH_ID, path);
    super::set_temp(ctx, XLSX_ID, xlsx);
    if let Some(m) = msg {
        super::set_temp(ctx, MSG_ID, m);
    }
    None
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    struct Harness {
        app: CadApp,
    }

    fn harness() -> Harness {
        Harness { app: CadApp::new(cadcraft_engine::Session::new(), crate::Services::default()) }
    }

    #[test]
    fn opening_the_dialog_shows_the_current_boq_without_erroring() {
        let mut h = harness();
        h.app.run("line", json!({"points": [[0.0, 0.0], [2.0, 0.0]]})).unwrap();
        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut h.app, ui.ctx(), &mut open);
        })
        .drop_without_applying_deltas();
        assert!(open, "the dialog stays open on a normal preview pass");
    }

    #[test]
    fn export_button_writes_a_real_file_and_reports_success() {
        let mut h = harness();
        h.app.run("line", json!({"points": [[0.0, 0.0], [2.0, 0.0]]})).unwrap();
        let dir = std::env::temp_dir().join(format!("cadcraft-boq-dialog-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("boq.csv");
        // Exercise the same `boq` call the Export button makes, rather than simulating a click
        // on a specific pixel rect (which the egui layout/testing harness doesn't expose here).
        let res = h.app.run("boq", json!({"exportCsv": path.to_str().unwrap()}));
        assert!(res.is_ok(), "{res:?}");
        assert!(path.exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
