//! BOQPUF: the owner's PUF sandwich-panel fabrication BOQ (see `crate::boq` for the ported
//! computation engine). Distinct from the generic layer-wise `boq` command — this one reads a
//! room/job spec (not drawing entities) and prints the shop's own SHEET FABRICATION layout:
//! floor, ceiling, wall, butt-joint, corner and door-assembly panels, plus running-metre
//! flashing. A room may give its plan as `outline` (compiled to `walls` here via
//! [`crate::boq::compile_walls`]) or state `walls` directly.
//!
//! This command does not read drawing geometry (there is no agreed convention yet for drawing a
//! room's outline/door placement that this engine could parse — see `plan/STATUS.md`); it takes
//! the room/job spec as JSON, same as every other CADCraft command's "programmatic calls never
//! open dialogs" rule. `at` inserts one printed table per room into the current drawing; it is
//! the easiest ad-hoc input today, and a future interactive command can replace the `room`/`job`
//! JSON with picks from the drawing without changing this computation path.

use std::sync::Arc;

use cadcraft_doc::{Attrib, AttribModes, Block, Drawing, Entity, EntityKind, HAlign, Text, VAlign};
use cadcraft_geom::{Vec2, Vec3};
use serde_json::{Value, json};

use super::curves::{handle_param, handle_value};
use super::table::make_table;
use super::{CommandSpec, bad, point_param, point_req, str_param};
use crate::boq::{
    BoqBlock, BoqCategory, DrawingRoomParams, JobSpec, RoomFlashing, RoomSpec, build_job, compile_walls, default_door_attribs,
    default_flashing_attribs, default_meta_attribs, room_flashing, room_from_drawing, totals_of,
};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

/// BOQPUF's JSON parameters.
pub(super) const PARAMS: &str = "{job?: JobSpec, room?: RoomSpec (either one; `room` is wrapped as a \
    1-room job; a room or any room inside `job.rooms` may replace its own JSON with \
    `fromDrawing: {boundary: handle, meta?: handle, doors?: [handle], flashing?: [handle], doorTol?: number, scale?: number, \
    sharedSides?: string, buttJointSides?: string, \
    edgeOverrides?: {idx: EdgeOverride}, vertexOverrides?: {idx: VertexOverride}}` \
    to read its plan geometry/doors/extra-flashing from the drawing instead of hand-typed JSON (sharedSides/buttJointSides \
    are the JSON-level equivalent of the `meta` block's own SHAREDSIDES/BUTTJOINTSIDES attribute — same \
    comma/space-separated N/S/E/W syntax, merges on top of whatever the attribute already set, for a caller \
    (e.g. a UI checkbox) that wants to state it for one job without editing the drawing; edgeOverrides/ \
    vertexOverrides state what the drawing can't yet: shared walls, butt joints, cut corners, \
    through-wall choice, per-edge splits — merged onto what the boundary/doors produced, keyed by \
    edge/vertex index in the boundary polyline's own vertex order) — see \
    `cadcraft_engine::boq::from_drawing`'s doc comment for the drawing convention; any other key \
    alongside `fromDrawing` overrides that one field on top of what was read), \
    density?: number (default 40, PUF chemical density kg/m3; ignored when `job` \
    already states it), categories?: [\"wall\"|\"ceiling\"|\"floor\"|\"door\", ...] (omit for every \
    category, the previous/default behaviour; when given, every block's rows AND totals are \
    filtered down to just these systems before being returned/inserted/exported — e.g. a \
    selection that is only a wall-layout drawing can ask for `[\"wall\"]` and get a wall-only BOQ \
    even though the room spec still states a floor/ceiling/door, since those are one coupled \
    geometry computation, not independently selectable drawing entities), \
    at?: [x,y] (insert one printed table per room, stacked downward), \
    exportCsv?: path, exportXlsx?: path (a real .xlsx workbook, same shop columns; native: \
    written to that path; web: delivered as a browser download named after it)} → \
    {blocks: [{title, spec, rows: [...], totals}], flashing: [{room, rows, totalRmtr}], \
    tableHandles?: [handle], csvPath?, xlsxPath?, message}";

/// `boqpuf.inserttemplate`'s JSON parameters.
const TEMPLATE_PARAMS: &str = "{at: [x,y], attribs?: {TAG: value} (override one or more of the \
    10 shop defaults instead of accepting them)} -> {handle, block} — inserts one BOQPUF room \
    meta block reference (defining the block the first time it is used in this drawing) with \
    every ATTRIB (NAME, H, WALLTH, CEILTH, MODULE, CORNERLEG, MINPANELWIDTH, MAXSPLITPIECES, \
    SHAREDSIDES, BUTTJOINTSIDES) pre-filled from the shop defaults \
    `cadcraft_engine::boq::from_drawing` already falls back to when `meta` is absent, so placing \
    one block replaces hand-authoring 10 ATTDEFs by hand. SHAREDSIDES/BUTTJOINTSIDES (blank by \
    default) are the two fields with no computed fallback: a comma/space-separated list of \
    N/S/E/W marking which of this room's own walls an adjoining room already counted (so this \
    room's own BOQ doesn't double-count that wall's panels), or which wall is a butt joint \
    (wider outer blank, narrower inner).";

/// `boqpuf.insertdoortemplate`'s JSON parameters.
const DOOR_TEMPLATE_PARAMS: &str = "{at: [x,y], attribs?: {TAG: value} (override one or more of \
    the 14 shop defaults instead of accepting them)} -> {handle, block} — inserts one BOQPUF \
    DOOR block reference (defining the block the first time it is used in this drawing) with \
    every ATTRIB (CLEARW, CLEARH, MODULEW required; LABEL, TYPE, CORE, HAND, SWING, FROMLEFT, \
    FROMRIGHT, FRAME, CHQHEIGHT, LIFTABOVEFLOOR, LIFTABOVEGROUND optional) pre-filled from the \
    shop defaults `cadcraft_engine::boq::from_drawing`'s own `default_door_attribs()` documents, \
    so placing one block replaces hand-authoring 14 ATTDEFs by hand. Unlike the meta template, \
    these are still REQUIRED fields for a real BOQ (`CLEARW`/`CLEARH`/`MODULEW` must be present \
    and numeric) — this command only pre-fills sensible starting values, it does not place the \
    door on any particular wall; the drafter still positions the instance and reviews/edits the \
    values (door size, hand, swing, frame, etc.) for the actual door being drawn.";

/// `boqpuf.insertflashingtemplate`'s JSON parameters.
const FLASHING_TEMPLATE_PARAMS: &str = "{at: [x,y], attribs?: {TAG: value} (override one or more \
    of the 5 shop defaults instead of accepting them)} -> {handle, block} — inserts one BOQPUF \
    extra/typed flashing block reference (defining the block the first time it is used in this \
    drawing) with every ATTRIB (TYPE, MATERIAL, THICKNESS, WIDTH, LENGTH) pre-filled from \
    `cadcraft_engine::boq::from_drawing::default_flashing_attribs` — the estimator's escape hatch \
    for a flashing item (a gutter, a hanging flashing, a second U somewhere) the automatic inner/\
    outer/U rule doesn't cover. LENGTH defaults to 0 on purpose (job-specific, measured off the \
    drawing) — `room_flashing` skips any zero/negative-length flashing row, so an unfilled \
    template contributes nothing until the estimator types in a real LENGTH.";

/// The one block definition every `boqpuf.inserttemplate` instance shares.
pub(super) const META_TEMPLATE_BLOCK: &str = "BOQPUF_META";
/// The one block definition every `boqpuf.insertdoortemplate` instance shares.
pub(super) const DOOR_TEMPLATE_BLOCK: &str = "BOQPUF_DOOR";
/// Vertical spacing between the template's stacked ATTDEF tags, and their text height — both in
/// the drawing's own linear units (mm, by this module's own drawing convention).
const TEMPLATE_ROW_SPACING: f64 = 220.0;
const TEMPLATE_TEXT_HEIGHT: f64 = 150.0;

/// One ATTDEF entity per tag/default pair, stacked downward from the block's own origin so the
/// tags read top to bottom once inserted. Shared by both the meta and door templates — only the
/// tag/default list differs.
fn template_entities(d: &mut Drawing, attribs: &[(&'static str, String)]) -> Vec<Entity> {
    let style = d.header.str("TEXTSTYLE", "Standard");
    attribs
        .iter()
        .enumerate()
        .map(|(i, (tag, default))| {
            let handle = d.new_handle();
            Entity::new(
                handle,
                EntityKind::AttDef(Attrib {
                    tag: tag.to_string(),
                    text: Text {
                        insert: Vec3::new(0.0, -(i as f64) * TEMPLATE_ROW_SPACING, 0.0),
                        align_pt: None,
                        height: TEMPLATE_TEXT_HEIGHT,
                        value: default.clone(),
                        rotation: 0.0,
                        width_factor: 1.0,
                        oblique: 0.0,
                        style: style.clone(),
                        halign: HAlign::Left,
                        valign: VAlign::Baseline,
                    },
                    invisible: false,
                    constant: false,
                    prompt: format!("{tag}:"),
                    props: Default::default(),
                    multiline: None,
                    modes: AttribModes::default(),
                }),
            )
        })
        .collect()
}

/// Define a block named `name` with one ATTDEF per `attribs()` pair and the given `description`,
/// if this drawing doesn't already have it. A second/third/... call is a no-op — every later
/// insert just places another INSTANCE of the same definition, never a duplicate definition.
fn ensure_template_block(s: &mut Session, name: &str, description: &str, attribs: &[(&'static str, String)]) -> Result<()> {
    if s.doc()?.block(name).is_some() {
        return Ok(());
    }
    let mut d = s.doc()?.clone();
    let entities = template_entities(&mut d, attribs);
    let mut b = Block::new(name);
    b.base = Vec3::ZERO;
    b.description = description.into();
    for e in entities {
        b.entities.push(e);
    }
    d.blocks.insert(name.to_string(), Arc::new(b));
    *s.doc_mut()? = d;
    Ok(())
}

/// Define [`META_TEMPLATE_BLOCK`] (the 8 ATTDEF tags, shop defaults) if this drawing doesn't
/// already have it.
fn ensure_meta_template_block(s: &mut Session) -> Result<()> {
    ensure_template_block(
        s,
        META_TEMPLATE_BLOCK,
        "BOQPUF room meta: NAME, H, WALLTH, CEILTH, MODULE, CORNERLEG, MINPANELWIDTH, MAXSPLITPIECES",
        &default_meta_attribs(),
    )
}

/// Define [`DOOR_TEMPLATE_BLOCK`] (the 14 ATTDEF tags, shop defaults) if this drawing doesn't
/// already have it. Attribute-only, same visual convention as [`META_TEMPLATE_BLOCK`] (no drawn
/// rectangle) — this block is a data carrier placed anywhere, not a door symbol; the drafter
/// still draws/positions the real door opening on the wall separately, same as today.
fn ensure_door_template_block(s: &mut Session) -> Result<()> {
    ensure_template_block(
        s,
        DOOR_TEMPLATE_BLOCK,
        "BOQPUF door: CLEARW, CLEARH, MODULEW required; LABEL, TYPE, CORE, HAND, SWING, FROMLEFT, FROMRIGHT, FRAME, CHQHEIGHT, \
         LIFTABOVEFLOOR, LIFTABOVEGROUND optional",
        &default_door_attribs(),
    )
}

/// JSON form: `{"at": [x, y], "attribs"?: {...}}`, immediate (no dialog — "programmatic calls
/// never open dialogs"). Shared by both templates — only the command id, block, and
/// ensure-definition function differ.
fn run_insert_template(cmd: &str, block: &'static str, ensure: fn(&mut Session) -> Result<()>, s: &mut Session, p: &Value) -> Result<Value> {
    let at = point_req(cmd, p, "at")?;
    ensure(s)?;
    let vals = p.get("attribs").and_then(Value::as_object).cloned().unwrap_or_default();
    let h = crate::cmd::blocks::insert(s, block, at, 1.0, 0.0, &vals)?;
    Ok(json!({ "handle": h.hex(), "block": block }))
}

fn run_inserttemplate(s: &mut Session, p: &Value) -> Result<Value> {
    run_insert_template("boqpuf.inserttemplate", META_TEMPLATE_BLOCK, ensure_meta_template_block, s, p)
}

fn run_insertdoortemplate(s: &mut Session, p: &Value) -> Result<Value> {
    run_insert_template("boqpuf.insertdoortemplate", DOOR_TEMPLATE_BLOCK, ensure_door_template_block, s, p)
}

/// One-click canvas placement for menu/toolbar invocation — mirrors `draw::PointM`'s single
/// `Accept::POINT` prompt, the simplest one-point interactive factory in this engine: no
/// attribute prompts at all, since every value is already the shop default baked into the
/// block's own ATTDEFs (and `insert`/`insert_with` already fall back to an ATTDEF's own default
/// value when `values` doesn't state that tag — see `blocks::insert_with`). Shared by both the
/// meta and door templates — only the block name, ensure-definition function, prompt name/
/// message differ.
struct InsertTemplateM {
    block: &'static str,
    ensure: fn(&mut Session) -> Result<()>,
    name: &'static str,
    message: &'static str,
}

impl Interactive for InsertTemplateM {
    fn name(&self) -> &'static str {
        self.name
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new(self.message, Accept::POINT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Point(p) => {
                (self.ensure)(s)?;
                crate::cmd::blocks::insert(s, self.block, p, 1.0, 0.0, &serde_json::Map::new())?;
                Ok(Step::Done)
            }
            _ => Ok(Step::Continue),
        }
    }
}

/// The one block definition every `boqpuf.insertflashingtemplate` instance shares.
pub(super) const FLASHING_TEMPLATE_BLOCK: &str = "BOQPUF_FLASHING";

/// Define [`FLASHING_TEMPLATE_BLOCK`] (the 5 ATTDEF tags, shop defaults) if this drawing doesn't
/// already have it.
fn ensure_flashing_template_block(s: &mut Session) -> Result<()> {
    ensure_template_block(
        s,
        FLASHING_TEMPLATE_BLOCK,
        "BOQPUF extra/typed flashing: TYPE, MATERIAL, THICKNESS, WIDTH, LENGTH",
        &default_flashing_attribs(),
    )
}

fn run_insertflashingtemplate(s: &mut Session, p: &Value) -> Result<Value> {
    run_insert_template("boqpuf.insertflashingtemplate", FLASHING_TEMPLATE_BLOCK, ensure_flashing_template_block, s, p)
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("boqpuf", "PUF Panel BOQ...", run_boqpuf).menu(&["Tools", "PUF Panel BOQ..."]).params(PARAMS),
        CommandSpec::new("boqpuf.inserttemplate", "Insert Meta Template...", run_inserttemplate)
            .menu(&["Tools", "PUF Panel BOQ", "Insert Meta Template..."])
            .alias(&["boqtemplate"])
            .params(TEMPLATE_PARAMS)
            .interactive(|_| {
                Ok(Box::new(InsertTemplateM {
                    block: META_TEMPLATE_BLOCK,
                    ensure: ensure_meta_template_block,
                    name: "BOQPUF_INSERTTEMPLATE",
                    message: "Specify insertion point for the PUF room meta template",
                }))
            }),
        CommandSpec::new("boqpuf.insertdoortemplate", "Insert Door Template...", run_insertdoortemplate)
            .menu(&["Tools", "PUF Panel BOQ", "Insert Door Template..."])
            .alias(&["boqdoortemplate"])
            .params(DOOR_TEMPLATE_PARAMS)
            .interactive(|_| {
                Ok(Box::new(InsertTemplateM {
                    block: DOOR_TEMPLATE_BLOCK,
                    ensure: ensure_door_template_block,
                    name: "BOQPUF_INSERTDOORTEMPLATE",
                    message: "Specify insertion point for the PUF door template",
                }))
            }),
        CommandSpec::new("boqpuf.insertflashingtemplate", "Insert Flashing Template...", run_insertflashingtemplate)
            .menu(&["Tools", "PUF Panel BOQ", "Insert Flashing Template..."])
            .alias(&["boqflashtemplate"])
            .params(FLASHING_TEMPLATE_PARAMS)
            .interactive(|_| {
                Ok(Box::new(InsertTemplateM {
                    block: FLASHING_TEMPLATE_BLOCK,
                    ensure: ensure_flashing_template_block,
                    name: "BOQPUF_INSERTFLASHINGTEMPLATE",
                    message: "Specify insertion point for the PUF extra flashing template",
                }))
            }),
    ]
}

/// The job to build: `job` as given, or `room` wrapped as a 1-room job with `density` (default
/// 40). Exactly one of `job`/`room` is required. Each room's own JSON may carry `fromDrawing`
/// (see `PARAMS`); those are resolved against the session's current drawing before parsing.
fn parse_job(s: &Session, p: &Value) -> Result<JobSpec> {
    match (p.get("job"), p.get("room")) {
        (Some(j), _) => {
            let mut j = j.clone();
            if let Some(rooms) = j.get_mut("rooms").and_then(Value::as_array_mut) {
                for r in rooms.iter_mut() {
                    *r = resolve_from_drawing(s, r)?;
                }
            }
            serde_json::from_value(j).map_err(|e| bad("boqpuf", format!("`job`: {e}")))
        }
        (None, Some(r)) => {
            let r = resolve_from_drawing(s, r)?;
            let room: RoomSpec = serde_json::from_value(r).map_err(|e| bad("boqpuf", format!("`room`: {e}")))?;
            let density = p.get("density").and_then(Value::as_f64).filter(|d| d.is_finite() && *d > 0.0).unwrap_or(40.0);
            Ok(JobSpec { job_no: String::new(), density, rooms: vec![room] })
        }
        (None, None) => Err(bad("boqpuf", "either `job` or `room` is required")),
    }
}

/// `fromDrawing.{boundary|boundaryLines, meta?, doors?, doorTol?, scale?, lineTolerance?,
/// edgeOverrides?, vertexOverrides?}`. Exactly one of `boundary` (a closed-LWPOLYLINE handle) or
/// `boundaryLines` (an array of LINE handles chained into a closed loop) must give the room's
/// geometry -- `boundaryLines` is for a real customer drawing whose walls are individual,
/// unconnected lines rather than one closed polyline (see `from_drawing`'s own doc comment).
fn parse_drawing_room_params(cmd: &str, v: &Value) -> Result<DrawingRoomParams> {
    let boundary_lines = match v.get("boundaryLines") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(
            a.iter()
                .map(|x| handle_value(x).ok_or_else(|| bad(cmd, "`fromDrawing.boundaryLines` must be an array of handles")))
                .collect::<Result<Vec<_>>>()?,
        ),
        Some(v) => return Err(bad(cmd, format!("`fromDrawing.boundaryLines` must be an array of handles, got {v}"))),
    };
    let boundary = match (handle_param(v, "boundary"), &boundary_lines) {
        (Some(h), _) => h,
        (None, Some(lines)) => *lines.first().ok_or_else(|| bad(cmd, "`fromDrawing.boundaryLines` must not be empty"))?,
        (None, None) => {
            return Err(bad(cmd, "either `fromDrawing.boundary` (handle) or `fromDrawing.boundaryLines` (array of handles) is required"));
        }
    };
    let line_tolerance = v.get("lineTolerance").and_then(Value::as_f64).filter(|f| f.is_finite() && *f >= 0.0);
    let meta = handle_param(v, "meta");
    let spec_table = handle_param(v, "specTable");
    let doors = match v.get("doors") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(
            a.iter()
                .map(|x| handle_value(x).ok_or_else(|| bad(cmd, "`fromDrawing.doors` must be an array of handles")))
                .collect::<Result<Vec<_>>>()?,
        ),
        Some(v) => return Err(bad(cmd, format!("`fromDrawing.doors` must be an array of handles, got {v}"))),
    };
    let door_tol = v.get("doorTol").and_then(Value::as_f64).filter(|f| f.is_finite() && *f > 0.0);
    let flashing = match v.get("flashing") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(
            a.iter()
                .map(|x| handle_value(x).ok_or_else(|| bad(cmd, "`fromDrawing.flashing` must be an array of handles")))
                .collect::<Result<Vec<_>>>()?,
        ),
        Some(v) => return Err(bad(cmd, format!("`fromDrawing.flashing` must be an array of handles, got {v}"))),
    };
    let partitions = match v.get("partitions") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(
            a.iter()
                .map(|x| handle_value(x).ok_or_else(|| bad(cmd, "`fromDrawing.partitions` must be an array of handles")))
                .collect::<Result<Vec<_>>>()?,
        ),
        Some(v) => return Err(bad(cmd, format!("`fromDrawing.partitions` must be an array of handles, got {v}"))),
    };
    let scale = v.get("scale").and_then(Value::as_f64).filter(|f| f.is_finite() && *f > 0.0);
    let edge_overrides = match v.get("edgeOverrides") {
        None | Some(Value::Null) => None,
        Some(ov) => Some(serde_json::from_value(ov.clone()).map_err(|e| bad(cmd, format!("`fromDrawing.edgeOverrides`: {e}")))?),
    };
    let vertex_overrides = match v.get("vertexOverrides") {
        None | Some(Value::Null) => None,
        Some(ov) => Some(serde_json::from_value(ov.clone()).map_err(|e| bad(cmd, format!("`fromDrawing.vertexOverrides`: {e}")))?),
    };
    let shared_sides = v.get("sharedSides").and_then(Value::as_str).map(str::to_string);
    let butt_joint_sides = v.get("buttJointSides").and_then(Value::as_str).map(str::to_string);
    Ok(DrawingRoomParams {
        boundary,
        boundary_lines,
        line_tolerance,
        meta,
        spec_table,
        doors,
        flashing,
        partitions,
        door_tol,
        scale,
        shared_sides,
        butt_joint_sides,
        edge_overrides,
        vertex_overrides,
    })
}

/// If `room` has a `fromDrawing` key, build the base room from the current drawing and let every
/// other key in `room` override a field of it (merged shallowly, top-level only — the same shape
/// `RoomSpec` itself is); otherwise `room` is returned unchanged.
fn resolve_from_drawing(s: &Session, room: &Value) -> Result<Value> {
    let Some(fd) = room.get("fromDrawing") else { return Ok(room.clone()) };
    let params = parse_drawing_room_params("boqpuf", fd)?;
    let doc = s.doc()?;
    let base = room_from_drawing(doc, &params).map_err(|e| bad("boqpuf", e.to_string()))?;
    let mut base_v = serde_json::to_value(&base).map_err(|e| bad("boqpuf", e.to_string()))?;
    if let (Value::Object(base_m), Value::Object(over_m)) = (&mut base_v, room) {
        for (k, v) in over_m {
            if k != "fromDrawing" {
                base_m.insert(k.clone(), v.clone());
            }
        }
    }
    Ok(base_v)
}

/// A room given only its `outline` needs `walls` compiled first; a room that already states
/// `walls` (or has neither) is left untouched.
fn with_compiled_walls(mut room: RoomSpec) -> Result<RoomSpec> {
    if room.walls.is_empty()
        && let Some(outline) = &room.outline
    {
        let compiled = compile_walls(outline).map_err(|e| bad("boqpuf", format!("room {:?}: {e}", room.name)))?;
        room.walls = compiled;
    }
    Ok(room)
}

/// One printed row, flattened to the columns the shop's own sheet prints.
fn row_cells(r: &crate::boq::BoqRow) -> Vec<String> {
    let mm = |v: Option<f64>| v.map(|v| format!("{v:.0}")).unwrap_or_default();
    let qty = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_default();
    vec![
        r.desc.clone(),
        mm(r.panel_w),
        mm(r.panel_l),
        mm(r.blank_w),
        mm(r.blank_l),
        qty(r.panel_qty),
        qty(r.ppgi_qty),
        qty(r.ply_qty),
        format!("{:.0}", r.thk),
        r.act_production.clone(),
        format!("{:.2}", r.area_sqmt),
        format!("{:.1}", r.chem_weight),
        r.skin.clone().unwrap_or_default(),
    ]
}

const COLUMNS: &[&str] = &[
    "Description",
    "Panel W",
    "Panel L",
    "Blank W",
    "Blank L",
    "Sheet Panel",
    "PPGI 0.4MM",
    "PLY 12MM",
    "Thk",
    "Act. Production",
    "Area (sqmt)",
    "Chem Wt (kg)",
    "Skin",
];

/// Insert one table per block, stacked downward from `at` by that table's own row count.
fn insert_tables(s: &mut Session, at: Vec2, blocks: &[BoqBlock]) -> Result<Vec<String>> {
    let style: cadcraft_doc::TableStyle = s
        .doc()
        .ok()
        .map(|d| {
            let cur = d.header.str("CTABLESTYLE", "Standard");
            d.table_styles.iter().find(|t| t.name.eq_ignore_ascii_case(&cur)).or(d.table_styles.first()).cloned().unwrap_or_default()
        })
        .unwrap_or_default();
    let row_h = style.text_height * 5.0 / 3.0 + 2.0 * style.margin;
    let mut handles = Vec::with_capacity(blocks.len());
    let mut y_offset = 0.0_f64;
    for block in blocks {
        let cells: Vec<Vec<String>> = block
            .rows
            .iter()
            .map(row_cells)
            .chain(std::iter::once(vec![
                format!("TOTAL — {}", block.title),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                block.totals.panel_qty.to_string(),
                block.totals.ppgi_qty.to_string(),
                block.totals.ply_qty.to_string(),
                String::new(),
                format!("{:.2}", block.totals.area_sqmt),
                format!("{:.1}", block.totals.chem_weight),
                String::new(),
            ]))
            .collect();
        let rows = cells.len();
        let here = Vec2::new(at.x, at.y - y_offset);
        let t = make_table(
            &style,
            here,
            rows,
            COLUMNS.len(),
            None,
            None,
            Some(block.spec.as_str()),
            Some(COLUMNS.iter().map(|c| c.to_string()).collect()),
            &cells,
        );
        let h = s.add_entity(EntityKind::Table(t))?;
        handles.push(h.hex());
        // title + header + data rows + the totals row just appended, plus one row of air.
        y_offset += row_h * (rows as f64 + 2.0 + 1.4) + 5.0;
    }
    Ok(handles)
}

/// All blocks' rows as one CSV (one `room` column distinguishes the blocks).
fn write_csv(cmd: &str, path: &str, blocks: &[BoqBlock]) -> Result<()> {
    let mut out = String::from("room,desc,panelW,panelL,blankW,blankL,panelQty,ppgiQty,plyQty,thk,actProduction,areaSqmt,chemWeightKg,skin\n");
    let field = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    for block in blocks {
        for r in &block.rows {
            let mm = |v: Option<f64>| v.map(|v| v.to_string()).unwrap_or_default();
            let qty = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_default();
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                field(&block.title),
                field(&r.desc),
                mm(r.panel_w),
                mm(r.panel_l),
                mm(r.blank_w),
                mm(r.blank_l),
                qty(r.panel_qty),
                qty(r.ppgi_qty),
                qty(r.ply_qty),
                r.thk,
                field(&r.act_production),
                r.area_sqmt,
                r.chem_weight,
                field(r.skin.as_deref().unwrap_or(""))
            ));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::atomic_write::write_atomic(std::path::Path::new(path), out.as_bytes()).map_err(|e| bad(cmd, format!("{path}: {e}")))
    }
    #[cfg(target_arch = "wasm32")]
    {
        deliver_to_browser(cmd, path, "text/csv", out.as_bytes())
    }
}

/// All blocks' rows as one .xlsx workbook, same shop columns as [`insert_tables`]'s printed
/// table (`COLUMNS`/`row_cells`) plus a leading `Room` column distinguishing the blocks. Native:
/// a file at `path`; web: a browser download named after `path`, via [`deliver_to_browser`].
fn write_xlsx(cmd: &str, path: &str, blocks: &[BoqBlock]) -> Result<()> {
    let mut headers: Vec<&str> = vec!["Room"];
    headers.extend_from_slice(COLUMNS);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for block in blocks {
        for r in &block.rows {
            let mut row = vec![block.title.clone()];
            row.extend(row_cells(r));
            rows.push(row);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::xlsx_export::write_table(path, &headers, &rows).map_err(|e| bad(cmd, e))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let bytes = crate::xlsx_export::table_bytes(&headers, &rows).map_err(|e| bad(cmd, e))?;
        deliver_to_browser(cmd, path, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", &bytes)
    }
}

/// On the web build (no filesystem), hand `bytes` to the host's installed browser-download hook
/// ([`crate::cmd::file::deliver`]) under the file name part of `path`, with the right MIME type.
#[cfg(target_arch = "wasm32")]
fn deliver_to_browser(cmd: &str, path: &str, mime: &str, bytes: &[u8]) -> Result<()> {
    let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(path);
    let deliver = crate::cmd::file::deliver().ok_or_else(|| bad(cmd, "export is not available in this build"))?;
    deliver(name, mime, bytes).map_err(|e| bad(cmd, format!("{name}: {e}")))
}

/// `categories` (an array of `"wall"`/`"ceiling"`/`"floor"`/`"door"` strings, any case) if given,
/// else `None` (meaning "no filter", the unchanged previous behaviour).
fn parse_categories(p: &Value) -> Result<Option<Vec<BoqCategory>>> {
    let Some(v) = p.get("categories") else { return Ok(None) };
    if v.is_null() {
        return Ok(None);
    }
    let Some(arr) = v.as_array() else { return Err(bad("boqpuf", format!("`categories` must be an array of strings, got {v}"))) };
    arr.iter()
        .map(|c| {
            let Some(s) = c.as_str() else { return Err(bad("boqpuf", format!("`categories` must be an array of strings, got {c}"))) };
            match s.to_ascii_lowercase().as_str() {
                "wall" => Ok(BoqCategory::Wall),
                "ceiling" | "roof" => Ok(BoqCategory::Ceiling),
                "floor" => Ok(BoqCategory::Floor),
                "door" => Ok(BoqCategory::Door),
                other => Err(bad("boqpuf", format!("`categories`: unknown category {other:?} (expected wall, ceiling, floor or door)"))),
            }
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

/// `None` returns `blocks` unchanged (every row, matching every caller from before this filter
/// existed); `Some(list)` drops every row whose [`BoqCategory`] isn't in `list` from every block
/// and recomputes that block's totals from what's left — a block left with zero rows is still
/// returned (empty table, zero totals) rather than removed, so the caller always sees one entry
/// per room/group it asked for, not a silently shorter list.
fn filter_categories(blocks: Vec<BoqBlock>, categories: Option<&[BoqCategory]>) -> Vec<BoqBlock> {
    let Some(categories) = categories else { return blocks };
    blocks
        .into_iter()
        .map(|b| {
            let rows: Vec<_> = b.rows.into_iter().filter(|r| categories.contains(&r.category)).collect();
            let totals = totals_of(&rows);
            BoqBlock { rows, totals, ..b }
        })
        .collect()
}

fn run_boqpuf(s: &mut Session, p: &Value) -> Result<Value> {
    let mut job = parse_job(s, p)?;
    job.rooms = job.rooms.into_iter().map(with_compiled_walls).collect::<Result<_>>()?;

    let blocks = build_job(&job).map_err(|e| bad("boqpuf", e))?;
    let categories = parse_categories(p)?;
    let blocks = filter_categories(blocks, categories.as_deref());
    let flashing: Vec<RoomFlashing> =
        job.rooms.iter().map(room_flashing).collect::<std::result::Result<_, String>>().map_err(|e| bad("boqpuf", e))?;

    let table_handles = match point_param(p, "at") {
        Some(at) => Some(insert_tables(s, at, &blocks)?),
        None => None,
    };

    let csv_path = match str_param(p, "exportCsv") {
        Some(path) => {
            write_csv("boqpuf", path, &blocks)?;
            Some(path.to_string())
        }
        None => None,
    };

    let xlsx_path = match str_param(p, "exportXlsx") {
        Some(path) => {
            write_xlsx("boqpuf", path, &blocks)?;
            Some(path.to_string())
        }
        None => None,
    };

    let panel_total: u32 = blocks.iter().map(|b| b.totals.panel_qty).sum();
    let chem_total: f64 = blocks.iter().map(|b| b.totals.chem_weight).sum();
    Ok(json!({
        "blocks": blocks,
        "flashing": flashing,
        "tableHandles": table_handles,
        "csvPath": csv_path,
        "xlsxPath": xlsx_path,
        "message": format!("{} room(s): {panel_total} sheet panels, {chem_total:.1} kg PUF chemical.", blocks.len()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_doc::EntityKind;
    use serde_json::json;

    /// A minimal rectangular freezer-shaped room, no doors — enough to exercise floor, ceiling,
    /// wall and corner rows without needing the full HI-15191 fixture (`crate::boq::verify`
    /// already regresses the real numbers against a production sheet).
    fn room_json() -> serde_json::Value {
        json!({
            "name": "Test Room",
            "ext": {"w": 3050.0, "l": 4575.0, "h": 2590.0},
            "wallTh": 120.0,
            "ceilTh": 120.0,
            "module": 1180.0,
            "cornerLeg": 300.0,
            "minPanelWidth": 150.0,
            "maxSplitPieces": 2,
            "outline": {"points": [[0.0, 0.0], [3050.0, 0.0], [3050.0, 4575.0], [0.0, 4575.0]]},
        })
    }

    #[test]
    fn room_only_builds_blocks_without_touching_the_drawing() {
        let mut s = Session::new();
        let r = s.execute("boqpuf", &json!({ "room": room_json() })).unwrap();
        let blocks = r["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0]["totals"]["panelQty"].as_u64().unwrap() > 0, "{r}");
        assert_eq!(r["flashing"].as_array().unwrap().len(), 1);
        assert!(r["tableHandles"].is_null());
        assert!(r["csvPath"].is_null());
    }

    /// A freestanding "Piller Panel" partition inside the room (ported verbatim from
    /// Palen-Suite's own `core/boq.ts`/`core/types.ts`): a 2-point straight partition produces
    /// one "Partition Wall (Outer)"/"(Inner)" row pair, never touches the floor/ceiling/corner
    /// counts, and two identical partitions (same length+thickness) group into one row with
    /// `panelQty: 2`, not two separate rows.
    #[test]
    fn a_pillar_partition_adds_its_own_panel_pair_without_touching_the_outline() {
        let mut s = Session::new();
        let mut room = room_json();
        room["partitions"] = json!([
            {"points": [[1000.0, 1000.0], [1000.0, 2000.0]], "thickness": 80.0},
            {"points": [[2000.0, 1000.0], [2000.0, 2000.0]], "thickness": 80.0},
        ]);
        let baseline = s.execute("boqpuf", &json!({ "room": room_json() })).unwrap();
        let r = s.execute("boqpuf", &json!({ "room": room })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        let partition_rows: Vec<_> = rows.iter().filter(|row| row["desc"].as_str().unwrap_or_default().starts_with("Partition Wall")).collect();
        assert_eq!(partition_rows.len(), 2, "one Outer + one Inner row for the grouped pair: {rows:?}");
        let outer = partition_rows.iter().find(|row| row["desc"] == "Partition Wall (Outer)").expect("outer row");
        assert_eq!(outer["panelQty"], json!(2), "both identical partitions must group into one row with qty 2");
        assert_eq!(outer["panelW"], json!(1000.0), "panel width is the partition's own straight-line length");
        assert_eq!(outer["thk"], json!(80.0), "partition thickness is its own, not the room's wallTh");

        // Never touches the room's own outline-derived rows (floor/ceiling/corner counts).
        let non_partition_totals = |rr: &Value| -> Vec<Value> {
            rr["blocks"][0]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| !row["desc"].as_str().unwrap_or_default().starts_with("Partition Wall"))
                .cloned()
                .collect()
        };
        assert_eq!(non_partition_totals(&baseline), non_partition_totals(&r), "a partition must never change the room's own wall/floor/ceiling rows");
    }

    /// A partition with a zero/negative thickness, or two coincident points (zero length), is
    /// "still being placed/typed" in the estimator's own UI (same escape the real Palen-Suite
    /// engine documents) -- silently skipped, not a hard error and not a phantom panel row.
    #[test]
    fn a_partition_still_being_typed_contributes_no_row() {
        let mut s = Session::new();
        let mut room = room_json();
        room["partitions"] = json!([
            {"points": [[1000.0, 1000.0], [1000.0, 2000.0]], "thickness": 0.0},
            {"points": [[1000.0, 1000.0], [1000.0, 1000.0]], "thickness": 80.0},
        ]);
        let r = s.execute("boqpuf", &json!({ "room": room })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        assert!(!rows.iter().any(|row| row["desc"].as_str().unwrap_or_default().starts_with("Partition Wall")), "{rows:?}");
    }

    /// No `categories` at all (the field omitted) must behave exactly as before this filter
    /// existed — every row, same totals as a plain `{"room": ...}` call.
    #[test]
    fn omitting_categories_shows_every_row_unchanged() {
        let mut s = Session::new();
        let baseline = s.execute("boqpuf", &json!({ "room": room_json() })).unwrap();
        let filtered = s.execute("boqpuf", &json!({ "room": room_json(), "categories": null })).unwrap();
        assert_eq!(baseline["blocks"], filtered["blocks"], "a null/omitted categories must change nothing");
    }

    /// `categories: ["wall"]` on a room with wall + floor + ceiling rows (no door in this
    /// fixture) keeps only the wall-system rows (outer/inner/corner panels) and drops floor and
    /// ceiling/roof rows, with totals recomputed from just what's left (strictly less than the
    /// unfiltered totals, since floor/ceiling/corner panels are real quantity this room has).
    #[test]
    fn categories_wall_only_drops_floor_and_ceiling_rows() {
        let mut s = Session::new();
        let baseline = s.execute("boqpuf", &json!({ "room": room_json() })).unwrap();
        let r = s.execute("boqpuf", &json!({ "room": room_json(), "categories": ["wall"] })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        assert!(!rows.is_empty(), "a wall-having room must still print wall rows");
        for row in rows {
            let desc = row["desc"].as_str().unwrap_or_default();
            assert!(desc.contains("Wall") || desc.contains("Corner"), "a wall-only filter must never include a non-wall row: {row:?}");
        }
        let baseline_qty = baseline["blocks"][0]["totals"]["panelQty"].as_u64().unwrap();
        let filtered_qty = r["blocks"][0]["totals"]["panelQty"].as_u64().unwrap();
        assert!(filtered_qty > 0 && filtered_qty < baseline_qty, "filtered={filtered_qty} baseline={baseline_qty}");
    }

    /// `categories: ["floor"]` keeps only the floor row(s) and nothing else — proves the filter
    /// isn't just "wall minus something", it genuinely isolates one system at a time.
    #[test]
    fn categories_floor_only_keeps_just_the_floor_row() {
        let mut s = Session::new();
        let r = s.execute("boqpuf", &json!({ "room": room_json(), "categories": ["floor"] })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0]["desc"].as_str().unwrap_or_default().to_lowercase().contains("floor"), "{rows:?}");
    }

    /// An empty `categories` array is a valid, deliberate "show nothing" (the dialog itself warns
    /// the user about this state rather than refusing it) — every block still comes back, just
    /// with zero rows and zero totals, not an error.
    #[test]
    fn empty_categories_array_means_every_row_is_hidden_not_an_error() {
        let mut s = Session::new();
        let r = s.execute("boqpuf", &json!({ "room": room_json(), "categories": [] })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        assert!(rows.is_empty(), "{rows:?}");
        assert_eq!(r["blocks"][0]["totals"]["panelQty"], json!(0));
    }

    /// An unrecognized category string is a clear `bad params` error, not a silent no-op or a
    /// panic — the same contract every other malformed-enum-ish param in this command has.
    #[test]
    fn unknown_category_value_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        let err = s.execute("boqpuf", &json!({ "room": room_json(), "categories": ["ceiling", "attic"] })).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("attic"), "{msg}");
    }

    /// `boundaryLines` reconstructs a room's boundary from individual LINE entities (no closed
    /// LWPOLYLINE at all) — the real customer-drawing shape confirmed on `HK-272-(A3-S2).dwg`
    /// (its walls are 138 unconnected lines, not one joined polyline). Proves the whole chain:
    /// JSON parsing of `boundaryLines`, `room_from_drawing`'s line-tracing path, and a real BOQ
    /// with real wall panel rows coming out the other end — not just that parsing succeeds.
    #[test]
    fn from_drawing_boundary_lines_reads_a_room_with_no_polyline_at_all() {
        use cadcraft_doc::{Insert, Line};

        let mut s = Session::new();
        let rect = [(0.0, 0.0), (3050.0, 0.0), (3050.0, 4575.0), (0.0, 4575.0)];
        let line_handles: Vec<Value> = (0..4)
            .map(|i| {
                let a = rect[i];
                let b = rect[(i + 1) % 4];
                let h = s.add_entity(EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) })).unwrap();
                json!(h.hex())
            })
            .collect();
        let meta = s
            .add_entity(EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    door_attrib("NAME", "Freezer Room"),
                    door_attrib("H", "2590"),
                    door_attrib("WALLTH", "120"),
                    door_attrib("CEILTH", "120"),
                    door_attrib("MODULE", "1180"),
                    door_attrib("CORNERLEG", "300"),
                    door_attrib("MINPANELWIDTH", "150"),
                    door_attrib("MAXSPLITPIECES", "2"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();

        let r = s.execute("boqpuf", &json!({ "room": { "fromDrawing": { "boundaryLines": line_handles, "meta": meta.hex() } } })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        assert!(!rows.is_empty(), "expected real wall/corner/ceiling/floor rows, got none: {r}");
        let total_qty: i64 = rows.iter().filter_map(|row| row.get("panelQty").and_then(Value::as_i64)).sum();
        assert!(total_qty > 0, "{r}");
    }

    /// The single most complete integration proof: a room with NO polyline at all (plain `Line`
    /// entities, this file's own real customer-drawing shape), `SHAREDSIDES` on its own `meta`
    /// block (no `edgeOverrides` JSON at all), and an un-attributed "DOOR 60"-named door found by
    /// auto-detect (no explicit `doors` list) -- every "draw it yourself, select it, get a
    /// correct BOQ" feature this engine shipped, combined in one real `boqpuf` call, not just
    /// exercised in isolation by each step's own narrower test.
    #[test]
    fn line_soup_plus_sharedsides_plus_auto_detected_named_door_all_combine_correctly() {
        use cadcraft_doc::{Block, EntityStore, Insert, Line};

        let mut s = Session::new();
        let doc = s.doc_mut().expect("a fresh session has a drawing");

        let mut block = Block::new("DOOR 60");
        let mut store = EntityStore::new();
        store.push(Entity::new(doc.new_handle(), EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(900.0, 0.0, 0.0) })));
        block.entities = store;
        doc.blocks.insert("DOOR 60".to_string(), std::sync::Arc::new(block));

        let rect = [(0.0, 0.0), (3050.0, 0.0), (3050.0, 4575.0), (0.0, 4575.0)];
        let line_handles: Vec<Value> = (0..4)
            .map(|i| {
                let a = rect[i];
                let b = rect[(i + 1) % 4];
                let h = doc.new_handle();
                doc.model.push(Entity::new(h, EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) })));
                json!(h.hex())
            })
            .collect();

        let meta_h = doc.new_handle();
        doc.model.push(Entity::new(
            meta_h,
            EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    door_attrib("NAME", "Combined Room"),
                    door_attrib("H", "2590"),
                    door_attrib("WALLTH", "120"),
                    door_attrib("CEILTH", "120"),
                    door_attrib("MODULE", "1180"),
                    door_attrib("CORNERLEG", "300"),
                    door_attrib("MINPANELWIDTH", "150"),
                    door_attrib("MAXSPLITPIECES", "2"),
                    door_attrib("SHAREDSIDES", "W"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }),
        ));

        let door_h = doc.new_handle();
        let mut door = Entity::new(
            door_h,
            EntityKind::Insert(Insert {
                block: "DOOR 60".into(),
                insert: Vec3::new(1500.0, 0.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }),
        );
        if let EntityKind::Insert(ins) = &mut door.kind {
            ins.insert = Vec3::new(1500.0, 0.0, 0.0);
        }
        doc.model.push(door);

        let r = s.execute("boqpuf", &json!({ "room": { "fromDrawing": { "boundaryLines": line_handles, "meta": meta_h.hex() } } })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        let wall_qty: i64 =
            rows.iter().filter(|row| row.get("category") == Some(&json!("wall"))).filter_map(|row| row.get("panelQty").and_then(Value::as_i64)).sum();
        let door_rows = rows.iter().filter(|row| row.get("category") == Some(&json!("door"))).count();
        let floor_rows = rows.iter().filter(|row| row.get("category") == Some(&json!("floor"))).count();
        let ceiling_rows = rows.iter().filter(|row| row.get("category") == Some(&json!("ceiling"))).count();
        assert!(door_rows > 0, "the un-attributed DOOR 60 block must be auto-detected: {rows:?}");
        assert!(floor_rows > 0, "a floor system must still be built: {rows:?}");
        assert!(ceiling_rows > 0, "a ceiling system must still be built: {rows:?}");
        // 3 own walls (west dropped via SHAREDSIDES), same style check as the dedicated
        // SHAREDSIDES tests: a standalone 4-wall room of this exact size needs more wall panels
        // than this 3-wall one does.
        let standalone_line_handles = line_handles_clone(&rect, &mut s);
        let standalone_meta = meta_without_sharedsides(&mut s);
        let standalone = s
            .execute("boqpuf", &json!({ "room": { "fromDrawing": { "boundaryLines": standalone_line_handles, "meta": standalone_meta } } }))
            .unwrap();
        let standalone_rows = standalone["blocks"][0]["rows"].as_array().unwrap();
        let standalone_wall_qty: i64 = standalone_rows
            .iter()
            .filter(|row| row.get("category") == Some(&json!("wall")))
            .filter_map(|row| row.get("panelQty").and_then(Value::as_i64))
            .sum();
        assert!(wall_qty < standalone_wall_qty, "shared wall must need fewer wall panels: shared={wall_qty} standalone={standalone_wall_qty}");
    }

    /// Helper for `line_soup_plus_sharedsides_plus_auto_detected_named_door_all_combine_correctly`:
    /// the same rectangle's 4 lines, freshly added (a `Session` can't reuse handles across runs).
    fn line_handles_clone(rect: &[(f64, f64); 4], s: &mut Session) -> Vec<Value> {
        (0..4)
            .map(|i| {
                let a = rect[i];
                let b = rect[(i + 1) % 4];
                let h = s.add_entity(EntityKind::Line(cadcraft_doc::Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) })).unwrap();
                json!(h.hex())
            })
            .collect()
    }

    /// Helper: the same meta block but with no `SHAREDSIDES` at all (standalone 4-wall room).
    fn meta_without_sharedsides(s: &mut Session) -> String {
        let h = s
            .add_entity(EntityKind::Insert(cadcraft_doc::Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    door_attrib("NAME", "Standalone Room"),
                    door_attrib("H", "2590"),
                    door_attrib("WALLTH", "120"),
                    door_attrib("CEILTH", "120"),
                    door_attrib("MODULE", "1180"),
                    door_attrib("CORNERLEG", "300"),
                    door_attrib("MINPANELWIDTH", "150"),
                    door_attrib("MAXSPLITPIECES", "2"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();
        h.hex()
    }

    /// A selection of lines that doesn't actually close into one loop is a clear
    /// `bad params` error naming the real cause, never a silently wrong/partial BOQ.
    #[test]
    fn from_drawing_boundary_lines_that_dont_close_is_a_clear_error() {
        use cadcraft_doc::Line;

        let mut s = Session::new();
        // Only 3 of the 4 sides of a rectangle, with no wraparound back to the start -- a
        // genuinely open run (not a smaller closed shape like a triangle).
        let rect = [(0.0, 0.0), (3050.0, 0.0), (3050.0, 4575.0), (0.0, 4575.0)];
        let line_handles: Vec<Value> = (0..3)
            .map(|i| {
                let a = rect[i];
                let b = rect[i + 1];
                let h = s.add_entity(EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) })).unwrap();
                json!(h.hex())
            })
            .collect();

        let err = s.execute("boqpuf", &json!({ "room": { "fromDrawing": { "boundaryLines": line_handles } } })).unwrap_err();
        let msg = err.to_string();
        assert!(msg.to_lowercase().contains("close") || msg.to_lowercase().contains("boundarylines"), "{msg}");
    }

    /// `categories` must also filter a door's own rows out when not asked for, and keep only
    /// them when it is — exercised through the real `fromDrawing` path (unlike `room_json()`,
    /// which has no door) so this covers the door system genuinely, not a hand-typed stand-in.
    #[test]
    fn categories_door_only_keeps_just_the_door_rows() {
        use cadcraft_doc::{Insert, LwPolyline};
        use cadcraft_geom::{PolyVertex, Vec2, Vec3};

        let mut s = Session::new();
        let boundary = s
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
        let meta = s
            .add_entity(EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    door_attrib("NAME", "Freezer Room"),
                    door_attrib("H", "2590"),
                    door_attrib("WALLTH", "120"),
                    door_attrib("CEILTH", "120"),
                    door_attrib("MODULE", "1180"),
                    door_attrib("CORNERLEG", "300"),
                    door_attrib("MINPANELWIDTH", "150"),
                    door_attrib("MAXSPLITPIECES", "2"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();
        let door = s
            .add_entity(EntityKind::Insert(Insert {
                block: "PUF_DOOR".into(),
                insert: Vec3::new(2600.0, 0.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![door_attrib("CLEARW", "860"), door_attrib("CLEARH", "1980"), door_attrib("MODULEW", "1180")],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();

        let r = s
            .execute(
                "boqpuf",
                &json!({
                    "room": {"fromDrawing": {"boundary": boundary.hex(), "meta": meta.hex(), "doors": [door.hex()]}},
                    "categories": ["door"],
                }),
            )
            .expect("boqpuf with fromDrawing and a door category filter");
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        assert!(!rows.is_empty(), "the room genuinely has a door, so a door-only filter must still print its rows");
        for row in rows {
            assert_eq!(row["category"], json!("door"), "a door-only filter must never include a wall/floor/ceiling row: {row:?}");
        }
    }

    #[test]
    fn export_xlsx_writes_a_real_workbook_alongside_csv() {
        let mut s = Session::new();
        let dir = std::env::temp_dir().join(format!("cadcraft-boqpuf-xlsx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let csv_path = dir.join("boqpuf.csv");
        let xlsx_path = dir.join("boqpuf.xlsx");
        let r = s
            .execute(
                "boqpuf",
                &json!({
                    "room": room_json(),
                    "exportCsv": csv_path.to_str().unwrap(),
                    "exportXlsx": xlsx_path.to_str().unwrap(),
                }),
            )
            .unwrap();
        assert_eq!(r["csvPath"], json!(csv_path.to_str().unwrap()));
        assert_eq!(r["xlsxPath"], json!(xlsx_path.to_str().unwrap()));
        assert!(!std::fs::read(&csv_path).unwrap().is_empty());
        let xlsx_bytes = std::fs::read(&xlsx_path).unwrap();
        assert_eq!(&xlsx_bytes[0..4], b"PK\x03\x04", "a real zip-backed xlsx file");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn floor_and_ceiling_skin_overrides_land_on_their_own_rows_not_the_wall_default() {
        let mut s = Session::new();
        let mut room = room_json();
        room["skin"] = json!({"outer": {"material": "PPGI", "thickness": 0.4}, "inner": {"material": "PPGI", "thickness": 0.4}});
        room["floor"] = json!({"skin": {"outer": {"material": "SS", "thickness": 0.6}, "inner": {"material": "SS", "thickness": 0.6}}});
        room["ceiling"] = json!({"skin": {"outer": {"material": "AL. CHQ", "thickness": 0.8}, "inner": {"material": "AL. CHQ", "thickness": 0.8}}});
        let r = s.execute("boqpuf", &json!({ "room": room })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        let floor_row = rows.iter().find(|row| row["desc"].as_str().unwrap_or_default().to_lowercase().contains("floor")).expect("a floor row");
        assert_eq!(floor_row["skin"], json!("SS 0.6"), "{rows:?}");
        let ceil_row = rows
            .iter()
            .find(|row| {
                let d = row["desc"].as_str().unwrap_or_default().to_lowercase();
                d.contains("roof") || d.contains("ceil")
            })
            .expect("a ceiling/roof row");
        assert_eq!(ceil_row["skin"], json!("AL. CHQ 0.8"), "{rows:?}");
        // A wall row keeps the room's own default, untouched by the floor/ceiling overrides.
        let wall_row = rows.iter().find(|row| row["desc"].as_str().unwrap_or_default().contains("Wall")).expect("a wall row");
        assert_eq!(wall_row["skin"], json!("PPGI 0.4"), "{rows:?}");
    }

    #[test]
    fn floor_skin_falls_back_to_the_room_default_when_unset() {
        let mut s = Session::new();
        let r = s.execute("boqpuf", &json!({ "room": room_json() })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        let floor_row = rows.iter().find(|row| row["desc"].as_str().unwrap_or_default().to_lowercase().contains("floor")).expect("a floor row");
        // No room-level skin either, so it falls all the way back to the PPGI 0.4 shop default —
        // never blank, which was the whole point of adding the field.
        assert_eq!(floor_row["skin"], json!("PPGI 0.4"), "{rows:?}");
    }

    #[test]
    fn job_of_two_rooms_builds_two_blocks() {
        let mut s = Session::new();
        let job = json!({"jobNo": "T-1", "density": 40.0, "rooms": [room_json(), room_json()]});
        let r = s.execute("boqpuf", &json!({ "job": job })).unwrap();
        assert_eq!(r["blocks"].as_array().unwrap().len(), 2);
        assert_eq!(r["flashing"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn at_inserts_one_table_per_room_into_the_drawing() {
        let mut s = Session::new();
        let r = s.execute("boqpuf", &json!({ "room": room_json(), "at": [0.0, 0.0] })).unwrap();
        let handles = r["tableHandles"].as_array().unwrap();
        assert_eq!(handles.len(), 1);
        let doc = s.doc().unwrap();
        let h = cadcraft_doc::Handle::parse_hex(handles[0].as_str().unwrap()).unwrap();
        assert!(matches!(doc.entity(h).unwrap().kind, EntityKind::Table(_)));
    }

    #[test]
    fn export_csv_writes_a_header_and_one_row_per_panel_line() {
        let mut s = Session::new();
        let dir = std::env::temp_dir().join(format!("cadcraft-boqpuf-csv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("boqpuf.csv").to_string_lossy().into_owned();

        let r = s.execute("boqpuf", &json!({ "room": room_json(), "exportCsv": path })).unwrap();
        assert_eq!(r["csvPath"], json!(path));
        let text = std::fs::read_to_string(&path).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("room,desc,panelW,panelL,blankW,blankL,panelQty,ppgiQty,plyQty,thk,actProduction,areaSqmt,chemWeightKg,skin"));
        assert!(lines.count() > 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `actProduction` is never computed by this engine — it is a shop-floor manual tracking
    /// note with no BOQ rule behind it (confirmed against `Palen-Suite`, which has no such
    /// column either), so every row's own field is always empty, regardless of room/door/floor
    /// content.
    #[test]
    fn act_production_is_always_blank_never_computed() {
        let mut s = Session::new();
        let r = s.execute("boqpuf", &json!({ "room": room_json() })).unwrap();
        let rows = r["blocks"][0]["rows"].as_array().unwrap();
        assert!(!rows.is_empty());
        for row in rows {
            assert_eq!(row["actProduction"], json!(""), "{row:?}");
        }
    }

    #[test]
    fn missing_job_and_room_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        assert!(s.execute("boqpuf", &json!({})).is_err());
    }

    #[test]
    fn a_broken_room_outline_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        let mut room = room_json();
        // A triangle (3 points) with a non-square corner and no `cut`/`through` override —
        // `compile_walls` must refuse it, not panic.
        room["outline"] = json!({"points": [[0.0, 0.0], [1000.0, 0.0], [500.0, 866.0]]});
        assert!(s.execute("boqpuf", &json!({ "room": room })).is_err());
    }

    fn door_attrib(tag: &str, value: &str) -> cadcraft_doc::Attrib {
        use cadcraft_doc::{Attrib, AttribModes, AttribProps, Text};
        Attrib {
            tag: tag.into(),
            text: Text {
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
            props: AttribProps::default(),
            multiline: None,
            modes: AttribModes::default(),
        }
    }

    /// End-to-end: a closed boundary LWPOLYLINE, a `meta` INSERT with the room's numbers and a
    /// door INSERT with `CLEARW`, all added to the session's drawing directly (same entity shapes
    /// `cadcraft_engine::boq::from_drawing`'s own unit tests use), then BOQPUF called with
    /// `fromDrawing` through the real command (`s.execute`) instead of hand-typed outline/door
    /// JSON — proves the command-layer wiring, not just the bare `room_from_drawing` function.
    #[test]
    fn from_drawing_reads_a_real_drawing_through_the_boqpuf_command() {
        use cadcraft_doc::{Insert, LwPolyline};
        use cadcraft_geom::{PolyVertex, Vec2, Vec3};

        let mut s = Session::new();
        let boundary = s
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
        let meta = s
            .add_entity(EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    door_attrib("NAME", "Freezer Room"),
                    door_attrib("H", "2590"),
                    door_attrib("WALLTH", "120"),
                    door_attrib("CEILTH", "120"),
                    door_attrib("MODULE", "1180"),
                    door_attrib("CORNERLEG", "300"),
                    door_attrib("MINPANELWIDTH", "150"),
                    door_attrib("MAXSPLITPIECES", "2"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();
        let door = s
            .add_entity(EntityKind::Insert(Insert {
                block: "PUF_DOOR".into(),
                insert: Vec3::new(2600.0, 0.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![door_attrib("CLEARW", "860"), door_attrib("CLEARH", "1980"), door_attrib("MODULEW", "1180")],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();

        let r = s
            .execute(
                "boqpuf",
                &json!({
                    "room": {"fromDrawing": {"boundary": boundary.hex(), "meta": meta.hex(), "doors": [door.hex()]}},
                }),
            )
            .expect("boqpuf with fromDrawing");
        let blocks = r["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0]["spec"].as_str().unwrap().contains("3050"), "{r}");
        assert!(blocks[0]["totals"]["panelQty"].as_u64().unwrap() > 0, "{r}");
    }

    /// `fromDrawing` plus an explicit override (`maxSplitPieces`) on top: the override wins.
    #[test]
    fn from_drawing_overrides_merge_on_top_of_the_read_room() {
        use cadcraft_doc::{Insert, LwPolyline};
        use cadcraft_geom::{PolyVertex, Vec2, Vec3};

        let mut s = Session::new();
        let boundary = s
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
        let meta = s
            .add_entity(EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    door_attrib("NAME", "Freezer Room"),
                    door_attrib("H", "2590"),
                    door_attrib("WALLTH", "120"),
                    door_attrib("CEILTH", "120"),
                    door_attrib("MODULE", "1180"),
                    door_attrib("CORNERLEG", "300"),
                    door_attrib("MINPANELWIDTH", "150"),
                    door_attrib("MAXSPLITPIECES", "2"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }))
            .unwrap();

        let r = s
            .execute(
                "boqpuf",
                &json!({
                    "room": {"fromDrawing": {"boundary": boundary.hex(), "meta": meta.hex()}, "boqGroup": "OVERRIDDEN"},
                }),
            )
            .expect("boqpuf with fromDrawing + override");
        assert!(r["blocks"].as_array().unwrap()[0]["totals"]["panelQty"].as_u64().unwrap() > 0, "{r}");
    }

    // -------- boqpuf.inserttemplate --------

    /// JSON round trip: `{"at": [x, y]}` defines the block (first use) and inserts one reference
    /// whose every ATTRIB already carries the exact shop-default value, matching
    /// `crate::boq::default_meta_attribs()` field for field — not a hand-typed value, not blank.
    #[test]
    fn inserttemplate_json_round_trip_prefills_every_default() {
        let mut s = Session::new();
        let r = s.execute("boqpuf.inserttemplate", &json!({"at": [1000.0, 2000.0]})).expect("inserttemplate");
        assert_eq!(r["block"], json!(META_TEMPLATE_BLOCK));
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        let doc = s.doc().unwrap();
        let EntityKind::Insert(ins) = &doc.entity(h).unwrap().kind else { panic!("not an INSERT") };
        assert_eq!(ins.block, META_TEMPLATE_BLOCK);
        assert_eq!(ins.attribs.len(), 10, "{:?}", ins.attribs);
        for (tag, default) in default_meta_attribs() {
            let a = ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap_or_else(|| panic!("missing {tag}"));
            assert_eq!(a.text.value, default, "tag {tag}");
        }
    }

    /// DXF reopen: the inserted instance's 10 ATTRIB tags/values survive a write+read round trip
    /// through the real file format, not just the in-memory `Session`.
    #[test]
    fn inserttemplate_survives_a_dxf_reopen_with_every_attrib_intact() {
        let mut s = Session::new();
        let r = s.execute("boqpuf.inserttemplate", &json!({"at": [500.0, 500.0]})).expect("inserttemplate");
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();

        let text = cadcraft_io::write_dxf(s.doc().unwrap());
        let reopened = cadcraft_io::read_dxf(text.as_bytes()).expect("read dxf");

        let EntityKind::Insert(ins) = &reopened.entity(h).expect("the instance survives reopen").kind else { panic!("not an INSERT after reopen") };
        assert_eq!(ins.attribs.len(), 10, "{:?}", ins.attribs);
        for (tag, default) in default_meta_attribs() {
            let a = ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap_or_else(|| panic!("missing {tag} after reopen"));
            assert_eq!(a.text.value, default, "tag {tag} after reopen");
        }
        assert!(reopened.block(META_TEMPLATE_BLOCK).is_some(), "the block definition survives reopen too");
    }

    /// A second call reuses the existing block definition instead of defining it twice — placing
    /// several rooms' templates never bloats the drawing with duplicate `BOQPUF_META` definitions.
    #[test]
    fn inserttemplate_reuses_the_same_definition_on_repeated_calls() {
        let mut s = Session::new();
        s.execute("boqpuf.inserttemplate", &json!({"at": [0.0, 0.0]})).expect("first insert");
        let defs_after_first = s.doc().unwrap().blocks.keys().filter(|k| k.eq_ignore_ascii_case(META_TEMPLATE_BLOCK)).count();
        s.execute("boqpuf.inserttemplate", &json!({"at": [5000.0, 0.0]})).expect("second insert");
        let defs_after_second = s.doc().unwrap().blocks.keys().filter(|k| k.eq_ignore_ascii_case(META_TEMPLATE_BLOCK)).count();
        assert_eq!(defs_after_first, 1);
        assert_eq!(defs_after_second, 1, "still exactly one definition, not duplicated");
        let inserts = s.doc().unwrap().model.iter().filter(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block == META_TEMPLATE_BLOCK)).count();
        assert_eq!(inserts, 2, "but two real instances were placed");
    }

    /// `attribs` overrides one field on top of the shop defaults (e.g. a drafter who already
    /// knows this room's real name/height), same mechanism as the plain `insert` command's own
    /// `attribs` parameter.
    #[test]
    fn inserttemplate_attribs_override_one_field_on_top_of_the_defaults() {
        let mut s = Session::new();
        let r = s
            .execute("boqpuf.inserttemplate", &json!({"at": [0.0, 0.0], "attribs": {"NAME": "Freezer Room", "H": "3000"}}))
            .expect("inserttemplate with override");
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        let doc = s.doc().unwrap();
        let EntityKind::Insert(ins) = &doc.entity(h).unwrap().kind else { panic!("not an INSERT") };
        let value = |tag: &str| ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap().text.value.clone();
        assert_eq!(value("NAME"), "Freezer Room");
        assert_eq!(value("H"), "3000");
        // Every other tag keeps its shop default, unaffected by the two overrides.
        assert_eq!(value("WALLTH"), "120");
        assert_eq!(value("MODULE"), "1180");
    }

    /// Interactive one-click placement: the same command reachable from the menu/toolbar places
    /// the template at the clicked point without any attribute prompts (every value is already
    /// the block's own ATTDEF default).
    #[test]
    fn inserttemplate_interactive_single_click_placement() {
        let mut s = Session::new();
        let mut m = InsertTemplateM {
            block: META_TEMPLATE_BLOCK,
            ensure: ensure_meta_template_block,
            name: "BOQPUF_INSERTTEMPLATE",
            message: "Specify insertion point for the PUF room meta template",
        };
        assert_eq!(m.prompt(&s).message, "Specify insertion point for the PUF room meta template");
        let step = m.input(&mut s, Input::Point(Vec2::new(250.0, 750.0))).expect("click");
        assert!(matches!(step, Step::Done));
        let doc = s.doc().unwrap();
        let ins = doc
            .model
            .iter()
            .find_map(|e| match &e.kind {
                EntityKind::Insert(i) if i.block == META_TEMPLATE_BLOCK => Some(i),
                _ => None,
            })
            .expect("no template instance was placed");
        assert_eq!((ins.insert.x, ins.insert.y), (250.0, 750.0));
        assert_eq!(ins.attribs.len(), 10);
    }

    /// Hostile/edge-case refusal: a missing `at` is a bad-params error, not a panic, and leaves
    /// the drawing untouched (no stray block definition from a half-finished attempt).
    #[test]
    fn inserttemplate_without_at_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        assert!(s.execute("boqpuf.inserttemplate", &json!({})).is_err());
        assert!(s.doc().unwrap().block(META_TEMPLATE_BLOCK).is_none(), "nothing defined on a refused call");
    }

    /// Hostile/edge-case refusal: a non-numeric point, or a NaN coordinate, is also refused, not
    /// a panic — `point_req` already filters non-finite points before this command ever runs.
    #[test]
    fn inserttemplate_with_a_bad_at_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        assert!(s.execute("boqpuf.inserttemplate", &json!({"at": "not a point"})).is_err());
        assert!(s.execute("boqpuf.inserttemplate", &json!({"at": [f64::NAN, 0.0]})).is_err());
    }

    // -------- boqpuf.insertdoortemplate --------

    /// JSON round trip: `{"at": [x, y]}` defines the block (first use) and inserts one reference
    /// whose every ATTRIB already carries the exact shop-default value, matching
    /// `crate::boq::default_door_attribs()` field for field — not a hand-typed value, not blank.
    #[test]
    fn insertdoortemplate_json_round_trip_prefills_every_default() {
        let mut s = Session::new();
        let r = s.execute("boqpuf.insertdoortemplate", &json!({"at": [1000.0, 2000.0]})).expect("insertdoortemplate");
        assert_eq!(r["block"], json!(DOOR_TEMPLATE_BLOCK));
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        let doc = s.doc().unwrap();
        let EntityKind::Insert(ins) = &doc.entity(h).unwrap().kind else { panic!("not an INSERT") };
        assert_eq!(ins.block, DOOR_TEMPLATE_BLOCK);
        assert_eq!(ins.attribs.len(), 14, "{:?}", ins.attribs);
        for (tag, default) in default_door_attribs() {
            let a = ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap_or_else(|| panic!("missing {tag}"));
            assert_eq!(a.text.value, default, "tag {tag}");
        }
        // The 3 required tags carry the documented shop-standard numbers, not blanks.
        let value = |tag: &str| ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap().text.value.clone();
        assert_eq!(value("CLEARW"), "900");
        assert_eq!(value("CLEARH"), "2100");
        assert_eq!(value("MODULEW"), "1180");
        assert_eq!(value("SWING"), "IN");
    }

    /// DXF reopen: the inserted instance's 14 ATTRIB tags/values survive a write+read round trip
    /// through the real file format, not just the in-memory `Session`.
    #[test]
    fn insertdoortemplate_survives_a_dxf_reopen_with_every_attrib_intact() {
        let mut s = Session::new();
        let r = s.execute("boqpuf.insertdoortemplate", &json!({"at": [500.0, 500.0]})).expect("insertdoortemplate");
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();

        let text = cadcraft_io::write_dxf(s.doc().unwrap());
        let reopened = cadcraft_io::read_dxf(text.as_bytes()).expect("read dxf");

        let EntityKind::Insert(ins) = &reopened.entity(h).expect("the instance survives reopen").kind else { panic!("not an INSERT after reopen") };
        assert_eq!(ins.attribs.len(), 14, "{:?}", ins.attribs);
        for (tag, default) in default_door_attribs() {
            let a = ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap_or_else(|| panic!("missing {tag} after reopen"));
            assert_eq!(a.text.value, default, "tag {tag} after reopen");
        }
        assert!(reopened.block(DOOR_TEMPLATE_BLOCK).is_some(), "the block definition survives reopen too");
    }

    /// A second call reuses the existing block definition instead of defining it twice — placing
    /// several doors' templates never bloats the drawing with duplicate `BOQPUF_DOOR` definitions.
    #[test]
    fn insertdoortemplate_reuses_the_same_definition_on_repeated_calls() {
        let mut s = Session::new();
        s.execute("boqpuf.insertdoortemplate", &json!({"at": [0.0, 0.0]})).expect("first insert");
        let defs_after_first = s.doc().unwrap().blocks.keys().filter(|k| k.eq_ignore_ascii_case(DOOR_TEMPLATE_BLOCK)).count();
        s.execute("boqpuf.insertdoortemplate", &json!({"at": [5000.0, 0.0]})).expect("second insert");
        let defs_after_second = s.doc().unwrap().blocks.keys().filter(|k| k.eq_ignore_ascii_case(DOOR_TEMPLATE_BLOCK)).count();
        assert_eq!(defs_after_first, 1);
        assert_eq!(defs_after_second, 1, "still exactly one definition, not duplicated");
        let inserts = s.doc().unwrap().model.iter().filter(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block == DOOR_TEMPLATE_BLOCK)).count();
        assert_eq!(inserts, 2, "but two real instances were placed");
    }

    /// Both the meta and door templates coexist in the same drawing as two independent block
    /// definitions — inserting one never defines or touches the other's block.
    #[test]
    fn meta_and_door_templates_coexist_as_independent_block_definitions() {
        let mut s = Session::new();
        s.execute("boqpuf.inserttemplate", &json!({"at": [0.0, 0.0]})).expect("meta insert");
        s.execute("boqpuf.insertdoortemplate", &json!({"at": [5000.0, 0.0]})).expect("door insert");
        let doc = s.doc().unwrap();
        assert!(doc.block(META_TEMPLATE_BLOCK).is_some());
        assert!(doc.block(DOOR_TEMPLATE_BLOCK).is_some());
        assert_ne!(META_TEMPLATE_BLOCK, DOOR_TEMPLATE_BLOCK);
    }

    /// `attribs` overrides a real door's actual size on top of the shop defaults — a drafter who
    /// already knows this particular door's real opening, same mechanism as the plain `insert`
    /// command's own `attribs` parameter.
    #[test]
    fn insertdoortemplate_attribs_override_one_field_on_top_of_the_defaults() {
        let mut s = Session::new();
        let r = s
            .execute("boqpuf.insertdoortemplate", &json!({"at": [0.0, 0.0], "attribs": {"CLEARW": "1200", "HAND": "LHS"}}))
            .expect("insertdoortemplate with override");
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        let doc = s.doc().unwrap();
        let EntityKind::Insert(ins) = &doc.entity(h).unwrap().kind else { panic!("not an INSERT") };
        let value = |tag: &str| ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap().text.value.clone();
        assert_eq!(value("CLEARW"), "1200");
        assert_eq!(value("HAND"), "LHS");
        // Every other tag keeps its shop default, unaffected by the two overrides.
        assert_eq!(value("CLEARH"), "2100");
        assert_eq!(value("MODULEW"), "1180");
        assert_eq!(value("SWING"), "IN");
    }

    /// Interactive one-click placement: the same command reachable from the menu/toolbar places
    /// the door template at the clicked point without any attribute prompts.
    #[test]
    fn insertdoortemplate_interactive_single_click_placement() {
        let mut s = Session::new();
        let mut m = InsertTemplateM {
            block: DOOR_TEMPLATE_BLOCK,
            ensure: ensure_door_template_block,
            name: "BOQPUF_INSERTDOORTEMPLATE",
            message: "Specify insertion point for the PUF door template",
        };
        assert_eq!(m.prompt(&s).message, "Specify insertion point for the PUF door template");
        let step = m.input(&mut s, Input::Point(Vec2::new(250.0, 750.0))).expect("click");
        assert!(matches!(step, Step::Done));
        let doc = s.doc().unwrap();
        let ins = doc
            .model
            .iter()
            .find_map(|e| match &e.kind {
                EntityKind::Insert(i) if i.block == DOOR_TEMPLATE_BLOCK => Some(i),
                _ => None,
            })
            .expect("no door template instance was placed");
        assert_eq!((ins.insert.x, ins.insert.y), (250.0, 750.0));
        assert_eq!(ins.attribs.len(), 14);
    }

    /// Hostile/edge-case refusal: a missing `at` is a bad-params error, not a panic, and leaves
    /// the drawing untouched (no stray block definition from a half-finished attempt).
    #[test]
    fn insertdoortemplate_without_at_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        assert!(s.execute("boqpuf.insertdoortemplate", &json!({})).is_err());
        assert!(s.doc().unwrap().block(DOOR_TEMPLATE_BLOCK).is_none(), "nothing defined on a refused call");
    }

    /// Hostile/edge-case refusal: a non-numeric point, or a NaN coordinate, is also refused, not
    /// a panic — `point_req` already filters non-finite points before this command ever runs.
    #[test]
    fn insertdoortemplate_with_a_bad_at_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        assert!(s.execute("boqpuf.insertdoortemplate", &json!({"at": "not a point"})).is_err());
        assert!(s.execute("boqpuf.insertdoortemplate", &json!({"at": [f64::NAN, 0.0]})).is_err());
    }

    // -------- boqpuf.insertflashingtemplate --------

    /// JSON round trip: `{"at": [x, y]}` defines the block (first use) and inserts one reference
    /// whose every ATTRIB already carries the exact shop-default value, matching
    /// `crate::boq::default_flashing_attribs()` field for field — not a hand-typed value, not
    /// blank. LENGTH is deliberately "0" (job-specific, see that function's own doc comment).
    #[test]
    fn insertflashingtemplate_json_round_trip_prefills_every_default() {
        let mut s = Session::new();
        let r = s.execute("boqpuf.insertflashingtemplate", &json!({"at": [1000.0, 2000.0]})).expect("insertflashingtemplate");
        assert_eq!(r["block"], json!(FLASHING_TEMPLATE_BLOCK));
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        let doc = s.doc().unwrap();
        let EntityKind::Insert(ins) = &doc.entity(h).unwrap().kind else { panic!("not an INSERT") };
        assert_eq!(ins.block, FLASHING_TEMPLATE_BLOCK);
        assert_eq!(ins.attribs.len(), 5, "{:?}", ins.attribs);
        for (tag, default) in default_flashing_attribs() {
            let a = ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap_or_else(|| panic!("missing {tag}"));
            assert_eq!(a.text.value, default, "tag {tag}");
        }
        let length = ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case("LENGTH")).unwrap();
        assert_eq!(length.text.value, "0", "LENGTH is job-specific, never a guessed real default");
    }

    /// DXF reopen: the inserted instance's 5 ATTRIB tags/values survive a write+read round trip
    /// through the real file format, not just the in-memory `Session`.
    #[test]
    fn insertflashingtemplate_survives_a_dxf_reopen_with_every_attrib_intact() {
        let mut s = Session::new();
        let r = s.execute("boqpuf.insertflashingtemplate", &json!({"at": [500.0, 500.0]})).expect("insertflashingtemplate");
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();

        let text = cadcraft_io::write_dxf(s.doc().unwrap());
        let reopened = cadcraft_io::read_dxf(text.as_bytes()).expect("read dxf");

        let EntityKind::Insert(ins) = &reopened.entity(h).expect("the instance survives reopen").kind else { panic!("not an INSERT after reopen") };
        assert_eq!(ins.attribs.len(), 5, "{:?}", ins.attribs);
        for (tag, default) in default_flashing_attribs() {
            let a = ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap_or_else(|| panic!("missing {tag} after reopen"));
            assert_eq!(a.text.value, default, "tag {tag} after reopen");
        }
        assert!(reopened.block(FLASHING_TEMPLATE_BLOCK).is_some(), "the block definition survives reopen too");
    }

    /// A second call reuses the existing block definition instead of defining it twice.
    #[test]
    fn insertflashingtemplate_reuses_the_same_definition_on_repeated_calls() {
        let mut s = Session::new();
        s.execute("boqpuf.insertflashingtemplate", &json!({"at": [0.0, 0.0]})).expect("first insert");
        let defs_after_first = s.doc().unwrap().blocks.keys().filter(|k| k.eq_ignore_ascii_case(FLASHING_TEMPLATE_BLOCK)).count();
        s.execute("boqpuf.insertflashingtemplate", &json!({"at": [5000.0, 0.0]})).expect("second insert");
        let defs_after_second = s.doc().unwrap().blocks.keys().filter(|k| k.eq_ignore_ascii_case(FLASHING_TEMPLATE_BLOCK)).count();
        assert_eq!(defs_after_first, 1);
        assert_eq!(defs_after_second, 1, "still exactly one definition, not duplicated");
        let inserts =
            s.doc().unwrap().model.iter().filter(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block == FLASHING_TEMPLATE_BLOCK)).count();
        assert_eq!(inserts, 2, "but two real instances were placed");
    }

    /// `attribs` overrides one field on top of the shop defaults — in particular LENGTH, which
    /// an estimator must fill in with the real measured run before the block means anything.
    #[test]
    fn insertflashingtemplate_attribs_override_one_field_on_top_of_the_defaults() {
        let mut s = Session::new();
        let r = s
            .execute("boqpuf.insertflashingtemplate", &json!({"at": [0.0, 0.0], "attribs": {"LENGTH": "12500", "TYPE": "Gutter Flashing"}}))
            .expect("insertflashingtemplate with override");
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        let doc = s.doc().unwrap();
        let EntityKind::Insert(ins) = &doc.entity(h).unwrap().kind else { panic!("not an INSERT") };
        let value = |tag: &str| ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).unwrap().text.value.clone();
        assert_eq!(value("LENGTH"), "12500");
        assert_eq!(value("TYPE"), "Gutter Flashing");
        // Every other tag keeps its shop default, unaffected by the two overrides.
        assert_eq!(value("MATERIAL"), "PPGI");
        assert_eq!(value("WIDTH"), "80");
    }

    /// Interactive one-click placement, mirrors `insertdoortemplate_interactive_single_click_placement`
    /// — same generalized `InsertTemplateM` machine, just constructed with the flashing block/ensure.
    #[test]
    fn insertflashingtemplate_interactive_single_click_placement() {
        let mut s = Session::new();
        let mut m = InsertTemplateM {
            block: FLASHING_TEMPLATE_BLOCK,
            ensure: ensure_flashing_template_block,
            name: "BOQPUF_INSERTFLASHINGTEMPLATE",
            message: "Specify insertion point for the PUF extra flashing template",
        };
        assert_eq!(m.prompt(&s).message, "Specify insertion point for the PUF extra flashing template");
        let step = m.input(&mut s, Input::Point(Vec2::new(250.0, 750.0))).expect("click");
        assert!(matches!(step, Step::Done));
        let doc = s.doc().unwrap();
        let ins = doc
            .model
            .iter()
            .find_map(|e| match &e.kind {
                EntityKind::Insert(i) if i.block == FLASHING_TEMPLATE_BLOCK => Some(i),
                _ => None,
            })
            .expect("no flashing template instance was placed");
        assert_eq!((ins.insert.x, ins.insert.y), (250.0, 750.0));
        assert_eq!(ins.attribs.len(), 5);
    }

    /// Hostile/edge-case refusal: a missing `at` is a bad-params error, not a panic, and leaves
    /// the drawing untouched (no stray block definition from a half-finished attempt).
    #[test]
    fn insertflashingtemplate_without_at_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        assert!(s.execute("boqpuf.insertflashingtemplate", &json!({})).is_err());
        assert!(s.doc().unwrap().block(FLASHING_TEMPLATE_BLOCK).is_none(), "nothing defined on a refused call");
    }

    /// Hostile/edge-case refusal: a non-numeric point, or a NaN coordinate, is also refused, not
    /// a panic.
    #[test]
    fn insertflashingtemplate_with_a_bad_at_is_a_bad_params_error_not_a_panic() {
        let mut s = Session::new();
        assert!(s.execute("boqpuf.insertflashingtemplate", &json!({"at": "not a point"})).is_err());
        assert!(s.execute("boqpuf.insertflashingtemplate", &json!({"at": [f64::NAN, 0.0]})).is_err());
    }

    /// Full round-trip, shaped like the real `HK-272-(A3-S2).dwg` customer file at job scale: 3
    /// rooms in a row (Freezer standalone, Chiller and F&V each sharing their west wall with the
    /// room before them), none of them drawn with a closed LWPOLYLINE -- each room is just 4
    /// individual LINE entities, exactly this file's own real convention -- plus one unattributed
    /// "DOOR 60"-named block per room, also this file's own real convention (zero ATTRIBs at
    /// all). One combined `boqpuf` job call across all 3 rooms at once (the real dialog's own
    /// multi-room selection shape) must produce: 3 separate blocks (not merged, not dropped),
    /// Freezer's own wall system bigger than Chiller's/F&V's (4 own walls vs. 3, the shared wall
    /// marked via `edgeOverrides`), and a real door row in every room (the unattributed block
    /// recognised, not silently skipped). Every earlier step's test proves its own piece in
    /// isolation; this is the one test that proves the whole pipeline together at the scale the
    /// user's real job actually needs.
    #[test]
    fn full_three_room_job_from_line_soup_with_shared_walls_and_named_doors() {
        use cadcraft_doc::{Block, EntityStore, Insert, Line};

        let mut s = Session::new();
        let doc = s.doc_mut().expect("a fresh session has a drawing");

        // One shared "DOOR 60" block definition (a 900mm line is its only geometry, so
        // entity_bounds has something real to read), reused by all 3 rooms' door instances --
        // mirrors how one block definition backs every placed instance in a real drawing.
        let mut block = Block::new("DOOR 60");
        let mut store = EntityStore::new();
        store.push(Entity::new(doc.new_handle(), EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(900.0, 0.0, 0.0) })));
        block.entities = store;
        doc.blocks.insert("DOOR 60".to_string(), std::sync::Arc::new(block));

        let meta_attribs = |name: &str| {
            vec![
                door_attrib("NAME", name),
                door_attrib("H", "2590"),
                door_attrib("WALLTH", "120"),
                door_attrib("CEILTH", "120"),
                door_attrib("MODULE", "1180"),
                door_attrib("CORNERLEG", "300"),
                door_attrib("MINPANELWIDTH", "150"),
                door_attrib("MAXSPLITPIECES", "2"),
            ]
        };
        let insert_attribs = |name: &str, attribs: Vec<cadcraft_doc::Attrib>| {
            EntityKind::Insert(Insert {
                block: name.into(),
                insert: Vec3::ZERO,
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs,
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            })
        };

        // Each room is `[x0, x0+3050] x [0, 4575]`, laid side by side: Freezer [0,3050], Chiller
        // [3050,6100], F&V [6100,9150] -- edges built bottom/right/top/left so edge 3 (west) is
        // always the wall shared with the room to its own left (edges 1/3 of consecutive rooms
        // sit at the same x, same shape every room always builds in `line_trace`'s own test
        // helper rect(), just offset).
        let mut room_json = |x0: f64, name: &str| -> Value {
            let corners = [(x0, 0.0), (x0 + 3050.0, 0.0), (x0 + 3050.0, 4575.0), (x0, 4575.0)];
            let line_handles: Vec<Value> = (0..4)
                .map(|i| {
                    let a = corners[i];
                    let b = corners[(i + 1) % 4];
                    let h = doc.new_handle();
                    doc.model.push(Entity::new(h, EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) })));
                    json!(h.hex())
                })
                .collect();
            let meta_h = doc.new_handle();
            doc.model.push(Entity::new(meta_h, insert_attribs("PUF_ROOM", meta_attribs(name))));
            let door_h = doc.new_handle();
            let mut door = Entity::new(door_h, insert_attribs("DOOR 60", vec![]));
            if let EntityKind::Insert(ins) = &mut door.kind {
                ins.insert = Vec3::new(x0 + 1500.0, 0.0, 0.0); // centred on the room's own south wall
            }
            doc.model.push(door);
            json!({"boundaryLines": line_handles, "meta": meta_h.hex()})
        };

        let freezer = room_json(0.0, "Freezer Room");
        let mut chiller = room_json(3050.0, "Chiller Room");
        chiller["edgeOverrides"] = json!({"3": {"shared": true}}); // west wall shared with Freezer
        let mut fv = room_json(6100.0, "F&V Room");
        fv["edgeOverrides"] = json!({"3": {"shared": true}}); // west wall shared with Chiller

        let job = json!({"job": {"jobNo": "TEST-MULTIROOM", "density": 40.0, "rooms": [
            {"fromDrawing": freezer}, {"fromDrawing": chiller}, {"fromDrawing": fv},
        ]}});
        let r = s.execute("boqpuf", &job).expect("the whole 3-room job builds without error");

        let blocks = r["blocks"].as_array().expect("blocks array");
        assert_eq!(blocks.len(), 3, "one block per room, not merged or dropped: {blocks:?}");

        let wall_qty = |b: &Value| -> i64 {
            b["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row.get("category").map(|c| c == &json!("wall")).unwrap_or(true))
                .filter_map(|row| row.get("panelQty").and_then(Value::as_i64))
                .sum()
        };
        let door_rows =
            |b: &Value| -> usize { b["rows"].as_array().unwrap().iter().filter(|row| row.get("category") == Some(&json!("door"))).count() };

        let freezer_block = blocks.iter().find(|b| b["title"].as_str().unwrap_or_default().contains("Freezer")).expect("freezer block");
        let chiller_block = blocks.iter().find(|b| b["title"].as_str().unwrap_or_default().contains("Chiller")).expect("chiller block");
        let fv_block = blocks.iter().find(|b| b["title"].as_str().unwrap_or_default().contains("F&V")).expect("f&v block");

        let (fq, cq, vq) = (wall_qty(freezer_block), wall_qty(chiller_block), wall_qty(fv_block));
        assert!(fq > cq, "Freezer (4 own walls) must need more wall/corner panels than Chiller (3 own walls): freezer={fq} chiller={cq}");
        assert!(fq > vq, "Freezer (4 own walls) must need more wall/corner panels than F&V (3 own walls): freezer={fq} fv={vq}");

        for (name, block) in [("Freezer", freezer_block), ("Chiller", chiller_block), ("F&V", fv_block)] {
            assert!(door_rows(block) > 0, "{name}'s un-attributed \"DOOR 60\" block must still be read as a real door: {block:?}");
        }
    }
}
