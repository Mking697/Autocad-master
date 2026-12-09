//! Turns a [`RoomSpec`] into the flat list of panels the room needs — pure geometry, no BOQ
//! formatting or weights (ported from the owner's `Palen-Suite` repo's `core/layout.ts`).

use super::rules::l_cut_default;
use super::split::{SplitOptions, split_run};
use super::types::{EndKind, FloorKind, Mm, RoomSpec, SplitAxis, WallSpec};

#[derive(Clone, Debug)]
pub struct WallPanelRun {
    pub wall_id: String,
    pub length: Mm,
    pub clear_run: Mm,
    /// Module widths, door module already excluded.
    pub widths: Vec<Mm>,
    pub has_door: bool,
}

#[derive(Clone, Debug)]
pub struct CeilingLayout {
    pub panel_length: Mm,
    pub widths: Vec<Mm>,
    pub w: Mm,
    pub l: Mm,
}

#[derive(Clone, Debug)]
pub struct FloorLayout {
    pub w: Mm,
    pub l: Mm,
    pub panel_length: Mm,
    pub widths: Option<Vec<Mm>>,
}

#[derive(Clone, Debug)]
pub struct DoorTop {
    pub w: Mm,
    pub l: Mm,
}

#[derive(Clone, Debug, Default)]
pub struct RoomLayout {
    pub wall_runs: Vec<WallPanelRun>,
    pub wall_widths: Vec<Mm>,
    pub butt_joint_widths: Vec<Mm>,
    pub corner_count: usize,
    /// The leg of every corner panel in the room, one entry per panel, widest first.
    pub corner_legs: Vec<Mm>,
    pub ceiling: Option<CeilingLayout>,
    pub floor: Option<FloorLayout>,
    pub door_top: Option<DoorTop>,
}

/// Panel widths for one wall. Auto by default; the two overrides exist because the draftsman,
/// not the rule, has the last word on how a run is broken up.
fn wall_panels(wall: &WallSpec, run: Mm, split: SplitOptions) -> Result<Vec<Mm>, String> {
    if let Some(panels) = &wall.panels {
        let sum: f64 = panels.iter().sum();
        if (sum - run).abs() > panels.len() as f64 {
            return Err(format!("Wall {}: explicit panels sum to {sum}, but the run is {run}. Check the wall length or the panel list.", wall.id));
        }
        return Ok(panels.clone());
    }
    if let Some(n) = wall.equal_pieces.filter(|&n| n > 0) {
        if run <= 0.5 {
            return Ok(Vec::new());
        }
        let each = (run / f64::from(n)).round();
        return Ok(std::iter::repeat_n(each, n as usize).collect());
    }
    Ok(split_run(run, split))
}

/// Half the wall thickness is notched out at every own-wall end — the L cut. Without the cut
/// there is no rebate for the ceiling to sit into, so it runs the full external size.
fn ceiling_span(ext: Mm, wall_th: Mm, ends: [EndKind; 2], l_cut: bool) -> Mm {
    if !l_cut {
        return ext;
    }
    let mut span = ext;
    for end in ends {
        if end == EndKind::Own {
            span -= wall_th / 2.0;
        }
    }
    span.round()
}

/// Floor sits fully inside the room, no notch.
fn internal_span(ext: Mm, wall_th: Mm, ends: [EndKind; 2]) -> Mm {
    let mut span = ext;
    for end in ends {
        if end == EndKind::Own {
            span -= wall_th;
        }
    }
    span.round()
}

pub fn layout_room(room: &RoomSpec) -> Result<RoomLayout, String> {
    let split = SplitOptions {
        module: room.module,
        min_panel_width: room.min_panel_width,
        max_split_pieces: room.max_split_pieces,
        balance_pieces: room.balance_pieces,
    };

    let mut wall_runs = Vec::with_capacity(room.walls.len());
    // Corner ends counted by the leg they take, because a corner is no longer one size per
    // room: every corner shows up exactly twice (once as a wall's start, once as the next
    // wall's end), so each tally is even and half of it is the panel count at that leg.
    let mut ends_by_leg: std::collections::BTreeMap<i64, u32> = std::collections::BTreeMap::new();
    let mut take = |leg: Mm| {
        *ends_by_leg.entry((leg * 1000.0).round() as i64).or_insert(0) += 1;
    };

    for wall in &room.walls {
        let start_leg = wall.corner_start_leg.unwrap_or(room.corner_leg);
        let end_leg = wall.corner_end_leg.unwrap_or(room.corner_leg);
        if wall.corner_start {
            take(start_leg);
        }
        if wall.corner_end {
            take(end_leg);
        }

        let mut clear_run = wall.length;
        if wall.corner_start {
            clear_run -= start_leg;
        }
        if wall.corner_end {
            clear_run -= end_leg;
        }
        if wall.butt_start {
            clear_run -= room.wall_th;
        }
        if wall.butt_end {
            clear_run -= room.wall_th;
        }

        let for_panels = if let Some(door) = &wall.door { clear_run - door.module_w } else { clear_run };
        let widths = wall_panels(wall, for_panels, split)?;

        wall_runs.push(WallPanelRun { wall_id: wall.id.clone(), length: wall.length, clear_run, widths, has_door: wall.door.is_some() });
    }

    let mut corner_legs = Vec::new();
    for (&leg_key, &ends) in ends_by_leg.iter().rev() {
        if ends % 2 != 0 {
            return Err(format!(
                "A corner panel of {}mm is claimed by {ends} wall end(s). A corner is one piece shared by two \
                 walls, so both must state the same leg — set it on the vertex in the outline rather than on \
                 each wall.",
                leg_key as f64 / 1000.0
            ));
        }
        for _ in 0..ends / 2 {
            corner_legs.push(leg_key as f64 / 1000.0);
        }
    }
    let corner_count = corner_legs.len();

    let l_cut = room.l_cut.unwrap_or_else(|| l_cut_default(room.wall_th));
    let cw = ceiling_span(room.ext.w, room.wall_th, room.ceiling.w_ends, l_cut);
    let cl = ceiling_span(room.ext.l, room.wall_th, room.ceiling.l_ends, l_cut);
    let (split_along, panel_length) = if room.ceiling.split_axis == SplitAxis::W { (cw, cl) } else { (cl, cw) };

    let floor_w = internal_span(room.ext.w, room.wall_th, room.ceiling.w_ends);
    let floor_l = internal_span(room.ext.l, room.wall_th, room.ceiling.l_ends);
    let floor_axis = room.floor.split_axis.unwrap_or(SplitAxis::W);
    let (floor_split_along, floor_panel_length) = if floor_axis == SplitAxis::W { (floor_w, floor_l) } else { (floor_l, floor_w) };

    let door = room.walls.iter().find_map(|w| w.door.as_ref());
    let door_top = door.filter(|_| super::rules::has_door_top(room.ext.h)).map(|d| DoorTop { w: d.module_w, l: (room.ext.h - d.clear_h).round() });

    let wall_widths = room
        .walls
        .iter()
        .filter(|w| !w.butt_joint)
        .flat_map(|w| wall_runs.iter().find(|r| r.wall_id == w.id).map(|r| r.widths.clone()).unwrap_or_default())
        .collect();
    let butt_joint_widths = room
        .walls
        .iter()
        .filter(|w| w.butt_joint)
        .flat_map(|w| wall_runs.iter().find(|r| r.wall_id == w.id).map(|r| r.widths.clone()).unwrap_or_default())
        .collect();

    let floor_widths = if room.floor.kind == FloorKind::Panelised {
        Some(split_run(
            floor_split_along,
            SplitOptions { module: room.floor.module.unwrap_or(1220.0), min_panel_width: split.min_panel_width, ..split },
        ))
    } else {
        None
    };

    Ok(RoomLayout {
        wall_runs,
        wall_widths,
        butt_joint_widths,
        corner_count,
        corner_legs,
        ceiling: if room.ceiling.fitted { Some(CeilingLayout { panel_length, widths: split_run(split_along, split), w: cw, l: cl }) } else { None },
        floor: Some(FloorLayout { w: floor_w, l: floor_l, panel_length: floor_panel_length, widths: floor_widths }),
        door_top,
    })
}
