//! Engine-only Linear placement: real prompt input/preview and saved DXF data.
//! Pending authoring participates in save/close/recovery without mutating editor geometry.
use std::sync::Arc;

use cadcraft_doc::dynblock::{self, ParameterKind};
use cadcraft_doc::{Drawing, EntityKind};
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
