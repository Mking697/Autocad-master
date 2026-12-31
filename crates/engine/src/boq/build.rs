//! SHEET FABRICATION BOQ generator (ported from the owner's `Palen-Suite` repo's `core/boq.ts`).
//!
//! Verified formulas (all four of the owner's source sheets agree):
//!   areaSqmt    = panelW/1000 * panelL/1000 * qty        (panel size, not blank)
//!   chemWeight  = areaSqmt * thk/1000 * density           (density = 40 kg/m3)
//!   blankW      = panelW + 40
//!   blankL      = panelL
//!   wall inner skin length = wall height - ceilTh         (the L cut)
//!   corner outer = 2 * leg ; corner inner = outer - 2*wallTh + 5
//!     (leg is the room's cornerLeg unless the vertex states its own)
//!   both of those hold only while the L cut is fitted — without it the inner skins run the
//!   full height and the full corner width.
//!   PPGI: roof 2/panel, wall 2/panel, corner 2/panel, floor 1/panel, door 4
//!   PLY : panelised floor only, 1/panel

use super::layout::{RoomLayout, layout_room};
use super::rules::*;
use super::types::*;
use std::collections::BTreeMap;

fn area(w: Mm, l: Mm, qty: u32) -> f64 {
    (w / 1000.0) * (l / 1000.0) * f64::from(qty)
}
fn weight(area_sqmt: f64, th: Mm, density: f64) -> f64 {
    area_sqmt * (th / 1000.0) * density
}

/// Count identical widths, returned widest first (matches the sheet ordering).
fn tally(widths: &[Mm]) -> Vec<(Mm, u32)> {
    let mut map: BTreeMap<i64, u32> = BTreeMap::new();
    for &w in widths {
        *map.entry((w * 1000.0).round() as i64).or_insert(0) += 1;
    }
    let mut out: Vec<(Mm, u32)> = map.into_iter().map(|(k, q)| (k as f64 / 1000.0, q)).collect();
    out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// A wall's skins, falling back to the room's and then to PPGI 0.4.
fn skin_of(own: Option<&PartialSkinPair>, room_skin: &SkinPair) -> SkinPair {
    SkinPair {
        outer: own.and_then(|o| o.outer.clone()).unwrap_or_else(|| room_skin.outer.clone()),
        inner: own.and_then(|o| o.inner.clone()).unwrap_or_else(|| room_skin.inner.clone()),
    }
}

fn room_skin(room: &RoomSpec) -> SkinPair {
    SkinPair {
        outer: room.skin.as_ref().and_then(|s| s.outer.clone()).unwrap_or_else(default_skin),
        inner: room.skin.as_ref().and_then(|s| s.inner.clone()).unwrap_or_else(default_skin),
    }
}

struct WallTally {
    w: Mm,
    qty: u32,
    skin: SkinPair,
}

/// Group wall panels for printing. Two panels only share a row if they are the same width *and*
/// cut from the same sheets.
fn tally_walls(room: &RoomSpec, layout: &RoomLayout, room_skin: &SkinPair, butt_joint: bool) -> Vec<WallTally> {
    let mut map: BTreeMap<(i64, String), WallTally> = BTreeMap::new();
    for run in &layout.wall_runs {
        let Some(wall) = room.walls.iter().find(|w| w.id == run.wall_id) else { continue };
        if wall.butt_joint != butt_joint {
            continue;
        }
        let skin = skin_of(wall.skin.as_ref(), room_skin);
        let tag = format!("{}|{}", skin_label(&skin.outer), skin_label(&skin.inner));
        for &w in &run.widths {
            let key = ((w * 1000.0).round() as i64, tag.clone());
            match map.get_mut(&key) {
                Some(hit) => hit.qty += 1,
                None => {
                    map.insert(key, WallTally { w, qty: 1, skin: skin.clone() });
                }
            }
        }
    }
    let mut out: Vec<WallTally> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.w.partial_cmp(&a.w).unwrap_or(std::cmp::Ordering::Equal).then_with(|| skin_label(&a.skin.outer).cmp(&skin_label(&b.skin.outer)))
    });
    out
}

/// Build one room's BOQ block. Errors on any geometry/split problem [`layout_room`] finds, or a
/// missing door blank preset for the room's wall thickness.
pub fn build_room_block(room: &RoomSpec, density: Mm) -> Result<BoqBlock, String> {
    build_room_block_and_standalone_door(room, density).map(|(block, _)| block)
}

/// `build_room_block`'s real implementation: also returns the door-top + door-assembly rows
/// separately when the room's one door is marked [`DoorSpec::standalone`], instead of folding
/// them into the room's own `rows`/`totals` — `build_job` moves those into a job-wide "Shared
/// Doors" block instead of the room that happens to own the wall. A non-standalone door (or no
/// door at all) returns an empty second element and behaves exactly as before this existed.
fn build_room_block_and_standalone_door(room: &RoomSpec, density: Mm) -> Result<(BoqBlock, Vec<BoqRow>), String> {
    let layout = layout_room(room)?;
    let mut rows: Vec<BoqRow> = Vec::new();
    let h = room.ext.h;
    let blank = |w: Mm| w + DEFAULT_BLANK_ALLOWANCE;
    let lbl = room.labels.clone().unwrap_or_else(default_labels);
    let rs = room_skin(room);
    let l_cut = room.l_cut.unwrap_or_else(|| l_cut_default(room.wall_th));
    let floor_label = |d: &str| if d.is_empty() { lbl.floor.clone() } else { d.to_string() };
    let floor_skin = skin_of(room.floor.skin.as_ref(), &rs);
    let ceil_skin = skin_of(room.ceiling.skin.as_ref(), &rs);

    // ---- floor -------------------------------------------------------------
    if room.floor.fitted
        && let Some(floor) = &layout.floor
    {
        if room.floor.kind == FloorKind::PufSlab {
            let a = area(floor.w, floor.l, 1);
            rows.push(BoqRow {
                desc: floor_label(&room.floor.desc),
                panel_w: Some(floor.w),
                panel_l: Some(floor.l),
                panel_qty: Some(1),
                thk: room.floor.th,
                area_sqmt: a,
                chem_weight: weight(a, room.floor.th, density),
                skin: Some(skin_label(&floor_skin.outer)),
                category: BoqCategory::Floor,
                ..Default::default()
            });
        } else {
            let desc = match &room.floor.layers {
                Some(layers) if !layers.is_empty() => floor_desc(layers, room.floor.th),
                _ => floor_label(&room.floor.desc),
            };
            for (w, qty) in tally(floor.widths.as_deref().unwrap_or(&[])) {
                let a = area(w, floor.panel_length, qty);
                rows.push(BoqRow {
                    desc: desc.clone(),
                    panel_w: Some(w),
                    panel_l: Some(floor.panel_length),
                    blank_w: Some(blank(w)),
                    blank_l: Some(floor.panel_length),
                    panel_qty: Some(qty),
                    ppgi_qty: Some(qty),
                    ply_qty: Some(qty),
                    thk: room.floor.th,
                    area_sqmt: a,
                    chem_weight: weight(a, room.floor.th, density),
                    skin: Some(skin_label(&floor_skin.outer)),
                    category: BoqCategory::Floor,
                    ..Default::default()
                });
            }
        }
    }

    // ---- ceiling / roof ------------------------------------------------------
    if let Some(ceiling) = &layout.ceiling {
        for (w, qty) in tally(&ceiling.widths) {
            let a = area(w, ceiling.panel_length, qty);
            rows.push(BoqRow {
                desc: lbl.roof.clone(),
                panel_w: Some(w),
                panel_l: Some(ceiling.panel_length),
                blank_w: Some(blank(w)),
                blank_l: Some(ceiling.panel_length),
                panel_qty: Some(qty),
                ppgi_qty: Some(qty * 2),
                thk: room.ceil_th,
                area_sqmt: a,
                chem_weight: weight(a, room.ceil_th, density),
                skin: Some(skin_label(&ceil_skin.outer)),
                category: BoqCategory::Ceiling,
                ..Default::default()
            });
        }
    }

    // ---- wall panels (outer + inner pair per width) ---------------------------
    let inner_h = if l_cut { h - room.ceil_th } else { h };
    for WallTally { w, qty, skin } in tally_walls(room, &layout, &rs, false) {
        let a = area(w, h, qty);
        rows.push(BoqRow {
            desc: lbl.wall_outer.clone(),
            panel_w: Some(w),
            panel_l: Some(h),
            blank_w: Some(blank(w)),
            blank_l: Some(h),
            panel_qty: Some(qty),
            ppgi_qty: Some(qty),
            thk: room.wall_th,
            area_sqmt: a,
            chem_weight: weight(a, room.wall_th, density),
            skin: Some(skin_label(&skin.outer)),
            ..Default::default()
        });
        rows.push(BoqRow {
            desc: lbl.wall_inner.clone(),
            panel_w: Some(w),
            panel_l: Some(inner_h),
            blank_w: Some(blank(w)),
            blank_l: Some(inner_h),
            ppgi_qty: Some(qty),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            skin: Some(skin_label(&skin.inner)),
            ..Default::default()
        });
    }

    // ---- butt joint panels -----------------------------------------------------
    for WallTally { w, qty, skin } in tally_walls(room, &layout, &rs, true) {
        let a = area(w, h, qty);
        let inner_w = w - BUTT_JOINT_INNER_DELTA;
        rows.push(BoqRow {
            desc: lbl.butt_outer.clone(),
            panel_w: Some(w),
            panel_l: Some(h),
            blank_w: Some(w + BUTT_JOINT_BLANK_ALLOWANCE),
            blank_l: Some(h),
            panel_qty: Some(qty),
            ppgi_qty: Some(qty),
            thk: room.wall_th,
            area_sqmt: a,
            chem_weight: weight(a, room.wall_th, density),
            skin: Some(skin_label(&skin.outer)),
            ..Default::default()
        });
        rows.push(BoqRow {
            desc: lbl.butt_inner.clone(),
            panel_w: Some(inner_w),
            panel_l: Some(inner_h),
            blank_w: Some(blank(inner_w)),
            blank_l: Some(inner_h),
            ppgi_qty: Some(qty),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            skin: Some(skin_label(&skin.inner)),
            ..Default::default()
        });
    }

    // ---- corner panels -----------------------------------------------------
    let mut seen_legs: Vec<Mm> = Vec::new();
    for &leg in &layout.corner_legs {
        if seen_legs.iter().any(|&l| (l - leg).abs() < 1e-6) {
            continue;
        }
        seen_legs.push(leg);
        let qty = layout.corner_legs.iter().filter(|&&l| (l - leg).abs() < 1e-6).count() as u32;
        let outer_w = leg * 2.0;
        let inner_w = if l_cut { outer_w - 2.0 * room.wall_th + CORNER_INNER_BEND } else { outer_w };
        let a = area(outer_w, h, qty);
        rows.push(BoqRow {
            desc: lbl.corner_outer.clone(),
            panel_w: Some(outer_w),
            panel_l: Some(h),
            blank_w: Some(blank(outer_w)),
            blank_l: Some(h),
            panel_qty: Some(qty),
            ppgi_qty: Some(qty),
            thk: room.wall_th,
            area_sqmt: a,
            chem_weight: weight(a, room.wall_th, density),
            skin: Some(skin_label(&rs.outer)),
            ..Default::default()
        });
        rows.push(BoqRow {
            desc: lbl.corner_inner.clone(),
            panel_w: Some(inner_w),
            panel_l: Some(inner_h),
            blank_w: Some(blank(inner_w)),
            blank_l: Some(inner_h),
            ppgi_qty: Some(qty),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            skin: Some(skin_label(&rs.inner)),
            ..Default::default()
        });
    }

    // ---- internal partitions (freestanding "Piller Panel" walls) -----------
    // A freestanding wall the estimator placed inside the room — see `Partition` in types.rs. It
    // is not part of the outline, so it opens no corner panel and does not split the floor or
    // ceiling; it is counted exactly like an ordinary wall panel pair (outer + inner, blank +40,
    // inner set back by the L cut the same as any other wall), grouped by length and thickness so
    // several identical ones print as one row with a quantity. Ported verbatim from Palen-Suite's
    // own `core/boq.ts` "internal partitions" section.
    if !room.partitions.is_empty() {
        let mut map: BTreeMap<(i64, i64), (Mm, Mm, u32, Option<PartialSkinPair>)> = BTreeMap::new();
        for seg in room.partitions.iter().flat_map(partition_segments) {
            let len = ((seg.p2.0 - seg.p1.0).hypot(seg.p2.1 - seg.p1.1)).round();
            if len < 1.0 || seg.thickness <= 0.0 {
                continue; // still being placed/typed
            }
            let key = ((len * 1000.0).round() as i64, (seg.thickness * 1000.0).round() as i64);
            map.entry(key).and_modify(|e| e.2 += 1).or_insert((len, seg.thickness, 1, seg.skin));
        }
        let mut grouped: Vec<(Mm, Mm, u32, Option<PartialSkinPair>)> = map.into_values().collect();
        grouped.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (len, th, qty, p_skin) in grouped {
            let skin = skin_of(p_skin.as_ref(), &rs);
            let a = area(len, h, qty);
            let p_inner_h = if l_cut { h - room.ceil_th } else { h };
            rows.push(BoqRow {
                desc: lbl.partition_outer.clone(),
                panel_w: Some(len),
                panel_l: Some(h),
                blank_w: Some(blank(len)),
                blank_l: Some(h),
                panel_qty: Some(qty),
                ppgi_qty: Some(qty),
                thk: th,
                area_sqmt: a,
                chem_weight: weight(a, th, density),
                skin: Some(skin_label(&skin.outer)),
                ..Default::default()
            });
            rows.push(BoqRow {
                desc: lbl.partition_inner.clone(),
                panel_w: Some(len),
                panel_l: Some(p_inner_h),
                blank_w: Some(blank(len)),
                blank_l: Some(p_inner_h),
                ppgi_qty: Some(qty),
                thk: th,
                area_sqmt: 0.0,
                chem_weight: 0.0,
                skin: Some(skin_label(&skin.inner)),
                ..Default::default()
            });
        }
    }

    // ---- door top + door assembly --------------------------------------------
    let is_standalone = room.walls.iter().find_map(|w| w.door.as_ref()).is_some_and(|d| d.standalone);
    let door_rows = door_and_door_top_rows(room, &layout, &rs, l_cut, h, density)?;
    let mut standalone_rows = Vec::new();
    if is_standalone {
        standalone_rows = door_rows;
    } else {
        rows.extend(door_rows);
    }

    let totals = totals_of(&rows);

    let block = BoqBlock {
        title: format!("{}mm ({})", room.wall_th, room.name),
        spec: format!("SPECIFICATION: {} X {} X {} MM (EXT.)", room.ext.w, room.ext.l, room.ext.h),
        rows,
        totals,
    };
    Ok((block, standalone_rows))
}

/// The door-top panel (if the wall is tall enough for one, [`has_door_top`]) and door-assembly
/// rows for `room`'s one door (the first found across its walls, matching the engine's existing
/// one-door-per-room rule) — `Ok(vec![])` if it has none. Shared by a room's own block (when the
/// door is not [`DoorSpec::standalone`]) and `build_job`'s job-wide "Shared Doors" block (when it
/// is), so the two paths can never compute a door's blanks differently.
fn door_and_door_top_rows(room: &RoomSpec, layout: &RoomLayout, rs: &SkinPair, l_cut: bool, h: Mm, density: Mm) -> Result<Vec<BoqRow>, String> {
    let lbl = room.labels.clone().unwrap_or_else(default_labels);
    let blank = |w: Mm| w + DEFAULT_BLANK_ALLOWANCE;
    let mut rows = Vec::new();

    // ---- door top ----------------------------------------------------------
    if let Some(door_top) = &layout.door_top {
        let (w, l) = (door_top.w, door_top.l);
        let top_skin = room.walls.iter().find(|w| w.door.is_some()).map(|w| skin_of(w.skin.as_ref(), rs)).unwrap_or_else(|| rs.clone());
        let a = area(w, l, 1);
        rows.push(BoqRow {
            desc: lbl.door_top_outer.clone(),
            panel_w: Some(w),
            panel_l: Some(l),
            blank_w: Some(blank(w)),
            blank_l: Some(l),
            panel_qty: Some(1),
            ppgi_qty: Some(1),
            thk: room.wall_th,
            area_sqmt: a,
            chem_weight: weight(a, room.wall_th, density),
            skin: Some(skin_label(&top_skin.outer)),
            category: BoqCategory::Door,
            ..Default::default()
        });
        let top_inner_l = if l_cut { l - room.ceil_th } else { l };
        rows.push(BoqRow {
            desc: lbl.door_top_inner.clone(),
            panel_w: Some(w),
            panel_l: Some(top_inner_l),
            blank_w: Some(blank(w)),
            blank_l: Some(top_inner_l),
            ppgi_qty: Some(1),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            skin: Some(skin_label(&top_skin.inner)),
            category: BoqCategory::Door,
            ..Default::default()
        });
    }

    // ---- door assembly -----------------------------------------------------
    if let Some(door) = room.walls.iter().find_map(|w| w.door.as_ref()) {
        let wall_th_key = room.wall_th.round() as i64;
        let off =
            door_blank_offsets(wall_th_key).ok_or_else(|| format!("No door blank preset for {wall_th_key}mm — add it to DOOR_BLANK_OFFSETS."))?;
        let door_skin = skin_of(door.skin.as_ref(), rs);
        let door_h = if layout.door_top.is_some() { door.clear_h } else { h };
        let a = area(door.module_w, door_h, 1);
        rows.push(BoqRow {
            desc: "Inner Sheet".into(),
            panel_w: Some(door.module_w),
            panel_l: Some(door_h),
            blank_w: Some(door.clear_w + off.inner_w),
            blank_l: Some(door.clear_h + off.inner_h),
            panel_qty: Some(1),
            ppgi_qty: Some(1),
            thk: room.wall_th,
            area_sqmt: a,
            chem_weight: weight(a, room.wall_th, density),
            skin: Some(skin_label(&door_skin.inner)),
            category: BoqCategory::Door,
            ..Default::default()
        });
        rows.push(BoqRow {
            desc: "Outer Sheet".into(),
            blank_w: Some(door.clear_w + off.outer_w),
            blank_l: Some(door.clear_h + off.outer_h),
            ppgi_qty: Some(1),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            skin: Some(skin_label(&door_skin.outer)),
            category: BoqCategory::Door,
            ..Default::default()
        });
        rows.push(BoqRow {
            desc: "Wallframe Vertical".into(),
            blank_w: Some(WALLFRAME_BLANK_WIDTH),
            blank_l: Some(h + WALLFRAME_VERTICAL_EXTRA),
            ppgi_qty: Some(1),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            skin: Some(skin_label(&door_skin.outer)),
            category: BoqCategory::Door,
            ..Default::default()
        });
        rows.push(BoqRow {
            desc: "Wallframe Top / Bottom".into(),
            blank_w: Some(WALLFRAME_BLANK_WIDTH),
            blank_l: Some(WALLFRAME_TOP_BOTTOM_LENGTH),
            ppgi_qty: Some(1),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            skin: Some(skin_label(&door_skin.outer)),
            category: BoqCategory::Door,
            ..Default::default()
        });
        rows.push(BoqRow {
            desc: door_label(door),
            panel_w: Some(door.clear_w),
            panel_l: Some(door.clear_h),
            thk: room.wall_th,
            area_sqmt: 0.0,
            chem_weight: 0.0,
            category: BoqCategory::Door,
            ..Default::default()
        });
    }

    Ok(rows)
}

/// The simple per-column sum every block's totals already are — shared by a single room's own
/// block and a combined group's merged rows, and by `cmd::boqpuf`'s `categories` filter when it
/// recomputes totals after dropping some rows.
pub(crate) fn totals_of(rows: &[BoqRow]) -> BoqTotals {
    rows.iter().fold(BoqTotals::default(), |t, r| BoqTotals {
        panel_qty: t.panel_qty + r.panel_qty.unwrap_or(0),
        ppgi_qty: t.ppgi_qty + r.ppgi_qty.unwrap_or(0),
        ply_qty: t.ply_qty + r.ply_qty.unwrap_or(0),
        chem_weight: t.chem_weight + r.chem_weight,
        area_sqmt: t.area_sqmt + r.area_sqmt,
    })
}

/// Every room's own BOQ block, except rooms sharing a non-empty [`RoomSpec::boq_group`] (two or
/// more of them) combine into one printed block instead — one title, one totals row, every
/// member's rows concatenated in room order. Shared-wall panels are never double-counted here:
/// that is already handled per room by [`EdgeOverride::shared`] (the owning room's wall prints
/// the panels, the other room's matching edge prints none), so combining is purely a
/// presentation step, not a geometry recomputation. A group used by only one room (or no group
/// at all) still gets its own ordinary single-room block, same as before this existed.
///
/// A door marked [`DoorSpec::standalone`] never lands in any room's own block (grouped or not):
/// its door-top + door-assembly rows are collected across every room in the job into one trailing
/// "Shared Doors" block, appended last, present only when at least one door opted in.
pub fn build_job(job: &JobSpec) -> Result<Vec<BoqBlock>, String> {
    let per_room: Vec<(Option<String>, BoqBlock, Vec<BoqRow>)> = job
        .rooms
        .iter()
        .map(|r| {
            let (block, standalone_doors) = build_room_block_and_standalone_door(r, job.density)?;
            let group = r.boq_group.as_ref().map(|g| g.trim().to_string()).filter(|g| !g.is_empty());
            Ok((group, block, standalone_doors))
        })
        .collect::<Result<_, String>>()?;

    let mut group_size: BTreeMap<&str, usize> = BTreeMap::new();
    for (group, _, _) in &per_room {
        if let Some(g) = group {
            *group_size.entry(g.as_str()).or_insert(0) += 1;
        }
    }

    let mut out = Vec::with_capacity(per_room.len() + 1);
    let mut emitted_group: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut standalone_doors: Vec<BoqRow> = Vec::new();
    for (group, block, doors) in &per_room {
        standalone_doors.extend(doors.iter().cloned());
        match group {
            Some(g) if group_size.get(g.as_str()).copied().unwrap_or(0) >= 2 => {
                if emitted_group.insert(g.clone()) {
                    let members: Vec<&BoqBlock> = per_room.iter().filter(|(gg, _, _)| gg.as_deref() == Some(g.as_str())).map(|(_, b, _)| b).collect();
                    let mut rows = Vec::new();
                    let mut names = Vec::new();
                    for b in &members {
                        rows.extend(b.rows.clone());
                        names.push(b.title.clone());
                    }
                    let totals = totals_of(&rows);
                    out.push(BoqBlock {
                        title: format!("Combined ({g}): {}", names.join(" + ")),
                        spec: format!("{} rooms combined under BOQ group \"{g}\"", members.len()),
                        rows,
                        totals,
                    });
                }
                // else: a later member of an already-emitted group — nothing more to push.
            }
            _ => out.push(block.clone()),
        }
    }
    if !standalone_doors.is_empty() {
        // Each door contributes exactly one "Inner Sheet" row (door-top rows don't), so that's
        // the real door count for the spec line.
        let door_count = standalone_doors.iter().filter(|r| r.desc == "Inner Sheet").count().max(1);
        out.push(BoqBlock {
            title: "Shared Doors".into(),
            spec: format!("{door_count} door(s) on walls shared between rooms"),
            totals: totals_of(&standalone_doors),
            rows: standalone_doors,
        });
    }
    Ok(out)
}
