//! PUF sandwich-panel fabrication BOQ engine — a port of the owner's own `Palen-Suite`
//! ("Panel Suite") repository's `core/` engine, which computes cold-room (freezer/chiller/ante/
//! ambient) sheet-fabrication Bills of Quantities from a room's wall-panel layout. Every formula
//! here is reverse-engineered there from real production BOQ sheets; see each submodule's own
//! doc comment for the shop citation behind its rule.
//!
//! This module is pure computation (no engine `Session`, no entities) so it is independently
//! testable; `crate::cmd::boq` (added in a later slice) wires it to a `BOQ` command that reads a
//! room's geometry from the drawing and inserts the result as a [`cadcraft_doc::Table`] / exports
//! it as a workbook.

pub mod build;
pub mod flashing;
pub mod from_drawing;
pub mod layout;
pub mod line_trace;
pub mod plan;
pub mod rules;
pub mod split;
pub mod types;

pub(crate) use build::totals_of;
pub use build::{build_job, build_room_block};
pub use flashing::{JobFlashing, RoomFlashing, job_flashing, room_flashing};
pub use from_drawing::{
    DrawingRoomParams, FromDrawingError, default_door_attribs, default_flashing_attribs, default_meta_attribs, room_from_drawing,
};
pub use layout::{RoomLayout, layout_room};
pub use line_trace::{LineTraceError, polygon_from_lines};
pub use plan::{PlanError, compile_walls};
pub use types::*;

#[cfg(test)]
mod verify {
    //! Regression against job HI-15191 (Freezer + Ante room), transcribed by the owner's own
    //! `Palen-Suite` repo's `core/verify/hi-15191.expected.ts` from a real production BOQ sheet.
    //! The printed sheet's floor row sizes the puf slab to the room's *external* envelope (the
    //! shop says that is wrong — the floor sits inside the walls, never under them), so this
    //! engine's own `ruleTotals` figures (not the sheet's `totals`) are what's asserted here,
    //! exactly as the source repo's own verifier distinguishes the two.

    use super::*;
    use std::collections::BTreeMap;

    fn door() -> DoorSpec {
        DoorSpec { label: "Flush Door (LHS) PP".into(), clear_w: 860.0, clear_h: 1980.0, module_w: 1180.0, ..Default::default() }
    }

    fn freezer_room() -> RoomSpec {
        let mut edges = BTreeMap::new();
        edges.insert(0, EdgeOverride { id: Some("N".into()), door: Some(door()), ..Default::default() });
        edges.insert(1, EdgeOverride { id: Some("E".into()), ..Default::default() });
        edges.insert(2, EdgeOverride { id: Some("S".into()), ..Default::default() });
        edges.insert(3, EdgeOverride { id: Some("W".into()), ..Default::default() });
        let outline = plan::rect(3050.0, 4575.0, edges);
        let walls = compile_walls(&outline).expect("the freezer outline compiles");
        RoomSpec {
            name: "Freezer Room".into(),
            ext: RoomExt { w: 3050.0, l: 4575.0, h: 2590.0 },
            wall_th: 120.0,
            ceil_th: 120.0,
            floor: FloorSpec { kind: FloorKind::PufSlab, th: 100.0, desc: "Puf Slab With Single Layer Tarfelt.".into(), ..Default::default() },
            module: 1180.0,
            corner_leg: 300.0,
            min_panel_width: 150.0,
            max_split_pieces: 2,
            labels: Some(RoomLabels {
                wall_outer: "Wall Panels (Outer)".into(),
                wall_inner: "Wall Panels (Inner)".into(),
                ..rules::default_labels()
            }),
            outline: Some(outline),
            walls,
            ceiling: CeilingSpec {
                fitted: true,
                split_axis: SplitAxis::L,
                w_ends: [EndKind::Own, EndKind::Own],
                l_ends: [EndKind::Own, EndKind::Own],
                skin: None,
            },
            ..Default::default()
        }
    }

    fn ante_room() -> RoomSpec {
        let mut edges = BTreeMap::new();
        edges.insert(0, EdgeOverride { shared: true, ..Default::default() });
        edges.insert(1, EdgeOverride { id: Some("E".into()), ..Default::default() });
        edges.insert(2, EdgeOverride { id: Some("S".into()), door: Some(door()), ..Default::default() });
        edges.insert(3, EdgeOverride { id: Some("W".into()), ..Default::default() });
        let outline = plan::rect(3050.0, 1525.0, edges);
        let walls = compile_walls(&outline).expect("the ante outline compiles");
        RoomSpec {
            name: "Ante Room".into(),
            ext: RoomExt { w: 3050.0, l: 1525.0, h: 2590.0 },
            wall_th: 60.0,
            ceil_th: 60.0,
            floor: FloorSpec { kind: FloorKind::PufSlab, th: 60.0, desc: "Puf Slab With Single Layer Tarfelt.".into(), ..Default::default() },
            module: 1180.0,
            corner_leg: 300.0,
            min_panel_width: 150.0,
            max_split_pieces: 2,
            labels: Some(RoomLabels {
                wall_outer: "Wall Panels (Outer)".into(),
                wall_inner: "Wall Panels (Inner)".into(),
                ..rules::default_labels()
            }),
            outline: Some(outline),
            walls,
            ceiling: CeilingSpec {
                fitted: true,
                split_axis: SplitAxis::L,
                w_ends: [EndKind::Own, EndKind::Own],
                l_ends: [EndKind::Own, EndKind::Shared],
                skin: None,
            },
            ..Default::default()
        }
    }

    #[test]
    fn hi_15191_freezer_room_matches_the_engine_s_own_rule_totals() {
        let block = build_room_block(&freezer_room(), 40.0).expect("builds");
        assert_eq!(block.totals.panel_qty, 23);
        assert_eq!(block.totals.ppgi_qty, 46);
        assert!((block.totals.chem_weight - 300.97).abs() < 0.1, "{}", block.totals.chem_weight);
        assert!((block.totals.area_sqmt - 64.73).abs() < 0.1, "{}", block.totals.area_sqmt);

        // The 1180+1270 wall run splits 635/635 (a sliver balance, module given back) — the
        // recurring pair the source repo's own `split.rs` doc comment calls out by name.
        assert!(block.rows.iter().any(|r| r.desc.contains("Outer") && r.panel_w == Some(635.0) && r.panel_qty == Some(4)), "{:?}", block.rows);
    }

    #[test]
    fn hi_15191_ante_room_matches_the_engine_s_own_rule_totals() {
        let block = build_room_block(&ante_room(), 40.0).expect("builds");
        assert_eq!(block.totals.panel_qty, 12);
        assert_eq!(block.totals.ppgi_qty, 24);
        assert!((block.totals.chem_weight - 58.96).abs() < 0.1, "{}", block.totals.chem_weight);
        assert!((block.totals.area_sqmt - 24.57).abs() < 0.1, "{}", block.totals.area_sqmt);
        // The shared edge (edge 0) drops the room to 3 walls, and the 613+613 sliver pair from
        // the ante room's own 1273 run.
        assert!(block.rows.iter().any(|r| r.desc.contains("Outer") && r.panel_w == Some(613.0) && r.panel_qty == Some(4)), "{:?}", block.rows);
    }

    #[test]
    fn a_job_of_both_rooms_builds_both_blocks() {
        let job = JobSpec { job_no: "HI-15191".into(), density: 40.0, rooms: vec![freezer_room(), ante_room()] };
        let blocks = build_job(&job).expect("builds");
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].title, "120mm (Freezer Room)");
        assert_eq!(blocks[1].title, "60mm (Ante Room)");
    }

    #[test]
    fn hostile_room_with_no_door_preset_thickness_errors_not_panics() {
        let mut room = freezer_room();
        room.wall_th = 77.0; // no DOOR_BLANK_OFFSETS entry at 77mm
        assert!(build_room_block(&room, 40.0).is_err());
    }

    #[test]
    fn a_job_of_two_rooms_sharing_a_boq_group_combines_into_one_block_not_two() {
        let mut freezer = freezer_room();
        let mut ante = ante_room();
        freezer.boq_group = Some("HI-15191".into());
        ante.boq_group = Some("HI-15191".into());
        let job = JobSpec { job_no: "HI-15191".into(), density: 40.0, rooms: vec![freezer, ante] };
        let blocks = build_job(&job).expect("builds");
        assert_eq!(blocks.len(), 1, "two grouped rooms combine into one block: {blocks:?}");
        let combined = &blocks[0];
        // The combined totals are exactly the sum of the two rooms' own known-good totals
        // (`hi_15191_freezer_room_matches_the_engine_s_own_rule_totals` /
        // `hi_15191_ante_room_matches_the_engine_s_own_rule_totals`) — grouping never recomputes
        // geometry, it only concatenates rows that were already correct (shared-wall panels
        // already excluded per room by `EdgeOverride::shared`, not by anything grouping adds).
        assert_eq!(combined.totals.panel_qty, 23 + 12);
        assert_eq!(combined.totals.ppgi_qty, 46 + 24);
        assert!((combined.totals.chem_weight - (300.97 + 58.96)).abs() < 0.2, "{}", combined.totals.chem_weight);
    }

    #[test]
    fn rooms_without_a_shared_boq_group_each_keep_their_own_separate_block() {
        let job = JobSpec { job_no: "HI-15191".into(), density: 40.0, rooms: vec![freezer_room(), ante_room()] };
        let blocks = build_job(&job).expect("builds");
        assert_eq!(blocks.len(), 2, "no boq_group set on either room: unchanged, two separate blocks");
    }

    #[test]
    fn a_boq_group_used_by_only_one_room_does_not_combine_anything() {
        let mut freezer = freezer_room();
        freezer.boq_group = Some("SOLO".into());
        let job = JobSpec { job_no: "HI-15191".into(), density: 40.0, rooms: vec![freezer, ante_room()] };
        let blocks = build_job(&job).expect("builds");
        assert_eq!(blocks.len(), 2, "a group with only one member is just that room's own block");
    }

    #[test]
    fn a_non_standalone_door_builds_exactly_as_before_no_shared_doors_block() {
        let job = JobSpec { job_no: "HI-15191".into(), density: 40.0, rooms: vec![freezer_room(), ante_room()] };
        let blocks = build_job(&job).expect("builds");
        assert!(!blocks.iter().any(|b| b.title == "Shared Doors"), "{blocks:?}");
        assert_eq!(blocks[0].totals.panel_qty, 23); // unchanged from hi_15191_freezer_room_matches...
    }

    #[test]
    fn a_standalone_door_moves_out_of_its_room_into_its_own_shared_doors_block() {
        let mut freezer = freezer_room();
        // The freezer's door (edge "N") sits on a wall shared with another, unmodelled room —
        // mark it standalone so it gets its own block instead of inflating the freezer's own.
        for w in &mut freezer.walls {
            if let Some(d) = &mut w.door {
                d.standalone = true;
            }
        }
        let job = JobSpec { job_no: "HI-15191".into(), density: 40.0, rooms: vec![freezer, ante_room()] };
        let blocks = build_job(&job).expect("builds");
        assert_eq!(blocks.len(), 3, "freezer + ante + Shared Doors: {blocks:?}");
        let freezer_block = &blocks[0];
        let ante_block = &blocks[1];
        let doors_block = blocks.iter().find(|b| b.title == "Shared Doors").expect("a Shared Doors block exists");

        // Nothing lost or double-counted: the door's own room drops exactly what the new block
        // gained (ante room, which never had this door, is untouched either way).
        assert_eq!(freezer_block.totals.panel_qty + doors_block.totals.panel_qty, 23);
        assert_eq!(freezer_block.totals.ppgi_qty + doors_block.totals.ppgi_qty, 46);
        assert_eq!(ante_block.totals.panel_qty, 12);

        assert!(doors_block.rows.iter().any(|r| r.desc == "Inner Sheet"), "{:?}", doors_block.rows);
        assert!(!freezer_block.rows.iter().any(|r| r.desc == "Inner Sheet"), "{:?}", freezer_block.rows);
        assert_eq!(doors_block.spec, "1 door(s) on walls shared between rooms");
    }
}
