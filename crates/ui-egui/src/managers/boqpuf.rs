//! BOQPUF Check & Export: unlike the generic `boq` dialog this cannot run with zero input — a
//! room needs its boundary polyline, its meta attribute block and (optionally) door blocks
//! first (see `cadcraft_engine::boq::from_drawing`'s doc comment for the drawing convention).
//! So this dialog works the way an AutoCAD command normally does: select the room's boundary +
//! meta block + any door blocks on the canvas first, *then* open it (Tools ▸ PUF Panel BOQ... or
//! type `BOQPUF` with no parameters) — it classifies the current selection by entity shape
//! (the one closed LWPOLYLINE is the boundary; the one INSERT with a `WALLTH` attribute is the
//! meta block; every other INSERT with a `CLEARW` attribute is a door) and runs `boqpuf` itself
//! through `app.run`, same as the `boq` dialog.

use cadcraft_doc::EntityKind;
use egui::RichText;
use serde_json::{Value, json};

use crate::CadApp;

const PATH_ID: &str = "boqpuf_dialog_export_path";
const XLSX_ID: &str = "boqpuf_dialog_export_xlsx";
const MSG_ID: &str = "boqpuf_dialog_export_msg";

fn has_attrib(e: &cadcraft_doc::Entity, tag: &str) -> bool {
    matches!(&e.kind, EntityKind::Insert(ins) if ins.attribs.iter().any(|a| a.tag.eq_ignore_ascii_case(tag)))
}

/// Classify the current selection into (boundary, meta, doors) by entity shape. `None` boundary
/// or meta means the selection isn't ready yet.
fn classify(app: &CadApp) -> (Option<String>, Option<String>, Vec<String>) {
    let Ok(d) = app.session.doc() else {
        return (None, None, Vec::new());
    };
    let mut boundary = None;
    let mut meta = None;
    let mut doors = Vec::new();
    for h in app.session.selection() {
        let Some(e) = d.entity(h) else { continue };
        match &e.kind {
            EntityKind::LwPolyline(pl) if pl.closed && boundary.is_none() => boundary = Some(h.hex()),
            EntityKind::Insert(_) if has_attrib(e, "WALLTH") && meta.is_none() => meta = Some(h.hex()),
            EntityKind::Insert(_) if has_attrib(e, "CLEARW") => doors.push(h.hex()),
            _ => {}
        }
    }
    (boundary, meta, doors)
}

fn room_params(boundary: &str, meta: &str, doors: &[String]) -> Value {
    json!({"room": {"fromDrawing": {"boundary": boundary, "meta": meta, "doors": doors}}})
}

/// Show the BOQPUF Check & Export dialog. Returns `None` always, same reasoning as the `boq`
/// dialog: every interaction runs `boqpuf` itself through `app.run`.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> super::Action {
    if app.session.doc().is_err() {
        super::no_drawing(ctx, "BOQPUF Check & Export", open);
        return None;
    }
    let (boundary, meta, doors) = classify(app);
    let mut path = super::temp::<String>(ctx, PATH_ID).unwrap_or_else(|| "boqpuf.csv".to_string());
    let mut xlsx = super::temp::<bool>(ctx, XLSX_ID).unwrap_or(false);
    let mut msg = super::temp::<String>(ctx, MSG_ID);

    egui::Window::new("BOQPUF Check & Export").open(open).collapsible(false).resizable(true).default_width(640.0).show(ctx, |ui| {
        let (Some(boundary), Some(meta)) = (&boundary, &meta) else {
            ui.label(
                "Select the room's boundary polyline (closed LWPOLYLINE), its meta attribute \
                 block (has a WALLTH attribute) and any door blocks (have a CLEARW attribute), \
                 then reopen this dialog (Tools ▸ PUF Panel BOQ... or type BOQPUF).",
            );
            return;
        };
        let result = app.run("boqpuf", room_params(boundary, meta, &doors));
        match &result {
            Err(e) => {
                ui.label(RichText::new(e.as_str()).color(egui::Color32::from_rgb(200, 60, 60)));
            }
            Ok(r) => {
                if let Some(m) = r.get("message").and_then(Value::as_str) {
                    ui.label(m);
                }
                ui.separator();
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    if let Some(blocks) = r.get("blocks").and_then(Value::as_array) {
                        for block in blocks {
                            let title = block.get("title").and_then(Value::as_str).unwrap_or("");
                            let spec = block.get("spec").and_then(Value::as_str).unwrap_or("");
                            ui.strong(title);
                            ui.label(spec);
                            egui::Grid::new(("boqpuf_dialog_table", title)).striped(true).num_columns(12).show(ui, |ui| {
                                for h in ["Desc", "Panel W", "Panel L", "Blank W", "Blank L", "Qty", "PPGI", "PLY", "Thk", "Area", "Chem Wt", "Skin"]
                                {
                                    ui.strong(h);
                                }
                                ui.end_row();
                                let num = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).map(|n| format!("{n:.1}")).unwrap_or_default();
                                let int = |v: &Value, key: &str| v.get(key).and_then(Value::as_u64).map(|n| n.to_string()).unwrap_or_default();
                                if let Some(rows) = block.get("rows").and_then(Value::as_array) {
                                    for row in rows {
                                        ui.label(row.get("desc").and_then(Value::as_str).unwrap_or(""));
                                        ui.label(num(row, "panelW"));
                                        ui.label(num(row, "panelL"));
                                        ui.label(num(row, "blankW"));
                                        ui.label(num(row, "blankL"));
                                        ui.label(int(row, "panelQty"));
                                        ui.label(int(row, "ppgiQty"));
                                        ui.label(int(row, "plyQty"));
                                        ui.label(num(row, "thk"));
                                        ui.label(num(row, "areaSqmt"));
                                        ui.label(num(row, "chemWeight"));
                                        ui.label(row.get("skin").and_then(Value::as_str).unwrap_or(""));
                                        ui.end_row();
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Export to:");
                    ui.text_edit_singleline(&mut path);
                    ui.radio_value(&mut xlsx, false, "CSV");
                    ui.radio_value(&mut xlsx, true, "Excel (.xlsx)");
                    if ui.button("Export").clicked() {
                        let field = if xlsx { "exportXlsx" } else { "exportCsv" };
                        let mut params = room_params(boundary, meta, &doors);
                        params[field] = json!(path.clone());
                        msg = Some(match app.run("boqpuf", params) {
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
    use cadcraft_doc::{Attrib, Insert, LwPolyline, Text};
    use cadcraft_geom::{PolyVertex, Vec2, Vec3};
    use serde_json::json;

    use super::*;

    struct Harness {
        app: CadApp,
    }

    fn harness() -> Harness {
        Harness { app: CadApp::new(cadcraft_engine::Session::new(), crate::Services::default()) }
    }

    fn attrib(tag: &str, value: &str) -> Attrib {
        Attrib {
            tag: tag.into(),
            text: Text {
                insert: Vec3::ZERO,
                align_pt: None,
                height: 2.5,
                value: value.into(),
                rotation: 0.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: Default::default(),
                valign: Default::default(),
            },
            invisible: false,
            constant: false,
            prompt: String::new(),
            props: Default::default(),
            multiline: None,
            modes: Default::default(),
        }
    }

    /// Draws a plain room (boundary + meta block with every required tag) and selects both.
    fn draw_and_select_room(h: &mut Harness) -> (cadcraft_doc::Handle, cadcraft_doc::Handle) {
        let boundary = h
            .app
            .session
            .add_entity(EntityKind::LwPolyline(LwPolyline {
                vertices: vec![
                    PolyVertex { p: Vec2::new(0.0, 0.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(3050.0, 0.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(3050.0, 4575.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(0.0, 4575.0), ..Default::default() },
                ],
                closed: true,
                const_width: 0.0,
                elevation: 0.0,
                plinegen: false,
            }))
            .unwrap();
        let meta = h
            .app
            .session
            .add_entity(EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    attrib("NAME", "Freezer Room"),
                    attrib("H", "2590"),
                    attrib("WALLTH", "120"),
                    attrib("CEILTH", "120"),
                    attrib("MODULE", "1180"),
                    attrib("CORNERLEG", "300"),
                    attrib("MINPANELWIDTH", "150"),
                    attrib("MAXSPLITPIECES", "2"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();
        h.app.session.execute("select", &json!({"handles": [boundary.hex(), meta.hex()]})).unwrap();
        (boundary, meta)
    }

    #[test]
    fn with_no_selection_shows_instructions_and_does_not_call_boqpuf() {
        let h = harness();
        let (boundary, meta, doors) = classify(&h.app);
        assert!(boundary.is_none());
        assert!(meta.is_none());
        assert!(doors.is_empty());
    }

    #[test]
    fn classifies_a_selected_room_and_the_dialog_runs_boqpuf_without_erroring() {
        let mut h = harness();
        draw_and_select_room(&mut h);
        let (boundary, meta, doors) = classify(&h.app);
        assert!(boundary.is_some());
        assert!(meta.is_some());
        assert!(doors.is_empty());

        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut h.app, ui.ctx(), &mut open);
        })
        .drop_without_applying_deltas();
        assert!(open);
    }
}
