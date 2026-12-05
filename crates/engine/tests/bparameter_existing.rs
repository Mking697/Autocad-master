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
    for kind in ["linear", "rotation", "point", "flip"] {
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
            | ParameterKind::Flip { description, .. } => description,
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
    assert!(error.to_string().contains("Ambiguous parameter subclass"));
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
fn rejected_metadata_edits_leave_editor_identity_and_dirty_state_unchanged() {
    let mut s = reopened_editor();
    for request in [
        json!({"node": 999, "label": "Missing"}),
        json!({"node": "1", "label": "Wrong node type"}),
        json!({"node": 1, "label": " "}),
        json!({"node": 1, "description": 3}),
        json!({"node": 1, "label": "Opening", "end": [8, 0]}),
        json!({"node": 1}),
    ] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter", &request).unwrap_err();
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
        assert!(!s.state().unwrap().block_unsaved());
    }
}
