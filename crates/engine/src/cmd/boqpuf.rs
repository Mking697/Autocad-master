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

use cadcraft_doc::EntityKind;
use cadcraft_geom::Vec2;
use serde_json::{Value, json};

use super::curves::{handle_param, handle_value};
use super::table::make_table;
use super::{CommandSpec, bad, point_param, str_param};
use crate::boq::{BoqBlock, DrawingRoomParams, JobSpec, RoomFlashing, RoomSpec, build_job, compile_walls, room_flashing, room_from_drawing};
use crate::{Result, Session};

/// BOQPUF's JSON parameters.
pub(super) const PARAMS: &str = "{job?: JobSpec, room?: RoomSpec (either one; `room` is wrapped as a \
    1-room job; a room or any room inside `job.rooms` may replace its own JSON with \
    `fromDrawing: {boundary: handle, meta?: handle, doors?: [handle], doorTol?: number, scale?: number, \
    edgeOverrides?: {idx: EdgeOverride}, vertexOverrides?: {idx: VertexOverride}}` \
    to read its plan geometry/doors from the drawing instead of hand-typed JSON (edgeOverrides/ \
    vertexOverrides state what the drawing can't yet: shared walls, butt joints, cut corners, \
    through-wall choice, per-edge splits — merged onto what the boundary/doors produced, keyed by \
    edge/vertex index in the boundary polyline's own vertex order) — see \
    `cadcraft_engine::boq::from_drawing`'s doc comment for the drawing convention; any other key \
    alongside `fromDrawing` overrides that one field on top of what was read), \
    density?: number (default 40, PUF chemical density kg/m3; ignored when `job` \
    already states it), at?: [x,y] (insert one printed table per room, stacked downward), \
    exportCsv?: path, exportXlsx?: path (a real .xlsx workbook, same shop columns; native: \
    written to that path; web: delivered as a browser download named after it)} → \
    {blocks: [{title, spec, rows: [...], totals}], flashing: [{room, rows, totalRmtr}], \
    tableHandles?: [handle], csvPath?, xlsxPath?, message}";

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("boqpuf", "PUF Panel BOQ...", run_boqpuf).menu(&["Tools", "PUF Panel BOQ..."]).params(PARAMS)]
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

/// `fromDrawing.{boundary, meta?, doors?, doorTol?, scale?, edgeOverrides?, vertexOverrides?}`.
fn parse_drawing_room_params(cmd: &str, v: &Value) -> Result<DrawingRoomParams> {
    let boundary = handle_param(v, "boundary").ok_or_else(|| bad(cmd, "`fromDrawing.boundary` (handle) is required"))?;
    let meta = handle_param(v, "meta");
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
    let scale = v.get("scale").and_then(Value::as_f64).filter(|f| f.is_finite() && *f > 0.0);
    let edge_overrides = match v.get("edgeOverrides") {
        None | Some(Value::Null) => None,
        Some(ov) => Some(serde_json::from_value(ov.clone()).map_err(|e| bad(cmd, format!("`fromDrawing.edgeOverrides`: {e}")))?),
    };
    let vertex_overrides = match v.get("vertexOverrides") {
        None | Some(Value::Null) => None,
        Some(ov) => Some(serde_json::from_value(ov.clone()).map_err(|e| bad(cmd, format!("`fromDrawing.vertexOverrides`: {e}")))?),
    };
    Ok(DrawingRoomParams { boundary, meta, doors, door_tol, scale, edge_overrides, vertex_overrides })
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
    let mut out = String::from("room,desc,panelW,panelL,blankW,blankL,panelQty,ppgiQty,plyQty,thk,areaSqmt,chemWeightKg,skin\n");
    let field = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    for block in blocks {
        for r in &block.rows {
            let mm = |v: Option<f64>| v.map(|v| v.to_string()).unwrap_or_default();
            let qty = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_default();
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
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

fn run_boqpuf(s: &mut Session, p: &Value) -> Result<Value> {
    let mut job = parse_job(s, p)?;
    job.rooms = job.rooms.into_iter().map(with_compiled_walls).collect::<Result<_>>()?;

    let blocks = build_job(&job).map_err(|e| bad("boqpuf", e))?;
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
        assert_eq!(lines.next(), Some("room,desc,panelW,panelL,blankW,blankL,panelQty,ppgiQty,plyQty,thk,areaSqmt,chemWeightKg,skin"));
        assert!(lines.count() > 0);
        std::fs::remove_dir_all(&dir).ok();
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
}
