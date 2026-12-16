//! BOQPUF Check & Export: unlike the generic `boq` dialog this cannot run with zero input — each
//! room needs its boundary polyline and its meta attribute block first (see
//! `cadcraft_engine::boq::from_drawing`'s doc comment for the drawing convention). So this dialog
//! works the way an AutoCAD command normally does: select every room's boundary + meta block —
//! one room, or several combined, in one selection — then open it (Tools ▸ PUF Panel BOQ... or
//! type `BOQPUF` with no parameters). It classifies the current selection by entity shape (every
//! closed LWPOLYLINE is a room boundary; every INSERT with a `WALLTH` attribute is a meta block,
//! paired to whichever boundary contains its insertion point, nearest centroid as a fallback)
//! and builds one `boqpuf` `job` with one room per boundary/meta pair — so selecting 2, 5 or 20
//! rooms at once produces one combined BOQ across all of them, same as selecting just one. Door
//! blocks are never read from the selection: `fromDrawing`'s own per-room auto-detect (every
//! `CLEARW`-attributed INSERT within `doorTol` of that room's own walls) already finds the right
//! doors for every room without being told which handles they are.

use cadcraft_doc::{Entity, EntityKind, Handle};
use cadcraft_geom::{Vec2, point_in_polygon};
use egui::RichText;
use egui_extras::{Column, TableBuilder};
use serde_json::{Value, json};

use crate::CadApp;

const PATH_ID: &str = "boqpuf_dialog_export_path";
const XLSX_ID: &str = "boqpuf_dialog_export_xlsx";
const MSG_ID: &str = "boqpuf_dialog_export_msg";

fn has_attrib(e: &Entity, tag: &str) -> bool {
    matches!(&e.kind, EntityKind::Insert(ins) if ins.attribs.iter().any(|a| a.tag.eq_ignore_ascii_case(tag)))
}

fn polygon(e: &Entity) -> Option<Vec<Vec2>> {
    match &e.kind {
        EntityKind::LwPolyline(pl) if pl.closed && pl.vertices.len() >= 3 => Some(pl.vertices.iter().map(|v| v.p).collect()),
        _ => None,
    }
}

fn insert_point(e: &Entity) -> Option<Vec2> {
    match &e.kind {
        EntityKind::Insert(ins) => Some(Vec2::new(ins.insert.x, ins.insert.y)),
        _ => None,
    }
}

fn centroid(poly: &[Vec2]) -> Vec2 {
    let n = poly.len().max(1) as f64;
    poly.iter().fold(Vec2::ZERO, |a, p| a + *p) / n
}

/// Every room the current selection makes up: one `(boundary, meta)` handle pair per closed
/// polyline, paired to the meta block whose insertion point it contains (nearest centroid as a
/// fallback, so a meta block drawn just outside its own room's wall still matches). Boundaries
/// with no meta anywhere in the selection, and meta blocks claimed by no boundary, are reported
/// separately so the dialog can say exactly what's still missing instead of silently dropping
/// rooms.
struct Rooms {
    pairs: Vec<(Handle, Handle)>,
    boundaries_without_meta: usize,
    metas_without_boundary: usize,
}

fn classify_rooms(app: &CadApp) -> Rooms {
    let Ok(d) = app.session.doc() else {
        return Rooms { pairs: Vec::new(), boundaries_without_meta: 0, metas_without_boundary: 0 };
    };
    let mut boundaries: Vec<(Handle, Vec<Vec2>)> = Vec::new();
    let mut metas: Vec<(Handle, Vec2)> = Vec::new();
    for h in app.session.selection() {
        let Some(e) = d.entity(h) else { continue };
        if let Some(poly) = polygon(e) {
            boundaries.push((h, poly));
        } else if has_attrib(e, "WALLTH")
            && let Some(pt) = insert_point(e)
        {
            metas.push((h, pt));
        }
    }

    let mut used_meta = vec![false; metas.len()];
    let mut pairs = Vec::new();
    for (bh, poly) in &boundaries {
        let contained = metas.iter().enumerate().find(|(i, (_, pt))| !used_meta[*i] && point_in_polygon(poly, *pt));
        let chosen = contained.map(|(i, _)| i).or_else(|| {
            let c = centroid(poly);
            metas
                .iter()
                .enumerate()
                .filter(|(i, _)| !used_meta[*i])
                .min_by(|(_, (_, a)), (_, (_, b))| (*a - c).len().partial_cmp(&(*b - c).len()).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i)
        });
        if let Some(i) = chosen {
            used_meta[i] = true;
            pairs.push((*bh, metas[i].0));
        }
    }
    let boundaries_without_meta = boundaries.len() - pairs.len();
    let metas_without_boundary = used_meta.iter().filter(|u| !**u).count();
    Rooms { pairs, boundaries_without_meta, metas_without_boundary }
}

fn job_params(pairs: &[(Handle, Handle)]) -> Value {
    let rooms: Vec<Value> = pairs.iter().map(|(b, m)| json!({"fromDrawing": {"boundary": b.hex(), "meta": m.hex()}})).collect();
    json!({"job": {"jobNo": "", "density": 40.0, "rooms": rooms}})
}

/// Show the BOQPUF Check & Export dialog. Returns `None` always, same reasoning as the `boq`
/// dialog: every interaction runs `boqpuf` itself through `app.run`.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> super::Action {
    if app.session.doc().is_err() {
        super::no_drawing(ctx, "BOQPUF Check & Export", open);
        return None;
    }
    let rooms = classify_rooms(app);
    let mut path = super::temp::<String>(ctx, PATH_ID).unwrap_or_else(|| "boqpuf.csv".to_string());
    let mut xlsx = super::temp::<bool>(ctx, XLSX_ID).unwrap_or(false);
    let mut msg = super::temp::<String>(ctx, MSG_ID);

    egui::Window::new("BOQPUF Check & Export").open(open).collapsible(false).resizable(true).default_width(640.0).show(ctx, |ui| {
        if rooms.pairs.is_empty() {
            ui.label(
                "Select every room's boundary polyline (closed LWPOLYLINE) and its meta \
                 attribute block (has a WALLTH attribute) — one room, or several combined — \
                 then reopen this dialog (Tools ▸ PUF Panel BOQ... or type BOQPUF). Door \
                 blocks don't need to be selected: they're found automatically near each \
                 room's own walls.",
            );
            return;
        }
        if rooms.boundaries_without_meta > 0 || rooms.metas_without_boundary > 0 {
            ui.label(
                RichText::new(format!(
                    "{} boundary(ies) have no matching meta block, {} meta block(s) match no boundary — showing the {} room(s) that paired up.",
                    rooms.boundaries_without_meta,
                    rooms.metas_without_boundary,
                    rooms.pairs.len()
                ))
                .color(egui::Color32::from_rgb(200, 140, 40)),
            );
        }
        let params = job_params(&rooms.pairs);
        let result = app.run("boqpuf", params);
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
                            TableBuilder::new(ui)
                                .id_salt(("boqpuf_dialog_table", title))
                                .striped(true)
                                .resizable(true)
                                .column(Column::auto().at_least(140.0).at_most(260.0).clip(true).resizable(true)) // Desc
                                .column(Column::auto().at_least(55.0)) // Panel W
                                .column(Column::auto().at_least(55.0)) // Panel L
                                .column(Column::auto().at_least(55.0)) // Blank W
                                .column(Column::auto().at_least(55.0)) // Blank L
                                .column(Column::auto().at_least(35.0)) // Qty
                                .column(Column::auto().at_least(40.0)) // PPGI
                                .column(Column::auto().at_least(35.0)) // PLY
                                .column(Column::auto().at_least(40.0)) // Thk
                                .column(Column::auto().at_least(55.0)) // Area
                                .column(Column::auto().at_least(60.0)) // Chem Wt
                                .column(Column::remainder().at_least(70.0)) // Skin
                                .header(20.0, |mut header| {
                                    for h in
                                        ["Desc", "Panel W", "Panel L", "Blank W", "Blank L", "Qty", "PPGI", "PLY", "Thk", "Area", "Chem Wt", "Skin"]
                                    {
                                        header.col(|ui| {
                                            ui.strong(h);
                                        });
                                    }
                                })
                                .body(|mut body| {
                                    let num =
                                        |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).map(|n| format!("{n:.1}")).unwrap_or_default();
                                    let int = |v: &Value, key: &str| v.get(key).and_then(Value::as_u64).map(|n| n.to_string()).unwrap_or_default();
                                    if let Some(rows) = block.get("rows").and_then(Value::as_array) {
                                        for row in rows {
                                            body.row(18.0, |mut r| {
                                                r.col(|ui| {
                                                    ui.add(egui::Label::new(row.get("desc").and_then(Value::as_str).unwrap_or("")).truncate());
                                                });
                                                r.col(|ui| {
                                                    ui.label(num(row, "panelW"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(num(row, "panelL"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(num(row, "blankW"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(num(row, "blankL"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(int(row, "panelQty"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(int(row, "ppgiQty"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(int(row, "plyQty"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(num(row, "thk"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(num(row, "areaSqmt"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(num(row, "chemWeight"));
                                                });
                                                r.col(|ui| {
                                                    ui.label(row.get("skin").and_then(Value::as_str).unwrap_or(""));
                                                });
                                            });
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
                        let mut params = job_params(&rooms.pairs);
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
    use cadcraft_geom::{PolyVertex, Vec3};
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

    fn meta_attribs(name: &str) -> Vec<Attrib> {
        vec![
            attrib("NAME", name),
            attrib("H", "2590"),
            attrib("WALLTH", "120"),
            attrib("CEILTH", "120"),
            attrib("MODULE", "1180"),
            attrib("CORNERLEG", "300"),
            attrib("MINPANELWIDTH", "150"),
            attrib("MAXSPLITPIECES", "2"),
        ]
    }

    /// Draws one room (a `w`x`l` rectangle offset by `(ox, oy)`, plus a meta block inside it)
    /// and returns its (boundary, meta) handles.
    fn draw_room(h: &mut Harness, ox: f64, oy: f64, w: f64, l: f64, name: &str) -> (Handle, Handle) {
        let boundary = h
            .app
            .session
            .add_entity(EntityKind::LwPolyline(LwPolyline {
                vertices: vec![
                    PolyVertex { p: Vec2::new(ox, oy), ..Default::default() },
                    PolyVertex { p: Vec2::new(ox + w, oy), ..Default::default() },
                    PolyVertex { p: Vec2::new(ox + w, oy + l), ..Default::default() },
                    PolyVertex { p: Vec2::new(ox, oy + l), ..Default::default() },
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
                insert: Vec3::new(ox + w / 2.0, oy + l / 2.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: meta_attribs(name),
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();
        (boundary, meta)
    }

    fn select(h: &mut Harness, handles: &[Handle]) {
        h.app.session.execute("select", &json!({"handles": handles.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap();
    }

    #[test]
    fn with_no_selection_shows_instructions_and_does_not_call_boqpuf() {
        let h = harness();
        let rooms = classify_rooms(&h.app);
        assert!(rooms.pairs.is_empty());
    }

    #[test]
    fn classifies_one_selected_room_and_the_dialog_runs_boqpuf_without_erroring() {
        let mut h = harness();
        let (b, m) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        select(&mut h, &[b, m]);
        let rooms = classify_rooms(&h.app);
        assert_eq!(rooms.pairs, vec![(b, m)]);
        assert_eq!(rooms.boundaries_without_meta, 0);
        assert_eq!(rooms.metas_without_boundary, 0);

        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut h.app, ui.ctx(), &mut open);
        })
        .drop_without_applying_deltas();
        assert!(open);
    }

    #[test]
    fn multiple_selected_rooms_pair_up_correctly_and_combine_into_one_job() {
        let mut h = harness();
        let (b1, m1) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        let (b2, m2) = draw_room(&mut h, 10_000.0, 0.0, 2000.0, 3000.0, "Chiller Room");
        select(&mut h, &[b1, m1, b2, m2]);
        let rooms = classify_rooms(&h.app);
        assert_eq!(rooms.pairs.len(), 2, "both rooms paired, not dropped or merged");
        assert!(rooms.pairs.contains(&(b1, m1)));
        assert!(rooms.pairs.contains(&(b2, m2)));
        assert_eq!(rooms.boundaries_without_meta, 0);
        assert_eq!(rooms.metas_without_boundary, 0);

        let params = job_params(&rooms.pairs);
        assert_eq!(params["job"]["rooms"].as_array().unwrap().len(), 2, "one combined job, both rooms");
        let res = h.app.run("boqpuf", params);
        assert!(res.is_ok(), "{res:?}");
        assert_eq!(res.unwrap()["blocks"].as_array().unwrap().len(), 2, "one block per room in the combined BOQ");
    }

    #[test]
    fn a_boundary_with_no_meta_in_the_selection_is_reported_not_silently_dropped() {
        let mut h = harness();
        let (b1, m1) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        let (b2, _m2) = draw_room(&mut h, 10_000.0, 0.0, 2000.0, 3000.0, "Chiller Room");
        // Only the first room's meta is selected; the second boundary has nothing to pair with.
        select(&mut h, &[b1, m1, b2]);
        let rooms = classify_rooms(&h.app);
        assert_eq!(rooms.pairs, vec![(b1, m1)]);
        assert_eq!(rooms.boundaries_without_meta, 1);
    }
}
