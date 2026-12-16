//! Quick Room BOQ: a pure numeric calculator, matching how the owner's old standalone BOQ
//! calculator worked -- type a room's outer dimensions and wall/floor/module settings (plus any
//! doors), and get the same PUF panel fabrication BOQ `boqpuf` produces for a real drawing, with
//! no boundary polyline or meta attribute block needed. It builds a fully synthetic `RoomSpec`
//! JSON (a rectangle, `[(0,0),(W,0),(W,L),(0,L)]`, the same known-good winding `boqpuf`'s own
//! test fixture uses) and runs it through `boqpuf` via `app.run`, exactly like the `boq`/
//! `boqpuf` dialogs' live preview + CSV/XLSX export pattern -- this dialog never touches the
//! drawing at all, so it works with nothing open.
//!
//! Multiple rooms: "+ Add Room" keeps a list of rooms (tabs along the top switch which one the
//! form below is editing); every room is sent to `boqpuf` in one `job`, so each gets its own
//! separate BOQ block -- matching how selecting several rooms on canvas for the BOQPUF dialog
//! already combines into one job with one block per room (`crate::managers::boqpuf`).

use egui::RichText;
use serde_json::{Value, json};

use crate::CadApp;

const STATE_ID: &str = "quick_room_boq_state";
const PATH_ID: &str = "quick_room_boq_export_path";
const XLSX_ID: &str = "quick_room_boq_export_xlsx";
const MSG_ID: &str = "quick_room_boq_export_msg";

/// The outline's edge index for each wall, in the winding `boqpuf`'s fixture uses: edge 0 is
/// point0->point1 ("South"), 1 is point1->point2 ("East"), 2 is point2->point3 ("North"), 3 is
/// point3->point0 ("West").
const WALLS: [&str; 4] = ["South (edge 0)", "East (edge 1)", "North (edge 2)", "West (edge 3)"];

/// A material + thickness skin, simplified to one value for both the outer and inner face (the
/// shop's own default skin is always symmetric this way; a draftsman who genuinely needs
/// different outer/inner materials still has the full `PartialSkinPair` available through the
/// JSON/drawing paths -- this quick calculator trades that rare case for one field instead of
/// four per surface).
#[derive(Clone, Debug)]
struct SkinField {
    material: String,
    thickness: f64,
}

impl Default for SkinField {
    fn default() -> Self {
        SkinField { material: "PPGI".into(), thickness: 0.4 }
    }
}

impl SkinField {
    /// A `PartialSkinPair` JSON value (same material/thickness on both faces), or a
    /// plain-language error if the thickness is not a positive number.
    fn to_json(&self, label: &str) -> Result<Value, String> {
        let th = positive(self.thickness, label)?;
        let material = if self.material.trim().is_empty() { "PPGI".to_string() } else { self.material.trim().to_string() };
        let skin = json!({"material": material, "thickness": th});
        Ok(json!({"outer": skin, "inner": skin}))
    }
}

#[derive(Clone, Debug)]
struct DoorRow {
    /// Index into [`WALLS`] / the outline's edge index.
    wall: usize,
    label: String,
    clear_w: f64,
    clear_h: f64,
    module_w: f64,
    skin: SkinField,
    /// This door sits on a wall shared with another room, so it gets pulled out of this room's
    /// own BOQ block into a job-wide "Shared Doors" block instead — see `DoorSpec::standalone`'s
    /// doc comment in the engine. Only matters when this room is part of a multi-room job.
    standalone: bool,
}

impl Default for DoorRow {
    fn default() -> Self {
        DoorRow {
            wall: 0,
            label: "Flush Door PP".into(),
            clear_w: 900.0,
            clear_h: 2000.0,
            module_w: 1180.0,
            skin: SkinField::default(),
            standalone: false,
        }
    }
}

/// One room's worth of the form. Several of these make up a [`DialogState`]'s `rooms` list; each
/// independently builds its own `RoomSpec` JSON via [`build_room`] and so gets its own BOQ block.
#[derive(Clone, Debug)]
struct FormState {
    name: String,
    w: f64,
    l: f64,
    h: f64,
    wall_th: f64,
    ceil_th: f64,
    floor_panelised: bool,
    floor_th: f64,
    floor_module: f64,
    module: f64,
    corner_leg: f64,
    min_panel_width: f64,
    /// Kept as `f64` so the same `num_field` widget as every other dimension can edit it; rounded
    /// and range-checked in [`build_room`].
    max_split_pieces: f64,
    /// The room's default skin (what a wall panel gets). Ceiling starts equal to this but is its
    /// own independently editable field, matching how AutoCAD/the drawing path already lets a
    /// wall, ceiling, floor or door each carry its own skin override.
    wall_skin: SkinField,
    ceil_skin: SkinField,
    /// Unlike wall/ceiling, floor and (per-door, see `DoorRow::skin`) always show an explicit
    /// picker rather than silently inheriting the wall's -- a floor's skin was easy to leave
    /// unset and blank before `FloorSpec` even had the field (see RoomLabels.floor's own history).
    floor_skin: SkinField,
    doors: Vec<DoorRow>,
    /// Rooms sharing a non-empty group combine into one printed BOQ block (one title, one
    /// totals row) instead of each getting its own — see `build_job`'s doc comment. Blank means
    /// "its own block", the default for every room until the user opts in.
    boq_group: String,
}

impl Default for FormState {
    fn default() -> Self {
        FormState {
            name: "Freezer Room".into(),
            w: 3050.0,
            l: 4575.0,
            h: 2590.0,
            wall_th: 120.0,
            ceil_th: 120.0,
            floor_panelised: false,
            floor_th: 120.0,
            floor_module: 1180.0,
            module: 1180.0,
            corner_leg: 300.0,
            min_panel_width: 150.0,
            max_split_pieces: 2.0,
            wall_skin: SkinField::default(),
            ceil_skin: SkinField::default(),
            floor_skin: SkinField::default(),
            doors: Vec::new(),
            boq_group: String::new(),
        }
    }
}

/// A fresh room for "+ Add Room": same defaults, but named distinctly so two rooms' BOQ block
/// titles (`"{wallTh}mm ({name})"`) never collide in the live preview or export.
fn new_room(n: usize) -> FormState {
    FormState { name: format!("Room {n}"), ..FormState::default() }
}

/// The dialog's full state: every room in the job, which one the form below is currently
/// editing, the job number and the one density shared by the whole job -- `JobSpec` only carries
/// one density for every room in it (real PUF chemical batches aren't mixed per room), so this
/// lives above the room list rather than inside each [`FormState`].
#[derive(Clone, Debug)]
struct DialogState {
    job_no: String,
    density: f64,
    rooms: Vec<FormState>,
    current: usize,
}

impl Default for DialogState {
    fn default() -> Self {
        DialogState { job_no: String::new(), density: 40.0, rooms: vec![FormState::default()], current: 0 }
    }
}

/// `v` as a positive finite number, or a plain-language error naming the field -- the guard
/// between hostile numeric input (NaN, negative, zero) and the engine, which this calculator's
/// every field needs since nothing here comes from the drawing.
fn positive(v: f64, label: &str) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 { Ok(v) } else { Err(format!("{label} must be a positive number")) }
}

/// One row of a skin picker: a short material name field and a thickness number field, sharing
/// the dialog's usual commit-on-enter-or-blur `num_field` widget.
fn skin_row(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, skin: &mut SkinField) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(&mut skin.material).desired_width(70.0).hint_text("Material"));
        let l = ui.label("mm");
        if let Some(v) = super::num_field(ui, id, skin.thickness, Some(l.id)) {
            skin.thickness = v;
        }
    });
}

/// Builds the `room` RoomSpec JSON from one room's form, or a plain-language error if any field
/// is missing, non-finite or out of range. Never calls into the engine itself: the caller only
/// passes this on to `app.run` once it is `Ok`.
fn build_room(st: &FormState) -> Result<Value, String> {
    let w = positive(st.w, "Width (W)")?;
    let l = positive(st.l, "Length (L)")?;
    let h = positive(st.h, "Height (H)")?;
    let wall_th = positive(st.wall_th, "Wall thickness")?;
    let ceil_th = positive(st.ceil_th, "Ceiling thickness")?;
    let module = positive(st.module, "Module")?;
    let corner_leg = positive(st.corner_leg, "Corner leg")?;
    let min_panel_width = positive(st.min_panel_width, "Minimum panel width")?;
    let floor_th = positive(st.floor_th, "Floor thickness")?;
    if !st.max_split_pieces.is_finite() || st.max_split_pieces < 1.0 || st.max_split_pieces.fract() != 0.0 {
        return Err("Max split pieces must be a whole number of at least 1".into());
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let max_split_pieces = st.max_split_pieces as u64;

    let wall_skin = st.wall_skin.to_json("Wall skin thickness")?;
    let ceil_skin = st.ceil_skin.to_json("Ceiling skin thickness")?;
    let floor_skin = st.floor_skin.to_json("Floor skin thickness")?;

    let mut floor = if st.floor_panelised {
        let floor_module = positive(st.floor_module, "Floor module")?;
        json!({"fitted": true, "kind": "panelised", "th": floor_th, "module": floor_module})
    } else {
        json!({"fitted": true, "kind": "pufSlab", "th": floor_th})
    };
    floor["skin"] = floor_skin;

    let mut edges = serde_json::Map::new();
    let mut used_walls = std::collections::HashSet::new();
    for (i, d) in st.doors.iter().enumerate() {
        if d.wall >= WALLS.len() {
            return Err(format!("Door {}: wall selection is invalid", i + 1));
        }
        if !used_walls.insert(d.wall) {
            return Err(format!("Door {}: {} already has a door on it -- only one door per wall", i + 1, WALLS[d.wall]));
        }
        let label = if d.label.trim().is_empty() { "Flush Door PP".to_string() } else { d.label.trim().to_string() };
        let clear_w = positive(d.clear_w, &format!("Door {}'s clear width", i + 1))?;
        let clear_h = positive(d.clear_h, &format!("Door {}'s clear height", i + 1))?;
        let module_w = positive(d.module_w, &format!("Door {}'s module width", i + 1))?;
        let door_skin = d.skin.to_json(&format!("Door {}'s skin thickness", i + 1))?;
        edges.insert(
            d.wall.to_string(),
            json!({"door": {"label": label, "clearW": clear_w, "clearH": clear_h, "moduleW": module_w, "skin": door_skin, "standalone": d.standalone}}),
        );
    }

    let name = if st.name.trim().is_empty() { "Room".to_string() } else { st.name.trim().to_string() };
    Ok(json!({
        "name": name,
        "ext": {"w": w, "l": l, "h": h},
        "wallTh": wall_th,
        "ceilTh": ceil_th,
        "module": module,
        "cornerLeg": corner_leg,
        "minPanelWidth": min_panel_width,
        "maxSplitPieces": max_split_pieces,
        "skin": wall_skin,
        "ceiling": {"skin": ceil_skin},
        "floor": floor,
        "boqGroup": if st.boq_group.trim().is_empty() { Value::Null } else { json!(st.boq_group.trim()) },
        "outline": {
            "points": [[0.0, 0.0], [w, 0.0], [w, l], [0.0, l]],
            "edges": edges,
        },
    }))
}

/// The full `boqpuf` `{"job": {...}}` parameters for every room in the dialog, or the first
/// error any room's [`build_room`] (or the shared density) gives, named by that room's own tab
/// so a mistake in room 3 of 5 doesn't read as a mistake in room 1.
fn build_job(ds: &DialogState) -> Result<Value, String> {
    if ds.rooms.is_empty() {
        return Err("Add at least one room".into());
    }
    let density = positive(ds.density, "Density")?;
    let mut rooms = Vec::with_capacity(ds.rooms.len());
    for (i, r) in ds.rooms.iter().enumerate() {
        let room = build_room(r).map_err(|e| {
            let label = if r.name.trim().is_empty() { format!("Room {}", i + 1) } else { r.name.trim().to_string() };
            format!("{label}: {e}")
        })?;
        rooms.push(room);
    }
    Ok(json!({"job": {"jobNo": ds.job_no, "density": density, "rooms": rooms}}))
}

/// One room's full form (dimensions, skins, floor, doors) -- everything but the job-level fields
/// (job number, density, which room is selected), which the caller already drew in the tab bar.
fn room_form(ui: &mut egui::Ui, st: &mut FormState) {
    ui.horizontal(|ui| {
        ui.label("Room name");
        ui.text_edit_singleline(&mut st.name);
        ui.label("BOQ group");
        ui.add(egui::TextEdit::singleline(&mut st.boq_group).desired_width(80.0).hint_text("none"))
            .on_hover_text("Rooms sharing one non-empty group combine into one printed BOQ block instead of each getting its own");
    });
    egui::Grid::new("quick_room_boq_dims").num_columns(2).spacing(egui::vec2(10.0, 6.0)).show(ui, |ui| {
        let l = ui.label("Width W (mm)");
        if let Some(v) = super::num_field(ui, "qrb_w", st.w, Some(l.id)) {
            st.w = v;
        }
        ui.end_row();
        let l = ui.label("Length L (mm)");
        if let Some(v) = super::num_field(ui, "qrb_l", st.l, Some(l.id)) {
            st.l = v;
        }
        ui.end_row();
        let l = ui.label("Height H (mm)");
        if let Some(v) = super::num_field(ui, "qrb_h", st.h, Some(l.id)) {
            st.h = v;
        }
        ui.end_row();
        let l = ui.label("Wall thickness (mm)");
        if let Some(v) = super::num_field(ui, "qrb_wallth", st.wall_th, Some(l.id)) {
            st.wall_th = v;
        }
        ui.end_row();
        let l = ui.label("Ceiling thickness (mm)");
        if let Some(v) = super::num_field(ui, "qrb_ceilth", st.ceil_th, Some(l.id)) {
            st.ceil_th = v;
        }
        ui.end_row();
        let l = ui.label("Module / panel width (mm)");
        if let Some(v) = super::num_field(ui, "qrb_module", st.module, Some(l.id)) {
            st.module = v;
        }
        ui.end_row();
        let l = ui.label("Corner leg (mm)");
        if let Some(v) = super::num_field(ui, "qrb_cornerleg", st.corner_leg, Some(l.id)) {
            st.corner_leg = v;
        }
        ui.end_row();
        let l = ui.label("Min panel width (mm)");
        if let Some(v) = super::num_field(ui, "qrb_minpanel", st.min_panel_width, Some(l.id)) {
            st.min_panel_width = v;
        }
        ui.end_row();
        let l = ui.label("Max split pieces");
        if let Some(v) = super::num_field(ui, "qrb_maxsplit", st.max_split_pieces, Some(l.id)) {
            st.max_split_pieces = v;
        }
        ui.end_row();
    });
    skin_row(ui, "qrb_wallskin", "Wall skin", &mut st.wall_skin);
    skin_row(ui, "qrb_ceilskin", "Ceiling skin", &mut st.ceil_skin);
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Floor:");
        ui.selectable_value(&mut st.floor_panelised, false, "PUF Slab");
        ui.selectable_value(&mut st.floor_panelised, true, "Panelised");
    });
    egui::Grid::new("quick_room_boq_floor").num_columns(2).spacing(egui::vec2(10.0, 6.0)).show(ui, |ui| {
        let l = ui.label("Floor thickness (mm)");
        if let Some(v) = super::num_field(ui, "qrb_floorth", st.floor_th, Some(l.id)) {
            st.floor_th = v;
        }
        ui.end_row();
        if st.floor_panelised {
            let l = ui.label("Floor module (mm)");
            if let Some(v) = super::num_field(ui, "qrb_floormodule", st.floor_module, Some(l.id)) {
                st.floor_module = v;
            }
            ui.end_row();
        }
    });
    skin_row(ui, "qrb_floorskin", "Floor skin", &mut st.floor_skin);
    ui.separator();
    ui.label(RichText::new("Doors").strong());
    let mut remove_at = None;
    for (i, d) in st.doors.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("qrb_door_wall", i)).selected_text(WALLS[d.wall.min(WALLS.len() - 1)]).show_ui(ui, |ui| {
                    for (wi, name) in WALLS.iter().enumerate() {
                        if ui.selectable_label(d.wall == wi, *name).clicked() {
                            d.wall = wi;
                        }
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut d.label).desired_width(140.0).hint_text("Label"));
                let l = ui.label("Clear W");
                if let Some(v) = super::num_field(ui, ("qrb_door_cw", i), d.clear_w, Some(l.id)) {
                    d.clear_w = v;
                }
                let l = ui.label("Clear H");
                if let Some(v) = super::num_field(ui, ("qrb_door_ch", i), d.clear_h, Some(l.id)) {
                    d.clear_h = v;
                }
                let l = ui.label("Module W");
                if let Some(v) = super::num_field(ui, ("qrb_door_mw", i), d.module_w, Some(l.id)) {
                    d.module_w = v;
                }
                if ui.small_button("\u{2715}").on_hover_text("Remove this door").clicked() {
                    remove_at = Some(i);
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.standalone, "Standalone (shared wall)").on_hover_text(
                    "This door is on a wall shared with another room — give it its own 'Shared Doors' block instead of counting it in this room's",
                );
                skin_row(ui, ("qrb_door_skin", i), "Door skin", &mut d.skin);
            });
        });
    }
    if let Some(i) = remove_at {
        st.doors.remove(i);
    }
    if ui.button("+ Add door").clicked() {
        st.doors.push(DoorRow::default());
    }
}

/// Show the Quick Room BOQ dialog. Returns `None` always, same reasoning as `boq`/`boqpuf`:
/// every interaction runs `boqpuf` itself through `app.run`.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> super::Action {
    let mut ds = super::temp::<DialogState>(ctx, STATE_ID).unwrap_or_default();
    let mut path = super::temp::<String>(ctx, PATH_ID).unwrap_or_else(|| "quick_room_boq.csv".to_string());
    let mut xlsx = super::temp::<bool>(ctx, XLSX_ID).unwrap_or(false);
    let mut msg = super::temp::<String>(ctx, MSG_ID);

    egui::Window::new("Quick Room BOQ").open(open).collapsible(true).resizable(true).default_width(760.0).default_height(720.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Job no.");
            ui.add(egui::TextEdit::singleline(&mut ds.job_no).desired_width(100.0));
            let l = ui.label("Density (kg/m\u{b3})");
            if let Some(v) = super::num_field(ui, "qrb_density", ds.density, Some(l.id)) {
                ds.density = v;
            }
        });
        ui.separator();

        // Room tabs: one per room in the job, each gets its own BOQ block (a 2-room job always
        // means 2 blocks, never silently merged into one -- a real "combined" grouping, where a
        // shared wall is deduplicated into one merged sheet, is a separate feature).
        let mut remove_room = None;
        ui.horizontal_wrapped(|ui| {
            for (i, r) in ds.rooms.iter().enumerate() {
                ui.horizontal(|ui| {
                    let label = if r.name.trim().is_empty() { format!("Room {}", i + 1) } else { r.name.trim().to_string() };
                    if ui.selectable_label(ds.current == i, label).clicked() {
                        ds.current = i;
                    }
                    if ds.rooms.len() > 1 && ui.small_button("\u{2715}").on_hover_text("Remove this room").clicked() {
                        remove_room = Some(i);
                    }
                });
            }
            if ui.button("+ Add Room").clicked() {
                ds.rooms.push(new_room(ds.rooms.len() + 1));
                ds.current = ds.rooms.len() - 1;
            }
        });
        if let Some(i) = remove_room {
            ds.rooms.remove(i);
            ds.current = ds.current.min(ds.rooms.len().saturating_sub(1));
        }
        ui.separator();

        if let Some(room) = ds.rooms.get_mut(ds.current) {
            // Scoped by the room's index so switching tabs doesn't carry a stale text-edit draft
            // (egui keys a widget's transient state by id; every room reuses the same literal
            // ids like "qrb_w" so they must be namespaced by which room is showing).
            ui.push_id(ds.current, |ui| {
                egui::ScrollArea::vertical().id_salt("quick_room_boq_form_scroll").max_height(300.0).show(ui, |ui| {
                    room_form(ui, room);
                });
            });
        }
        ui.separator();

        match build_job(&ds) {
            Err(e) => {
                ui.label(RichText::new(e).color(egui::Color32::from_rgb(200, 60, 60)));
            }
            Ok(params) => match app.run("boqpuf", params.clone()) {
                Err(e) => {
                    ui.label(RichText::new(e.as_str()).color(egui::Color32::from_rgb(200, 60, 60)));
                }
                Ok(r) => {
                    if let Some(m) = r.get("message").and_then(Value::as_str) {
                        ui.label(m);
                    }
                    egui::ScrollArea::vertical().id_salt("quick_room_boq_results_scroll").max_height(260.0).show(ui, |ui| {
                        if let Some(blocks) = r.get("blocks").and_then(Value::as_array) {
                            super::render_boq_blocks(ui, "quick_room_boq_table", blocks);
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
                            let mut export_params = params.clone();
                            export_params[field] = json!(path.clone());
                            msg = Some(match app.run("boqpuf", export_params) {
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
            },
        }
    });

    super::set_temp(ctx, STATE_ID, ds);
    super::set_temp(ctx, PATH_ID, path);
    super::set_temp(ctx, XLSX_ID, xlsx);
    if let Some(m) = msg {
        super::set_temp(ctx, MSG_ID, m);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Harness {
        app: CadApp,
    }

    fn harness() -> Harness {
        Harness { app: CadApp::new(cadcraft_engine::Session::new(), crate::Services::default()) }
    }

    fn valid_form() -> FormState {
        FormState {
            doors: vec![
                DoorRow { wall: 0, label: "Flush Door PP".into(), clear_w: 900.0, clear_h: 2000.0, module_w: 1180.0, ..DoorRow::default() },
                DoorRow { wall: 2, label: "Service Door".into(), clear_w: 800.0, clear_h: 1900.0, module_w: 1030.0, ..DoorRow::default() },
            ],
            ..FormState::default()
        }
    }

    fn valid_dialog() -> DialogState {
        DialogState { job_no: "T-1".into(), density: 40.0, rooms: vec![valid_form()], current: 0 }
    }

    #[test]
    fn build_room_from_plausible_fields_runs_through_boqpuf_with_rows() {
        let mut h = harness();
        let st = valid_form();
        let room = build_room(&st).expect("valid form builds a room");
        let res = h.app.run("boqpuf", json!({"room": room}));
        assert!(res.is_ok(), "{res:?}");
        let r = res.unwrap();
        let blocks = r["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 1);
        let rows = blocks[0]["rows"].as_array().unwrap();
        assert!(!rows.is_empty(), "expected floor/ceiling/wall rows, got none: {r}");
        let descs: Vec<&str> = rows.iter().filter_map(|row| row.get("desc").and_then(Value::as_str)).collect();
        assert!(descs.iter().any(|d| d.to_lowercase().contains("floor")), "{descs:?}");
        assert!(descs.iter().any(|d| d.to_lowercase().contains("roof") || d.to_lowercase().contains("ceil")), "{descs:?}");
    }

    #[test]
    fn each_door_lands_on_the_wall_the_user_picked() {
        let st = valid_form();
        let room = build_room(&st).unwrap();
        let edges = room["outline"]["edges"].as_object().expect("edges object");
        for d in &st.doors {
            let edge = edges.get(&d.wall.to_string()).unwrap_or_else(|| panic!("no edge entry for wall index {}", d.wall));
            assert!(edge.get("door").is_some(), "wall {} should carry a door: {edge}", d.wall);
            assert_eq!(edge["door"]["label"], json!(d.label));
        }
        // No door landed on a wall that wasn't picked.
        for i in 0..WALLS.len() {
            if !st.doors.iter().any(|d| d.wall == i) {
                assert!(edges.get(&i.to_string()).is_none(), "wall {i} should have no door");
            }
        }
    }

    #[test]
    fn zero_width_is_rejected_without_ever_reaching_the_engine() {
        let mut st = valid_form();
        st.w = 0.0;
        assert!(build_room(&st).is_err());
    }

    #[test]
    fn nan_height_is_rejected_without_ever_reaching_the_engine() {
        let mut st = valid_form();
        st.h = f64::NAN;
        assert!(build_room(&st).is_err());
    }

    #[test]
    fn negative_module_is_rejected() {
        let mut st = valid_form();
        st.module = -5.0;
        assert!(build_room(&st).is_err());
    }

    #[test]
    fn non_integer_or_zero_max_split_pieces_is_rejected() {
        let mut st = valid_form();
        st.max_split_pieces = 0.0;
        assert!(build_room(&st).is_err());
        st.max_split_pieces = 1.5;
        assert!(build_room(&st).is_err());
        st.max_split_pieces = 3.0;
        assert!(build_room(&st).is_ok());
    }

    #[test]
    fn two_doors_claiming_the_same_wall_is_rejected_not_silently_overwritten() {
        let mut st = valid_form();
        st.doors.push(DoorRow { wall: 0, ..DoorRow::default() });
        assert!(build_room(&st).is_err());
    }

    #[test]
    fn panelised_floor_without_a_module_is_rejected() {
        let mut st = valid_form();
        st.floor_panelised = true;
        st.floor_module = 0.0;
        assert!(build_room(&st).is_err());
        st.floor_module = 1180.0;
        assert!(build_room(&st).is_ok());
    }

    #[test]
    fn default_form_has_no_doors_and_builds_a_valid_room() {
        let st = FormState::default();
        let room = build_room(&st).expect("default form is valid");
        assert_eq!(room["outline"]["edges"].as_object().unwrap().len(), 0);
    }

    #[test]
    fn wall_ceiling_floor_and_door_skins_each_land_on_their_own_part_of_the_json() {
        let mut st = valid_form();
        st.wall_skin = SkinField { material: "PPGI".into(), thickness: 0.4 };
        st.ceil_skin = SkinField { material: "AL. CHQ".into(), thickness: 0.8 };
        st.floor_skin = SkinField { material: "SS".into(), thickness: 0.6 };
        st.doors[0].skin = SkinField { material: "PPGI".into(), thickness: 0.5 };
        let room = build_room(&st).unwrap();
        assert_eq!(room["skin"]["outer"]["material"], json!("PPGI"));
        assert_eq!(room["skin"]["outer"]["thickness"], json!(0.4));
        assert_eq!(room["ceiling"]["skin"]["outer"]["material"], json!("AL. CHQ"));
        assert_eq!(room["ceiling"]["skin"]["outer"]["thickness"], json!(0.8));
        assert_eq!(room["floor"]["skin"]["outer"]["material"], json!("SS"));
        assert_eq!(room["floor"]["skin"]["outer"]["thickness"], json!(0.6));
        let door0 = &room["outline"]["edges"][st.doors[0].wall.to_string()]["door"];
        assert_eq!(door0["skin"]["outer"]["material"], json!("PPGI"));
        assert_eq!(door0["skin"]["outer"]["thickness"], json!(0.5));
    }

    #[test]
    fn default_form_s_skins_all_resolve_to_ppgi_0_4_rows_through_the_real_engine() {
        let mut h = harness();
        let st = FormState::default();
        let room = build_room(&st).unwrap();
        let res = h.app.run("boqpuf", json!({"room": room})).unwrap();
        let rows = res["blocks"][0]["rows"].as_array().unwrap();
        let floor_row = rows.iter().find(|r| r["desc"].as_str().unwrap_or_default().to_lowercase().contains("floor")).expect("a floor row");
        assert_eq!(floor_row["skin"], json!("PPGI 0.4"), "{rows:?}");
    }

    #[test]
    fn zero_skin_thickness_is_rejected_without_ever_reaching_the_engine() {
        let mut st = valid_form();
        st.floor_skin.thickness = 0.0;
        assert!(build_room(&st).is_err());
    }

    #[test]
    fn opening_the_dialog_shows_a_live_preview_without_erroring() {
        // Session::new() already starts with a fresh drawing, but this dialog never reads it --
        // unlike `boqpuf`'s selection-driven dialog it needs no boundary/meta entities at all.
        let mut h = harness();
        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut h.app, ui.ctx(), &mut open);
        })
        .drop_without_applying_deltas();
        assert!(open, "the dialog stays open on a normal preview pass");
    }

    #[test]
    fn export_button_equivalent_writes_a_real_file_and_reports_success() {
        let mut h = harness();
        let ds = valid_dialog();
        let params = build_job(&ds).unwrap();
        let dir = std::env::temp_dir().join(format!("cadcraft-quick-room-boq-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quick_room_boq.csv");
        let mut export_params = params;
        export_params["exportCsv"] = json!(path.to_str().unwrap());
        let res = h.app.run("boqpuf", export_params);
        assert!(res.is_ok(), "{res:?}");
        assert!(path.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_job_of_two_rooms_builds_two_separate_blocks_not_one_merged_block() {
        let mut h = harness();
        let mut ds = valid_dialog();
        let mut second = valid_form();
        second.name = "Ante Room".into();
        second.wall_th = 60.0;
        second.doors.clear();
        ds.rooms.push(second);
        let params = build_job(&ds).unwrap();
        let r = h.app.run("boqpuf", params).unwrap();
        let blocks = r["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 2, "{blocks:?}");
        let titles: Vec<&str> = blocks.iter().filter_map(|b| b["title"].as_str()).collect();
        assert!(titles.iter().any(|t| t.contains("Freezer Room")), "{titles:?}");
        assert!(titles.iter().any(|t| t.contains("Ante Room")), "{titles:?}");
    }

    #[test]
    fn two_rooms_sharing_a_boq_group_combine_into_one_block() {
        let mut h = harness();
        let mut ds = valid_dialog();
        ds.rooms[0].boq_group = "HI-15191".into();
        let mut second = valid_form();
        second.name = "Ante Room".into();
        second.wall_th = 60.0;
        second.doors.clear();
        second.boq_group = "HI-15191".into();
        ds.rooms.push(second);
        let params = build_job(&ds).unwrap();
        let r = h.app.run("boqpuf", params).unwrap();
        let blocks = r["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 1, "both rooms share a group, so they combine: {blocks:?}");
        let title = blocks[0]["title"].as_str().unwrap_or_default();
        assert!(title.contains("Freezer Room") && title.contains("Ante Room"), "{title}");
    }

    #[test]
    fn a_standalone_door_lands_in_its_own_shared_doors_block_not_its_room_s() {
        let mut h = harness();
        let mut ds = valid_dialog();
        ds.rooms[0].doors.truncate(1); // the engine's door assembly only models one door per room
        ds.rooms[0].doors[0].standalone = true;
        let mut second = valid_form();
        second.name = "Ante Room".into();
        second.wall_th = 60.0;
        second.doors.clear();
        ds.rooms.push(second);
        let params = build_job(&ds).unwrap();
        let r = h.app.run("boqpuf", params).unwrap();
        let blocks = r["blocks"].as_array().unwrap();
        let titles: Vec<&str> = blocks.iter().filter_map(|b| b["title"].as_str()).collect();
        assert!(titles.contains(&"Shared Doors"), "{titles:?}");
        assert_eq!(blocks.len(), 3, "Freezer Room + Ante Room + Shared Doors: {blocks:?}");
        let doors_block = blocks.iter().find(|b| b["title"] == "Shared Doors").unwrap();
        let rows = doors_block["rows"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["desc"] == "Inner Sheet"), "{rows:?}");
        // The door moved out of the Freezer room's own block entirely.
        let freezer_block = blocks.iter().find(|b| b["title"].as_str().unwrap_or_default().contains("Freezer Room")).unwrap();
        assert!(!freezer_block["rows"].as_array().unwrap().iter().any(|r| r["desc"] == "Inner Sheet"), "{freezer_block}");
    }

    #[test]
    fn an_error_in_the_second_room_names_that_room_not_the_first() {
        let mut ds = valid_dialog();
        let mut bad = valid_form();
        bad.name = "Bad Room".into();
        bad.w = 0.0;
        ds.rooms.push(bad);
        let err = build_job(&ds).unwrap_err();
        assert!(err.starts_with("Bad Room:"), "{err}");
    }

    #[test]
    fn empty_room_list_is_a_clear_error_not_a_panic() {
        let ds = DialogState { rooms: Vec::new(), ..DialogState::default() };
        assert!(build_job(&ds).is_err());
    }

    #[test]
    fn repeated_dialog_frames_never_panic_with_the_default_single_room_state() {
        // The room tab's remove button is guarded (`ds.rooms.len() > 1`), so with the default
        // single-room state there is no UI path that drops the room list to zero -- this
        // repeated-frame pass is a plain regression guard against that invariant drifting.
        let mut h = harness();
        let ctx = egui::Context::default();
        let mut open = true;
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                dialog(&mut h.app, ui.ctx(), &mut open);
            })
            .drop_without_applying_deltas();
        }
        assert!(open);
    }
}
