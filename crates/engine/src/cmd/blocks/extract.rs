//! DATAEXTRACTION / EATTEXT: block references and their attribute values as rows — counted by
//! block name and values, or one row per reference with its handle, layer, position and
//! rotation — returned, written to a CSV file and/or inserted as a table. Tags match in any case.

use std::collections::BTreeMap;

use cadcraft_doc::{Drawing, EntityKind, Insert, MAX_BLOCK_DEPTH};
use cadcraft_geom::{Mat3, Vec2};
use serde_json::{Value, json};

use crate::cmd::curves::KW;
use crate::cmd::qselect::wildcard;
use crate::cmd::table::make_table;
use crate::cmd::{CommandSpec, bad, bool_or, point_param, str_param, targets};
use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

/// Table size limits (the TABLE command's).
const MAX_TABLE_ROWS: usize = 2000;
const MAX_TABLE_COLS: usize = 200;
/// Attribute columns kept at most.
const MAX_TAGS: usize = 190;
/// Entities visited while descending into nested block references: a hostile file's wide or deep
/// nesting stops here (and is reported as truncated) instead of expanding exponentially.
const MAX_NESTED_WORK: u64 = 200_000;

const PARAMS: &str = "{blocks?: \"A*,B\" (block names, wildcards, default *), tags?: attribute tags to include (wildcards, default *), handles? (default: the block references in model space and every layout), combine?: bool (default true: identical rows once, with a Count column; false: one row per reference with handle, layer, position and rotation), nested?: bool (default true: also extract block references nested inside other block references, attributed to the outer instance they occur in via a Host column when combine is false), file?: path (.csv; .txt is tab-separated), at?: [x,y] (insert a table there), title?: table title} → {columns, rows, file?, table?, nestedTruncated?}";

pub(super) fn dataextraction_spec() -> CommandSpec {
    CommandSpec::new("dataextraction", "Data Extraction...", run)
        .menu(&["Tools", "Data Extraction..."])
        .alias(&["dx"])
        .params(PARAMS)
        .interactive(|_| Ok(Box::new(ExtractM::default())))
}

/// EATTEXT: the older name of the same command.
pub(super) fn eattext_spec() -> CommandSpec {
    CommandSpec::new("eattext", "Data Extraction...", run).params(PARAMS).interactive(|_| Ok(Box::new(ExtractM::default())))
}

/// A cell: a count, a number or text.
#[derive(Clone, Debug, PartialEq)]
enum Cell {
    Count(u64),
    Num(f64),
    Text(String),
}

impl Cell {
    fn json(&self) -> Value {
        match self {
            Cell::Count(n) => json!(n),
            Cell::Num(v) => json!(v),
            Cell::Text(t) => json!(t),
        }
    }
    fn text(&self) -> String {
        match self {
            Cell::Count(n) => n.to_string(),
            Cell::Num(v) => {
                let t = format!("{v:.4}");
                let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
                if t == "-0" { "0".into() } else { t }
            }
            Cell::Text(t) => t.clone(),
        }
    }
}

/// What to extract.
#[derive(Clone, Debug)]
struct Options {
    blocks: String,
    tags: String,
    combine: bool,
    /// Also extract block references nested inside other block references.
    nested: bool,
}

/// One block reference found: block name, handle, layer, position, rotation (degrees), and its
/// attribute values by tag (in capitals), constant ones from the block definition included.
///
/// A reference found nested inside another block reference carries `host`: the handle of the
/// top-level reference it occurs in, so two placements of the same outer block are not confused.
/// Its own `handle` is a `/`-separated chain of the entity handles from the top-level reference
/// down to it (the entities inside a block definition are shared by every placement, so the
/// chain — not the shared entity's own handle — is what makes the occurrence unique).
struct Found {
    block: String,
    handle: String,
    layer: String,
    at: Vec2,
    rotation: f64,
    values: Vec<(String, String)>,
    host: Option<String>,
}

/// A spec of comma-separated wildcards matching `text` (any case).
fn matches(spec: &str, text: &str) -> bool {
    spec.split(',').any(|p| wildcard(p.trim(), text))
}

/// The attribute values of `ins`: its own, then the constant ones of its block.
fn values(d: &cadcraft_doc::Drawing, ins: &Insert) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = ins.attribs.iter().map(|a| (a.tag.to_ascii_uppercase(), a.text.value.clone())).collect();
    if let Some(b) = d.block(&ins.block) {
        for e in b.entities.iter() {
            if let EntityKind::AttDef(a) = &e.kind
                && a.constant
                && !v.iter().any(|(t, _)| t.eq_ignore_ascii_case(&a.tag))
            {
                v.push((a.tag.to_ascii_uppercase(), a.text.value.clone()));
            }
        }
    }
    v
}

/// References nested inside block `block_name`'s definition, `depth` levels down from a
/// top-level reference (handle `host`); `to_world` maps that definition's own local coordinates
/// to world/paper coordinates (composed through every level above). `path` is the handle chain
/// built so far (starting at `host`). Bounded by [`MAX_BLOCK_DEPTH`] and `work` (shared across the
/// whole extraction) so a hostile file's wide or deep nesting stops instead of exploding.
#[allow(clippy::too_many_arguments)]
fn walk_nested(
    d: &Drawing,
    block_name: &str,
    to_world: Mat3,
    host: &str,
    path: &str,
    depth: usize,
    work: &mut u64,
    truncated: &mut bool,
    o: &Options,
    out: &mut Vec<Found>,
) {
    if depth >= MAX_BLOCK_DEPTH {
        *truncated = true;
        return;
    }
    let Some(b) = d.block(block_name).cloned() else { return };
    for e in b.entities.iter() {
        let EntityKind::Insert(ins) = &e.kind else { continue };
        *work = work.saturating_add(1);
        if *work > MAX_NESTED_WORK {
            *truncated = true;
            return;
        }
        let def = d.block(&ins.block);
        let anonymous = ins.block.starts_with('*') || def.is_some_and(|bb| bb.anonymous);
        if anonymous {
            // Array/dynamic-block internals: not reported, and not descended into (as the
            // top-level pass skips them too).
            continue;
        }
        let inner_name = def.map(|bb| bb.name.clone()).unwrap_or_else(|| ins.block.clone());
        let base = def.map(|bb| bb.base.xy()).unwrap_or(Vec2::ZERO);
        let chain = format!("{path}/{}", e.handle.hex());
        if matches(&o.blocks, &inner_name) {
            out.push(Found {
                block: inner_name.clone(),
                handle: chain.clone(),
                layer: e.common.layer.clone(),
                at: to_world.apply(ins.insert.xy()),
                rotation: to_world.then_before(Mat3::rotate(ins.rotation)).rotation().to_degrees(),
                values: values(d, ins),
                host: Some(host.to_string()),
            });
        }
        let local_to_world = to_world.then_before(ins.transform(base));
        walk_nested(d, &inner_name, local_to_world, host, &chain, depth + 1, work, truncated, o, out);
    }
}

/// The block references to extract from: `handles` when given, else model space and the layouts.
/// With `o.nested`, also every block reference nested (to [`MAX_BLOCK_DEPTH`]) inside one of them,
/// attributed to the top-level reference it occurs in (see [`Found::host`](Found)). Returns
/// whether the nested search was cut short by a bound (hostile deep/wide nesting).
fn found(s: &Session, p: &Value, o: &Options) -> Result<(Vec<Found>, bool)> {
    let d = s.doc()?;
    let ents: Vec<std::sync::Arc<cadcraft_doc::Entity>> = if p.get("handles").is_some() || p.get("handle").is_some() {
        targets(s, p)?.iter().filter_map(|h| d.entity(*h).cloned()).collect()
    } else {
        d.model.iter().chain(d.layouts.iter().flat_map(|l| l.entities.iter())).cloned().collect()
    };
    let mut out = Vec::new();
    let mut work = 0u64;
    let mut truncated = false;
    for e in &ents {
        let EntityKind::Insert(ins) = &e.kind else { continue };
        let def = d.block(&ins.block);
        let anonymous = ins.block.starts_with('*') || def.is_some_and(|b| b.anonymous);
        if anonymous {
            continue;
        }
        let block = def.map(|b| b.name.clone()).unwrap_or_else(|| ins.block.clone());
        if matches(&o.blocks, &ins.block) {
            out.push(Found {
                block: block.clone(),
                handle: e.handle.hex(),
                layer: e.common.layer.clone(),
                at: ins.insert.xy(),
                rotation: ins.rotation.to_degrees(),
                values: values(d, ins),
                host: None,
            });
        }
        if o.nested {
            let base = def.map(|b| b.base.xy()).unwrap_or(Vec2::ZERO);
            let to_world = ins.transform(base);
            walk_nested(d, &block, to_world, &e.handle.hex(), &e.handle.hex(), 0, &mut work, &mut truncated, o, &mut out);
        }
    }
    Ok((out, truncated))
}

/// Columns and rows for what was found.
fn table(found: &[Found], o: &Options) -> (Vec<String>, Vec<Vec<Cell>>) {
    let mut tags: Vec<String> = Vec::new();
    for f in found {
        for (t, _) in &f.values {
            if tags.len() < MAX_TAGS && matches(&o.tags, t) && !tags.contains(t) {
                tags.push(t.clone());
            }
        }
    }
    let attrs = |f: &Found| -> Vec<Cell> {
        tags.iter().map(|t| Cell::Text(f.values.iter().find(|(k, _)| k == t).map(|(_, v)| v.clone()).unwrap_or_default())).collect()
    };
    let mut columns: Vec<String>;
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    if o.combine {
        columns = vec!["Count".into(), "Name".into()];
        // Rows keyed by block name (any case) and values, sorted by them.
        let mut counted: BTreeMap<(String, Vec<String>), (String, Vec<Cell>, u64)> = BTreeMap::new();
        for f in found {
            let a = attrs(f);
            let key = (f.block.to_ascii_uppercase(), a.iter().map(Cell::text).collect());
            let entry = counted.entry(key).or_insert_with(|| (f.block.clone(), a, 0));
            entry.2 = entry.2.saturating_add(1);
        }
        for (_, (name, a, n)) in counted {
            let mut r = vec![Cell::Count(n), Cell::Text(name)];
            r.extend(a);
            rows.push(r);
        }
    } else {
        columns = ["Name", "Handle", "Host", "Layer", "Position X", "Position Y", "Rotation"].map(String::from).to_vec();
        let mut sorted: Vec<&Found> = found.iter().collect();
        sorted.sort_by_key(|f| f.block.to_ascii_uppercase());
        for f in sorted {
            let mut r = vec![
                Cell::Text(f.block.clone()),
                Cell::Text(f.handle.clone()),
                Cell::Text(f.host.clone().unwrap_or_default()),
                Cell::Text(f.layer.clone()),
                Cell::Num(f.at.x),
                Cell::Num(f.at.y),
                Cell::Num(f.rotation),
            ];
            r.extend(attrs(f));
            rows.push(r);
        }
    }
    columns.extend(tags);
    (columns, rows)
}

/// `text` as a CSV field: quoted when it holds a separator, quote or line break.
fn csv_field(text: &str, sep: char) -> String {
    if text.contains([sep, '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_string() }
}

/// The rows as CSV (or tab-separated with `sep` '\t'), header first.
fn csv(columns: &[String], rows: &[Vec<Cell>], sep: char) -> String {
    let line = |cells: Vec<String>| cells.iter().map(|c| csv_field(c, sep)).collect::<Vec<_>>().join(&sep.to_string());
    let mut out = line(columns.to_vec());
    out.push_str("\r\n");
    for r in rows {
        out.push_str(&line(r.iter().map(Cell::text).collect()));
        out.push_str("\r\n");
    }
    out
}

fn write_file(path: &str, text: &str) -> Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::write(path, text).map_err(|e| EngineError::Other(format!("{path}: {e}")))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = text;
        Err(EngineError::Other(format!("{path}: files can't be written in the browser")))
    }
}

/// Insert the rows as a table at `at` (a header row of the column names, an optional title); the
/// caller checks the size against the table limits.
fn insert_table(s: &mut Session, at: Vec2, title: Option<&str>, columns: &[String], rows: &[Vec<Cell>]) -> Result<String> {
    let st = {
        let d = s.doc()?;
        let cur = d.header.str("CTABLESTYLE", "Standard");
        d.table_styles.iter().find(|t| t.name.eq_ignore_ascii_case(&cur)).or(d.table_styles.first()).cloned().unwrap_or_default()
    };
    let cells: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(Cell::text).collect()).collect();
    let mut t = make_table(&st, at, rows.len(), columns.len(), None, None, title, Some(columns.to_vec()), &cells);
    // Columns as wide as their longest text.
    for (c, w) in t.col_widths.iter_mut().enumerate() {
        let chars = std::iter::once(columns.get(c).map_or(0, |h| h.chars().count()))
            .chain(cells.iter().map(|r| r.get(c).map_or(0, |v| v.chars().count())))
            .max()
            .unwrap_or(0)
            .clamp(1, 80);
        *w = chars as f64 * st.text_height * 0.9 + 2.0 * st.margin + st.text_height;
    }
    Ok(s.add_entity(EntityKind::Table(t))?.hex())
}

/// Extract; write `file` and insert a table at `at` when given.
fn extract(s: &mut Session, p: &Value, o: &Options, file: Option<&str>, at: Option<Vec2>, title: Option<&str>) -> Result<Value> {
    let (found, truncated) = found(s, p, o)?;
    let (columns, rows) = table(&found, o);
    let mut r = json!({
        "columns": columns,
        "rows": rows.iter().map(|r| r.iter().map(Cell::json).collect::<Vec<_>>()).collect::<Vec<_>>(),
    });
    if truncated {
        r["nestedTruncated"] = json!(true);
    }
    if at.is_some() && (rows.len().saturating_add(2) > MAX_TABLE_ROWS || columns.len() > MAX_TABLE_COLS) {
        return Err(EngineError::Other(format!("Too much data for a table ({} rows, {} columns).", rows.len(), columns.len())));
    }
    if let Some(path) = file {
        let tab = std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"));
        write_file(path, &csv(&columns, &rows, if tab { '\t' } else { ',' }))?;
        r["file"] = json!(path);
    }
    if let Some(at) = at {
        r["table"] = json!(insert_table(s, at, title, &columns, &rows)?);
    }
    Ok(r)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let o = Options {
        blocks: str_param(p, "blocks").filter(|b| !b.trim().is_empty()).unwrap_or("*").to_string(),
        tags: str_param(p, "tags").filter(|b| !b.trim().is_empty()).unwrap_or("*").to_string(),
        combine: bool_or(p, "combine", true),
        nested: bool_or(p, "nested", true),
    };
    let at = match p.get("at") {
        None | Some(Value::Null) => None,
        Some(_) => Some(point_param(p, "at").ok_or_else(|| bad("dataextraction", "`at` must be a point [x, y]"))?),
    };
    let file = str_param(p, "file").filter(|f| !f.trim().is_empty());
    extract(s, p, &o, file, at, str_param(p, "title"))
}

// ---------------- command line ----------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Blocks,
    Combine,
    Output,
    Point,
    File,
}

/// DATAEXTRACTION at the command line: blocks, combine, then a table and/or a file.
#[derive(Default)]
struct ExtractM {
    stage: Stage,
    blocks: Option<String>,
    combine: bool,
    table: bool,
    file: bool,
    at: Option<Vec2>,
}

impl ExtractM {
    fn options(&self) -> Options {
        Options { blocks: self.blocks.clone().unwrap_or_else(|| "*".into()), tags: "*".into(), combine: self.combine, nested: true }
    }

    /// The default file name: the drawing's, with a .csv extension.
    fn default_file(s: &Session) -> String {
        let Ok(st) = s.state() else { return "extraction.csv".into() };
        let base = st.path.clone().unwrap_or_else(|| st.title.clone());
        std::path::Path::new(&base).with_extension("csv").to_string_lossy().into_owned()
    }

    fn finish(&mut self, s: &mut Session, file: Option<&str>) -> Result<Step> {
        let r = extract(s, &json!({}), &self.options(), file, self.at, None)?;
        let n = r["rows"].as_array().map_or(0, Vec::len);
        s.echo(format!("{n} row{} extracted.", if n == 1 { "" } else { "s" }));
        if let Some(f) = r["file"].as_str() {
            s.echo(format!("Written to {f}."));
        }
        Ok(Step::Done)
    }

    fn after_point(&mut self, s: &mut Session) -> Result<Step> {
        if self.file {
            self.stage = Stage::File;
            Ok(Step::Continue)
        } else {
            self.finish(s, None)
        }
    }
}

impl Interactive for ExtractM {
    fn name(&self) -> &'static str {
        "DATAEXTRACTION"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match self.stage {
            Stage::Blocks => Prompt::new("Enter block names to extract", Accept::TEXT).default("*"),
            Stage::Combine => Prompt::new("Combine identical rows?", KW).kw(&["Yes", "No"]).default("Yes"),
            Stage::Output => Prompt::new("Where should the data go?", KW).kw(&["Table", "File", "Both"]).default("Table"),
            Stage::Point => Prompt::new("Specify insertion point of the table", Accept::POINT),
            Stage::File => Prompt::new("Enter file name", Accept::TEXT).default(Self::default_file(s)),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match self.stage {
            Stage::Blocks => {
                let spec = match &i {
                    Input::Text(t) if !t.trim().is_empty() => t.trim().to_string(),
                    Input::Text(_) | Input::Enter => "*".into(),
                    _ => return Ok(Step::Continue),
                };
                self.blocks = Some(spec);
                self.stage = Stage::Combine;
            }
            Stage::Combine => {
                self.combine = match &i {
                    Input::Keyword(k) if k == "No" => false,
                    Input::Keyword(_) | Input::Enter => true,
                    _ => return Err(EngineError::Other("Invalid option keyword.".into())),
                };
                self.stage = Stage::Output;
            }
            Stage::Output => {
                (self.table, self.file) = match &i {
                    Input::Keyword(k) if k == "File" => (false, true),
                    Input::Keyword(k) if k == "Both" => (true, true),
                    Input::Keyword(_) | Input::Enter => (true, false),
                    _ => return Err(EngineError::Other("Invalid option keyword.".into())),
                };
                self.stage = if self.table { Stage::Point } else { Stage::File };
            }
            Stage::Point => match i {
                Input::Point(p) => {
                    self.at = Some(p);
                    return self.after_point(s);
                }
                Input::Enter => return Ok(Step::Cancel),
                _ => {}
            },
            Stage::File => {
                let f = match &i {
                    Input::Text(t) if !t.trim().is_empty() => t.trim().to_string(),
                    Input::Text(_) | Input::Enter => Self::default_file(s),
                    _ => return Ok(Step::Continue),
                };
                return self.finish(s, Some(&f));
            }
        }
        Ok(Step::Continue)
    }
}

#[cfg(test)]
mod tests {
    use cadcraft_doc::{Entity, Handle};

    use super::*;

    #[test]
    fn csv_quotes_separators_quotes_and_line_breaks() {
        assert_eq!(csv_field("plain", ','), "plain");
        assert_eq!(csv_field("a,b", ','), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\"", ','), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("a,b", '\t'), "a,b");
        assert_eq!(Cell::Num(-0.00001).text(), "0");
        assert_eq!(Cell::Num(2.5).text(), "2.5");
    }

    /// The block reference and attribute values nested inside another block's definition are
    /// extracted too, with `host` naming the top-level reference that places it — so two
    /// placements of the outer block don't get confused with each other.
    #[test]
    fn nested_block_reference_is_extracted_and_attributed_to_its_host() {
        let mut s = Session::new();
        // INNER: one attribute PARTNO, referenced at (1,2) inside block OUTER.
        s.execute("attdef", &json!({"tag": "partno", "prompt": "Part", "default": "", "at": [0, 0], "height": 0.2})).unwrap();
        let def = s.doc().unwrap().model.last().unwrap().handle;
        s.execute("block", &json!({"name": "INNER", "base": [0, 0], "handles": [def.hex()], "keep": "delete"})).unwrap();
        let inner_ref = h(&s.execute("insert", &json!({"name": "INNER", "at": [1, 2], "attribs": {"PARTNO": "X1"}})).unwrap());
        s.execute("block", &json!({"name": "OUTER", "base": [0, 0], "handles": [inner_ref.hex()], "keep": "delete"})).unwrap();

        // Two placements of OUTER: one plain, one rotated 90 degrees.
        let top1 = h(&s.execute("insert", &json!({"name": "OUTER", "at": [10, 20]})).unwrap());
        let top2 = h(&s.execute("insert", &json!({"name": "OUTER", "at": [100, 200], "rotation": 90})).unwrap());

        let r = s.execute("dataextraction", &json!({"blocks": "INNER", "combine": false})).unwrap();
        let rows = r["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "one nested INNER occurrence per OUTER placement: {rows:?}");

        let columns: Vec<&str> = r["columns"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        let col = |name: &str| columns.iter().position(|c| *c == name).unwrap();
        let (host_c, x_c, y_c, rot_c, tag_c) = (col("Host"), col("Position X"), col("Position Y"), col("Rotation"), col("PARTNO"));

        let by_host =
            |rows: &[Value], host: Handle| -> Value { rows.iter().find(|r| r[host_c].as_str() == Some(&host.hex())).cloned().expect("row for host") };
        let row1 = by_host(rows, top1);
        assert_eq!(row1[x_c].as_f64().unwrap(), 11.0);
        assert_eq!(row1[y_c].as_f64().unwrap(), 22.0);
        assert_eq!(row1[rot_c].as_f64().unwrap(), 0.0);
        assert_eq!(row1[tag_c], json!("X1"));

        let row2 = by_host(rows, top2);
        assert!((row2[x_c].as_f64().unwrap() - 98.0).abs() < 1e-9);
        assert!((row2[y_c].as_f64().unwrap() - 201.0).abs() < 1e-9);
        assert!((row2[rot_c].as_f64().unwrap() - 90.0).abs() < 1e-9);

        // Each occurrence's own handle is a chain, not the shared definition entity's handle, so
        // the two placements don't collide.
        let handle1 = row1[col("Handle")].as_str().unwrap().to_string();
        let handle2 = row2[col("Handle")].as_str().unwrap().to_string();
        assert_ne!(handle1, handle2);
        assert!(handle1.starts_with(&format!("{}/", top1.hex())));
        assert!(handle2.starts_with(&format!("{}/", top2.hex())));

        // The combined (default) view still folds nested occurrences into the per-block count.
        let combined = s.execute("dataextraction", &json!({"blocks": "INNER"})).unwrap();
        let n = combined["rows"].as_array().unwrap().iter().find(|r| r[1] == json!("INNER")).unwrap()[0].as_u64().unwrap();
        assert_eq!(n, 2);
    }

    /// Two nesting levels deep, each with its own attribute, both reachable in one extraction.
    #[test]
    fn two_levels_of_nesting_each_with_its_own_attribute() {
        let mut s = Session::new();
        s.execute("attdef", &json!({"tag": "serial", "prompt": "Serial", "default": "", "at": [0, 0], "height": 0.2})).unwrap();
        let leaf_def = s.doc().unwrap().model.last().unwrap().handle;
        s.execute("block", &json!({"name": "LEAF", "base": [0, 0], "handles": [leaf_def.hex()], "keep": "delete"})).unwrap();
        let leaf_ref = h(&s.execute("insert", &json!({"name": "LEAF", "at": [0.5, 0.5], "attribs": {"SERIAL": "S1"}})).unwrap());
        s.execute("block", &json!({"name": "MID", "base": [0, 0], "handles": [leaf_ref.hex()], "keep": "delete"})).unwrap();
        let mid_ref = h(&s.execute("insert", &json!({"name": "MID", "at": [1, 1]})).unwrap());
        s.execute("block", &json!({"name": "OUTER2", "base": [0, 0], "handles": [mid_ref.hex()], "keep": "delete"})).unwrap();
        let top = h(&s.execute("insert", &json!({"name": "OUTER2", "at": [10, 10]})).unwrap());

        let r = s.execute("dataextraction", &json!({"blocks": "LEAF,MID", "combine": false})).unwrap();
        let rows = r["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "MID and LEAF each found once: {rows:?}");

        let columns: Vec<&str> = r["columns"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        let col = |name: &str| columns.iter().position(|c| *c == name).unwrap();
        let name_c = col("Name");
        let host_c = col("Host");
        let x_c = col("Position X");
        let y_c = col("Position Y");
        let serial_c = col("SERIAL");

        let leaf_row = rows.iter().find(|r| r[name_c] == json!("LEAF")).expect("LEAF row present");
        assert_eq!(leaf_row[host_c].as_str(), Some(top.hex().as_str()));
        assert_eq!(leaf_row[serial_c], json!("S1"));
        // World position: top (10,10) + mid-insert offset (1,1) + leaf-insert offset (0.5,0.5).
        assert!((leaf_row[x_c].as_f64().unwrap() - 11.5).abs() < 1e-9);
        assert!((leaf_row[y_c].as_f64().unwrap() - 11.5).abs() < 1e-9);

        let mid_row = rows.iter().find(|r| r[name_c] == json!("MID")).expect("MID row present");
        assert_eq!(mid_row[host_c].as_str(), Some(top.hex().as_str()));
    }

    /// A block that (directly or through a chain) references itself must not recurse unbounded:
    /// the nested search stops at `MAX_BLOCK_DEPTH` and reports `nestedTruncated`, never panics.
    #[test]
    fn hostile_cyclic_block_reference_is_bounded_not_panicking() {
        let mut s = Session::new();
        {
            let d = s.doc_mut().unwrap();
            let inner_h = d.new_handle();
            let inner = Entity::new(
                inner_h,
                EntityKind::Insert(Insert {
                    block: "CYCLE".into(),
                    insert: cadcraft_geom::Vec3::new(1.0, 0.0, 0.0),
                    scale: cadcraft_geom::Vec3::new(1.0, 1.0, 1.0),
                    rotation: 0.0,
                    attribs: Vec::new(),
                    cols: 1,
                    rows: 1,
                    col_spacing: 0.0,
                    row_spacing: 0.0,
                    clip: None,
                }),
            );
            let mut store = cadcraft_doc::EntityStore::new();
            store.push(inner);
            let block = cadcraft_doc::Block {
                name: "CYCLE".into(),
                annotative: false,
                base: cadcraft_geom::Vec3::new(0.0, 0.0, 0.0),
                entities: store,
                description: String::new(),
                xref_overlay: false,
                xref_status: Default::default(),
                anonymous: false,
                xref_path: None,
                explodable: true,
                units: 0,
                array: None,
            };
            d.blocks.insert("CYCLE".into(), std::sync::Arc::new(block));
            let top = Entity::new(
                d.new_handle(),
                EntityKind::Insert(Insert {
                    block: "CYCLE".into(),
                    insert: cadcraft_geom::Vec3::new(0.0, 0.0, 0.0),
                    scale: cadcraft_geom::Vec3::new(1.0, 1.0, 1.0),
                    rotation: 0.0,
                    attribs: Vec::new(),
                    cols: 1,
                    rows: 1,
                    col_spacing: 0.0,
                    row_spacing: 0.0,
                    clip: None,
                }),
            );
            d.model.push(top);
        }
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.execute("dataextraction", &json!({"blocks": "CYCLE", "combine": false}))));
        assert!(result.is_ok(), "a cyclic block reference must not panic");
        let r = result.unwrap().expect("a cyclic reference is reported, not refused");
        let rows = r["rows"].as_array().unwrap();
        assert!(rows.len() <= cadcraft_doc::MAX_BLOCK_DEPTH + 1, "nesting is bounded: {} rows", rows.len());
        assert_eq!(r["nestedTruncated"], json!(true));
    }

    fn h(r: &Value) -> Handle {
        Handle::parse_hex(r["handle"].as_str().expect("handle")).expect("valid handle")
    }
}
