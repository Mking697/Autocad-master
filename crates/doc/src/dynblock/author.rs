//! Authoring one Linear parameter and its paired Stretch action into a block's dynamic-block
//! data: the smallest vertical slice of authoring (`docs/gaps.md`'s Top-10 #4 / F3). It builds
//! exactly what this module's reader ([`super::dynamic_block`]) expects, so a block authored here
//! reads back — and drags — like one made in another program: an `ACAD_ENHANCEDBLOCK` xdict
//! entry on the block's `BLOCK_RECORD`, pointing at an `ACAD_EVALUATION_GRAPH` that lists a
//! `BLOCKLINEARPARAMETER` and, when given, a `BLOCKSTRETCHACTION` connected to its end point.
//! Group codes were checked against the public DXF Reference's
//! BLOCKLINEARPARAMETER/BLOCKSTRETCHACTION entries for the numbers only (no text copied); the
//! layout otherwise matches [`super`]'s own reader, which is all CADCraft itself needs to agree
//! with.
//!
//! Handles are placeholders freshly minted with [`Drawing::new_handle`]: the DXF/DWG writer
//! remaps every kept object's handle and reference on save (`crates/io/src/dxf_raw.rs`'s
//! `finish`), so authoring code never predicts the file's eventual handles.
//!
//! This slice supports authoring any number of parameter/action pairs per block: authoring a
//! first pair creates a fresh graph; authoring another pair — whether after BSAVE/BCLOSE
//! committed the first one and BEDIT reopened it, or later in the SAME still-open BEDIT session
//! (BSAVE without a BCLOSE in between; `BlockEdit::save_block_editor` in `crates/engine` keeps
//! the editor's own live document's foreign data in step with what it just wrote, so the next
//! `author_*` call reads the same committed graph either way) — appends the new pair's own
//! graph ids onto the existing, already-validated graph rather than replacing it; a block whose
//! own xdict already holds dynamic-block-shaped data this build cannot safely read (from
//! another program, or damaged) is refused rather than merged with or corrupted.
//!
//! The action moves its whole selection (no per-vertex restriction): `vertices` (`731/94`) stays
//! empty, because listing an object there with no indices would move *nothing* of it — the
//! reader's `move_entity` only takes the whole-object path when an object isn't in that list at
//! all. Selection alone (`71`/`330`) decides what moves.

use cadcraft_geom::{Vec2, Vec3};

use crate::foreign::ForeignObject;
use crate::{Drawing, Handle, RawTag};

use super::ValueSet;

fn tag(code: i32, value: impl Into<String>) -> RawTag {
    RawTag { code, value: value.into() }
}

/// A point written as `code`, `code + 10`, `code + 20`.
fn point_tags(code: i32, p: Vec3) -> Vec<RawTag> {
    vec![tag(code, p.x.to_string()), tag(code + 10, p.y.to_string()), tag(code + 20, p.z.to_string())]
}

/// A Linear parameter to author: a distance between `base` and `end`
/// (`AcDbBlock2PtParameter` + `AcDbBlockLinearParameter`).
#[derive(Clone, Debug, PartialEq)]
pub struct LinearParam {
    pub base: Vec3,
    pub end: Vec3,
    /// The property name a reference's Properties palette shows ("Distance1").
    pub label: String,
    pub description: String,
    /// The value moves both points apart from their midpoint (`true`) or just the end point.
    pub from_midpoint: bool,
    /// Limits on the distance (minimum/maximum/increment/an allowed-values list); `allowed()`
    /// (`dynblock/apply.rs`) already clamps both a typed Properties value and a dragged grip to
    /// this set when reading a parameter authored by another program, so authoring it here is
    /// the only missing piece. Defaults to no limits, matching a plain AutoCAD Linear parameter.
    pub values: ValueSet,
}

/// A Stretch action paired with the Linear parameter: dragging its end point moves `selection`'s
/// objects, whole, by the same amount. `frame` is kept for the block editor and for carrying
/// other parameters along; it does not gate `selection` itself (see the module comment).
#[derive(Clone, Debug, PartialEq)]
pub struct StretchAction {
    /// The entities it moves.
    pub selection: Vec<Handle>,
    /// The stretch frame: two opposite corners, or a polygon of 3 or more points.
    pub frame: Vec<Vec2>,
    /// Shown in the block editor ("Stretch1").
    pub name: String,
}

/// A Scale action paired with the Linear parameter: changing its distance scales `selection`'s
/// objects, whole, uniformly about the parameter's base point by the ratio the distance changed
/// (unlike Stretch, there is no frame — every selected object scales, the same whole-selection
/// shape [`MoveAction`] uses).
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleAction {
    /// The entities it scales.
    pub selection: Vec<Handle>,
    /// Shown in the block editor ("Scale1").
    pub name: String,
}

/// A Point parameter to author: a single draggable position
/// (`AcDbBlock1PtParameter` + `AcDbBlockPointParameter`).
#[derive(Clone, Debug, PartialEq)]
pub struct PointParam {
    pub at: Vec3,
    /// The property name a reference's Properties palette shows ("Position1").
    pub label: String,
    pub description: String,
}

/// A Move action paired with the Point parameter: dragging the point moves `selection`'s objects,
/// whole, by the same amount (no stretch frame — a Move action always moves its whole selection).
#[derive(Clone, Debug, PartialEq)]
pub struct MoveAction {
    /// The entities it moves.
    pub selection: Vec<Handle>,
    /// Shown in the block editor ("Move1").
    pub name: String,
}

/// An XY parameter to author: horizontal and vertical distances from `base` to `end`
/// (`AcDbBlock2PtParameter` + `AcDbBlockXYParameter`), shown on a reference as one draggable
/// point grip rather than Linear's one-axis handle (see [`xy_object`]'s own doc comment). Like
/// [`super::ParameterKind::Xy`] on the reading side, a shared label prefix supplies the
/// reference's `<label> X` and `<label> Y` properties. Separate native labels and per-axis
/// value sets are not modelled. This writer targets CADCraft's own reader; native XY schema
/// completeness and interoperability with other programs have not been independently verified.
#[derive(Clone, Debug, PartialEq)]
pub struct XyParam {
    pub base: Vec3,
    pub end: Vec3,
    /// The property name a reference's Properties palette shows ("Position1").
    pub label: String,
    pub description: String,
}

/// A Polar parameter to author: a distance and an angle from `base`, `end` giving its current
/// distance and direction (`AcDbBlock2PtParameter` + `AcDbBlockPolarParameter`), the same
/// base/end shape [`RotationParam`] uses for its own angle. A real `AcDbBlockPolarParameter`
/// also carries a second reference property naming the angle ("Distance"/"Angle"); this build
/// only authors the distance's own name/description, mirroring the narrow scope this module's
/// reader already reads for a Polar parameter authored by another program, see
/// [`super::ParameterKind::Polar`]'s own doc comment.
#[derive(Clone, Debug, PartialEq)]
pub struct PolarParam {
    pub base: Vec3,
    pub end: Vec3,
    /// The property name a reference's Properties palette shows ("Distance1").
    pub label: String,
    pub description: String,
}

/// An Array action paired with the Point or XY parameter (see [`author_point_array`]/
/// [`author_xy_array`]): moving its position grip repeats `selection`'s objects in a real 2D
/// grid — `column_spacing` apart along the block's own X axis (driven by the parameter's
/// `DisplacementX` connection) and `row_spacing` apart along its Y axis (`DisplacementY`),
/// independently. `row_spacing == 0.0` means no row axis at all (a pure 1D column repeat, this
/// build's original shape before `row_spacing` was authorable). See
/// [`super::ActionKind::Array`]'s own doc comment for the disclosed best-effort connection
/// shape — no real `BLOCKARRAYACTION` object authored by AutoCAD was available on this machine
/// to check byte-for-byte, clean-room.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayAction {
    /// The entities it repeats.
    pub selection: Vec<Handle>,
    /// The distance between columns (`AcDbBlockArrayAction`'s own `ColumnOffset`, 141); must be
    /// a positive, finite number.
    pub column_spacing: f64,
    /// The distance between rows (`AcDbBlockArrayAction`'s own `RowOffset`, 140); `0.0` (the
    /// default) means no row axis — the grid stays one row tall regardless of the parameter's
    /// own Y displacement. Must be finite and non-negative.
    pub row_spacing: f64,
    /// Shown in the block editor ("Array1").
    pub name: String,
}

/// A Rotation parameter to author: an angle about `base`, `end` giving its current angle and
/// radius (`AcDbBlock2PtParameter` + `AcDbBlockRotationParameter`).
#[derive(Clone, Debug, PartialEq)]
pub struct RotationParam {
    pub base: Vec3,
    pub end: Vec3,
    /// The property name a reference's Properties palette shows ("Angle1").
    pub label: String,
    pub description: String,
    /// Limits on the angle, in radians (`allowed()` in `dynblock/apply.rs` converts a typed
    /// degrees value with `to_radians()` before clamping against this, so minimum/maximum/
    /// increment here are already radians, not degrees). Defaults to no limits (a full turn).
    pub values: ValueSet,
}

/// A Rotate action paired with the Rotation parameter: dragging the angle grip turns
/// `selection`'s objects, whole, about the parameter's base point by the same angle.
#[derive(Clone, Debug, PartialEq)]
pub struct RotateAction {
    /// The entities it rotates.
    pub selection: Vec<Handle>,
    /// Shown in the block editor ("Rotate1").
    pub name: String,
}

/// An Alignment parameter to author: an alignment direction between `base` and `end`
/// (`AcDbBlock2PtParameter` + `AcDbBlockAlignmentParameter`). Unlike every other two-point
/// parameter here, a real `AcDbBlockAlignmentParameter` carries no label/description group
/// codes and shows no property in a reference's Properties palette (see
/// [`super::ParameterKind::Alignment`]'s own doc comment) — and it pairs with no action: in
/// real AutoCAD it aligns the whole reference with nearby geometry at insertion/drag time
/// through its own grip. [`super::grips::grips`] now gives it that grip, and
/// [`super::apply::drag_grip`] now gives dragging it a bounded, documented align-to-geometry
/// behaviour (see that function's own doc comment for the exact scope and tolerances) — this
/// authoring side (writing the parameter itself) is unaffected by that.
#[derive(Clone, Debug, PartialEq)]
pub struct AlignmentParam {
    pub base: Vec3,
    pub end: Vec3,
}

/// A Flip parameter to author: a reflection line between `base` and `end`
/// (`AcDbBlock2PtParameter` + `AcDbBlockFlipParameter`). Unlike every other two-point parameter
/// here, the line itself never moves — only a boolean toggle, named by `base_state_label`/
/// `flipped_state_label` ("Not flipped"/"Flipped" by default in AutoCAD).
#[derive(Clone, Debug, PartialEq)]
pub struct FlipParam {
    pub base: Vec3,
    pub end: Vec3,
    /// The property name a reference's Properties palette shows ("Flip1").
    pub label: String,
    pub description: String,
    pub base_state_label: String,
    pub flipped_state_label: String,
}

/// A Flip action paired with the Flip parameter: toggling the state mirrors `selection`'s
/// objects, whole, about the parameter's own reflection line.
#[derive(Clone, Debug, PartialEq)]
pub struct FlipAction {
    /// The entities it mirrors.
    pub selection: Vec<Handle>,
    /// Shown in the block editor ("Flip1").
    pub name: String,
}

/// A BasePoint parameter to author: moving the block's own base point
/// (`AcDbBlock1PtParameter` + `AcDbBlockBasepointParameter`). Pairs with no action: dragging its
/// grip only changes the stored value `dynblock::apply`'s own `ParameterKind::BasePoint` grip
/// arm already reads back (see that module's `GripPart::At` match) — `author_base_point` is the
/// missing write side. Unlike Point, a real `AcDbBlockBasepointParameter` carries no label or
/// description group codes and exposes no property in a reference's Properties palette, the
/// same as Alignment (see [`super::ParameterKind::BasePoint`]'s own doc comment), and after the
/// 1-point parameter's own point (1010, which also carries the parameter's grip id, 93) it
/// writes two further points (1011, 1012; group codes checked against ACadSharp's MIT-licensed
/// `BlockBasePointParameter`/its DWG reader's `readBlockBasePointParameter`, for the group-code
/// numbers only, no text copied: `Point1011`/`Point1012` following the base `AcDbBlock1PtParameter`
/// read). This build's reader does not read them back; they are written only because other
/// programs' readers expect the groups to be present (the same conservative choice
/// `rotate_object`/`scale_object` make for their own base-point placeholders).
#[derive(Clone, Debug, PartialEq)]
pub struct BasePointParam {
    pub at: Vec3,
}

/// A fixed table of values, authored together with its own input parameter(s) and Lookup action
/// in one [`author_lookup`] call. **Model-limitation decision (see `plan/STATUS.md`'s
/// 2026-11-27c entry for the prior attempt that hit this wall and was reverted, and the
/// 2026-12-29g entry for this widening):** a real `BLOCKLOOKUPPARAMETER` needs *separate* input
/// parameters whose current values select a table row, but this build's `BlockEdit`
/// (`crates/engine/src/blockedit.rs`) holds only one `pending_param` slot and one
/// `pending_action` slot — turning `pending_param` into a list was judged a materially bigger,
/// riskier change (every existing match arm across `blockedit.rs` and `bparam.rs` would need
/// auditing) than the problem requires. Instead, every input parameter's full definition travels
/// inside [`LookupAction`] (the paired `pending_action`, authored in the same BACTIONTOOL call as
/// the table), so `pending_param` still holds exactly one value (the Lookup parameter itself) and
/// `pending_action` still holds exactly one value — [`author_lookup`] writes every graph member
/// (every input parameter, the Lookup parameter, the Lookup action) from that one pair in a
/// single call. This is a smaller, equally-correct alternative to a multi-parameter `BlockEdit`,
/// not a shortcut around the real requirement: the authored file still has real,
/// independently-grip-able parameters wired together exactly as a native Lookup block would.
///
/// **Scope, as of the 2026-12-29g widening**: [`LookupAction::inputs`] now holds any number of
/// Linear input parameters (at least one, at most [`MAX_LOOKUP_INPUTS`]) — matching real
/// AutoCAD's own `BLOCKLOOKUPPARAMETER`/`BLOCKLOOKUPACTION`, which already support an arbitrary
/// number of input columns. Each table row now has `inputs.len() + 1` cells: one value per input
/// (in the same order as `inputs`, compared against that input's current Distance), then the one
/// output value. **Still scoped out**: only Linear parameters are supported as inputs (the
/// simplest, most common real-world case — a visibility-style size switch keyed by one or more
/// stretch distances), non-Linear inputs (Rotation, Xy, …) and multiple *output* columns (which
/// would need more than one Lookup parameter, hitting the same `pending_param` single-slot limit
/// this module's own doc comment above explains) are a later increment;
/// [`super::ActionKind::Lookup`]'s reader already supports both, so reading a richer table
/// authored by another program continues to work. The Block Authoring Palette's own row editor
/// (`cadcraft_ui_egui::authoring_palette`) still only shows/edits a single-input table; an
/// action authored with more than one input via the JSON API is readable and evaluates
/// correctly, but its row editor UI is not shown for it (disclosed in that module's own doc
/// comment).
#[derive(Clone, Debug, PartialEq)]
pub struct LookupParam {
    pub at: Vec3,
    /// The property name a reference's Properties palette shows (\"Lookup1\").
    pub label: String,
    pub description: String,
}

/// A Lookup action paired with the Lookup parameter: `inputs` are authored alongside it in the
/// same call (see [`LookupParam`]'s own doc comment for why), `rows` is the table itself — each
/// row has `inputs.len() + 1` cells, one input value per input parameter (same order as
/// `inputs`) then one output value, each input cell compared against its own input parameter's
/// current Distance (numeric comparison, matching [`super::reference`]'s own `same()`).
/// `unmatched` is shown when no row's inputs all match (\"Custom\" in real AutoCAD).
#[derive(Clone, Debug, PartialEq)]
pub struct LookupAction {
    /// The input parameters, authored alongside the Lookup parameter and action: at least one,
    /// at most [`MAX_LOOKUP_INPUTS`].
    pub inputs: Vec<LinearParam>,
    /// Each row has exactly `inputs.len() + 1` cells (every row the same width): the input
    /// values in `inputs`' own order, then the output value.
    pub rows: Vec<Vec<String>>,
    pub unmatched: String,
    /// Shown in the block editor (\"Lookup1\").
    pub name: String,
}

/// Hostile-input cap on a lookup table's row count (mirrors `dynblock/apply.rs`'s own
/// `MAX_ARRAY_ACTION_COPIES`): a JSON `bactiontool` call's `rows` array is bounded before any
/// allocation proportional to its length.
pub const MAX_LOOKUP_ROWS: usize = 2000;

/// Hostile-input cap on a lookup table's input-parameter count: bounds the graph-node and
/// per-row-cell allocations an authored table's `inputs`/`rows` width drives before they happen.
pub const MAX_LOOKUP_INPUTS: usize = 64;

/// The input Linear parameter of a Lookup table, written at graph id `node` (not necessarily 1 —
/// see [`author_lookup`], which gives the input parameter, the Lookup parameter and the Lookup
/// action graph ids 1, 2 and 3 respectively). Otherwise identical to [`parameter_object`].
fn lookup_input_object(handle: Handle, owner: Handle, node: i32, p: &LinearParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, p.label.clone()));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock2PtParameter"));
    tags.extend(point_tags(1010, p.base));
    tags.extend(point_tags(1011, p.end));
    tags.push(tag(177, if p.from_midpoint { "1" } else { "0" }));
    tags.push(tag(170, "2"));
    tags.push(tag(91, "10")); // base grip id
    tags.push(tag(91, "11")); // end grip id
    tags.push(tag(100, "AcDbBlockLinearParameter"));
    tags.push(tag(305, p.label.clone()));
    tags.push(tag(306, p.description.clone()));
    tags.extend(value_set_tags(&p.values));
    ForeignObject { handle, kind: "BLOCKLINEARPARAMETER".into(), tags, native_dwg: None }
}

/// A Lookup parameter at graph id `node` (`AcDbBlock1PtParameter` + `AcDbBlockLookupParameter`,
/// grip id `90`, the next free id after this module's other one-grip parameters: `20`, `30`,
/// `40`, `50`, `60`, `70`, `80`). Group codes 303/304 for label/description checked against
/// [`super::parameter`]'s own `\"BLOCKLOOKUPPARAMETER\"` reader arm — this writer targets that
/// reader exactly, so the two agree by construction; native interoperability (whether AutoCAD
/// itself writes label/description at 303/304 for this parameter type) is not independently
/// verified, clean-room.
fn lookup_param_object(handle: Handle, owner: Handle, node: i32, p: &LookupParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, p.label.clone()));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock1PtParameter"));
    tags.extend(point_tags(1010, p.at));
    tags.push(tag(93, "90")); // the parameter's own list grip id
    tags.push(tag(100, "AcDbBlockLookupParameter"));
    tags.push(tag(303, p.label.clone()));
    tags.push(tag(304, p.description.clone()));
    ForeignObject { handle, kind: "BLOCKLOOKUPPARAMETER".into(), tags, native_dwg: None }
}

/// A Lookup action at graph id `action_node`, its table naming each of `input_nodes`'s own
/// Distance as one input column (in order) and `lookup_node` (the Lookup parameter's own id) as
/// the one output column — the exact group-code layout [`super::lookup`] (this module's own
/// reader) expects: row/column counts (92/93), a header marker (301), the cells row-major (302),
/// then each column's own header marker (303), parameter id (94), lookup flag (282), unmatched
/// name (305) and property name (304). No selection (71/330): a Lookup action sets another
/// parameter's value, it does not move geometry directly (see [`LookupParam`]'s own doc comment
/// on scope). `a.rows`' own rows are each exactly `input_nodes.len() + 1` cells wide, which the
/// caller ([`author_lookup`]) already validated.
fn lookup_action_object(
    handle: Handle,
    owner: Handle,
    action_node: i32,
    input_nodes: &[i32],
    lookup_node: i32,
    at: Vec3,
    a: &LookupAction,
) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, action_node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, a.name.clone()));
    tags.push(tag(100, "AcDbBlockAction"));
    tags.push(tag(70, "0"));
    tags.push(tag(71, "0")); // no selection: see this fn's own doc comment
    tags.extend(point_tags(1010, at));
    tags.push(tag(100, "AcDbBlockLookupAction"));
    tags.push(tag(92, a.rows.len().to_string()));
    tags.push(tag(93, (input_nodes.len() + 1).to_string()));
    tags.push(tag(301, String::new()));
    for row in &a.rows {
        for cell in row {
            tags.push(tag(302, cell.clone()));
        }
    }
    // One column per input (its Linear parameter's own "UpdatedDistance" connection name, the
    // same one `apply.rs::set_property`'s Linear arm calls `chain()` with after a distance
    // edit — the trigger a Lookup table must match by name, not just by comparable value).
    for &input_node in input_nodes {
        tags.push(tag(303, String::new()));
        tags.push(tag(94, input_node.to_string()));
        tags.push(tag(282, "0"));
        tags.push(tag(305, String::new()));
        tags.push(tag(304, "UpdatedDistance"));
    }
    // The final column: the output (the Lookup parameter's own displayed value).
    tags.push(tag(303, String::new()));
    tags.push(tag(94, lookup_node.to_string()));
    tags.push(tag(282, "1"));
    tags.push(tag(305, a.unmatched.clone()));
    tags.push(tag(304, "LookupString"));
    ForeignObject { handle, kind: "BLOCKLOOKUPACTION".into(), tags, native_dwg: None }
}

/// Author input Linear parameter(s), a Lookup parameter and a Lookup action into block `name`'s
/// dynamic-block data, all in one call — see [`LookupParam`]'s own doc comment for why a single
/// call authors what would otherwise need several separate `BPARAMETER` calls plus one
/// `BACTIONTOOL` call, and for the Linear-inputs-only scope this build supports. A fresh graph
/// (ids 1, 2, …) when nothing is authored yet, or appended after whichever pairs are already
/// there (same rule as [`author_linear_stretch`]). An error, changing nothing, when the block's
/// own xdict holds dynamic-block-shaped data this build cannot safely read, `action.inputs` is
/// empty or has more than [`MAX_LOOKUP_INPUTS`] entries, any input's `base` and `end` are the
/// same point, `action.rows` is empty, has more than [`MAX_LOOKUP_ROWS`] rows, any row's width
/// isn't exactly `action.inputs.len() + 1`, or any row has an empty cell.
pub fn author_lookup(d: &mut Drawing, name: &str, param: &LookupParam, action: &LookupAction) -> Result<(), String> {
    if action.inputs.is_empty() {
        return Err("A Lookup action needs at least one input parameter.".into());
    }
    if action.inputs.len() > MAX_LOOKUP_INPUTS {
        return Err(format!("A Lookup table can have at most {MAX_LOOKUP_INPUTS} input parameters."));
    }
    if action.inputs.iter().any(|input| input.base.xy().near(input.end.xy(), 1e-9)) {
        return Err("Each input parameter's base and end points must not be the same point.".into());
    }
    if action.rows.is_empty() {
        return Err("The Lookup action needs at least one table row.".into());
    }
    if action.rows.len() > MAX_LOOKUP_ROWS {
        return Err(format!("The Lookup table can have at most {MAX_LOOKUP_ROWS} rows."));
    }
    let width = action.inputs.len() + 1;
    if action.rows.iter().any(|r| r.len() != width) {
        return Err(format!("Every table row needs exactly {width} value(s): {} input value(s) then one output value.", action.inputs.len()));
    }
    if action.rows.iter().any(|r| r.iter().any(|v| v.trim().is_empty())) {
        return Err("Every table row needs a non-empty value in every column.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    // Safe: `action.inputs.len()` is already capped at `MAX_LOOKUP_INPUTS` above, well within i32.
    let n_inputs = i32::try_from(action.inputs.len()).unwrap_or(i32::MAX);
    let input_nodes: Vec<i32> = (0..n_inputs).map(|i| node + i).collect();
    let param_node = node + n_inputs;
    let action_node = param_node + 1;
    let mut handles = Vec::with_capacity(action.inputs.len() + 2);
    let mut objects = Vec::with_capacity(action.inputs.len() + 2);
    for (input, &input_node) in action.inputs.iter().zip(&input_nodes) {
        let h = d.new_handle();
        objects.push(lookup_input_object(h, graph, input_node, input));
        handles.push(h);
    }
    let param_h = d.new_handle();
    objects.push(lookup_param_object(param_h, graph, param_node, param));
    handles.push(param_h);
    let action_h = d.new_handle();
    objects.push(lookup_action_object(action_h, graph, action_node, &input_nodes, param_node, param.at, action));
    handles.push(action_h);
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, handles);
        }
        Target::Append { .. } => finish_append(d, graph, objects, handles),
    }
    Ok(())
}

/// A named set of visible objects, part of a [`VisibilityParam`]: the state's name and which of
/// the parameter's `controlled` objects are shown in it (the rest are hidden). This slice leaves
/// a state's "active" list (other parameters/actions shown only in this state) empty — every
/// other parameter stays visible in every state, matching a block with no further authoring.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibilityStateDef {
    pub name: String,
    pub visible: Vec<Handle>,
}

/// A Visibility parameter to author: named states that show or hide `controlled`'s objects — no
/// paired action (a reference's Visibility State property drives it directly, through
/// [`super::set_property`]/[`super::drag_grip`]'s existing Visibility handling, which already
/// reads this shape from other programs' files).
#[derive(Clone, Debug, PartialEq)]
pub struct VisibilityParam {
    pub at: Vec3,
    /// The property name a reference's Properties palette shows ("Visibility1").
    pub label: String,
    pub description: String,
    /// Every object the parameter controls (shown in some states, hidden in others).
    pub controlled: Vec<Handle>,
    pub states: Vec<VisibilityStateDef>,
}

/// Where a new parameter/action pair's objects attach into block `name`: a fresh graph
/// (nothing authored into it yet, so every graph id in this slice's own numbering starts at 1
/// as before) or appended into the one already there (one or more pairs already authored, and
/// currently readable, by any BEDIT session — including a still-open one that already BSAVEd
/// at least once, see `BlockEdit::save_block_editor`'s own doc comment in `crates/engine`),
/// continuing after whichever node ids are already there.
/// Refuses, changing nothing, when the block's own xdict already holds dynamic-block-shaped
/// data this build cannot safely read — appending onto it could silently drop or corrupt
/// something a foreign writer or a damaged file put there that this reader doesn't understand —
/// the same shape of guard this always had, just no longer refusing the ordinary case of a
/// second, readable pair.
enum Target {
    Fresh,
    Append { graph: Handle },
}

/// The `ACAD_EVALUATION_GRAPH` handle block `name`'s own xdict currently points at, the same
/// lookup [`super::edit::validate_graph_identity`] already re-validates structurally (entry
/// marker `ACAD_ENHANCEDBLOCK`, one unambiguous 350/360-coded member) — `None` when the block
/// has no xdict, or dictionary entry, at all.
fn graph_handle(d: &Drawing, name: &str) -> Option<Handle> {
    let key = ("BLOCK_RECORD".to_string(), name.trim().to_ascii_uppercase());
    let xdict = d.foreign.records.get(&key)?.xdict?;
    let dict = d.foreign.objects.iter().find(|o| o.handle == xdict)?;
    let (i, _) = dict.tags.iter().enumerate().find(|(_, t)| t.code == 3 && t.value.eq_ignore_ascii_case("ACAD_ENHANCEDBLOCK"))?;
    let t = dict.tags.get(i + 1).filter(|t| matches!(t.code, 350 | 360))?;
    Handle::parse_hex(&t.value)
}

fn author_target(d: &Drawing, name: &str) -> Result<(Target, i32), String> {
    let key = ("BLOCK_RECORD".to_string(), name.trim().to_ascii_uppercase());
    if !d.foreign.records.get(&key).is_some_and(|x| x.xdict.is_some()) {
        return Ok((Target::Fresh, 1));
    }
    let m = super::dynamic_block(d, name)
        .ok_or_else(|| format!("\"{name}\" already has dynamic-block-shaped data this build cannot safely read; refusing to add to it."))?;
    super::edit::validate_graph_identity(d, name)?;
    let graph = graph_handle(d, name).ok_or_else(|| "Missing evaluation graph.".to_string())?;
    let next = m.parameters.iter().map(|p| p.node).chain(m.actions.iter().map(|a| a.node)).max().unwrap_or(0) + 1;
    Ok((Target::Append { graph }, next))
}

fn parameter_object(handle: Handle, owner: Handle, node: i32, p: &LinearParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Linear1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock2PtParameter"));
    tags.extend(point_tags(1010, p.base));
    tags.extend(point_tags(1011, p.end));
    tags.push(tag(177, if p.from_midpoint { "1" } else { "0" }));
    tags.push(tag(170, "2"));
    tags.push(tag(91, "10")); // base grip id (shown only when `from_midpoint`)
    tags.push(tag(91, "11")); // end grip id
    tags.push(tag(100, "AcDbBlockLinearParameter"));
    tags.push(tag(305, p.label.clone()));
    tags.push(tag(306, p.description.clone()));
    tags.extend(value_set_tags(&p.values));
    ForeignObject { handle, kind: "BLOCKLINEARPARAMETER".into(), tags, native_dwg: None }
}

/// A value set's own groups, after a parameter's label/description: an unused description (307),
/// flags (96), minimum/maximum/increment (141-143), then the listed values (175 count, 144 each)
/// — the exact layout `dynblock.rs`'s own reader (`value_set`) expects.
pub(super) fn value_set_tags(v: &ValueSet) -> Vec<RawTag> {
    let mut tags = vec![
        tag(307, String::new()),
        tag(96, v.flags.to_string()),
        tag(141, v.minimum.to_string()),
        tag(142, v.maximum.to_string()),
        tag(143, v.increment.to_string()),
        tag(175, v.list.len().to_string()),
    ];
    tags.extend(v.list.iter().map(|x| tag(144, x.to_string())));
    tags
}

fn stretch_object(handle: Handle, owner: Handle, node: i32, param_node: i32, a: &StretchAction) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, a.name.clone()));
    tags.push(tag(100, "AcDbBlockAction"));
    tags.push(tag(70, "0"));
    tags.push(tag(71, a.selection.len().to_string()));
    for h in &a.selection {
        tags.push(tag(330, h.hex()));
    }
    let at = a.frame.iter().fold(Vec2::ZERO, |acc, p| acc + *p) * (1.0 / (a.frame.len().max(1) as f64));
    tags.extend(point_tags(1010, at.to3(0.0)));
    tags.push(tag(100, "AcDbBlockStretchAction"));
    tags.push(tag(92, param_node.to_string()));
    tags.push(tag(301, "EndXDelta"));
    tags.push(tag(93, param_node.to_string()));
    tags.push(tag(302, "EndYDelta"));
    tags.push(tag(72, a.frame.len().to_string()));
    for p in &a.frame {
        tags.push(tag(1011, p.x.to_string()));
        tags.push(tag(1021, p.y.to_string()));
    }
    tags.push(tag(73, "0")); // no per-vertex restriction: selection moves whole (see module doc)
    tags.push(tag(75, "0"));
    tags.push(tag(140, "1")); // multiplier
    tags.push(tag(141, "0")); // angle offset
    ForeignObject { handle, kind: "BLOCKSTRETCHACTION".into(), tags, native_dwg: None }
}

/// A Scale action paired with the Linear parameter: `base` is the parameter's own base point
/// (this slice always scales about a fixed base, see [`super::ActionKind::Scale`]'s own doc
/// comment); the base-point connections (`AcDbBlockActionWithBasePt`'s 92/93/301/302) are
/// written as unused placeholders pointing at the parameter, the same conservative choice
/// `rotate_object` makes for its own. `AcDbBlockScaleAction` writes only the uniform "Scale"
/// connection (94/303) — the "XScale"/"YScale" pair a real XY-paired Scale action also carries
/// (95/96, 304/305) is left out, since a Linear parameter has only one distance to follow (group
/// codes checked against a real BLOCKSCALEACTION object, see the module's own doc comment).
fn scale_object(handle: Handle, owner: Handle, node: i32, param_node: i32, base: Vec3, a: &ScaleAction) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, a.name.clone()));
    tags.push(tag(100, "AcDbBlockAction"));
    tags.push(tag(70, "0"));
    tags.push(tag(71, a.selection.len().to_string()));
    for h in &a.selection {
        tags.push(tag(330, h.hex()));
    }
    tags.extend(point_tags(1010, base));
    tags.push(tag(100, "AcDbBlockActionWithBasePt"));
    tags.push(tag(92, param_node.to_string()));
    tags.push(tag(301, "UpdatedBaseX"));
    tags.push(tag(93, param_node.to_string()));
    tags.push(tag(302, "UpdatedBaseY"));
    tags.extend(point_tags(1011, base));
    tags.push(tag(280, "0"));
    tags.extend(point_tags(1012, base));
    tags.push(tag(100, "AcDbBlockScaleAction"));
    tags.push(tag(94, param_node.to_string()));
    tags.push(tag(303, "Scale"));
    ForeignObject { handle, kind: "BLOCKSCALEACTION".into(), tags, native_dwg: None }
}

fn point_object(handle: Handle, owner: Handle, node: i32, p: &PointParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Position1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock1PtParameter"));
    tags.extend(point_tags(1010, p.at));
    tags.push(tag(93, "20")); // position grip id
    tags.push(tag(100, "AcDbBlockPointParameter"));
    tags.push(tag(303, p.label.clone()));
    tags.push(tag(304, p.description.clone()));
    ForeignObject { handle, kind: "BLOCKPOINTPARAMETER".into(), tags, native_dwg: None }
}

/// `at` is the action's own glyph location in the Block Editor (not read back into
/// [`MoveAction`] — the paired Point parameter already carries the position).
fn move_object(handle: Handle, owner: Handle, node: i32, param_node: i32, at: Vec3, a: &MoveAction) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, a.name.clone()));
    tags.push(tag(100, "AcDbBlockAction"));
    tags.push(tag(70, "0"));
    tags.push(tag(71, a.selection.len().to_string()));
    for h in &a.selection {
        tags.push(tag(330, h.hex()));
    }
    tags.extend(point_tags(1010, at));
    tags.push(tag(100, "AcDbBlockMoveAction"));
    tags.push(tag(92, param_node.to_string()));
    tags.push(tag(301, "PosXDelta"));
    tags.push(tag(93, param_node.to_string()));
    tags.push(tag(302, "PosYDelta"));
    tags.push(tag(140, "1")); // multiplier
    tags.push(tag(141, "0")); // angle offset
    ForeignObject { handle, kind: "BLOCKMOVEACTION".into(), tags, native_dwg: None }
}

/// CADCraft-internal XY encoding: base/end points and synthetic grip ids `0`/`20`
/// match the existing reader and end-position grip consumer. Groups 305/306 carry its
/// shared property-label prefix and description. Other native fields are not emitted.
/// A self-roundtrip does not establish that omitted fields are optional or that these
/// grip ids and connection names are accepted by other programs; native interoperability
/// remains unverified.
fn xy_object(handle: Handle, owner: Handle, node: i32, p: &XyParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Position1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock2PtParameter"));
    tags.extend(point_tags(1010, p.base));
    tags.extend(point_tags(1011, p.end));
    tags.push(tag(170, "2"));
    tags.push(tag(91, "0")); // no base grip
    tags.push(tag(91, "20")); // the end/position grip id
    tags.push(tag(100, "AcDbBlockXYParameter"));
    tags.push(tag(305, p.label.clone()));
    tags.push(tag(306, p.description.clone()));
    ForeignObject { handle, kind: "BLOCKXYPARAMETER".into(), tags, native_dwg: None }
}

/// A Polar parameter: `base`/`end` in `AcDbBlock2PtParameter` (grip ids `0` then `60`: like
/// Rotation, a polar parameter has only the one grip that drags the distance and angle
/// together, no base grip of its own), label and description in `AcDbBlockPolarParameter` —
/// matching [`rotation_object`]'s own layout, minus a value set (this slice's reader does not
/// read one for Polar yet, see [`super::ParameterKind::Polar`]'s own doc comment).
fn polar_object(handle: Handle, owner: Handle, node: i32, p: &PolarParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Distance1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock2PtParameter"));
    tags.extend(point_tags(1010, p.base));
    tags.extend(point_tags(1011, p.end));
    tags.push(tag(170, "2"));
    tags.push(tag(91, "0")); // no base grip
    tags.push(tag(91, "60")); // the distance/angle grip id
    tags.push(tag(100, "AcDbBlockPolarParameter"));
    tags.push(tag(305, p.label.clone()));
    tags.push(tag(306, p.description.clone()));
    ForeignObject { handle, kind: "BLOCKPOLARPARAMETER".into(), tags, native_dwg: None }
}

/// An Alignment parameter: `base`/`end` in `AcDbBlock2PtParameter` (grip ids `0` then `70`: like
/// Rotation and Polar, an alignment parameter has only the one draggable grip, no base grip of
/// its own), `280 0` in `AcDbBlockParameter` (no Properties-palette entry at all — confirmed
/// real behaviour, see [`super::ParameterKind::Alignment`]'s own doc comment), and no label or
/// description group codes in `AcDbBlockAlignmentParameter` (a real one carries none).
fn alignment_object(handle: Handle, owner: Handle, node: i32, p: &AlignmentParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Alignment1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "0")); // no Properties entry, confirmed real behaviour
    tags.push(tag(100, "AcDbBlock2PtParameter"));
    tags.extend(point_tags(1010, p.base));
    tags.extend(point_tags(1011, p.end));
    tags.push(tag(170, "2"));
    tags.push(tag(91, "0")); // no base grip
    tags.push(tag(91, "70")); // the alignment grip id
    tags.push(tag(100, "AcDbBlockAlignmentParameter"));
    ForeignObject { handle, kind: "BLOCKALIGNMENTPARAMETER".into(), tags, native_dwg: None }
}

/// A Rotation parameter: `base`/`end` in `AcDbBlock2PtParameter` (grip ids `0` then `40`: a
/// rotation parameter has only the one grip that turns the angle, no base grip), label,
/// description and value-set limits in `AcDbBlockRotationParameter` — matching
/// [`parameter_object`]'s own layout for the Linear case.
fn rotation_object(handle: Handle, owner: Handle, node: i32, p: &RotationParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Rotation1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock2PtParameter"));
    tags.extend(point_tags(1010, p.base));
    tags.extend(point_tags(1011, p.end));
    tags.push(tag(170, "2"));
    tags.push(tag(91, "0")); // no base grip
    tags.push(tag(91, "40")); // the angle grip id
    tags.push(tag(100, "AcDbBlockRotationParameter"));
    tags.push(tag(305, p.label.clone()));
    tags.push(tag(306, p.description.clone()));
    tags.extend(value_set_tags(&p.values));
    ForeignObject { handle, kind: "BLOCKROTATIONPARAMETER".into(), tags, native_dwg: None }
}

/// A Rotate action paired with the Rotation parameter: `base` is the parameter's own base point
/// (this slice always rotates about a fixed base, see [`super::ActionKind::Rotate`]'s own doc
/// comment); the base-point connections (`AcDbBlockActionWithBasePt`'s 92/93/301/302) are written
/// as unused placeholders pointing at the parameter (CADCraft's own reader does not follow them
/// yet, but other programs' readers expect the groups to be present).
fn rotate_object(handle: Handle, owner: Handle, node: i32, param_node: i32, base: Vec3, a: &RotateAction) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, a.name.clone()));
    tags.push(tag(100, "AcDbBlockAction"));
    tags.push(tag(70, "0"));
    tags.push(tag(71, a.selection.len().to_string()));
    for h in &a.selection {
        tags.push(tag(330, h.hex()));
    }
    tags.extend(point_tags(1010, base));
    tags.push(tag(100, "AcDbBlockActionWithBasePt"));
    tags.push(tag(92, param_node.to_string()));
    tags.push(tag(301, "UpdatedBaseX"));
    tags.push(tag(93, param_node.to_string()));
    tags.push(tag(302, "UpdatedBaseY"));
    tags.extend(point_tags(1011, base));
    tags.push(tag(280, "0"));
    tags.extend(point_tags(1012, base));
    tags.push(tag(100, "AcDbBlockRotationAction"));
    tags.push(tag(94, param_node.to_string()));
    tags.push(tag(303, "AngleDelta"));
    ForeignObject { handle, kind: "BLOCKROTATEACTION".into(), tags, native_dwg: None }
}

/// A Flip parameter: `base`/`end` give the reflection line in `AcDbBlock2PtParameter` (grip id
/// `0` then the one toggle grip, no base grip — matching a real flip parameter's single-grip
/// layout, checked against a real BLOCKFLIPPARAMETER object, see [`super::ParameterKind::Flip`]'s
/// own doc comment), then `AcDbBlockFlipParameter`'s label/description (305/306) and the base/
/// flipped state names (307/308).
fn flip_object(handle: Handle, owner: Handle, node: i32, p: &FlipParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Flip1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock2PtParameter"));
    tags.extend(point_tags(1010, p.base));
    tags.extend(point_tags(1011, p.end));
    tags.push(tag(170, "1"));
    tags.push(tag(91, "50")); // the toggle grip id
    tags.push(tag(100, "AcDbBlockFlipParameter"));
    tags.push(tag(305, p.label.clone()));
    tags.push(tag(306, p.description.clone()));
    tags.push(tag(307, p.base_state_label.clone()));
    tags.push(tag(308, p.flipped_state_label.clone()));
    ForeignObject { handle, kind: "BLOCKFLIPPARAMETER".into(), tags, native_dwg: None }
}

/// A Flip action paired with the Flip parameter: unlike Rotate, a real `AcDbBlockFlipAction`
/// carries no base point of its own, only four connections back to the Flip parameter's own
/// properties ("Flip", "UpdatedFlip", "UpdatedBase", "UpdatedEnd"; group codes checked against a
/// real BLOCKFLIPACTION object, see [`super::action`]/[`super::ActionKind::Flip`]'s own doc
/// comment) — this build only reads the first ("Flip") back, but writes all four, since other
/// programs' readers expect the groups to be present (the same conservative choice `rotate_object`
/// makes for its own base-point placeholders).
fn flip_action_object(handle: Handle, owner: Handle, node: i32, param_node: i32, at: Vec3, a: &FlipAction) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, a.name.clone()));
    tags.push(tag(100, "AcDbBlockAction"));
    tags.push(tag(70, "0"));
    tags.push(tag(71, a.selection.len().to_string()));
    for h in &a.selection {
        tags.push(tag(330, h.hex()));
    }
    tags.extend(point_tags(1010, at));
    tags.push(tag(100, "AcDbBlockFlipAction"));
    tags.push(tag(92, param_node.to_string()));
    tags.push(tag(301, "Flip"));
    tags.push(tag(93, param_node.to_string()));
    tags.push(tag(302, "UpdatedFlip"));
    tags.push(tag(94, param_node.to_string()));
    tags.push(tag(303, "UpdatedBase"));
    tags.push(tag(95, param_node.to_string()));
    tags.push(tag(304, "UpdatedEnd"));
    ForeignObject { handle, kind: "BLOCKFLIPACTION".into(), tags, native_dwg: None }
}

/// A grip id is required for every state, even a block with no further authoring (AutoCAD shows
/// the triangle at this fixed position; which objects it lists comes from [`super::grips`]'s own
/// `shown`/`choices` logic, not this id).
fn visibility_object(handle: Handle, owner: Handle, node: i32, p: &VisibilityParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Visibility1"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "1")); // shown in the Properties palette
    tags.push(tag(100, "AcDbBlock1PtParameter"));
    tags.extend(point_tags(1010, p.at));
    tags.push(tag(93, "30")); // the parameter's own list grip id
    tags.push(tag(100, "AcDbBlockVisibilityParameter"));
    tags.push(tag(301, p.label.clone()));
    tags.push(tag(302, p.description.clone()));
    tags.push(tag(93, p.controlled.len().to_string()));
    for h in &p.controlled {
        tags.push(tag(331, h.hex()));
    }
    tags.push(tag(92, p.states.len().to_string()));
    for s in &p.states {
        tags.push(tag(303, s.name.clone()));
        tags.push(tag(94, s.visible.len().to_string()));
        for h in &s.visible {
            tags.push(tag(332, h.hex()));
        }
        tags.push(tag(95, "0")); // no parameters/actions listed active only in this state
    }
    ForeignObject { handle, kind: "BLOCKVISIBILITYPARAMETER".into(), tags, native_dwg: None }
}

/// `at` written three times: once in `AcDbBlock1PtParameter` (1010, the draggable point) and
/// twice more in `AcDbBlockBasepointParameter` (1011, 1012) — see [`BasePointParam`]'s own doc
/// comment for why. Grip id `80` (after the `rotate`/`polar`/`flip`/`alignment` ids this module
/// already uses: `40`, `60`, `50`, `70`) is a CADCraft-internal choice, not a native value.
fn base_point_object(handle: Handle, owner: Handle, node: i32, p: &BasePointParam) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, "Basepoint"));
    tags.push(tag(100, "AcDbBlockParameter"));
    tags.push(tag(280, "0")); // no Properties entry, confirmed real behaviour
    tags.push(tag(100, "AcDbBlock1PtParameter"));
    tags.extend(point_tags(1010, p.at));
    tags.push(tag(93, "80")); // the base-point grip id
    tags.push(tag(100, "AcDbBlockBasepointParameter"));
    tags.extend(point_tags(1011, p.at));
    tags.extend(point_tags(1012, p.at));
    ForeignObject { handle, kind: "BLOCKBASEPOINTPARAMETER".into(), tags, native_dwg: None }
}

fn graph_object(handle: Handle, owner: Handle, members: &[Handle]) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex()), tag(100, "AcDbEvalGraph")];
    tags.extend(members.iter().map(|m| tag(360, m.hex())));
    ForeignObject { handle, kind: "ACAD_EVALUATION_GRAPH".into(), tags, native_dwg: None }
}

fn dictionary_object(handle: Handle, owner: Handle, graph: Handle) -> ForeignObject {
    let tags = vec![
        tag(5, handle.hex()),
        tag(330, owner.hex()),
        tag(100, "AcDbDictionary"),
        tag(280, "1"),
        tag(281, "1"),
        tag(3, "ACAD_ENHANCEDBLOCK"),
        tag(360, graph.hex()),
    ];
    ForeignObject { handle, kind: "DICTIONARY".into(), tags, native_dwg: None }
}

/// The BLOCK_RECORD handle authoring resolves for block `name` (minting a `Foreign::targets`
/// placeholder entry it if doesn't have one yet), and its lookup key — shared setup for every
/// `author_*` function (mirrors `dynblock::apply::record_handle`'s own use of `targets`).
fn record_and_key(d: &mut Drawing, name: &str) -> (Handle, (String, String)) {
    let key = ("BLOCK_RECORD".to_string(), name.trim().to_ascii_uppercase());
    let record_handle = d.foreign.targets.iter().find(|(_, k)| **k == key).map(|(h, _)| *h).unwrap_or_else(|| {
        let h = d.new_handle();
        std::sync::Arc::make_mut(&mut d.foreign).targets.insert(h, key.clone());
        h
    });
    (record_handle, key)
}

/// Writes the graph and xdict objects tying `members` together, plus whatever `objects` already
/// holds (the parameter and, when given, the action, already owned by `graph`), and points block
/// `key`'s xdict at them.
fn finish(d: &mut Drawing, key: (String, String), record_handle: Handle, graph: Handle, mut objects: Vec<ForeignObject>, members: Vec<Handle>) {
    let xdict = d.new_handle();
    objects.push(graph_object(graph, xdict, &members));
    objects.push(dictionary_object(xdict, record_handle, graph));
    let f = std::sync::Arc::make_mut(&mut d.foreign);
    f.objects.extend(objects);
    f.records.entry(key).or_default().xdict = Some(xdict);
}

/// Appends `members` (the new pair's own handles) onto the ALREADY-EXISTING graph `graph`'s own
/// raw tags — the one place a second (or later) pair's objects differ from a fresh pair's: no
/// new graph, xdict or block-record pointer is created or touched, since one already exists and
/// `author_target` has already confirmed it reads cleanly. `objects` (the new parameter's own
/// object and, when given, its action's) are simply added alongside every object already there.
fn finish_append(d: &mut Drawing, graph: Handle, objects: Vec<ForeignObject>, members: Vec<Handle>) {
    let f = std::sync::Arc::make_mut(&mut d.foreign);
    if let Some(g) = f.objects.iter_mut().find(|o| o.handle == graph) {
        g.tags.extend(members.iter().map(|m| tag(360, m.hex())));
    }
    f.objects.extend(objects);
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data: a fresh
/// pair (graph ids 1 and 2) when nothing is authored yet, or appended after whichever pairs
/// are already there (see [`author_target`]'s own doc comment for exactly when appending
/// applies). An error, changing nothing, when the block's own xdict holds dynamic-block-shaped
/// data this build cannot safely read, or `action` is given with an empty selection or fewer
/// than two frame points.
pub fn author_linear_stretch(d: &mut Drawing, name: &str, param: &LinearParam, action: Option<&StretchAction>) -> Result<(), String> {
    if let Some(a) = action {
        if a.selection.is_empty() {
            return Err("The Stretch action needs at least one selected object.".into());
        }
        if a.frame.len() < 2 {
            return Err("The Stretch action needs a frame of at least two points.".into());
        }
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![parameter_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(stretch_object(action_h, graph, node + 1, node, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing the
/// Linear parameter with a Scale action the same way [`author_linear_stretch`] pairs it with a
/// Stretch action (same fresh-vs-append rule): an error, changing nothing, when the block's own
/// xdict holds dynamic-block-shaped data this build cannot safely read, or `action` has an empty
/// selection.
pub fn author_linear_scale(d: &mut Drawing, name: &str, param: &LinearParam, action: Option<&ScaleAction>) -> Result<(), String> {
    if let Some(a) = action
        && a.selection.is_empty()
    {
        return Err("The Scale action needs at least one selected object.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![parameter_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(scale_object(action_h, graph, node + 1, node, param.base, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing a
/// Point parameter with a Move action the same way [`author_linear_stretch`] pairs a Linear
/// parameter with a Stretch action (same fresh-vs-append rule): an error, changing nothing,
/// when the block's own xdict holds dynamic-block-shaped data this build cannot safely read, or
/// `action` has an empty selection.
pub fn author_point_move(d: &mut Drawing, name: &str, param: &PointParam, action: Option<&MoveAction>) -> Result<(), String> {
    if let Some(a) = action
        && a.selection.is_empty()
    {
        return Err("The Move action needs at least one selected object.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![point_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(move_object(action_h, graph, node + 1, node, param.at, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing a
/// Point parameter with an Array action the same way [`author_xy_array`] pairs an XY parameter
/// with one (same fresh-vs-append rule, same real 2D grid — see [`super::ActionKind::Array`]'s
/// own doc comment, which explicitly documents "the connected Point or XY parameter"). Unlike
/// XY, a Point parameter has only the one point (no separate base), so both of the Array
/// action's connections (`DisplacementX`/`DisplacementY`) name the SAME parameter node — the
/// identical shape [`author_point_move`] already uses for its own `PosXDelta`/`PosYDelta` pair,
/// which `apply.rs`'s generic `delta()` already reads correctly for a single-point `Val::Point`
/// value (no XY-specific code path was needed on the reading side; this closes a write-side gap
/// only). An error, changing nothing, when the block's own xdict holds dynamic-block-shaped data
/// this build cannot safely read, `action` has an empty selection, its `column_spacing` is not a
/// positive, finite number, or its `row_spacing` is not a finite, non-negative number.
pub fn author_point_array(d: &mut Drawing, name: &str, param: &PointParam, action: Option<&ArrayAction>) -> Result<(), String> {
    if let Some(a) = action {
        if a.selection.is_empty() {
            return Err("The Array action needs at least one selected object.".into());
        }
        if !(a.column_spacing.is_finite() && a.column_spacing > 0.0) {
            return Err("The Array action's column spacing must be a positive, finite number.".into());
        }
        if !(a.row_spacing.is_finite() && a.row_spacing >= 0.0) {
            return Err("The Array action's row spacing must be a finite, non-negative number.".into());
        }
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![point_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(array_object(action_h, graph, node + 1, node, param.at, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing an
/// XY parameter with a Move action the same way [`author_point_move`] pairs a Point parameter
/// with one (same fresh-vs-append rule). CADCraft's delta consumer interprets the reused
/// PosXDelta/PosYDelta connections as endpoint displacement; their native XY meaning has not
/// been independently verified. Returns an error, changing nothing, when the block's own xdict
/// holds dynamic-block-shaped data this build cannot safely read, or `action` has an empty
/// selection.
pub fn author_xy_move(d: &mut Drawing, name: &str, param: &XyParam, action: Option<&MoveAction>) -> Result<(), String> {
    if let Some(a) = action
        && a.selection.is_empty()
    {
        return Err("The Move action needs at least one selected object.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![xy_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(move_object(action_h, graph, node + 1, node, param.base, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// An Array action: two `DisplacementX`/`DisplacementY` connections (the same two-connection
/// shape [`move_object`] writes for its own "PosXDelta"/"PosYDelta"), then
/// `AcDbBlockArrayAction`'s own `RowOffset` (140, the action's own row spacing — `0.0` when
/// `a.row_spacing` is zero, meaning no row axis) and `ColumnOffset` (141, the action's own
/// column spacing). No `AcDbBlockActionWithBasePt` base point: unlike `rotate_object`/
/// `scale_object`, a real `AcDbBlockArrayAction` doesn't carry one (confirmed from
/// `BlockArrayAction.cs`'s own field list, see the module's own doc comment).
fn array_object(handle: Handle, owner: Handle, node: i32, param_node: i32, at: Vec3, a: &ArrayAction) -> ForeignObject {
    let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
    tags.push(tag(100, "AcDbEvalExpr"));
    tags.push(tag(90, node.to_string()));
    tags.push(tag(100, "AcDbBlockElement"));
    tags.push(tag(300, a.name.clone()));
    tags.push(tag(100, "AcDbBlockAction"));
    tags.push(tag(70, "0"));
    tags.push(tag(71, a.selection.len().to_string()));
    for h in &a.selection {
        tags.push(tag(330, h.hex()));
    }
    tags.extend(point_tags(1010, at));
    tags.push(tag(100, "AcDbBlockArrayAction"));
    tags.push(tag(92, param_node.to_string()));
    tags.push(tag(301, "DisplacementX"));
    tags.push(tag(93, param_node.to_string()));
    tags.push(tag(302, "DisplacementY"));
    tags.push(tag(140, a.row_spacing.to_string()));
    tags.push(tag(141, a.column_spacing.to_string()));
    ForeignObject { handle, kind: "BLOCKARRAYACTION".into(), tags, native_dwg: None }
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing an
/// XY parameter with an Array action (same fresh-vs-append rule as [`author_linear_stretch`]):
/// moving its position grip tiles `action`'s selection in a real 2D grid, `column_spacing`/
/// `row_spacing` apart along the block's own X/Y axes (see [`super::ActionKind::Array`]'s own
/// doc comment for the disclosed best-effort connection shape this makes). An error, changing
/// nothing, when the block's own xdict holds dynamic-block-shaped data this build cannot safely
/// read, `base` and `end` are the same point, `action` has an empty selection, its
/// `column_spacing` is not a positive, finite number, or its `row_spacing` is not a finite,
/// non-negative number.
pub fn author_xy_array(d: &mut Drawing, name: &str, param: &XyParam, action: Option<&ArrayAction>) -> Result<(), String> {
    if param.base.xy().near(param.end.xy(), 1e-9) {
        return Err("The XY parameter's base and end points must not be the same point.".into());
    }
    if let Some(a) = action {
        if a.selection.is_empty() {
            return Err("The Array action needs at least one selected object.".into());
        }
        if !(a.column_spacing.is_finite() && a.column_spacing > 0.0) {
            return Err("The Array action's column spacing must be a positive, finite number.".into());
        }
        if !(a.row_spacing.is_finite() && a.row_spacing >= 0.0) {
            return Err("The Array action's row spacing must be a finite, non-negative number.".into());
        }
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![xy_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(array_object(action_h, graph, node + 1, node, param.base, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing a
/// Polar parameter with a Move action the same way [`author_xy_move`] pairs an XY parameter
/// with one (same fresh-vs-append rule): CADCraft's own apply code (`dynblock/apply.rs`'s
/// `comp`/`delta`) reads a Move action's two connections generically off whichever two-point
/// parameter they name, picking the x or y component of how its `end` point changed — a Polar
/// parameter's `end` already moves with both its distance and its angle (see
/// [`super::drag_grip`]'s own Polar handling), so the same `move_object` connection names
/// ("PosXDelta"/"PosYDelta") used for Point and XY work here unchanged. An error, changing
/// nothing, when the block's own xdict holds dynamic-block-shaped data this build cannot safely
/// read, `base` and `end` are the same point (a direction is needed), or `action` has an empty
/// selection.
pub fn author_polar_move(d: &mut Drawing, name: &str, param: &PolarParam, action: Option<&MoveAction>) -> Result<(), String> {
    if param.base.xy().near(param.end.xy(), 1e-9) {
        return Err("The Polar parameter's base and end points must not be the same point.".into());
    }
    if let Some(a) = action
        && a.selection.is_empty()
    {
        return Err("The Move action needs at least one selected object.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![polar_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(move_object(action_h, graph, node + 1, node, param.base, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` (no paired action) into block `name`'s dynamic-block data: named states that
/// show or hide its controlled objects. A fresh graph id when nothing is authored yet, or
/// appended after whichever pairs are already there (same rule as [`author_linear_stretch`]).
/// An error, changing nothing, when the block's own xdict holds dynamic-block-shaped data this
/// build cannot safely read, it controls no objects, or it has fewer than two states (one state
/// can't be switched to anything else, so it would author dead data).
pub fn author_visibility(d: &mut Drawing, name: &str, param: &VisibilityParam) -> Result<(), String> {
    if param.controlled.is_empty() {
        return Err("The Visibility parameter needs at least one controlled object.".into());
    }
    if param.states.len() < 2 {
        return Err("The Visibility parameter needs at least two states.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let objects = vec![visibility_object(param_h, graph, node, param)];
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, vec![param_h]);
        }
        Target::Append { .. } => finish_append(d, graph, objects, vec![param_h]),
    }
    Ok(())
}

/// Author `param` (no paired action — see [`AlignmentParam`]'s own doc comment) into block
/// `name`'s dynamic-block data (same fresh-vs-append rule as [`author_linear_stretch`]). An
/// error, changing nothing, when the block's own xdict holds dynamic-block-shaped data this
/// build cannot safely read, or `base` and `end` are the same point (a direction is needed).
pub fn author_alignment(d: &mut Drawing, name: &str, param: &AlignmentParam) -> Result<(), String> {
    if param.base.xy().near(param.end.xy(), 1e-9) {
        return Err("The Alignment parameter's base and end points must not be the same point.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let objects = vec![alignment_object(param_h, graph, node, param)];
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, vec![param_h]);
        }
        Target::Append { .. } => finish_append(d, graph, objects, vec![param_h]),
    }
    Ok(())
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing a
/// Rotation parameter with a Rotate action the same way [`author_linear_stretch`] pairs a
/// Linear parameter with a Stretch action (same fresh-vs-append rule): an error, changing
/// nothing, when the block's own xdict holds dynamic-block-shaped data this build cannot safely
/// read, `base` and `end` are the same point (an angle needs a direction), or `action` has an
/// empty selection.
pub fn author_rotation_rotate(d: &mut Drawing, name: &str, param: &RotationParam, action: Option<&RotateAction>) -> Result<(), String> {
    if param.base.xy().near(param.end.xy(), 1e-9) {
        return Err("The Rotation parameter's base and end points must not be the same point.".into());
    }
    if let Some(a) = action
        && a.selection.is_empty()
    {
        return Err("The Rotate action needs at least one selected object.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![rotation_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(rotate_object(action_h, graph, node + 1, node, param.base, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` and, when given, `action` into block `name`'s dynamic-block data, pairing a
/// Flip parameter with a Flip action the same way [`author_linear_stretch`] pairs a Linear
/// parameter with a Stretch action (same fresh-vs-append rule): an error, changing nothing,
/// when the block's own xdict holds dynamic-block-shaped data this build cannot safely read,
/// `base` and `end` are the same point (a reflection needs a line), or `action` has an empty
/// selection.
pub fn author_flip_flip(d: &mut Drawing, name: &str, param: &FlipParam, action: Option<&FlipAction>) -> Result<(), String> {
    if param.base.xy().near(param.end.xy(), 1e-9) {
        return Err("The Flip parameter's base and end points must not be the same point.".into());
    }
    if let Some(a) = action
        && a.selection.is_empty()
    {
        return Err("The Flip action needs at least one selected object.".into());
    }
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let mut members = vec![param_h];
    let mut objects = vec![flip_object(param_h, graph, node, param)];
    if let Some(a) = action {
        let action_h = d.new_handle();
        objects.push(flip_action_object(action_h, graph, node + 1, node, (param.base + param.end) * 0.5, a));
        members.push(action_h);
    }
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, members);
        }
        Target::Append { .. } => finish_append(d, graph, objects, members),
    }
    Ok(())
}

/// Author `param` (no paired action — see [`BasePointParam`]'s own doc comment) into block
/// `name`'s dynamic-block data (same fresh-vs-append rule as [`author_linear_stretch`]). An
/// error, changing nothing, when the block's own xdict holds dynamic-block-shaped data this
/// build cannot safely read.
pub fn author_base_point(d: &mut Drawing, name: &str, param: &BasePointParam) -> Result<(), String> {
    let (target, node) = author_target(d, name)?;
    let graph = match &target {
        Target::Fresh => d.new_handle(),
        Target::Append { graph } => *graph,
    };
    let param_h = d.new_handle();
    let objects = vec![base_point_object(param_h, graph, node, param)];
    match target {
        Target::Fresh => {
            let (record_handle, key) = record_and_key(d, name);
            finish(d, key, record_handle, graph, objects, vec![param_h]);
        }
        Target::Append { .. } => finish_append(d, graph, objects, vec![param_h]),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block, Common, EntityKind, EntityStore, Insert, Line, Space};

    /// A drawing with block "B": two lines, (0,0)-(2,0) and (2,0)-(2,1), and a reference to it.
    fn fixture() -> (Drawing, Handle, Handle, Handle) {
        let mut d = Drawing::new_imperial();
        let h1 = d.new_handle();
        let h2 = d.new_handle();
        let mut entities = EntityStore::new();
        entities.push(crate::Entity::new(h1, EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(2.0, 0.0, 0.0) })));
        entities.push(crate::Entity::new(h2, EntityKind::Line(Line { a: Vec3::new(2.0, 0.0, 0.0), b: Vec3::new(2.0, 1.0, 0.0) })));
        let b = Block { name: "B".into(), entities, ..Block::new("B") };
        d.blocks.insert("B".into(), std::sync::Arc::new(b));
        let ins = Insert {
            block: "B".into(),
            insert: Vec3::ZERO,
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: Vec::new(),
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        };
        let r = d.add(&Space::Model, Common::default(), EntityKind::Insert(ins)).unwrap();
        (d, h1, h2, r)
    }

    /// Authoring a SECOND, independent pair into a block that already has one appends it onto
    /// the existing graph (continuing node ids after it) instead of refusing or replacing it —
    /// the real multi-parameter/action architecture this module's own doc comment describes.
    /// Two different kinds (Linear+Stretch, then Point+Move) prove the node-id and
    /// `finish`/`finish_append` plumbing generalizes, not just one kind calling itself twice.
    #[test]
    fn a_second_pair_appends_onto_the_first_instead_of_replacing_it() {
        let (mut d, h1, h2, _r) = fixture();
        let linear = LinearParam {
            base: Vec3::new(0.0, 0.0, 0.0),
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Distance1".into(),
            description: String::new(),
            from_midpoint: false,
            values: ValueSet::default(),
        };
        let stretch = StretchAction { selection: vec![h2], frame: vec![Vec2::new(1.0, -1.0), Vec2::new(3.0, 2.0)], name: "Stretch1".into() };
        author_linear_stretch(&mut d, "B", &linear, Some(&stretch)).unwrap();

        let point = PointParam { at: Vec3::new(5.0, 5.0, 0.0), label: "Position1".into(), description: String::new() };
        let mv = MoveAction { selection: vec![h1], name: "Move1".into() };
        author_point_move(&mut d, "B", &point, Some(&mv)).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is still a dynamic block");
        assert_eq!(m.parameters.len(), 2, "{:?}", m.parameters);
        assert_eq!(m.actions.len(), 2, "{:?}", m.actions);
        assert_eq!(m.parameters[0].node, 1);
        assert_eq!(m.actions[0].node, 2);
        assert_eq!(m.parameters[1].node, 3);
        assert_eq!(m.actions[1].node, 4);
        let super::super::ParameterKind::Point { at, .. } = &m.parameters[1].kind else { panic!("{:?}", m.parameters[1]) };
        assert_eq!((at.x, at.y), (5.0, 5.0));
        let super::super::ActionKind::Stretch { .. } = &m.actions[0].kind else { panic!("{:?}", m.actions[0]) };
    }

    /// A block whose xdict already holds dynamic-block-SHAPED data this build cannot read (here,
    /// simulated by an `ACAD_ENHANCEDBLOCK` entry pointing at a handle that is not actually an
    /// `ACAD_EVALUATION_GRAPH`) is refused, not silently appended into or clobbered.
    #[test]
    fn unreadable_existing_xdict_data_is_refused_not_appended() {
        let (mut d, _h1, _h2, _r) = fixture();
        let key = ("BLOCK_RECORD".to_string(), "B".to_string());
        let not_a_graph = d.new_handle();
        let xdict = d.new_handle();
        let f = std::sync::Arc::make_mut(&mut d.foreign);
        f.objects.push(ForeignObject {
            handle: xdict,
            kind: "DICTIONARY".into(),
            tags: vec![tag(100, "AcDbDictionary"), tag(3, "ACAD_ENHANCEDBLOCK"), tag(360, not_a_graph.hex())],
            native_dwg: None,
        });
        f.records.entry(key).or_default().xdict = Some(xdict);

        let param = PointParam { at: Vec3::ZERO, label: "Position1".into(), description: String::new() };
        let err = author_point_move(&mut d, "B", &param, None).unwrap_err();
        assert!(err.contains("cannot safely read"), "{err}");
    }

    #[test]
    fn authored_data_reads_back_as_a_linear_parameter_and_stretch_action() {
        let (mut d, h1, h2, _r) = fixture();
        let param = LinearParam {
            base: Vec3::new(0.0, 0.0, 0.0),
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Distance1".into(),
            description: "Width".into(),
            from_midpoint: false,
            values: ValueSet::default(),
        };
        let action = StretchAction { selection: vec![h2], frame: vec![Vec2::new(1.0, -1.0), Vec2::new(3.0, 2.0)], name: "Stretch1".into() };
        author_linear_stretch(&mut d, "B", &param, Some(&action)).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 1);
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Linear1", true));
        let super::super::ParameterKind::Linear { base, end, label, description, from_midpoint, .. } = &p.kind else { panic!("{p:?}") };
        assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
        assert_eq!((label.as_str(), description.as_str(), *from_midpoint), ("Distance1", "Width", false));

        let a = &m.actions[0];
        assert_eq!((a.node, a.name.as_str()), (2, "Stretch1"));
        assert_eq!(a.selection, [h2]);
        assert_eq!(a.connections, [(1, "EndXDelta".to_string()), (1, "EndYDelta".to_string())]);
        let super::super::ActionKind::Stretch { frame, vertices, multiplier, .. } = &a.kind else { panic!("{a:?}") };
        assert_eq!(frame.len(), 2);
        assert!(vertices.is_empty(), "no per-vertex restriction: the selection moves whole");
        assert_eq!(*multiplier, 1.0);
        let _ = h1;
    }

    #[test]
    fn dragging_the_end_grip_moves_the_selected_line_and_leaves_the_other_alone() {
        use super::super::GripPart;
        let (mut d, h1, h2, r) = fixture();
        let param = LinearParam {
            base: Vec3::new(0.0, 0.0, 0.0),
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Distance1".into(),
            description: String::new(),
            from_midpoint: false,
            values: ValueSet::default(),
        };
        let action = StretchAction { selection: vec![h2], frame: vec![Vec2::new(1.0, -1.0), Vec2::new(3.0, 2.0)], name: "Stretch1".into() };
        author_linear_stretch(&mut d, "B", &param, Some(&action)).unwrap();

        let g = super::super::grips(&d, r);
        let end = g.iter().find(|g| g.node == 1 && g.part == GripPart::End).expect("the end grip is shown");
        assert_eq!((end.at.x, end.at.y), (2.0, 0.0));

        super::super::drag_grip(&mut d, r, 1, GripPart::End, Vec2::new(5.0, 0.0)).unwrap();
        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let line_of = |h: Handle| {
            b.entities.iter().find_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).filter(|_| h == h1 || h == h2)
        };
        // The selected line (h2's copy) shifted by the drag (+3 in x); the other is unchanged.
        let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
        assert_eq!(lines[0], Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(2.0, 0.0, 0.0) }, "the un-selected line is unchanged");
        assert_eq!(lines[1], Line { a: Vec3::new(5.0, 0.0, 0.0), b: Vec3::new(5.0, 1.0, 0.0) }, "the selected line moved by the drag");
        let _ = line_of;
    }

    #[test]
    fn authored_point_move_data_reads_back_and_a_dragged_grip_moves_the_selected_line() {
        use super::super::GripPart;
        let (mut d, h1, h2, r) = fixture();
        let param = PointParam { at: Vec3::new(2.0, 0.0, 0.0), label: "Position1".into(), description: "Corner".into() };
        let action = MoveAction { selection: vec![h2], name: "Move1".into() };
        author_point_move(&mut d, "B", &param, Some(&action)).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 1);
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Position1", true));
        let super::super::ParameterKind::Point { at, label, description } = &p.kind else { panic!("{p:?}") };
        assert_eq!((at.x, at.y, label.as_str(), description.as_str()), (2.0, 0.0, "Position1", "Corner"));

        let a = &m.actions[0];
        assert_eq!((a.node, a.name.as_str()), (2, "Move1"));
        assert_eq!(a.selection, [h2]);
        let super::super::ActionKind::Move { multiplier, angle_offset } = &a.kind else { panic!("{a:?}") };
        assert_eq!((*multiplier, *angle_offset), (1.0, 0.0));

        let g = super::super::grips(&d, r);
        let at_grip = g.iter().find(|g| g.node == 1 && g.part == GripPart::At).expect("the position grip is shown");
        assert_eq!((at_grip.at.x, at_grip.at.y), (2.0, 0.0));

        super::super::drag_grip(&mut d, r, 1, GripPart::At, Vec2::new(5.0, 3.0)).unwrap();
        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
        // Dragging (2,0) to (5,3) is a +3,+3 move, applied to the selected line (h2's copy) only.
        assert_eq!(lines[0], Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(2.0, 0.0, 0.0) }, "the un-selected line is unchanged");
        assert_eq!(lines[1], Line { a: Vec3::new(5.0, 3.0, 0.0), b: Vec3::new(5.0, 4.0, 0.0) }, "the selected line moved by the drag");
        let _ = h1;
    }

    #[test]
    fn authored_linear_scale_data_reads_back_and_setting_the_distance_scales_the_selected_line() {
        let (mut d, h1, h2, r) = fixture();
        let param = LinearParam {
            base: Vec3::new(0.0, 0.0, 0.0),
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Distance1".into(),
            description: "Width".into(),
            from_midpoint: false,
            values: ValueSet::default(),
        };
        let action = ScaleAction { selection: vec![h2], name: "Scale1".into() };
        author_linear_scale(&mut d, "B", &param, Some(&action)).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 1);
        let a = &m.actions[0];
        assert_eq!((a.node, a.name.as_str()), (2, "Scale1"));
        assert_eq!(a.selection, [h2]);
        assert_eq!(a.connections, [(1, "Scale".to_string())]);
        let super::super::ActionKind::Scale { base, .. } = &a.kind else { panic!("{a:?}") };
        assert_eq!((base.x, base.y), (0.0, 0.0));

        // Doubling the distance (2 -> 4) scales the whole selected line, (2,0)-(2,1), by 2 about
        // the parameter's own base point (0,0): (4,0)-(4,2); the un-selected line is unchanged.
        super::super::set_property(&mut d, r, "Distance1", "4").unwrap();
        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
        assert_eq!(lines[0], Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(2.0, 0.0, 0.0) }, "the un-selected line is unchanged");
        let scaled = &lines[1];
        assert!((scaled.a.x - 4.0).abs() < 1e-9 && (scaled.a.y - 0.0).abs() < 1e-9, "{scaled:?}");
        assert!((scaled.b.x - 4.0).abs() < 1e-9 && (scaled.b.y - 2.0).abs() < 1e-9, "{scaled:?}");
        let _ = h1;
    }

    #[test]
    fn a_second_author_call_of_a_different_kind_appends_rather_than_refuses() {
        let (mut d, _h1, h2, _r) = fixture();
        let param = LinearParam {
            base: Vec3::ZERO,
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Distance1".into(),
            description: String::new(),
            from_midpoint: false,
            values: ValueSet::default(),
        };
        author_linear_stretch(&mut d, "B", &param, None).unwrap();
        let point = PointParam { at: Vec3::new(2.0, 0.0, 0.0), label: "Position1".into(), description: String::new() };
        let action = MoveAction { selection: vec![h2], name: "Move1".into() };
        author_point_move(&mut d, "B", &point, Some(&action)).unwrap();
        let m = super::super::dynamic_block(&d, "B").expect("B is still a dynamic block");
        assert_eq!(m.parameters.len(), 2, "{:?}", m.parameters);
        assert_eq!(m.actions.len(), 1, "{:?}", m.actions);
    }

    #[test]
    fn authored_visibility_data_reads_back_and_set_property_hides_the_controlled_line() {
        let (mut d, h1, h2, r) = fixture();
        let param = VisibilityParam {
            at: Vec3::new(2.0, 0.0, 0.0),
            label: "Visibility1".into(),
            description: String::new(),
            controlled: vec![h2],
            states: vec![VisibilityStateDef { name: "On".into(), visible: vec![h2] }, VisibilityStateDef { name: "Off".into(), visible: Vec::new() }],
        };
        author_visibility(&mut d, "B", &param).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 0, "a Visibility parameter authors with no paired action");
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Visibility1", true));
        let super::super::ParameterKind::Visibility { label, controlled, states, .. } = &p.kind else { panic!("{p:?}") };
        assert_eq!(label, "Visibility1");
        assert_eq!(controlled, &[h2]);
        assert_eq!(states.len(), 2);
        assert_eq!((states[0].name.as_str(), states[0].visible.as_slice()), ("On", [h2].as_slice()));
        assert_eq!((states[1].name.as_str(), states[1].visible.as_slice()), ("Off", [].as_slice()));

        let (_, props) = super::super::custom_properties(&d, r).expect("custom properties");
        let prop = props.iter().find(|p| p.name == "Visibility1").expect("Visibility1 property");
        assert_eq!(prop.value, "On");
        assert_eq!(prop.choices, ["On", "Off"]);

        super::super::set_property(&mut d, r, "Visibility1", "Off").unwrap();
        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let controlled_copy =
            b.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 2.0 && l.b.y == 1.0)).expect("the controlled line's copy");
        assert!(!controlled_copy.common.visible, "the controlled line is hidden in the Off state");
        let other = b.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 0.0)).expect("the other line's copy");
        assert!(other.common.visible, "the uncontrolled line stays visible");
        let _ = h1;
    }

    #[test]
    fn authored_rotation_rotate_data_reads_back_and_a_dragged_grip_rotates_the_selected_line() {
        use super::super::GripPart;
        let (mut d, h1, h2, r) = fixture();
        // Base at the origin, end at (2,0): radius 2, starting angle 0.
        let param = RotationParam {
            base: Vec3::ZERO,
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Angle1".into(),
            description: "Swing".into(),
            values: ValueSet::default(),
        };
        let action = RotateAction { selection: vec![h2], name: "Rotate1".into() };
        author_rotation_rotate(&mut d, "B", &param, Some(&action)).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 1);
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Rotation1", true));
        let super::super::ParameterKind::Rotation { base, end, label, description, .. } = &p.kind else { panic!("{p:?}") };
        assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
        assert_eq!((label.as_str(), description.as_str()), ("Angle1", "Swing"));

        let a = &m.actions[0];
        assert_eq!((a.node, a.name.as_str()), (2, "Rotate1"));
        assert_eq!(a.selection, [h2]);
        assert_eq!(a.connections, [(1, "AngleDelta".to_string())]);
        let super::super::ActionKind::Rotate { base: action_base, .. } = &a.kind else { panic!("{a:?}") };
        assert_eq!((action_base.x, action_base.y), (0.0, 0.0));

        let (_, props) = super::super::custom_properties(&d, r).expect("custom properties");
        let prop = props.iter().find(|p| p.name == "Angle1").expect("Angle1 property");
        assert_eq!(prop.value, "0.0000");

        let g = super::super::grips(&d, r);
        let end_grip = g.iter().find(|g| g.node == 1 && g.part == GripPart::End).expect("the rotation grip is shown");
        assert_eq!((end_grip.at.x, end_grip.at.y), (2.0, 0.0));

        // Dragging the grip to (0, 2) sets the angle to 90 degrees (radius stays 2).
        super::super::drag_grip(&mut d, r, 1, GripPart::End, Vec2::new(0.0, 2.0)).unwrap();
        let (_, props) = super::super::custom_properties(&d, r).expect("custom properties after the drag");
        let prop = props.iter().find(|p| p.name == "Angle1").expect("Angle1 property");
        assert_eq!(prop.value, "90.0000");

        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
        // A 90-degree turn about the origin: (x,y) -> (-y,x). The unselected line (0,0)-(2,0) is
        // unchanged; the selected one, (2,0)-(2,1), becomes (0,2)-(-1,2).
        assert_eq!(lines[0], Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(2.0, 0.0, 0.0) }, "the un-selected line is unchanged");
        let rotated = &lines[1];
        assert!((rotated.a.x - 0.0).abs() < 1e-9 && (rotated.a.y - 2.0).abs() < 1e-9, "{rotated:?}");
        assert!((rotated.b.x - (-1.0)).abs() < 1e-9 && (rotated.b.y - 2.0).abs() < 1e-9, "{rotated:?}");
        let _ = h1;
    }

    #[test]
    fn authored_polar_move_data_reads_back_and_a_dragged_grip_moves_the_selected_line() {
        use super::super::GripPart;
        let (mut d, h1, h2, r) = fixture();
        // Base at the origin, end at (2,0): distance 2, starting angle 0.
        let param = PolarParam { base: Vec3::ZERO, end: Vec3::new(2.0, 0.0, 0.0), label: "Distance1".into(), description: "Reach".into() };
        let action = MoveAction { selection: vec![h2], name: "Move1".into() };
        author_polar_move(&mut d, "B", &param, Some(&action)).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 1);
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Distance1", true));
        let super::super::ParameterKind::Polar { base, end, label, description } = &p.kind else { panic!("{p:?}") };
        assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
        assert_eq!((label.as_str(), description.as_str()), ("Distance1", "Reach"));

        let a = &m.actions[0];
        assert_eq!((a.node, a.name.as_str()), (2, "Move1"));
        assert_eq!(a.selection, [h2]);
        assert_eq!(a.connections, [(1, "PosXDelta".to_string()), (1, "PosYDelta".to_string())]);
        let super::super::ActionKind::Move { multiplier, angle_offset } = &a.kind else { panic!("{a:?}") };
        assert_eq!((*multiplier, *angle_offset), (1.0, 0.0));

        let (_, props) = super::super::custom_properties(&d, r).expect("custom properties");
        let distance = props.iter().find(|p| p.name == "Distance1").expect("Distance1 property");
        assert_eq!(distance.value, "2.0000");
        let angle = props.iter().find(|p| p.name == "Distance1 Angle").expect("Distance1 Angle property");
        assert_eq!(angle.value, "0.0000");

        let g = super::super::grips(&d, r);
        let end_grip = g.iter().find(|g| g.node == 1 && g.part == GripPart::End).expect("the distance grip is shown");
        assert_eq!((end_grip.at.x, end_grip.at.y), (2.0, 0.0));

        // Dragging the grip to (0, 2) sets the distance to 2 (unchanged) and the angle to 90.
        super::super::drag_grip(&mut d, r, 1, GripPart::End, Vec2::new(0.0, 2.0)).unwrap();
        let (_, props) = super::super::custom_properties(&d, r).expect("custom properties after the drag");
        let distance = props.iter().find(|p| p.name == "Distance1").expect("Distance1 property");
        assert_eq!(distance.value, "2.0000");
        let angle = props.iter().find(|p| p.name == "Distance1 Angle").expect("Distance1 Angle property");
        assert_eq!(angle.value, "90.0000");

        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
        // Dragging (2,0) to (0,2) is a (-2,+2) move (end point moved, picked per-axis by the
        // Move action's connections), applied to the selected line (h2's copy) only.
        assert_eq!(lines[0], Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(2.0, 0.0, 0.0) }, "the un-selected line is unchanged");
        let moved = &lines[1];
        assert!((moved.a.x - 0.0).abs() < 1e-9 && (moved.a.y - 2.0).abs() < 1e-9, "{moved:?}");
        assert!((moved.b.x - 0.0).abs() < 1e-9 && (moved.b.y - 3.0).abs() < 1e-9, "{moved:?}");
        let _ = h1;
    }

    #[test]
    fn authored_flip_data_reads_back_and_toggling_mirrors_the_selected_line() {
        let (mut d, h1, h2, r) = fixture();
        // Reflection line is the vertical line x = 2 (base (2,0) -> end (2,5)); h2's own line,
        // (2,0)-(2,1), sits ON that line (both its points stay put when mirrored), so h1's line,
        // (0,0)-(2,0), is the one selected to prove the mirror actually moves something.
        let param = FlipParam {
            base: Vec3::new(2.0, 0.0, 0.0),
            end: Vec3::new(2.0, 5.0, 0.0),
            label: "Flip1".into(),
            description: "Mirror".into(),
            base_state_label: "Not flipped".into(),
            flipped_state_label: "Flipped".into(),
        };
        let action = FlipAction { selection: vec![h1], name: "Flip1".into() };
        author_flip_flip(&mut d, "B", &param, Some(&action)).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 1);
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Flip1", true));
        let super::super::ParameterKind::Flip { base, end, label, description, base_state_label, flipped_state_label } = &p.kind else {
            panic!("{p:?}")
        };
        assert_eq!((base.x, base.y, end.x, end.y), (2.0, 0.0, 2.0, 5.0));
        assert_eq!((label.as_str(), description.as_str()), ("Flip1", "Mirror"));
        assert_eq!((base_state_label.as_str(), flipped_state_label.as_str()), ("Not flipped", "Flipped"));

        let a = &m.actions[0];
        assert_eq!((a.node, a.name.as_str()), (2, "Flip1"));
        assert_eq!(a.selection, [h1]);
        assert_eq!(a.connections, [(1, "Flip".to_string())]);
        assert!(matches!(a.kind, super::super::ActionKind::Flip));

        let (_, props) = super::super::custom_properties(&d, r).expect("custom properties");
        let prop = props.iter().find(|p| p.name == "Flip1").expect("Flip1 property");
        assert_eq!(prop.value, "Not flipped");
        assert_eq!(prop.choices, ["Not flipped", "Flipped"]);

        super::super::set_property(&mut d, r, "Flip1", "Flipped").unwrap();
        let (_, props) = super::super::custom_properties(&d, r).expect("custom properties after the toggle");
        let prop = props.iter().find(|p| p.name == "Flip1").expect("Flip1 property");
        assert_eq!(prop.value, "Flipped");

        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
        // Mirroring (0,0)-(2,0) about x = 2 gives (4,0)-(2,0); the unselected line, (2,0)-(2,1),
        // is on the reflection line and so is unchanged.
        let unselected = lines.iter().find(|l| l.a.x == 2.0 && l.b.y == 1.0).expect("the unselected line's copy");
        assert_eq!((unselected.a.x, unselected.a.y, unselected.b.x, unselected.b.y), (2.0, 0.0, 2.0, 1.0));
        let flipped = lines.iter().find(|l| (l.a.x - 4.0).abs() < 1e-9 || (l.b.x - 4.0).abs() < 1e-9).expect("the mirrored line's copy");
        assert!((flipped.a.x - 4.0).abs() < 1e-9 && (flipped.a.y - 0.0).abs() < 1e-9, "{flipped:?}");
        assert!((flipped.b.x - 2.0).abs() < 1e-9 && (flipped.b.y - 0.0).abs() < 1e-9, "{flipped:?}");

        // Toggling back restores the original (unmirroring is its own inverse).
        super::super::set_property(&mut d, r, "Flip1", "Not flipped").unwrap();
        let name = match &d.entity(r).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => panic!(),
        };
        let b = d.block(&name).unwrap();
        let lines: Vec<Line> = b.entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None }).collect();
        let restored = lines.iter().find(|l| l.a.x == 0.0 || l.b.x == 0.0).expect("the restored line's copy");
        assert_eq!((restored.a.x, restored.a.y, restored.b.x, restored.b.y), (0.0, 0.0, 2.0, 0.0));
        let _ = h2;
    }

    #[test]
    fn authored_alignment_data_reads_back_with_no_action_and_no_property() {
        let (mut d, h1, h2, r) = fixture();
        let _ = (h1, h2);
        let param = AlignmentParam { base: Vec3::new(0.0, 0.0, 0.0), end: Vec3::new(2.0, 0.0, 0.0) };
        author_alignment(&mut d, "B", &param).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 0, "an Alignment parameter authors with no paired action");
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Alignment1", false));
        let super::super::ParameterKind::Alignment { base, end } = &p.kind else { panic!("{p:?}") };
        assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));

        // No Properties-palette entry at all (confirmed real behaviour, see `ParameterKind::
        // Alignment`'s own doc comment): `label()` returns `None`, so `custom_properties`
        // lists nothing for it.
        assert!(p.kind.label().is_none());
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        assert!(props.is_empty(), "Alignment shows no custom property");
    }

    #[test]
    fn authoring_an_alignment_parameter_with_the_same_base_and_end_is_refused() {
        let (mut d, _h1, _h2, _r) = fixture();
        let param = AlignmentParam { base: Vec3::new(1.0, 1.0, 0.0), end: Vec3::new(1.0, 1.0, 0.0) };
        let err = author_alignment(&mut d, "B", &param).unwrap_err();
        assert!(err.contains("must not be the same point"), "{err}");
        assert!(super::super::dynamic_block(&d, "B").is_none(), "nothing changed");
    }

    #[test]
    fn a_block_with_dynamic_block_data_appends_an_alignment_parameter_rather_than_refusing() {
        let (mut d, _h1, h2, _r) = fixture();
        let param = LinearParam {
            base: Vec3::new(0.0, 0.0, 0.0),
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Distance1".into(),
            description: String::new(),
            from_midpoint: false,
            values: ValueSet::default(),
        };
        let action = StretchAction { selection: vec![h2], frame: vec![Vec2::new(1.0, -1.0), Vec2::new(3.0, 2.0)], name: "Stretch1".into() };
        author_linear_stretch(&mut d, "B", &param, Some(&action)).unwrap();
        author_alignment(&mut d, "B", &AlignmentParam { base: Vec3::ZERO, end: Vec3::new(1.0, 0.0, 0.0) }).unwrap();
        let m = super::super::dynamic_block(&d, "B").expect("B is still a dynamic block");
        assert_eq!(m.parameters.len(), 2, "{:?}", m.parameters);
        assert_eq!(m.actions.len(), 1, "{:?}", m.actions);
    }

    #[test]
    fn authored_base_point_data_reads_back_with_no_action_and_no_property() {
        use super::super::GripPart;
        let (mut d, h1, h2, r) = fixture();
        let _ = (h1, h2);
        let param = BasePointParam { at: Vec3::new(2.0, 0.0, 0.0) };
        author_base_point(&mut d, "B", &param).unwrap();

        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 1);
        assert_eq!(m.actions.len(), 0, "a BasePoint parameter authors with no paired action");
        let p = &m.parameters[0];
        assert_eq!((p.node, p.element.as_str(), p.show_properties), (1, "Basepoint", false));
        let super::super::ParameterKind::BasePoint { at } = &p.kind else { panic!("{p:?}") };
        assert_eq!((at.x, at.y), (2.0, 0.0));

        // No Properties-palette entry at all (`label()` returns `None`, the same as Alignment):
        // `custom_properties` lists nothing for it.
        assert!(p.kind.label().is_none());
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        assert!(props.is_empty(), "BasePoint shows no custom property");

        // Its grip is shown and reads back at the authored point.
        let g = super::super::grips(&d, r);
        let grip = g.iter().find(|g| g.node == 1 && g.part == GripPart::At).expect("the base point grip is shown");
        assert_eq!((grip.at.x, grip.at.y), (2.0, 0.0));
    }

    #[test]
    fn dragging_the_base_point_grip_updates_its_own_reported_position() {
        use super::super::GripPart;
        let (mut d, h1, h2, r) = fixture();
        let _ = (h1, h2);
        let param = BasePointParam { at: Vec3::new(2.0, 0.0, 0.0) };
        author_base_point(&mut d, "B", &param).unwrap();

        let g = super::super::grips(&d, r);
        let grip = g.iter().find(|g| g.node == 1 && g.part == GripPart::At).expect("the base point grip is shown");
        assert_eq!((grip.at.x, grip.at.y), (2.0, 0.0));

        // No paired action: dragging only changes the parameter's own stored value, not geometry.
        super::super::drag_grip(&mut d, r, 1, GripPart::At, Vec2::new(7.0, 4.0)).unwrap();
        let g = super::super::grips(&d, r);
        let grip = g.iter().find(|g| g.node == 1 && g.part == GripPart::At).expect("the base point grip is shown after the drag");
        assert_eq!((grip.at.x, grip.at.y), (7.0, 4.0));
    }

    #[test]
    fn a_block_with_dynamic_block_data_appends_a_base_point_parameter_rather_than_refusing() {
        let (mut d, _h1, h2, _r) = fixture();
        let param = LinearParam {
            base: Vec3::new(0.0, 0.0, 0.0),
            end: Vec3::new(2.0, 0.0, 0.0),
            label: "Distance1".into(),
            description: String::new(),
            from_midpoint: false,
            values: ValueSet::default(),
        };
        let action = StretchAction { selection: vec![h2], frame: vec![Vec2::new(1.0, -1.0), Vec2::new(3.0, 2.0)], name: "Stretch1".into() };
        author_linear_stretch(&mut d, "B", &param, Some(&action)).unwrap();
        author_base_point(&mut d, "B", &BasePointParam { at: Vec3::ZERO }).unwrap();
        let m = super::super::dynamic_block(&d, "B").expect("B is still a dynamic block");
        assert_eq!(m.parameters.len(), 2, "{:?}", m.parameters);
        assert_eq!(m.actions.len(), 1, "{:?}", m.actions);
    }

    /// A Linear input, used by every one of these `author_lookup` tests below.
    fn linear_input(base: Vec3, end: Vec3, label: &str) -> LinearParam {
        LinearParam { base, end, label: label.into(), description: String::new(), from_midpoint: false, values: ValueSet::default() }
    }

    /// Two input Linear parameters and a 3-row table author three graph members beyond the
    /// Lookup parameter itself (two input parameters plus the action), matching real AutoCAD's
    /// own `BLOCKLOOKUPPARAMETER` model of any number of input columns — the data-model
    /// restructure this crate's own `LookupAction::inputs` doc comment describes (2026-12-29g).
    #[test]
    fn two_input_lookup_table_authors_two_input_parameters_and_a_wide_table() {
        let (mut d, _h1, _h2, _r) = fixture();
        let param = LookupParam { at: Vec3::new(0.0, -2.0, 0.0), label: "Lookup1".into(), description: String::new() };
        let action = LookupAction {
            inputs: vec![
                linear_input(Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0), "Width"),
                linear_input(Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 1.0, 0.0), "Height"),
            ],
            rows: vec![
                vec!["0".to_string(), "0".to_string(), "Small".to_string()],
                vec!["4".to_string(), "0".to_string(), "Medium".to_string()],
                vec!["4".to_string(), "2".to_string(), "Large".to_string()],
            ],
            unmatched: "Custom".into(),
            name: "Lookup1".into(),
        };
        author_lookup(&mut d, "B", &param, &action).unwrap();
        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 3, "the Lookup parameter plus its two input parameters: {:?}", m.parameters);
        assert_eq!(m.actions.len(), 1);
        let super::super::ActionKind::Lookup { columns, rows } = &m.actions[0].kind else { panic!("{:?}", m.actions[0].kind) };
        assert_eq!(columns.len(), 3, "two input columns plus the output column");
        assert_eq!(columns.iter().filter(|c| !c.lookup).count(), 2);
        assert_eq!(columns.iter().filter(|c| c.lookup).count(), 1);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.len() == 3));
    }

    /// Hostile/malformed `LookupAction::inputs`/`rows` shapes are refused, changing nothing —
    /// never panicking, never silently truncating or padding a row to fit.
    #[test]
    fn hostile_lookup_action_shapes_are_refused_without_mutating_the_drawing() {
        let param = LookupParam { at: Vec3::ZERO, label: "Lookup1".into(), description: String::new() };
        let good_input = linear_input(Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0), "Width");

        // No input parameters at all.
        {
            let (mut d, _h1, _h2, _r) = fixture();
            let action = LookupAction { inputs: vec![], rows: vec![vec!["Only".to_string()]], unmatched: "Custom".into(), name: "Lookup1".into() };
            let err = author_lookup(&mut d, "B", &param, &action).unwrap_err();
            assert!(err.contains("at least one input"), "{err}");
            assert!(super::super::dynamic_block(&d, "B").is_none(), "nothing authored");
        }
        // More input parameters than `MAX_LOOKUP_INPUTS`.
        {
            let (mut d, _h1, _h2, _r) = fixture();
            let inputs: Vec<LinearParam> =
                (0..=MAX_LOOKUP_INPUTS).map(|i| linear_input(Vec3::ZERO, Vec3::new(1.0, i as f64 + 1.0, 0.0), "Width")).collect();
            let row: Vec<String> = (0..=inputs.len()).map(|i| i.to_string()).collect();
            let action = LookupAction { inputs, rows: vec![row], unmatched: "Custom".into(), name: "Lookup1".into() };
            let err = author_lookup(&mut d, "B", &param, &action).unwrap_err();
            assert!(err.contains("most"), "{err}");
            assert!(super::super::dynamic_block(&d, "B").is_none());
        }
        // A row narrower than `inputs.len() + 1`.
        {
            let (mut d, _h1, _h2, _r) = fixture();
            let action = LookupAction {
                inputs: vec![good_input.clone(), linear_input(Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 1.0, 0.0), "Height")],
                rows: vec![vec!["0".to_string(), "Small".to_string()]], // needs 3 cells, has 2
                unmatched: "Custom".into(),
                name: "Lookup1".into(),
            };
            let err = author_lookup(&mut d, "B", &param, &action).unwrap_err();
            assert!(err.contains("exactly"), "{err}");
            assert!(super::super::dynamic_block(&d, "B").is_none());
        }
        // A row wider than `inputs.len() + 1`.
        {
            let (mut d, _h1, _h2, _r) = fixture();
            let action = LookupAction {
                inputs: vec![good_input.clone()],
                rows: vec![vec!["0".to_string(), "0".to_string(), "Small".to_string()]], // needs 2 cells, has 3
                unmatched: "Custom".into(),
                name: "Lookup1".into(),
            };
            let err = author_lookup(&mut d, "B", &param, &action).unwrap_err();
            assert!(err.contains("exactly"), "{err}");
            assert!(super::super::dynamic_block(&d, "B").is_none());
        }
        // An empty cell in an otherwise well-shaped multi-input row.
        {
            let (mut d, _h1, _h2, _r) = fixture();
            let action = LookupAction {
                inputs: vec![good_input, linear_input(Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 1.0, 0.0), "Height")],
                rows: vec![vec!["0".to_string(), " ".to_string(), "Small".to_string()]],
                unmatched: "Custom".into(),
                name: "Lookup1".into(),
            };
            let err = author_lookup(&mut d, "B", &param, &action).unwrap_err();
            assert!(err.contains("non-empty"), "{err}");
            assert!(super::super::dynamic_block(&d, "B").is_none());
        }
    }

    /// A single-input Lookup table (the shape every pre-existing caller still authors) keeps
    /// writing exactly one input parameter plus a 2-column table — the OLD behavior, now
    /// expressed through `inputs: vec![one]` instead of a bare `input` field, is unchanged.
    #[test]
    fn single_input_lookup_table_still_authors_exactly_as_before_the_widening() {
        let (mut d, _h1, _h2, _r) = fixture();
        let param = LookupParam { at: Vec3::new(0.0, -2.0, 0.0), label: "Lookup1".into(), description: String::new() };
        let action = LookupAction {
            inputs: vec![linear_input(Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0), "Distance1")],
            rows: vec![vec!["0".to_string(), "State1".to_string()], vec!["4".to_string(), "State2".to_string()]],
            unmatched: "Custom".into(),
            name: "Lookup1".into(),
        };
        author_lookup(&mut d, "B", &param, &action).unwrap();
        let m = super::super::dynamic_block(&d, "B").expect("B is now a dynamic block");
        assert_eq!(m.parameters.len(), 2, "the Lookup parameter plus its one input parameter");
        assert_eq!(m.actions.len(), 1);
        let super::super::ActionKind::Lookup { columns, rows } = &m.actions[0].kind else { panic!("{:?}", m.actions[0].kind) };
        assert_eq!(columns.len(), 2);
        assert_eq!(rows.len(), 2);
    }
}
