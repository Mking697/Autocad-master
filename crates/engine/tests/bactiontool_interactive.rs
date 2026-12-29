//! Real Session selection and two-corner Stretch authoring; no UI or native-compatibility claim.
use cadcraft_doc::dynblock::{self, GripPart};
use cadcraft_doc::{EntityKind, Handle};
use cadcraft_engine::{Input, Session};
use cadcraft_geom::Vec2;
use serde_json::json;

fn editor() -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[2, 0], [2, 1]]})).unwrap();
    s.execute("block", &json!({"name": "STRETCH", "base": [0, 0], "handles": [a["handles"][0], b["handles"][0]], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "STRETCH", "at": [100, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "STRETCH"})).unwrap();
    s.cmdline("bparameter 0,0 2,0").unwrap();
    s.set_selection(Vec::new());
    s
}

fn swing(s: &Session) -> Handle {
    s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.y != l.b.y)).unwrap().handle
}

fn select_swing(s: &mut Session) {
    // Existing Session selection-window machinery, not an injected Pick or JSON handle.
    s.cmdline("W 1.5,-0.5 2.5,1.5").unwrap();
    assert_eq!(s.selection(), vec![swing(s)]);
    s.cmdline("").unwrap();
    assert!(s.current_prompt().unwrap().accept.point);
    assert!(!s.current_prompt().unwrap().accept.select);
}

#[test]
fn cancellation_at_selection_and_both_frame_stages_preserves_pending_and_save_state() {
    for saved in [false, true] {
        for stage in 0..3 {
            for enter in [false, true] {
                // Enter confirms a nonempty selection; only empty Enter is a refusal here.
                if stage == 0 && enter {
                    continue;
                }
                let mut s = editor();
                let h = swing(&s);
                s.execute("bactiontool", &json!({"type": "scale", "handles": [h.hex()]})).unwrap();
                if saved {
                    s.execute("bsave", &json!({})).unwrap();
                }
                let st = s.state().unwrap();
                let doc = st.doc.clone();
                let saved_doc = st.saved.clone();
                let editor_saved = st.block_edit.as_ref().unwrap().saved.clone();
                let pending = format!("{:?}/{:?}", st.block_edit.as_ref().unwrap().pending_param, st.block_edit.as_ref().unwrap().pending_action);
                let flags = (st.block_unsaved(), st.is_dirty(), st.revision, st.undo.len(), st.redo.len());
                s.start("bactiontool").unwrap();
                if stage > 0 {
                    select_swing(&mut s);
                }
                if stage > 1 {
                    s.cmdline("1,-1").unwrap();
                    assert_eq!(s.preview(Vec2::new(3.0, 2.0)).len(), 1);
                }
                if enter {
                    s.cmdline("").unwrap();
                } else {
                    s.input(Input::Cancel).unwrap();
                }
                assert!(s.running.is_none());
                assert!(s.preview(Vec2::ZERO).is_empty());
                let st = s.state().unwrap();
                assert!(std::sync::Arc::ptr_eq(&doc, &st.doc));
                assert!(std::sync::Arc::ptr_eq(&saved_doc, &st.saved));
                assert!(std::sync::Arc::ptr_eq(&editor_saved, &st.block_edit.as_ref().unwrap().saved));
                assert_eq!(
                    format!("{:?}/{:?}", st.block_edit.as_ref().unwrap().pending_param, st.block_edit.as_ref().unwrap().pending_action),
                    pending
                );
                assert_eq!((st.block_unsaved(), st.is_dirty(), st.revision, st.undo.len(), st.redo.len()), flags);
            }
        }
    }
}

#[test]
fn empty_selection_refuses_and_remains_available_for_real_selection() {
    let mut s = editor();
    s.start("bactiontool").unwrap();
    s.cmdline("").unwrap();
    assert!(s.current_prompt().unwrap().accept.select);
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
    select_swing(&mut s);
    s.cmdline("1,-1 3,2").unwrap();
    assert!(s.running.is_none());
}

#[test]
fn outside_editor_and_missing_parameter_refuse_without_starting() {
    let mut s = Session::new();
    assert!(matches!(s.start("bactiontool"), Err(cadcraft_engine::EngineError::Disabled(..))));
    let mut s = editor();
    s.execute("bclose", &json!({"save": false})).unwrap();
    s.execute("bedit", &json!({"name": "STRETCH"})).unwrap();
    let e = s.cmdline("BACTIONTOOL").unwrap_err();
    assert!(matches!(e, cadcraft_engine::EngineError::Disabled(..)));
    assert!(e.to_string().contains("parameter first"));
    assert!(s.running.is_none());
}

#[test]
fn hostile_frame_points_and_previews_cannot_advance_or_mutate_authoring() {
    let mut s = editor();
    s.set_selection(vec![swing(&s)]);
    s.start("bactiontool").unwrap();
    for second in [false, true] {
        if second {
            s.cmdline("1,-1").unwrap();
        }
        let prompt = s.current_prompt().unwrap();
        for p in [Vec2::new(f64::NAN, 0.0), Vec2::new(0.0, f64::INFINITY), Vec2::new(f64::MAX, -f64::MAX)] {
            let r = s.input(Input::Point(p));
            assert!(!matches!(r, Err(cadcraft_engine::EngineError::Internal(..))));
            assert_eq!(s.current_prompt(), Some(prompt.clone()));
            assert!(s.preview(p).is_empty());
            assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
        }
    }
    s.cancel();
}

#[test]
fn visibility_has_no_paired_action_and_refuses_interactive_without_changing_json_defaults() {
    let mut s = editor();
    let h = swing(&s).hex();
    s.execute(
        "bparameter",
        &json!({"type": "visibility", "at": [0, 0],
        "controlled": [h], "states": [{"name": "On", "visible": [h]}, {"name": "Off", "visible": []}]}),
    )
    .unwrap();
    let before = format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_param);
    let err = s.start("bactiontool").expect_err("Visibility pairs with no action");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)));
    assert!(err.to_string().contains("Visibility"), "{err}");
    assert!(s.running.is_none());
    assert_eq!(format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_param), before);
}

#[test]
fn base_point_has_no_paired_action_and_refuses_interactive_without_changing_json_defaults() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "basepoint", "at": [2, 0]})).unwrap();
    let before = format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_param);
    let err = s.start("bactiontool").expect_err("BasePoint pairs with no action");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)));
    assert!(err.to_string().contains("BasePoint"), "{err}");
    assert!(s.running.is_none());
    assert_eq!(format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_param), before);
}

/// Window-select the swing line and confirm it with Enter, for a select-only action tool (no
/// frame stage follows, unlike Stretch's own `select_swing` above).
fn select_swing_only(s: &mut Session) {
    s.cmdline("W 1.5,-0.5 2.5,1.5").unwrap();
    assert_eq!(s.selection(), vec![swing(s)]);
    s.cmdline("").unwrap();
}

/// Point/Xy/Rotation/Flip's action tools need only a selection (their own base point/reflection
/// line already comes from the paired parameter): interactive BACTIONTOOL picks the right type
/// from the pending parameter, prompts "Select objects", and Enter finishes at once — no frame.
#[test]
fn select_only_action_tools_pick_the_right_type_select_enter_and_save_round_trip() {
    for (kind, expect_default) in [("point", "move"), ("xy", "move"), ("rotation", "rotate"), ("flip", "flip")] {
        let mut s = editor();
        let h = swing(&s).hex();
        s.execute("bparameter", &json!({"type": kind, "at": [0, 0], "base": [0, 0], "end": [2, 0]})).unwrap();
        s.set_selection(Vec::new());
        s.cmdline("BACTIONTOOL").expect("interactive select-only action tool starts");
        assert!(s.current_prompt().unwrap().accept.select);
        select_swing_only(&mut s);
        assert!(s.running.is_none(), "Enter after a nonempty pick finishes at once (no frame stage)");
        let be = s.state().unwrap().block_edit.clone().unwrap();
        assert!(be.pending_action.is_some());
        assert!(format!("{:?}", be.pending_action).to_ascii_lowercase().contains(expect_default));
        assert!(s.selection().is_empty(), "picked objects don't stay selected after the action tool finishes");
        assert!(s.state().unwrap().block_unsaved());
        s.execute("bsave", &json!({})).unwrap();
        s.execute("bclose", &json!({"save": false})).unwrap();
        let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
        let d = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
        let graph = dynblock::dynamic_block(&d, "STRETCH").unwrap();
        assert_eq!((graph.parameters.len(), graph.actions.len()), (1, 1), "{kind}");
        assert_eq!(graph.actions[0].selection.len(), 1, "{kind}: only the picked object");
        let _ = h; // kept for readability/clarity that `h` named the picked swing line's handle
    }
}

/// A pickfirst selection present before the action tool starts finishes it at once, the same way
/// `SelectRun` (`cmd::machines`) already does for registered commands.
#[test]
fn pickfirst_selection_finishes_the_select_only_action_tool_without_a_prompt() {
    let mut s = editor();
    let h = swing(&s);
    s.execute("bparameter", &json!({"type": "rotation", "base": [0, 0], "end": [2, 0]})).unwrap();
    s.set_selection(vec![h]);
    s.cmdline("BACTIONTOOL").unwrap();
    assert!(s.running.is_none(), "pickfirst alone completes BACTIONTOOL (SelectPhase::begin's own behaviour)");
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_some());
}

#[test]
fn empty_selection_on_a_select_only_action_tool_refuses_and_stays_available() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "flip", "base": [0, 0], "end": [0, 2]})).unwrap();
    s.set_selection(Vec::new());
    s.cmdline("BACTIONTOOL").unwrap();
    // The engine echoes the interactive refusal rather than bubbling it out of cmdline (same
    // shape StretchActionM's own `empty_selection_refuses_and_remains_available_for_real_selection`
    // test above already relies on): the prompt stays up instead.
    s.cmdline("").unwrap();
    assert!(s.running.is_some(), "the prompt stays up for a real selection");
    assert!(s.current_prompt().unwrap().accept.select);
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
    select_swing_only(&mut s);
    assert!(s.running.is_none());
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_some());
}

#[test]
fn degenerate_frame_reprompts_without_replacing_saved_action() {
    let mut s = editor();
    let h = swing(&s);
    s.execute("bactiontool", &json!({"type": "scale", "handles": [h.hex()]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    let before = format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_action);
    s.set_selection(vec![h]);
    s.start("bactiontool").unwrap();
    s.cmdline("1,-1").unwrap();
    for b in ["1,-1", "1,2", "3,-1"] {
        s.cmdline(b).unwrap();
        assert!(s.running.is_some(), "zero area must reprompt: {b}");
        assert!(!s.state().unwrap().block_unsaved());
        assert_eq!(format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_action), before);
    }
    s.cmdline("3,2").unwrap();
    assert!(s.running.is_none());
    assert!(s.state().unwrap().block_unsaved());
}

#[test]
fn interactive_scale_choice_saves_and_regenerates_only_the_selected_geometry() {
    let mut s = editor();
    s.cmdline("BACTIONTOOL").unwrap();
    select_swing(&mut s);
    s.cmdline("Scale").unwrap();
    assert!(s.running.is_none(), "Scale should finish after selection, without Stretch frame picks");
    assert!(s.selection().is_empty());
    s.cmdline("BSAVE").unwrap();
    s.cmdline("BCLOSE").unwrap();
    let mut d = cadcraft_io::read_dxf(cadcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "STRETCH").unwrap();
    assert_eq!(graph.actions[0].name, "Scale1");
    assert!(matches!(graph.actions[0].kind, dynblock::ActionKind::Scale { .. }));
    let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut d, reference, "Distance1", "4").unwrap();
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
    let lines: Vec<_> = d
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
            _ => None,
        })
        .collect();
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected line stays still: {lines:?}");
    assert!(lines.contains(&(4.0, 0.0, 4.0, 2.0)), "selected line scales about the parameter base: {lines:?}");
}

#[test]
fn interactive_scale_keyword_accepts_case_and_shortcut_with_pickfirst() {
    for keyword in ["Scale", "scale", "s", "S"] {
        let mut s = editor();
        s.set_selection(vec![swing(&s)]);
        s.start("bactiontool").unwrap();
        assert_eq!(s.current_prompt().unwrap().match_keyword(keyword).as_deref(), Some("Scale"));
        assert!(s.preview(Vec2::new(3.0, 2.0)).is_empty());
        s.cmdline(keyword).unwrap();
        assert!(s.running.is_none(), "{keyword}");
        assert!(s.selection().is_empty());
        s.execute("bsave", &json!({})).unwrap();
        s.execute("bclose", &json!({"save":false})).unwrap();
        let reopened = cadcraft_io::read_dxf(cadcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
        let graph = dynblock::dynamic_block(&reopened, "STRETCH").unwrap();
        assert!(matches!(graph.actions[0].kind, dynblock::ActionKind::Scale { .. }));
        assert_eq!(graph.actions[0].selection.len(), 1);
    }
}

#[test]
fn scale_choice_is_unavailable_after_the_first_stretch_corner() {
    let mut s = editor();
    s.execute("bactiontool", &json!({"type":"scale", "handle":swing(&s).hex()})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    let before = format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_action);
    s.set_selection(vec![swing(&s)]);
    s.start("bactiontool").unwrap();
    s.cmdline("1,-1").unwrap();
    let prompt = s.current_prompt().unwrap();
    assert!(prompt.match_keyword("Scale").is_none());
    s.cmdline("Scale").unwrap();
    assert_eq!(s.current_prompt(), Some(prompt));
    assert_eq!(format!("{:?}", s.state().unwrap().block_edit.as_ref().unwrap().pending_action), before);
    assert!(!s.state().unwrap().block_unsaved());
    s.cancel();
}

#[test]
fn real_window_selection_frame_preview_save_reopen_and_grip_affect_only_selected_line() {
    let mut s = editor();
    s.cmdline("BACTIONTOOL").expect("interactive BACTIONTOOL starts without JSON frame");
    assert!(s.current_prompt().unwrap().accept.select);
    select_swing(&mut s);
    assert!(s.preview(Vec2::ZERO).is_empty());
    s.input(Input::Point(Vec2::new(1.0, -1.0))).unwrap();
    let p = s.current_prompt().unwrap();
    assert!(p.corner);
    assert_eq!(p.base, Some(Vec2::new(1.0, -1.0)));
    let preview = s.preview(Vec2::new(3.0, 2.0));
    assert_eq!(preview.len(), 1);
    let EntityKind::LwPolyline(poly) = &preview[0].kind else { panic!("frame outline") };
    assert!(poly.closed);
    assert_eq!(
        poly.vertices.iter().map(|v| v.p).collect::<Vec<_>>(),
        vec![Vec2::new(1.0, -1.0), Vec2::new(3.0, -1.0), Vec2::new(3.0, 2.0), Vec2::new(1.0, 2.0)]
    );
    s.cmdline("@2,3").unwrap();
    assert!(s.running.is_none());
    assert!(s.state().unwrap().block_unsaved());
    s.cmdline("BSAVE").unwrap();
    assert!(!s.state().unwrap().block_unsaved());
    s.cmdline("BCLOSE").unwrap();
    assert!(s.state().unwrap().block_edit.is_none());
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut d = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "STRETCH").unwrap();
    assert_eq!((graph.parameters.len(), graph.actions.len()), (1, 1));
    assert_eq!(graph.actions[0].selection.len(), 1);
    assert_eq!(graph.actions[0].name, "Stretch1");
    assert!(matches!(&graph.actions[0].kind, dynblock::ActionKind::Stretch { .. }));
    let reference = d.model.iter().find(|e| matches!(&e.kind, EntityKind::Insert(_))).unwrap().handle;
    let end = dynblock::grips(&d, reference).into_iter().find(|g| g.part == GripPart::End).unwrap();
    dynblock::drag_grip(&mut d, reference, end.node, end.part, Vec2::new(105.0, 0.0)).unwrap();
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("reference") };
    let lines = d
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.x, l.a.y, l.b.x, l.b.y)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(lines.contains(&(5.0, 0.0, 5.0, 1.0)), "selected swing moves");
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "unselected leaf stays");
}

/// Lookup's interactive BACTIONTOOL: two point picks author the paired input Linear parameter
/// and a minimal 2-row default table (distance 0 -> "State1", the picked distance -> "State2",
/// unmatched "Custom") — the same "interactive authors a sensible minimal default; full
/// customization still needs JSON" pattern already established for Visibility.
#[test]
fn lookup_interactive_authors_input_parameter_and_minimal_table_round_trips_through_dxf() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    s.cmdline("BACTIONTOOL").expect("interactive Lookup action tool starts");
    assert!(s.current_prompt().unwrap().accept.point);
    s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
    assert_eq!(s.current_prompt().unwrap().base, Some(Vec2::new(0.0, 0.0)));
    s.input(Input::Point(Vec2::new(4.0, 0.0))).unwrap();
    assert!(s.running.is_none());
    let be = s.state().unwrap().block_edit.clone().unwrap();
    assert!(matches!(be.pending_action, Some(cadcraft_engine::blockedit::PendingAction::Lookup(_))));
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": false})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "STRETCH").unwrap();
    assert_eq!(graph.parameters.len(), 2, "the Lookup parameter plus its input Linear parameter");
    assert_eq!(graph.actions.len(), 1);
    let dynblock::ActionKind::Lookup { rows, .. } = &graph.actions[0].kind else { panic!("Lookup action") };
    assert_eq!(rows.len(), 2);
}

/// Cancelling at either point-pick stage leaves no pending action and doesn't touch the drawing.
#[test]
fn lookup_interactive_cancellation_at_either_stage_leaves_no_pending_action() {
    for second_point in [false, true] {
        let mut s = editor();
        s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
        s.set_selection(Vec::new());
        s.start("bactiontool").unwrap();
        if second_point {
            s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
        }
        s.input(Input::Cancel).unwrap();
        assert!(s.running.is_none());
        assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
    }
}

/// A same-point pick for the input parameter's base/end is rejected (same rule every other
/// two-point parameter/action factory in this file already enforces), and the prompt stays up
/// for a retry rather than silently authoring a degenerate zero-length input parameter.
#[test]
fn lookup_interactive_same_point_twice_reprompts_without_authoring() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    s.start("bactiontool").unwrap();
    s.input(Input::Point(Vec2::new(1.0, 1.0))).unwrap();
    // A repeated identical point is treated as a no-op pick (same layer every other two-point
    // parameter/action factory in this crate relies on), not forwarded to the machine's own
    // same-point JSON validation: the endpoint prompt simply stays up for a real retry.
    s.input(Input::Point(Vec2::new(1.0, 1.0))).unwrap();
    assert!(s.running.is_some(), "the endpoint prompt stays up for a retry");
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
}

/// A pending Lookup action's table can be re-authored in place (the Block Authoring Palette's
/// row editor's own commit path): a follow-up `bactiontool` call omitting `input` replaces
/// `rows`/`unmatched`/`name` without re-picking the two points, and the result still writes the
/// same three graph members (input parameter, Lookup parameter, Lookup action) BSAVE always
/// does — round-tripped through a real DXF write and read.
#[test]
fn lookup_in_place_edit_replaces_rows_unmatched_and_name_and_round_trips_through_dxf() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    s.execute(
        "bactiontool",
        &json!({"type": "lookup", "input": {"base": [0.0, 0.0], "end": [4.0, 0.0]}, "rows": [["0", "State1"], ["4", "State2"]], "unmatched": "Custom"}),
    )
    .unwrap();
    let before_input = match &s.state().unwrap().block_edit.as_ref().unwrap().pending_action {
        Some(cadcraft_engine::blockedit::PendingAction::Lookup(a)) => a.inputs.clone(),
        other => panic!("expected a pending Lookup action, got {other:?}"),
    };
    // The in-place edit omits `input` entirely: it must reuse the already-authored one rather
    // than requiring the two points to be re-picked.
    s.execute(
        "bactiontool",
        &json!({"type": "lookup", "rows": [["0", "Small"], ["4", "Medium"], ["8", "Large"]], "unmatched": "Other", "name": "SizeLookup"}),
    )
    .unwrap();
    let after = match &s.state().unwrap().block_edit.as_ref().unwrap().pending_action {
        Some(cadcraft_engine::blockedit::PendingAction::Lookup(a)) => a.clone(),
        other => panic!("expected a pending Lookup action, got {other:?}"),
    };
    assert_eq!(after.inputs, before_input, "the input parameter is reused, not re-authored");
    assert_eq!(
        after.rows,
        vec![vec!["0".to_string(), "Small".to_string()], vec!["4".to_string(), "Medium".to_string()], vec!["8".to_string(), "Large".to_string()]]
    );
    assert_eq!(after.unmatched, "Other");
    assert_eq!(after.name, "SizeLookup");
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": false})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "STRETCH").unwrap();
    assert_eq!(graph.parameters.len(), 2, "the Lookup parameter plus its input Linear parameter");
    assert_eq!(graph.actions.len(), 1);
    assert_eq!(graph.actions[0].name, "SizeLookup");
    let dynblock::ActionKind::Lookup { rows, columns } = &graph.actions[0].kind else { panic!("Lookup action") };
    assert_eq!(rows.len(), 3, "the updated 3-row table, not the create call's original 2 rows");
    assert_eq!(columns.iter().find(|c| c.lookup).map(|c| c.unmatched.as_str()), Some("Other"));
}

/// Omitting a field on the in-place edit keeps its current value instead of resetting it to the
/// create path's own hardcoded defaults ("Custom"/"Lookup1") — editing only `rows` must not
/// silently rename an already-named table or drop a custom `unmatched` label.
#[test]
fn lookup_in_place_edit_omitted_fields_keep_their_current_value_not_create_defaults() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    s.execute(
        "bactiontool",
        &json!({
            "type": "lookup",
            "input": {"base": [0.0, 0.0], "end": [4.0, 0.0]},
            "rows": [["0", "State1"], ["4", "State2"]],
            "unmatched": "Already Custom",
            "name": "KeptName",
        }),
    )
    .unwrap();
    // Only `rows` is sent; `unmatched`/`name` must stay as they were, not revert to the create
    // path's "Custom"/"Lookup1" defaults.
    s.execute("bactiontool", &json!({"type": "lookup", "rows": [["0", "Only"]]})).unwrap();
    let after = match &s.state().unwrap().block_edit.as_ref().unwrap().pending_action {
        Some(cadcraft_engine::blockedit::PendingAction::Lookup(a)) => a.clone(),
        other => panic!("expected a pending Lookup action, got {other:?}"),
    };
    assert_eq!(after.rows, vec![vec!["0".to_string(), "Only".to_string()]]);
    assert_eq!(after.unmatched, "Already Custom");
    assert_eq!(after.name, "KeptName");
}

/// Hostile row counts never panic: an in-place edit beyond `MAX_LOOKUP_ROWS`, or down to zero
/// rows, is refused with a normal error and leaves the previously pending table untouched.
#[test]
fn lookup_in_place_edit_hostile_row_counts_refuse_without_panicking_or_changing_pending_table() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    s.execute(
        "bactiontool",
        &json!({"type": "lookup", "input": {"base": [0.0, 0.0], "end": [4.0, 0.0]}, "rows": [["0", "State1"], ["4", "State2"]]}),
    )
    .unwrap();
    let before = match &s.state().unwrap().block_edit.as_ref().unwrap().pending_action {
        Some(cadcraft_engine::blockedit::PendingAction::Lookup(a)) => a.clone(),
        other => panic!("expected a pending Lookup action, got {other:?}"),
    };
    // Empty rows.
    let err = s.execute("bactiontool", &json!({"type": "lookup", "rows": []})).expect_err("empty rows must be refused");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)));
    // One past the cap, built without allocating anywhere close to a hostile amount up front.
    let too_many: Vec<[String; 2]> = (0..=dynblock::MAX_LOOKUP_ROWS).map(|i| [i.to_string(), i.to_string()]).collect();
    let err = s.execute("bactiontool", &json!({"type": "lookup", "rows": too_many})).expect_err("over-cap rows must be refused");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)));
    // Reject blank cells before accepting the pending action, not only at BSAVE.
    let err = s.execute("bactiontool", &json!({"type": "lookup", "rows": [[" ", "State1"]]})).expect_err("blank input cell must be refused");
    assert!(err.to_string().contains("non-empty"), "{err}");
    let err = s.execute("bactiontool", &json!({"type": "lookup", "rows": [["0", ""]]})).expect_err("blank output cell must be refused");
    assert!(err.to_string().contains("non-empty"), "{err}");
    let after = match &s.state().unwrap().block_edit.as_ref().unwrap().pending_action {
        Some(cadcraft_engine::blockedit::PendingAction::Lookup(a)) => a.clone(),
        other => panic!("expected a pending Lookup action, got {other:?}"),
    };
    assert_eq!(after, before, "a refused edit must not change the still-pending table");
}

/// Omitting `input` when there is no pending Lookup action at all (nothing to reuse) is refused
/// rather than authoring a Lookup action with no input parameter.
#[test]
fn lookup_action_without_input_and_without_an_existing_pending_action_is_refused() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    let err = s.execute("bactiontool", &json!({"type": "lookup", "rows": [["0", "State1"]]})).expect_err("no input and nothing pending to reuse");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)));
    assert!(err.to_string().contains("input"), "{err}");
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
}

/// Two input Linear parameters (Width, Height), each independently driving which row of a
/// 3-row table matches — real AutoCAD's own `BLOCKLOOKUPPARAMETER` model of any number of input
/// columns, not just one. Authors through the JSON `inputs`/`rows` form, round-trips through a
/// real DXF write+read, then drives EVERY input parameter's own value (one at a time and
/// together) to prove the Lookup table really evaluates on more than one input, not just the
/// first.
#[test]
fn lookup_multi_input_table_authors_round_trips_and_evaluates_every_input() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    s.execute(
        "bactiontool",
        &json!({
            "type": "lookup",
            "inputs": [
                {"base": [0.0, 0.0], "end": [4.0, 0.0], "label": "Width"},
                {"base": [0.0, -1.0], "end": [0.0, 1.0], "label": "Height"},
            ],
            "rows": [["1", "1", "Small"], ["4", "1", "Medium"], ["4", "2", "Large"]],
            "unmatched": "Custom",
        }),
    )
    .unwrap();
    let be = s.state().unwrap().block_edit.clone().unwrap();
    match &be.pending_action {
        Some(cadcraft_engine::blockedit::PendingAction::Lookup(a)) => {
            assert_eq!(a.inputs.len(), 2);
            assert_eq!(a.inputs[0].label, "Width");
            assert_eq!(a.inputs[1].label, "Height");
            assert_eq!(a.rows.len(), 3);
            assert!(a.rows.iter().all(|r| r.len() == 3));
        }
        other => panic!("expected a pending multi-input Lookup action, got {other:?}"),
    }
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let bytes = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut d = cadcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "STRETCH").unwrap();
    assert_eq!(graph.parameters.len(), 3, "the Lookup parameter plus its two input Linear parameters");
    assert_eq!(graph.actions.len(), 1);
    let dynblock::ActionKind::Lookup { columns, rows } = &graph.actions[0].kind else { panic!("Lookup action") };
    assert_eq!(columns.len(), 3, "two input columns plus one output column");
    assert_eq!(columns.iter().filter(|c| !c.lookup).count(), 2);
    assert_eq!(rows.len(), 3);

    // The real reference INSERT this block's own `editor()` setup already placed.
    let insert = d
        .model
        .iter()
        .find(|e| matches!(&e.kind, cadcraft_doc::EntityKind::Insert(i) if i.block.eq_ignore_ascii_case("STRETCH")))
        .expect("the editor() fixture's own reference")
        .handle;

    let size = |d: &cadcraft_doc::Drawing, insert: cadcraft_doc::Handle| -> Option<String> {
        dynblock::custom_properties(d, insert).and_then(|(_, ps)| ps.into_iter().find(|p| p.name == "Lookup1").map(|p| p.value))
    };

    // Row 2 ("4","1" -> Medium): driving ONLY the first input (Width) to the matching value.
    dynblock::set_property(&mut d, insert, "Width", "4").unwrap();
    dynblock::set_property(&mut d, insert, "Height", "1").unwrap();
    assert_eq!(size(&d, insert).as_deref(), Some("Medium"), "Width=4, Height=1 matches row 2");

    // Row 3 ("4","2" -> Large): now driving ONLY the SECOND input (Height) — proving the table
    // re-evaluates on a change to a non-first input column, not just the first one.
    dynblock::set_property(&mut d, insert, "Height", "2").unwrap();
    assert_eq!(size(&d, insert).as_deref(), Some("Large"), "changing Height alone re-matches row 3");

    // Row 1 ("1","1" -> Small): driving BOTH inputs back down together.
    dynblock::set_property(&mut d, insert, "Width", "1").unwrap();
    dynblock::set_property(&mut d, insert, "Height", "1").unwrap();
    assert_eq!(size(&d, insert).as_deref(), Some("Small"), "Width=1, Height=1 matches row 1");

    // No row has ("1","2"): the mismatch is "Custom", not a stale previous match.
    dynblock::set_property(&mut d, insert, "Width", "1").unwrap();
    dynblock::set_property(&mut d, insert, "Height", "2").unwrap();
    assert_eq!(size(&d, insert).as_deref(), Some("Custom"), "no row has Width=1,Height=2");

    // A second real DXF round trip keeps the two-input table and its latest evaluated value.
    let again = cadcraft_io::read_dxf(cadcraft_io::write_dxf(&d).as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&again, "STRETCH").unwrap();
    assert_eq!(graph.parameters.len(), 3);
    let dynblock::ActionKind::Lookup { columns, .. } = &graph.actions[0].kind else { panic!("Lookup action") };
    assert_eq!(columns.len(), 3);
}

/// Authoring a Lookup action whose row width doesn't match `inputs.len() + 1` — too few or too
/// many cells per row — is refused by the engine command itself (before ever reaching
/// `author_lookup`), leaving no pending action behind; mirrors the hostile-shape tests already
/// proven at the `cadcraft_doc::dynblock::author_lookup` level.
#[test]
fn lookup_multi_input_row_width_mismatch_is_refused_without_panicking_or_authoring() {
    let mut s = editor();
    s.execute("bparameter", &json!({"type": "lookup", "at": [0.0, -2.0]})).unwrap();
    s.set_selection(Vec::new());
    let inputs = json!([
        {"base": [0.0, 0.0], "end": [4.0, 0.0]},
        {"base": [0.0, -1.0], "end": [0.0, 1.0]},
    ]);
    // Rows have only 2 cells each; two inputs need 3.
    let err = s
        .execute("bactiontool", &json!({"type": "lookup", "inputs": inputs, "rows": [["0", "Small"], ["4", "Large"]]}))
        .expect_err("a 2-cell row with 2 inputs must be refused");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)));
    assert!(err.to_string().contains("exactly"), "{err}");
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());

    // An empty `inputs` array is refused the same way a missing `input`/`inputs` is.
    let err =
        s.execute("bactiontool", &json!({"type": "lookup", "inputs": [], "rows": [["Small"]]})).expect_err("an empty inputs array must be refused");
    assert!(!matches!(err, cadcraft_engine::EngineError::Internal(..)));
    assert!(s.state().unwrap().block_edit.as_ref().unwrap().pending_action.is_none());
}
