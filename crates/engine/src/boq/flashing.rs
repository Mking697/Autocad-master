//! Flashing — the folded strips that close a room's joints (ported from the owner's
//! `Palen-Suite` repo's `core/flashing.ts`). A separate purchase from the panels, bought by the
//! running metre, so it is totalled on its own and never joins the panel counts.
//!
//! Shop rules: running metre = 2 x (extW + extL); width = wall thickness + 2; three types fitted
//! on every job (inner, outer, U); a butt joint adds one wall height of inner and one of outer
//! at that joint; an open wall end (handed to a neighbouring room) closes the same way — a plain
//! rectangular room gets inner only, a shaped room (L, U, stepped) gets inner and outer.

use super::plan::compile_walls;
use super::rules::{FLASHING_PROFILE_INNER, FLASHING_PROFILE_OUTER, default_skin, round2, u_flashing_profile};
use super::types::{ExtraFlashing, JobSpec, Mm, RoomSpec, SkinSpec};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FlashingKind {
    Inner,
    Outer,
    U,
    Extra,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashingRow {
    pub kind: FlashingKind,
    pub source: &'static str,
    pub label: String,
    pub profile: String,
    pub width: Mm,
    pub material: String,
    pub thickness: f64,
    pub rmtr: f64,
    pub rmtr_text: String,
    pub note: String,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomFlashing {
    pub room: String,
    pub rows: Vec<FlashingRow>,
    pub total_rmtr: f64,
    pub total_rmtr_text: String,
}

/// The two kinds of wall end that need closing with a strip rather than a panel: a butt joint
/// (two walls meet, one through the other) and an open end (this room hands the wall to its
/// neighbour). Only meaningful when the room states its `outline` — a room given `walls`
/// directly (no outline) is assumed to have neither (`{0, 0}`), same as the source engine.
pub fn junctions(room: &RoomSpec) -> Result<(u32, u32), String> {
    let Some(outline) = &room.outline else { return Ok((0, 0)) };
    let walls = compile_walls(outline).map_err(|e| e.to_string())?;
    let butts = walls.iter().fold(0u32, |n, w| n + u32::from(w.butt_start) + u32::from(w.butt_end));

    let n = outline.points.len();
    let empty = super::types::EdgeOverride::default();
    let owned = |i: usize| !outline.edges.get(&((i + n) % n)).unwrap_or(&empty).shared;

    let mut opens = 0u32;
    for v in 0..n {
        let before = owned((v + n - 1) % n);
        let after = owned(v);
        if before != after {
            opens += 1;
        }
    }
    Ok((butts, opens))
}

pub fn room_flashing(room: &RoomSpec) -> Result<RoomFlashing, String> {
    let skin: SkinSpec = room.flashing_skin.clone().unwrap_or_else(default_skin);
    let perimeter = 2.0 * (room.ext.w + room.ext.l);
    let (butts, opens) = junctions(room)?;
    let extra = f64::from(butts) * room.ext.h;
    let shaped = room.outline.as_ref().map(|o| o.points.len()).unwrap_or(4) > 4;
    let vertical = f64::from(opens) * room.ext.h;
    let width = room.wall_th + 2.0;
    let m = |mm: Mm| mm / 1000.0;
    let perimeter_note = format!("2 x ({} + {}) mm", room.ext.w, room.ext.l);
    let butt_note = if butts > 0 { format!(" + {butts} butt joint{} x {} mm", if butts > 1 { "s" } else { "" }, room.ext.h) } else { String::new() };
    let open_note = if opens > 0 { format!(" + {opens} open end{} x {} mm", if opens > 1 { "s" } else { "" }, room.ext.h) } else { String::new() };

    let row = |kind: FlashingKind, profile: &str, length_mm: Mm, note: String| FlashingRow {
        kind,
        source: "rule",
        label: match kind {
            FlashingKind::Inner => "Inner Flashing",
            FlashingKind::Outer => "Outer Flashing",
            FlashingKind::U => "U Flashing",
            FlashingKind::Extra => "",
        }
        .to_string(),
        profile: profile.to_string(),
        width,
        material: skin.material.clone(),
        thickness: skin.thickness,
        rmtr: m(length_mm),
        rmtr_text: format!("{:.2}", round2(m(length_mm))),
        note,
    };

    let mut rows = vec![
        row(FlashingKind::Inner, FLASHING_PROFILE_INNER, perimeter + extra + vertical, format!("{perimeter_note}{butt_note}{open_note}")),
        row(
            FlashingKind::Outer,
            FLASHING_PROFILE_OUTER,
            perimeter + extra + if shaped { vertical } else { 0.0 },
            format!("{perimeter_note}{butt_note}{}", if shaped { open_note.as_str() } else { "" }),
        ),
        row(FlashingKind::U, &u_flashing_profile(room.wall_th), perimeter, perimeter_note.clone()),
    ];

    for x in &room.extra_flashing {
        if x.length <= 0.0 {
            continue;
        }
        rows.push(FlashingRow {
            kind: FlashingKind::Extra,
            source: "typed",
            label: x.r#type.clone(),
            profile: "—".into(),
            width: x.width,
            material: x.material.clone(),
            thickness: x.thickness,
            rmtr: m(x.length),
            rmtr_text: format!("{:.2}", round2(m(x.length))),
            note: "added by hand".into(),
        });
    }

    let total_rmtr: f64 = rows.iter().map(|r| r.rmtr).sum();
    Ok(RoomFlashing { room: room.name.clone(), rows, total_rmtr, total_rmtr_text: format!("{:.2}", round2(total_rmtr)) })
}

pub struct JobFlashing {
    pub rooms: Vec<RoomFlashing>,
    pub total_rmtr: f64,
    pub total_rmtr_text: String,
}

pub fn job_flashing(job: &JobSpec) -> Result<JobFlashing, String> {
    let rooms: Vec<RoomFlashing> = job.rooms.iter().map(room_flashing).collect::<Result<_, _>>()?;
    let total_rmtr: f64 = rooms.iter().map(|r| r.total_rmtr).sum();
    Ok(JobFlashing { rooms, total_rmtr, total_rmtr_text: format!("{:.2}", round2(total_rmtr)) })
}

#[allow(dead_code)]
pub type ExtraFlashingAlias = ExtraFlashing;
