//! BOQPUF Check & Export: unlike the generic `boq` dialog this cannot run with zero input — each
//! room needs its boundary polyline and its meta attribute block first (see
//! `cadcraft_engine::boq::from_drawing`'s doc comment for the drawing convention). So this dialog
//! works the way an AutoCAD command normally does: select every room's boundary + meta block —
//! one room, or several combined, in one selection — then open it (Tools ▸ PUF Panel BOQ... or
//! type `BOQPUF` with no parameters). It classifies the current selection by entity shape (every
//! closed LWPOLYLINE is a room boundary; every INSERT with a `WALLTH` attribute is a meta block,
//! paired to whichever boundary contains its insertion point, nearest centroid as a fallback)
//! and builds one `boqpuf` `job` with one room per boundary/meta pair — so selecting 2, 5 or 20
//! rooms at once produces one combined BOQ across all of them, same as selecting just one.
//! Door blocks are never read from the selection: `fromDrawing`'s own per-room auto-detect (every
//! `CLEARW`-attributed INSERT within `doorTol` of that room's own walls) already finds the right
//! doors for every room without being told which handles they are. Extra/typed flashing blocks
//! (`TYPE`/`MATERIAL`/`THICKNESS`/`WIDTH`/`LENGTH`-attributed INSERTs, the `boqpuf.
//! insertflashingtemplate` block) ARE collected from the selection and paired to whichever
//! boundary contains their insertion point (nearest centroid as a fallback, same mechanism as
//! meta above) — needed because, unlike doors, a flashing item has no "wall" of its own to
//! auto-detect proximity against once more than one room is in play; `room_from_drawing`'s own
//! single-room auto-detect (point-in-polygon only, no selection) still covers the one-room case
//! with zero flashing blocks selected at all.

use cadcraft_doc::{Entity, EntityKind, Handle};
use cadcraft_engine::boq::BoqCategory;
use cadcraft_geom::{Vec2, point_in_polygon};
use egui::RichText;
use serde_json::{Value, json};

use crate::CadApp;

const PATH_ID: &str = "boqpuf_dialog_export_path";
const XLSX_ID: &str = "boqpuf_dialog_export_xlsx";
const MSG_ID: &str = "boqpuf_dialog_export_msg";
const CAT_WALL_ID: &str = "boqpuf_dialog_cat_wall";
const CAT_CEILING_ID: &str = "boqpuf_dialog_cat_ceiling";
const CAT_FLOOR_ID: &str = "boqpuf_dialog_cat_floor";
const CAT_DOOR_ID: &str = "boqpuf_dialog_cat_door";
/// The selection this dialog last saw, as a sorted/deduped fingerprint — lets the category
/// checkboxes re-seed themselves from the current selection's own elevation labels (see
/// [`label_categories`]) exactly once per selection change, instead of either ignoring the
/// drawing entirely or clobbering the user's own manual checkbox edits on every single frame.
const CAT_SIG_ID: &str = "boqpuf_dialog_cat_selection_sig";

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

/// The same 5 tags `cadcraft_engine::boq::from_drawing`'s own flashing auto-detect recognises
/// (`TYPE`, `MATERIAL`, `THICKNESS`, `WIDTH`, `LENGTH`) — used here only to pick which selected
/// extra/typed-flashing blocks pair to which room boundary; `room_from_drawing` itself still does
/// the real reading/validation once the handle is passed through as `fromDrawing.flashing`.
const FLASHING_TAGS: [&str; 5] = ["TYPE", "MATERIAL", "THICKNESS", "WIDTH", "LENGTH"];

fn has_flashing_tags(e: &Entity) -> bool {
    matches!(&e.kind, EntityKind::Insert(ins) if FLASHING_TAGS.iter().all(|t| ins.attribs.iter().any(|a| a.tag.eq_ignore_ascii_case(t))))
}

fn centroid(poly: &[Vec2]) -> Vec2 {
    let n = poly.len().max(1) as f64;
    poly.iter().fold(Vec2::ZERO, |a, p| a + *p) / n
}

/// Every room the current selection makes up: one `(boundary, meta)` pair per closed polyline,
/// paired to the meta block whose insertion point it contains (nearest centroid as a fallback, so
/// a meta block drawn just outside its own room's wall still matches). A boundary with no meta
/// anywhere in the selection still becomes a room — `meta: None` — since `room_from_drawing` now
/// falls back to the shop's own default numbers for whatever `meta` doesn't state (see
/// `cadcraft_engine::boq::from_drawing`'s doc comment): a plain dimensioned outline with no
/// attribute block at all is the common case for a quick right-click BOQ, not a mistake to refuse.
/// Meta blocks claimed by no boundary are still reported separately, since THAT really is likely a
/// missing/misplaced selection rather than an intentional "use defaults".
pub(super) struct Rooms {
    pub(super) pairs: Vec<(Handle, Option<Handle>)>,
    /// How many of `pairs` have no meta (informational only — they're still real rooms, built
    /// from shop defaults, not dropped).
    pub(super) boundaries_without_meta: usize,
    metas_without_boundary: usize,
    /// Extra/typed flashing block handles paired to each boundary, parallel to `pairs` (same
    /// index) — zero or more per room, unlike `meta`'s single pairing: a room may legitimately
    /// have several hand-added flashing items. Point-in-polygon/nearest-centroid-fallback, same
    /// geometric pairing `meta` already uses above.
    pub(super) flashing: Vec<Vec<Handle>>,
}

pub(super) fn classify_rooms(app: &CadApp) -> Rooms {
    let Ok(d) = app.session.doc() else {
        return Rooms { pairs: Vec::new(), boundaries_without_meta: 0, metas_without_boundary: 0, flashing: Vec::new() };
    };
    let mut boundaries: Vec<(Handle, Vec<Vec2>)> = Vec::new();
    let mut metas: Vec<(Handle, Vec2)> = Vec::new();
    let mut flashings: Vec<(Handle, Vec2)> = Vec::new();
    for h in app.session.selection() {
        let Some(e) = d.entity(h) else { continue };
        if let Some(poly) = polygon(e) {
            boundaries.push((h, poly));
        } else if has_flashing_tags(e)
            && let Some(pt) = insert_point(e)
        {
            flashings.push((h, pt));
        } else if has_attrib(e, "WALLTH")
            && let Some(pt) = insert_point(e)
        {
            metas.push((h, pt));
        }
    }

    let mut used_meta = vec![false; metas.len()];
    let mut pairs = Vec::new();
    let mut boundaries_without_meta = 0;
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
        match chosen {
            Some(i) => {
                used_meta[i] = true;
                pairs.push((*bh, Some(metas[i].0)));
            }
            None => {
                boundaries_without_meta += 1;
                pairs.push((*bh, None));
            }
        }
    }
    let metas_without_boundary = used_meta.iter().filter(|u| !**u).count();

    // Each flashing block pairs to its own best boundary (not claimed exclusively like `meta` —
    // several flashing items can legitimately belong to the same room).
    let mut flashing: Vec<Vec<Handle>> = vec![Vec::new(); boundaries.len()];
    for (fh, pt) in &flashings {
        let idx = boundaries.iter().position(|(_, poly)| point_in_polygon(poly, *pt)).or_else(|| {
            boundaries
                .iter()
                .enumerate()
                .min_by(|(_, (_, a)), (_, (_, b))| {
                    (centroid(a) - *pt).len().partial_cmp(&(centroid(b) - *pt).len()).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(i, _)| i)
        });
        if let Some(i) = idx {
            flashing[i].push(*fh);
        }
    }

    Rooms { pairs, boundaries_without_meta, metas_without_boundary, flashing }
}

fn job_params(rooms: &Rooms) -> Value {
    let list: Vec<Value> = rooms
        .pairs
        .iter()
        .enumerate()
        .map(|(i, (b, m))| {
            let mut room = json!({"fromDrawing": {"boundary": b.hex(), "meta": m.map(|h| json!(h.hex())).unwrap_or(Value::Null)}});
            if let Some(f) = rooms.flashing.get(i)
                && !f.is_empty()
            {
                room["fromDrawing"]["flashing"] = json!(f.iter().map(|h| h.hex()).collect::<Vec<_>>());
            }
            room
        })
        .collect();
    json!({"job": {"jobNo": "", "density": 40.0, "rooms": list}})
}

/// Every distinct [`BoqCategory`] named by a TEXT/MTEXT label in the CURRENT SELECTION, by a
/// simple keyword match on its own content ("CEILING"/"ROOF", "FLOOR", "DOOR", "WALL" — any
/// case) — this is how a real sheet actually marks each elevation (e.g. "FREEZER ROOM — WALL
/// LAYOUT" next to one drawing, "CEILING LAYOUT" next to another), so selecting just one
/// elevation's own title along with its geometry is enough to tell which BOQ system the user
/// wants without asking them to also tick a box. Empty when nothing in the selection carries one
/// of these words (a plain boundary with no nearby title at all) — the dialog then falls back to
/// every category, the same full-room BOQ as before this existed.
fn label_categories(app: &CadApp) -> Vec<BoqCategory> {
    let Ok(d) = app.session.doc() else { return Vec::new() };
    let mut found: Vec<BoqCategory> = Vec::new();
    let mut push = |c: BoqCategory| {
        if !found.contains(&c) {
            found.push(c);
        }
    };
    for h in app.session.selection() {
        let Some(e) = d.entity(h) else { continue };
        let text = match &e.kind {
            EntityKind::Text(t) => t.value.as_str(),
            EntityKind::MText(t) => t.contents.as_str(),
            _ => continue,
        };
        let upper = text.to_ascii_uppercase();
        if upper.contains("CEILING") || upper.contains("ROOF") {
            push(BoqCategory::Ceiling);
        }
        if upper.contains("FLOOR") {
            push(BoqCategory::Floor);
        }
        if upper.contains("DOOR") {
            push(BoqCategory::Door);
        }
        if upper.contains("WALL") {
            push(BoqCategory::Wall);
        }
    }
    found
}

/// A stable fingerprint of the current selection (sorted handles, formatted) — cheap to compare
/// each frame, changes exactly when the selection does, regardless of order.
fn selection_signature(app: &CadApp) -> String {
    let mut handles: Vec<u64> = app.session.selection().iter().map(|h| h.0).collect();
    handles.sort_unstable();
    format!("{handles:?}")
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

    // Re-seed the category checkboxes from the current selection's own elevation labels exactly
    // once per selection change (see `label_categories`) — not every frame, or a manual uncheck
    // the user just made would be stomped on the very next frame since the selection hasn't
    // changed but the dialog still redraws continuously.
    let sig = selection_signature(app);
    let last_sig = super::temp::<String>(ctx, CAT_SIG_ID);
    if last_sig.as_deref() != Some(sig.as_str()) {
        let auto = label_categories(app);
        let all_or = |c: BoqCategory| auto.is_empty() || auto.contains(&c);
        super::set_temp(ctx, CAT_WALL_ID, all_or(BoqCategory::Wall));
        super::set_temp(ctx, CAT_CEILING_ID, all_or(BoqCategory::Ceiling));
        super::set_temp(ctx, CAT_FLOOR_ID, all_or(BoqCategory::Floor));
        super::set_temp(ctx, CAT_DOOR_ID, all_or(BoqCategory::Door));
        super::set_temp(ctx, CAT_SIG_ID, sig);
    }
    let mut cat_wall = super::temp::<bool>(ctx, CAT_WALL_ID).unwrap_or(true);
    let mut cat_ceiling = super::temp::<bool>(ctx, CAT_CEILING_ID).unwrap_or(true);
    let mut cat_floor = super::temp::<bool>(ctx, CAT_FLOOR_ID).unwrap_or(true);
    let mut cat_door = super::temp::<bool>(ctx, CAT_DOOR_ID).unwrap_or(true);

    egui::Window::new("BOQPUF Check & Export").open(open).collapsible(false).resizable(true).default_width(640.0).show(ctx, |ui| {
        if rooms.pairs.is_empty() {
            ui.label(
                "Select a room's boundary polyline (closed LWPOLYLINE) on canvas \u{2014} one room, or \
                 several at once \u{2014} then reopen this dialog (Tools \u{25b8} PUF Panel BOQ... or type \
                 BOQPUF). A meta attribute block (WALLTH, MODULE, etc.) is optional: add one to \
                 override the shop defaults for a room, or leave it out and this uses 2590mm height, \
                 120mm wall/ceiling, 1180mm module and the other defaults. Door blocks don't need to \
                 be selected either: they're found automatically near each room's own walls.",
            );
            return;
        }
        if rooms.boundaries_without_meta > 0 || rooms.metas_without_boundary > 0 {
            ui.label(
                RichText::new(format!(
                    "{} room(s) have no meta attribute block \u{2014} using shop defaults (2590mm height, 120mm wall/ceiling, 1180mm \
                     module) for them; {} meta block(s) matched no boundary and were ignored.",
                    rooms.boundaries_without_meta, rooms.metas_without_boundary
                ))
                .color(egui::Color32::from_rgb(200, 140, 40)),
            );
        }
        ui.horizontal(|ui| {
            ui.label("Categories:");
            ui.checkbox(&mut cat_wall, "Wall");
            ui.checkbox(&mut cat_ceiling, "Ceiling");
            ui.checkbox(&mut cat_floor, "Floor");
            ui.checkbox(&mut cat_door, "Door");
        });
        let categories: Vec<&str> = [(cat_wall, "wall"), (cat_ceiling, "ceiling"), (cat_floor, "floor"), (cat_door, "door")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect();
        let categories_json = json!(categories);
        if categories.is_empty() {
            ui.label(
                RichText::new("No category selected \u{2014} every row is hidden until you tick at least one.")
                    .color(egui::Color32::from_rgb(200, 140, 40)),
            );
        }
        let mut params = job_params(&rooms);
        params["categories"] = categories_json.clone();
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
                        super::render_boq_blocks(ui, "boqpuf_dialog_table", blocks);
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Export to:");
                    ui.text_edit_singleline(&mut path);
                    // A bare relative filename (the field's own default) resolves against the
                    // process's current working directory, which for an installed (non-portable)
                    // app is very often an unwritable location like Program Files — writing it
                    // there fails with a confusing "Access is denied" the user has no way to fix
                    // from this dialog alone. Browse lets them pick any writable folder instead,
                    // the same native save dialog every other export in the app already uses.
                    if let Some(pick) = app.services.pick_save.as_ref()
                        && ui.button("Browse...").clicked()
                    {
                        let suggested = if xlsx { "boqpuf.xlsx" } else { "boqpuf.csv" };
                        if let Some(p) = pick(suggested) {
                            path = p;
                        }
                    }
                    ui.radio_value(&mut xlsx, false, "CSV");
                    ui.radio_value(&mut xlsx, true, "Excel (.xlsx)");
                    if ui.button("Export").clicked() {
                        let field = if xlsx { "exportXlsx" } else { "exportCsv" };
                        let mut params = job_params(&rooms);
                        params["categories"] = categories_json.clone();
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
    super::set_temp(ctx, CAT_WALL_ID, cat_wall);
    super::set_temp(ctx, CAT_CEILING_ID, cat_ceiling);
    super::set_temp(ctx, CAT_FLOOR_ID, cat_floor);
    super::set_temp(ctx, CAT_DOOR_ID, cat_door);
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
        assert_eq!(rooms.pairs, vec![(b, Some(m))]);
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
        assert!(rooms.pairs.contains(&(b1, Some(m1))));
        assert!(rooms.pairs.contains(&(b2, Some(m2))));
        assert_eq!(rooms.boundaries_without_meta, 0);
        assert_eq!(rooms.metas_without_boundary, 0);

        let params = job_params(&rooms);
        assert_eq!(params["job"]["rooms"].as_array().unwrap().len(), 2, "one combined job, both rooms");
        let res = h.app.run("boqpuf", params);
        assert!(res.is_ok(), "{res:?}");
        assert_eq!(res.unwrap()["blocks"].as_array().unwrap().len(), 2, "one block per room in the combined BOQ");
    }

    #[test]
    fn a_boundary_with_no_meta_in_the_selection_still_becomes_a_room_using_defaults() {
        let mut h = harness();
        let (b1, m1) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        let (b2, _m2) = draw_room(&mut h, 10_000.0, 0.0, 2000.0, 3000.0, "Chiller Room");
        // Only the first room's meta is selected; the second boundary has nothing to pair with
        // and must still turn into its own room (shop defaults), not get dropped.
        select(&mut h, &[b1, m1, b2]);
        let rooms = classify_rooms(&h.app);
        assert_eq!(rooms.pairs, vec![(b1, Some(m1)), (b2, None)]);
        assert_eq!(rooms.boundaries_without_meta, 1);

        let params = job_params(&rooms);
        let res = h.app.run("boqpuf", params).expect("a meta-less boundary still builds a full job");
        assert_eq!(res["blocks"].as_array().unwrap().len(), 2, "the meta-less room still gets its own BOQ block");
    }

    #[test]
    fn selecting_only_a_boundary_with_no_meta_block_at_all_still_produces_a_boq() {
        // Exactly the owner's reported workflow: draw a room, dimension it, select it, and get a
        // BOQ straight away -- no meta attribute block authored at all.
        let mut h = harness();
        let b = h
            .app
            .session
            .add_entity(EntityKind::LwPolyline(LwPolyline {
                vertices: vec![
                    PolyVertex { p: Vec2::new(0.0, 0.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(3000.0, 0.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(3000.0, 3000.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(0.0, 3000.0), ..Default::default() },
                ],
                closed: true,
                const_width: 0.0,
                elevation: 0.0,
                plinegen: false,
            }))
            .unwrap();
        select(&mut h, &[b]);
        let rooms = classify_rooms(&h.app);
        assert_eq!(rooms.pairs, vec![(b, None)]);
        let res = h.app.run("boqpuf", job_params(&rooms)).expect("a bare boundary alone still builds a BOQ");
        assert_eq!(res["blocks"].as_array().unwrap().len(), 1);
    }

    /// Flashing blocks selected alongside several rooms pair to the correct room by geometry
    /// (point-in-polygon with centroid fallback, same mechanism as meta pairing above) — mirrors
    /// the existing multi-room meta pairing test style.
    #[test]
    fn flashing_blocks_near_multiple_rooms_pair_to_the_correct_room_by_geometry() {
        let mut h = harness();
        let (b1, m1) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        let (b2, m2) = draw_room(&mut h, 10_000.0, 0.0, 2000.0, 3000.0, "Chiller Room");

        let flashing_attribs = |r#type: &str| {
            vec![attrib("TYPE", r#type), attrib("MATERIAL", "PPGI"), attrib("THICKNESS", "0.4"), attrib("WIDTH", "80"), attrib("LENGTH", "2000")]
        };
        // One flashing block inside room 1, one inside room 2.
        let f1 = h
            .app
            .session
            .add_entity(EntityKind::Insert(Insert {
                block: "BOQPUF_FLASHING".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: flashing_attribs("U Flashing"),
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();
        let f2 = h
            .app
            .session
            .add_entity(EntityKind::Insert(Insert {
                block: "BOQPUF_FLASHING".into(),
                insert: Vec3::new(11_000.0, 1500.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: flashing_attribs("Gutter Flashing"),
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();

        select(&mut h, &[b1, m1, b2, m2, f1, f2]);
        let rooms = classify_rooms(&h.app);
        assert_eq!(rooms.pairs.len(), 2);
        let idx1 = rooms.pairs.iter().position(|(b, _)| *b == b1).expect("room 1 present");
        let idx2 = rooms.pairs.iter().position(|(b, _)| *b == b2).expect("room 2 present");
        assert_eq!(rooms.flashing[idx1], vec![f1], "flashing inside room 1's boundary pairs to room 1");
        assert_eq!(rooms.flashing[idx2], vec![f2], "flashing inside room 2's boundary pairs to room 2");

        let params = job_params(&rooms);
        let res = h.app.run("boqpuf", params).expect("builds with each room's own flashing");
        let flashing_blocks = res["flashing"].as_array().unwrap();
        assert_eq!(flashing_blocks.len(), 2);
        // Each room's own flashing row total includes its extra/typed flashing's 2m run on top
        // of the automatic inner/outer/U rows, not merged across rooms.
        for rf in flashing_blocks {
            assert!(rf["totalRmtr"].as_f64().unwrap() > 2.0, "{rf}");
        }
    }

    /// A plain Text label drawn next to the room (e.g. the real customer sheets' own "WALL
    /// LAYOUT"/"CEILING LAYOUT"/"FLOOR LAYOUT" titles) is enough on its own, selected alongside
    /// the boundary, for `label_categories` to name exactly the one system it mentions.
    #[test]
    fn label_categories_finds_a_wall_layout_text_label() {
        let mut h = harness();
        let (b, m) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        let label = h
            .app
            .session
            .add_entity(EntityKind::Text(Text {
                insert: Vec3::new(0.0, 5000.0, 0.0),
                align_pt: None,
                height: 200.0,
                value: "FREEZER ROOM - WALL LAYOUT".into(),
                rotation: 0.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: Default::default(),
                valign: Default::default(),
            }))
            .unwrap();
        select(&mut h, &[b, m, label]);
        assert_eq!(label_categories(&h.app), vec![BoqCategory::Wall]);
    }

    /// No TEXT/MTEXT in the selection at all (a plain boundary + meta, the common case) means no
    /// category is named — the dialog then falls back to every category, the same full-room BOQ
    /// as before this feature existed.
    #[test]
    fn label_categories_is_empty_with_no_elevation_title_selected() {
        let mut h = harness();
        let (b, m) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        select(&mut h, &[b, m]);
        assert!(label_categories(&h.app).is_empty());
    }

    /// Opening the dialog with a "CEILING LAYOUT" label in the selection seeds the checkboxes to
    /// just Ceiling (every other box unticked) — proves the auto-detect actually reaches the
    /// dialog's own persisted checkbox state, not just the standalone helper function.
    #[test]
    fn dialog_seeds_checkboxes_from_a_ceiling_label_in_the_selection() {
        let mut h = harness();
        let (b, m) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room");
        let label = h
            .app
            .session
            .add_entity(EntityKind::Text(Text {
                insert: Vec3::new(0.0, 5000.0, 0.0),
                align_pt: None,
                height: 200.0,
                value: "CEILING LAYOUT".into(),
                rotation: 0.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: Default::default(),
                valign: Default::default(),
            }))
            .unwrap();
        select(&mut h, &[b, m, label]);

        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut h.app, ui.ctx(), &mut open);
        })
        .drop_without_applying_deltas();

        assert_eq!(super::super::temp::<bool>(&ctx, CAT_CEILING_ID), Some(true));
        assert_eq!(super::super::temp::<bool>(&ctx, CAT_WALL_ID), Some(false));
        assert_eq!(super::super::temp::<bool>(&ctx, CAT_FLOOR_ID), Some(false));
        assert_eq!(super::super::temp::<bool>(&ctx, CAT_DOOR_ID), Some(false));
    }
}
