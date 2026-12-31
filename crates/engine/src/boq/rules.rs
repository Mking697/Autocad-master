//! Shop rules and defaults, all verified against the owner's four source BOQ sheets (ported from
//! their `Palen-Suite` repo's `core/rules.ts`). Every value here is a default, not an invented
//! one — see that file's own citations for which shop decision or printed sheet backs each one.

use super::types::{DoorSpec, FloorLayer, Mm, RoomLabels, SkinSpec};

/// PUF chemical density in kg/m3. All four source sheets compute at exactly 40.
pub const DEFAULT_DENSITY: f64 = 40.0;

/// Blank = panel + this, on the width only. Held on every row of all four sheets.
pub const DEFAULT_BLANK_ALLOWANCE: Mm = 40.0;

/// A butt joint's outer skin used +100 instead. Inner skin stayed at +40.
pub const BUTT_JOINT_BLANK_ALLOWANCE: Mm = 100.0;

/// Butt joint inner skin is narrower than the outer by this much.
pub const BUTT_JOINT_INNER_DELTA: Mm = 50.0;

/// Corner panel inner skin = outer - 2*wallTh + this bend allowance.
pub const CORNER_INNER_BEND: Mm = 5.0;

/// Wall thickness above which the L cut is fitted unless the job says otherwise.
pub const L_CUT_MIN_WALL_TH: Mm = 50.0;

/// The L cut a room gets when it does not state one.
pub fn l_cut_default(wall_th: Mm) -> bool {
    wall_th > L_CUT_MIN_WALL_TH
}

/// Wallframe vertical blank length = wall height + this.
pub const WALLFRAME_VERTICAL_EXTRA: Mm = 15.0;
pub const WALLFRAME_BLANK_WIDTH: Mm = 1220.0;
pub const WALLFRAME_TOP_BOTTOM_LENGTH: Mm = 1500.0;

/// Door leaf blank offsets over the clear opening, keyed by panel thickness (mm, as an integer
/// key — these are shop presets, not a formula).
pub struct DoorBlankOffset {
    pub inner_w: Mm,
    pub inner_h: Mm,
    pub outer_w: Mm,
    pub outer_h: Mm,
}

pub fn door_blank_offsets(wall_th_mm: i64) -> Option<DoorBlankOffset> {
    match wall_th_mm {
        60 => Some(DoorBlankOffset { inner_w: 102.0, inner_h: 125.0, outer_w: 112.0, outer_h: 102.0 }),
        100 => Some(DoorBlankOffset { inner_w: 146.0, inner_h: 185.0, outer_w: 122.0, outer_h: 124.0 }),
        120 => Some(DoorBlankOffset { inner_w: 195.0, inner_h: 228.0, outer_w: 132.0, outer_h: 124.0 }),
        _ => None,
    }
}

/// U-flashing middle leg = panel thickness + 2.
pub fn u_flashing_profile(th: Mm) -> String {
    format!("10x40x{}x40x10", th + 2.0)
}

pub fn default_labels() -> RoomLabels {
    RoomLabels {
        wall_outer: "Wall Panel (Outer)".into(),
        wall_inner: "Wall Panel (Inner)".into(),
        butt_outer: "Wall Panel (Outer) Butt Joint".into(),
        butt_inner: "Wall Panel (Inner)  Butt Joint".into(),
        corner_outer: "Corner Panel (Outer)".into(),
        corner_inner: "Corner Panel (Inner)".into(),
        roof: "Roof Panel".into(),
        floor: "Floor Panel".into(),
        door_top_outer: "Door Top Panel (Outer)".into(),
        door_top_inner: "Door Top Panel (Inner)".into(),
        partition_outer: "Partition Wall (Outer)".into(),
        partition_inner: "Partition Wall (Inner)".into(),
    }
}

/// A door is made the full height of its wall until the wall is taller than this, and then the
/// piece over the door is a panel of its own.
pub const DOOR_TOP_MIN_WALL_HEIGHT: Mm = 3050.0;

/// Whether the piece over a door is made as its own panel.
pub fn has_door_top(wall_height: Mm) -> bool {
    wall_height > DOOR_TOP_MIN_WALL_HEIGHT
}

/// What every sheet prints unless a job says otherwise.
pub fn default_skin() -> SkinSpec {
    SkinSpec { material: "PPGI".into(), thickness: 0.4 }
}

/// The core of a floor panel. Everything else in the build-up is a sheet.
pub const FLOOR_CORE_MATERIAL: &str = "Puf";

/// The puf core's thickness: what is left of the panel once its sheets are taken off. The
/// result can go to zero or below if the sheets are thicker than the panel — returned as it
/// falls rather than clamped, per the source's own doc comment: that is a real mistake in the
/// input, not something to quietly paper over.
pub fn floor_core_th(layers: &[FloorLayer], panel_th: Mm) -> Mm {
    let sheets: f64 = layers.iter().filter(|l| l.material != FLOOR_CORE_MATERIAL).map(|l| l.th).sum();
    round2(panel_th - sheets)
}

/// A panelised floor's printed description, built from its layers.
pub fn floor_desc(layers: &[FloorLayer], panel_th: Mm) -> String {
    let core = floor_core_th(layers, panel_th);
    let parts: Vec<String> = layers
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let th = if l.material == FLOOR_CORE_MATERIAL { core } else { l.th };
            format!("{}{} {} mm", if i == 0 { "Bottom " } else { "" }, l.material, th)
        })
        .collect();
    format!("{} = {} mm", parts.join(" + "), panel_th)
}

pub fn skin_label(s: &SkinSpec) -> String {
    format!("{} {}", s.material, s.thickness)
}

/// The printed door label, with its hand token in step with [`DoorSpec::hand`].
pub fn door_label(door: &DoorSpec) -> String {
    let Some(hand) = &door.hand else { return door.label.clone() };
    let token_start = door.label.find("(LHS)").or_else(|| door.label.find("(RHS)"));
    match token_start {
        Some(i) => format!("{}({}){}", &door.label[..i], hand, &door.label[i + 5..]),
        None => format!("{} ({})", door.label, hand),
    }
}

/// Round half-up to 2 decimals (matches the source's own `round2`, used for kg/m² display
/// figures where binary float formatting could otherwise disagree with a hand calculation).
pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub const FLASHING_PROFILE_INNER: &str = "10x40x40x10";
pub const FLASHING_PROFILE_OUTER: &str = "10x100x40x10";

/// Every flashing type the shop's own BOQ sheets print, ported verbatim from the owner's own
/// `Palen-Suite` repo's `core/rules.ts` (`FLASHING_TYPES`) — real shop vocabulary, not invented.
/// Informational only: this engine does not itself validate [`crate::boq::ExtraFlashing::r#type`]
/// against this list (the "extra/typed flashing" field is an estimator's own free-text escape
/// hatch for whatever the automatic inner/outer/U rule in `flashing.rs` doesn't cover), but
/// `boqpuf.insertflashingtemplate`'s own TYPE default is this list's first/most common entry
/// (`FLASHING_TYPES[0]`, "U Flashing").
pub const FLASHING_TYPES: &[&str] =
    &["U Flashing", "L Inner Flashing", "L Outer Flashing", "T Angel Flashing", "Hanging Flashing", "Flat Strip Flashing", "Gutter Flashing"];

/// `boqpuf.insertflashingtemplate`'s own WIDTH default, mm: the shop's flat-strip flashing
/// profile is written "10x80x10" — an 80mm flat face bent 10mm at each edge — so 80mm is the
/// flat-strip profile's own flat width, same source (the owner's own `Palen-Suite` repo) as
/// [`FLASHING_TYPES`] and [`default_skin`] above. Deliberately unrelated to the three automatic
/// flashing rows' own width rule (`room_flashing`'s `wall_th + 2`, in `flashing.rs`) — a typed/
/// extra flashing entry is, by definition, something the automatic wall-thickness-based rule
/// does not already cover.
pub const DEFAULT_FLASHING_WIDTH: Mm = 80.0;
