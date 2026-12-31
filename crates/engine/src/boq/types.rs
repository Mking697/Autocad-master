//! Domain types for the PUF sandwich-panel fabrication BOQ engine.
//!
//! All linear dimensions are millimetres unless the name says otherwise. This is a port of the
//! owner's own Panel Suite engine (`core/types.ts` in their `Palen-Suite` repository) — every
//! rule here was reverse-engineered there from real production BOQ sheets; see that repo's
//! `core/rules.ts`/`core/boq.ts` doc comments for the shop citations this port carries over.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Mm = f64;
/// A point on the job plan, in millimetres.
pub type Pt = (Mm, Mm);

/// A wall end is either this room's own wall, or a neighbouring room's wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EndKind {
    Own,
    Shared,
}

/// Which fabrication system a [`BoqRow`] belongs to — lets a caller ask for only the rows it
/// actually needs (e.g. "this selection is just the wall layout drawing, I don't want floor/
/// ceiling/door rows mixed in") without CADCraft needing to re-derive wall/floor/ceiling/door as
/// independently selectable drawing entities: they stay one coupled computation from a room's
/// outline (a floor/ceiling panel's size genuinely depends on the wall layout around it), and
/// this tag is what a command-level `categories` filter (see `cmd::boqpuf::run_boqpuf`) keys on
/// after the fact. Corner and butt-joint panels are `Wall` — they're part of the wall system
/// (sized from `wallTh`, printed alongside the outer/inner wall rows), not a system of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoqCategory {
    #[default]
    Wall,
    Ceiling,
    Floor,
    Door,
}

/// Per-edge input that geometry cannot carry: what the drawing calls this wall, where its door
/// sits, and the two draftsman escapes.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EdgeOverride {
    /// Wall id printed on the drawing, e.g. "N". Defaults to E0, E1, …
    pub id: Option<String>,
    /// This side of the room is the neighbouring room's wall, so this room does not own it: no
    /// panels, and no corner panel at either of its ends.
    pub shared: bool,
    pub door: Option<DoorSpec>,
    /// Skins on this wall's panels; each side falls back to the room's.
    pub skin: Option<PartialSkinPair>,
    /// The whole wall is a butt joint panel — wider outer blank, narrower inner.
    pub butt_joint: bool,
    /// Draftsman override: split the run into this many equal pieces.
    pub equal_pieces: Option<u32>,
    /// Draftsman override: the exact widths read off the drawing.
    pub panels: Option<Vec<Mm>>,
}

/// At a re-entrant (concave) corner one wall runs through and the other butts into its face,
/// losing a wall thickness. Which one runs through is a draftsman decision the geometry cannot
/// tell us, so it is stated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Through {
    Prev,
    Next,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VertexOverride {
    /// Which of the two walls meeting here is continuous.
    pub through: Option<Through>,
    /// No corner panel here, stated explicitly (`Some(false)`); the two walls then meet
    /// directly, same handling as a re-entrant corner.
    pub corner: Option<bool>,
    /// How far this corner panel reaches down each of the two walls meeting here, when it is
    /// not the room's `corner_leg`.
    pub leg: Option<Mm>,
    /// This vertex is not 90 degrees and is accepted as cut at an angle, rather than being the
    /// engine's error. Neither wall gets a corner panel or a butt allowance here.
    pub cut: bool,
}

/// A room's external envelope as a closed polygon, clockwise, in job coordinates. Edge i runs
/// from `points[i]` to `points[i+1]`; vertex i is where edge i-1 meets edge i.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoomOutline {
    pub points: Vec<Pt>,
    pub edges: BTreeMap<usize, EdgeOverride>,
    pub vertices: BTreeMap<usize, VertexOverride>,
}

/// A freestanding wall placed inside the room by hand — not part of the outline, so it opens no
/// corner panel at either end and does not split the floor or ceiling. The estimator places it by
/// clicking a point and typing its length and thickness (shop vocabulary: a "Piller Panel" is this
/// — a single standalone column/partition wrapped in its own pair of panels).
///
/// `points` is a chain of two or more vertices, in the room's own local coordinates (same axes as
/// [`RoomOutline::points`]) — two for a straight wall, more for one that bends. A bend is
/// deliberately a plain butt join with no corner/mitre piece of its own, the same as two separate
/// straight partitions that happen to touch (ported verbatim from the owner's own `Palen-Suite`
/// reference, `core/types.ts`'s own `Partition`/`partitionSegments` — the shop's own words there:
/// "simple butt-join... jaisa 2 alag seedhi partitions already touch kar sakti hain" — no shop
/// decision exists for a mitred corner, so none is built here either).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Partition {
    pub id: Option<String>,
    /// Two or more vertices, in the room's own local coordinates.
    pub points: Vec<Pt>,
    pub thickness: Mm,
    /// Skins on its two faces; each falls back to the room's own.
    pub skin: Option<PartialSkinPair>,
}

/// One straight run of a partition's own vertex chain.
pub struct PartitionSegment {
    pub p1: Pt,
    pub p2: Pt,
    pub thickness: Mm,
    pub skin: Option<PartialSkinPair>,
}

/// Explodes a partition's vertex chain into its straight runs — `points.len() - 1` segments for
/// a chain of `points.len()` vertices (a 2-point partition is already exactly one segment).
/// Matches `Palen-Suite`'s own `partitionSegments` field for field.
pub fn partition_segments(p: &Partition) -> Vec<PartitionSegment> {
    p.points.windows(2).map(|w| PartitionSegment { p1: w[0], p2: w[1], thickness: p.thickness, skin: p.skin.clone() }).collect()
}

/// One sheet material at one thickness — the skin on a face of a panel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkinSpec {
    pub material: String,
    pub thickness: f64,
}

/// A panel has two skins, and they need not be the same material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkinPair {
    pub outer: SkinSpec,
    pub inner: SkinSpec,
}

/// Same shape as [`SkinPair`] but every field optional, for a wall/door override that may state
/// only one side.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PartialSkinPair {
    pub outer: Option<SkinSpec>,
    pub inner: Option<SkinSpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Swing {
    In,
    Out,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DoorSpec {
    /// BOQ label, e.g. "Flush Door (LHS) PP".
    pub label: String,
    pub r#type: Option<String>,
    pub core: Option<String>,
    /// Which hand the door is hung on — "LHS" or "RHS".
    pub hand: Option<String>,
    pub swing: Option<Swing>,
    /// Skins on the door leaf; defaults to the room's.
    pub skin: Option<PartialSkinPair>,
    /// Clear opening.
    pub clear_w: Mm,
    pub clear_h: Mm,
    /// Panel module the door assembly occupies in the wall run.
    pub module_w: Mm,
    pub from_left: Option<Mm>,
    pub from_right: Option<Mm>,
    pub frame: Option<Mm>,
    pub chq_height: Option<Mm>,
    pub lift_above_floor: Option<Mm>,
    pub lift_above_ground: Option<Mm>,
    /// This door sits on a wall shared between two rooms, so it belongs to neither room's own
    /// block — `build_job` pulls it (and its door-top panel, if the wall is tall enough for one)
    /// out into a separate "Shared Doors" block covering the whole job instead. A single room's
    /// own `build_room_block` call still includes it there (nothing to pull it out *into*
    /// without the job context), so this only changes anything when run through `build_job`.
    pub standalone: bool,
}

impl Default for DoorSpec {
    fn default() -> Self {
        DoorSpec {
            label: String::new(),
            r#type: None,
            core: None,
            hand: None,
            swing: None,
            skin: None,
            clear_w: 0.0,
            clear_h: 0.0,
            module_w: 0.0,
            from_left: None,
            from_right: None,
            frame: None,
            chq_height: None,
            lift_above_floor: None,
            lift_above_ground: None,
            standalone: false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WallSpec {
    pub id: String,
    /// External run of this wall, corner legs included.
    pub length: Mm,
    pub corner_start: bool,
    pub corner_end: bool,
    pub corner_start_leg: Option<Mm>,
    pub corner_end_leg: Option<Mm>,
    /// This end butts into the face of another wall rather than meeting it at a corner panel.
    pub butt_start: bool,
    pub butt_end: bool,
    /// The whole wall is a butt joint panel.
    pub butt_joint: bool,
    pub door: Option<DoorSpec>,
    pub skin: Option<PartialSkinPair>,
    pub equal_pieces: Option<u32>,
    pub panels: Option<Vec<Mm>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoomLabels {
    pub wall_outer: String,
    pub wall_inner: String,
    pub butt_outer: String,
    pub butt_inner: String,
    pub corner_outer: String,
    pub corner_inner: String,
    pub roof: String,
    pub floor: String,
    pub door_top_outer: String,
    pub door_top_inner: String,
    pub partition_outer: String,
    pub partition_inner: String,
}

impl Default for RoomLabels {
    fn default() -> Self {
        crate::boq::rules::default_labels()
    }
}

/// One layer of a panelised floor panel.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FloorLayer {
    /// "PPGI", "SS", "Ply", "AL. CHQ" … the core layer is always "Puf".
    pub material: String,
    pub th: Mm,
}

/// One flashing the estimator added by hand.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraFlashing {
    pub r#type: String,
    pub material: String,
    pub thickness: f64,
    /// Flat width of the strip.
    pub width: Mm,
    /// How much of it, which is what the running metre counts.
    pub length: Mm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitAxis {
    W,
    L,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FloorKind {
    PufSlab,
    Panelised,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FloorSpec {
    /// Whether a floor is built at all. Omitted (`true`) means fitted.
    pub fitted: bool,
    pub kind: FloorKind,
    pub th: Mm,
    pub desc: String,
    /// Panelised only, e.g. 1220.
    pub module: Option<Mm>,
    pub split_axis: Option<SplitAxis>,
    pub layers: Option<Vec<FloorLayer>>,
    /// Skin override; falls back to the room's (same as a wall/ceiling with no override of its
    /// own) — unlike the wall/ceiling default this is stated explicitly by every caller that
    /// cares, since a floor's skin is otherwise easy to leave unset and silently inherit PPGI 0.4.
    pub skin: Option<PartialSkinPair>,
}

impl Default for FloorSpec {
    fn default() -> Self {
        FloorSpec { fitted: true, kind: FloorKind::PufSlab, th: 0.0, desc: String::new(), module: None, split_axis: None, layers: None, skin: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CeilingSpec {
    #[serde(default = "default_true")]
    pub fitted: bool,
    pub split_axis: SplitAxis,
    pub w_ends: [EndKind; 2],
    pub l_ends: [EndKind; 2],
    /// Skin override; falls back to the room's (the wall default) when unset, same mechanism as
    /// a wall's own [`PartialSkinPair`] override.
    pub skin: Option<PartialSkinPair>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomExt {
    pub w: Mm,
    pub l: Mm,
    pub h: Mm,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoomSpec {
    pub name: String,
    pub ext: RoomExt,
    pub wall_th: Mm,
    pub ceil_th: Mm,
    /// The L cut — omitted follows `lCutDefault(wallTh)`.
    pub l_cut: Option<bool>,
    pub flashing_skin: Option<SkinSpec>,
    pub extra_flashing: Vec<ExtraFlashing>,
    pub floor: FloorSpec,
    pub ceiling: CeilingSpec,
    pub show_elevations: bool,
    pub walls: Vec<WallSpec>,
    /// The room's plan geometry; `walls` is compiled from this by [`crate::boq::plan::compile_walls`]
    /// when the caller builds it that way (a job may also state `walls` directly).
    pub outline: Option<RoomOutline>,
    pub at: Option<Pt>,
    /// Panel module for wall + ceiling, e.g. 1180 or 1030.
    pub module: Mm,
    pub corner_leg: Mm,
    pub min_panel_width: Mm,
    pub max_split_pieces: u32,
    pub balance_pieces: Option<u32>,
    pub labels: Option<RoomLabels>,
    pub skin: Option<PartialSkinPair>,
    pub boq_group: Option<String>,
    /// Freestanding walls placed inside the room by hand — see [`Partition`]. Never affects the
    /// outline, the floor or the ceiling.
    pub partitions: Vec<Partition>,
}

impl Default for RoomExt {
    fn default() -> Self {
        RoomExt { w: 0.0, l: 0.0, h: 0.0 }
    }
}

impl Default for CeilingSpec {
    fn default() -> Self {
        CeilingSpec { fitted: true, split_axis: SplitAxis::W, w_ends: [EndKind::Own, EndKind::Own], l_ends: [EndKind::Own, EndKind::Own], skin: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSpec {
    pub job_no: String,
    /// PUF chemical density, kg/m3. Source sheets are all computed at 40.
    pub density: f64,
    pub rooms: Vec<RoomSpec>,
}

/// One printed line of the SHEET FABRICATION table.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BoqRow {
    pub desc: String,
    pub panel_w: Option<Mm>,
    pub panel_l: Option<Mm>,
    pub blank_w: Option<Mm>,
    pub blank_l: Option<Mm>,
    /// "Sheet Panel" column — blank on (Inner) and frame rows.
    pub panel_qty: Option<u32>,
    /// "PPGI 0.4MM" column.
    pub ppgi_qty: Option<u32>,
    /// "PLY 12MM" column.
    pub ply_qty: Option<u32>,
    pub thk: Mm,
    /// kg — only carried on the row that owns the foam.
    pub chem_weight: f64,
    pub area_sqmt: f64,
    pub skin: Option<String>,
    /// Which fabrication system this row belongs to (wall/ceiling/floor/door) — see
    /// [`BoqCategory`]'s own doc comment. Defaults to `Wall` so JSON produced before this field
    /// existed (or a caller that never set it) still deserializes.
    pub category: BoqCategory,
    /// "Act. Production" — a shop-floor production-tracking note (e.g. a batch percentage),
    /// not a computed BOQ quantity: this engine has no rule that derives it (confirmed against
    /// the owner's own `Palen-Suite` reference, which doesn't carry this column either), so it
    /// is always empty here. Carried through purely so a printed/exported sheet has the blank
    /// column in the right place for the estimator to fill in by hand, matching their existing
    /// Excel workflow — never populated or read by anything in this engine.
    pub act_production: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoqTotals {
    pub panel_qty: u32,
    pub ppgi_qty: u32,
    pub ply_qty: u32,
    pub chem_weight: f64,
    pub area_sqmt: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoqBlock {
    /// e.g. "120mm (Freezer Room)".
    pub title: String,
    /// e.g. "SPECIFICATION: 3050 X 4575 X 2590 MM (EXT.)".
    pub spec: String,
    pub rows: Vec<BoqRow>,
    pub totals: BoqTotals,
}
