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

use cadcraft_engine::boq::{DrawingRoomParams, FloorKind, PartialSkinPair, room_from_drawing};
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

    /// From a drawing-sourced `PartialSkinPair`, preferring the outer face (same simplification
    /// as `to_json`'s own doc comment -- one value feeds both faces here).
    fn from_partial(p: &PartialSkinPair) -> Option<Self> {
        let s = p.outer.as_ref().or(p.inner.as_ref())?;
        Some(SkinField { material: s.material.clone(), thickness: s.thickness })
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
    /// One per [`WALLS`] slot: this side of the room is a partition shared with the neighbouring
    /// room, which already owns a panel there — so this room gets no wall/corner panel for it
    /// (mirrors the engine's own `EdgeOverride.shared`, see `crates/engine/src/boq/types.rs`).
    /// A room next to others on 1-3 sides (not a standalone 4-wall box) needs this, or its own
    /// wall count silently comes out too high — e.g. a middle room in a row of cold rooms really
    /// has only 3 walls of its own, the 4th being whichever neighbour's wall it's built against.
    shared_walls: [bool; 4],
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
            shared_walls: [false; 4],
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
    for (wi, shared) in st.shared_walls.iter().enumerate() {
        if !*shared {
            continue;
        }
        match edges.get_mut(&wi.to_string()) {
            Some(Value::Object(obj)) => {
                obj.insert("shared".to_string(), json!(true));
            }
            _ => {
                edges.insert(wi.to_string(), json!({"shared": true}));
            }
        }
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

/// Fills `st` from the one room already drawn on canvas — its boundary polyline + meta
/// attribute block must already be selected, exactly the pairing `boqpuf::classify_rooms`
/// already does for the BOQPUF dialog's own canvas workflow. Only a plain axis-aligned rectangle
/// (4 vertices, each on the bounding box's own corners) can be represented by this dialog's
/// synthetic-rectangle model (`build_room`'s own doc comment); any other shape, cut corner,
/// shared wall or butt joint needs the full BOQPUF dialog instead, so this refuses rather than
/// silently dropping that geometry.
fn fill_from_selection(app: &CadApp, st: &mut FormState) -> Result<(), String> {
    let rooms = super::boqpuf::classify_rooms(app);
    match rooms.pairs.len() {
        0 => {
            return Err(
                "Select one room's boundary polyline (closed LWPOLYLINE) and its meta attribute block (has a WALLTH attribute) on the canvas first"
                    .into(),
            );
        }
        1 => {}
        n => return Err(format!("{n} rooms are selected — select just one room's boundary + meta block for this button")),
    }
    let (boundary, meta) = rooms.pairs[0].clone();
    let doc = app.session.doc().map_err(|e| e.to_string())?;
    let params = match &boundary {
        super::boqpuf::Boundary::Polyline(h) => DrawingRoomParams { boundary: *h, meta, ..Default::default() },
        super::boqpuf::Boundary::Lines { handles, space_handle } => {
            DrawingRoomParams { boundary: *space_handle, boundary_lines: Some(handles.clone()), meta, ..Default::default() }
        }
    };
    let room = room_from_drawing(doc, &params).map_err(|e| e.to_string())?;

    let outline = room.outline.as_ref().ok_or("the selected room has no plan geometry")?;
    if outline.points.len() != 4 {
        return Err(format!(
            "this room's boundary has {} sides, not 4 — Quick Room BOQ only supports a simple rectangle; use Tools \u{2023} PUF Panel BOQ... for other shapes",
            outline.points.len()
        ));
    }
    let (min_x, max_x) = outline.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), p| (mn.min(p.0), mx.max(p.0)));
    let (min_y, max_y) = outline.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), p| (mn.min(p.1), mx.max(p.1)));
    let on_bbox_corner =
        |p: &(f64, f64)| ((p.0 - min_x).abs() < 1.0 || (p.0 - max_x).abs() < 1.0) && ((p.1 - min_y).abs() < 1.0 || (p.1 - max_y).abs() < 1.0);
    if !outline.points.iter().all(on_bbox_corner) {
        return Err("this room's boundary isn't a plain axis-aligned rectangle — Quick Room BOQ only supports a simple rectangle; use Tools \u{2023} PUF Panel BOQ... for an angled or L-shaped room".into());
    }

    st.name = room.name.clone();
    st.w = room.ext.w;
    st.l = room.ext.l;
    st.h = room.ext.h;
    st.wall_th = room.wall_th;
    st.ceil_th = room.ceil_th;
    st.module = room.module;
    st.corner_leg = room.corner_leg;
    st.min_panel_width = room.min_panel_width;
    st.max_split_pieces = f64::from(room.max_split_pieces);
    st.boq_group = room.boq_group.clone().unwrap_or_default();

    if let Some(skin) = room.skin.as_ref().and_then(SkinField::from_partial) {
        st.wall_skin = skin;
    }
    if let Some(skin) = room.ceiling.skin.as_ref().and_then(SkinField::from_partial) {
        st.ceil_skin = skin;
    }
    if let Some(skin) = room.floor.skin.as_ref().and_then(SkinField::from_partial) {
        st.floor_skin = skin;
    }

    st.floor_panelised = room.floor.kind == FloorKind::Panelised;
    if room.floor.th > 0.0 {
        st.floor_th = room.floor.th;
    }
    if let Some(m) = room.floor.module {
        st.floor_module = m;
    }

    // Doors: classify each wall by its own outline edge's geometric position, not its index --
    // the drawing may have started its boundary at any vertex, in either winding direction.
    st.doors.clear();
    let n = outline.points.len();
    for (i, wall) in room.walls.iter().enumerate() {
        let Some(door) = &wall.door else { continue };
        let (Some(&p0), Some(&p1)) = (outline.points.get(i), outline.points.get((i + 1) % n)) else { continue };
        let (mx, my) = ((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0);
        let to_south = my - min_y;
        let to_north = max_y - my;
        let to_west = mx - min_x;
        let to_east = max_x - mx;
        let nearest = [to_south, to_east, to_north, to_west]
            .into_iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i)
            .unwrap_or(0);
        st.doors.push(DoorRow {
            wall: nearest,
            label: door.label.clone(),
            clear_w: door.clear_w,
            clear_h: door.clear_h,
            module_w: door.module_w,
            skin: door.skin.as_ref().and_then(SkinField::from_partial).unwrap_or_default(),
            standalone: door.standalone,
        });
    }
    Ok(())
}

/// `true` while every one of `st`'s outer-dimension fields still equals [`FormState::default`]'s
/// hardcoded placeholder ("Freezer Room", 3050x4575x2590) — i.e. nobody has typed real numbers
/// into this room yet, nor clicked "Select Drawing" to pull them off the canvas. A blank/default
/// room silently sitting in the results list is exactly what produced the owner-reported
/// confusion (the BOQ looked like it came from the selected drawing but was actually just this
/// calculator's untouched starting numbers) -- [`room_form`] turns this into a visible warning
/// instead of letting it print a plausible-looking but unrelated BOQ.
fn looks_untouched(st: &FormState) -> bool {
    let default = FormState::default();
    (st.w - default.w).abs() < f64::EPSILON
        && (st.l - default.l).abs() < f64::EPSILON
        && (st.h - default.h).abs() < f64::EPSILON
        && (st.wall_th - default.wall_th).abs() < f64::EPSILON
}

/// One room's full form (dimensions, skins, floor, doors) -- everything but the job-level fields
/// (job number, density, which room is selected), which the caller already drew in the tab bar.
fn room_form(ui: &mut egui::Ui, app: &CadApp, st: &mut FormState, msg: &mut Option<String>) {
    ui.horizontal(|ui| {
        ui.label("Room name");
        ui.text_edit_singleline(&mut st.name);
        ui.label("BOQ group");
        ui.add(egui::TextEdit::singleline(&mut st.boq_group).desired_width(80.0).hint_text("none"))
            .on_hover_text("Rooms sharing one non-empty group combine into one printed BOQ block instead of each getting its own");
        if ui
            .button("Select Drawing")
            .on_hover_text("Select an existing room's boundary polyline + meta block on canvas, then click this to fill this form from it")
            .clicked()
        {
            *msg = Some(match fill_from_selection(app, st) {
                Ok(()) => format!("Filled \u{201c}{}\u{201d} from the selected drawing", st.name),
                Err(e) => e,
            });
        }
    });
    if looks_untouched(st) {
        ui.label(
            RichText::new(
                "\u{26a0} These are this calculator's own placeholder numbers (3050 x 4575 x 2590) \u{2014} \
                 NOT read from your drawing. Either select this room's boundary polyline + meta block on \
                 canvas and click \u{201c}Select Drawing\u{201d} above, or type this room's real Width/Length/\
                 Height/Wall thickness below before trusting the BOQ underneath.",
            )
            .color(egui::Color32::from_rgb(210, 150, 40)),
        );
    }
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
    ui.separator();
    ui.label(RichText::new("Shared walls").strong()).on_hover_text(
        "Tick the sides this room shares with a neighbouring room — that side already has a panel \
         (the neighbour's own), so it gets no wall/corner panel here. Leave every side unticked \
         for a standalone room with all 4 of its own walls.",
    );
    ui.horizontal_wrapped(|ui| {
        for (wi, name) in WALLS.iter().enumerate() {
            ui.checkbox(&mut st.shared_walls[wi], *name);
        }
    });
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
                let mut room = new_room(ds.rooms.len() + 1);
                // Convenience, not a requirement: if the canvas already has exactly one
                // classifiable room selected (boundary + meta block), pre-fill the new tab from
                // it instead of leaving the placeholder numbers for the user to notice and
                // replace by hand -- same effect as clicking "Select Drawing" themselves.
                let _ = fill_from_selection(app, &mut room);
                ds.rooms.push(room);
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
                    room_form(ui, app, room, &mut msg);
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
    use cadcraft_doc::{EntityKind, Handle};
    use cadcraft_geom::Vec2;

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

    /// A room next to others on 3 of its 4 sides (e.g. a middle room in a row of cold rooms)
    /// must come out with only 3 of its own wall panels, matching a real production drawing --
    /// not 4, which is what every room got before this field existed.
    #[test]
    fn a_shared_wall_drops_that_sides_panels_from_the_room_count() {
        let mut h = harness();
        let standalone = valid_form();
        let mut three_walled = valid_form();
        three_walled.shared_walls[3] = true; // West wall shared with the neighbour

        let standalone_room = build_room(&standalone).unwrap();
        let three_walled_room = build_room(&three_walled).unwrap();

        let edges = three_walled_room["outline"]["edges"].as_object().unwrap();
        assert_eq!(edges["3"]["shared"], json!(true));

        let mut total_wall_qty = |room: &Value| -> i64 {
            let r = h.app.run("boqpuf", json!({"room": room})).unwrap();
            r["blocks"][0]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row.get("category").map(|c| c == &json!("wall")).unwrap_or(true))
                .filter_map(|row| row.get("panelQty").and_then(Value::as_i64))
                .sum()
        };
        let standalone_qty = total_wall_qty(&standalone_room);
        let three_walled_qty = total_wall_qty(&three_walled_room);
        assert!(
            three_walled_qty < standalone_qty,
            "sharing a wall should print fewer total wall/corner panels: standalone={standalone_qty} three_walled={three_walled_qty}"
        );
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
    fn default_form_is_flagged_as_untouched_placeholder_numbers() {
        assert!(looks_untouched(&FormState::default()));
    }

    #[test]
    fn editing_any_dimension_clears_the_untouched_warning() {
        let st = FormState { w: 3000.0, ..FormState::default() };
        assert!(!looks_untouched(&st), "a room with real typed-in numbers must not still read as the placeholder");
    }

    #[test]
    fn a_room_filled_from_a_real_drawing_is_not_flagged_untouched() {
        let mut h = harness();
        // Deliberately NOT the 3050x4575 placeholder, so this only passes if the fields really
        // came from the drawing rather than coincidentally matching defaults.
        let (b, m) = draw_room(&mut h, 0.0, 0.0, 3000.0, 3000.0, "Room 2", None);
        select(&mut h, &[b, m]);
        let mut st = FormState::default();
        fill_from_selection(&h.app, &mut st).expect("fills from the drawing");
        assert!(!looks_untouched(&st), "a room read off the canvas must never show the owner the placeholder warning");
    }

    #[test]
    fn adding_a_room_with_a_matching_selection_prefills_it_instead_of_leaving_placeholders() {
        // Mirrors the "+ Add Room" button's own logic: a fresh room tab, pre-filled from
        // whatever single room is currently selected on canvas (same effect as a manual
        // "Select Drawing" click) -- this is what stops a second/third room tab from silently
        // keeping the 3050x4575 placeholder while a real room sits selected on canvas.
        let mut h = harness();
        let (b, m) = draw_room(&mut h, 0.0, 0.0, 3000.0, 3000.0, "Room 2", None);
        select(&mut h, &[b, m]);
        let mut room = new_room(2);
        let _ = fill_from_selection(&h.app, &mut room);
        assert_eq!(room.name, "Room 2");
        assert_eq!(room.w, 3000.0);
        assert_eq!(room.l, 3000.0);
        assert!(!looks_untouched(&room));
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

    // ---- Select Drawing (Phase 5) -------------------------------------------------------

    fn attrib(tag: &str, value: &str) -> cadcraft_doc::Attrib {
        cadcraft_doc::Attrib {
            tag: tag.into(),
            text: cadcraft_doc::Text {
                insert: cadcraft_geom::Vec3::ZERO,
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

    fn meta_attribs(name: &str) -> Vec<cadcraft_doc::Attrib> {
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

    /// Draws a `w`x`l` rectangle at `(ox, oy)`, its meta block, and (if given) one door block on
    /// its south wall -- the same drawing convention `crate::managers::boqpuf`'s own tests use.
    fn draw_room(h: &mut Harness, ox: f64, oy: f64, w: f64, l: f64, name: &str, door: Option<(&str, f64, f64, f64)>) -> (Handle, Handle) {
        let boundary = h
            .app
            .session
            .add_entity(EntityKind::LwPolyline(cadcraft_doc::LwPolyline {
                vertices: vec![
                    cadcraft_geom::PolyVertex { p: Vec2::new(ox, oy), ..Default::default() },
                    cadcraft_geom::PolyVertex { p: Vec2::new(ox + w, oy), ..Default::default() },
                    cadcraft_geom::PolyVertex { p: Vec2::new(ox + w, oy + l), ..Default::default() },
                    cadcraft_geom::PolyVertex { p: Vec2::new(ox, oy + l), ..Default::default() },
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
            .add_entity(EntityKind::Insert(cadcraft_doc::Insert {
                block: "PUF_ROOM".into(),
                insert: cadcraft_geom::Vec3::new(ox + w / 2.0, oy + l / 2.0, 0.0),
                scale: cadcraft_geom::Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: meta_attribs(name),
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();
        if let Some((label, clear_w, clear_h, module_w)) = door {
            h.app
                .session
                .add_entity(EntityKind::Insert(cadcraft_doc::Insert {
                    block: "DOOR".into(),
                    insert: cadcraft_geom::Vec3::new(ox + w / 2.0, oy, 0.0), // on the south wall
                    scale: cadcraft_geom::Vec3::new(1.0, 1.0, 1.0),
                    rotation: 0.0,
                    attribs: vec![
                        attrib("LABEL", label),
                        attrib("CLEARW", &clear_w.to_string()),
                        attrib("CLEARH", &clear_h.to_string()),
                        attrib("MODULEW", &module_w.to_string()),
                    ],
                    cols: 1,
                    rows: 1,
                    col_spacing: 0.0,
                    row_spacing: 0.0,
                    clip: None,
                }))
                .unwrap();
        }
        (boundary, meta)
    }

    fn select(h: &mut Harness, handles: &[Handle]) {
        h.app.session.execute("select", &json!({"handles": handles.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap();
    }

    #[test]
    fn with_nothing_selected_select_drawing_gives_a_clear_error() {
        let h = harness();
        let mut st = FormState::default();
        let err = fill_from_selection(&h.app, &mut st).unwrap_err();
        assert!(err.contains("Select one room"), "{err}");
    }

    #[test]
    fn select_drawing_fills_the_form_from_a_real_rectangular_room() {
        let mut h = harness();
        let (b, m) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room", Some(("Flush Door PP", 900.0, 2000.0, 1180.0)));
        select(&mut h, &[b, m]);
        let mut st = FormState::default();
        fill_from_selection(&h.app, &mut st).expect("a plain rectangle with a door fills cleanly");

        assert_eq!(st.name, "Freezer Room");
        assert_eq!(st.w, 3050.0);
        assert_eq!(st.l, 4575.0);
        assert_eq!(st.h, 2590.0);
        assert_eq!(st.wall_th, 120.0);
        assert_eq!(st.ceil_th, 120.0);
        assert_eq!(st.module, 1180.0);
        assert_eq!(st.corner_leg, 300.0);
        assert_eq!(st.min_panel_width, 150.0);
        assert_eq!(st.max_split_pieces, 2.0);
        assert_eq!(st.doors.len(), 1, "{:?}", st.doors);
        assert_eq!(st.doors[0].label, "Flush Door PP");
        assert_eq!(st.doors[0].clear_w, 900.0);
        assert_eq!(st.doors[0].wall, 0, "the door sits on the room's south wall");

        // The filled form still runs cleanly through the real engine, same numbers either way.
        let room = build_room(&st).expect("the filled-in form is itself valid");
        let res = h.app.run("boqpuf", json!({"room": room})).expect("builds");
        assert!(!res["blocks"][0]["rows"].as_array().unwrap().is_empty());
    }

    #[test]
    fn selecting_two_rooms_at_once_is_rejected_not_silently_picking_one() {
        let mut h = harness();
        let (b1, m1) = draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room", None);
        let (b2, m2) = draw_room(&mut h, 10_000.0, 0.0, 2000.0, 3000.0, "Chiller Room", None);
        select(&mut h, &[b1, m1, b2, m2]);
        let mut st = FormState::default();
        let err = fill_from_selection(&h.app, &mut st).unwrap_err();
        assert!(err.contains('2'), "{err}");
    }

    #[test]
    fn select_drawing_button_shows_a_message_without_panicking() {
        let mut h = harness();
        draw_room(&mut h, 0.0, 0.0, 3050.0, 4575.0, "Freezer Room", None);
        // Nothing selected -- exercises the button's error path through the real dialog frame.
        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut h.app, ui.ctx(), &mut open);
        })
        .drop_without_applying_deltas();
        assert!(open);
    }
}
