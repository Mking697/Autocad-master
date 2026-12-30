//! Dynamic blocks made in another program, read from the data CADCraft keeps for them.
//!
//! A dynamic block's behaviour lives in objects CADCraft does not write itself and keeps as
//! [`Foreign`](crate::foreign::Foreign) data: the block's BLOCK_RECORD has an extension dictionary
//! whose `ACAD_ENHANCEDBLOCK` entry is an evaluation graph (`ACAD_EVALUATION_GRAPH`), and the
//! graph lists the block's *parameters* (a distance, a point, visibility states, a lookup…) and
//! *actions* (what changing a parameter does to the block's objects: stretch, move, look up…).
//! [`dynamic_block`] reads them into the model below without changing the kept data, so a drawing
//! saved again still carries them exactly as read.
//!
//! Every count and index here comes from the file: they are capped by the data actually present
//! and unknown or damaged objects are skipped, never trusted.

use std::collections::HashMap;

use cadcraft_geom::{Vec2, Vec3};
use serde::Serialize;

use crate::foreign::ForeignObject;
use crate::{Drawing, Handle, RawTag};

mod apply;
mod author;
mod edit;
mod grips;
pub use edit::{
    RemovalPlan, edited_action_fields, edited_action_selection, edited_lookup_table, edited_parameter_fields, remove_action, remove_parameter,
    rewired_action_connection,
};
mod reference;
pub use apply::{drag_grip, set_property};
pub use author::{
    AlignmentParam, ArrayAction, BasePointParam, FlipAction, FlipParam, LinearParam, LookupAction, LookupParam, MAX_LOOKUP_INPUTS, MAX_LOOKUP_ROWS,
    MoveAction, PointParam, PolarParam, RotateAction, RotationParam, ScaleAction, StretchAction, VisibilityParam, VisibilityStateDef, XyParam,
    author_alignment, author_base_point, author_flip_flip, author_linear_scale, author_linear_stretch, author_lookup, author_point_array,
    author_point_move, author_polar_move, author_rotation_rotate, author_visibility, author_xy_array, author_xy_move,
};
pub use grips::{DynGrip, GripPart, GripShape, authoring_action_grips, authoring_grips, grips};
pub use reference::{CustomProperty, Reference, Value, custom_properties, reference};

/// Most objects one evaluation graph is read with.
const MAX_NODES: usize = 10_000;

/// Handles as hex strings in JSON, as commands report them.
fn hex<S: serde::Serializer>(h: &Handle, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&h.hex())
}
fn hexes<S: serde::Serializer>(hs: &[Handle], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(hs.iter().map(|h| h.hex()))
}
fn hex_vertices<S: serde::Serializer>(v: &[(Handle, Vec<i32>)], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(v.iter().map(|(h, i)| (h.hex(), i)))
}

/// A dynamic block's parameters and actions.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicBlock {
    pub parameters: Vec<Parameter>,
    pub actions: Vec<Action>,
    /// Graph members of types not modelled here (grips, constraints…), by DXF type.
    pub other: Vec<String>,
    /// The grip objects by graph id (parameters name their grips by id; visibility states list
    /// the grips shown in them by object).
    #[serde(skip)]
    pub grip_objects: Vec<(i32, Handle)>,
}

/// One parameter: a property a reference to the block can change.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parameter {
    /// Its id in the evaluation graph (actions and lookups refer to parameters by it).
    pub node: i32,
    #[serde(serialize_with = "hex")]
    pub handle: Handle,
    /// The name the block editor shows ("Linear", "Visibility State").
    pub element: String,
    /// The parameter's properties appear in a reference's Properties palette.
    pub show_properties: bool,
    pub kind: ParameterKind,
    /// Graph ids of its grips: a two-point parameter's base and end grips (0 for none), a
    /// one-point parameter's grip. A reference's history records grip drags by these.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub grips: Vec<i32>,
}

/// What a parameter is, with its definition geometry in block coordinates.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ParameterKind {
    /// A distance between two points (Distance1).
    Linear {
        base: Vec3,
        end: Vec3,
        label: String,
        description: String,
        values: ValueSet,
        /// The value changes the end point (`false`) or both points from the midpoint (`true`).
        from_midpoint: bool,
    },
    /// A distance and an angle from a base point. A real `AcDbBlockPolarParameter` names and
    /// describes the distance (305/306, read into `label`/`description` here) *and* the angle
    /// (307/308) as two separate reference properties ("Distance"/"Angle"); this build reads only
    /// the distance's own name/description, the same narrow scope Linear/Rotation already use for
    /// a single labelled value, leaving the angle's own label/description unread for a future
    /// slice that needs it.
    Polar { base: Vec3, end: Vec3, label: String, description: String },
    /// Horizontal and vertical distances from a base point. A real `AcDbBlockXYParameter` names
    /// and describes the x distance (305/306, read into `label`/`description` here) *and* the y
    /// distance (307/308) as two separate reference properties; only the x distance's own
    /// name/description is read here, for the same reason given on [`ParameterKind::Polar`].
    Xy { base: Vec3, end: Vec3, label: String, description: String },
    /// An angle about a base point: `end` gives the current angle and radius (the angle from the
    /// block's x axis to `end - base`); `label`/`description`/`values` mirror Linear's own.
    Rotation { base: Vec3, end: Vec3, label: String, description: String, values: ValueSet },
    /// Aligns the reference with nearby geometry. A real `AcDbBlockAlignmentParameter` carries no
    /// label or description group codes at all — only the perpendicular flag (280); unlike every
    /// other two-point parameter here, an Alignment parameter exposes no property in a reference's
    /// Properties palette in real AutoCAD, so [`ParameterKind::label`] correctly returns `None` for
    /// it, the same as [`ParameterKind::BasePoint`] below. Its own grip and the geometry-snap
    /// behaviour of dragging it are [`super::grips::grips`] and [`super::apply::drag_grip`] (the
    /// latter's own doc comment gives the exact, deliberately bounded snap scope and tolerances).
    Alignment { base: Vec3, end: Vec3 },
    /// Mirrors the objects about the reflection line `base`->`end`: the current state is a
    /// boolean (`base_state_label`/`flipped_state_label` name its two values, "Not flipped"/
    /// "Flipped" by default in AutoCAD), not a change in `base`/`end` themselves, which stay
    /// fixed — unlike every other two-point parameter here.
    Flip { base: Vec3, end: Vec3, label: String, description: String, base_state_label: String, flipped_state_label: String },
    /// A position (Position1).
    Point { at: Vec3, label: String, description: String },
    /// Named sets of visible objects.
    Visibility {
        at: Vec3,
        label: String,
        description: String,
        #[serde(serialize_with = "hexes")]
        controlled: Vec<Handle>,
        states: Vec<VisibilityState>,
    },
    /// A named value chosen from a lookup table.
    Lookup { at: Vec3, label: String, description: String },
    /// Moves the block's base point.
    BasePoint { at: Vec3 },
    /// A parameter type not modelled yet.
    Other { dxf_type: String },
}

impl ParameterKind {
    /// The property name a reference shows ("Distance1", "Visibility1"), when it has one.
    pub fn label(&self) -> Option<&str> {
        match self {
            ParameterKind::Linear { label, .. }
            | ParameterKind::Point { label, .. }
            | ParameterKind::Visibility { label, .. }
            | ParameterKind::Lookup { label, .. }
            | ParameterKind::Rotation { label, .. }
            | ParameterKind::Polar { label, .. }
            | ParameterKind::Xy { label, .. }
            | ParameterKind::Flip { label, .. } => Some(label),
            _ => None,
        }
    }
}

/// One visibility state: its name and the objects shown in it (the parameter's other controlled
/// objects are hidden).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisibilityState {
    pub name: String,
    #[serde(serialize_with = "hexes")]
    pub visible: Vec<Handle>,
    /// The parameters and actions active in this state (their objects).
    #[serde(serialize_with = "hexes")]
    pub active: Vec<Handle>,
}

/// The values a distance or angle may take.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueSet {
    /// Which of the limits below apply (see the methods).
    pub flags: i32,
    pub minimum: f64,
    pub maximum: f64,
    pub increment: f64,
    /// The allowed values, for a list.
    pub list: Vec<f64>,
}

impl ValueSet {
    pub fn has_minimum(&self) -> bool {
        self.flags & 1 != 0
    }
    pub fn has_maximum(&self) -> bool {
        self.flags & 2 != 0
    }
    pub fn has_increment(&self) -> bool {
        self.flags & 4 != 0
    }
    pub fn is_list(&self) -> bool {
        self.flags & 8 != 0
    }
}

/// One action: what changing parameters does to the block's objects.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub node: i32,
    #[serde(serialize_with = "hex")]
    pub handle: Handle,
    /// Its name in the block editor ("Stretch", "Lookup1").
    pub name: String,
    /// Where the block editor shows it.
    pub at: Vec3,
    /// The objects it acts on.
    #[serde(serialize_with = "hexes")]
    pub selection: Vec<Handle>,
    /// Graph ids of the parameters it follows, with the parameter value each connection reads
    /// ("EndXDelta").
    pub connections: Vec<(i32, String)>,
    pub kind: ActionKind,
}

/// What an action does.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ActionKind {
    /// Moves the vertices inside `frame` of the objects listed (all of an object not listed).
    Stretch {
        frame: Vec<Vec2>,
        #[serde(serialize_with = "hex_vertices")]
        vertices: Vec<(Handle, Vec<i32>)>,
        multiplier: f64,
        angle_offset: f64,
    },
    /// A table: each row sets the listed parameter values together.
    Lookup {
        columns: Vec<LookupColumn>,
        rows: Vec<Vec<String>>,
    },
    /// Moves the objects by the change of the parameter values it follows.
    Move {
        multiplier: f64,
        angle_offset: f64,
    },
    /// Scales the selection about `base` by the ratio its connected parameter's own distance
    /// changed: uniformly for the "Scale" connection (`connections` above), or independently per
    /// axis for "XScale"/"YScale". A real `AcDbBlockScaleAction` always writes all three
    /// connections (checked against a real BLOCKSCALEACTION object found in a publicly posted
    /// AutoCAD-exported DXF file, a glass-fitting manufacturer's product download, never any file
    /// from an AutoCAD install on this machine); this build authors only the uniform "Scale"
    /// connection, paired with a Linear parameter (see `author::author_linear_scale`), but reads
    /// all three so a reference's own XY-paired Scale action (independent X/Y connections) also
    /// works. A moving pivot tied to another parameter is the same simplification
    /// [`ActionKind::Rotate`] makes for its own base point.
    Scale {
        base: Vec3,
        /// When set, the action's actual pivot at evaluation time is re-derived from the named
        /// parameter node's own current point (AutoCAD's Action Tool Properties "Base Location:
        /// Dependent", a pivot that moves with another parameter — see
        /// `apply::resolved_base`'s own doc comment for the evaluation-time algorithm).
        /// `None` (every action this build has authored so far) means the independent, fixed
        /// `base` above, exactly as before this field existed.
        ///
        /// On disk this is `AcDbBlockActionWithBasePt`'s own 280 flag (confirmed as a boolean
        /// named `Value280` in a real, MIT-licensed `BlockActionBasePt.cs` from `DomCR/ACadSharp`
        /// on GitHub — licence confirmed through the GitHub API as MIT before the file was read,
        /// clean-room; no (L)GPL/AGPL source was consulted) together with its 92/301 ("X
        /// connection") and 93/302 ("Y connection") pair, which this build only accepts when
        /// both name the *same* node (one connected parameter's own X and Y) and both carry a
        /// non-empty property; any other shape (missing, mismatched nodes, flag clear) reads as
        /// `None`, matching every file this build has ever written, since those always set the
        /// flag to 0. The same two group-code pair is independently corroborated by the
        /// `acadrust` crate (MPL-2.0, an existing unmodified workspace dependency; its own
        /// `BlockActionWithBasePoint` carries a `dependent: bool` field read from 280) — the two
        /// libraries disagree on whether 1011 or 1012 is the "current" vs. "cached/offset" point
        /// (a pre-existing, previously reported evidence conflict; see `docs/gaps.md`'s F3 row),
        /// but agree on 280/92/93/301/302, which is all this field reads or writes.
        base_connection: Option<i32>,
    },
    /// Turns the selection about `base` by the angle change of the Rotation parameter it follows
    /// (the parameter's graph id and "AngleDelta" are in `connections` above). The public DXF
    /// Reference's `AcDbBlockRotateAction` carries a base point and a base-point connection pair
    /// (for a pivot tied to another parameter) besides the angle connection; `base_connection`
    /// below follows that pivot connection the same way [`ActionKind::Scale`]'s own field does
    /// (see its doc comment for the on-disk shape and evaluation-time algorithm).
    Rotate {
        base: Vec3,
        base_connection: Option<i32>,
    },
    Flip,
    /// Repeats the selection in a real 2D grid, following the connected Point or XY
    /// parameter's own X/Y displacement independently: `AcDbBlockArrayAction` (checked against
    /// a real, MIT-licensed `BlockArrayAction.cs` from `DomCR/ACadSharp` on GitHub — the
    /// repository's licence was confirmed through the GitHub API as MIT before this file was
    /// read, clean-room; LibreDWG/FreeCAD/QCAD/SolveSpace and any other (L)GPL source were
    /// never consulted) has no `AcDbBlockActionWithBasePt` base point of its own, unlike
    /// [`ActionKind::Rotate`]/[`ActionKind::Scale`]/[`ActionKind::PolarStretch`] — instead four
    /// `EvalConnection`s (`BaseConnection`/`EndConnection`/`UpdatedBaseConnection`/
    /// `UpdatedEndConnection`) tie it to the connected parameter's own base/end/updated-base/
    /// updated-end properties, and `RowOffset` (140) and `ColumnOffset` (141) give its own cell
    /// spacing along the block's own Y and X axes respectively. `EvalConnection`'s own shared
    /// constants include `DisplacementX`/`DisplacementY`, which this build uses for the two
    /// connections it reads/writes (the same two-connection convention [`ActionKind::Stretch`]/
    /// [`ActionKind::Move`] already use for their own `EndXDelta`/`EndYDelta`). No real
    /// `BLOCKARRAYACTION` object authored by AutoCAD was available on this machine to confirm
    /// the exact connection layout byte-for-byte (the same caveat [`ActionKind::PolarStretch`]'s
    /// own doc comment carries) — this is the best-effort shape, not a verified one.
    ///
    /// `column_spacing`/`row_offset` each independently drive a whole-count tile along their
    /// own axis (round-to-nearest-whole-count, the same math `crates/engine/src/cmd/array/
    /// grip.rs`'s `rounded_count` already uses for a finished array's own count grips,
    /// re-derived here rather than called directly — `cargo xtask layers` forbids this crate
    /// depending on the engine crate): `row_offset == 0.0` keeps the grid one row tall
    /// regardless of the parameter's own Y displacement (the shape every array authored before
    /// `row_offset` became authorable still has, read here for round-trip fidelity either way).
    Array {
        column_spacing: f64,
        row_offset: f64,
    },
    /// Like [`ActionKind::Stretch`] (the same frame, listed vertices and distance
    /// multiplier/angle offset), but the whole selection also turns about `base` by the angle
    /// its connected Polar parameter's own base->end direction turned (AutoCAD's own
    /// documentation: "A polar stretch action rotates, moves, and stretches objects a specified
    /// angle and distance when the key point on the associated polar parameter is changed").
    /// `base` is read the same way [`ActionKind::Rotate`]'s and [`ActionKind::Scale`]'s own base
    /// points are (`AcDbBlockActionWithBasePt`'s current point) — a real
    /// `BLOCKPOLARSTRETCHACTION` object was not available on this machine to check byte-for-byte
    /// (clean-room: no AutoCAD-authored sample at hand), so its own subclass section is read with
    /// the same group codes `AcDbBlockStretchAction` already uses, which the public Block Editor
    /// documentation's description of the action supports; this is the best-effort shape, not a
    /// verified one, and a real sample correcting it is welcome.
    PolarStretch {
        base: Vec3,
        frame: Vec<Vec2>,
        #[serde(serialize_with = "hex_vertices")]
        vertices: Vec<(Handle, Vec<i32>)>,
        multiplier: f64,
        angle_offset: f64,
    },
    /// An action type not modelled yet.
    Other {
        dxf_type: String,
    },
}

/// A lookup table column: the parameter value it reads or sets.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookupColumn {
    /// The parameter's graph id.
    pub node: i32,
    /// The value it stands for ("VisibilityState", "lookupString").
    pub property: String,
    /// A lookup property (shown on the reference) rather than an input.
    pub lookup: bool,
    /// What the reference shows when no row matches ("Custom").
    pub unmatched: String,
}

/// The groups of an object split at its subclass markers (100): `(marker, groups after it)`.
fn sections(tags: &[RawTag]) -> Vec<(&str, &[RawTag])> {
    let mut out: Vec<(&str, &[RawTag])> = Vec::new();
    let mut start = 0;
    let mut name = "";
    for (i, t) in tags.iter().enumerate() {
        if t.code == 100 {
            out.push((name, tags.get(start..i).unwrap_or_default()));
            name = t.value.as_str();
            start = i + 1;
        }
    }
    out.push((name, tags.get(start..).unwrap_or_default()));
    out
}

/// The groups after subclass marker `marker`, empty when the object has none.
fn section<'a>(secs: &[(&str, &'a [RawTag])], marker: &str) -> &'a [RawTag] {
    secs.iter().find(|(n, _)| n.eq_ignore_ascii_case(marker)).map_or(&[], |(_, t)| t)
}

/// Reads groups in order, as an object writes them.
struct Cursor<'a> {
    tags: &'a [RawTag],
    at: usize,
    /// Groups scanned so far. A missing group neither moves the cursor nor ends the loops that
    /// ask for it, so a hostile record could make nested counts rescan it again and again; past
    /// `budget` every lookup fails at once and every count is zero.
    work: usize,
    budget: usize,
}

impl<'a> Cursor<'a> {
    fn new(tags: &'a [RawTag]) -> Self {
        Cursor { tags, at: 0, work: 0, budget: tags.len().saturating_mul(16).saturating_add(1024) }
    }
    /// The next group with `code` from here on (the cursor moves past it).
    fn next(&mut self, code: i32) -> Option<&'a str> {
        if self.work >= self.budget {
            return None;
        }
        let rest = self.tags.get(self.at..)?;
        let Some(rel) = rest.iter().position(|t| t.code == code) else {
            self.work = self.work.saturating_add(rest.len().max(1));
            return None;
        };
        self.work = self.work.saturating_add(rel + 1);
        self.at += rel + 1;
        self.tags.get(self.at - 1).map(|t| t.value.as_str())
    }
    fn string(&mut self, code: i32) -> String {
        self.next(code).unwrap_or_default().to_string()
    }
    fn int(&mut self, code: i32) -> i32 {
        self.next(code).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
    }
    fn real(&mut self, code: i32) -> f64 {
        self.next(code).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
    }
    /// A count read from the file, capped by the groups left (each item needs at least one).
    fn count(&mut self, code: i32) -> usize {
        let n = usize::try_from(self.int(code)).unwrap_or(0).min(self.tags.len().saturating_sub(self.at));
        if self.work >= self.budget { 0 } else { n }
    }
    fn handle(&mut self, code: i32) -> Option<Handle> {
        self.next(code).and_then(Handle::parse_hex)
    }
    fn handles(&mut self, code: i32, n: usize) -> Vec<Handle> {
        (0..n).filter_map(|_| self.handle(code)).collect()
    }
    /// A point written with codes `x`, `x + 10`, `x + 20`.
    fn point(&mut self, x: i32) -> Vec3 {
        let px = self.real(x);
        let py = self.real(x + 10);
        let at = self.at;
        // Z is optional: only take it when it is the very next group.
        let pz = match self.tags.get(at) {
            Some(t) if t.code == x + 20 => self.real(x + 20),
            _ => 0.0,
        };
        Vec3::new(px, py, pz)
    }
}

/// The objects `xdict`'s `ACAD_ENHANCEDBLOCK` evaluation graph lists, when the dictionary has one.
fn graph_members<'a>(objects: &HashMap<Handle, &'a ForeignObject>, xdict: Handle) -> Option<Vec<&'a ForeignObject>> {
    let dict = objects.get(&xdict)?;
    let mut graph = None;
    let mut tags = dict.tags.iter();
    while let Some(t) = tags.next() {
        if t.code == 3 && t.value.eq_ignore_ascii_case("ACAD_ENHANCEDBLOCK") {
            graph = tags.next().filter(|t| t.code == 350 || t.code == 360).and_then(|t| Handle::parse_hex(&t.value));
            break;
        }
    }
    let graph = objects.get(&graph?).filter(|o| o.kind.eq_ignore_ascii_case("ACAD_EVALUATION_GRAPH"))?;
    let members = section(&sections(&graph.tags), "AcDbEvalGraph").iter().filter(|t| t.code == 360).filter_map(|t| Handle::parse_hex(&t.value));
    // Deduplicate member handles before resolving them: a graph can list the same member many
    // times, and parsing each occurrence into its own owned parameter multiplies a single large
    // record into gigabytes of retained allocations (CWE-400).
    let mut seen = std::collections::HashSet::new();
    Some(members.take(MAX_NODES).filter(|h| seen.insert(*h)).filter_map(|h| objects.get(&h).copied()).collect())
}

/// The dynamic block data of block `name` (any case; `*Model_Space` for a drawing that is a
/// block's own drawing), or `None` when it has none.
pub fn dynamic_block(d: &Drawing, name: &str) -> Option<DynamicBlock> {
    let xdict = d.foreign.records.get(&("BLOCK_RECORD".to_string(), name.trim().to_ascii_uppercase()))?.xdict?;
    let objects: HashMap<Handle, &ForeignObject> = d.foreign.objects.iter().map(|o| (o.handle, o)).collect();
    let mut out = DynamicBlock::default();
    for o in graph_members(&objects, xdict)? {
        let secs = sections(&o.tags);
        let node = Cursor::new(section(&secs, "AcDbEvalExpr")).int(90);
        let element = Cursor::new(section(&secs, "AcDbBlockElement")).string(300);
        let kind = o.kind.to_ascii_uppercase();
        if kind.ends_with("PARAMETER") {
            let show_properties = Cursor::new(section(&secs, "AcDbBlockParameter")).int(280) != 0;
            let grips = grip_ids(&secs);
            out.parameters.push(Parameter { node, handle: o.handle, element, show_properties, kind: parameter(&kind, &secs), grips });
        } else if kind.ends_with("ACTION") {
            out.actions.push(action(o.handle, node, element, &kind, &secs));
        } else {
            if kind.ends_with("GRIP") {
                out.grip_objects.push((node, o.handle));
            }
            out.other.push(o.kind.clone());
        }
    }
    Some(out)
}

/// A parameter's grip ids: after a two-point parameter's points, the grip count (170) and the
/// base and end grips (91); after a one-point parameter's point, its grip (93).
fn grip_ids(secs: &[(&str, &[RawTag])]) -> Vec<i32> {
    let two = section(secs, "AcDbBlock2PtParameter");
    if !two.is_empty() {
        let mut c = Cursor::new(two);
        c.point(1010);
        c.point(1011);
        let n = c.count(170).min(2);
        return (0..n).map(|_| c.int(91)).collect();
    }
    let mut c = Cursor::new(section(secs, "AcDbBlock1PtParameter"));
    c.point(1010);
    c.next(93).and_then(|v| v.trim().parse().ok()).into_iter().collect()
}

fn parameter(kind: &str, secs: &[(&str, &[RawTag])]) -> ParameterKind {
    let two = || {
        let mut c = Cursor::new(section(secs, "AcDbBlock2PtParameter"));
        (c.point(1010), c.point(1011))
    };
    let one = || Cursor::new(section(secs, "AcDbBlock1PtParameter")).point(1010);
    match kind {
        "BLOCKLINEARPARAMETER" => {
            let (base, end) = two();
            let mut c = Cursor::new(section(secs, "AcDbBlockLinearParameter"));
            let label = c.string(305);
            let description = c.string(306);
            let from_midpoint = Cursor::new(section(secs, "AcDbBlock2PtParameter")).int(177) == 1;
            ParameterKind::Linear { base, end, label, description, values: value_set(&mut c), from_midpoint }
        }
        "BLOCKPOINTPARAMETER" => {
            let mut c = Cursor::new(section(secs, "AcDbBlockPointParameter"));
            ParameterKind::Point { at: one(), label: c.string(303), description: c.string(304) }
        }
        "BLOCKVISIBILITYPARAMETER" => visibility(one(), section(secs, "AcDbBlockVisibilityParameter")),
        "BLOCKLOOKUPPARAMETER" => {
            let mut c = Cursor::new(section(secs, "AcDbBlockLookupParameter"));
            ParameterKind::Lookup { at: one(), label: c.string(303), description: c.string(304) }
        }
        "BLOCKBASEPOINTPARAMETER" => ParameterKind::BasePoint { at: one() },
        "BLOCKROTATIONPARAMETER" => {
            let (base, end) = two();
            let mut c = Cursor::new(section(secs, "AcDbBlockRotationParameter"));
            let label = c.string(305);
            let description = c.string(306);
            // A second copy of the grip's point (1011) and a radius/offset real (140) follow here
            // in real AutoCAD output, before the value set; CADCraft doesn't need them (`base` and
            // `end` already give the radius and current angle), so `Cursor`'s forward-only lookups
            // simply skip over them to reach the value set's own leading 307, the same way
            // `value_set` itself skips a group it doesn't use.
            c.point(1011);
            c.real(140);
            ParameterKind::Rotation { base, end, label, description, values: value_set(&mut c) }
        }
        "BLOCKPOLARPARAMETER" => {
            let (base, end) = two();
            let mut c = Cursor::new(section(secs, "AcDbBlockPolarParameter"));
            // The distance's own name/description (305/306) — checked against a real
            // BLOCKPOLARPARAMETER object's documented layout: a real file also carries the
            // angle's own name/description (307/308) as a second reference property
            // ("Distance"/"Angle"), which this build does not yet read, see
            // [`ParameterKind::Polar`].
            let label = c.string(305);
            let description = c.string(306);
            ParameterKind::Polar { base, end, label, description }
        }
        "BLOCKXYPARAMETER" => {
            let (base, end) = two();
            let mut c = Cursor::new(section(secs, "AcDbBlockXYParameter"));
            // The x distance's own name/description (305/306); a real file also carries the y
            // distance's own name/description (307/308), not yet read here, see
            // [`ParameterKind::Xy`].
            let label = c.string(305);
            let description = c.string(306);
            ParameterKind::Xy { base, end, label, description }
        }
        "BLOCKALIGNMENTPARAMETER" => {
            // No label/description group codes exist on a real AcDbBlockAlignmentParameter (only
            // the perpendicular flag, 280, which CADCraft doesn't act on yet either); see
            // [`ParameterKind::Alignment`].
            let (base, end) = two();
            ParameterKind::Alignment { base, end }
        }
        "BLOCKFLIPPARAMETER" => {
            let (base, end) = two();
            let mut c = Cursor::new(section(secs, "AcDbBlockFlipParameter"));
            let label = c.string(305);
            let description = c.string(306);
            // The base/flipped state names (307/308, "Not flipped"/"Flipped" by default in
            // AutoCAD) — checked against a real BLOCKFLIPPARAMETER object found inside an
            // actual AutoCAD-exported DXF file publicly posted by a manufacturer (an L-bracket
            // dynamic block on its own public product-download page; never any file from an
            // AutoCAD install on this machine). A real file also carries a label point (1012),
            // a tooltip (309) and a cross-reference count (96) this build doesn't need.
            let base_state_label = c.string(307);
            let flipped_state_label = c.string(308);
            ParameterKind::Flip { base, end, label, description, base_state_label, flipped_state_label }
        }
        other => ParameterKind::Other { dxf_type: other.to_string() },
    }
}

/// A value set after a parameter's name and description: description (307), flags (96),
/// minimum, maximum and increment (141–143), then the listed values (175 count, 144 each).
fn value_set(c: &mut Cursor) -> ValueSet {
    c.next(307);
    let flags = c.int(96);
    let (minimum, maximum, increment) = (c.real(141), c.real(142), c.real(143));
    let n = c.count(175);
    let list = (0..n).filter_map(|_| c.next(144).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite())).collect();
    ValueSet { flags, minimum, maximum, increment, list }
}

/// A visibility parameter: its name and description (301, 302), the objects it controls (93
/// count, 331 each), then each state (92 count): name (303), visible objects (94, 332) and the
/// parameters and actions active in it (95, 333).
fn visibility(at: Vec3, tags: &[RawTag]) -> ParameterKind {
    let mut c = Cursor::new(tags);
    let label = c.string(301);
    let description = c.string(302);
    let n = c.count(93);
    let controlled = c.handles(331, n);
    let states = (0..c.count(92))
        .map(|_| {
            let name = c.string(303);
            let n = c.count(94);
            let visible = c.handles(332, n);
            let n = c.count(95);
            VisibilityState { name, visible, active: c.handles(333, n) }
        })
        .collect();
    ParameterKind::Visibility { at, label, description, controlled, states }
}

fn action(handle: Handle, node: i32, name: String, kind: &str, secs: &[(&str, &[RawTag])]) -> Action {
    let mut c = Cursor::new(section(secs, "AcDbBlockAction"));
    c.next(70);
    let n = c.count(71);
    let selection = c.handles(330, n);
    let at = c.point(1010);
    let (connections, kind) = match kind {
        "BLOCKSTRETCHACTION" => stretch(section(secs, "AcDbBlockStretchAction")),
        "BLOCKLOOKUPACTION" => (Vec::new(), lookup(section(secs, "AcDbBlockLookupAction"))),
        "BLOCKMOVEACTION" => {
            let tags = section(secs, "AcDbBlockMoveAction");
            let mut c = Cursor::new(tags);
            let (multiplier, angle_offset) = (c.real(140), c.real(141));
            (two_connections(tags), ActionKind::Move { multiplier, angle_offset })
        }
        "BLOCKSCALEACTION" => scale(secs),
        "BLOCKROTATEACTION" => rotate(secs),
        "BLOCKFLIPACTION" => flip(secs),
        "BLOCKARRAYACTION" => array_action(secs),
        "BLOCKPOLARSTRETCHACTION" => polar_stretch(secs),
        other => (Vec::new(), ActionKind::Other { dxf_type: other.to_string() }),
    };
    Action { node, handle, name, at, selection, connections, kind }
}

/// Two connections: parameter ids (92, 93) and the values they read (301, 302). Writers order
/// these groups differently (92 93 301 302, or 92 301 93 302), so each is read on its own.
fn two_connections(tags: &[RawTag]) -> Vec<(i32, String)> {
    let first = |code: i32| Cursor::new(tags).next(code).unwrap_or_default().to_string();
    let int = |code: i32| first(code).trim().parse().unwrap_or(0);
    vec![(int(92), first(301)), (int(93), first(302))]
}

/// A Rotate/Scale action's own base-point connection: `AcDbBlockActionWithBasePt`'s 280 flag
/// (see [`ActionKind::Scale`]'s own doc comment for the clean-room citation) plus its 92/301
/// ("X connection") and 93/302 ("Y connection") pair, read independently of each other and of
/// order the same way [`two_connections`] reads the generic two-connection shape. Only accepted
/// when the flag is set, both connections name the *same* node and both properties are
/// non-empty — any other shape (flag clear, mismatched nodes, an empty property, a malformed or
/// hostile "280" text) reads as `None`, the independent/fixed-base case, never a panic and never
/// a guess at which node is meant.
fn base_point_connection(tags: &[RawTag]) -> Option<i32> {
    let first = |code: i32| Cursor::new(tags).next(code).unwrap_or_default().to_string();
    if first(280).trim() != "1" {
        return None;
    }
    let node_x: i32 = first(92).trim().parse().ok()?;
    let node_y: i32 = first(93).trim().parse().ok()?;
    if node_x != node_y || first(301).trim().is_empty() || first(302).trim().is_empty() {
        return None;
    }
    Some(node_x)
}

/// A rotate action: the base point it turns about (`AcDbBlockActionWithBasePt`'s current point,
/// 1011/1021/1031 — read directly) and its own optional base-point connection (see
/// [`base_point_connection`]), plus the single connection to the Rotation parameter's angle
/// (`AcDbBlockRotationAction`'s 94 and 303, named "AngleDelta" in files CADCraft has seen).
fn rotate(secs: &[(&str, &[RawTag])]) -> (Vec<(i32, String)>, ActionKind) {
    let base_tags = section(secs, "AcDbBlockActionWithBasePt");
    let base = Cursor::new(base_tags).point(1011);
    let base_connection = base_point_connection(base_tags);
    let mut c = Cursor::new(section(secs, "AcDbBlockRotationAction"));
    let node = c.int(94);
    let property = c.string(303);
    let connections = if property.is_empty() { Vec::new() } else { vec![(node, property)] };
    (connections, ActionKind::Rotate { base, base_connection })
}

/// A scale action: the base point it scales about (`AcDbBlockActionWithBasePt`'s current point,
/// 1011/1021/1031 — read directly, like `rotate`'s own base point) and its own optional
/// base-point connection (see [`base_point_connection`]), plus up to three connections to a
/// parameter's Scale/XScale/YScale properties (`AcDbBlockScaleAction`'s 94/303, 95/304, 96/305,
/// always present and in that order in a real file, see [`ActionKind::Scale`]'s own doc
/// comment); an authored-here Linear-paired action only ever carries the first, so the other two
/// read as empty properties and are left out of `connections`.
fn scale(secs: &[(&str, &[RawTag])]) -> (Vec<(i32, String)>, ActionKind) {
    let base_tags = section(secs, "AcDbBlockActionWithBasePt");
    let base = Cursor::new(base_tags).point(1011);
    let base_connection = base_point_connection(base_tags);
    let mut c = Cursor::new(section(secs, "AcDbBlockScaleAction"));
    let node_s = c.int(94);
    let node_x = c.int(95);
    let node_y = c.int(96);
    let prop_s = c.string(303);
    let prop_x = c.string(304);
    let prop_y = c.string(305);
    let connections = [(node_s, prop_s), (node_x, prop_x), (node_y, prop_y)].into_iter().filter(|(_, p)| !p.is_empty()).collect();
    (connections, ActionKind::Scale { base, base_connection })
}

/// A flip action: its connections to the Flip parameter's own properties
/// (`AcDbBlockFlipAction`'s 92-95/301-304) — a real file (the same L-bracket sample used for
/// `BLOCKFLIPPARAMETER` above) carries all four ("Flip", "UpdatedFlip", "UpdatedBase",
/// "UpdatedEnd"), unlike `AcDbBlockRotateAction`'s single "AngleDelta"; only the first ("Flip",
/// the toggle itself) is followed here — the other three feed the parameter's own grip location
/// component, not evaluated here, the same conservative choice `rotate`'s own base-point
/// connections make.
fn flip(secs: &[(&str, &[RawTag])]) -> (Vec<(i32, String)>, ActionKind) {
    let mut c = Cursor::new(section(secs, "AcDbBlockFlipAction"));
    let node = c.int(92);
    let property = c.string(301);
    let connections = if property.is_empty() { Vec::new() } else { vec![(node, property)] };
    (connections, ActionKind::Flip)
}

/// A stretch action's own frame, moved vertices and distance multiplier/angle offset, shared by
/// [`stretch`] and [`polar_stretch`] (both read an `AcDbBlockStretchAction`-shaped section): the
/// frame (72 count, 1011/1021 points), the objects whose vertices move (73 count; each a 331
/// handle, a 74 count and 94 vertex indices), then the distance multiplier (140) and angle offset
/// (141).
fn stretch_fields(tags: &[RawTag]) -> (Vec<Vec2>, Vec<(Handle, Vec<i32>)>, f64, f64) {
    let mut c = Cursor::new(tags);
    let n = c.count(72);
    let frame = (0..n)
        .map(|_| {
            let x = c.real(1011);
            Vec2::new(x, c.real(1021))
        })
        .collect();
    let objects = c.count(73);
    let vertices = (0..objects)
        .filter_map(|_| {
            let h = c.handle(331)?;
            let n = c.count(74);
            Some((h, (0..n).map(|_| c.int(94)).collect()))
        })
        .collect();
    c.next(75);
    let (multiplier, angle_offset) = (c.real(140), c.real(141));
    (frame, vertices, multiplier, angle_offset)
}

/// A stretch action: its two connections, then the shared fields [`stretch_fields`] reads.
fn stretch(tags: &[RawTag]) -> (Vec<(i32, String)>, ActionKind) {
    let connections = two_connections(tags);
    let (frame, vertices, multiplier, angle_offset) = stretch_fields(tags);
    (connections, ActionKind::Stretch { frame, vertices, multiplier, angle_offset })
}

/// A polar stretch action: the base point it also turns about (`AcDbBlockActionWithBasePt`'s
/// current point, 1011/1021/1031 — read directly, like [`rotate`]'s and [`scale`]'s own base
/// points, since the surrounding base-point connections are not yet followed either), its two
/// connections and the same stretch fields [`stretch`] reads from its own subclass section (see
/// [`ActionKind::PolarStretch`]'s own doc comment for why this shape is a best-effort one).
fn polar_stretch(secs: &[(&str, &[RawTag])]) -> (Vec<(i32, String)>, ActionKind) {
    let base = Cursor::new(section(secs, "AcDbBlockActionWithBasePt")).point(1011);
    let tags = section(secs, "AcDbBlockPolarStretchAction");
    let connections = two_connections(tags);
    let (frame, vertices, multiplier, angle_offset) = stretch_fields(tags);
    (connections, ActionKind::PolarStretch { base, frame, vertices, multiplier, angle_offset })
}

/// An array action: the two `DisplacementX`/`DisplacementY` connections (the same two-connection
/// shape [`two_connections`] already reads for Stretch/Move/PolarStretch — see
/// [`ActionKind::Array`]'s own doc comment for why only the first two of a real file's four
/// connections are read here), then `RowOffset` (140, kept but not acted on) and `ColumnOffset`
/// (141, this build's own repeat spacing). Each field is read with its own fresh cursor (like
/// `two_connections`'s own lookups), so it is found wherever it sits in the file regardless of
/// the connections' and the two numeric fields' relative order, which was not possible to confirm
/// from a real sample (clean-room).
fn array_action(secs: &[(&str, &[RawTag])]) -> (Vec<(i32, String)>, ActionKind) {
    let tags = section(secs, "AcDbBlockArrayAction");
    let connections = two_connections(tags);
    let row_offset = Cursor::new(tags).real(140);
    let column_spacing = Cursor::new(tags).real(141);
    (connections, ActionKind::Array { column_spacing, row_offset })
}

/// A lookup table: rows (92) and columns (93), the cells row by row (302, after a 301 header),
/// then each column: unmatched name (303 then 305), parameter id (94), lookup flag (282) and the
/// parameter value it stands for (304).
fn lookup(tags: &[RawTag]) -> ActionKind {
    let mut c = Cursor::new(tags);
    let rows = c.count(92);
    let cols = c.count(93);
    c.next(301);
    let cells = rows.saturating_mul(cols).min(tags.len());
    let flat: Vec<String> = (0..cells).map(|_| c.string(302)).collect();
    let rows = flat.chunks(cols.max(1)).map(<[String]>::to_vec).collect();
    let columns = (0..cols)
        .map(|_| {
            c.next(303);
            let node = c.int(94);
            let lookup = c.int(282) != 0;
            let unmatched = c.string(305);
            let property = c.string(304);
            LookupColumn { node, property, lookup, unmatched }
        })
        .collect();
    ActionKind::Lookup { columns, rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(code: i32, value: &str) -> RawTag {
        RawTag { code, value: value.to_string() }
    }

    /// Counts that promise groups the record doesn't have: each nested loop would rescan the
    /// record for them. The work budget keeps this linear in the record's size.
    #[test]
    fn hostile_counts_with_missing_groups_stay_linear() {
        let n = 20_000;
        let mut tags = vec![tag(93, "0"), tag(92, &n.to_string())];
        tags.extend((0..n).map(|_| tag(94, &n.to_string())));
        let ParameterKind::Visibility { states, .. } = visibility(Vec3::default(), &tags) else { panic!("a visibility parameter") };
        assert!(states.len() <= n && states.iter().all(|s| s.visible.is_empty()));

        let mut tags = vec![tag(73, &n.to_string())];
        tags.extend((0..n).flat_map(|_| [tag(331, "1F"), tag(74, &n.to_string())]));
        let (_, ActionKind::Stretch { vertices, .. }) = stretch(&tags) else { panic!("a stretch action") };
        let ints: usize = vertices.iter().map(|(_, v)| v.len()).sum();
        assert!(ints <= 16 * tags.len() + 1024, "{ints}");
    }

    /// A Polar parameter's base/end and its distance's own label/description (305/306 on
    /// `AcDbBlockPolarParameter`, the same codes Linear/Rotation use for their own single
    /// labelled value) round-trip through `parameter()`.
    #[test]
    fn polar_parameter_reads_base_end_and_label() {
        let tags = vec![
            tag(100, "AcDbBlockElement"),
            tag(100, "AcDbBlockParameter"),
            tag(100, "AcDbBlock2PtParameter"),
            tag(1010, "1.5"),
            tag(1020, "2.5"),
            tag(1030, "0.0"),
            tag(1011, "10.5"),
            tag(1021, "20.5"),
            tag(1031, "0.0"),
            tag(100, "AcDbBlockPolarParameter"),
            tag(305, "Distance1"),
            tag(306, "A polar distance"),
        ];
        let secs = sections(&tags);
        let ParameterKind::Polar { base, end, label, description } = parameter("BLOCKPOLARPARAMETER", &secs) else { panic!("a polar parameter") };
        assert_eq!(base, Vec3::new(1.5, 2.5, 0.0));
        assert_eq!(end, Vec3::new(10.5, 20.5, 0.0));
        assert_eq!(label, "Distance1");
        assert_eq!(description, "A polar distance");
        assert_eq!(ParameterKind::Polar { base, end, label, description }.label(), Some("Distance1"));
    }

    /// A polar stretch action's base point (`AcDbBlockActionWithBasePt`'s current point), its two
    /// connections, frame, vertices and distance multiplier/angle offset all round-trip through
    /// `polar_stretch()` (see [`ActionKind::PolarStretch`]'s own doc comment for the shape this
    /// reads, since no real sample was available to check against byte-for-byte).
    #[test]
    fn polar_stretch_action_reads_base_connections_frame_and_multiplier() {
        let tags = vec![
            tag(100, "AcDbBlockActionWithBasePt"),
            tag(1011, "5.0"),
            tag(1021, "7.0"),
            tag(1031, "0.0"),
            tag(100, "AcDbBlockPolarStretchAction"),
            tag(92, "1"),
            tag(301, "Distance"),
            tag(93, "1"),
            tag(302, "Angle"),
            tag(72, "1"),
            tag(1011, "2.0"),
            tag(1021, "3.0"),
            tag(73, "0"),
            tag(140, "1.5"),
            tag(141, "0.25"),
        ];
        let secs = sections(&tags);
        let (connections, kind) = polar_stretch(&secs);
        let ActionKind::PolarStretch { base, frame, vertices, multiplier, angle_offset } = kind else { panic!("a polar stretch action") };
        assert_eq!(base, Vec3::new(5.0, 7.0, 0.0));
        assert_eq!(connections, vec![(1, "Distance".to_string()), (1, "Angle".to_string())]);
        assert_eq!(frame, vec![Vec2::new(2.0, 3.0)]);
        assert!(vertices.is_empty());
        assert_eq!(multiplier, 1.5);
        assert_eq!(angle_offset, 0.25);
    }

    /// Hostile counts on a polar stretch action's own frame/vertices stay linear in the record's
    /// size, the same guarantee [`hostile_counts_with_missing_groups_stay_linear`] already proves
    /// for a plain stretch action (both share [`stretch_fields`]).
    #[test]
    fn hostile_polar_stretch_counts_stay_linear() {
        let n = 20_000;
        let mut tags = vec![tag(100, "AcDbBlockPolarStretchAction"), tag(73, &n.to_string())];
        tags.extend((0..n).flat_map(|_| [tag(331, "1F"), tag(74, &n.to_string())]));
        let secs = sections(&tags);
        let (_, kind) = polar_stretch(&secs);
        let ActionKind::PolarStretch { vertices, .. } = kind else { panic!("a polar stretch action") };
        let ints: usize = vertices.iter().map(|(_, v)| v.len()).sum();
        assert!(ints <= 16 * tags.len() + 1024, "{ints}");
    }
}
