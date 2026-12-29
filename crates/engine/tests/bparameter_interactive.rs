//! Engine-only Linear placement: real prompt input/preview and saved DXF data.
//! Pending authoring participates in save/close/recovery without mutating editor geometry.
//! The same bottom section covers Rotation's own canvas-placement machine (`bparameter.rotation`,
//! `RotationParameterM`), paired with BACTIONTOOL's already-interactive Rotate selection.
use std::sync::Arc;

use cadcraft_doc::dynblock::{self, GripPart, ParameterKind};
use cadcraft_doc::{Drawing, EntityKind, Handle};
use cadcraft_engine::{EngineError, Input, Session};
use cadcraft_geom::Vec2;
use serde_json::json;

fn editor() -> Session {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [8, 0]]})).unwrap();
    s.execute("block", &json!({"name": "PLACE", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("bedit", &json!({"name": "PLACE"})).unwrap();
    s
}

fn pending(s: &Session) -> String {
    let be = s.state().unwrap().block_edit.as_ref().unwrap();
    format!("{:?}/{:?}", be.pending_param, be.pending_action)
}

fn assert_unchanged(s: &Session, before: &Arc<Drawing>, authoring: &str) {
    assert!(Arc::ptr_eq(before, &s.state().unwrap().doc));
    assert_eq!(pending(s), authoring);
}

fn assert_linear(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "PLACE").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert!(block.actions.is_empty());
    let ParameterKind::Linear { base, end, label, description, from_midpoint, .. } = &block.parameters[0].kind else {
        panic!("expected Linear");
    };
    assert_eq!((base.x, base.y, end.x, end.y), (1.0, 2.0, 7.0, 5.0));
    assert_eq!(label, "Distance1");
    assert_eq!(description, "");
    assert!(!from_midpoint);
}

#[test]
fn cmdline_two_points_preview_and_saved_parameter_use_json_defaults() {
    let mut s = editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.cmdline("BPARAMETER").unwrap();
    let first = s.current_prompt().expect("first point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert!(s.preview(Vec2::new(3.0, 4.0)).is_empty());
    s.cmdline("1,2").unwrap();
    let second = s.current_prompt().expect("second point prompt");
    assert!(second.accept.point && second.accept.enter);
    assert_eq!(second.base, Some(Vec2::new(1.0, 2.0)));
    for cursor in [Vec2::new(4.0, 3.0), Vec2::new(7.0, 5.0)] {
        let preview = s.preview(cursor);
        assert_eq!(preview.len(), 1);
        let EntityKind::Line(line) = &preview[0].kind else { panic!("expected rubber band") };
        assert_eq!(line.a.xy(), Vec2::new(1.0, 2.0));
        assert_eq!(line.b.xy(), cursor);
        assert_unchanged(&s, &before, &authoring);
    }
    s.cmdline("@6,3").unwrap();
    assert!(s.running.is_none());
    assert!(s.preview(Vec2::ZERO).is_empty());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_linear(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_linear(&reopened);
}

#[test]
fn menu_start_accepts_canvas_point_inputs() {
    let mut s = editor();
    s.start("bparameter").unwrap();
    s.input(Input::Point(Vec2::new(1.0, 2.0))).unwrap();
    s.input(Input::Point(Vec2::new(7.0, 5.0))).unwrap();
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_linear(s.doc().unwrap());
}

#[test]
fn escape_and_enter_at_either_stage_preserve_existing_parameter_and_action() {
    for second_stage in [false, true] {
        for escape in [false, true] {
            let mut s = editor();
            s.execute("bparameter", &json!({"type": "xy", "base": [0, 0], "end": [8, 0], "label": "Kept"})).unwrap();
            let handle = s.doc().unwrap().model.iter().next().unwrap().handle.hex();
            s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
            let before = s.state().unwrap().doc.clone();
            let authoring = pending(&s);
            s.start("bparameter").unwrap();
            if second_stage {
                s.cmdline("1,2").unwrap();
                assert_eq!(s.preview(Vec2::new(5.0, 6.0)).len(), 1);
            }
            assert_unchanged(&s, &before, &authoring);
            if escape {
                s.cancel();
            } else {
                s.cmdline("").unwrap();
            }
            assert!(s.running.is_none());
            assert!(s.preview(Vec2::ZERO).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
}

#[test]
fn same_point_reprompts_without_mutation_then_accepts_retry() {
    let mut s = editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.cmdline("bparameter 1,2").unwrap();
    s.cmdline("1,2").unwrap();
    assert!(s.running.is_some());
    assert_eq!(s.current_prompt().unwrap().base, Some(Vec2::new(1.0, 2.0)));
    assert_unchanged(&s, &before, &authoring);
    s.cmdline("7,5").unwrap();
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_linear(s.doc().unwrap());
}

#[test]
fn nonfinite_canvas_points_and_previews_are_rejected_without_poisoning_stage() {
    let mut s = editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter").unwrap();
    for second_stage in [false, true] {
        if second_stage {
            s.input(Input::Point(Vec2::new(1.0, 2.0))).unwrap();
        }
        let base = s.current_prompt().unwrap().base;
        for point in [Vec2::new(f64::NAN, 0.0), Vec2::new(0.0, f64::INFINITY), Vec2::new(f64::NEG_INFINITY, 2.0)] {
            let result = s.input(Input::Point(point));
            assert!(!matches!(result, Err(EngineError::Internal(..))));
            assert!(s.running.is_some());
            assert_eq!(s.current_prompt().unwrap().base, base);
            assert!(s.preview(point).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
    s.cancel();
    assert_unchanged(&s, &before, &authoring);
}

#[test]
fn outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter"), s.cmdline("BPARAMETER")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))));
    }
    assert!(matches!(s.execute("bparameter", &json!({"base": [1, 2], "end": [7, 5]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn programmatic_json_stays_immediate_and_requires_points() {
    let mut s = editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    for params in [json!({}), json!({"base": [1, 2]}), json!({"base": [1, 2], "end": [1, 2]})] {
        assert!(matches!(s.execute("bparameter", &params), Err(EngineError::BadParams { .. })));
        assert!(s.running.is_none());
        assert_unchanged(&s, &before, &authoring);
    }
    assert_eq!(s.execute("bparameter", &json!({"base": [1, 2], "end": [7, 5]})).unwrap(), json!({"node": 1}));
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_linear(s.doc().unwrap());
}

#[test]
fn pending_authoring_tracks_successful_save_not_option_presence() {
    let mut s = editor();
    assert!(!s.state().unwrap().block_unsaved());
    let before = s.state().unwrap().doc.clone();
    s.cmdline("bparameter 1,2 7,5").unwrap();
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    assert!(s.state().unwrap().block_unsaved(), "parameter-only change must enable saving");
    s.execute("bsave", &json!({})).unwrap();
    assert!(!s.state().unwrap().block_unsaved(), "saved pending options remain present but clean");
    s.execute("bparameter", &json!({"base": [1, 2], "end": [7, 5]})).unwrap();
    assert!(!s.state().unwrap().block_unsaved(), "identical authoring matches the saved snapshot");
    let handle = s.doc().unwrap().model.iter().next().unwrap().handle.hex();
    s.execute("bactiontool", &json!({"type": "scale", "handles": [handle]})).unwrap();
    assert!(s.state().unwrap().block_unsaved(), "action-only change after BSAVE is dirty");
    s.execute("bsave", &json!({})).unwrap();
    assert!(!s.state().unwrap().block_unsaved());
    let saved = pending(&s);
    for second_stage in [false, true] {
        s.start("bparameter").unwrap();
        if second_stage {
            s.cmdline("1,2").unwrap();
        }
        s.cancel();
        assert_eq!(pending(&s), saved);
        assert!(!s.state().unwrap().block_unsaved(), "cancelled placement stays clean");
    }
    s.execute("bparameter", &json!({"base": [1, 2], "end": [7, 5]})).unwrap();
    assert!(s.state().unwrap().block_unsaved(), "redefinition clears the saved action");
    s.execute("bsave", &json!({})).unwrap();
    assert!(!s.state().unwrap().block_unsaved());
    s.execute("bparameter", &json!({"base": [2, 2], "end": [9, 5]})).unwrap();
    assert!(s.state().unwrap().block_unsaved(), "later parameter changes dirty again");
    s.execute("bactiontool", &json!({"type": "move", "handles": [handle]})).unwrap();
    let host = s.state().unwrap().drawing().clone();
    let saved_doc = s.state().unwrap().block_edit.as_ref().unwrap().saved.clone();
    let authoring = pending(&s);
    let result = s.execute("bsave", &json!({}));
    assert!(result.is_err_and(|e| !matches!(e, EngineError::Internal(..)) && e.to_string().contains("doesn't pair")));
    assert!(s.state().unwrap().block_unsaved(), "failed save must not advance saved authoring");
    assert!(Arc::ptr_eq(&host, s.state().unwrap().drawing()));
    assert!(Arc::ptr_eq(&saved_doc, &s.state().unwrap().block_edit.as_ref().unwrap().saved));
    assert_eq!(pending(&s), authoring);
}

#[test]
fn pending_parameter_bclose_prompts_or_json_saves_through_real_dxf() {
    for interactive in [true, false] {
        let mut s = editor();
        s.cmdline("bparameter 1,2 7,5").unwrap();
        if interactive {
            s.cmdline("BCLOSE").unwrap();
            assert!(s.running.is_some(), "pending-only authoring must not silently close");
            let prompt = s.current_prompt().expect("save question");
            assert_eq!(prompt.match_keyword("Y").as_deref(), Some("Yes"));
            s.cmdline("Y").unwrap();
        } else {
            assert_eq!(s.execute("bclose", &json!({"save": true})).unwrap(), json!({"block": "PLACE", "saved": true}));
        }
        assert!(s.state().unwrap().block_edit.is_none());
        let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
        assert_linear(&cadcraft_io::read_dxf(bytes.as_bytes()).unwrap());
    }
}

#[test]
fn recovery_snapshot_keeps_pending_authoring_without_mutating_live_state() {
    for add_action_after_save in [false, true] {
        let mut s = editor();
        s.cmdline("bparameter 1,2 7,5").unwrap();
        if add_action_after_save {
            s.execute("bsave", &json!({})).unwrap();
            let handle = s.doc().unwrap().model.iter().next().unwrap().handle.hex();
            s.execute("bactiontool", &json!({"type": "scale", "handles": [handle]})).unwrap();
        }
        let st = s.state().unwrap();
        let editor_doc = st.doc.clone();
        let host = st.drawing().clone();
        let saved = st.saved.clone();
        let be_saved = st.block_edit.as_ref().unwrap().saved.clone();
        let authoring = pending(&s);
        let flags = (st.block_unsaved(), st.is_dirty(), st.revision, st.undo.len(), st.redo.len());
        let host_undo = st.block_edit.as_ref().unwrap().host.undo.len();
        let snapshot = st.recovery_drawing().unwrap();
        let st = s.state().unwrap();
        assert_unchanged(&s, &editor_doc, &authoring);
        assert!(Arc::ptr_eq(&host, st.drawing()));
        assert!(Arc::ptr_eq(&saved, &st.saved));
        assert!(Arc::ptr_eq(&be_saved, &st.block_edit.as_ref().unwrap().saved));
        assert_eq!(st.block_editor(), Some("PLACE"));
        assert_eq!(flags, (st.block_unsaved(), st.is_dirty(), st.revision, st.undo.len(), st.redo.len()));
        assert_eq!(host_undo, st.block_edit.as_ref().unwrap().host.undo.len());
        let bytes = cadcraft_io::write_dxf(&snapshot);
        let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
        if add_action_after_save {
            let block = dynblock::dynamic_block(&reopened, "PLACE").expect("recover parameter plus new action");
            assert_eq!(block.parameters.len(), 1);
            assert_eq!(block.actions.len(), 1);
            assert!(matches!(block.actions[0].kind, dynblock::ActionKind::Scale { .. }));
        } else {
            assert_linear(&reopened);
        }
    }
}

#[test]
fn pending_authoring_survives_saveas_and_repeated_graph_regeneration() {
    let mut s = editor();
    s.cmdline("bparameter 1,2 7,5").unwrap();
    let handle = s.doc().unwrap().model.iter().next().unwrap().handle.hex();
    s.execute("bactiontool", &json!({"type": "scale", "handles": [handle]})).unwrap();
    s.execute("bsaveas", &json!({"name": "COPY"})).unwrap();
    assert!(!s.state().unwrap().block_unsaved());
    assert_eq!(s.state().unwrap().block_editor(), Some("COPY"));
    s.execute("bsave", &json!({})).unwrap();
    s.execute("line", &json!({"points": [[0, 1], [8, 1]]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    assert!(!s.state().unwrap().block_unsaved());
    s.execute("bclose", &json!({})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert!(dynblock::dynamic_block(&reopened, "PLACE").is_none());
    let block = dynblock::dynamic_block(&reopened, "COPY").unwrap();
    assert_eq!((block.parameters.len(), block.actions.len()), (1, 1));
    assert_eq!(reopened.block("COPY").unwrap().entities.len(), 2);
    assert_eq!(block.actions[0].selection.len(), 1);
    assert!(reopened.block("COPY").unwrap().entities.get(block.actions[0].selection[0]).is_some(), "action selection remaps on reopen");
}

#[test]
fn current_drawing_pending_authoring_recovers_and_saves_under_model_record() {
    use cadcraft_engine::blockedit::CURRENT_DRAWING;
    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], [8, 0]]})).unwrap();
    s.execute("bedit", &json!({"name": CURRENT_DRAWING})).unwrap();
    let editor_doc = s.state().unwrap().doc.clone();
    let host = s.state().unwrap().drawing().clone();
    s.cmdline("bparameter 1,2 7,5").unwrap();
    let snapshot = s.state().unwrap().recovery_drawing().unwrap();
    assert!(Arc::ptr_eq(&editor_doc, &s.state().unwrap().doc));
    assert!(Arc::ptr_eq(&host, s.state().unwrap().drawing()));
    assert!(s.state().unwrap().block_unsaved());
    assert!(dynblock::dynamic_block(&snapshot, "*Model_Space").is_some());
    assert!(s.execute("bsaveas", &json!({"name": "COPY"})).is_err());
    s.execute("bsave", &json!({})).unwrap();
    assert!(!s.state().unwrap().block_unsaved());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let block = dynblock::dynamic_block(&reopened, "*Model_Space").unwrap();
    assert_eq!((block.parameters.len(), block.actions.len()), (1, 0));
    assert!(reopened.block(CURRENT_DRAWING).is_none());
    assert_eq!(reopened.model.len(), 1);
}

// ---------------------------------------------------------------------------------------------
// Rotation canvas placement (`bparameter.rotation`, `RotationParameterM`), paired with
// BACTIONTOOL's already-interactive Rotate selection (`SelectOnlyActionM`).
// ---------------------------------------------------------------------------------------------

/// Two lines: an unselected leaf (0,0)-(2,0) and a swing line (2,0)-(2,1) that a Rotate action
/// will later pick, inside a fresh block whose reference sits away from the origin so dragging
/// its grips is unambiguous. Mirrors `bactiontool_interactive.rs`'s own `editor`/`swing` fixture.
fn rotation_editor() -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    s.execute("block", &json!({"name": "SWING", "base": [0, 0], "handles": [a["handles"][0], b["handles"][0]], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "SWING", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "SWING"})).unwrap();
    s
}

fn rotation_swing(s: &Session) -> Handle {
    s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle
}

fn assert_rotation_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "SWING").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert_eq!(block.actions.len(), 1);
    let ParameterKind::Rotation { base, end, label, description, .. } = &block.parameters[0].kind else {
        panic!("expected Rotation");
    };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
    assert_eq!(label, "Angle1");
    assert_eq!(description, "");
    assert!(matches!(block.actions[0].kind, dynblock::ActionKind::Rotate { .. }));
    assert_eq!(block.actions[0].selection.len(), 1);
}

#[test]
fn rotation_menu_start_two_points_preview_and_saved_parameter_use_json_defaults() {
    let mut s = rotation_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.rotation").unwrap();
    let first = s.current_prompt().expect("first point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert_eq!(first.message, "Specify base point of Rotation parameter");
    assert!(s.preview(Vec2::new(3.0, 4.0)).is_empty());
    s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
    let second = s.current_prompt().expect("second point prompt");
    assert!(second.accept.point && second.accept.enter);
    assert_eq!(second.base, Some(Vec2::ZERO));
    assert_eq!(second.message, "Specify radius point of Rotation parameter");
    for cursor in [Vec2::new(1.0, 1.0), Vec2::new(2.0, 0.0)] {
        let preview = s.preview(cursor);
        assert_eq!(preview.len(), 1);
        let EntityKind::Line(line) = &preview[0].kind else { panic!("expected rubber band") };
        assert_eq!(line.a.xy(), Vec2::ZERO);
        assert_eq!(line.b.xy(), cursor);
        assert_unchanged(&s, &before, &authoring);
    }
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());
    assert!(s.preview(Vec2::ZERO).is_empty());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    assert!(matches!(be.pending_param, Some(cadcraft_engine::blockedit::PendingParam::Rotation(_))));
}

/// The full arc: canvas-placed Rotation parameter paired with BACTIONTOOL's already-interactive
/// Rotate selection (no frame stage, unlike Stretch), a real BSAVE/BCLOSE, a real
/// `cadcraft_io::write_dxf`/`read_dxf` byte round trip, and a real grip drag on the reopened
/// reference proving the selected swing line actually rotates while the leaf line does not.
#[test]
fn rotation_canvas_placement_pairs_with_interactive_rotate_round_trips_and_drags_real_geometry() {
    let mut s = rotation_editor();
    s.start("bparameter.rotation").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());

    // BACTIONTOOL's interactive factory now offers Rotate selection for the pending Rotation
    // parameter (`SelectOnlyActionM::new("rotate")`): only a selection, no frame stage.
    s.set_selection(Vec::new());
    s.cmdline("BACTIONTOOL").expect("interactive select-only Rotate action tool starts");
    assert!(s.current_prompt().unwrap().accept.select);
    let swing = rotation_swing(&s);
    s.cmdline("W 1.5,-0.5 2.5,1.5").unwrap();
    assert_eq!(s.selection(), vec![swing]);
    s.cmdline("").unwrap();
    assert!(s.running.is_none(), "Enter after a nonempty pick finishes at once (no frame stage)");
    let be = s.state().unwrap().block_edit.clone().unwrap();
    assert!(matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Rotate(_))));
    assert!(s.selection().is_empty(), "picked objects don't stay selected after the action tool finishes");

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_rotation_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_rotation_saved(&reopened);

    // A 90-degree drag of the rotation grip (radius 2, base at the origin) about the block's
    // own base point: the selected swing line (2,0)-(2,1) turns to (0,2)-(-1,2); the unselected
    // leaf line (0,0)-(2,0) stays exactly put.
    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    let grips = dynblock::grips(&reopened, reference);
    let end_grip = grips.iter().find(|g| g.part == GripPart::End).expect("the rotation grip is shown");
    // The reference sits at world (100,0) (`rotation_editor`'s own INSERT), so the grip's own
    // world position is the parameter base/radius point offset by that insertion point.
    dynblock::drag_grip(&mut reopened, reference, end_grip.node, end_grip.part, Vec2::new(100.0, 2.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines: Vec<_> = reopened
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
            _ => None,
        })
        .collect();
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf line stays still: {lines:?}");
    assert!(
        lines
            .iter()
            .any(|&(ax, ay, bx, by)| (ax - 0.0).abs() < 1e-9 && (ay - 2.0).abs() < 1e-9 && (bx - (-1.0)).abs() < 1e-9 && (by - 2.0).abs() < 1e-9),
        "selected swing line rotates 90 degrees about the parameter base: {lines:?}"
    );

    // `dynblock::set_property` on the Properties-palette label drives the same angle, proving
    // the typed path (not just the grip) turns real geometry too.
    dynblock::set_property(&mut reopened, reference, "Angle1", "180").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines: Vec<_> = reopened
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
            _ => None,
        })
        .collect();
    assert!(
        lines.iter().any(|&(ax, ay, bx, by)| (ax - (-2.0)).abs() < 1e-9
            && (ay - 0.0).abs() < 1e-9
            && (bx - (-2.0)).abs() < 1e-9
            && (by - (-1.0)).abs() < 1e-9),
        "Angle1=180 rotates the swing line to the opposite side: {lines:?}"
    );
}

/// A pickfirst selection present before BACTIONTOOL starts finishes the Rotate select-only
/// action at once, the same way `SelectPhase::begin` already does for registered commands.
#[test]
fn rotation_pickfirst_selection_finishes_the_rotate_action_tool_without_a_prompt() {
    let mut s = rotation_editor();
    s.start("bparameter.rotation").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    let swing = rotation_swing(&s);
    s.set_selection(vec![swing]);
    s.cmdline("BACTIONTOOL").unwrap();
    assert!(s.running.is_none(), "pickfirst alone completes BACTIONTOOL");
    assert!(matches!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action, Some(cadcraft_engine::blockedit::PendingAction::Rotate(_))));
}

#[test]
fn rotation_escape_and_enter_at_either_stage_preserve_existing_parameter_and_action() {
    for second_stage in [false, true] {
        for escape in [false, true] {
            let mut s = rotation_editor();
            s.execute("bparameter", &json!({"type": "rotation", "base": [0, 0], "end": [2, 0], "label": "Kept"})).unwrap();
            let handle = rotation_swing(&s).hex();
            s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
            let before = s.state().unwrap().doc.clone();
            let authoring = pending(&s);
            s.start("bparameter.rotation").unwrap();
            if second_stage {
                s.input(Input::Point(Vec2::ZERO)).unwrap();
                assert_eq!(s.preview(Vec2::new(5.0, 6.0)).len(), 1);
            }
            assert_unchanged(&s, &before, &authoring);
            if escape {
                s.cancel();
            } else {
                s.cmdline("").unwrap();
            }
            assert!(s.running.is_none());
            assert!(s.preview(Vec2::ZERO).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
}

#[test]
fn rotation_same_point_reprompts_without_mutation_then_accepts_retry() {
    let mut s = rotation_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.rotation").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    // `run_bparameter`'s own same-point rejection (base.near(end)) is echoed rather than
    // bubbled out of `input` (mirroring Linear's own `cmdline`-based retry test above), keeping
    // the radius-point prompt available for a real retry.
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    assert!(s.running.is_some());
    assert_eq!(s.current_prompt().unwrap().base, Some(Vec2::ZERO));
    assert_unchanged(&s, &before, &authoring);
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "SWING").is_some());
}

#[test]
fn rotation_nonfinite_canvas_points_and_previews_are_rejected_without_poisoning_stage() {
    let mut s = rotation_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.rotation").unwrap();
    for second_stage in [false, true] {
        if second_stage {
            s.input(Input::Point(Vec2::ZERO)).unwrap();
        }
        let base = s.current_prompt().unwrap().base;
        for point in [Vec2::new(f64::NAN, 0.0), Vec2::new(0.0, f64::INFINITY), Vec2::new(f64::NEG_INFINITY, 2.0)] {
            let result = s.input(Input::Point(point));
            assert!(!matches!(result, Err(EngineError::Internal(..))));
            assert!(s.running.is_some());
            assert_eq!(s.current_prompt().unwrap().base, base);
            assert!(s.preview(point).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
    s.cancel();
    assert_unchanged(&s, &before, &authoring);
}

#[test]
fn rotation_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.rotation"), s.cmdline("BPARAMETER.ROTATION")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.rotation", &json!({"base": [0, 0], "end": [2, 0]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn rotation_programmatic_json_defaults_type_and_round_trips() {
    let mut s = rotation_editor();
    assert_eq!(s.execute("bparameter.rotation", &json!({"base": [0, 0], "end": [2, 0]})).unwrap(), json!({"node": 1}));
    assert!(s.running.is_none());
    let handle = rotation_swing(&s).hex();
    s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_rotation_saved(s.doc().unwrap());
}

// ---------------------------------------------------------------------------------------------
// XY canvas placement (`bparameter.xy`, `XyParameterM`), paired with BACTIONTOOL's
// already-interactive Move selection (`SelectOnlyActionM::new("move")`).
// ---------------------------------------------------------------------------------------------

/// Two lines: an unselected leaf (0,0)-(2,0) and a mover line (2,0)-(2,1) that a Move action will
/// later pick, inside a fresh block whose reference sits away from the origin so dragging its
/// grips is unambiguous. Mirrors `rotation_editor`'s own fixture.
fn xy_editor() -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    s.execute("block", &json!({"name": "XYMOVE", "base": [0, 0], "handles": [a["handles"][0], b["handles"][0]], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "XYMOVE", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "XYMOVE"})).unwrap();
    s
}

fn xy_mover(s: &Session) -> Handle {
    s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle
}

fn assert_xy_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "XYMOVE").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert_eq!(block.actions.len(), 1);
    let ParameterKind::Xy { base, end, label, description } = &block.parameters[0].kind else {
        panic!("expected Xy");
    };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
    assert_eq!(label, "Position1");
    assert_eq!(description, "");
    assert!(matches!(block.actions[0].kind, dynblock::ActionKind::Move { .. }));
    assert_eq!(block.actions[0].selection.len(), 1);
}

#[test]
fn xy_menu_start_two_points_preview_and_saved_parameter_use_json_defaults() {
    let mut s = xy_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.xy").unwrap();
    let first = s.current_prompt().expect("first point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert_eq!(first.message, "Specify base point of XY parameter");
    assert!(s.preview(Vec2::new(3.0, 4.0)).is_empty());
    s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
    let second = s.current_prompt().expect("second point prompt");
    assert!(second.accept.point && second.accept.enter);
    assert_eq!(second.base, Some(Vec2::ZERO));
    assert_eq!(second.message, "Specify position point of XY parameter");
    for cursor in [Vec2::new(1.0, 1.0), Vec2::new(2.0, 0.0)] {
        let preview = s.preview(cursor);
        assert_eq!(preview.len(), 1);
        let EntityKind::Line(line) = &preview[0].kind else { panic!("expected rubber band") };
        assert_eq!(line.a.xy(), Vec2::ZERO);
        assert_eq!(line.b.xy(), cursor);
        assert_unchanged(&s, &before, &authoring);
    }
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());
    assert!(s.preview(Vec2::ZERO).is_empty());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    assert!(matches!(be.pending_param, Some(cadcraft_engine::blockedit::PendingParam::Xy(_))));
}

/// The full arc: canvas-placed XY parameter paired with BACTIONTOOL's already-interactive Move
/// selection (no frame stage, unlike Stretch), a real BSAVE/BCLOSE, a real
/// `cadcraft_io::write_dxf`/`read_dxf` byte round trip, and real grip drag plus `set_property`
/// calls on both the X and Y properties of the reopened reference, each proving only the
/// selected mover line actually moves while the leaf line does not.
#[test]
fn xy_canvas_placement_pairs_with_interactive_move_round_trips_and_drags_real_geometry() {
    let mut s = xy_editor();
    s.start("bparameter.xy").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());

    // BACTIONTOOL's interactive factory now offers Move selection for the pending Xy parameter
    // (`SelectOnlyActionM::new("move")`): only a selection, no frame stage.
    s.set_selection(Vec::new());
    s.cmdline("BACTIONTOOL").expect("interactive select-only Move action tool starts");
    assert!(s.current_prompt().unwrap().accept.select);
    let mover = xy_mover(&s);
    s.cmdline("W 1.5,-0.5 2.5,1.5").unwrap();
    assert_eq!(s.selection(), vec![mover]);
    s.cmdline("").unwrap();
    assert!(s.running.is_none(), "Enter after a nonempty pick finishes at once (no frame stage)");
    let be = s.state().unwrap().block_edit.clone().unwrap();
    assert!(matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Move(_))));
    assert!(s.selection().is_empty(), "picked objects don't stay selected after the action tool finishes");

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_xy_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_xy_saved(&reopened);

    // The XY parameter's own position grip (base (0,0), end (2,0)) dragged to local (5,3): the
    // selected mover line (2,0)-(2,1) shifts by the resulting (3,3) delta to (5,3)-(5,4); the
    // unselected leaf line (0,0)-(2,0) stays exactly put.
    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    let grips = dynblock::grips(&reopened, reference);
    let end_grip = grips.iter().find(|g| g.part == GripPart::End).expect("the position grip is shown");
    // The reference sits at world (100,0) (`xy_editor`'s own INSERT), so the grip's own world
    // position is the parameter's local position offset by that insertion point.
    dynblock::drag_grip(&mut reopened, reference, end_grip.node, end_grip.part, Vec2::new(105.0, 3.0)).unwrap();
    let lines_of = |d: &Drawing, ins: &cadcraft_doc::Insert| -> Vec<(f64, f64, f64, f64)> {
        d.block(&ins.block)
            .unwrap()
            .entities
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
                _ => None,
            })
            .collect()
    };
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines = lines_of(&reopened, ins);
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf line stays still: {lines:?}");
    assert!(lines.contains(&(5.0, 3.0, 5.0, 4.0)), "selected mover line moves by the grip's drag delta: {lines:?}");

    // `dynblock::set_property` on the "<label> X" property moves only along x, from the current
    // (5,3) position to (8,3): the mover line shifts by (3,0) only.
    dynblock::set_property(&mut reopened, reference, "Position1 X", "8").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines = lines_of(&reopened, ins);
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf line still stays still: {lines:?}");
    assert!(lines.contains(&(8.0, 3.0, 8.0, 4.0)), "X-only property edit moves along x only: {lines:?}");

    // `dynblock::set_property` on the "<label> Y" property moves only along y, from (8,3) to
    // (8,9): the mover line shifts by (0,6) only.
    dynblock::set_property(&mut reopened, reference, "Position1 Y", "9").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines = lines_of(&reopened, ins);
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf line still stays still: {lines:?}");
    assert!(lines.contains(&(8.0, 9.0, 8.0, 10.0)), "Y-only property edit moves along y only: {lines:?}");
}

/// A pickfirst selection present before BACTIONTOOL starts finishes the Move select-only action
/// at once, the same way `SelectPhase::begin` already does for registered commands.
#[test]
fn xy_pickfirst_selection_finishes_the_move_action_tool_without_a_prompt() {
    let mut s = xy_editor();
    s.start("bparameter.xy").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    let mover = xy_mover(&s);
    s.set_selection(vec![mover]);
    s.cmdline("BACTIONTOOL").unwrap();
    assert!(s.running.is_none(), "pickfirst alone completes BACTIONTOOL");
    assert!(matches!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action, Some(cadcraft_engine::blockedit::PendingAction::Move(_))));
}

#[test]
fn xy_escape_and_enter_at_either_stage_preserve_existing_parameter_and_action() {
    for second_stage in [false, true] {
        for escape in [false, true] {
            let mut s = xy_editor();
            s.execute("bparameter", &json!({"type": "xy", "base": [0, 0], "end": [2, 0], "label": "Kept"})).unwrap();
            let handle = xy_mover(&s).hex();
            s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
            let before = s.state().unwrap().doc.clone();
            let authoring = pending(&s);
            s.start("bparameter.xy").unwrap();
            if second_stage {
                s.input(Input::Point(Vec2::ZERO)).unwrap();
                assert_eq!(s.preview(Vec2::new(5.0, 6.0)).len(), 1);
            }
            assert_unchanged(&s, &before, &authoring);
            if escape {
                s.cancel();
            } else {
                s.cmdline("").unwrap();
            }
            assert!(s.running.is_none());
            assert!(s.preview(Vec2::ZERO).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
}

#[test]
fn xy_same_point_reprompts_without_mutation_then_accepts_retry() {
    let mut s = xy_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.xy").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    // `run_bparameter`'s own same-point rejection (base.near(end)) is echoed rather than bubbled
    // out of `input` (mirroring Rotation's own retry test), keeping the position-point prompt
    // available for a real retry.
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    assert!(s.running.is_some());
    assert_eq!(s.current_prompt().unwrap().base, Some(Vec2::ZERO));
    assert_unchanged(&s, &before, &authoring);
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "XYMOVE").is_some());
}

#[test]
fn xy_nonfinite_canvas_points_and_previews_are_rejected_without_poisoning_stage() {
    let mut s = xy_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.xy").unwrap();
    for second_stage in [false, true] {
        if second_stage {
            s.input(Input::Point(Vec2::ZERO)).unwrap();
        }
        let base = s.current_prompt().unwrap().base;
        for point in [Vec2::new(f64::NAN, 0.0), Vec2::new(0.0, f64::INFINITY), Vec2::new(f64::NEG_INFINITY, 2.0)] {
            let result = s.input(Input::Point(point));
            assert!(!matches!(result, Err(EngineError::Internal(..))));
            assert!(s.running.is_some());
            assert_eq!(s.current_prompt().unwrap().base, base);
            assert!(s.preview(point).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
    s.cancel();
    assert_unchanged(&s, &before, &authoring);
}

#[test]
fn xy_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.xy"), s.cmdline("BPARAMETER.XY")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.xy", &json!({"base": [0, 0], "end": [2, 0]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn xy_programmatic_json_defaults_type_and_round_trips() {
    let mut s = xy_editor();
    assert_eq!(s.execute("bparameter.xy", &json!({"base": [0, 0], "end": [2, 0]})).unwrap(), json!({"node": 1}));
    assert!(s.running.is_none());
    let handle = xy_mover(&s).hex();
    s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_xy_saved(s.doc().unwrap());
}

// ---------------------------------------------------------------------------------------------
// Polar canvas placement (`bparameter.polar`, `PolarParameterM`), paired with BACTIONTOOL's
// already-interactive Move selection (`SelectOnlyActionM::new("move")`).
// ---------------------------------------------------------------------------------------------

/// Two lines: an unselected leaf (0,0)-(2,0) and a mover line (2,0)-(2,1) that a Move action will
/// later pick, inside a fresh block whose reference sits away from the origin so dragging its
/// grips is unambiguous. Mirrors `xy_editor`'s own fixture.
fn polar_editor() -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    s.execute("block", &json!({"name": "POLARMOVE", "base": [0, 0], "handles": [a["handles"][0], b["handles"][0]], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "POLARMOVE", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "POLARMOVE"})).unwrap();
    s
}

fn polar_mover(s: &Session) -> Handle {
    s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle
}

fn assert_polar_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "POLARMOVE").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert_eq!(block.actions.len(), 1);
    let ParameterKind::Polar { base, end, label, description } = &block.parameters[0].kind else {
        panic!("expected Polar");
    };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
    assert_eq!(label, "Distance1");
    assert_eq!(description, "");
    assert!(matches!(block.actions[0].kind, dynblock::ActionKind::Move { .. }));
    assert_eq!(block.actions[0].selection.len(), 1);
}

#[test]
fn polar_menu_start_two_points_preview_and_saved_parameter_use_json_defaults() {
    let mut s = polar_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.polar").unwrap();
    let first = s.current_prompt().expect("first point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert_eq!(first.message, "Specify base point of Polar parameter");
    assert!(s.preview(Vec2::new(3.0, 4.0)).is_empty());
    s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
    let second = s.current_prompt().expect("second point prompt");
    assert!(second.accept.point && second.accept.enter);
    assert_eq!(second.base, Some(Vec2::ZERO));
    assert_eq!(second.message, "Specify endpoint of Polar parameter");
    for cursor in [Vec2::new(1.0, 1.0), Vec2::new(2.0, 0.0)] {
        let preview = s.preview(cursor);
        assert_eq!(preview.len(), 1);
        let EntityKind::Line(line) = &preview[0].kind else { panic!("expected rubber band") };
        assert_eq!(line.a.xy(), Vec2::ZERO);
        assert_eq!(line.b.xy(), cursor);
        assert_unchanged(&s, &before, &authoring);
    }
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());
    assert!(s.preview(Vec2::ZERO).is_empty());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    assert!(matches!(be.pending_param, Some(cadcraft_engine::blockedit::PendingParam::Polar(_))));
}

/// The full arc: canvas-placed Polar parameter paired with BACTIONTOOL's already-interactive
/// Move selection (no frame stage, unlike Stretch), a real BSAVE/BCLOSE, a real
/// `cadcraft_io::write_dxf`/`read_dxf` byte round trip, and a real grip drag on the reopened
/// reference proving the selected mover line actually moves while the leaf line does not.
#[test]
fn polar_canvas_placement_pairs_with_interactive_move_round_trips_and_drags_real_geometry() {
    let mut s = polar_editor();
    s.start("bparameter.polar").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());

    // BACTIONTOOL's interactive factory now offers Move selection for the pending Polar
    // parameter (`SelectOnlyActionM::new("move")`): only a selection, no frame stage.
    s.set_selection(Vec::new());
    s.cmdline("BACTIONTOOL").expect("interactive select-only Move action tool starts");
    assert!(s.current_prompt().unwrap().accept.select);
    let mover = polar_mover(&s);
    s.cmdline("W 1.5,-0.5 2.5,1.5").unwrap();
    assert_eq!(s.selection(), vec![mover]);
    s.cmdline("").unwrap();
    assert!(s.running.is_none(), "Enter after a nonempty pick finishes at once (no frame stage)");
    let be = s.state().unwrap().block_edit.clone().unwrap();
    assert!(matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Move(_))));
    assert!(s.selection().is_empty(), "picked objects don't stay selected after the action tool finishes");

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_polar_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_polar_saved(&reopened);

    // The Polar parameter's own single distance+angle grip (base (0,0), end (2,0)) dragged to
    // local (5,3): the selected mover line (2,0)-(2,1) shifts by the resulting (3,3) delta to
    // (5,3)-(5,4); the unselected leaf line (0,0)-(2,0) stays exactly put.
    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    let grips = dynblock::grips(&reopened, reference);
    let end_grip = grips.iter().find(|g| g.part == GripPart::End).expect("the distance/angle grip is shown");
    // The reference sits at world (100,0) (`polar_editor`'s own INSERT), so the grip's own
    // world position is the parameter's local end point offset by that insertion point.
    dynblock::drag_grip(&mut reopened, reference, end_grip.node, end_grip.part, Vec2::new(105.0, 3.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines: Vec<_> = reopened
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
            _ => None,
        })
        .collect();
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf line stays still: {lines:?}");
    assert!(lines.contains(&(5.0, 3.0, 5.0, 4.0)), "selected mover line moves by the grip's drag delta: {lines:?}");
}

/// A pickfirst selection present before BACTIONTOOL starts finishes the Move select-only action
/// at once, the same way `SelectPhase::begin` already does for registered commands.
#[test]
fn polar_pickfirst_selection_finishes_the_move_action_tool_without_a_prompt() {
    let mut s = polar_editor();
    s.start("bparameter.polar").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    let mover = polar_mover(&s);
    s.set_selection(vec![mover]);
    s.cmdline("BACTIONTOOL").unwrap();
    assert!(s.running.is_none(), "pickfirst alone completes BACTIONTOOL");
    assert!(matches!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action, Some(cadcraft_engine::blockedit::PendingAction::Move(_))));
}

#[test]
fn polar_escape_and_enter_at_either_stage_preserve_existing_parameter_and_action() {
    for second_stage in [false, true] {
        for escape in [false, true] {
            let mut s = polar_editor();
            s.execute("bparameter", &json!({"type": "polar", "base": [0, 0], "end": [2, 0], "label": "Kept"})).unwrap();
            let handle = polar_mover(&s).hex();
            s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
            let before = s.state().unwrap().doc.clone();
            let authoring = pending(&s);
            s.start("bparameter.polar").unwrap();
            if second_stage {
                s.input(Input::Point(Vec2::ZERO)).unwrap();
                assert_eq!(s.preview(Vec2::new(5.0, 6.0)).len(), 1);
            }
            assert_unchanged(&s, &before, &authoring);
            if escape {
                s.cancel();
            } else {
                s.cmdline("").unwrap();
            }
            assert!(s.running.is_none());
            assert!(s.preview(Vec2::ZERO).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
}

#[test]
fn polar_same_point_reprompts_without_mutation_then_accepts_retry() {
    let mut s = polar_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.polar").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    // `run_bparameter`'s own same-point rejection (base.near(end)) is echoed rather than bubbled
    // out of `input` (mirroring Rotation/XY's own retry tests), keeping the endpoint prompt
    // available for a real retry.
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    assert!(s.running.is_some());
    assert_eq!(s.current_prompt().unwrap().base, Some(Vec2::ZERO));
    assert_unchanged(&s, &before, &authoring);
    s.input(Input::Point(Vec2::new(2.0, 0.0))).unwrap();
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "POLARMOVE").is_some());
}

#[test]
fn polar_nonfinite_canvas_points_and_previews_are_rejected_without_poisoning_stage() {
    let mut s = polar_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.polar").unwrap();
    for second_stage in [false, true] {
        if second_stage {
            s.input(Input::Point(Vec2::ZERO)).unwrap();
        }
        let base = s.current_prompt().unwrap().base;
        for point in [Vec2::new(f64::NAN, 0.0), Vec2::new(0.0, f64::INFINITY), Vec2::new(f64::NEG_INFINITY, 2.0)] {
            let result = s.input(Input::Point(point));
            assert!(!matches!(result, Err(EngineError::Internal(..))));
            assert!(s.running.is_some());
            assert_eq!(s.current_prompt().unwrap().base, base);
            assert!(s.preview(point).is_empty());
            assert_unchanged(&s, &before, &authoring);
        }
    }
    s.cancel();
    assert_unchanged(&s, &before, &authoring);
}

#[test]
fn polar_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.polar"), s.cmdline("BPARAMETER.POLAR")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.polar", &json!({"base": [0, 0], "end": [2, 0]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn polar_programmatic_json_defaults_type_and_round_trips() {
    let mut s = polar_editor();
    assert_eq!(s.execute("bparameter.polar", &json!({"base": [0, 0], "end": [2, 0]})).unwrap(), json!({"node": 1}));
    assert!(s.running.is_none());
    let handle = polar_mover(&s).hex();
    s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_polar_saved(s.doc().unwrap());
}

// ---------------------------------------------------------------------------------------------
// Point canvas placement (`bparameter.point`, `PointParameterM`), paired with BACTIONTOOL's
// already-interactive Move selection (`SelectOnlyActionM::new("move")`). A single click, unlike
// every two-point parameter above — closes the "no toolbar/menu entry, JSON-only" gap for
// `docs/gaps.md`'s F3 row: `bparameter` only ever defaulted to Linear, so Point/Flip/BasePoint had
// no command (and so no menu item, no interactive canvas placement) of their own until this slice.
// ---------------------------------------------------------------------------------------------

/// Two lines: an unselected leaf (0,0)-(2,0) and a mover line (2,0)-(2,1) that a Move action will
/// later pick, inside a fresh block whose reference sits away from the origin. Mirrors
/// `xy_editor`'s own fixture.
fn point_editor() -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    s.execute("block", &json!({"name": "POINTMOVE", "base": [0, 0], "handles": [a["handles"][0], b["handles"][0]], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "POINTMOVE", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "POINTMOVE"})).unwrap();
    s
}

fn point_mover(s: &Session) -> Handle {
    s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle
}

fn assert_point_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "POINTMOVE").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert_eq!(block.actions.len(), 1);
    let ParameterKind::Point { at, label, description } = &block.parameters[0].kind else {
        panic!("expected Point");
    };
    assert_eq!((at.x, at.y), (3.0, 4.0));
    assert_eq!(label, "Position1");
    assert_eq!(description, "");
    assert!(matches!(block.actions[0].kind, dynblock::ActionKind::Move { .. }));
    assert_eq!(block.actions[0].selection.len(), 1);
}

#[test]
fn point_menu_start_single_point_and_saved_parameter_use_json_defaults() {
    let mut s = point_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.point").unwrap();
    let first = s.current_prompt().expect("point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert_eq!(first.message, "Specify parameter location");
    assert!(s.preview(Vec2::new(1.0, 1.0)).is_empty());
    assert_unchanged(&s, &before, &authoring);
    s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    assert!(matches!(be.pending_param, Some(cadcraft_engine::blockedit::PendingParam::Point(_))));
}

/// The full arc: canvas-placed Point parameter paired with BACTIONTOOL's already-interactive Move
/// selection, a real BSAVE/BCLOSE, a real `cadcraft_io::write_dxf`/`read_dxf` byte round trip, and
/// a real grip drag on the reopened reference proving the selected mover line actually moves
/// while the leaf line does not.
#[test]
fn point_canvas_placement_pairs_with_interactive_move_round_trips_and_drags_real_geometry() {
    let mut s = point_editor();
    s.start("bparameter.point").unwrap();
    s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.running.is_none());

    s.set_selection(Vec::new());
    s.cmdline("BACTIONTOOL").expect("interactive select-only Move action tool starts");
    assert!(s.current_prompt().unwrap().accept.select);
    let mover = point_mover(&s);
    s.cmdline("W 1.5,-0.5 2.5,1.5").unwrap();
    assert_eq!(s.selection(), vec![mover]);
    s.cmdline("").unwrap();
    assert!(s.running.is_none(), "Enter after a nonempty pick finishes at once (no frame stage)");
    let be = s.state().unwrap().block_edit.clone().unwrap();
    assert!(matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Move(_))));

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_point_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_point_saved(&reopened);

    // The Point parameter's own position grip (at (3,4)) dragged to local (5,9): the selected
    // mover line (2,0)-(2,1) shifts by the resulting (2,5) delta; the leaf line stays put.
    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    let grips = dynblock::grips(&reopened, reference);
    let end_grip = grips.iter().find(|g| g.part == GripPart::At).expect("the position grip is shown");
    dynblock::drag_grip(&mut reopened, reference, end_grip.node, end_grip.part, Vec2::new(105.0, 9.0)).unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines: Vec<_> = reopened
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
            _ => None,
        })
        .collect();
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf line stays still: {lines:?}");
    assert!(lines.contains(&(4.0, 5.0, 4.0, 6.0)), "selected mover line moves by the grip's drag delta: {lines:?}");
}

#[test]
fn point_escape_and_enter_preserve_existing_parameter_and_action() {
    for escape in [false, true] {
        let mut s = point_editor();
        s.execute("bparameter", &json!({"type": "point", "at": [3, 4], "label": "Kept"})).unwrap();
        let handle = point_mover(&s).hex();
        s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
        let before = s.state().unwrap().doc.clone();
        let authoring = pending(&s);
        s.start("bparameter.point").unwrap();
        assert_unchanged(&s, &before, &authoring);
        if escape {
            s.cancel();
        } else {
            s.cmdline("").unwrap();
        }
        assert!(s.running.is_none());
        assert_unchanged(&s, &before, &authoring);
    }
}

#[test]
fn point_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.point"), s.cmdline("BPARAMETER.POINT")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.point", &json!({"at": [3, 4]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn point_programmatic_json_defaults_type_and_round_trips() {
    let mut s = point_editor();
    assert_eq!(s.execute("bparameter.point", &json!({"at": [3, 4]})).unwrap(), json!({"node": 1}));
    assert!(s.running.is_none());
    let handle = point_mover(&s).hex();
    s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_point_saved(s.doc().unwrap());
}

// ---------------------------------------------------------------------------------------------
// Flip canvas placement (`bparameter.flip`, `FlipParameterM`), paired with BACTIONTOOL's
// already-interactive Flip selection (`SelectOnlyActionM::new("flip")`).
// ---------------------------------------------------------------------------------------------

/// Two lines: an unselected leaf (0,0)-(2,0) and a mirror-candidate line (2,0)-(2,1), inside a
/// fresh block whose reference sits away from the origin. Mirrors `xy_editor`'s own fixture.
fn flip_editor() -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    s.execute("block", &json!({"name": "FLIPIT", "base": [0, 0], "handles": [a["handles"][0], b["handles"][0]], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "FLIPIT", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "FLIPIT"})).unwrap();
    s
}

fn flip_mover(s: &Session) -> Handle {
    s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle
}

fn assert_flip_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "FLIPIT").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert_eq!(block.actions.len(), 1);
    let ParameterKind::Flip { base, end, label, base_state_label, flipped_state_label, .. } = &block.parameters[0].kind else {
        panic!("expected Flip");
    };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 0.0, 1.0));
    assert_eq!(label, "Flip1");
    assert_eq!(base_state_label, "Not flipped");
    assert_eq!(flipped_state_label, "Flipped");
    assert!(matches!(block.actions[0].kind, dynblock::ActionKind::Flip));
    assert_eq!(block.actions[0].selection.len(), 1);
}

#[test]
fn flip_menu_start_two_points_preview_and_saved_parameter_use_json_defaults() {
    let mut s = flip_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.flip").unwrap();
    let first = s.current_prompt().expect("first point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert_eq!(first.message, "Specify base point of Flip parameter");
    assert!(s.preview(Vec2::new(3.0, 4.0)).is_empty());
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    let second = s.current_prompt().expect("second point prompt");
    assert!(second.accept.point && second.accept.enter);
    assert_eq!(second.base, Some(Vec2::ZERO));
    assert_eq!(second.message, "Specify endpoint of Flip parameter");
    for cursor in [Vec2::new(0.0, 1.0), Vec2::new(0.0, 2.0)] {
        let preview = s.preview(cursor);
        assert_eq!(preview.len(), 1);
        let EntityKind::Line(line) = &preview[0].kind else { panic!("expected rubber band") };
        assert_eq!(line.a.xy(), Vec2::ZERO);
        assert_eq!(line.b.xy(), cursor);
        assert_unchanged(&s, &before, &authoring);
    }
    s.input(Input::Point(Vec2::new(0.0, 1.0))).unwrap();
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    assert!(matches!(be.pending_param, Some(cadcraft_engine::blockedit::PendingParam::Flip(_))));
}

/// The full arc: canvas-placed Flip parameter paired with BACTIONTOOL's already-interactive Flip
/// selection, a real BSAVE/BCLOSE, a real DXF byte round trip, and a real grip-driven state flip
/// on the reopened reference proving the selected line actually mirrors about the reflection
/// line while the leaf line does not.
#[test]
fn flip_canvas_placement_pairs_with_interactive_flip_round_trips_and_mirrors_real_geometry() {
    let mut s = flip_editor();
    s.start("bparameter.flip").unwrap();
    s.input(Input::Point(Vec2::ZERO)).unwrap();
    s.input(Input::Point(Vec2::new(0.0, 1.0))).unwrap();
    assert!(s.running.is_none());

    s.set_selection(Vec::new());
    s.cmdline("BACTIONTOOL").expect("interactive select-only Flip action tool starts");
    assert!(s.current_prompt().unwrap().accept.select);
    let mover = flip_mover(&s);
    s.cmdline("W 1.5,-0.5 2.5,1.5").unwrap();
    assert_eq!(s.selection(), vec![mover]);
    s.cmdline("").unwrap();
    assert!(s.running.is_none(), "Enter after a nonempty pick finishes at once (no frame stage)");
    let be = s.state().unwrap().block_edit.clone().unwrap();
    assert!(matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Flip(_))));

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_flip_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_flip_saved(&reopened);

    // Setting the Flip1 property to "Flipped" mirrors the selected line about the x axis
    // (reflection line (0,0)-(0,1)): (2,0)-(2,1) becomes (-2,0)-(-2,1); the leaf line stays put.
    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut reopened, reference, "Flip1", "Flipped").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let lines: Vec<_> = reopened
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
            _ => None,
        })
        .collect();
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf line stays still: {lines:?}");
    assert!(
        lines.iter().any(|&(ax, ay, bx, by)| (ax + 2.0).abs() < 1e-9 && ay.abs() < 1e-9 && (bx + 2.0).abs() < 1e-9 && (by - 1.0).abs() < 1e-9),
        "selected line mirrors about the reflection line: {lines:?}"
    );
}

#[test]
fn flip_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.flip"), s.cmdline("BPARAMETER.FLIP")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.flip", &json!({"base": [0, 0], "end": [0, 1]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn flip_programmatic_json_defaults_type_and_round_trips() {
    let mut s = flip_editor();
    assert_eq!(s.execute("bparameter.flip", &json!({"base": [0, 0], "end": [0, 1]})).unwrap(), json!({"node": 1}));
    assert!(s.running.is_none());
    let handle = flip_mover(&s).hex();
    s.execute("bactiontool", &json!({"handles": [handle]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_flip_saved(s.doc().unwrap());
}

// ---------------------------------------------------------------------------------------------
// BasePoint canvas placement (`bparameter.basepoint`, `BasePointParameterM`): pairs with no
// action, mirroring Alignment/Visibility's own "parameter alone, no BACTIONTOOL" pattern.
// ---------------------------------------------------------------------------------------------

fn basepoint_editor() -> Session {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [8, 0]]})).unwrap();
    s.execute("block", &json!({"name": "BASEIT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("bedit", &json!({"name": "BASEIT"})).unwrap();
    s
}

fn assert_basepoint_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "BASEIT").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert!(block.actions.is_empty());
    let ParameterKind::BasePoint { at } = &block.parameters[0].kind else {
        panic!("expected BasePoint");
    };
    assert_eq!((at.x, at.y), (3.0, 4.0));
}

#[test]
fn basepoint_menu_start_single_point_and_saved_parameter() {
    let mut s = basepoint_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.basepoint").unwrap();
    let first = s.current_prompt().expect("point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.message, "Specify parameter location");
    assert_unchanged(&s, &before, &authoring);
    s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    assert!(matches!(be.pending_param, Some(cadcraft_engine::blockedit::PendingParam::BasePoint(_))));
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_basepoint_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    assert_basepoint_saved(&cadcraft_io::read_dxf(bytes.as_bytes()).unwrap());
}

#[test]
fn basepoint_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.basepoint"), s.cmdline("BPARAMETER.BASEPOINT")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.basepoint", &json!({"at": [3, 4]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn basepoint_programmatic_json_defaults_type_and_round_trips() {
    let mut s = basepoint_editor();
    assert_eq!(s.execute("bparameter.basepoint", &json!({"at": [3, 4]})).unwrap(), json!({"node": 1}));
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_basepoint_saved(s.doc().unwrap());
}

// ---------------------------------------------------------------------------------------------
// Lookup canvas placement (`bparameter.lookup`, `LookupParameterM`): a single click places the
// `at` point, mirroring BasePoint's own "parameter alone, no interactive action" pattern — the
// paired input Linear parameter and the row table still need the structured BACTIONTOOL (type
// "lookup") JSON call, which `bparameter_bactiontool.rs`'s own end-to-end test already proves
// drives real dynamic behaviour through a DXF round trip. This section proves only the piece
// that was missing: BPARAMETER's own click-to-place `at` now has a command, a menu entry and a
// real prompt/preview machine instead of being JSON-only, same as every other parameter type.
// ---------------------------------------------------------------------------------------------

fn lookup_editor() -> Session {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "LOOKUPIT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "LOOKUPIT", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "LOOKUPIT"})).unwrap();
    s
}

fn assert_lookup_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "LOOKUPIT").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 2, "the Lookup parameter and its paired input Linear parameter");
    assert_eq!(block.actions.len(), 1);
    let lookup = block.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Lookup { .. })).expect("Lookup parameter");
    let ParameterKind::Lookup { at, label, description } = &lookup.kind else { panic!("expected Lookup") };
    assert_eq!((at.x, at.y), (3.0, 4.0));
    assert_eq!(label, "Lookup1");
    assert_eq!(description, "");
    let input = block.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).expect("input parameter");
    let ParameterKind::Linear { base, end, label, .. } = &input.kind else { panic!("expected Linear input") };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 2.0, 0.0));
    assert_eq!(label, "Width");
    assert!(matches!(block.actions[0].kind, dynblock::ActionKind::Lookup { .. }));
}

/// Interactive placement: the click puts `at` into pending authoring without touching the
/// drawing until BSAVE, same guarantee as every other parameter type's own menu-start test.
#[test]
fn lookup_menu_start_single_point_and_preview() {
    let mut s = lookup_editor();
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.lookup").unwrap();
    let first = s.current_prompt().expect("point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert_eq!(first.message, "Specify parameter location");
    assert!(s.preview(Vec2::new(1.0, 1.0)).is_empty(), "a single-click parameter has no rubber-band preview");
    assert_unchanged(&s, &before, &authoring);
    s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    assert!(matches!(be.pending_param, Some(cadcraft_engine::blockedit::PendingParam::Lookup(_))));
}

/// The full arc: canvas-placed Lookup parameter paired with BACTIONTOOL's structured (JSON-only)
/// Lookup action — its input parameter and row table — a real BSAVE/BCLOSE, and a real
/// `cadcraft_io::write_dxf`/`read_dxf` byte round trip proving both parameters and the action
/// survive together.
#[test]
fn lookup_canvas_placement_pairs_with_json_lookup_action_and_round_trips_through_dxf() {
    let mut s = lookup_editor();
    s.start("bparameter.lookup").unwrap();
    s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.running.is_none());

    s.execute(
        "bactiontool",
        &json!({
            "type": "lookup",
            "input": {"base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width"},
            "rows": [["2", "Small"], ["5", "Large"]],
            "unmatched": "Custom",
            "name": "Lookup1",
        }),
    )
    .unwrap();
    let be = s.state().unwrap().block_edit.clone().unwrap();
    assert!(matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Lookup(_))));

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_lookup_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_lookup_saved(&reopened);

    // Real dynamic behaviour on the reopened reference: Width starts at 2 (row 1), so Lookup1
    // already reads "Small"; setting Width to 5 follows the table to "Large".
    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    let (_, props) = dynblock::custom_properties(&reopened, reference).expect("custom properties");
    assert_eq!(props.iter().find(|p| p.name == "Lookup1").expect("Lookup1 is shown").value, "Small");
    dynblock::set_property(&mut reopened, reference, "Width", "5").unwrap();
    let (_, props) = dynblock::custom_properties(&reopened, reference).expect("custom properties");
    assert_eq!(props.iter().find(|p| p.name == "Lookup1").expect("Lookup1 is shown").value, "Large");
}

#[test]
fn lookup_escape_and_enter_preserve_existing_parameter_and_action() {
    for escape in [false, true] {
        let mut s = lookup_editor();
        s.execute("bparameter", &json!({"type": "lookup", "at": [3, 4]})).unwrap();
        s.execute(
            "bactiontool",
            &json!({
                "type": "lookup",
                "input": {"base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width"},
                "rows": [["2", "Small"]],
                "name": "Lookup1",
            }),
        )
        .unwrap();
        let before = s.state().unwrap().doc.clone();
        let authoring = pending(&s);
        s.start("bparameter.lookup").unwrap();
        assert_unchanged(&s, &before, &authoring);
        if escape {
            s.cancel();
        } else {
            s.cmdline("").unwrap();
        }
        assert!(s.running.is_none());
        assert_unchanged(&s, &before, &authoring);
    }
}

#[test]
fn lookup_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.lookup"), s.cmdline("BPARAMETER.LOOKUP")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.lookup", &json!({"at": [3, 4]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn lookup_programmatic_json_defaults_type_and_round_trips() {
    let mut s = lookup_editor();
    assert_eq!(s.execute("bparameter.lookup", &json!({"at": [3, 4]})).unwrap(), json!({"node": 2}));
    assert!(s.running.is_none());
    s.execute(
        "bactiontool",
        &json!({
            "type": "lookup",
            "input": {"base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width"},
            "rows": [["2", "Small"], ["5", "Large"]],
            "name": "Lookup1",
        }),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_lookup_saved(s.doc().unwrap());
}

// ---------------------------------------------------------------------------------------------
// Visibility canvas placement (`bparameter.visibility`, `VisibilityParameterM`): a single click
// places the `at` point, mirroring Lookup's/BasePoint's own "parameter alone, no interactive
// action" pattern — `controlled` defaults to the current selection (like BACTIONTOOL's own
// selection default) and the click authors a minimal, immediately usable pair of states
// ("Visible1" showing every controlled handle, "Visible2" showing none) so a real Visibility
// parameter exists at once. Renaming states, adding more of them, or editing which handles a
// state shows beyond this starting pair still needs the JSON `bparameter` (type "visibility")
// call's own explicit `states` array — see `VisibilityParameterM`'s own doc comment and
// `docs/gaps.md`'s F3 row. This closes the last "no command/menu entry/interactive placement"
// gap among the parameter types `run_bparameter` already supports.
// ---------------------------------------------------------------------------------------------

/// Two lines: an unselected leaf (0,0)-(2,0) and a controlled line (2,0)-(2,1), inside a fresh
/// block whose reference sits away from the origin. Mirrors `flip_editor`'s own fixture.
fn visibility_editor() -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    s.execute("block", &json!({"name": "VISIT", "base": [0, 0], "handles": [a["handles"][0], b["handles"][0]], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "VISIT", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "VISIT"})).unwrap();
    s
}

fn visibility_controlled(s: &Session) -> Handle {
    s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle
}

/// Both the Visibility parameter's own fields and the real behaviour its two authored states
/// drive, once the `controlled` handle `controlled` names is found inside `d`'s own "VISIT"
/// block (handles are free to be remapped by a DXF round trip, so the caller re-finds it there
/// rather than relying on the pre-round-trip value staying equal).
fn assert_visibility_saved(d: &Drawing) {
    let block = dynblock::dynamic_block(d, "VISIT").expect("saved dynamic parameter");
    assert_eq!(block.parameters.len(), 1);
    assert!(block.actions.is_empty(), "a Visibility parameter pairs with no action");
    let ParameterKind::Visibility { at, label, description, controlled, states } = &block.parameters[0].kind else {
        panic!("expected Visibility");
    };
    assert_eq!((at.x, at.y), (3.0, 4.0));
    assert_eq!(label, "Visibility1");
    assert_eq!(description, "");
    assert_eq!(controlled.len(), 1, "controlled defaults to the current selection");
    assert_eq!(states.len(), 2, "a minimal usable pair of states is authored automatically");
    assert_eq!(states[0].name, "Visible1");
    assert_eq!(states[1].name, "Visible2");
    assert_eq!(&states[0].visible, controlled, "Visible1 shows every controlled handle");
    assert!(states[1].visible.is_empty(), "Visible2 shows none");
}

/// Interactive placement: the click puts `at` into pending authoring without touching the
/// drawing until BSAVE, `controlled` already set to the pre-existing selection, same guarantee
/// as every other parameter type's own menu-start test.
#[test]
fn visibility_menu_start_single_point_and_preview() {
    let mut s = visibility_editor();
    let controlled = visibility_controlled(&s);
    s.set_selection(vec![controlled]);
    let before = s.state().unwrap().doc.clone();
    let authoring = pending(&s);
    s.start("bparameter.visibility").unwrap();
    let first = s.current_prompt().expect("point prompt");
    assert!(first.accept.point && first.accept.enter);
    assert_eq!(first.base, None);
    assert_eq!(first.message, "Specify parameter location");
    assert!(s.preview(Vec2::new(1.0, 1.0)).is_empty(), "a single-click parameter has no rubber-band preview");
    assert_unchanged(&s, &before, &authoring);
    s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "placement is pending until BSAVE");
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    let Some(cadcraft_engine::blockedit::PendingParam::Visibility(p)) = &be.pending_param else { panic!("expected a pending Visibility parameter") };
    assert_eq!(p.controlled, vec![controlled]);
    assert_eq!(p.states.len(), 2);
    assert_eq!((p.states[0].name.as_str(), p.states[0].visible.as_slice()), ("Visible1", [controlled].as_slice()));
    assert_eq!((p.states[1].name.as_str(), p.states[1].visible.as_slice()), ("Visible2", [].as_slice()));
}

/// The full arc: canvas-placed Visibility parameter with `controlled` defaulted from the current
/// selection, a real BSAVE/BCLOSE, a real `cadcraft_io::write_dxf`/`read_dxf` byte round trip,
/// and a real `dynblock::set_property` state switch on the reopened reference proving the
/// controlled line actually disappears in "Visible2" while the uncontrolled leaf line stays
/// visible throughout.
#[test]
fn visibility_canvas_placement_defaults_controlled_to_selection_and_round_trips_through_dxf() {
    let mut s = visibility_editor();
    let controlled = visibility_controlled(&s);
    s.set_selection(vec![controlled]);
    s.start("bparameter.visibility").unwrap();
    s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
    assert!(s.running.is_none());

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_visibility_saved(s.doc().unwrap());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    assert_visibility_saved(&reopened);

    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    let (_, props) = dynblock::custom_properties(&reopened, reference).expect("custom properties");
    let prop = props.iter().find(|p| p.name == "Visibility1").expect("Visibility1 is shown");
    assert_eq!(prop.value, "Visible1", "the first state is active by default");
    assert_eq!(prop.choices, ["Visible1", "Visible2"]);

    dynblock::set_property(&mut reopened, reference, "Visibility1", "Visible2").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let block = reopened.block(&ins.block).unwrap();
    let leaf = block.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y == l.b.y)).expect("leaf line");
    let controlled_copy = block.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).expect("controlled line");
    assert!(leaf.common.visible, "the uncontrolled leaf line stays visible in every state");
    assert!(!controlled_copy.common.visible, "the controlled line is hidden in the Visible2 state");
}

#[test]
fn visibility_escape_and_enter_preserve_existing_parameter() {
    for escape in [false, true] {
        let mut s = visibility_editor();
        let controlled = visibility_controlled(&s);
        s.execute(
            "bparameter",
            &json!({
                "type": "visibility",
                "at": [3, 4],
                "handles": [controlled.hex()],
                "states": [{"name": "Visible1", "visible": [controlled.hex()]}, {"name": "Visible2", "visible": []}],
            }),
        )
        .unwrap();
        let before = s.state().unwrap().doc.clone();
        let authoring = pending(&s);
        s.start("bparameter.visibility").unwrap();
        assert_unchanged(&s, &before, &authoring);
        if escape {
            s.cancel();
        } else {
            s.cmdline("").unwrap();
        }
        assert!(s.running.is_none());
        assert_unchanged(&s, &before, &authoring);
    }
}

#[test]
fn visibility_outside_bedit_refuses_interactive_and_json_without_mutation() {
    let mut s = Session::new();
    let before = s.state().unwrap().doc.clone();
    for result in [s.start("bparameter.visibility"), s.cmdline("BPARAMETER.VISIBILITY")] {
        assert!(matches!(result, Err(EngineError::Disabled(..))), "{result:?}");
    }
    assert!(matches!(s.execute("bparameter.visibility", &json!({"at": [3, 4]})), Err(EngineError::Disabled(..))));
    assert!(s.running.is_none());
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn visibility_programmatic_json_defaults_type_and_round_trips() {
    let mut s = visibility_editor();
    let controlled = visibility_controlled(&s);
    assert_eq!(
        s.execute(
            "bparameter.visibility",
            &json!({
                "at": [3, 4],
                "handles": [controlled.hex()],
                "states": [{"name": "Visible1", "visible": [controlled.hex()]}, {"name": "Visible2", "visible": []}],
            }),
        )
        .unwrap(),
        json!({"node": 1})
    );
    assert!(s.running.is_none());
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert_visibility_saved(s.doc().unwrap());
}

// F3: canvas editing of a saved Stretch action's own frame (BACTIONTOOL's existing-node
// `{node, frame}` form, `cadcraft_doc::dynblock::edited_action_fields` underneath; the matching
// canvas grip lives in `crates/ui-egui/src/bedit_grips.rs`, its own tests there). Mirrors
// `bactiontool_existing.rs`'s own base-point edit tests: close+reopen before the edit (the same
// "edit a graph already saved before this session" precondition), hostile/degenerate inputs
// proven to refuse without mutating the document.
// ---------------------------------------------------------------------------------------------

/// Open the Block Editor on a fresh block "STRETCH", author+save one Linear parameter paired
/// with a Stretch action (frame two opposite corners (0,-1)-(3,4)) through the real
/// BPARAMETER/BACTIONTOOL/BSAVE commands, then close and reopen so the saved graph is readable
/// the same way `edit_existing_action`'s own precondition requires.
fn stretch_editor() -> Session {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "STRETCH", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("bedit", &json!({"name": "STRETCH"})).unwrap();
    let h = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    s.execute("bactiontool", &json!({"type": "stretch", "handles": [h.hex()], "frame": [[0.0, -1.0], [3.0, 4.0]]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "STRETCH"})).unwrap();
    s
}

fn stretch_node(s: &Session) -> i32 {
    let st = s.state().unwrap();
    let m = dynblock::dynamic_block(&st.doc, "STRETCH").unwrap();
    m.actions.iter().find(|a| matches!(a.kind, dynblock::ActionKind::Stretch { .. })).unwrap().node
}

fn stretch_frame(s: &Session) -> Vec<(f64, f64)> {
    let st = s.state().unwrap();
    let m = dynblock::dynamic_block(&st.doc, "STRETCH").unwrap();
    let dynblock::ActionKind::Stretch { frame, .. } = &m.actions.iter().find(|a| a.node == stretch_node(s)).unwrap().kind else {
        panic!("expected Stretch")
    };
    frame.iter().map(|p| (p.x, p.y)).collect()
}

#[test]
fn bactiontool_frame_edit_moves_a_corner_and_round_trips_through_a_real_dxf_save() {
    let mut s = stretch_editor();
    assert_eq!(stretch_frame(&s), vec![(0.0, -1.0), (3.0, 4.0)]);
    let node = stretch_node(&s);
    s.execute("bactiontool", &json!({"node": node, "frame": [[0.0, -1.0], [8.0, 9.0]]})).unwrap();
    assert_eq!(stretch_frame(&s), vec![(0.0, -1.0), (8.0, 9.0)]);
    // The other saved fields (the paired Linear parameter, the action's own selection) are
    // untouched by a frame-only edit.
    let st = s.state().unwrap();
    let m = dynblock::dynamic_block(&st.doc, "STRETCH").unwrap();
    assert_eq!(m.parameters.len(), 1);
    assert_eq!(m.actions.iter().find(|a| a.node == node).unwrap().selection.len(), 1);
    // A real DXF round trip keeps the edited frame, not the originally authored one.
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let m = dynblock::dynamic_block(&reopened, "STRETCH").unwrap();
    let dynblock::ActionKind::Stretch { frame, .. } = &m.actions.iter().find(|a| a.node == node).unwrap().kind else { panic!("expected Stretch") };
    assert_eq!(frame.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>(), vec![(0.0, -1.0), (8.0, 9.0)]);
}

/// A frame can also grow into a polygon (a structural point-count change, unlike every other
/// field BACTIONTOOL's existing-node form edits) — not just move an existing corner.
#[test]
fn bactiontool_frame_edit_can_change_the_point_count_into_a_polygon() {
    let mut s = stretch_editor();
    let node = stretch_node(&s);
    s.execute("bactiontool", &json!({"node": node, "frame": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]})).unwrap();
    assert_eq!(stretch_frame(&s), vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]);
}

#[test]
fn bactiontool_hostile_or_degenerate_frame_edits_refuse_without_mutation() {
    let mut s = stretch_editor();
    let node = stretch_node(&s);
    let before_frame = stretch_frame(&s);
    let requests = vec![
        json!({"node": node, "frame": []}),
        json!({"node": node, "frame": [[1.0, 2.0]]}),
        json!({"node": node, "frame": [[f64::NAN, 0.0]]}),
        json!({"node": node, "frame": [[1.0, 2.0], [f64::INFINITY, 0.0]]}),
        json!({"node": node, "frame": [[1.0, 2.0], ["not a number", 0.0]]}),
        json!({"node": node, "frame": "not an array"}),
        json!({"node": node, "frame": [[1.0, 2.0], [3.0]]}),
    ];
    for request in requests {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bactiontool", &request).unwrap_err();
        assert!(!matches!(error, EngineError::Internal(..)), "{request}: {error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{request}");
    }
    assert_eq!(stretch_frame(&s), before_frame, "no request above actually changed the saved frame");
}

/// A frame edit is available for Stretch actions only — a Rotate/Scale action's own node
/// refuses it (the same scope `edited_action_fields`'s own doc comment states), changing
/// nothing.
#[test]
fn bactiontool_frame_edit_on_a_non_stretch_action_refuses_without_mutation() {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "ROT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("bedit", &json!({"name": "ROT"})).unwrap();
    let h = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({"type": "rotation", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
    s.execute("bactiontool", &json!({"type": "rotate", "handles": [h.hex()]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "ROT"})).unwrap();
    let st = s.state().unwrap();
    let m = dynblock::dynamic_block(&st.doc, "ROT").unwrap();
    let node = m.actions.iter().find(|a| matches!(a.kind, dynblock::ActionKind::Rotate { .. })).unwrap().node;
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bactiontool", &json!({"node": node, "frame": [[0.0, 0.0], [1.0, 1.0]]})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)));
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

/// A frame-only edit must never silently adopt whatever happens to be selected on the canvas —
/// the saved action's own selection stays exactly as authored, matching the equivalent
/// base-only guarantee `bactiontool_existing.rs` already covers for Rotate/Scale.
#[test]
fn bactiontool_frame_only_edit_preserves_the_stored_selection_even_with_an_unrelated_pick() {
    let mut s = stretch_editor();
    let node = stretch_node(&s);
    let before_selection = {
        let st = s.state().unwrap();
        let m = dynblock::dynamic_block(&st.doc, "STRETCH").unwrap();
        m.actions.iter().find(|a| a.node == node).unwrap().selection.clone()
    };
    // An unrelated live selection must not leak into a frame-only edit.
    s.state_mut().unwrap().selection = Vec::new();
    s.execute("bactiontool", &json!({"node": node, "frame": [[0.0, -1.0], [9.0, 9.0]]})).unwrap();
    let st = s.state().unwrap();
    let m = dynblock::dynamic_block(&st.doc, "STRETCH").unwrap();
    assert_eq!(m.actions.iter().find(|a| a.node == node).unwrap().selection, before_selection);
}

// ---------------------------------------------------------------------------------------------
// `bparameter.visibility.states`: edits a pending, unsaved Visibility parameter's own `states`
// array in place (the Block Authoring Palette's states-list editor goes through this). Scope:
// it edits only which of the parameter's ALREADY-controlled handles each state shows; it never
// adds newly-controlled objects, and it refuses once there is no pending Visibility parameter
// (including once BSAVE has already written one).
// ---------------------------------------------------------------------------------------------

/// Two controlled lines inside a fresh block, with a pending Visibility parameter placed over
/// both of them — ready for `bparameter.visibility.states` to edit the pair of default states.
fn visibility_states_editor() -> (Session, Handle, Handle) {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    let ha = Handle::parse_hex(a["handles"][0].as_str().unwrap()).unwrap();
    let hb = Handle::parse_hex(b["handles"][0].as_str().unwrap()).unwrap();
    s.execute("block", &json!({"name": "STATES", "base": [0, 0], "handles": [ha.hex(), hb.hex()], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "STATES", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "STATES"})).unwrap();
    let st = s.state().unwrap();
    let doc = st.doc.clone();
    let ea = doc.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y == l.b.y)).unwrap().handle;
    let eb = doc.model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle;
    s.execute(
        "bparameter",
        &json!({
            "type": "visibility", "at": [3, 4], "handles": [ea.hex(), eb.hex()],
            "states": [{"name": "Visible1", "visible": [ea.hex(), eb.hex()]}, {"name": "Visible2", "visible": []}],
        }),
    )
    .unwrap();
    (s, ea, eb)
}

/// A real rename and a real visibility toggle, on a pending (unsaved) Visibility parameter: the
/// JSON `states` request lands verbatim into `block_edit.pending_param`, and the same edit then
/// survives BSAVE, a real DXF byte round trip, and a real `dynblock::set_property` state switch
/// — a reference switching to "Hidden" shows exactly the states-editor's own edited set.
#[test]
fn visibility_states_edit_changes_pending_param_and_round_trips_through_dxf() {
    let (mut s, ea, eb) = visibility_states_editor();
    let out = s
        .execute(
            "bparameter.visibility.states",
            &json!({
                "states": [
                    {"name": "Shown", "visible": [ea.hex(), eb.hex()]},
                    {"name": "Hidden", "visible": [ea.hex()]},
                ],
            }),
        )
        .unwrap();
    assert_eq!(out, json!({}));
    let be = s.state().unwrap().block_edit.as_ref().unwrap().clone();
    let Some(cadcraft_engine::blockedit::PendingParam::Visibility(p)) = &be.pending_param else { panic!("expected pending Visibility") };
    assert_eq!(p.states.len(), 2);
    assert_eq!((p.states[0].name.as_str(), p.states[0].visible.len()), ("Shown", 2));
    assert_eq!((p.states[1].name.as_str(), p.states[1].visible.as_slice()), ("Hidden", [ea].as_slice()));
    // `controlled` itself must not have moved: this command only edits per-state visibility.
    assert_eq!(p.controlled.len(), 2);

    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut reopened = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let block = dynblock::dynamic_block(&reopened, "STATES").expect("saved dynamic parameter");
    let ParameterKind::Visibility { states, .. } = &block.parameters[0].kind else { panic!("expected Visibility") };
    assert_eq!((states[0].name.as_str(), states[1].name.as_str()), ("Shown", "Hidden"));

    let reference = reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut reopened, reference, "Visibility1", "Hidden").unwrap();
    let EntityKind::Insert(ins) = &reopened.entity(reference).unwrap().kind else { panic!("reference") };
    let block = reopened.block(&ins.block).unwrap();
    let leaf = block.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y == l.b.y)).expect("leaf line");
    let other = block.entities.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).expect("other line");
    assert!(leaf.common.visible, "the leaf stays visible in the edited-in Hidden state");
    assert!(!other.common.visible, "the other line was edited out of the Hidden state's own visible set");
}

#[test]
fn visibility_states_can_be_reedited_after_bsave_without_duplicating_the_pair() {
    let (mut s, ea, eb) = visibility_states_editor();
    s.execute("bsave", &json!({})).unwrap();
    s.execute(
        "bparameter.visibility.states",
        &json!({"states": [
            {"name": "Together", "visible": [ea.hex(), eb.hex()]},
            {"name": "OnlyOne", "visible": [ea.hex()]},
        ]}),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "STATES").unwrap();
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Visibility { states, .. } = &graph.parameters[0].kind else { panic!("expected Visibility") };
    assert_eq!(states.iter().map(|state| state.name.as_str()).collect::<Vec<_>>(), ["Together", "OnlyOne"]);
}

/// Hostile requests never panic and never mutate the pending parameter: fewer than 2 states, an
/// empty name, a duplicate name, and a `visible` handle outside the parameter's own `controlled`
/// set (the edit's scope: see `run_bparameter_visibility_states`'s own doc comment) are each
/// rejected in turn.
#[test]
fn visibility_states_edit_rejects_hostile_requests_without_mutation() {
    let (mut s, ea, eb) = visibility_states_editor();
    let before = pending(&s);
    let outside = Handle(0xDEAD_BEEF);
    let requests = [
        json!({"states": [{"name": "Only1", "visible": []}]}),
        json!({"states": [{"name": "", "visible": []}, {"name": "B", "visible": []}]}),
        json!({"states": [{"name": "Same", "visible": []}, {"name": "Same", "visible": []}]}),
        json!({"states": [{"name": "A", "visible": [outside.hex()]}, {"name": "B", "visible": []}]}),
        json!({"states": [{"visible": []}, {"name": "B", "visible": []}]}),
        json!({"states": [{"name": "A", "visible": "not-an-array"}, {"name": "B", "visible": []}]}),
        json!({"states": (0..70).map(|i| json!({"name": format!("S{i}"), "visible": []})).collect::<Vec<_>>()}),
        json!({}),
        json!("not an object"),
    ];
    for request in requests {
        let error = s.execute("bparameter.visibility.states", &request).unwrap_err();
        assert!(!matches!(error, EngineError::Internal(..)), "{request}: {error}");
        assert_eq!(pending(&s), before, "{request}");
    }
    // A sane 2-entry request with an in-set handle still succeeds afterwards.
    s.execute("bparameter.visibility.states", &json!({"states": [{"name": "A", "visible": [ea.hex()]}, {"name": "B", "visible": [eb.hex()]}]}))
        .unwrap();
}

/// Refuses outside the Block Editor, with no pending parameter, and once the parameter has
/// already been BSAVEd — the edit targets only a still-pending, unsaved Visibility parameter.
#[test]
fn visibility_states_edit_refuses_without_a_pending_visibility_parameter() {
    let mut s = Session::new();
    assert!(matches!(s.execute("bparameter.visibility.states", &json!({"states": []})), Err(EngineError::Disabled(..))));

    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "NOPARAM", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("bedit", &json!({"name": "NOPARAM"})).unwrap();
    assert!(matches!(s.execute("bparameter.visibility.states", &json!({"states": []})), Err(EngineError::Disabled(..))));

    // BSAVE keeps `pending_param` around for further edits before BCLOSE (the same recovery
    // guarantee every other pending parameter type already has — see
    // `Session::save_block_editor`'s own doc comment); reopening the Block Editor on the saved
    // block, by contrast, starts a fresh `block_edit` with no pending authoring at all, so the
    // edit must refuse there.
    let (mut s, ea, eb) = visibility_states_editor();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bparameter.visibility.states", &json!({"states": [{"name": "A", "visible": [ea.hex()]}, {"name": "B", "visible": [eb.hex()]}]}))
        .expect("still pending after BSAVE, so the edit still applies");
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "STATES"})).unwrap();
    let error = s
        .execute("bparameter.visibility.states", &json!({"states": [{"name": "A", "visible": [ea.hex()]}, {"name": "B", "visible": []}]}))
        .unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)));
}

// ---------------------------------------------------------------------------------------------
// `bparameter.visibility.preview`: AutoCAD's own Visibility States ribbon control, letting the
// author see the canvas as each state would actually look while still authoring — distinct from
// `bparameter.visibility.states`, which only edits the states' data with no canvas feedback.
// Implemented through `Drawing::hidden_objects`, the same mechanism ISOLATEOBJECTS/HIDEOBJECTS
// already use; scoped to this still-pending parameter only, never persisted into the block.
// ---------------------------------------------------------------------------------------------

/// Selecting a state hides every controlled object NOT in that state's own `visible` list, and
/// leaves every other object (outside the parameter's control) alone; switching to `null` shows
/// everything again.
#[test]
fn visibility_preview_hides_exactly_the_controlled_objects_outside_the_chosen_state() {
    let (mut s, ea, eb) = visibility_states_editor();
    // An uncontrolled third line must never be touched by the preview.
    let outside = s.execute("line", &json!({"points": [[5, 5], [6, 6]]})).unwrap();
    let outside = Handle::parse_hex(outside["handles"][0].as_str().unwrap()).unwrap();

    s.execute("bparameter.visibility.preview", &json!({"state": "Visible2"})).unwrap();
    let hidden = s.doc().unwrap().hidden_objects.clone();
    assert!(hidden.contains(&ea) && hidden.contains(&eb), "Visible2 shows neither controlled line");
    assert!(!hidden.contains(&outside), "an uncontrolled object is never hidden by the preview");
    let be = s.state().unwrap().block_edit.as_ref().unwrap();
    assert_eq!(be.visibility_preview.as_deref(), Some("Visible2"));

    s.execute("bparameter.visibility.preview", &json!({"state": "Visible1"})).unwrap();
    let hidden = s.doc().unwrap().hidden_objects.clone();
    assert!(!hidden.contains(&ea) && !hidden.contains(&eb), "Visible1 shows both controlled lines");

    s.execute("bparameter.visibility.preview", &json!({"state": null})).unwrap();
    assert!(s.doc().unwrap().hidden_objects.is_empty(), "clearing the preview shows everything again");
    assert_eq!(s.state().unwrap().block_edit.as_ref().unwrap().visibility_preview, None);
}

/// A hostile/unknown state name is rejected (never panics, never silently falls back) and
/// leaves the previous preview exactly as it was.
#[test]
fn visibility_preview_rejects_an_unknown_state_without_mutation() {
    let (mut s, ea, eb) = visibility_states_editor();
    s.execute("bparameter.visibility.preview", &json!({"state": "Visible1"})).unwrap();
    let before_hidden = s.doc().unwrap().hidden_objects.clone();

    let error = s.execute("bparameter.visibility.preview", &json!({"state": "NoSuchState"})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)));
    assert_eq!(s.doc().unwrap().hidden_objects, before_hidden, "a rejected name must not change the preview");
    assert_eq!(s.state().unwrap().block_edit.as_ref().unwrap().visibility_preview.as_deref(), Some("Visible1"));

    let error = s.execute("bparameter.visibility.preview", &json!("not an object")).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)));
    let error = s.execute("bparameter.visibility.preview", &json!({"state": 5})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)));
    let _ = ea;
    let _ = eb;
}

/// Refuses outside the Block Editor and with no pending Visibility parameter — same scope as
/// `bparameter.visibility.states`.
#[test]
fn visibility_preview_refuses_without_a_pending_visibility_parameter() {
    let mut s = Session::new();
    assert!(matches!(s.execute("bparameter.visibility.preview", &json!({"state": "X"})), Err(EngineError::Disabled(..))));

    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "NOPARAM2", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("bedit", &json!({"name": "NOPARAM2"})).unwrap();
    assert!(matches!(s.execute("bparameter.visibility.preview", &json!({"state": "X"})), Err(EngineError::Disabled(..))));
}

/// Renaming the currently-previewed state away (through `bparameter.visibility.states`) clears
/// the now-stale preview back to "show all" instead of leaving `hidden_objects` stuck on the
/// old membership under a name that no longer exists.
#[test]
fn renaming_the_previewed_state_clears_the_stale_preview() {
    let (mut s, ea, eb) = visibility_states_editor();
    s.execute("bparameter.visibility.preview", &json!({"state": "Visible2"})).unwrap();
    assert!(!s.doc().unwrap().hidden_objects.is_empty());

    s.execute(
        "bparameter.visibility.states",
        &json!({"states": [{"name": "Renamed1", "visible": [ea.hex(), eb.hex()]}, {"name": "Renamed2", "visible": []}]}),
    )
    .unwrap();

    assert_eq!(s.state().unwrap().block_edit.as_ref().unwrap().visibility_preview, None);
    assert!(s.doc().unwrap().hidden_objects.is_empty(), "the stale preview's hidden objects must be cleared too");
}
