//! Reads a room's plan geometry from the drawing itself — closes the gap `plan/STATUS.md`/
//! `docs/gaps.md` flagged: previously a [`RoomSpec`] had to be hand-typed as JSON even when the
//! room was already drawn. There is no AutoCAD convention for this (BOQ itself is a CADCraft
//! original, see `crate::cmd::boq`'s own doc comment), so this is CADCraft's own, documented here
//! rather than guessed at silently:
//!
//! - The room's external envelope is one closed LWPOLYLINE (`boundary`); its vertices are read
//!   directly as [`RoomOutline::points`], in the drawing's own linear units times `scale` (mm per
//!   drawing unit — the default, 1, assumes the room was drawn in mm, CADCraft's own convention
//!   elsewhere in this engine).
//! - Room-level numbers a 2D outline cannot carry (wall/ceiling thickness, panel module, corner
//!   leg, room height, …) come from an attributed block reference (`meta`) placed anywhere in the
//!   drawing — the same mechanism real drafters already use to tag equipment, not a new drawing
//!   feature. One ATTRIB per field, tag names case-insensitive: `NAME`, `H`, `WALLTH`, `CEILTH`,
//!   `MODULE`, `CORNERLEG`, `MINPANELWIDTH`, `MAXSPLITPIECES`; `BALANCEPIECES`,
//!   `LCUT` (`"true"`/`"false"`), `BOQGROUP`, `FLOORTH`, `FLOORDESC`, `SHAREDSIDES`,
//!   `BUTTJOINTSIDES` are optional. `SHAREDSIDES`/`BUTTJOINTSIDES` mark a wall this room doesn't
//!   own, or a wall that's a butt joint, without redrawing anything: a comma/space-separated list
//!   of `N`/`S`/`E`/`W` (case-insensitive) — each edge is classified by which cardinal direction
//!   its own outward normal (from the boundary's own centroid to the edge's midpoint) points
//!   closest to, so this works for the common axis-aligned room without needing to know
//!   `boundary`'s own vertex order; an edge whose own side isn't listed stays normally
//!   owned/non-butt-joint. A letter that isn't one of N/S/E/W is a hard
//!   [`FromDrawingError::BadSharedSide`]/[`FromDrawingError::BadButtJointSide`], never silently
//!   ignored.
//! - `meta` itself is optional: a room drawn as just a dimensioned boundary (no attributed block
//!   at all — the common case for a quick right-click BOQ off a plain outline) falls back to
//!   [`DEFAULT_META`]'s own shop defaults (2590mm height, 120mm wall/ceiling, 1180mm module, 300mm
//!   corner leg, 150mm minimum panel width, 2 max split pieces — the same numbers the Quick Room
//!   BOQ calculator starts from) rather than refusing outright. A present `meta` always wins field
//!   by field: any attribute it DOES carry overrides that one default, so a drafter can tag only
//!   the fields that differ from the shop standard instead of repeating every one of them.
//! - Doors are attributed block references placed on the wall they open through: `CLEARW`,
//!   `CLEARH` and `MODULEW` are required; `LABEL` (defaults to the block name), `TYPE`, `CORE`,
//!   `HAND`, `SWING` (`"IN"`/`"OUT"`), `FROMLEFT`, `FROMRIGHT`, `FRAME`, `CHQHEIGHT`,
//!   `LIFTABOVEFLOOR`, `LIFTABOVEGROUND` are optional. Given explicitly (`doors`) or
//!   auto-detected: with no explicit list, every INSERT in the boundary's own space that carries
//!   a `CLEARW` attribute is a candidate, matched to its nearest wall edge; a candidate further
//!   than `door_tol` from every edge is refused rather than silently dropped or guessed onto the
//!   wrong wall. `FROMLEFT` defaults to the door's own projected distance along that edge from
//!   its start vertex when not stated.
//! - Extra/typed flashing (the estimator's escape hatch for a gutter/hanging/second-U flashing
//!   the automatic inner/outer/U rule in `flashing.rs` doesn't cover — [`super::ExtraFlashing`],
//!   the `boqpuf.insertflashingtemplate` block) are attributed block references carrying all 5
//!   tags `TYPE`, `MATERIAL`, `THICKNESS`, `WIDTH`, `LENGTH` (all required; non-numeric
//!   THICKNESS/WIDTH/LENGTH is a hard [`FromDrawingError::BadNumber`]). Given explicitly
//!   (`flashing`, trusted as-is, same as `meta` needs no location check) or auto-detected: with
//!   no explicit list, every attributed INSERT carrying all 5 tags whose insertion point falls
//!   *inside* this room's own boundary polygon ([`cadcraft_geom::point_in_polygon`]) becomes one
//!   `extra_flashing` entry — one block, one entry, never merged/averaged; a candidate outside
//!   the boundary is simply not this room's (no error — it may belong to a different room in a
//!   multi-room selection, which is resolved by geometry one layer up, e.g.
//!   `crate::cmd::boqpuf`'s/the UI's own multi-boundary pairing). Zero flashing blocks is not an
//!   error either — `extra_flashing` just stays empty and the automatic rows are unaffected.
//!
//! Not read from the drawing (state these as `edgeOverrides`/`vertexOverrides` in `fromDrawing`
//! itself — see [`DrawingRoomParams`] — rather than redrawing anything, since no drawing
//! convention is agreed for them yet): cut (non-90°) corners, the
//! through-wall choice at a re-entrant corner, per-edge panel splits. These merge onto whatever
//! the boundary/doors already produced (a stated
//! `door` on an edge overrides what auto-detection found there; edges/vertices are addressed by
//! their index in `boundary`'s own vertex order, same as a hand-written `RoomOutline`). Shared
//! walls and butt joints are the two exceptions that CAN be read straight from the drawing now,
//! via the `meta` block's own `SHAREDSIDES`/`BUTTJOINTSIDES` attributes (above) —
//! `edgeOverrides.shared`/`.buttJoint` still exist for a caller that wants to state either by
//! exact edge index instead, and still win where both are given (merged on top of whatever the
//! attribute already set).

use std::collections::BTreeMap;

use super::plan::{PlanError, compile_walls};
use super::types::{DoorSpec, EdgeOverride, ExtraFlashing, RoomExt, RoomOutline, RoomSpec, Swing, VertexOverride};
use cadcraft_doc::{Drawing, Entity, EntityKind, Handle, Space};
use cadcraft_geom::{Line, Vec2, point_in_polygon};

/// Hostile-input cap: a boundary with more vertices than this is refused (mirrors
/// `plan::MAX_POINTS`, kept independent since this module doesn't depend on `plan`'s private const).
const MAX_VERTICES: usize = 10_000;
/// Hostile-input cap: more entities than this in the boundary's own space is refused rather than
/// scanned for door candidates.
const MAX_DOOR_CANDIDATES: usize = 50_000;
/// Default auto-detected-door match tolerance, mm.
const DEFAULT_DOOR_TOL: f64 = 500.0;

/// Shop defaults for every room-level number a `meta` block can carry, used field-by-field
/// whenever `meta` is absent or a present block doesn't state that particular attribute (see this
/// module's own doc comment) — the same numbers Quick Room BOQ's own calculator starts a fresh
/// room from, so a plain dimensioned boundary with no `meta` at all still produces a sensible BOQ
/// instead of refusing.
struct DefaultMeta {
    h: f64,
    wall_th: f64,
    ceil_th: f64,
    module: f64,
    corner_leg: f64,
    min_panel_width: f64,
    max_split_pieces: u32,
}
const DEFAULT_META: DefaultMeta =
    DefaultMeta { h: 2590.0, wall_th: 120.0, ceil_th: 120.0, module: 1180.0, corner_leg: 300.0, min_panel_width: 150.0, max_split_pieces: 2 };

/// The 10 `meta` ATTRIB tags `boqpuf.inserttemplate` pre-fills (this module's own doc comment,
/// same order), each paired with the value `room_from_drawing` would use anyway if that tag were
/// simply absent — i.e. [`DEFAULT_META`]'s own shop default, formatted as the plain decimal
/// string an ATTRIB value holds. `NAME` has no shop default (it is the room's own name) and
/// `SHAREDSIDES`/`BUTTJOINTSIDES` have no default at all (a room's walls are all owned, non-butt
/// joint, unless the drafter states otherwise) — all three default to the empty string. Used by
/// `boqpuf.inserttemplate` so a newly authored meta block is never out of step with what an
/// absent block already means to this module — one source of truth for both.
pub fn default_meta_attribs() -> [(&'static str, String); 10] {
    [
        ("NAME", String::new()),
        ("H", format!("{:.0}", DEFAULT_META.h)),
        ("WALLTH", format!("{:.0}", DEFAULT_META.wall_th)),
        ("CEILTH", format!("{:.0}", DEFAULT_META.ceil_th)),
        ("MODULE", format!("{:.0}", DEFAULT_META.module)),
        ("CORNERLEG", format!("{:.0}", DEFAULT_META.corner_leg)),
        ("MINPANELWIDTH", format!("{:.0}", DEFAULT_META.min_panel_width)),
        ("MAXSPLITPIECES", DEFAULT_META.max_split_pieces.to_string()),
        ("SHAREDSIDES", String::new()),
        ("BUTTJOINTSIDES", String::new()),
    ]
}

/// The 5 required extra/typed-flashing ATTRIB tags (this module's own doc comment), each paired
/// with a shop default — used by `boqpuf.insertflashingtemplate` so a newly authored flashing
/// block starts from real shop numbers instead of blank fields. Unlike [`default_meta_attribs`],
/// these are NOT what `room_from_drawing` falls back to when a tag is absent: there is no
/// drawing-read default for extra flashing at all (every field is read verbatim, hard error if
/// numeric and malformed) — these are purely the template's own starting values, same shop
/// numbers the rest of the sheet already uses where they overlap.
///
/// - `TYPE` defaults to `rules::FLASHING_TYPES[0]` ("U Flashing"), the first/most common entry of
///   the full valid-values list documented on [`super::rules::FLASHING_TYPES`] (ported from the
///   owner's own `Palen-Suite` repo's `core/rules.ts`).
/// - `MATERIAL`/`THICKNESS` reuse [`super::rules::default_skin`] (PPGI, 0.4mm) — the same shop
///   default every other row on the sheet already falls back to, so this can't drift from it.
/// - `WIDTH` defaults to [`super::rules::DEFAULT_FLASHING_WIDTH`] (80mm, the flat-strip profile's
///   own flat face — see that constant's doc comment for the citation).
/// - `LENGTH` defaults to `0` **on purpose, not a real default**: how much flashing to buy is
///   job-specific, measured off the real drawing/run, and cannot be guessed at authoring time.
///   `room_flashing` (`flashing.rs`) already skips any `extra_flashing` row with `length <= 0.0`,
///   so a template placed and left unfilled silently contributes nothing to the printed BOQ
///   instead of printing a bogus zero-length line — but the estimator MUST still come back and
///   type the real figure in before this entry means anything.
pub fn default_flashing_attribs() -> [(&'static str, String); 5] {
    let skin = super::rules::default_skin();
    [
        ("TYPE", super::rules::FLASHING_TYPES[0].to_string()),
        ("MATERIAL", skin.material),
        ("THICKNESS", format!("{:.1}", skin.thickness)),
        ("WIDTH", format!("{:.0}", super::rules::DEFAULT_FLASHING_WIDTH)),
        ("LENGTH", "0".to_string()),
    ]
}

/// The 5 tags [`default_flashing_attribs`] documents, used to recognise a candidate flashing
/// block reference during auto-detect (every tag must be present, case-insensitive — same
/// convention as the door auto-detect's own `CLEARW` presence check).
const FLASHING_TAGS: [&str; 5] = ["TYPE", "MATERIAL", "THICKNESS", "WIDTH", "LENGTH"];

fn is_flashing_candidate(e: &Entity) -> bool {
    matches!(&e.kind, EntityKind::Insert(ins) if FLASHING_TAGS.iter().all(|t| ins.attribs.iter().any(|a| a.tag.eq_ignore_ascii_case(t))))
}

/// Shop-standard defaults for a DOOR attributed block's ATTDEF values, used only to pre-fill
/// `boqpuf.insertdoortemplate`'s block — unlike [`DEFAULT_META`], doors stay REQUIRED in
/// `room_from_drawing` (a door INSERT missing `CLEARW`/`CLEARH`/`MODULEW` is still refused, not
/// defaulted); this struct exists purely so the template and any future drawing-reader default
/// can't drift apart, matching [`default_meta_attribs`]'s own reasoning.
///
/// Every number below is the author's best engineering judgement for a typical single-leaf PUF
/// cold-room door, documented so a reviewer can challenge any one of them:
/// - `clear_w` 900mm, `clear_h` 2100mm: a common single-leaf cold-room clear opening (enough for
///   a loaded pallet trolley; a double-leaf/oversized door still needs a drafter to override it).
/// - `module_w` 1180mm: deliberately equal to [`DEFAULT_META`]'s own `module` (the standard PUF
///   wall panel width) — a door assembly conventionally occupies exactly one full wall module.
/// - `swing` "IN": a documented default, not a safety claim — many cold-room codes actually
///   prefer an outward/either-way swing for emergency egress, so this is only a starting point a
///   drafter is expected to review per job, never silently relied on.
/// - `frame` 60mm: `DoorSpec::frame` is a dimension (`Mm`), not free text, despite reading like a
///   short code name — 60mm is a typical PUF door frame section width.
/// - `chq_height`, `lift_above_floor`, `lift_above_ground` 0mm: all three are "no override" —
///   no chequered-plate kick guard, no lift above floor/ground — the simplest flush-fit default.
/// - `r#type` "Flush Door", `core` "PUF": this module's own sandwich-panel door, PUF-cored.
struct DefaultDoor {
    clear_w: f64,
    clear_h: f64,
    module_w: f64,
    r#type: &'static str,
    core: &'static str,
    swing: &'static str,
    frame: f64,
    chq_height: f64,
    lift_above_floor: f64,
    lift_above_ground: f64,
}
const DEFAULT_DOOR: DefaultDoor = DefaultDoor {
    clear_w: 900.0,
    clear_h: 2100.0,
    module_w: 1180.0,
    r#type: "Flush Door",
    core: "PUF",
    swing: "IN",
    frame: 60.0,
    chq_height: 0.0,
    lift_above_floor: 0.0,
    lift_above_ground: 0.0,
};

/// The 3 required + 11 optional DOOR ATTRIB tags (this module's own doc comment, same order),
/// each paired with its shop-default value formatted as the plain string an ATTRIB value holds.
/// `LABEL`, `HAND`, `FROMLEFT`, `FROMRIGHT` have no universal shop default (label/hand/position
/// are job- and wall-specific, not a shop standard), so they default to the empty string — a
/// drafter is expected to fill those in per door. Used by `boqpuf.insertdoortemplate` so a newly
/// authored door block is never out of step with [`DEFAULT_DOOR`] — one source of truth for both.
pub fn default_door_attribs() -> [(&'static str, String); 14] {
    [
        ("CLEARW", format!("{:.0}", DEFAULT_DOOR.clear_w)),
        ("CLEARH", format!("{:.0}", DEFAULT_DOOR.clear_h)),
        ("MODULEW", format!("{:.0}", DEFAULT_DOOR.module_w)),
        ("LABEL", String::new()),
        ("TYPE", DEFAULT_DOOR.r#type.to_string()),
        ("CORE", DEFAULT_DOOR.core.to_string()),
        ("HAND", String::new()),
        ("SWING", DEFAULT_DOOR.swing.to_string()),
        ("FROMLEFT", String::new()),
        ("FROMRIGHT", String::new()),
        ("FRAME", format!("{:.0}", DEFAULT_DOOR.frame)),
        ("CHQHEIGHT", format!("{:.0}", DEFAULT_DOOR.chq_height)),
        ("LIFTABOVEFLOOR", format!("{:.0}", DEFAULT_DOOR.lift_above_floor)),
        ("LIFTABOVEGROUND", format!("{:.0}", DEFAULT_DOOR.lift_above_ground)),
    ]
}

#[derive(Debug, thiserror::Error)]
pub enum FromDrawingError {
    #[error("no such entity {0:?}")]
    NoEntity(Handle),
    #[error("`boundary` {0:?} must be a closed LWPOLYLINE, found {1}")]
    NotClosedPolyline(Handle, &'static str),
    #[error("`boundary` {0:?} has more than {MAX_VERTICES} vertices")]
    TooManyVertices(Handle),
    #[error("{0:?} must be a block reference (INSERT), found {1}")]
    NotInsert(Handle, &'static str),
    #[error("{0:?} must be a TABLE entity, found {1}")]
    NotTable(Handle, &'static str),
    #[error("{0:?} has no `{1}` attribute")]
    MissingAttrib(Handle, &'static str),
    #[error("{handle:?}'s `{tag}` attribute {value:?} is not a valid number")]
    BadNumber { handle: Handle, tag: &'static str, value: String },
    #[error("door {0:?} is not within `doorTol` ({1}mm) of any wall edge")]
    DoorNotOnWall(Handle, f64),
    #[error("more than {MAX_DOOR_CANDIDATES} entities in the boundary's own space")]
    TooManyCandidates,
    #[error("`boundaryLines` must have at least one handle")]
    NoLineHandles,
    #[error("{0:?} must be a LINE or ARC entity, found {1}")]
    NotLine(Handle, &'static str),
    #[error("couldn't trace a closed room boundary from `boundaryLines`: {0}")]
    LineTrace(#[from] super::line_trace::LineTraceError),
    #[error("{0:?}'s `SHAREDSIDES` attribute {1:?} has an unrecognised side {2:?} (use N, S, E, W, comma or space separated)")]
    BadSharedSide(Handle, String, String),
    #[error("{0:?}'s `BUTTJOINTSIDES` attribute {1:?} has an unrecognised side {2:?} (use N, S, E, W, comma or space separated)")]
    BadButtJointSide(Handle, String, String),
    #[error(transparent)]
    Plan(#[from] PlanError),
}

type FResult<T> = std::result::Result<T, FromDrawingError>;

/// What to read from the drawing, and how.
#[derive(Clone, Debug, Default)]
pub struct DrawingRoomParams {
    /// A closed LWPOLYLINE: the room's external envelope. Ignored for geometry when
    /// `boundary_lines` is given instead -- still used in that case to find which `Space`
    /// (model/paper) auto-detected doors/flashing are searched in, so set it to one of
    /// `boundary_lines`' own handles (any of them; they're all in the same space by construction).
    pub boundary: Handle,
    /// When given, the room's boundary is reconstructed by chaining these LINE/ARC entities' own
    /// endpoints into one closed polygon (see `line_trace::polygon_from_lines`) instead of
    /// reading `boundary` as a closed polyline -- for a real customer drawing whose walls were
    /// drawn as individual, unconnected lines (this module's own doc comment documents this as
    /// the common case for a drawing opened by the owner's own client, not authored in CADCraft).
    /// Every handle must name a `Line` or an `Arc` entity; an `Arc` is tessellated into short
    /// straight chords first (see `ARC_TESSELLATION_TOL_MM`) -- a curved wall becomes a
    /// polygon-approximated run of extra boundary vertices, same as a drafter would facet it by
    /// hand for a straight-panel shop system (this is boundary tracing only: the resulting
    /// corners still build ordinary straight `WallSpec` panels, there is no curved-panel BOQ
    /// concept). The set must chain into exactly one closed loop (see
    /// [`LineTraceError`](super::line_trace::LineTraceError)) -- a selection that's missing
    /// a segment, has a stray extra one, or spans more than one room is a hard, explicit error,
    /// never a guessed/partial boundary.
    pub boundary_lines: Option<Vec<Handle>>,
    /// Endpoint-snap tolerance for `boundary_lines`, mm (default 1.0 -- a typical hand-drawn
    /// file's own rounding, not a real gap). Ignored when `boundary_lines` is `None`.
    pub line_tolerance: Option<f64>,
    /// An attributed block reference carrying the room-level numbers (required).
    pub meta: Option<Handle>,
    /// A real-world shop convention found on customer-authored drawings: an `ACAD_TABLE` entity
    /// placed beside the room's own plan view, stating its name and WALL/CEILING/FLOOR thickness
    /// in plain prose rather than an attributed block (confirmed on `HK-272-(A3-S2).dwg`'s own
    /// spec boxes — see [`spec_table_room`]'s own doc comment for the exact convention). Given
    /// explicitly, or `None` to auto-detect: every `Table` in the boundary's own space whose
    /// title row parses as a spec box is a candidate, matched to the NEAREST one (by insert-point
    /// distance to the boundary's own centroid) when more than one exists in a multi-room
    /// drawing. Each field this finds (`name`, `wall_th`, `ceil_th`, `floor_th`) fills in for
    /// [`DEFAULT_META`]'s own shop default -- an attributed `meta` block (if also present) still
    /// wins field-by-field over this, same precedence `meta` already has over the shop default.
    pub spec_table: Option<Handle>,
    /// Door block references, given explicitly; `None` auto-detects every attributed INSERT in
    /// the boundary's own space that carries a `CLEARW` attribute.
    pub doors: Option<Vec<Handle>>,
    /// Extra/typed flashing block references, given explicitly (trusted as-is, no location
    /// check — same as `meta`); `None` auto-detects every attributed INSERT carrying all 5
    /// [`FLASHING_TAGS`] whose insertion point falls inside this room's own boundary polygon.
    pub flashing: Option<Vec<Handle>>,
    /// Freestanding interior partition ("Piller Panel") block references, given explicitly;
    /// `None` auto-detects every un-attributed INSERT in the boundary's own space whose block
    /// name starts with "PARTITION" (case-insensitive, same convention as the un-attributed
    /// "DOOR <n>" pattern — see [`is_named_partition_block`]). Each instance's own drawn geometry
    /// (`cadcraft_doc::entity_bounds`) gives both numbers a 2D plan symbol CAN carry: its long
    /// axis is the partition's centreline length, its short axis is `thickness` — there is no
    /// attributed-tag convention for a partition (unlike door/meta), since the shop has never
    /// needed to state anything about one beyond where it is and how thick it is.
    pub partitions: Option<Vec<Handle>>,
    /// Match tolerance for auto-detected doors, mm (default 500).
    pub door_tol: Option<f64>,
    /// Drawing-units-to-mm multiplier (default 1 — draw in mm).
    pub scale: Option<f64>,
    /// Same syntax and effect as the `meta` block's own `SHAREDSIDES` attribute (comma/space
    /// separated N/S/E/W, case-insensitive), stated directly in the call instead of read off the
    /// drawing — e.g. a UI checkbox the estimator ticks for one job without editing the meta
    /// block itself. Merges on top of (does not replace) whatever `SHAREDSIDES` already set.
    pub shared_sides: Option<String>,
    /// Same as `shared_sides`, for `BUTTJOINTSIDES`.
    pub butt_joint_sides: Option<String>,
    /// Per-edge overrides merged onto what the boundary/doors produced, keyed by edge index
    /// (edge `i` runs `boundary`'s vertex `i` to vertex `i+1`): shared walls, butt joints,
    /// per-edge panel splits, or an explicit door that overrides auto-detection for that edge.
    pub edge_overrides: Option<BTreeMap<usize, EdgeOverride>>,
    /// Per-vertex overrides (corner on/off, through-wall choice, cut corners, custom corner leg),
    /// keyed by vertex index in `boundary`'s own order.
    pub vertex_overrides: Option<BTreeMap<usize, VertexOverride>>,
}

fn get_entity(doc: &Drawing, h: Handle) -> FResult<&Entity> {
    doc.entity(h).map(|e| &**e).ok_or(FromDrawingError::NoEntity(h))
}

fn attrib<'e>(e: &'e Entity, tag: &str) -> Option<&'e str> {
    match &e.kind {
        EntityKind::Insert(ins) => ins.attribs.iter().find(|a| a.tag.eq_ignore_ascii_case(tag)).map(|a| a.text.value.as_str()),
        _ => None,
    }
}

fn num_attrib(h: Handle, e: &Entity, tag: &'static str) -> FResult<f64> {
    let v = attrib(e, tag).ok_or(FromDrawingError::MissingAttrib(h, tag))?;
    v.trim().parse::<f64>().ok().filter(|f| f.is_finite()).ok_or_else(|| FromDrawingError::BadNumber { handle: h, tag, value: v.to_string() })
}

fn opt_num_attrib(e: &Entity, tag: &str) -> Option<f64> {
    attrib(e, tag).and_then(|v| v.trim().parse::<f64>().ok()).filter(|f| f.is_finite())
}

/// True when `block_name` names a real customer-drawing convention for an un-attributed opening
/// block (door, window or vent): "DOOR"/"WINDOW"/"VENT" (case-insensitive) possibly followed by a
/// number (e.g. "DOOR 60", confirmed on `HK-272-(A3-S2).dwg`'s own un-attributed door instances) —
/// matched by prefix, not an exact regex, since the trailing number's own meaning (that file's own
/// wall-thickness convention) isn't itself read as a `DoorSpec` field anywhere; it only has to
/// recognise the block as AN opening, everything else about it (CLEARW/CLEARH/MODULEW) is then
/// derived or defaulted separately (see `room_from_drawing`'s own door-building branch for a
/// `CLEARW`-less candidate). Window and vent openings get the exact same BOQ treatment as a door
/// (same CLEARW/CLEARH/MODULEW calculation) — the owner confirmed there is no separate shop rule
/// for them, only the printed label differs, which already falls back to the block's own name
/// ("WINDOW 60"/"VENT 60") when there's no `LABEL` attribute to read.
fn is_named_opening_block(block_name: &str) -> bool {
    let n = block_name.trim().to_ascii_uppercase();
    n.starts_with("DOOR") || n.starts_with("WINDOW") || n.starts_with("VENT")
}

/// True when `block_name` names the real, shop-confirmed un-attributed convention for a
/// freestanding interior partition ("Piller Panel"): "PARTITION" (case-insensitive), possibly
/// followed by a number — same prefix-matching shape as [`is_named_opening_block`]'s "DOOR <n>".
fn is_named_partition_block(block_name: &str) -> bool {
    block_name.trim().to_ascii_uppercase().starts_with("PARTITION")
}

/// Classifies edge `i` (running `points[i]` to `points[(i+1) % n]`) by which cardinal direction
/// its own outward normal points closest to: the vector from the polygon's own centroid to the
/// edge's midpoint, which points roughly outward for either winding direction, so this doesn't
/// need `points`' own vertex order/winding to agree with any particular convention. `N`/`S` match
/// a mostly-horizontal edge (its outward vector is mostly in Y); `E`/`W` a mostly-vertical one.
fn edge_cardinal(points: &[(f64, f64)], i: usize) -> char {
    let n = points.len().max(1);
    let (ax, ay) = points[i];
    let (bx, by) = points[(i + 1) % n];
    let (mx, my) = ((ax + bx) / 2.0, (ay + by) / 2.0);
    let (cx, cy) = points.iter().fold((0.0, 0.0), |(sx, sy), &(x, y)| (sx + x, sy + y));
    let (cx, cy) = (cx / n as f64, cy / n as f64);
    let (dx, dy) = (mx - cx, my - cy);
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 { 'E' } else { 'W' }
    } else if dy >= 0.0 {
        'N'
    } else {
        'S'
    }
}

/// Parses a `SHAREDSIDES` attribute value (e.g. `"E, N"`) into the set of edge indices it marks
/// shared, by matching each requested letter against every edge's own [`edge_cardinal`]. A letter
/// outside N/S/E/W is a hard [`FromDrawingError::BadSharedSide`] — never silently ignored, since a
/// typo here would otherwise silently leave a shared wall double-counted in the real BOQ.
fn shared_side_edges(meta_h: Handle, raw: &str, points: &[(f64, f64)]) -> FResult<Vec<usize>> {
    let n = points.len();
    let mut out = Vec::new();
    for tok in raw.split([',', ' ', ';']).map(str::trim).filter(|t| !t.is_empty()) {
        let side = tok.to_ascii_uppercase();
        if !matches!(side.as_str(), "N" | "S" | "E" | "W") {
            return Err(FromDrawingError::BadSharedSide(meta_h, raw.to_string(), tok.to_string()));
        }
        let want = side.chars().next().unwrap_or('N');
        for i in 0..n {
            if edge_cardinal(points, i) == want {
                out.push(i);
            }
        }
    }
    Ok(out)
}

/// Same shape as [`shared_side_edges`], for the `BUTTJOINTSIDES` `meta` attribute: marks every
/// matching edge's whole wall as a butt joint (wider outer blank, narrower inner — see
/// [`EdgeOverride::butt_joint`]) straight from the drawing, same reasoning as `SHAREDSIDES`.
fn butt_joint_side_edges(meta_h: Handle, raw: &str, points: &[(f64, f64)]) -> FResult<Vec<usize>> {
    let n = points.len();
    let mut out = Vec::new();
    for tok in raw.split([',', ' ', ';']).map(str::trim).filter(|t| !t.is_empty()) {
        let side = tok.to_ascii_uppercase();
        if !matches!(side.as_str(), "N" | "S" | "E" | "W") {
            return Err(FromDrawingError::BadButtJointSide(meta_h, raw.to_string(), tok.to_string()));
        }
        let want = side.chars().next().unwrap_or('N');
        for i in 0..n {
            if edge_cardinal(points, i) == want {
                out.push(i);
            }
        }
    }
    Ok(out)
}

/// Parses one spec-table title cell of the shop's own real convention, e.g.
/// `"FREEZER ROOM :- 3592 X 9267 X 2840 MM (EXT)"` (confirmed on `HK-272-(A3-S2).dwg`'s own real
/// `ACAD_TABLE` spec boxes — see [`spec_table_room`]'s own doc comment) -- `plain` must already be
/// stripped of MTEXT inline formatting codes (`cadcraft_fonts::plain_mtext`). Returns
/// `(name, w, l, h)` in mm. Deliberately tolerant of the exact separator spelling (`":-"` or just
/// `":"`) and the "X"/"x" dimension separator, but returns `None` (never guesses) the moment the
/// shape doesn't match — a title this doesn't recognise is simply not used as a spec source,
/// falling through to the next default layer same as a `meta` block missing that attribute.
fn parse_spec_title(plain: &str) -> Option<(String, f64, f64, f64)> {
    let (name, rest) = match plain.split_once(":-") {
        Some((n, r)) => (n, r),
        None => plain.split_once(':')?,
    };
    let upper = rest.to_ascii_uppercase();
    let mm_at = upper.find("MM")?;
    let dims = &rest[..mm_at];
    let nums: Vec<f64> = dims.split(['x', 'X']).map(str::trim).filter(|t| !t.is_empty()).filter_map(|t| t.parse::<f64>().ok()).collect();
    let [w, l, h] = nums.as_slice() else { return None };
    if !(w.is_finite() && l.is_finite() && h.is_finite()) {
        return None;
    }
    Some((name.trim().to_string(), *w, *l, *h))
}

/// Parses a thickness cell of the same real convention, e.g. `"120 MM THICK  PP/PP."` or a
/// glued `"60MM THICK PP/PP."` (both forms seen in the same real file) -- the first numeric token
/// immediately followed by (or fused with) `"MM"`, case-insensitive. `None` (not a hard error) the
/// moment the cell doesn't contain a recognisable number — an unrelated/blank cell (e.g. this
/// file's own blank FLOOR row) is simply not used, never misparsed into a bogus thickness.
fn parse_thickness_mm(plain: &str) -> Option<f64> {
    let tokens: Vec<&str> = plain.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        let lower = tok.to_ascii_lowercase();
        if let Some(num) = lower.strip_suffix("mm")
            && let Ok(v) = num.parse::<f64>()
            && v.is_finite()
        {
            return Some(v);
        }
        if let Ok(v) = tok.parse::<f64>()
            && v.is_finite()
            && tokens.get(i + 1).is_some_and(|next| next.to_ascii_lowercase().starts_with("mm"))
        {
            return Some(v);
        }
    }
    None
}

/// One room's worth of numbers read from the shop's own real spec-table convention (see
/// [`spec_table_room`]'s own doc comment) -- every field optional, since a row this doesn't
/// recognise (missing, blank, or a shape `parse_thickness_mm`/`parse_spec_title` doesn't match)
/// just leaves that one field `None`, falling through to whatever layer `room_from_drawing`
/// already uses below it (an attributed `meta` block, then [`DEFAULT_META`]'s shop default).
#[derive(Default)]
struct SpecTableRoom {
    name: Option<String>,
    wall_th: Option<f64>,
    ceil_th: Option<f64>,
    floor_th: Option<f64>,
}

/// Reads `t`'s own cells per the shop's real spec-table convention (confirmed on
/// `HK-272-(A3-S2).dwg`'s own `ACAD_TABLE` entities, one per room, placed beside that room's own
/// plan view — no CADCraft/attributed-block authoring at all, this is the customer's OWN real
/// drafting convention, not something CADCraft introduced):
/// - Row 0, column 0: the room's own title, `"<NAME> :- W X L X H MM (EXT)"` ([`parse_spec_title`]).
/// - A later row whose column 0 (case-insensitive, trimmed) reads `"WALL"`/`"CEILING"`/`"FLOOR"`:
///   column 1 is that surface's thickness, `"<N> MM THICK ..."` ([`parse_thickness_mm`]).
/// - Every other row (a `"DOOR"` row's own free-text clear-opening description, a revision block,
///   …) is ignored — this convention has no further structured fields this reader understands yet.
fn spec_table_room(t: &cadcraft_doc::Table) -> SpecTableRoom {
    let mut out = SpecTableRoom::default();
    let Some(title_row) = t.cells.first() else { return out };
    if let Some(title_cell) = title_row.first() {
        let plain = cadcraft_fonts::plain_mtext(&title_cell.text);
        if let Some((name, w, l, h)) = parse_spec_title(&plain) {
            // The spec box states external W x L x H; only the name is used here (the room's real
            // plan extents are already read from its own boundary geometry, never overridden by a
            // label that could drift out of sync with the actual drawing) -- `w`/`l`/`h` are kept
            // in this match arm (not `_`) purely to document what the 3 numbers mean, deliberately
            // unused for now.
            let _ = (w, l, h);
            out.name = Some(name);
        }
    }
    for row in t.cells.iter() {
        let Some(label_cell) = row.first() else { continue };
        let label = cadcraft_fonts::plain_mtext(&label_cell.text).trim().to_ascii_uppercase();
        let Some(value_cell) = row.get(1) else { continue };
        let value = cadcraft_fonts::plain_mtext(&value_cell.text);
        match label.as_str() {
            "WALL" => out.wall_th = parse_thickness_mm(&value),
            "CEILING" => out.ceil_th = parse_thickness_mm(&value),
            "FLOOR" => out.floor_th = parse_thickness_mm(&value),
            _ => {}
        }
    }
    out
}

fn boundary_points(doc: &Drawing, h: Handle, scale: f64) -> FResult<Vec<(f64, f64)>> {
    let e = get_entity(doc, h)?;
    match &e.kind {
        EntityKind::LwPolyline(pl) if pl.closed => {
            if pl.vertices.len() > MAX_VERTICES {
                return Err(FromDrawingError::TooManyVertices(h));
            }
            Ok(pl.vertices.iter().map(|v| (v.p.x * scale, v.p.y * scale)).collect())
        }
        EntityKind::LwPolyline(_) => Err(FromDrawingError::NotClosedPolyline(h, "an open LWPOLYLINE")),
        other => Err(FromDrawingError::NotClosedPolyline(h, other.type_name())),
    }
}

/// Default endpoint-snap tolerance for [`DrawingRoomParams::boundary_lines`], mm -- a typical
/// hand-drawn file's own rounding, not a real gap a drafter meant to leave.
const DEFAULT_LINE_TOLERANCE: f64 = 1.0;

/// Max chord deviation, mm, when tessellating an ARC boundary segment into straight chords (see
/// `DrawingRoomParams::boundary_lines`'s own doc comment) -- generous on purpose: this is a
/// straight-panel shop BOQ, not a CAD drafting render, so the facet only needs to be close enough
/// to build a plausible, reviewable set of corner panels, not pixel-accurate to the real curve.
const ARC_TESSELLATION_TOL_MM: f64 = 25.0;

/// Reads each of `handles` as a `Line` or `Arc` entity and chains them into one closed boundary
/// polygon (`line_trace::polygon_from_lines`) -- the `boundary_lines` counterpart to
/// [`boundary_points`]. An `Arc` is tessellated into short straight chords first (within
/// [`ARC_TESSELLATION_TOL_MM`] of the real curve, in real-world mm) -- each chord becomes its own
/// segment, so the traced polygon ends up with extra vertices along the curve's own sweep, same
/// as a drafter facetting a curved wall by hand for a straight-panel shop system.
fn boundary_points_from_lines(doc: &Drawing, handles: &[Handle], scale: f64, tolerance: Option<f64>) -> FResult<Vec<(f64, f64)>> {
    if handles.is_empty() {
        return Err(FromDrawingError::NoLineHandles);
    }
    let mut segments = Vec::with_capacity(handles.len());
    for &h in handles {
        let e = get_entity(doc, h)?;
        match &e.kind {
            EntityKind::Line(l) => segments.push(((l.a.x * scale, l.a.y * scale), (l.b.x * scale, l.b.y * scale))),
            EntityKind::Arc(a) => {
                // Tessellate in the drawing's own raw units (tolerance divided by `scale`, since
                // the chord error is measured post-scale) so the resulting real-world chord
                // deviation stays within ARC_TESSELLATION_TOL_MM regardless of `scale`.
                let raw_tol = if scale.is_finite() && scale > 0.0 { ARC_TESSELLATION_TOL_MM / scale } else { ARC_TESSELLATION_TOL_MM };
                let arc = cadcraft_geom::Arc::new(Vec2::new(a.center.x, a.center.y), a.radius, a.start, a.end);
                let mut pts = Vec::new();
                arc.tessellate(raw_tol, &mut pts);
                for w in pts.windows(2) {
                    segments.push(((w[0].x * scale, w[0].y * scale), (w[1].x * scale, w[1].y * scale)));
                }
            }
            other => return Err(FromDrawingError::NotLine(h, other.type_name())),
        }
    }
    let tol = tolerance.filter(|t| t.is_finite() && *t >= 0.0).unwrap_or(DEFAULT_LINE_TOLERANCE);
    Ok(super::line_trace::polygon_from_lines(&segments, tol)?)
}

/// Build a [`RoomSpec`] from the drawing per `p`. The result still needs `compile_walls` done (it
/// already is: `outline` and `walls` are both populated), so it can go straight into a `BOQPUF`
/// job/room.
pub fn room_from_drawing(doc: &Drawing, p: &DrawingRoomParams) -> FResult<RoomSpec> {
    let scale = p.scale.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
    let points = match &p.boundary_lines {
        Some(handles) => boundary_points_from_lines(doc, handles, scale, p.line_tolerance)?,
        None => boundary_points(doc, p.boundary, scale)?,
    };

    let (min_x, max_x) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), pt| (mn.min(pt.0), mx.max(pt.0)));
    let (min_y, max_y) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), pt| (mn.min(pt.1), mx.max(pt.1)));
    let (w, l) = (max_x - min_x, max_y - min_y);

    // `meta` is optional (see this module's own doc comment): with none given, or a given block
    // missing a particular attribute, each room-level number falls back to `DEFAULT_META`'s own
    // shop default rather than refusing outright -- only a present-but-malformed (non-numeric)
    // attribute is still a hard error, since that is a real drafting mistake, not an absence.
    let meta_e = match p.meta {
        Some(meta_h) => {
            let e = get_entity(doc, meta_h)?;
            if !matches!(e.kind, EntityKind::Insert(_)) {
                return Err(FromDrawingError::NotInsert(meta_h, e.kind.type_name()));
            }
            Some((meta_h, e))
        }
        None => None,
    };
    let num_or_default = |tag: &'static str, default: f64| -> FResult<f64> {
        let Some((h, e)) = meta_e else { return Ok(default) };
        match attrib(e, tag) {
            None => Ok(default),
            Some(v) => v.trim().parse::<f64>().ok().filter(|f| f.is_finite()).ok_or_else(|| FromDrawingError::BadNumber {
                handle: h,
                tag,
                value: v.to_string(),
            }),
        }
    };
    // `spec_table` is the shop's own real alternative to an attributed `meta` block (see
    // `DrawingRoomParams::spec_table`'s own doc comment) -- resolved BEFORE `name`/`wall_th`/
    // `ceil_th`/`floor_th` below so each of those can use it as the fallback layer between an
    // explicit `meta` attribute and DEFAULT_META's own shop default.
    let spec: SpecTableRoom = match &p.spec_table {
        Some(h) => {
            let e = get_entity(doc, *h)?;
            match &e.kind {
                EntityKind::Table(t) => spec_table_room(t),
                other => return Err(FromDrawingError::NotTable(*h, other.type_name())),
            }
        }
        None => {
            let space = doc.space_of(p.boundary).unwrap_or(Space::Model);
            let store = doc.space(&space).ok_or(FromDrawingError::NoEntity(p.boundary))?;
            if store.len() > MAX_DOOR_CANDIDATES {
                return Err(FromDrawingError::TooManyCandidates);
            }
            let n = points.len().max(1) as f64;
            let (sx, sy) = points.iter().fold((0.0, 0.0), |(ax, ay), &(x, y)| (ax + x, ay + y));
            let centroid = (sx / n, sy / n);
            let mut best: Option<(f64, &cadcraft_doc::Table)> = None;
            for e in store.iter() {
                let EntityKind::Table(t) = &e.kind else { continue };
                let title_plain = t.cells.first().and_then(|r| r.first()).map(|c| cadcraft_fonts::plain_mtext(&c.text)).unwrap_or_default();
                if parse_spec_title(&title_plain).is_none() {
                    continue;
                }
                let dx = t.insert.x * scale - centroid.0;
                let dy = t.insert.y * scale - centroid.1;
                let d2 = dx * dx + dy * dy;
                let better = match &best {
                    None => true,
                    Some((bd, _)) => d2 < *bd,
                };
                if better {
                    best = Some((d2, t));
                }
            }
            best.map(|(_, t)| spec_table_room(t)).unwrap_or_default()
        }
    };

    let name = meta_e.and_then(|(_, e)| attrib(e, "NAME")).map(str::to_string).unwrap_or_else(|| spec.name.clone().unwrap_or_default());
    let h_room = num_or_default("H", DEFAULT_META.h)?;
    let wall_th = num_or_default("WALLTH", spec.wall_th.unwrap_or(DEFAULT_META.wall_th))?;
    let ceil_th = num_or_default("CEILTH", spec.ceil_th.unwrap_or(DEFAULT_META.ceil_th))?;
    let module = num_or_default("MODULE", DEFAULT_META.module)?;
    let corner_leg = num_or_default("CORNERLEG", DEFAULT_META.corner_leg)?;
    let min_panel_width = num_or_default("MINPANELWIDTH", DEFAULT_META.min_panel_width)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let max_split_pieces = num_or_default("MAXSPLITPIECES", f64::from(DEFAULT_META.max_split_pieces))?.max(1.0) as u32;
    let balance_pieces = meta_e.and_then(|(_, e)| opt_num_attrib(e, "BALANCEPIECES")).map(|v| v as u32);
    let l_cut = meta_e.and_then(|(_, e)| attrib(e, "LCUT")).map(|v| v.eq_ignore_ascii_case("true"));
    let boq_group = meta_e.and_then(|(_, e)| attrib(e, "BOQGROUP")).map(str::to_string);
    let floor_th = meta_e.and_then(|(_, e)| opt_num_attrib(e, "FLOORTH")).unwrap_or_else(|| spec.floor_th.unwrap_or(0.0));
    let floor_desc = meta_e.and_then(|(_, e)| attrib(e, "FLOORDESC")).unwrap_or_default().to_string();

    let n = points.len();
    let edge_lines: Vec<Line> =
        (0..n).map(|i| Line::new(Vec2::new(points[i].0, points[i].1), Vec2::new(points[(i + 1) % n].0, points[(i + 1) % n].1))).collect();

    let door_tol = p.door_tol.filter(|t| t.is_finite() && *t > 0.0).unwrap_or(DEFAULT_DOOR_TOL);
    let candidates: Vec<Handle> = match &p.doors {
        Some(hs) => hs.clone(),
        None => {
            let space = doc.space_of(p.boundary).unwrap_or(Space::Model);
            let store = doc.space(&space).ok_or(FromDrawingError::NoEntity(p.boundary))?;
            if store.len() > MAX_DOOR_CANDIDATES {
                return Err(FromDrawingError::TooManyCandidates);
            }
            store
                .iter()
                .filter(|e| matches!(&e.kind, EntityKind::Insert(ins) if ins.attribs.iter().any(|a| a.tag.eq_ignore_ascii_case("CLEARW")) || is_named_opening_block(&ins.block)))
                .map(|e| e.handle)
                .collect()
        }
    };

    let auto_detecting_doors = p.doors.is_none();
    let mut edges: BTreeMap<usize, EdgeOverride> = BTreeMap::new();
    for dh in candidates {
        let de = get_entity(doc, dh)?;
        let ins = match &de.kind {
            EntityKind::Insert(ins) => ins,
            other => return Err(FromDrawingError::NotInsert(dh, other.type_name())),
        };
        let pt = Vec2::new(ins.insert.x * scale, ins.insert.y * scale);

        let (mut best_i, mut best_d) = (0usize, f64::INFINITY);
        for (i, edge) in edge_lines.iter().enumerate() {
            let d = edge.dist(pt);
            if d < best_d {
                best_d = d;
                best_i = i;
            }
        }
        if !best_d.is_finite() || best_d > door_tol {
            // Auto-detect scans every door-shaped INSERT in the whole drawing `Space`, not just
            // this room's own selection -- a real multi-room job (several rooms' worth of doors
            // all sharing one model space, exactly a real customer file's own shape) routinely
            // has candidates that genuinely belong to a DIFFERENT room, not a drafting mistake.
            // Skip those rather than failing this room's whole build over a sibling room's own
            // door. An EXPLICIT `doors` list is a different contract: the caller named this
            // handle on purpose, so a mismatch there really is worth a hard, specific error.
            if auto_detecting_doors {
                continue;
            }
            return Err(FromDrawingError::DoorNotOnWall(dh, door_tol));
        }

        let (clear_w, clear_h, module_w, label) = if attrib(de, "CLEARW").is_some() {
            (
                num_attrib(dh, de, "CLEARW")?,
                num_attrib(dh, de, "CLEARH")?,
                num_attrib(dh, de, "MODULEW")?,
                attrib(de, "LABEL").map(str::to_string).unwrap_or_else(|| ins.block.clone()),
            )
        } else {
            // No CLEARW attribute at all, but the block's own NAME matches the "DOOR <n>"/
            // "WINDOW <n>"/"VENT <n>" shape (is_named_opening_block already filtered on this to
            // get here) -- a real customer file
            // very often draws a door as a plain, un-attributed block like this (confirmed on
            // `HK-272-(A3-S2).dwg`'s "DOOR 60" instances). CLEARW is the one real number a 2D plan
            // symbol CAN give us: the block's own drawn width (via `entity_bounds`, the same
            // bbox logic extents/zoom/selection already use, so it already handles rotation/scale
            // correctly). CLEARH is a true 3D door-height concept with no 2D-plan equivalent at
            // all, so it can only ever be a shop default here, same as MODULEW -- never guessed.
            let bounds = cadcraft_doc::entity_bounds(doc, de, 0);
            let w = bounds.width().max(bounds.height());
            let clear_w = if w.is_finite() && w > 0.0 { w } else { DEFAULT_DOOR.clear_w };
            (clear_w, DEFAULT_DOOR.clear_h, DEFAULT_DOOR.module_w, ins.block.clone())
        };
        let hand = attrib(de, "HAND").map(str::to_string);
        let swing = attrib(de, "SWING").and_then(|v| match v.to_ascii_uppercase().as_str() {
            "IN" => Some(Swing::In),
            "OUT" => Some(Swing::Out),
            _ => None,
        });
        let edge = &edge_lines[best_i];
        let from_left = opt_num_attrib(de, "FROMLEFT").or_else(|| Some((edge.param_of(pt).clamp(0.0, 1.0) * edge.len()).round()));

        let door = DoorSpec {
            label,
            r#type: attrib(de, "TYPE").map(str::to_string),
            core: attrib(de, "CORE").map(str::to_string),
            hand,
            swing,
            skin: None,
            clear_w,
            clear_h,
            module_w,
            from_left,
            from_right: opt_num_attrib(de, "FROMRIGHT"),
            frame: opt_num_attrib(de, "FRAME"),
            chq_height: opt_num_attrib(de, "CHQHEIGHT"),
            lift_above_floor: opt_num_attrib(de, "LIFTABOVEFLOOR"),
            lift_above_ground: opt_num_attrib(de, "LIFTABOVEGROUND"),
            standalone: false,
        };
        edges.entry(best_i).or_default().door = Some(door);
    }

    // Edge/vertex overrides merge field-by-field onto what the boundary/doors already produced
    // (a stated flag only ever turns on; a stated `door` replaces what auto-detection found for
    // that edge; everything else not given is left as the auto-detected/default value).
    if let Some((meta_h, e)) = meta_e
        && let Some(raw) = attrib(e, "SHAREDSIDES")
        && !raw.trim().is_empty()
    {
        for i in shared_side_edges(meta_h, raw, &points)? {
            edges.entry(i).or_default().shared = true;
        }
    }
    if let Some(raw) = &p.shared_sides
        && !raw.trim().is_empty()
    {
        for i in shared_side_edges(p.boundary, raw, &points)? {
            edges.entry(i).or_default().shared = true;
        }
    }
    if let Some((meta_h, e)) = meta_e
        && let Some(raw) = attrib(e, "BUTTJOINTSIDES")
        && !raw.trim().is_empty()
    {
        for i in butt_joint_side_edges(meta_h, raw, &points)? {
            edges.entry(i).or_default().butt_joint = true;
        }
    }
    if let Some(raw) = &p.butt_joint_sides
        && !raw.trim().is_empty()
    {
        for i in butt_joint_side_edges(p.boundary, raw, &points)? {
            edges.entry(i).or_default().butt_joint = true;
        }
    }
    if let Some(overrides) = &p.edge_overrides {
        for (&i, ov) in overrides {
            let entry = edges.entry(i).or_default();
            if ov.id.is_some() {
                entry.id = ov.id.clone();
            }
            entry.shared |= ov.shared;
            if ov.door.is_some() {
                entry.door = ov.door.clone();
            }
            if ov.skin.is_some() {
                entry.skin = ov.skin.clone();
            }
            entry.butt_joint |= ov.butt_joint;
            if ov.equal_pieces.is_some() {
                entry.equal_pieces = ov.equal_pieces;
            }
            if ov.panels.is_some() {
                entry.panels = ov.panels.clone();
            }
        }
    }
    let vertices = p.vertex_overrides.clone().unwrap_or_default();

    // Extra/typed flashing: given explicitly (trusted as-is) or auto-detected by tag presence +
    // containment inside this room's own boundary polygon (see this module's own doc comment).
    // Computed before `points` is moved into `outline` below.
    let poly: Vec<Vec2> = points.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    let flashing_handles: Vec<Handle> = match &p.flashing {
        Some(hs) => hs.clone(),
        None => {
            let space = doc.space_of(p.boundary).unwrap_or(Space::Model);
            let store = doc.space(&space).ok_or(FromDrawingError::NoEntity(p.boundary))?;
            if store.len() > MAX_DOOR_CANDIDATES {
                return Err(FromDrawingError::TooManyCandidates);
            }
            store
                .iter()
                .filter(|e| is_flashing_candidate(e))
                .filter(|e| match &e.kind {
                    EntityKind::Insert(ins) => point_in_polygon(&poly, Vec2::new(ins.insert.x * scale, ins.insert.y * scale)),
                    _ => false,
                })
                .map(|e| e.handle)
                .collect()
        }
    };
    let mut extra_flashing: Vec<ExtraFlashing> = Vec::with_capacity(flashing_handles.len());
    for fh in flashing_handles {
        let fe = get_entity(doc, fh)?;
        if !matches!(fe.kind, EntityKind::Insert(_)) {
            return Err(FromDrawingError::NotInsert(fh, fe.kind.type_name()));
        }
        let r_type = attrib(fe, "TYPE").ok_or(FromDrawingError::MissingAttrib(fh, "TYPE"))?.to_string();
        let material = attrib(fe, "MATERIAL").ok_or(FromDrawingError::MissingAttrib(fh, "MATERIAL"))?.to_string();
        let thickness = num_attrib(fh, fe, "THICKNESS")?;
        let width = num_attrib(fh, fe, "WIDTH")?;
        let length = num_attrib(fh, fe, "LENGTH")?;
        extra_flashing.push(ExtraFlashing { r#type: r_type, material, thickness, width, length });
    }

    // Freestanding interior partitions ("Piller Panel"): given explicitly (trusted as-is, same
    // as `doors`/`flashing` when a caller names a handle on purpose) or auto-detected by block
    // name (see this module's own doc comment and `is_named_partition_block`). Unlike doors,
    // a partition isn't matched to a wall edge at all -- it's a standalone entry in the room's
    // own `partitions` list, so there is no proximity/containment check here.
    let partition_handles: Vec<Handle> = match &p.partitions {
        Some(hs) => hs.clone(),
        None => {
            let space = doc.space_of(p.boundary).unwrap_or(Space::Model);
            let store = doc.space(&space).ok_or(FromDrawingError::NoEntity(p.boundary))?;
            if store.len() > MAX_DOOR_CANDIDATES {
                return Err(FromDrawingError::TooManyCandidates);
            }
            store.iter().filter(|e| matches!(&e.kind, EntityKind::Insert(ins) if is_named_partition_block(&ins.block))).map(|e| e.handle).collect()
        }
    };
    let mut partitions: Vec<super::types::Partition> = Vec::with_capacity(partition_handles.len());
    for ph in partition_handles {
        let pe = get_entity(doc, ph)?;
        let block_name = match &pe.kind {
            EntityKind::Insert(ins) => ins.block.clone(),
            other => return Err(FromDrawingError::NotInsert(ph, other.type_name())),
        };
        // A partition block's own drawn geometry is the one real shape a 2D plan symbol can
        // give us (same reasoning as an un-attributed DOOR block's CLEARW, above): its bounding
        // box's long axis is the partition's centreline run, its short axis is `thickness`. This
        // only gives a correct reading for an axis-aligned (0/90/180/270°) instance -- a real
        // PUF straight-panel partition drawn as a thin rectangle on a rectangular room plan is
        // always one of these, so this is not a meaningful limitation in practice; an instance
        // rotated to some other angle still produces *a* straight segment (never a panic), just
        // not necessarily the one the drafter intended -- review the resulting BOQ in that case.
        let bounds = cadcraft_doc::entity_bounds(doc, pe, 0);
        let (w, h) = (bounds.width() * scale, bounds.height() * scale);
        if !(w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
            continue; // degenerate/zero-size geometry -- nothing real to build a wall from
        }
        let (cx, cy) = ((bounds.min.x + bounds.max.x) * 0.5 * scale, (bounds.min.y + bounds.max.y) * 0.5 * scale);
        let (p1, p2, thickness) = if w >= h { ((cx - w / 2.0, cy), (cx + w / 2.0, cy), h) } else { ((cx, cy - h / 2.0), (cx, cy + h / 2.0), w) };
        partitions.push(super::types::Partition { id: Some(block_name), points: vec![p1, p2], thickness, skin: None });
    }

    let outline = RoomOutline { points, edges, vertices };
    let walls = compile_walls(&outline)?;

    Ok(RoomSpec {
        name,
        ext: RoomExt { w, l, h: h_room },
        wall_th,
        ceil_th,
        module,
        corner_leg,
        min_panel_width,
        max_split_pieces,
        balance_pieces,
        l_cut,
        boq_group,
        floor: super::types::FloorSpec { th: floor_th, desc: floor_desc, ..Default::default() },
        outline: Some(outline),
        walls,
        partitions,
        extra_flashing,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_doc::{Attrib, Insert, LwPolyline, Text};
    use cadcraft_geom::{PolyVertex, Vec3};

    fn attrib(tag: &str, value: &str) -> Attrib {
        Attrib {
            tag: tag.into(),
            text: Text { insert: Vec3::ZERO, align_pt: None, height: 2.5, value: value.into(), ..zero_text() },
            invisible: false,
            constant: false,
            prompt: String::new(),
            props: Default::default(),
            multiline: None,
            modes: Default::default(),
        }
    }
    fn zero_text() -> Text {
        Text {
            insert: Vec3::ZERO,
            align_pt: None,
            height: 2.5,
            value: String::new(),
            rotation: 0.0,
            width_factor: 1.0,
            oblique: 0.0,
            style: "Standard".into(),
            halign: Default::default(),
            valign: Default::default(),
        }
    }

    /// A plain 3050x4575 rectangle, a meta block with the HI-15191 freezer room's own numbers,
    /// and one door insert sitting on the north wall (edge 0, from (0,0) to (3050,0)).
    fn fixture() -> (Drawing, Handle, Handle, Handle) {
        let mut doc = Drawing::default();
        let outline = Entity::new(
            doc.new_handle(),
            EntityKind::LwPolyline(LwPolyline {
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
            }),
        );
        let boundary_h = outline.handle;
        doc.model.push(outline);

        let meta = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1500.0, 2000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    attrib("NAME", "Freezer Room"),
                    attrib("H", "2590"),
                    attrib("WALLTH", "120"),
                    attrib("CEILTH", "120"),
                    attrib("MODULE", "1180"),
                    attrib("CORNERLEG", "300"),
                    attrib("MINPANELWIDTH", "150"),
                    attrib("MAXSPLITPIECES", "2"),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }),
        );
        let meta_h = meta.handle;
        doc.model.push(meta);

        let door = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "PUF_DOOR".into(),
                insert: Vec3::new(2600.0, 0.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![attrib("LABEL", "Flush Door (LHS) PP"), attrib("CLEARW", "860"), attrib("CLEARH", "1980"), attrib("MODULEW", "1180")],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }),
        );
        let door_h = door.handle;
        doc.model.push(door);

        (doc, boundary_h, meta_h, door_h)
    }

    #[test]
    fn reads_outline_meta_and_auto_detected_door() {
        let (doc, boundary, meta, _door) = fixture();
        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        assert_eq!(room.name, "Freezer Room");
        assert_eq!(room.ext.w, 3050.0);
        assert_eq!(room.ext.l, 4575.0);
        assert_eq!(room.ext.h, 2590.0);
        assert_eq!(room.wall_th, 120.0);
        assert_eq!(room.walls.len(), 4);
        let north = room.outline.as_ref().unwrap().edges.get(&0).expect("door edge recorded");
        let door = north.door.as_ref().expect("door read");
        assert_eq!(door.clear_w, 860.0);
        assert_eq!(door.from_left, Some(2600.0));
    }

    /// Real customer-drawing shape confirmed on `HK-272-(A3-S2).dwg`: a door drawn as a plain
    /// INSERT with NO attributes at all, block named "DOOR 60" (the shop's own naming, not a
    /// CADCraft convention). Auto-detect must still find it (by block name, not CLEARW presence),
    /// deriving CLEARW from the block's own drawn geometry and falling back to the shop default
    /// for CLEARH/MODULEW (a 2D plan can't carry a door's real height at all).
    #[test]
    fn an_unattributed_door_named_block_is_still_auto_detected() {
        let (mut doc, boundary, meta, _door) = fixture();

        // A 900mm-wide door leaf line is the block's only geometry -- entity_bounds reads this.
        let mut block = cadcraft_doc::Block::new("DOOR 60");
        let mut store = cadcraft_doc::EntityStore::new();
        store
            .push(Entity::new(doc.new_handle(), EntityKind::Line(cadcraft_doc::Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(900.0, 0.0, 0.0) })));
        block.entities = store;
        doc.blocks.insert("DOOR 60".to_string(), std::sync::Arc::new(block));

        let named_door = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "DOOR 60".into(),
                insert: Vec3::new(3050.0, 2000.0, 0.0), // on the east wall (edge 1) -- distinct from `fixture`'s own north-wall door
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
        doc.model.push(named_door);

        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("an un-attributed DOOR-named block is still a valid door");
        let edges = &room.outline.as_ref().unwrap().edges;
        let door = edges.get(&1).and_then(|e| e.door.as_ref()).expect("the east wall carries the un-attributed door");
        assert_eq!(door.clear_w, 900.0, "CLEARW comes from the block's own drawn width");
        assert_eq!(door.module_w, DEFAULT_DOOR.module_w, "no MODULEW attribute -- falls back to the shop default");
        assert_eq!(door.label, "DOOR 60", "label falls back to the block's own name");
    }

    #[test]
    fn explicit_door_list_is_honored_over_auto_detect() {
        let (doc, boundary, meta, door) = fixture();
        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: Some(vec![door]), door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        assert!(room.outline.unwrap().edges.get(&0).unwrap().door.is_some());
    }

    /// Window/vent openings get the exact same BOQ treatment as a door (owner-confirmed): same
    /// un-attributed-named-block auto-detect, same CLEARW-from-geometry/CLEARH-CDEFAULT fallback,
    /// only the printed label differs (falls back to the block's own name, same as DOOR).
    #[test]
    fn an_unattributed_window_named_block_is_auto_detected_like_a_door() {
        let (mut doc, boundary, meta, _door) = fixture();

        let mut block = cadcraft_doc::Block::new("WINDOW 60");
        let mut store = cadcraft_doc::EntityStore::new();
        store
            .push(Entity::new(doc.new_handle(), EntityKind::Line(cadcraft_doc::Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(600.0, 0.0, 0.0) })));
        block.entities = store;
        doc.blocks.insert("WINDOW 60".to_string(), std::sync::Arc::new(block));

        let named_window = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "WINDOW 60".into(),
                insert: Vec3::new(3050.0, 2000.0, 0.0), // east wall, edge 1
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
        doc.model.push(named_window);

        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("an un-attributed WINDOW-named block is auto-detected");
        let edges = &room.outline.as_ref().unwrap().edges;
        let opening = edges.get(&1).and_then(|e| e.door.as_ref()).expect("the east wall carries the un-attributed window");
        assert_eq!(opening.clear_w, 600.0, "CLEARW comes from the block's own drawn width");
        assert_eq!(opening.module_w, DEFAULT_DOOR.module_w, "no MODULEW attribute -- falls back to the shop default");
        assert_eq!(opening.label, "WINDOW 60", "label falls back to the block's own name");
    }

    /// Same as above, for "VENT" blocks.
    #[test]
    fn an_unattributed_vent_named_block_is_auto_detected_like_a_door() {
        let (mut doc, boundary, meta, _door) = fixture();

        let mut block = cadcraft_doc::Block::new("VENT");
        let mut store = cadcraft_doc::EntityStore::new();
        store
            .push(Entity::new(doc.new_handle(), EntityKind::Line(cadcraft_doc::Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(300.0, 0.0, 0.0) })));
        block.entities = store;
        doc.blocks.insert("VENT".to_string(), std::sync::Arc::new(block));

        let named_vent = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "VENT".into(),
                insert: Vec3::new(1500.0, 4575.0, 0.0), // south wall, edge 2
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
        doc.model.push(named_vent);

        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("an un-attributed VENT-named block is auto-detected");
        let edges = &room.outline.as_ref().unwrap().edges;
        let opening = edges.get(&2).and_then(|e| e.door.as_ref()).expect("the south wall carries the un-attributed vent");
        assert_eq!(opening.clear_w, 300.0);
        assert_eq!(opening.label, "VENT");
    }

    /// A freestanding interior partition drawn as an un-attributed "PARTITION" block (owner-
    /// confirmed convention): its own drawn geometry (a 1180x120 rectangle) gives the centreline
    /// length and thickness directly, same reasoning as DOOR's CLEARW-from-geometry.
    #[test]
    fn an_unattributed_partition_named_block_is_auto_detected_into_the_rooms_partitions() {
        let (mut doc, boundary, meta, _door) = fixture();

        let mut block = cadcraft_doc::Block::new("PARTITION 01");
        let mut store = cadcraft_doc::EntityStore::new();
        store.push(Entity::new(
            doc.new_handle(),
            EntityKind::LwPolyline(LwPolyline {
                vertices: vec![
                    PolyVertex { p: Vec2::new(-590.0, -60.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(590.0, -60.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(590.0, 60.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(-590.0, 60.0), ..Default::default() },
                ],
                closed: true,
                const_width: 0.0,
                elevation: 0.0,
                plinegen: false,
            }),
        ));
        block.entities = store;
        doc.blocks.insert("PARTITION 01".to_string(), std::sync::Arc::new(block));

        let named_partition = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "PARTITION 01".into(),
                insert: Vec3::new(1525.0, 2000.0, 0.0), // centre of the 3050x4575 room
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
        doc.model.push(named_partition);

        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("an un-attributed PARTITION-named block is auto-detected");
        assert_eq!(room.partitions.len(), 1);
        let part = &room.partitions[0];
        assert_eq!(part.thickness, 120.0, "the short axis of the drawn rectangle is the thickness");
        let len = ((part.points[1].0 - part.points[0].0).powi(2) + (part.points[1].1 - part.points[0].1).powi(2)).sqrt();
        assert!((len - 1180.0).abs() < 1e-6, "the long axis is the centreline length, got {len}");
        assert_eq!(part.id.as_deref(), Some("PARTITION 01"));
    }

    /// A room boundary with one real curved wall, drawn as a mix of plain LINEs and one ARC
    /// (the owner's confirmed scope: boundary tracing accepts ARC segments, no curved-panel BOQ
    /// concept at all) -- the arc is tessellated into short straight chords and folded into the
    /// same closed polygon a pure-LINE selection would produce. Tested at the tracing level
    /// (`boundary_points_from_lines`) rather than through a full `room_from_drawing` build:
    /// `compile_walls` still requires every corner to be square or explicitly marked `cut`/
    /// `through` (pre-existing behaviour, unrelated to this feature) -- a real curved wall's
    /// tessellated vertices are NOT square, so building an actual BOQ off one still needs the
    /// estimator to state `vertexOverrides` for those corners, same escape hatch a hand-drawn cut
    /// corner already uses. This test proves the boundary itself traces correctly and gains the
    /// arc's own extra vertices; it is not claiming curved walls build a full BOQ with zero input.
    #[test]
    fn boundary_lines_with_one_arc_segment_still_traces_into_a_closed_polygon() {
        let mut doc = Drawing::default();
        // Three straight walls (north/east/south) plus one west wall drawn as a single bulging
        // ARC instead of a straight LINE.
        let l1 = Entity::new(doc.new_handle(), EntityKind::Line(cadcraft_doc::Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(1000.0, 0.0, 0.0) }));
        doc.model.push(l1);
        let l2 =
            Entity::new(doc.new_handle(), EntityKind::Line(cadcraft_doc::Line { a: Vec3::new(1000.0, 0.0, 0.0), b: Vec3::new(1000.0, 1000.0, 0.0) }));
        doc.model.push(l2);
        let l3 =
            Entity::new(doc.new_handle(), EntityKind::Line(cadcraft_doc::Line { a: Vec3::new(1000.0, 1000.0, 0.0), b: Vec3::new(0.0, 1000.0, 0.0) }));
        doc.model.push(l3);
        // The west wall replaced by a gentle arc bulging outward from (0,1000) back to (0,0).
        let arc = cadcraft_doc::Arc {
            center: Vec3::new(0.0, 500.0, 0.0),
            radius: 500.0,
            start: std::f64::consts::FRAC_PI_2,
            end: 3.0 * std::f64::consts::FRAC_PI_2,
        };
        let arc_ent = Entity::new(doc.new_handle(), EntityKind::Arc(arc));
        doc.model.push(arc_ent);

        let handles: Vec<Handle> = doc.model.iter().map(|e| e.handle).collect();
        let points = boundary_points_from_lines(&doc, &handles, 1.0, None).expect("traces a closed polygon through the arc");
        assert!(points.len() > 4, "the arc contributes extra tessellated vertices, got {}", points.len());
        // Every traced point should lie on the real boundary (either a square corner or on the
        // arc's own circle, within the tessellation tolerance).
        let (min_x, max_x) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), p| (mn.min(p.0), mx.max(p.0)));
        let (min_y, max_y) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), p| (mn.min(p.1), mx.max(p.1)));
        assert!((min_x - (-500.0)).abs() < 30.0, "the arc's own bulge should reach close to x=-500, got min_x={min_x}");
        assert!((max_x - 1000.0).abs() < 1e-6 && (min_y - 0.0).abs() < 1e-6 && (max_y - 1000.0).abs() < 1e-6);
    }

    /// A handle that names neither a LINE nor an ARC is a clear, specific error -- never a panic.
    #[test]
    fn boundary_lines_rejects_a_handle_that_is_not_a_line_or_arc() {
        let (doc, boundary, _meta, _door) = fixture();
        let err = boundary_points_from_lines(&doc, &[boundary], 1.0, None).unwrap_err();
        assert!(matches!(err, FromDrawingError::NotLine(..)), "{err:?}");
    }

    /// The shop's own real spec-table convention, confirmed on `HK-272-(A3-S2).dwg`'s own
    /// `ACAD_TABLE` entities: row 0 is the room's title, later rows carry WALL/CEILING/FLOOR
    /// thickness in plain prose -- no attributed block at all. `cell`/`blank` mirror the real
    /// file's own cell shape (rich-text inline codes wrapped in `{...}`, some cells genuinely
    /// blank like this file's own FLOOR row).
    fn spec_table_cell(text: &str) -> cadcraft_doc::TableCell {
        cadcraft_doc::TableCell { text: text.to_string(), ..Default::default() }
    }
    fn real_spec_table(doc: &mut Drawing, at: Vec3, wall_mm: f64) -> Handle {
        let table = cadcraft_doc::Table {
            insert: at,
            col_widths: vec![200.0, 200.0],
            row_heights: vec![40.0, 40.0, 40.0, 40.0],
            cells: vec![
                vec![spec_table_cell("{\\fArial|b1|i0|c0|p34;\\C5;FREEZER ROOM :- 3592 X 5207 X 2840 MM (EXT)}"), spec_table_cell("")],
                vec![spec_table_cell("{\\C7;WALL}"), spec_table_cell(&format!("{{\\C7;{wall_mm:.0} MM THICK  PP/PP.}}"))],
                vec![spec_table_cell("{\\C7;CEILING}"), spec_table_cell("{\\C7;120 MM THICK PP/PP.}")],
                vec![spec_table_cell("{\\C7;FLOOR}"), spec_table_cell("")],
            ],
            style: "Standard".into(),
            text_height: 40.0,
            title: false,
            header: false,
            row_styles: Vec::new(),
            breaks: None,
            data_link: None,
        };
        let e = Entity::new(doc.new_handle(), EntityKind::Table(table));
        let h = e.handle;
        doc.model.push(e);
        h
    }

    #[test]
    fn explicit_spec_table_fills_name_and_wall_ceil_thickness_when_no_meta_block() {
        let (mut doc, boundary, _meta, _door) = fixture();
        let spec_h = real_spec_table(&mut doc, Vec3::new(9000.0, 2000.0, 0.0), 120.0);
        let p = DrawingRoomParams { boundary, meta: None, spec_table: Some(spec_h), doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room from the real spec-table convention");
        assert_eq!(room.name, "FREEZER ROOM");
        assert_eq!(room.wall_th, 120.0);
        assert_eq!(room.ceil_th, 120.0);
        // The spec box's own blank FLOOR row leaves floor thickness at its usual 0.0 default --
        // never misparsed into a bogus number.
        assert_eq!(room.floor.th, 0.0);
    }

    #[test]
    fn spec_table_is_auto_detected_by_nearest_match_when_not_named_explicitly() {
        let (mut doc, boundary, _meta, _door) = fixture();
        // A spec table for a totally different, far-away room -- must NOT be picked.
        real_spec_table(&mut doc, Vec3::new(50_000.0, 50_000.0, 0.0), 120.0);
        // This room's own spec table, placed right beside its real boundary.
        real_spec_table(&mut doc, Vec3::new(3200.0, 2000.0, 0.0), 120.0);
        let p = DrawingRoomParams { boundary, meta: None, doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("auto-detects the nearest spec table");
        assert_eq!(room.name, "FREEZER ROOM");
        assert_eq!(room.wall_th, 120.0);
    }

    #[test]
    fn an_explicit_meta_attribute_still_wins_over_the_spec_table() {
        let (mut doc, boundary, meta, _door) = fixture();
        // `fixture()`'s own meta block states WALLTH=120 (the HI-15191 freezer room's own number)
        // -- give the spec table's WALL row a deliberately DIFFERENT number (60) so a test
        // failure here can't be masked by a coincidental match.
        let spec_h = real_spec_table(&mut doc, Vec3::new(9000.0, 2000.0, 0.0), 60.0);
        let p = DrawingRoomParams {
            boundary,
            meta: Some(meta),
            spec_table: Some(spec_h),
            doors: None,
            door_tol: None,
            scale: None,
            ..Default::default()
        };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        assert_eq!(room.wall_th, 120.0, "the attributed meta block's own WALLTH still wins over the spec table");
    }

    #[test]
    fn an_unparseable_spec_table_title_falls_back_to_shop_defaults_not_an_error() {
        let (mut doc, boundary, _meta, _door) = fixture();
        let table = cadcraft_doc::Table {
            insert: Vec3::new(9000.0, 2000.0, 0.0),
            col_widths: vec![200.0],
            row_heights: vec![40.0],
            cells: vec![vec![spec_table_cell("just some unrelated drawing note")]],
            style: "Standard".into(),
            text_height: 40.0,
            title: false,
            header: false,
            row_styles: Vec::new(),
            breaks: None,
            data_link: None,
        };
        let e = Entity::new(doc.new_handle(), EntityKind::Table(table));
        doc.model.push(e);
        let p = DrawingRoomParams { boundary, meta: None, doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("an unparseable table is simply ignored, not an error");
        assert_eq!(room.wall_th, DEFAULT_META.wall_th);
        assert_eq!(room.ceil_th, DEFAULT_META.ceil_th);
    }

    #[test]
    fn parse_spec_title_reads_the_real_shop_convention() {
        assert_eq!(parse_spec_title("F & V ROOM :- 6500 X 2660 X 2840 MM (EXT)"), Some(("F & V ROOM".to_string(), 6500.0, 2660.0, 2840.0)));
        assert_eq!(parse_spec_title("not a spec title at all"), None);
        assert_eq!(parse_spec_title(""), None);
    }

    #[test]
    fn parse_thickness_mm_reads_spaced_and_glued_forms() {
        assert_eq!(parse_thickness_mm("120 MM THICK  PP/PP."), Some(120.0));
        assert_eq!(parse_thickness_mm("60MM THICK PP/PP."), Some(60.0));
        assert_eq!(parse_thickness_mm(""), None);
        assert_eq!(parse_thickness_mm("no numbers here"), None);
    }

    #[test]
    fn missing_meta_falls_back_to_shop_defaults_instead_of_erroring() {
        let (doc, boundary, _meta, _door) = fixture();
        let p = DrawingRoomParams { boundary, meta: None, doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("no meta still builds a room from shop defaults");
        assert_eq!(room.ext.h, DEFAULT_META.h);
        assert_eq!(room.wall_th, DEFAULT_META.wall_th);
        assert_eq!(room.ceil_th, DEFAULT_META.ceil_th);
        assert_eq!(room.module, DEFAULT_META.module);
        assert_eq!(room.corner_leg, DEFAULT_META.corner_leg);
        assert_eq!(room.min_panel_width, DEFAULT_META.min_panel_width);
        assert_eq!(room.max_split_pieces, DEFAULT_META.max_split_pieces);
        assert_eq!(room.name, "", "no meta block means no name to read");
    }

    #[test]
    fn meta_missing_one_attribute_falls_back_to_default_for_only_that_field() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.attribs.retain(|a| a.tag != "WALLTH");
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("a block missing one attribute still builds, using the shop default for it");
        assert_eq!(room.wall_th, DEFAULT_META.wall_th, "the one absent attribute falls back to the default");
        assert_eq!(room.ceil_th, 120.0, "every other attribute the block DOES carry is still read, not defaulted");
        assert_eq!(room.name, "Freezer Room");
    }

    #[test]
    fn meta_present_but_a_number_is_malformed_is_still_a_clear_error() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                for a in &mut ins.attribs {
                    if a.tag == "WALLTH" {
                        a.text.value = "not-a-number".into();
                    }
                }
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p), Err(FromDrawingError::BadNumber { tag: "WALLTH", .. })));
    }

    #[test]
    fn boundary_must_be_closed() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(boundary, |e| {
            if let EntityKind::LwPolyline(pl) = &mut e.kind {
                pl.closed = false;
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: None, door_tol: None, scale: None, ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p), Err(FromDrawingError::NotClosedPolyline(..))));
    }

    #[test]
    fn a_door_too_far_from_any_wall_is_refused_not_silently_dropped() {
        let (mut doc, boundary, meta, door) = fixture();
        // Move the fixture's door well off every wall (room interior, 3050x4575) so no
        // tolerance below ~1500mm can match it to an edge.
        doc.modify_entity(door, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.insert = Vec3::new(1500.0, 2000.0, 0.0);
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), doors: Some(vec![door]), door_tol: Some(1.0), scale: None, ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p), Err(FromDrawingError::DoorNotOnWall(..))));
    }

    #[test]
    fn a_broken_outline_surfaces_the_plan_error_not_a_panic() {
        let mut doc = Drawing::default();
        let outline = Entity::new(
            doc.new_handle(),
            EntityKind::LwPolyline(LwPolyline {
                vertices: vec![
                    PolyVertex { p: Vec2::new(0.0, 0.0), ..Default::default() },
                    PolyVertex { p: Vec2::new(1.0, 0.0), ..Default::default() },
                ],
                closed: true,
                const_width: 0.0,
                elevation: 0.0,
                plinegen: false,
            }),
        );
        let boundary = outline.handle;
        doc.model.push(outline);
        let p = DrawingRoomParams { boundary, meta: None, doors: None, door_tol: None, scale: None, ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p), Err(FromDrawingError::Plan(PlanError::TooFewPoints(2)))));
    }

    #[test]
    fn edge_override_marks_a_wall_shared_without_touching_the_auto_detected_door() {
        let (doc, boundary, meta, _door) = fixture();
        let mut edge_overrides = BTreeMap::new();
        // West wall (edge 3: (0,4575) -> (0,0)) is a neighbour's wall; the north door (edge 0)
        // was auto-detected and must survive untouched.
        edge_overrides.insert(3, EdgeOverride { shared: true, ..Default::default() });
        let p = DrawingRoomParams { boundary, meta: Some(meta), edge_overrides: Some(edge_overrides), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        let outline = room.outline.as_ref().unwrap();
        assert!(outline.edges.get(&3).unwrap().shared);
        assert!(outline.edges.get(&0).unwrap().door.is_some(), "auto-detected door must survive the edge override merge");
        // A shared edge drops a wall from compile_walls's output (4 -> 3).
        assert_eq!(room.walls.len(), 3);
    }

    /// `SHAREDSIDES` on the `meta` block is the drawing-native way to mark a shared wall (no
    /// `edgeOverrides` JSON needed at all) -- confirms it reaches exactly the same edge
    /// `edgeOverrides.shared` would have, for this fixture's own west wall.
    #[test]
    fn sharedsides_meta_attribute_marks_the_same_edge_edge_overrides_would() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.attribs.push(attrib("SHAREDSIDES", "W"));
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        let outline = room.outline.as_ref().unwrap();
        assert!(outline.edges.get(&3).unwrap().shared, "W must mark the west edge (edge 3) shared, same as edgeOverrides did");
        assert_eq!(room.walls.len(), 3);
    }

    /// `DrawingRoomParams.shared_sides` is the JSON-level equivalent of the `meta` block's own
    /// `SHAREDSIDES` attribute (a UI checkbox can state it for one job without editing the
    /// drawing) -- same result as the attribute-based test above, with no attribute at all.
    #[test]
    fn shared_sides_param_has_the_same_effect_as_the_sharedsides_attribute() {
        let (doc, boundary, meta, _door) = fixture();
        let p = DrawingRoomParams { boundary, meta: Some(meta), shared_sides: Some("W".to_string()), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        let outline = room.outline.as_ref().unwrap();
        assert!(outline.edges.get(&3).unwrap().shared, "W must mark the west edge (edge 3) shared");
        assert_eq!(room.walls.len(), 3);
    }

    /// The two sources merge, they don't replace each other: the attribute marks one side, the
    /// JSON param marks another, both end up shared.
    #[test]
    fn shared_sides_param_merges_with_the_sharedsides_attribute_not_replaces_it() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.attribs.push(attrib("SHAREDSIDES", "W"));
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), shared_sides: Some("N".to_string()), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        let outline = room.outline.as_ref().unwrap();
        assert!(outline.edges.get(&3).unwrap().shared, "west from the attribute");
        assert!(outline.edges.get(&2).unwrap().shared, "north from the JSON param");
        assert_eq!(room.walls.len(), 2);
    }

    /// Several sides at once, comma-separated, case-insensitive, with stray whitespace -- real
    /// drafter input, not a clean machine-generated string.
    #[test]
    fn sharedsides_accepts_multiple_sides_comma_or_space_separated_case_insensitive() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.attribs.push(attrib("SHAREDSIDES", " w, n "));
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        let outline = room.outline.as_ref().unwrap();
        assert!(outline.edges.get(&3).unwrap().shared, "west");
        assert!(outline.edges.get(&2).unwrap().shared, "north");
        assert!(!outline.edges.get(&1).map(|e| e.shared).unwrap_or(false), "east stays owned");
        assert_eq!(room.walls.len(), 2);
    }

    /// A typo/garbage side letter is a hard, specific error -- never silently ignored (that would
    /// quietly leave a wall double-counted in the real BOQ).
    #[test]
    fn sharedsides_with_an_unrecognised_letter_is_a_clear_error_not_silently_ignored() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.attribs.push(attrib("SHAREDSIDES", "X"));
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p), Err(FromDrawingError::BadSharedSide(_, _, _))));
    }

    /// `BUTTJOINTSIDES` is the same drawing-native mechanism as `SHAREDSIDES`, for the other edge
    /// flag a 2D outline can't carry: marks a wall as a butt joint (wider outer blank, narrower
    /// inner) straight from the meta block, no `edgeOverrides` JSON needed.
    #[test]
    fn buttjointsides_meta_attribute_marks_the_wests_wall_a_butt_joint() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.attribs.push(attrib("BUTTJOINTSIDES", "W"));
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room");
        let outline = room.outline.as_ref().unwrap();
        assert!(outline.edges.get(&3).unwrap().butt_joint, "west must be marked a butt joint");
        assert!(!outline.edges.get(&3).unwrap().shared, "BUTTJOINTSIDES must not also mark it shared");
    }

    /// Same hard-error contract as `SHAREDSIDES`'s own unrecognised-letter test.
    #[test]
    fn buttjointsides_with_an_unrecognised_letter_is_a_clear_error_not_silently_ignored() {
        let (mut doc, boundary, meta, _door) = fixture();
        doc.modify_entity(meta, |e| {
            if let EntityKind::Insert(ins) = &mut e.kind {
                ins.attribs.push(attrib("BUTTJOINTSIDES", "Q"));
            }
        })
        .unwrap();
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p), Err(FromDrawingError::BadButtJointSide(_, _, _))));
    }

    #[test]
    fn vertex_override_resolves_a_reentrant_corner() {
        let mut doc = Drawing::default();
        // An L-shaped outline: vertex 3 is re-entrant and needs a stated `through`.
        let points = [(0.0, 0.0), (3000.0, 0.0), (3000.0, 2000.0), (1500.0, 2000.0), (1500.0, 4000.0), (0.0, 4000.0)].map(|(x, y)| Vec2::new(x, y));
        let outline = Entity::new(
            doc.new_handle(),
            EntityKind::LwPolyline(LwPolyline {
                vertices: points.iter().map(|&p| PolyVertex { p, ..Default::default() }).collect(),
                closed: true,
                const_width: 0.0,
                elevation: 0.0,
                plinegen: false,
            }),
        );
        let boundary = outline.handle;
        doc.model.push(outline);

        let meta_attribs = vec![
            attrib("NAME", "L Room"),
            attrib("H", "2590"),
            attrib("WALLTH", "120"),
            attrib("CEILTH", "120"),
            attrib("MODULE", "1180"),
            attrib("CORNERLEG", "300"),
            attrib("MINPANELWIDTH", "150"),
            attrib("MAXSPLITPIECES", "2"),
        ];
        let meta = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "PUF_ROOM".into(),
                insert: Vec3::new(1000.0, 1000.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: meta_attribs,
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }),
        );
        let meta_h = meta.handle;
        doc.model.push(meta);

        // Without the override: refused, same as a hand-written RoomOutline would be.
        let p_bare = DrawingRoomParams { boundary, meta: Some(meta_h), ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p_bare), Err(FromDrawingError::Plan(PlanError::ReentrantNoThrough(3)))));

        // With it: compiles, and the override actually took effect (not silently ignored).
        let mut vertex_overrides = BTreeMap::new();
        vertex_overrides.insert(3, VertexOverride { through: Some(super::super::types::Through::Next), ..Default::default() });
        let p = DrawingRoomParams { boundary, meta: Some(meta_h), vertex_overrides: Some(vertex_overrides), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("compiles once the through-wall is stated");
        assert_eq!(room.walls.len(), 6);
        assert!(room.walls.iter().any(|w| w.butt_end) || room.walls.iter().any(|w| w.butt_start));
    }

    // -------- extra/typed flashing --------

    fn flashing_insert(doc: &mut Drawing, at: (f64, f64), r#type: &str, material: &str, thickness: &str, width: &str, length: &str) -> Handle {
        let e = Entity::new(
            doc.new_handle(),
            EntityKind::Insert(Insert {
                block: "BOQPUF_FLASHING".into(),
                insert: Vec3::new(at.0, at.1, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
                rotation: 0.0,
                attribs: vec![
                    attrib("TYPE", r#type),
                    attrib("MATERIAL", material),
                    attrib("THICKNESS", thickness),
                    attrib("WIDTH", width),
                    attrib("LENGTH", length),
                ],
                cols: 1,
                rows: 1,
                col_spacing: 0.0,
                row_spacing: 0.0,
                clip: None,
            }),
        );
        let h = e.handle;
        doc.model.push(e);
        h
    }

    /// A flashing block inside the room's boundary, auto-detected (no explicit `flashing` list),
    /// becomes exactly one `extra_flashing` entry with every field read correctly.
    #[test]
    fn a_flashing_block_inside_the_boundary_becomes_one_extra_flashing_entry() {
        let (mut doc, boundary, meta, _door) = fixture();
        flashing_insert(&mut doc, (1500.0, 2000.0), "Gutter Flashing", "PPGI", "0.4", "150", "6500");
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room with its flashing block read");
        assert_eq!(room.extra_flashing.len(), 1, "{:?}", room.extra_flashing);
        let f = &room.extra_flashing[0];
        assert_eq!(f.r#type, "Gutter Flashing");
        assert_eq!(f.material, "PPGI");
        assert_eq!(f.thickness, 0.4);
        assert_eq!(f.width, 150.0);
        assert_eq!(f.length, 6500.0);
    }

    /// Zero flashing blocks present is NOT an error — `extra_flashing` just stays empty, same
    /// philosophy as `meta`/doors being optional.
    #[test]
    fn a_room_with_no_flashing_blocks_still_builds_with_an_empty_extra_flashing() {
        let (doc, boundary, meta, _door) = fixture();
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds fine with zero flashing blocks");
        assert!(room.extra_flashing.is_empty());
    }

    /// A present-but-malformed (non-numeric) flashing block's THICKNESS/WIDTH/LENGTH is a hard
    /// error, matching the existing `BadNumber` pattern for meta attributes.
    #[test]
    fn a_malformed_flashing_block_number_is_a_hard_bad_number_error() {
        let (mut doc, boundary, meta, _door) = fixture();
        flashing_insert(&mut doc, (1500.0, 2000.0), "U Flashing", "PPGI", "not-a-number", "80", "1000");
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        assert!(matches!(room_from_drawing(&doc, &p), Err(FromDrawingError::BadNumber { tag: "THICKNESS", .. })));
    }

    /// A flashing block drawn well outside the boundary polygon is not auto-detected for this
    /// room (no error — it may belong to a different room; resolved one layer up by geometry).
    #[test]
    fn a_flashing_block_outside_the_boundary_is_not_auto_detected() {
        let (mut doc, boundary, meta, _door) = fixture();
        // Far outside the 3050x4575 fixture room.
        flashing_insert(&mut doc, (50_000.0, 50_000.0), "U Flashing", "PPGI", "0.4", "80", "1000");
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds fine, the far-away block is simply not this room's");
        assert!(room.extra_flashing.is_empty());
    }

    /// An explicit `flashing` handle list is trusted as-is (no location check), same as `meta`.
    #[test]
    fn an_explicit_flashing_list_is_trusted_without_a_location_check() {
        let (mut doc, boundary, meta, _door) = fixture();
        let fh = flashing_insert(&mut doc, (50_000.0, 50_000.0), "Hanging Flashing", "PPGI", "0.4", "80", "2000");
        let p = DrawingRoomParams { boundary, meta: Some(meta), flashing: Some(vec![fh]), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("an explicit handle is trusted regardless of location");
        assert_eq!(room.extra_flashing.len(), 1);
        assert_eq!(room.extra_flashing[0].r#type, "Hanging Flashing");
    }

    /// Two flashing blocks inside one room's boundary each become their own entry, never
    /// merged/averaged.
    #[test]
    fn multiple_flashing_blocks_in_one_room_each_become_their_own_entry() {
        let (mut doc, boundary, meta, _door) = fixture();
        flashing_insert(&mut doc, (500.0, 500.0), "U Flashing", "PPGI", "0.4", "80", "1000");
        flashing_insert(&mut doc, (2500.0, 4000.0), "Gutter Flashing", "PPGI", "0.4", "150", "3000");
        let p = DrawingRoomParams { boundary, meta: Some(meta), ..Default::default() };
        let room = room_from_drawing(&doc, &p).expect("builds a room with both flashing blocks read");
        assert_eq!(room.extra_flashing.len(), 2, "{:?}", room.extra_flashing);
        assert!(room.extra_flashing.iter().any(|f| f.r#type == "U Flashing" && f.length == 1000.0));
        assert!(room.extra_flashing.iter().any(|f| f.r#type == "Gutter Flashing" && f.length == 3000.0));
    }
}
