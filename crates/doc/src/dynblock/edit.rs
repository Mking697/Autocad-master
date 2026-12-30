//! Lossless, targeted edits to existing parameter and action fields. Never
//! regenerate an imported graph: every edit changes only the specific tags it was asked to
//! change, inside the one subclass that owns them, leaving every other tag, handle, connection
//! and dictionary byte-identical.
use std::collections::{HashMap, HashSet};

use cadcraft_geom::{Vec2, Vec3};

use crate::foreign::ForeignObject;
use crate::{Drawing, EntityStore, Handle, RawTag};

use super::ParameterKind;

fn unique_subclass<'a>(object: &'a ForeignObject, marker: &str) -> Result<&'a [RawTag], String> {
    let mut starts = object.tags.iter().enumerate().filter(|(_, t)| t.code == 100 && t.value.eq_ignore_ascii_case(marker));
    let start = starts.next().map(|(i, _)| i + 1).ok_or("Missing identity subclass.")?;
    if starts.next().is_some() {
        return Err("Ambiguous identity subclass.".into());
    }
    let rest = object.tags.get(start..).ok_or("Missing identity subclass.")?;
    let end = rest.iter().position(|t| t.code == 100).unwrap_or(rest.len());
    rest.get(..end).ok_or_else(|| "Invalid identity subclass.".into())
}

/// Editing cannot use the import reader's tolerant zero defaults or its partial member list.
/// Validate every raw member, including standalone grips and opaque members, before admission.
pub(super) fn validate_graph_identity(d: &Drawing, block: &str) -> Result<(), String> {
    let mut objects = HashMap::new();
    for object in &d.foreign.objects {
        if objects.insert(object.handle, object).is_some() {
            return Err("Ambiguous graph object handle.".into());
        }
    }
    let key = ("BLOCK_RECORD".to_string(), block.trim().to_ascii_uppercase());
    let xdict = d.foreign.records.get(&key).and_then(|r| r.xdict).ok_or("Missing graph dictionary.")?;
    let dict = objects.get(&xdict).ok_or("Missing graph dictionary object.")?;
    let mut entries = dict.tags.iter().enumerate().filter(|(_, t)| t.code == 3 && t.value.eq_ignore_ascii_case("ACAD_ENHANCEDBLOCK"));
    let entry = entries.next().map(|(i, _)| i).ok_or("Missing graph dictionary entry.")?;
    if entries.next().is_some() {
        return Err("Ambiguous graph dictionary entry.".into());
    }
    let graph = dict
        .tags
        .get(entry + 1)
        .filter(|t| matches!(t.code, 350 | 360))
        .and_then(|t| Handle::parse_hex(&t.value))
        .and_then(|h| objects.get(&h))
        .filter(|o| o.kind.eq_ignore_ascii_case("ACAD_EVALUATION_GRAPH"))
        .ok_or("Missing evaluation graph.")?;
    let tags = unique_subclass(graph, "AcDbEvalGraph")?;
    let mut handles = HashSet::new();
    let mut nodes = HashSet::new();
    for member in tags.iter().filter(|t| t.code == 360) {
        if handles.len() >= super::MAX_NODES {
            return Err("Evaluation graph exceeds the edit limit.".into());
        }
        let handle = Handle::parse_hex(&member.value).ok_or("Invalid graph member handle.")?;
        if !handles.insert(handle) {
            return Err("Ambiguous graph member handle.".into());
        }
        let member = objects.get(&handle).ok_or("Missing graph member.")?;
        let mut ids = unique_subclass(member, "AcDbEvalExpr")?.iter().filter(|t| t.code == 90);
        let id = ids.next().and_then(|t| t.value.trim().parse::<i32>().ok()).ok_or("Missing or invalid graph node identity.")?;
        if ids.next().is_some() || !nodes.insert(id) {
            return Err("Ambiguous graph node identity.".into());
        }
    }
    Ok(())
}

/// The one parameter object node `node` names, re-validated against the whole raw graph (not
/// just the reader's parameter/action projection). A clone, ready for in-place tag edits.
fn located_parameter(d: &Drawing, block: &str, node: i32) -> Result<(super::Parameter, ForeignObject), String> {
    validate_graph_identity(d, block)?;
    let graph = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
    let mut parameters = graph.parameters.iter().filter(|p| p.node == node);
    let parameter = parameters.next().ok_or("Parameter node not found.")?.clone();
    if parameters.next().is_some() || graph.actions.iter().any(|a| a.node == node) {
        return Err("Ambiguous parameter node.".into());
    }
    let mut objects = d.foreign.objects.iter().filter(|o| o.handle == parameter.handle);
    let object = objects.next().ok_or("Parameter object not found.")?.clone();
    if objects.next().is_some() {
        return Err("Ambiguous parameter object handle.".into());
    }
    Ok((parameter, object))
}

/// The tags of `object`'s own `subclass` (exclusive bounds `[start, end)` into `object.tags`).
fn subclass_bounds(object: &ForeignObject, subclass: &str) -> Result<(usize, usize), String> {
    let mut sections = object.tags.iter().enumerate().filter(|(_, t)| t.code == 100 && t.value.eq_ignore_ascii_case(subclass));
    let start = sections.next().map(|(i, _)| i + 1).ok_or("Missing subclass.")?;
    if sections.next().is_some() {
        return Err("Ambiguous subclass.".into());
    }
    let end = object.tags.iter().enumerate().skip(start).find(|(_, t)| t.code == 100).map_or(object.tags.len(), |(i, _)| i);
    Ok((start, end))
}

/// Overwrite one existing tag's value within `[start, end)`, never adding or removing a tag —
/// a missing field refuses rather than silently restructuring the raw tag list.
fn overwrite_one(object: &mut ForeignObject, start: usize, end: usize, code: i32, value: String) -> Result<(), String> {
    let mut matches = object.tags.iter().enumerate().take(end).skip(start).filter(|(_, t)| t.code == code);
    let at = matches.next().map(|(i, _)| i).ok_or("Missing field; refusing a structural rewrite.")?;
    if matches.next().is_some() {
        return Err("Ambiguous field.".into());
    }
    object.tags[at].value = value;
    Ok(())
}

/// Overwrite `code`'s existing tag with `value` unless it already stores that exact number —
/// then its original text (e.g. `"0.0"`) is left alone rather than reformatted (as `"0"`).
fn overwrite_coordinate(object: &mut ForeignObject, start: usize, end: usize, code: i32, value: f64) -> Result<(), String> {
    let mut matches = object.tags.iter().enumerate().take(end).skip(start).filter(|(_, t)| t.code == code);
    let at = matches.next().map(|(i, _)| i).ok_or("Missing field; refusing a structural rewrite.")?;
    if matches.next().is_some() {
        return Err("Ambiguous field.".into());
    }
    if object.tags[at].value.trim().parse::<f64>() != Ok(value) {
        object.tags[at].value = value.to_string();
    }
    Ok(())
}

/// Validate the layout consumed by the forward-only point reader without reordering tags.
/// X must precede Y; when Z exists it must immediately follow Y. Return the point's bounds
/// so a two-point subclass can also require base-before-end ordering.
fn point_layout(object: &ForeignObject, start: usize, end: usize, code: i32) -> Result<(usize, usize), String> {
    let locate = |wanted| -> Result<Option<usize>, String> {
        let mut fields = object.tags.iter().enumerate().take(end).skip(start).filter(|(_, t)| t.code == wanted);
        let first = fields.next().map(|(at, _)| at);
        if fields.next().is_some() {
            return Err("Ambiguous field.".into());
        }
        Ok(first)
    };
    let x = locate(code)?.ok_or("Missing field; refusing a structural rewrite.")?;
    let y = locate(code + 10)?.ok_or("Missing field; refusing a structural rewrite.")?;
    let z = locate(code + 20)?;
    if x >= y || z.is_some_and(|at| Some(at) != y.checked_add(1)) {
        return Err("Stored point ordering cannot be read faithfully; refusing a structural rewrite.".into());
    }
    Ok((x, z.unwrap_or(y)))
}

/// A point written as `code`/`code+10`/`code+20` (matching `author.rs`'s own point layout): Z
/// is only overwritten when the file already has that tag (never added), so a point with no
/// stored Z and a requested Z of exactly 0 is a silent no-op, not a refusal.
fn overwrite_point(object: &mut ForeignObject, start: usize, end: usize, code: i32, p: Vec3) -> Result<(), String> {
    point_layout(object, start, end, code)?;
    overwrite_coordinate(object, start, end, code, p.x)?;
    overwrite_coordinate(object, start, end, code + 10, p.y)?;
    let has_z = object.tags.iter().take(end).skip(start).any(|t| t.code == code + 20);
    if has_z || p.z != 0.0 {
        overwrite_coordinate(object, start, end, code + 20, p.z)?;
    }
    Ok(())
}

/// Prepare a label/description edit without mutating the drawing. The caller installs the
/// returned object only after all validation succeeds. Unknown subclasses, connections,
/// dictionaries, node ids and object handles remain unchanged.
fn apply_metadata(
    d: &Drawing,
    block: &str,
    parameter: &super::Parameter,
    object: &mut ForeignObject,
    label: Option<&str>,
    description: Option<&str>,
) -> Result<(), String> {
    if label.is_some_and(|s| s.trim().is_empty() || s.len() > 1024 || s.chars().any(char::is_control))
        || description.is_some_and(|s| s.len() > 4096 || s.chars().any(char::is_control))
    {
        return Err("Invalid parameter label or description.".into());
    }
    if let Some(label) = label {
        let graph = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
        if graph.parameters.iter().any(|p| p.handle != parameter.handle && p.kind.label().is_some_and(|s| s.eq_ignore_ascii_case(label))) {
            return Err("Another parameter already uses that label.".into());
        }
    }
    let (subclass, label_code, description_code) = match &parameter.kind {
        ParameterKind::Linear { .. } => ("AcDbBlockLinearParameter", 305, 306),
        ParameterKind::Rotation { .. } => ("AcDbBlockRotationParameter", 305, 306),
        ParameterKind::Point { .. } => ("AcDbBlockPointParameter", 303, 304),
        ParameterKind::Flip { .. } => ("AcDbBlockFlipParameter", 305, 306),
        ParameterKind::Xy { .. } => ("AcDbBlockXYParameter", 305, 306),
        ParameterKind::Polar { .. } => ("AcDbBlockPolarParameter", 305, 306),
        ParameterKind::Lookup { .. } => ("AcDbBlockLookupParameter", 303, 304),
        ParameterKind::Visibility { .. } => ("AcDbBlockVisibilityParameter", 301, 302),
        _ => return Err("Metadata editing is available for Linear, Rotation, Point, Flip, Xy, Polar, Lookup and Visibility parameters only.".into()),
    };
    let (start, end) = subclass_bounds(object, subclass)?;
    if let Some(label) = label {
        overwrite_one(object, start, end, label_code, label.to_string())?;
    }
    if let Some(description) = description {
        overwrite_one(object, start, end, description_code, description.to_string())?;
    }
    Ok(())
}

/// Prepare an edit to a saved parameter's own definition geometry (`base`/`end` for Linear,
/// Rotation, Flip, Xy, Polar and Alignment; `at` for Point, Lookup, BasePoint and Visibility) —
/// the same change dragging the parameter's grip inside a real Block Editor makes, not a
/// reference's own recorded override value (a separate XRECORD elsewhere, untouched here).
/// Same no-regeneration guarantee as [`apply_metadata`]. A BasePoint parameter's `at` is
/// written three times in the raw graph (`AcDbBlock1PtParameter`'s own 1010, then
/// `AcDbBlockBasepointParameter`'s 1011/1012 — see `author::base_point_object`'s own doc
/// comment for why); all three are kept in sync here so no stale duplicate is ever left behind.
fn apply_geometry(
    parameter: &super::Parameter,
    object: &mut ForeignObject,
    base: Option<Vec3>,
    end: Option<Vec3>,
    at: Option<Vec3>,
) -> Result<(), String> {
    if [base, end, at].into_iter().flatten().any(|p| !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite()) {
        return Err("Geometry must be finite.".into());
    }
    let two_point = matches!(
        parameter.kind,
        ParameterKind::Linear { .. }
            | ParameterKind::Rotation { .. }
            | ParameterKind::Flip { .. }
            | ParameterKind::Xy { .. }
            | ParameterKind::Polar { .. }
            | ParameterKind::Alignment { .. }
    );
    let one_point = matches!(
        parameter.kind,
        ParameterKind::Point { .. } | ParameterKind::Lookup { .. } | ParameterKind::BasePoint { .. } | ParameterKind::Visibility { .. }
    );
    if !two_point && !one_point {
        return Err(
            "Geometry editing is available for Linear, Rotation, Point, Flip, Xy, Polar, Alignment, Lookup, BasePoint and Visibility parameters only."
                .into(),
        );
    }
    if at.is_some() && !one_point {
        return Err("`at` only applies to a one-point parameter.".into());
    }
    if (base.is_some() || end.is_some()) && !two_point {
        return Err("`base`/`end` only apply to a two-point parameter.".into());
    }
    let subclass = if two_point { "AcDbBlock2PtParameter" } else { "AcDbBlock1PtParameter" };
    let (start, end_idx) = subclass_bounds(object, subclass)?;
    if two_point {
        let (_, base_end) = point_layout(object, start, end_idx, 1010)?;
        let (end_start, _) = point_layout(object, start, end_idx, 1011)?;
        if base_end >= end_start {
            return Err("Stored base/end ordering cannot be read faithfully; refusing a structural rewrite.".into());
        }
    }
    if let Some(base) = base {
        overwrite_point(object, start, end_idx, 1010, base)?;
    }
    if let Some(end) = end {
        overwrite_point(object, start, end_idx, 1011, end)?;
    }
    if let Some(at) = at {
        overwrite_point(object, start, end_idx, 1010, at)?;
        if matches!(parameter.kind, ParameterKind::BasePoint { .. }) {
            let (bp_start, bp_end) = subclass_bounds(object, "AcDbBlockBasepointParameter")?;
            overwrite_point(object, bp_start, bp_end, 1011, at)?;
            overwrite_point(object, bp_start, bp_end, 1012, at)?;
        }
    }
    if two_point {
        let (existing_base, existing_end) = match &parameter.kind {
            ParameterKind::Linear { base, end, .. }
            | ParameterKind::Rotation { base, end, .. }
            | ParameterKind::Flip { base, end, .. }
            | ParameterKind::Xy { base, end, .. }
            | ParameterKind::Polar { base, end, .. }
            | ParameterKind::Alignment { base, end, .. } => (*base, *end),
            _ => (Vec3::ZERO, Vec3::ZERO),
        };
        let b = base.unwrap_or(existing_base);
        let e = end.unwrap_or(existing_end);
        if b.xy().near(e.xy(), 1e-9) {
            return Err("`base` and `end` must not be the same point.".into());
        }
    }
    Ok(())
}

/// Prepare an edit to a saved Linear/Rotation parameter's own value-set limits (minimum/
/// maximum/increment/list) — the same "Value Set" fields the Properties palette's parameter
/// editor would change. The value-set region's length can change (a list growing/shrinking,
/// or switching into/out of list mode), so unlike every other field here this one *is*
/// rewritten structurally — but only after confirming the stored region has exactly the group
/// codes `value_set`'s own reader expects, in order, for `current`'s already-parsed shape (not
/// a byte-for-byte text match: a plain DXF round trip legitimately reformats `"0"` to `"0.0"`,
/// so comparing rendered text would refuse the ordinary case). A region with any other or
/// extra code (hand-edited, or from a form this build doesn't itself write) refuses rather
/// than guessing where a replacement should start and end.
fn apply_value_set(parameter: &super::Parameter, object: &mut ForeignObject, values: &super::ValueSet) -> Result<(), String> {
    if !values.minimum.is_finite() || !values.maximum.is_finite() || !values.increment.is_finite() || values.list.iter().any(|v| !v.is_finite()) {
        return Err("Value-set limits must be finite.".into());
    }
    if values.has_minimum() && values.has_maximum() && values.minimum > values.maximum {
        return Err("`minimum` must not be greater than `maximum`.".into());
    }
    let (subclass, current) = match &parameter.kind {
        ParameterKind::Linear { values, .. } => ("AcDbBlockLinearParameter", values),
        ParameterKind::Rotation { values, .. } => ("AcDbBlockRotationParameter", values),
        _ => return Err("Value-set editing is available for Linear and Rotation parameters only.".into()),
    };
    let (start, end) = subclass_bounds(object, subclass)?;
    let mut markers = object.tags.iter().enumerate().take(end).skip(start).filter(|(_, t)| t.code == 307);
    let value_set_start = markers.next().map(|(i, _)| i).ok_or("Missing value-set region.")?;
    if markers.next().is_some() {
        return Err("Ambiguous value-set region.".into());
    }
    let expected_codes: Vec<i32> = [307, 96, 141, 142, 143, 175].into_iter().chain(std::iter::repeat_n(144, current.list.len())).collect();
    let actual_codes: Vec<i32> = object.tags.get(value_set_start..end).into_iter().flatten().map(|t| t.code).collect();
    if actual_codes != expected_codes {
        return Err("The stored value-set data isn't in a form this editor can safely rewrite.".into());
    }
    object.tags.splice(value_set_start..end, super::author::value_set_tags(values));
    Ok(())
}

/// Prepare every requested edit (any subset of label/description/base/end/at/values) to one
/// saved parameter, applied to a single cloned object so edits never clobber each other. The
/// caller installs the returned object only after this succeeds.
pub fn edited_parameter_fields(
    d: &Drawing,
    block: &str,
    node: i32,
    label: Option<&str>,
    description: Option<&str>,
    base: Option<Vec3>,
    end: Option<Vec3>,
    at: Option<Vec3>,
    values: Option<&super::ValueSet>,
) -> Result<ForeignObject, String> {
    if label.is_none() && description.is_none() && base.is_none() && end.is_none() && at.is_none() && values.is_none() {
        return Err("Specify a field to edit.".into());
    }
    let (parameter, mut object) = located_parameter(d, block, node)?;
    if label.is_some() || description.is_some() {
        apply_metadata(d, block, &parameter, &mut object, label, description)?;
    }
    if base.is_some() || end.is_some() || at.is_some() {
        apply_geometry(&parameter, &mut object, base, end, at)?;
    }
    if let Some(values) = values {
        apply_value_set(&parameter, &mut object, values)?;
    }
    Ok(object)
}

/// Edit only this build's canonical two-column Lookup table. The reader tolerates broken
/// counts and misplaced cells, so require the exact ordered layout before rewriting its cell
/// region; never infer an imported table's intended structure. No native DWG payload is
/// rewritten (an opaque binary representation could disagree with the edited raw tags).
pub fn edited_lookup_table(
    d: &Drawing,
    block: &str,
    node: i32,
    rows: Option<&[(String, String)]>,
    unmatched: Option<&str>,
    name: Option<&str>,
) -> Result<ForeignObject, String> {
    if rows.is_none() && unmatched.is_none() && name.is_none() {
        return Err("Specify a table field to edit.".into());
    }
    let valid_text = |s: &str| s.len() <= 4096 && !s.contains(['\r', '\n', '\0']);
    if rows.is_some_and(|rows| rows.iter().any(|(a, b)| !valid_text(a) || !valid_text(b)))
        || unmatched.is_some_and(|s| !valid_text(s))
        || name.is_some_and(|s| !valid_text(s))
    {
        return Err("Lookup text must be at most 4096 bytes without control-line breaks.".into());
    }
    validate_graph_identity(d, block)?;
    let graph = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
    let mut actions = graph.actions.iter().filter(|a| a.node == node);
    let action = actions.next().ok_or("Lookup action node not found.")?;
    if actions.next().is_some() || graph.parameters.iter().any(|p| p.node == node) {
        return Err("Ambiguous Lookup action node.".into());
    }
    let super::ActionKind::Lookup { columns, rows: existing } = &action.kind else {
        return Err("This action is not a Lookup table.".into());
    };
    let mut objects = d.foreign.objects.iter().filter(|o| o.handle == action.handle);
    let mut object = objects.next().ok_or("Lookup action object not found.")?.clone();
    if objects.next().is_some() || object.native_dwg.is_some() {
        return Err("Ambiguous or opaque native Lookup action; refusing edit.".into());
    }
    let (start, end) = subclass_bounds(&object, "AcDbBlockLookupAction")?;
    let tags = object.tags.get(start..end).ok_or("Missing Lookup table.")?;
    let count = tags.first().filter(|t| t.code == 92).and_then(|t| t.value.trim().parse::<usize>().ok()).ok_or("Invalid Lookup row count.")?;
    if count == 0
        || count > super::MAX_LOOKUP_ROWS
        || tags.get(1).map(|t| (t.code, t.value.trim())) != Some((93, "2"))
        || tags.get(2).is_none_or(|t| t.code != 301)
    {
        return Err("Unsupported Lookup table layout.".into());
    }
    let cells_end = count.checked_mul(2).and_then(|n| n.checked_add(3)).ok_or("Invalid Lookup table size.")?;
    let expected = [303, 94, 282, 305, 304, 303, 94, 282, 305, 304];
    if tags.len() != cells_end + expected.len()
        || tags.get(3..cells_end).is_none_or(|cells| cells.iter().any(|t| t.code != 302))
        || tags.get(cells_end..).is_none_or(|headers| !headers.iter().map(|t| t.code).eq(expected))
        || columns.len() != 2
        || existing.len() != count
        || columns[0].lookup
        || !columns[1].lookup
        || columns[0].property != "UpdatedDistance"
        || columns[1].property != "LookupString"
        || !graph.parameters.iter().any(|p| p.node == columns[0].node && matches!(p.kind, super::ParameterKind::Linear { .. }))
        || !graph.parameters.iter().any(|p| p.node == columns[1].node && matches!(p.kind, super::ParameterKind::Lookup { .. }))
    {
        return Err("Unsupported or ambiguous Lookup table layout.".into());
    }
    if let Some(rows) = rows {
        if rows.is_empty() || rows.len() > super::MAX_LOOKUP_ROWS || rows.iter().any(|(a, b)| a.trim().is_empty() || b.trim().is_empty()) {
            return Err("Lookup needs 1..2000 nonempty rows.".into());
        }
        if existing.len() != rows.len() || existing.iter().zip(rows).any(|(old, (a, b))| old.first() != Some(a) || old.get(1) != Some(b)) {
            let from = start.checked_add(3).ok_or("Invalid Lookup table offset.")?;
            let to = start.checked_add(cells_end).ok_or("Invalid Lookup table offset.")?;
            object
                .tags
                .splice(from..to, rows.iter().flat_map(|(a, b)| [RawTag { code: 302, value: a.clone() }, RawTag { code: 302, value: b.clone() }]));
            if count != rows.len() {
                overwrite_one(&mut object, start, end, 92, rows.len().to_string())?;
            }
        }
    }
    // Bounds after a changed row count must be recomputed before editing the column header.
    let (start, _) = subclass_bounds(&object, "AcDbBlockLookupAction")?;
    if let Some(unmatched) = unmatched {
        let row_count = rows.map_or(count, |r| r.len());
        let output =
            row_count.checked_mul(2).and_then(|n| n.checked_add(11)).and_then(|n| start.checked_add(n)).ok_or("Invalid Lookup header offset.")?;
        let tag = object.tags.get_mut(output).ok_or("Missing Lookup unmatched field.")?;
        if tag.code != 305 {
            return Err("Invalid Lookup unmatched field.".into());
        }
        tag.value = unmatched.to_string();
    }
    if let Some(name) = name {
        let (first, last) = subclass_bounds(&object, "AcDbBlockElement")?;
        overwrite_one(&mut object, first, last, 300, name.to_string())?;
    }
    Ok(object)
}

/// Replace only a saved action's count-prefixed selection. `entities` is the owning block's
/// live entity store (the Block Editor's model while editing), never the host drawing's
/// selection. Parameters, connection data, action geometry and opaque subclasses stay exact.
/// Only the common AcDbBlockAction layout written by this build is admitted.
pub fn edited_action_selection(d: &Drawing, block: &str, node: i32, selection: &[Handle], entities: &EntityStore) -> Result<ForeignObject, String> {
    edited_action_fields(d, block, node, Some(selection), None, None, None, entities)
}

/// Prepare optional selection, CURRENT fixed-pivot/base-connection and Stretch-frame edits on
/// one owned clone. Base edits admit only Rotate/Scale and touch only 1011/1021/1031 in
/// `AcDbBlockActionWithBasePt`; 1012/1022/1032 have no inferred semantics here. Base-connection
/// edits admit only Rotate/Scale too, and touch only 280 (and, when setting a connection,
/// 92/301/93/302) in the same subclass — see [`apply_action_base_connection`]'s own doc
/// comment. Frame edits admit only Stretch and touch only the frame's own `72,(1011,1021)*n`
/// region in `AcDbBlockStretchAction` (see [`apply_action_frame`]'s own doc comment); the
/// listed vertices, distance multiplier/angle offset and connections are untouched. An omitted
/// field stays untouched, independent of the editor's current selection.
pub fn edited_action_fields(
    d: &Drawing,
    block: &str,
    node: i32,
    selection: Option<&[Handle]>,
    base: Option<Vec3>,
    base_connection: Option<Option<i32>>,
    frame: Option<&[Vec2]>,
    entities: &EntityStore,
) -> Result<ForeignObject, String> {
    if selection.is_none() && base.is_none() && base_connection.is_none() && frame.is_none() {
        return Err("Specify a field to edit.".into());
    }
    validate_graph_identity(d, block)?;
    let graph = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
    let action = graph.actions.iter().find(|a| a.node == node).ok_or("Action node not found.")?;
    let mut object = d.foreign.objects.iter().find(|o| o.handle == action.handle).ok_or("Action object not found.")?.clone();
    if let Some(selection) = selection {
        apply_action_selection(action, &mut object, selection, entities)?;
    }
    if let Some(frame) = frame {
        apply_action_frame(action, &mut object, frame)?;
    }
    if let Some(base) = base {
        if !matches!(action.kind, super::ActionKind::Rotate { .. } | super::ActionKind::Scale { .. }) {
            return Err("Base-point editing is available for Rotate and Scale actions only.".into());
        }
        if !base.x.is_finite() || !base.y.is_finite() || !base.z.is_finite() {
            return Err("Base point must be finite.".into());
        }
        let (start, end) = subclass_bounds(&object, "AcDbBlockActionWithBasePt")?;
        // Unlike tolerant reading, admission requires all three unique, finite stored fields.
        for code in [1011, 1021, 1031] {
            let mut fields = object.tags.iter().take(end).skip(start).filter(|t| t.code == code);
            let field = fields.next().ok_or("Missing base-point field.")?;
            if fields.next().is_some() {
                return Err("Ambiguous base-point field.".into());
            }
            if !field.value.trim().parse::<f64>().is_ok_and(f64::is_finite) {
                return Err("Invalid base-point field.".into());
            }
        }
        point_layout(&object, start, end, 1011)?;
        overwrite_coordinate(&mut object, start, end, 1011, base.x)?;
        overwrite_coordinate(&mut object, start, end, 1021, base.y)?;
        overwrite_coordinate(&mut object, start, end, 1031, base.z)?;
    }
    if let Some(connection) = base_connection {
        apply_action_base_connection(&graph, action, &mut object, connection)?;
    }
    Ok(object)
}

/// Prepare an edit to a saved Rotate/Scale action's own base-point connection: `None` makes the
/// base point independent/fixed again (280 cleared; any leftover 92/301/93/302 placeholder is
/// left exactly as stored, harmless since the clear flag means they are never read — matching
/// every action this build has authored before this edit path existed); `Some(target)` makes it
/// dependent on parameter node `target`'s own current point (280 set, 92/93 both set to
/// `target`, 301/302 set to "UpdatedBaseX"/"UpdatedBaseY" — the same connection shape
/// `rotate_object`/`scale_object` already write as unused placeholders, now made meaningful).
/// `target` must name an existing parameter node in this same block (not an action, and not a
/// node this graph doesn't have) — never a guess at a dangling reference. Each of 280/92/301/
/// 93/302 must already exist exactly once in the subclass (the shape every action this build
/// has ever authored has); a file with any other shape refuses rather than restructuring it.
fn apply_action_base_connection(
    graph: &super::DynamicBlock,
    action: &super::Action,
    object: &mut ForeignObject,
    connection: Option<i32>,
) -> Result<(), String> {
    if !matches!(action.kind, super::ActionKind::Rotate { .. } | super::ActionKind::Scale { .. }) {
        return Err("Base-point-connection editing is available for Rotate and Scale actions only.".into());
    }
    if let Some(target) = connection
        && !graph.parameters.iter().any(|p| p.node == target)
    {
        return Err("The base-point connection must name an existing parameter node in this block.".into());
    }
    let (start, end) = subclass_bounds(object, "AcDbBlockActionWithBasePt")?;
    overwrite_one(object, start, end, 280, if connection.is_some() { "1".to_string() } else { "0".to_string() })?;
    if let Some(target) = connection {
        overwrite_one(object, start, end, 92, target.to_string())?;
        overwrite_one(object, start, end, 301, "UpdatedBaseX".to_string())?;
        overwrite_one(object, start, end, 93, target.to_string())?;
        overwrite_one(object, start, end, 302, "UpdatedBaseY".to_string())?;
    }
    Ok(())
}

fn apply_action_selection(action: &super::Action, object: &mut ForeignObject, selection: &[Handle], entities: &EntityStore) -> Result<(), String> {
    if selection.is_empty() || selection.len() > super::MAX_NODES {
        return Err("Select between 1 and 10000 block entities.".into());
    }
    let mut seen = HashSet::new();
    for handle in selection {
        if !seen.insert(*handle) || entities.get(*handle).is_none() {
            return Err("Selection must contain distinct entities in the edited block.".into());
        }
    }
    if !matches!(
        action.kind,
        super::ActionKind::Stretch { .. }
            | super::ActionKind::Move { .. }
            | super::ActionKind::Rotate { .. }
            | super::ActionKind::Scale { .. }
            | super::ActionKind::Flip
    ) {
        return Err("Selection editing is available for Stretch, Move, Rotate, Scale and Flip actions only.".into());
    }
    let (start, end) = subclass_bounds(object, "AcDbBlockAction")?;
    let tags = object.tags.get(start..end).ok_or("Missing action fields.")?;
    // Validate the raw count independently of the tolerant reader's capped/default count.
    let count = tags.get(1).filter(|t| t.code == 71).and_then(|t| t.value.trim().parse::<usize>().ok()).ok_or("Invalid action selection count.")?;
    if count > super::MAX_NODES {
        return Err("Action selection exceeds the edit limit.".into());
    }
    let expected = [70, 71].into_iter().chain(std::iter::repeat_n(330, count)).chain([1010, 1020, 1030]);
    if !tags.iter().map(|t| t.code).eq(expected) || action.selection.len() != count {
        return Err("The stored action selection isn't in a form this editor can safely rewrite.".into());
    }
    if action.selection == selection {
        return Ok(());
    }
    // Preserve the count's original spelling too when only the selected handles change.
    let mut count_tag = tags.get(1).ok_or("Missing action selection count.")?.clone();
    if count != selection.len() {
        count_tag.value = selection.len().to_string();
    }
    let replacement = std::iter::once(count_tag).chain(selection.iter().map(|h| RawTag { code: 330, value: h.hex() }));
    object.tags.splice(start + 1..start + 2 + count, replacement);
    Ok(())
}

/// Prepare an edit to a saved Stretch action's own frame (its stretch-frame rectangle/polygon)
/// — the same change dragging a frame corner's grip inside a real Block Editor makes, through
/// the stored `AcDbBlockStretchAction`'s own `72,(1011,1021)*n` region (`author::stretch_object`
/// writes exactly this shape, group codes checked against the public DXF Reference's
/// `AcDbBlockStretchAction`). Validated the same way BACTIONTOOL's fresh-authoring `frame`
/// parameter already is (at least 2 points, every coordinate finite) plus this build's own
/// structural-admission discipline (`apply_value_set`'s own doc comment explains why): the
/// region must already match exactly `72` followed by `n` `(1011,1021)` pairs and then the
/// vertices count (`73`), or this refuses rather than guessing where the region starts and
/// ends. The frame's own point *count* may change (a polygon gaining or losing a corner is a
/// structural edit, unlike every other field `edit.rs` touches) — only the frame region itself
/// is spliced; the listed vertices, distance multiplier/angle offset, connections and every
/// other opaque tag are left exactly as stored.
/// The result of removing a parameter or action node: the objects to drop entirely from
/// `Drawing::foreign.objects` (`removed`, including any cascaded dependent actions) and the
/// evaluation graph's own object with those same handles already stripped from its member
/// list (`graph`) — the caller installs both atomically (never one without the other, or the
/// graph would list a member handle that no longer has an object). `detached` names every
/// action (node, name) removed only because it depended on the parameter being removed (empty
/// for [`remove_action`], and for [`remove_parameter`] when nothing depended on it).
pub struct RemovalPlan {
    pub removed: Vec<Handle>,
    pub graph: ForeignObject,
    pub detached: Vec<(i32, String)>,
}

/// The validated `ACAD_EVALUATION_GRAPH` object block `block`'s xdict currently points at — the
/// same lookup [`validate_graph_identity`] re-validates structurally, returned as an owned clone
/// ready for a member-list edit. Unlike [`validate_graph_identity`] (which only checks shape),
/// this is the object [`remove_graph_members`] actually rewrites.
fn located_graph(d: &Drawing, block: &str) -> Result<ForeignObject, String> {
    let key = ("BLOCK_RECORD".to_string(), block.trim().to_ascii_uppercase());
    let xdict = d.foreign.records.get(&key).and_then(|r| r.xdict).ok_or("Missing graph dictionary.")?;
    let dict = d.foreign.objects.iter().find(|o| o.handle == xdict).ok_or("Missing graph dictionary object.")?;
    let mut entries = dict.tags.iter().enumerate().filter(|(_, t)| t.code == 3 && t.value.eq_ignore_ascii_case("ACAD_ENHANCEDBLOCK"));
    let (entry, _) = entries.next().ok_or("Missing graph dictionary entry.")?;
    if entries.next().is_some() {
        return Err("Ambiguous graph dictionary entry.".into());
    }
    let graph_handle = dict
        .tags
        .get(entry + 1)
        .filter(|t| matches!(t.code, 350 | 360))
        .and_then(|t| Handle::parse_hex(&t.value))
        .ok_or("Missing evaluation graph.")?;
    let mut graphs = d.foreign.objects.iter().filter(|o| o.handle == graph_handle);
    let graph = graphs.next().ok_or("Missing evaluation graph object.")?;
    if graphs.next().is_some() {
        return Err("Ambiguous evaluation graph object handle.".into());
    }
    if !graph.kind.eq_ignore_ascii_case("ACAD_EVALUATION_GRAPH") {
        return Err("Missing evaluation graph object.".into());
    }
    Ok(graph.clone())
}

/// Strip every handle in `remove` from `graph`'s own `AcDbEvalGraph` member list (each a plain
/// `360`-coded handle — [`author::graph_object`]'s own exact, never-mixed layout; any other
/// shape refuses rather than guessing which entries are members). Errors, changing nothing,
/// unless every handle in `remove` was found exactly once (never a silent partial removal).
fn remove_graph_members(graph: &mut ForeignObject, remove: &[Handle]) -> Result<(), String> {
    let (start, end) = subclass_bounds(graph, "AcDbEvalGraph")?;
    let tags = graph.tags.get(start..end).ok_or("Missing graph members.")?;
    if tags.iter().any(|t| t.code != 360) {
        return Err("Unsupported evaluation graph layout; refusing a structural rewrite.".into());
    }
    let mut seen: HashSet<Handle> = HashSet::new();
    let kept: Vec<RawTag> = tags
        .iter()
        .filter(|t| match Handle::parse_hex(&t.value) {
            Some(h) if remove.contains(&h) => {
                seen.insert(h);
                false
            }
            _ => true,
        })
        .cloned()
        .collect();
    if seen.len() != remove.len() {
        return Err("Could not locate every member to remove in the evaluation graph.".into());
    }
    graph.tags.splice(start..end, kept);
    Ok(())
}

/// Every action in `graph` that depends on parameter node `node`: its own driving connection(s)
/// (`Action::connections`), a Rotate/Scale action's optional base-point connection (see
/// [`apply_action_base_connection`]'s own doc comment), or — for a Lookup action — any of its
/// table's own input or output columns (`ActionKind::Lookup`'s own `columns`). Matches
/// generically on the data [`super::dynamic_block`] already reads back, rather than re-deriving
/// it from raw tags, so this agrees with the reader by construction.
fn dependents_of(graph: &super::DynamicBlock, node: i32) -> Vec<(i32, String)> {
    graph
        .actions
        .iter()
        .filter(|a| {
            a.connections.iter().any(|(n, _)| *n == node)
                || matches!(&a.kind, super::ActionKind::Rotate { base_connection: Some(n), .. } if *n == node)
                || matches!(&a.kind, super::ActionKind::Scale { base_connection: Some(n), .. } if *n == node)
                || matches!(&a.kind, super::ActionKind::Lookup { columns, .. } if columns.iter().any(|c| c.node == node))
        })
        .map(|a| (a.node, a.name.clone()))
        .collect()
}

/// Remove an existing parameter node from a saved graph, with dependent-action handling:
/// `cascade: false` refuses, changing nothing, when any action still connects to it (naming
/// every one by node and name in the error, so the caller can decide); `cascade: true` removes
/// the parameter *and* every dependent action together in one atomic [`RemovalPlan`]. Cascading
/// a whole dependent action — rather than surgically clearing just the one stale connection
/// inside it and leaving the rest of the action alone — is an intentionally coarser, but always
/// safe and never-dangling, simplification: every action this build's own `author` module ever
/// writes connects to exactly one distinct parameter node (Lookup's own multi-column table is
/// the sole exception, and is cascaded whole for the same reason — a lookup table missing one
/// of its own input columns is not a well-formed table, not a smaller valid one), so there is no
/// "other half" of such an action left to preserve once its one connected parameter is gone. A
/// future slice reconnecting a surviving multi-connection action for a richer native file is
/// still open; this always gets rid of the connection cleanly rather than leaving a dangling
/// reference, which is the invariant this fn exists to guarantee.
pub fn remove_parameter(d: &Drawing, block: &str, node: i32, cascade: bool) -> Result<RemovalPlan, String> {
    validate_graph_identity(d, block)?;
    let graph_model = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
    let mut parameters = graph_model.parameters.iter().filter(|p| p.node == node);
    let parameter = parameters.next().ok_or("Parameter node not found.")?;
    if parameters.next().is_some() || graph_model.actions.iter().any(|a| a.node == node) {
        return Err("Ambiguous parameter node.".into());
    }
    let dependents = dependents_of(&graph_model, node);
    if !dependents.is_empty() && !cascade {
        let names: Vec<String> = dependents.iter().map(|(n, name)| format!("{name} (node {n})")).collect();
        return Err(format!(
            "Parameter node {node} is still connected to {} {}: {}. Pass `cascade: true` to remove them together, or detach/remove them first.",
            dependents.len(),
            if dependents.len() == 1 { "action" } else { "actions" },
            names.join(", ")
        ));
    }
    let mut removed = vec![parameter.handle];
    for (dep_node, _) in &dependents {
        let action = graph_model.actions.iter().find(|a| a.node == *dep_node).ok_or("Dependent action node not found.")?;
        removed.push(action.handle);
    }
    let mut graph = located_graph(d, block)?;
    remove_graph_members(&mut graph, &removed)?;
    Ok(RemovalPlan { removed, graph, detached: dependents })
}

/// Remove an existing action node from a saved graph. No other graph member can depend on an
/// action (only parameters are ever named by a connection, base-point connection or lookup
/// column), so this never has a dependent to cascade or report — just the one object and its
/// own graph-member entry.
pub fn remove_action(d: &Drawing, block: &str, node: i32) -> Result<RemovalPlan, String> {
    validate_graph_identity(d, block)?;
    let graph_model = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
    let mut actions = graph_model.actions.iter().filter(|a| a.node == node);
    let action = actions.next().ok_or("Action node not found.")?;
    if actions.next().is_some() || graph_model.parameters.iter().any(|p| p.node == node) {
        return Err("Ambiguous action node.".into());
    }
    let removed = vec![action.handle];
    let mut graph = located_graph(d, block)?;
    remove_graph_members(&mut graph, &removed)?;
    Ok(RemovalPlan { removed, graph, detached: Vec::new() })
}

/// Whether parameter kind `target` may drive an action of `kind` through its own *main* data
/// connection(s) — read off the exact same value-shape matches `apply.rs`'s own `current`/
/// `delta`/`rotation_delta`/`scale_ratio` already make at evaluation time, never a separately
/// guessed rule. A Flip action's single connection is matched by literal parameter-kind
/// identity in `apply.rs` (not by value shape), so it accepts only another Flip parameter;
/// every other connected action kind here (Stretch/Move/Array/PolarStretch/Rotate/Scale) reads
/// its connected parameter through `current()`'s generic `Val::Point`/`Val::Points` shape, so
/// any parameter kind producing that shape is accepted — Point and BasePoint give `Val::Point`;
/// Linear, Rotation, Polar, Xy and Alignment give `Val::Points` (Rotate/Scale additionally need
/// `Val::Points` specifically, since `rotation_delta`/`scale_ratio` only accept two-point
/// values, so a one-point Point/BasePoint target is rejected for those two, even though
/// Stretch/Move/Array/PolarStretch accept it). Visibility and Lookup parameters produce neither
/// shape (`current()` returns `None` for a bare Lookup; Visibility's own `Val::Text` is never
/// read by any of these action kinds) and are never accepted.
fn connection_compatible(action: &super::ActionKind, target: &ParameterKind) -> bool {
    let is_point = matches!(target, ParameterKind::Point { .. } | ParameterKind::BasePoint { .. });
    let is_points = matches!(
        target,
        ParameterKind::Linear { .. }
            | ParameterKind::Rotation { .. }
            | ParameterKind::Polar { .. }
            | ParameterKind::Xy { .. }
            | ParameterKind::Alignment { .. }
    );
    match action {
        super::ActionKind::Flip => matches!(target, ParameterKind::Flip { .. }),
        super::ActionKind::Rotate { .. } | super::ActionKind::Scale { .. } => is_points,
        super::ActionKind::Stretch { .. }
        | super::ActionKind::Move { .. }
        | super::ActionKind::Array { .. }
        | super::ActionKind::PolarStretch { .. } => is_point || is_points,
        _ => false,
    }
}

/// The subclass and `(node-code, property-code)` pairs [`rewired_action_connection`] rewrites
/// for action kind `kind` — exactly the group codes `author.rs`'s own writers use for each
/// action's main data connection(s), never its base-point connection (already edited
/// separately by [`apply_action_base_connection`]): `AcDbBlockStretchAction`/
/// `AcDbBlockMoveAction`/`AcDbBlockArrayAction`/`AcDbBlockPolarStretchAction` each write two
/// (92/301, 93/302); `AcDbBlockRotationAction`/`AcDbBlockScaleAction` write one (94/303);
/// `AcDbBlockFlipAction` writes four (92/301…95/304 — see `flip_action_object`'s own doc
/// comment for why all four stay in sync even though only the first is evaluated). A Lookup
/// action's own table columns are not covered here (see [`rewired_action_connection`]'s own
/// doc comment for why).
fn connection_layout(kind: &super::ActionKind) -> Option<(&'static str, &'static [(i32, i32)])> {
    match kind {
        super::ActionKind::Stretch { .. } => Some(("AcDbBlockStretchAction", [(92, 301), (93, 302)].as_slice())),
        super::ActionKind::Move { .. } => Some(("AcDbBlockMoveAction", [(92, 301), (93, 302)].as_slice())),
        super::ActionKind::Array { .. } => Some(("AcDbBlockArrayAction", [(92, 301), (93, 302)].as_slice())),
        super::ActionKind::PolarStretch { .. } => Some(("AcDbBlockPolarStretchAction", [(92, 301), (93, 302)].as_slice())),
        super::ActionKind::Rotate { .. } => Some(("AcDbBlockRotationAction", [(94, 303)].as_slice())),
        super::ActionKind::Scale { .. } => Some(("AcDbBlockScaleAction", [(94, 303)].as_slice())),
        super::ActionKind::Flip => Some(("AcDbBlockFlipAction", [(92, 301), (93, 302), (94, 303), (95, 304)].as_slice())),
        _ => None,
    }
}

/// Rewire a saved action's own main data connection(s) from whichever single parameter node it
/// currently follows to a different one (`target`), the general-graph-editing operation real
/// AutoCAD's Block Editor allows: dragging an action's connection line off one parameter's grip
/// and onto another's. Available for Stretch, Move, Array, PolarStretch, Rotate, Scale and Flip
/// — every action kind whose connections [`connection_layout`] knows how to locate and rewrite
/// structurally. **Not available for Lookup**: its table has a separate input column per
/// parameter (arbitrary width) rather than one shared node repeated across fixed property
/// pairs, so "the one node it follows" isn't well-defined for it; remove and re-author the
/// table instead (`remove_action` + a fresh `bactiontool` "lookup" call), which is always safe
/// and never leaves a partial table. Refuses, changing nothing, when: the action node doesn't
/// exist or is ambiguous; its connections don't all name the same single parameter node already
/// (an unsupported, non-self-authored shape — never guessed at); `target` doesn't name an
/// existing parameter node in this same block; or `target`'s own kind cannot drive this action
/// kind (see [`connection_compatible`]). Rewiring to the parameter already connected is a safe
/// no-op (returns the object unchanged rather than erroring).
pub fn rewired_action_connection(d: &Drawing, block: &str, node: i32, target: i32) -> Result<ForeignObject, String> {
    let (graph, action, mut object) = located_action(d, block, node)?;
    let Some((subclass, pairs)) = connection_layout(&action.kind) else {
        return Err(
            "Rewiring the connected parameter is available for Stretch, Move, Array, PolarStretch, Rotate, Scale and Flip actions only (a Lookup \
             action's own table columns are not supported yet; remove and re-author it instead)."
                .into(),
        );
    };
    let (start, end) = subclass_bounds(&object, subclass)?;
    let mut current_nodes: HashSet<i32> = HashSet::new();
    for (node_code, _) in pairs {
        let mut matches = object.tags.iter().enumerate().take(end).skip(start).filter(|(_, t)| t.code == *node_code);
        let field = matches.next().ok_or("Missing connection field; refusing a structural rewrite.")?;
        if matches.next().is_some() {
            return Err("Ambiguous connection field.".into());
        }
        let n: i32 = field.1.value.trim().parse().map_err(|_| "Invalid connection node id.".to_string())?;
        current_nodes.insert(n);
    }
    if current_nodes.len() != 1 {
        return Err("This action's own connections don't all name the same parameter; rewiring isn't supported for this shape.".into());
    }
    let old = *current_nodes.iter().next().ok_or("Missing connection.")?;
    if old == target {
        return Ok(object);
    }
    let target_param = graph.parameters.iter().find(|p| p.node == target).ok_or("`target` must name an existing parameter node in this block.")?;
    if !connection_compatible(&action.kind, &target_param.kind) {
        return Err("That parameter's value cannot drive this action; the two kinds are incompatible.".into());
    }
    for (node_code, _) in pairs {
        overwrite_one(&mut object, start, end, *node_code, target.to_string())?;
    }
    Ok(object)
}

/// The one action object node `node` names, re-validated against the whole raw graph, alongside
/// the graph model itself (so a caller can look up other parameters/actions by node without a
/// second read). A clone of the object, ready for in-place tag edits.
fn located_action(d: &Drawing, block: &str, node: i32) -> Result<(super::DynamicBlock, super::Action, ForeignObject), String> {
    validate_graph_identity(d, block)?;
    let graph = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
    let mut actions = graph.actions.iter().filter(|a| a.node == node);
    let action = actions.next().ok_or("Action node not found.")?.clone();
    if actions.next().is_some() || graph.parameters.iter().any(|p| p.node == node) {
        return Err("Ambiguous action node.".into());
    }
    let mut objects = d.foreign.objects.iter().filter(|o| o.handle == action.handle);
    let object = objects.next().ok_or("Action object not found.")?.clone();
    if objects.next().is_some() {
        return Err("Ambiguous action object handle.".into());
    }
    Ok((graph, action, object))
}

fn apply_action_frame(action: &super::Action, object: &mut ForeignObject, frame: &[Vec2]) -> Result<(), String> {
    if frame.len() < 2 || frame.len() > super::MAX_NODES {
        return Err("A stretch frame needs between 2 and 10000 points.".into());
    }
    if frame.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return Err("Frame points must be finite.".into());
    }
    let super::ActionKind::Stretch { frame: current, .. } = &action.kind else {
        return Err("Frame editing is available for Stretch actions only.".into());
    };
    let (start, end) = subclass_bounds(object, "AcDbBlockStretchAction")?;
    let mut markers = object.tags.iter().enumerate().take(end).skip(start).filter(|(_, t)| t.code == 72);
    let frame_start = markers.next().map(|(i, _)| i).ok_or("Missing stretch frame region.")?;
    if markers.next().is_some() {
        return Err("Ambiguous stretch frame region.".into());
    }
    let region_len =
        1usize.checked_add(current.len().checked_mul(2).ok_or("Stretch frame region overflows.")?).ok_or("Stretch frame region overflows.")?;
    let frame_end = frame_start.checked_add(region_len).ok_or("Stretch frame region overflows.")?;
    if frame_end > end {
        return Err("Stretch frame region exceeds its own subclass.".into());
    }
    let expected: Vec<i32> = std::iter::once(72).chain(std::iter::repeat_n([1011, 1021], current.len()).flatten()).collect();
    let actual: Vec<i32> = object.tags.get(frame_start..frame_end).into_iter().flatten().map(|t| t.code).collect();
    if actual != expected {
        return Err("The stored stretch frame isn't in a form this editor can safely rewrite.".into());
    }
    // The tag right after the frame region must be the vertices count (73) — confirms this is
    // really the frame region bounded correctly, not some other 72-coded data this build
    // doesn't expect to find here.
    if object.tags.get(frame_end).map(|t| t.code) != Some(73) {
        return Err("The stored stretch frame isn't in a form this editor can safely rewrite.".into());
    }
    if current.as_slice() == frame {
        return Ok(());
    }
    let mut replacement = vec![RawTag { code: 72, value: frame.len().to_string() }];
    for p in frame {
        replacement.push(RawTag { code: 1011, value: p.x.to_string() });
        replacement.push(RawTag { code: 1021, value: p.y.to_string() });
    }
    object.tags.splice(frame_start..frame_end, replacement);
    Ok(())
}
