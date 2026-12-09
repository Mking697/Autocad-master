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

use super::table::make_table;
use super::{CommandSpec, bad, point_param, str_param};
use crate::boq::{BoqBlock, JobSpec, RoomFlashing, RoomSpec, build_job, compile_walls, room_flashing};
use crate::{Result, Session};

/// BOQPUF's JSON parameters.
pub(super) const PARAMS: &str = "{job?: JobSpec, room?: RoomSpec (either one; `room` is wrapped as a \
    1-room job), density?: number (default 40, PUF chemical density kg/m3; ignored when `job` \
    already states it), at?: [x,y] (insert one printed table per room, stacked downward), \
    exportCsv?: path} → \
    {blocks: [{title, spec, rows: [...], totals}], flashing: [{room, rows, totalRmtr}], \
    tableHandles?: [handle], csvPath?, message}";

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("boqpuf", "PUF Panel BOQ...", run_boqpuf).menu(&["Tools", "PUF Panel BOQ..."]).params(PARAMS)]
}

/// The job to build: `job` as given, or `room` wrapped as a 1-room job with `density` (default
/// 40). Exactly one of `job`/`room` is required.
fn parse_job(p: &Value) -> Result<JobSpec> {
    match (p.get("job"), p.get("room")) {
        (Some(j), _) => serde_json::from_value(j.clone()).map_err(|e| bad("boqpuf", format!("`job`: {e}"))),
        (None, Some(r)) => {
            let room: RoomSpec = serde_json::from_value(r.clone()).map_err(|e| bad("boqpuf", format!("`room`: {e}")))?;
            let density = p.get("density").and_then(Value::as_f64).filter(|d| d.is_finite() && *d > 0.0).unwrap_or(40.0);
            Ok(JobSpec { job_no: String::new(), density, rooms: vec![room] })
        }
        (None, None) => Err(bad("boqpuf", "either `job` or `room` is required")),
    }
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
        let _ = out;
        Err(bad(cmd, "exportCsv is not available on the web; there is no file system"))
    }
}

fn run_boqpuf(s: &mut Session, p: &Value) -> Result<Value> {
    let mut job = parse_job(p)?;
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

    let panel_total: u32 = blocks.iter().map(|b| b.totals.panel_qty).sum();
    let chem_total: f64 = blocks.iter().map(|b| b.totals.chem_weight).sum();
    Ok(json!({
        "blocks": blocks,
        "flashing": flashing,
        "tableHandles": table_handles,
        "csvPath": csv_path,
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
}
