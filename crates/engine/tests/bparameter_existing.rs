//! Existing-graph metadata edits preserve the original raw graph, not a regenerated subset.
use std::sync::Arc;

use cadcraft_doc::dynblock::{self, ParameterKind};
use cadcraft_doc::{EntityKind, RawTag};
use cadcraft_engine::{EngineError, Session};
use serde_json::json;

fn reopened_editor() -> Session {
    editor_for("linear")
}

fn editor_for(kind: &str) -> Session {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "EDIT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "EDIT", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    let selected = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.execute("bparameter", &json!({"type": kind, "at": [0, 0], "base": [0, 0], "end": [2, 0], "label": "Width"})).unwrap();
    let action = match kind {
        "linear" => "scale",
        "rotation" => "rotate",
        "point" => "move",
        "flip" => "flip",
        "xy" | "polar" => "move",
        _ => panic!("fixture kind"),
    };
    s.execute("bactiontool", &json!({"type": action, "handles": [selected.hex()]})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
    let handle = graph.parameters[0].handle;
    let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
    let parameter = foreign.objects.iter_mut().find(|o| o.handle == handle).unwrap();
    parameter
        .tags
        .extend([RawTag { code: 100, value: "CadcraftTestOpaqueData".into() }, RawTag { code: 300, value: "must survive metadata edit".into() }]);
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let drawing = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let mut reopened = Session::new();
    reopened.state_mut().unwrap().doc = Arc::new(drawing);
    reopened.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    reopened
}

#[test]
fn saved_parameter_geometry_refuses_unreadable_coordinate_order() {
    for kind in ["linear", "rotation", "point", "flip", "xy", "polar"] {
        for damage in ["reordered XY", "nonadjacent Z", "end before base"] {
            if kind == "point" && damage == "end before base" {
                continue;
            }
            let mut s = editor_for(kind);
            let parameter = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().parameters[0].handle;
            let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
            let object = foreign.objects.iter_mut().find(|o| o.handle == parameter).unwrap();
            let x = object.tags.iter().position(|t| t.code == 1010).unwrap();
            let y = object.tags.iter().position(|t| t.code == 1020).unwrap();
            let z = object.tags.iter().position(|t| t.code == 1030).unwrap();
            match damage {
                "reordered XY" => object.tags.swap(x, y),
                "nonadjacent Z" => object.tags.insert(z, RawTag { code: 999, value: "opaque gap".into() }),
                "end before base" => {
                    let end = object.tags.iter().position(|t| t.code == 1011).unwrap();
                    let end_tags: Vec<_> = object.tags.drain(end..end + 3).collect();
                    object.tags.splice(x..x, end_tags);
                }
                _ => panic!("fixture"),
            }
            let before = s.state().unwrap().doc.clone();
            let request = if kind == "point" { json!({"node":1,"at":[8,9,6]}) } else { json!({"node":1,"base":[8,9,6],"end":[12,13,6]}) };
            let error = s.execute("bparameter", &request).unwrap_err();
            assert!(!matches!(error, EngineError::Internal(..)), "{kind}, {damage}: {error}");
            assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{kind}, {damage}");
        }
    }
}

#[test]
fn existing_parameter_metadata_edit_preserves_raw_graph_and_round_trips() {
    let mut s = reopened_editor();
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
    let p = &graph.parameters[0];
    let before = s.doc().unwrap().foreign.clone();
    assert!(!s.state().unwrap().block_unsaved());
    s.execute("bparameter", &json!({"node": p.node, "label": "Opening", "description": "Clear width"})).unwrap();
    assert!(s.state().unwrap().block_unsaved());
    let mut expected = (*before).clone();
    let object = expected.objects.iter_mut().find(|o| o.handle == p.handle).unwrap();
    for tag in &mut object.tags {
        if tag.code == 305 {
            tag.value = "Opening".into();
        }
        if tag.code == 306 {
            tag.value = "Clear width".into();
        }
    }
    assert_eq!(*s.doc().unwrap().foreign, expected, "all other tags, handles, objects and dictionaries stay exact");
    s.execute("bsave", &json!({})).unwrap();
    assert!(!s.state().unwrap().block_unsaved());
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    assert_eq!((graph.parameters.len(), graph.actions.len()), (1, 1));
    let ParameterKind::Linear { label, description, .. } = &graph.parameters[0].kind else { panic!("linear") };
    assert_eq!((label.as_str(), description.as_str()), ("Opening", "Clear width"));
    assert!(d.foreign.objects.iter().any(|o| o.tags.iter().any(|t| t.value == "must survive metadata edit")));
    let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut d, reference, "Opening", "4").unwrap();
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
    let EntityKind::Line(line) = &d.block(&ins.block).unwrap().entities.iter().next().unwrap().kind else { panic!("line") };
    assert!((line.b.x - 4.0).abs() < 1e-9, "action still scales the geometry");
}

#[test]
fn metadata_edit_is_undoable_and_discard_keeps_the_host_graph() {
    let mut s = reopened_editor();
    let original = s.doc().unwrap().foreign.clone();
    s.execute("bparameter", &json!({"node": 1, "label": "Opening"})).unwrap();
    let edited = s.doc().unwrap().foreign.clone();
    s.execute("undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().foreign, original);
    s.execute("redo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().foreign, edited);
    let live = s.state().unwrap().doc.clone();
    let recovery = s.state().unwrap().recovery_drawing().unwrap();
    assert!(Arc::ptr_eq(&live, &s.state().unwrap().doc));
    let text = cadcraft_io::write_dxf(&recovery);
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    assert_eq!(dynblock::dynamic_block(&d, "EDIT").unwrap().parameters[0].kind.label(), Some("Opening"));
    s.execute("bclose", &json!({"save": false})).unwrap();
    assert_eq!(s.doc().unwrap().foreign, original, "discard must not mutate the host graph");
}

#[test]
fn all_supported_metadata_types_keep_connections_and_allow_description_only_edits() {
    for kind in ["linear", "rotation", "point", "flip", "xy", "polar"] {
        let mut s = editor_for(kind);
        let before = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
        s.execute("bparameter", &json!({"node": 1, "description": "Revised"})).unwrap();
        let changed = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
        assert_eq!(changed.parameters[0].kind.label(), Some("Width"));
        assert_eq!(changed.actions, before.actions);
        s.execute("bclose", &json!({"save": true})).unwrap();
        let text = cadcraft_io::write_dxf(s.doc().unwrap());
        let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
        let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
        let description = match &graph.parameters[0].kind {
            ParameterKind::Linear { description, .. }
            | ParameterKind::Rotation { description, .. }
            | ParameterKind::Point { description, .. }
            | ParameterKind::Flip { description, .. }
            | ParameterKind::Xy { description, .. }
            | ParameterKind::Polar { description, .. } => description,
            _ => panic!("fixture kind"),
        };
        assert_eq!(description, "Revised", "{kind}");
    }
}

#[test]
fn identical_metadata_is_a_noop_and_subclass_ambiguity_refuses_without_mutation() {
    let mut s = reopened_editor();
    let before = s.state().unwrap().doc.clone();
    s.execute("bparameter", &json!({"node": 1, "label": "Width"})).unwrap();
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    assert!(!s.state().unwrap().block_unsaved());
    let handle = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().parameters[0].handle;
    let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
    let parameter = foreign.objects.iter_mut().find(|o| o.handle == handle).unwrap();
    // Same group code in another subclass must not be touched.
    parameter.tags.push(RawTag { code: 305, value: "Opaque label".into() });
    s.execute("bparameter", &json!({"node": 1, "label": "Opening"})).unwrap();
    assert_eq!(s.doc().unwrap().foreign.objects.iter().find(|o| o.handle == handle).unwrap().tags.last().unwrap().value, "Opaque label");
    let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
    let parameter = foreign.objects.iter_mut().find(|o| o.handle == handle).unwrap();
    parameter.tags.extend([RawTag { code: 100, value: "AcDbBlockLinearParameter".into() }, RawTag { code: 305, value: "Duplicate".into() }]);
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bparameter", &json!({"node": 1, "label": "Unsafe"})).unwrap_err();
    assert!(error.to_string().contains("Ambiguous subclass"));
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn malformed_raw_node_ids_refuse_without_editing() {
    for damage in ["missing", "invalid", "duplicate"] {
        let mut s = reopened_editor();
        let handle = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().parameters[0].handle;
        let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
        let parameter = foreign.objects.iter_mut().find(|o| o.handle == handle).unwrap();
        let at = parameter.tags.iter().position(|t| t.code == 90).unwrap();
        match damage {
            "missing" => {
                parameter.tags.remove(at);
            }
            "invalid" => {
                parameter.tags[at].value = "invalid".into();
            }
            "duplicate" => {
                parameter.tags.insert(at + 1, RawTag { code: 90, value: "1".into() });
            }
            _ => panic!("fixture"),
        }
        let node = if damage == "duplicate" { 1 } else { 0 };
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter", &json!({"node": node, "label": "Unsafe"})).expect_err(damage);
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{damage}");
    }
}

#[test]
fn node_collisions_with_grips_and_opaque_members_refuse_without_editing() {
    for kind in ["BLOCKTESTGRIP", "CADCRAFT_TEST_OPAQUE"] {
        let mut s = reopened_editor();
        let graph = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
        let handle = graph.actions[0].handle;
        let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
        let member = foreign.objects.iter_mut().find(|o| o.handle == handle).unwrap();
        member.kind = kind.into();
        member.tags.iter_mut().find(|t| t.code == 90).unwrap().value = "1".into();
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter", &json!({"node": 1, "label": "Unsafe"})).expect_err(kind);
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{kind}");
    }
}

#[test]
fn existing_parameter_geometry_edit_preserves_raw_graph_and_moves_the_live_action() {
    let mut s = reopened_editor();
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
    let p = &graph.parameters[0];
    let before = s.doc().unwrap().foreign.clone();
    s.execute("bparameter", &json!({"node": p.node, "base": [0, 0], "end": [5, 0]})).unwrap();
    let mut expected = (*before).clone();
    let object = expected.objects.iter_mut().find(|o| o.handle == p.handle).unwrap();
    for tag in &mut object.tags {
        if tag.code == 1011 {
            tag.value = "5".into();
        }
    }
    assert_eq!(*s.doc().unwrap().foreign, expected, "only the end-point tag changes");
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    let ParameterKind::Linear { base, end, .. } = &graph.parameters[0].kind else { panic!("linear") };
    assert_eq!((base.x, end.x), (0.0, 5.0), "the parameter's own definition geometry moved");
    let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
    let EntityKind::Line(line) = &d.block(&ins.block).unwrap().entities.iter().next().unwrap().kind else { panic!("line") };
    assert!((line.b.x - 2.0).abs() < 1e-9, "a reference's own recorded value is untouched by a definition edit");
}

#[test]
fn geometry_edit_on_all_supported_kinds_and_combined_metadata_edit_round_trips() {
    for kind in ["linear", "rotation", "point", "flip", "xy", "polar"] {
        let mut s = editor_for(kind);
        let request = if kind == "point" {
            json!({"node": 1, "at": [1, 1], "label": "Moved"})
        } else {
            json!({"node": 1, "base": [0, 0], "end": [0, 3], "label": "Moved"})
        };
        s.execute("bparameter", &request).unwrap();
        s.execute("bclose", &json!({"save": true})).unwrap();
        let text = cadcraft_io::write_dxf(s.doc().unwrap());
        let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
        let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
        let (label, point) = match &graph.parameters[0].kind {
            ParameterKind::Linear { label, end, .. }
            | ParameterKind::Rotation { label, end, .. }
            | ParameterKind::Flip { label, end, .. }
            | ParameterKind::Xy { label, end, .. }
            | ParameterKind::Polar { label, end, .. } => (label, *end),
            ParameterKind::Point { label, at, .. } => (label, *at),
            _ => panic!("fixture kind"),
        };
        assert_eq!(label, "Moved", "{kind}");
        let expected = if kind == "point" { (1.0, 1.0) } else { (0.0, 3.0) };
        assert_eq!((point.x, point.y), expected, "{kind}");
    }
}

#[test]
fn malformed_geometry_requests_refuse_without_mutation() {
    let mut s = reopened_editor();
    for request in [
        json!({"node": 1, "base": [0, 0], "end": [0, 0]}),
        json!({"node": 1, "at": [1, 1]}),
        json!({"node": 1, "base": [f64::NAN, 0.0]}),
        json!({"node": 1}),
        json!({"node": 1, "frame": [[0, 0]]}),
    ] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter", &request).expect_err(&request.to_string());
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    }
}

#[test]
fn resending_an_unchanged_coordinate_alongside_a_real_edit_keeps_its_original_text() {
    let mut s = reopened_editor();
    // The fixture authors base/end at [0,0]/[2,0]; DXF round-tripping stores "0.0" for the
    // untouched coordinates. Resending base unchanged must not reformat it to "0".
    let before = s.doc().unwrap().foreign.clone();
    s.execute("bparameter", &json!({"node": 1, "base": [0, 0], "end": [5, 0]})).unwrap();
    let base_tags: Vec<&str> = before.objects[0].tags.iter().filter(|t| matches!(t.code, 1010 | 1020 | 1030)).map(|t| t.value.as_str()).collect();
    let after_tags: Vec<&str> =
        s.doc().unwrap().foreign.objects[0].tags.iter().filter(|t| matches!(t.code, 1010 | 1020 | 1030)).map(|t| t.value.as_str()).collect();
    assert_eq!(base_tags, after_tags, "base's original text survives an unchanged resend");
}

#[test]
fn a_narrower_value_set_edit_keeps_previously_set_limits_in_the_other_fields() {
    let mut s = reopened_editor();
    s.execute("bparameter", &json!({"node": 1, "minimum": 1, "maximum": 10})).unwrap();
    s.execute("bparameter", &json!({"node": 1, "increment": 5})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    let ParameterKind::Linear { values, .. } = &graph.parameters[0].kind else { panic!("linear") };
    assert_eq!((values.minimum, values.maximum, values.increment), (1.0, 10.0, 5.0), "increment-only edit must not drop minimum/maximum");
}

#[test]
fn existing_linear_value_set_edit_preserves_raw_graph_and_still_clamps_live() {
    let mut s = reopened_editor();
    let before = s.doc().unwrap().foreign.clone();
    s.execute("bparameter", &json!({"node": 1, "minimum": 1, "maximum": 10, "increment": 2})).unwrap();
    let mut expected = (*before).clone();
    let object = &mut expected.objects[0];
    let start = object.tags.iter().position(|t| t.code == 307).unwrap();
    let region_end = object.tags.iter().skip(start).position(|t| t.code == 100).map_or(object.tags.len(), |i| start + i);
    object.tags.splice(
        start..region_end,
        [
            RawTag { code: 307, value: String::new() },
            RawTag { code: 96, value: "7".into() },
            RawTag { code: 141, value: "1".into() },
            RawTag { code: 142, value: "10".into() },
            RawTag { code: 143, value: "2".into() },
            RawTag { code: 175, value: "0".into() },
        ],
    );
    assert_eq!(*s.doc().unwrap().foreign, expected, "only the value-set region changes");
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut d, reference, "Width", "20").unwrap();
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
    let EntityKind::Line(line) = &d.block(&ins.block).unwrap().entities.iter().next().unwrap().kind else { panic!("line") };
    assert!((line.b.x - 10.0).abs() < 1e-9, "the new maximum (10) still clamps a typed value (20)");
}

#[test]
fn existing_rotation_value_set_edit_is_authored_in_degrees_but_stored_in_radians() {
    let mut s = editor_for("rotation");
    s.execute("bparameter", &json!({"node": 1, "minimum": 0, "maximum": 90})).unwrap();
    s.execute("bparameter", &json!({"node": 1, "increment": 5})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    let ParameterKind::Rotation { values, .. } = &graph.parameters[0].kind else { panic!("rotation") };
    assert!((values.maximum - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "90 degrees stored as radians, kept across a later increment-only edit");
    assert!((values.increment - 5.0_f64.to_radians()).abs() < 1e-9, "increment authored in degrees, stored in radians");
}

#[test]
fn value_set_editing_is_scoped_to_linear_and_rotation_and_refuses_a_hand_edited_region() {
    for kind in ["point", "flip"] {
        let mut s = editor_for(kind);
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter", &json!({"node": 1, "minimum": 1})).unwrap_err();
        assert!(!matches!(error, EngineError::Internal(..)), "{error}: {kind}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{kind}");
    }
    let mut s = reopened_editor();
    let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
    // Removing the list-count tag breaks the expected code sequence, not just a value.
    let at = foreign.objects[0].tags.iter().position(|t| t.code == 175).unwrap();
    foreign.objects[0].tags.remove(at);
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bparameter", &json!({"node": 1, "minimum": 1})).unwrap_err();
    assert!(error.to_string().contains("safely rewrite"));
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn malformed_value_set_requests_refuse_without_mutation() {
    let mut s = reopened_editor();
    for request in [json!({"node": 1, "minimum": 5, "maximum": 1}), json!({"node": 1, "minimum": f64::NAN}), json!({"node": 1, "list": [1, "x"]})] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter", &request).expect_err(&request.to_string());
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    }
}

#[test]
fn rejected_metadata_edits_leave_editor_identity_and_dirty_state_unchanged() {
    let mut s = reopened_editor();
    for request in [
        json!({"node": 999, "label": "Missing"}),
        json!({"node": "1", "label": "Wrong node type"}),
        json!({"node": 1, "label": " "}),
        json!({"node": 1, "description": 3}),
        json!({"node": 1}),
    ] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter", &request).unwrap_err();
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
        assert!(!s.state().unwrap().block_unsaved());
    }
}

/// Alignment pairs with no action (unlike every other two-point kind in `editor_for`), so its
/// own small fixture: author one directly, BSAVE/BCLOSE, reopen, then edit its `base`/`end`
/// through BPARAMETER's existing-node form exactly as Linear/Rotation/etc already proved.
#[test]
fn existing_alignment_parameter_geometry_edit_round_trips() {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "EDIT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "EDIT", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    s.execute("bparameter", &json!({"type": "alignment", "base": [0, 0], "end": [2, 0]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    assert!(dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().parameters[0].kind.label().is_none(), "Alignment shows no Properties entry");
    s.execute("bparameter", &json!({"node": 1, "base": [0, 0], "end": [0, 5]})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    let ParameterKind::Alignment { base, end } = &graph.parameters[0].kind else { panic!("alignment") };
    assert_eq!((base.x, base.y, end.x, end.y), (0.0, 0.0, 0.0, 5.0));
}

/// BasePoint's own `at` is written three times in the raw graph (`author::base_point_object`'s
/// own doc comment); an edit must keep all three copies in sync, never just the one
/// `authoring_grips`/`edited_parameter_fields` read back from.
#[test]
fn existing_basepoint_parameter_geometry_edit_keeps_both_raw_copies_in_sync() {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "EDIT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "EDIT", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    s.execute("bparameter", &json!({"type": "basepoint", "at": [2, 0]})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    s.execute("bparameter", &json!({"node": 1, "at": [7, 9]})).unwrap();
    let handle = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().parameters[0].handle;
    let object = s.doc().unwrap().foreign.objects.iter().find(|o| o.handle == handle).unwrap().clone();
    let points: Vec<(i32, f64)> = object.tags.iter().filter(|t| matches!(t.code, 1010..=1012)).map(|t| (t.code, t.value.parse().unwrap())).collect();
    for (code, x) in &points {
        assert_eq!(*x, 7.0, "code {code}'s x must also move to the new point");
    }
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    let ParameterKind::BasePoint { at } = &graph.parameters[0].kind else { panic!("basepoint") };
    assert_eq!((at.x, at.y), (7.0, 9.0));
}

/// Lookup's own geometry (`at`) and metadata (`label`/`description`) edit through the same
/// existing-node BPARAMETER form, independent of its paired input Linear parameter and the
/// lookup table action (both left exactly as authored).
#[test]
fn existing_lookup_parameter_geometry_and_metadata_edit_round_trips() {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "EDIT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "EDIT", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    let r = s.execute("bparameter", &json!({"type": "lookup", "at": [2.0, 1.0], "label": "Size1"})).unwrap();
    let node = r["node"].as_i64().unwrap() as i32;
    s.execute(
        "bactiontool",
        &json!({"type": "lookup", "input": {"base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width"}, "rows": [["2", "Small"]], "unmatched": "Custom", "name": "Lookup1"}),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    s.execute("bparameter", &json!({"node": node, "at": [9, 4], "label": "Size2", "description": "Revised"})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    assert_eq!((graph.parameters.len(), graph.actions.len()), (2, 1), "the paired input parameter and lookup table are untouched");
    let lookup = graph.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Lookup { .. })).unwrap();
    let ParameterKind::Lookup { at, label, description } = &lookup.kind else { unreachable!() };
    assert_eq!((at.x, at.y, label.as_str(), description.as_str()), (9.0, 4.0, "Size2", "Revised"));
    let input = graph.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).unwrap();
    let ParameterKind::Linear { base, end, label, .. } = &input.kind else { unreachable!() };
    assert_eq!((base.x, end.x, label.as_str()), (0.0, 2.0, "Width"), "the paired input parameter is untouched");
}

/// Visibility's own geometry (`at`) and metadata (`label`/`description`) edit through the same
/// existing-node BPARAMETER form, independent of its controlled objects and named states (both
/// left exactly as authored).
#[test]
fn existing_visibility_parameter_geometry_and_metadata_edit_round_trips() {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    let h = line["handles"][0].as_str().unwrap().to_string();
    s.execute("block", &json!({"name": "EDIT", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "EDIT", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    s.execute(
        "bparameter",
        &json!({"type": "visibility", "at": [2.0, 1.0], "label": "State1", "handles": [h], "states": [{"name": "On", "visible": [h]}, {"name": "Off", "visible": []}]}),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "EDIT"})).unwrap();
    s.execute("bparameter", &json!({"node": 1, "at": [9, 4], "label": "State2", "description": "Revised"})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    assert_eq!(graph.parameters.len(), 1);
    let ParameterKind::Visibility { at, label, description, controlled, states } = &graph.parameters[0].kind else { panic!("visibility") };
    assert_eq!((at.x, at.y, label.as_str(), description.as_str()), (9.0, 4.0, "State2", "Revised"));
    assert_eq!(controlled.len(), 1, "the controlled-objects list is untouched");
    assert_eq!(states.len(), 2, "the named states are untouched");
}
