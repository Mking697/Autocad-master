//! Saved action selection edits change real regenerated geometry, not just parsed metadata.
use std::sync::Arc;

use cadcraft_doc::dynblock;
use cadcraft_doc::{EntityKind, Handle};
use cadcraft_engine::Session;
use serde_json::json;

fn editor() -> Session {
    editor_for("move")
}

fn editor_for(action: &str) -> Session {
    let mut s = Session::new();
    let a = s.execute("line", &json!({"points": [[0,0],[2,0]]})).unwrap();
    let b = s.execute("line", &json!({"points": [[0,3],[2,3]]})).unwrap();
    s.execute("block", &json!({"name":"EDIT", "base":[0,0], "handles":[a["handles"][0],b["handles"][0]], "keep":"retain"})).unwrap();
    s.execute("insert", &json!({"name":"EDIT", "at":[10,0]})).unwrap();
    s.execute("bedit", &json!({"name":"EDIT"})).unwrap();
    let first = s.doc().unwrap().model.iter().next().unwrap().handle;
    let parameter = match action {
        "move" => "point",
        "rotate" => "rotation",
        "flip" => "flip",
        _ => "linear",
    };
    s.execute("bparameter", &json!({"type":parameter, "at":[0,0], "base":[0,0], "end":[2,0], "label":"Position"})).unwrap();
    s.execute("bactiontool", &json!({"type":action, "handles":[first.hex()], "frame":[[0,-1],[3,4]]})).unwrap();
    s.execute("bclose", &json!({"save":true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let mut s = Session::new();
    s.state_mut().unwrap().doc = Arc::new(d);
    s.execute("bedit", &json!({"name":"EDIT"})).unwrap();
    s
}

fn handles(s: &Session) -> Vec<Handle> {
    s.doc().unwrap().model.iter().map(|e| e.handle).collect()
}

#[test]
fn saved_action_selection_edit_round_trips_and_moves_only_the_new_selection() {
    let mut s = editor();
    let h = handles(&s);
    let before = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
    s.execute("bactiontool", &json!({"node":2,"handles":[h[1].hex()]})).unwrap();
    let after = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
    assert_eq!(after.parameters, before.parameters);
    assert_eq!(after.actions[0].connections, before.actions[0].connections);
    assert_eq!(after.actions[0].selection, vec![h[1]]);
    s.execute("bclose", &json!({"save":true})).unwrap();
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    let mut d = cadcraft_io::read_dxf(text.as_bytes()).unwrap();
    let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut d, reference, "Position X", "4").unwrap();
    dynblock::set_property(&mut d, reference, "Position Y", "5").unwrap();
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
    let lines: Vec<_> = d
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .map(|e| {
            let EntityKind::Line(l) = &e.kind else { panic!("line") };
            (l.a.x, l.a.y, l.b.x, l.b.y)
        })
        .collect();
    assert!(lines.contains(&(0.0, 0.0, 2.0, 0.0)), "the old selection must stay still: {lines:?}");
    assert!(lines.contains(&(4.0, 8.0, 6.0, 8.0)), "the new selection must move: {lines:?}");
}

#[test]
fn every_supported_action_uses_the_replaced_selection_after_dxf_reopen() {
    for (kind, value, expected) in [
        ("stretch", "4", [2.0, 3.0, 4.0, 3.0]),
        ("scale", "4", [0.0, 6.0, 4.0, 6.0]),
        ("rotate", "90", [-3.0, 0.0, -3.0, 2.0]),
        ("flip", "Flipped", [0.0, -3.0, 2.0, -3.0]),
    ] {
        let mut s = editor_for(kind);
        let h = handles(&s);
        s.execute("bactiontool", &json!({"node":2, "handle":h[1].hex()})).unwrap();
        s.execute("bclose", &json!({"save":true})).unwrap();
        let mut d = cadcraft_io::read_dxf(cadcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
        let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
        dynblock::set_property(&mut d, reference, "Position", value).unwrap();
        let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
        let coords: Vec<_> = d
            .block(&ins.block)
            .unwrap()
            .entities
            .iter()
            .map(|e| {
                let EntityKind::Line(l) = &e.kind else { panic!("line") };
                [l.a.x, l.a.y, l.b.x, l.b.y]
            })
            .collect();
        for want in [[0.0, 0.0, 2.0, 0.0], expected] {
            assert!(coords.iter().any(|got| got.iter().zip(want).all(|(a, b)| (*a - b).abs() < 1e-9)), "{kind}: {coords:?} should contain {want:?}");
        }
    }
}

#[test]
fn selection_region_can_grow_and_shrink_without_changing_any_other_raw_data() {
    use cadcraft_doc::RawTag;
    let mut s = editor();
    let h = handles(&s);
    let action = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].handle;
    let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
    let object = foreign.objects.iter_mut().find(|o| o.handle == action).unwrap();
    object.tags.extend([
        RawTag { code: 100, value: "CadcraftTestOpaqueAction".into() },
        RawTag { code: 71, value: "opaque count".into() },
        RawTag { code: 330, value: h[0].hex() },
    ]);
    for selection in [vec![h[0], h[1]], vec![h[1]]] {
        let mut expected = (*s.doc().unwrap().foreign).clone();
        let object = expected.objects.iter_mut().find(|o| o.handle == action).unwrap();
        let count = object.tags.iter().position(|t| t.code == 71).unwrap();
        let n = object.tags[count].value.parse::<usize>().unwrap();
        let replacement = std::iter::once(RawTag { code: 71, value: selection.len().to_string() })
            .chain(selection.iter().map(|h| RawTag { code: 330, value: h.hex() }));
        object.tags.splice(count..count + 1 + n, replacement);
        s.execute("bactiontool", &json!({"node":2,"handles":selection.iter().map(|h|h.hex()).collect::<Vec<_>>()})).unwrap();
        assert_eq!(*s.doc().unwrap().foreign, expected, "every object, handle and tag outside the count/selection region stays exact");
    }
}

#[test]
fn identical_selection_is_clean_and_edits_support_undo_redo_recovery_and_discard() {
    let mut s = editor();
    let h = handles(&s);
    let original = s.state().unwrap().doc.clone();
    s.execute("bactiontool", &json!({"node":2,"handles":[h[0].hex()]})).unwrap();
    assert!(Arc::ptr_eq(&original, &s.state().unwrap().doc));
    assert!(!s.state().unwrap().block_unsaved());
    s.set_selection(vec![h[1]]);
    s.execute("bactiontool", &json!({"node":2})).unwrap();
    assert!(s.state().unwrap().block_unsaved());
    let edited = s.state().unwrap().doc.clone();
    s.execute("undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().foreign, original.foreign);
    s.execute("redo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().foreign, edited.foreign);
    let recovered = s.state().unwrap().recovery_drawing().unwrap();
    assert!(Arc::ptr_eq(&edited, &s.state().unwrap().doc));
    let d = cadcraft_io::read_dxf(cadcraft_io::write_dxf(&recovered).as_bytes()).unwrap();
    let graph = dynblock::dynamic_block(&d, "EDIT").unwrap();
    let second = d.block("EDIT").unwrap().entities.iter().find(|e| matches!(&e.kind,EntityKind::Line(l) if l.a.y==3.0)).unwrap().handle;
    assert_eq!(graph.actions[0].selection, vec![second]);
    s.execute("bclose", &json!({"save":false})).unwrap();
    assert_eq!(s.doc().unwrap().foreign, original.foreign);
}

#[test]
fn hostile_or_out_of_scope_requests_refuse_without_mutating_the_drawing() {
    let mut s = editor();
    let h = handles(&s);
    let host_handle =
        s.state().unwrap().block_edit.as_ref().unwrap().host.doc.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    for request in [
        json!({"node":2,"handles":[]}),
        json!({"node":2,"handle":"BADBAD"}),
        json!({"node":2,"handle":host_handle.hex()}),
        json!({"node":2,"handles":[h[0].hex(),h[0].hex()]}),
        json!({"node":2,"handles":vec![h[0].hex();10001]}),
        json!({"node":2,"handles":"not an array"}),
        json!({"node":2.5,"handle":h[0].hex()}),
        json!({"node":2147483648_i64,"handle":h[0].hex()}),
        json!({"node":1,"handle":h[0].hex()}),
        json!({"node":2,"handle":h[0].hex(),"base":[3,4]}),
        json!({"handle":h[0].hex()}),
    ] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bactiontool", &request).unwrap_err();
        assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{request}");
    }
    s.execute("bparameter", &json!({"type":"point","at":[0,0]})).unwrap();
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bactiontool", &json!({"node":2,"handle":h[1].hex()})).unwrap_err();
    assert!(error.to_string().contains("pending authoring"));
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn selection_validation_uses_new_and_erased_entities_in_the_live_editor() {
    let mut s = editor();
    let original = handles(&s);
    let added = s.execute("line", &json!({"points":[[0,6],[2,6]]})).unwrap();
    let added = Handle::parse_hex(added["handles"][0].as_str().unwrap()).unwrap();
    s.execute("bactiontool", &json!({"node":2,"handle":added.hex()})).unwrap();
    assert_eq!(dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].selection, vec![added]);
    s.execute("erase", &json!({"handles":[original[0].hex()]})).unwrap();
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bactiontool", &json!({"node":2,"handle":original[0].hex()})).unwrap_err();
    assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{error}");
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    s.execute("bclose", &json!({"save":true})).unwrap();
    let mut d = cadcraft_io::read_dxf(cadcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
    let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut d, reference, "Position X", "4").unwrap();
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
    let coords: Vec<_> = d
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .map(|e| {
            let EntityKind::Line(l) = &e.kind else { panic!("line") };
            [l.a.x, l.a.y, l.b.x, l.b.y]
        })
        .collect();
    assert_eq!(coords.len(), 2);
    assert!(coords.contains(&[0.0, 3.0, 2.0, 3.0]));
    assert!(coords.contains(&[4.0, 6.0, 6.0, 6.0]));
}

#[test]
fn stretch_selection_preserves_restrictions_and_nondefault_transform_after_reopen() {
    use cadcraft_doc::RawTag;
    let mut s = editor_for("stretch");
    let h = handles(&s);
    let action = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].handle;
    let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
    let object = foreign.objects.iter_mut().find(|o| o.handle == action).unwrap();
    let count = object.tags.iter().position(|t| t.code == 73).unwrap();
    object.tags.splice(
        count..count + 1,
        [
            RawTag { code: 73, value: "1".into() },
            RawTag { code: 331, value: h[1].hex() },
            RawTag { code: 74, value: "1".into() },
            RawTag { code: 94, value: "1".into() },
        ],
    );
    object.tags.iter_mut().find(|t| t.code == 140).unwrap().value = "2.0".into();
    object.tags.iter_mut().find(|t| t.code == 141).unwrap().value = std::f64::consts::FRAC_PI_2.to_string();
    let before = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].clone();
    let mut expected = (*s.doc().unwrap().foreign).clone();
    let object = expected.objects.iter_mut().find(|o| o.handle == action).unwrap();
    let count = object.tags.iter().position(|t| t.code == 71).unwrap();
    object.tags[count + 1].value = h[1].hex();
    s.execute("bactiontool", &json!({"node":2,"handle":h[1].hex()})).unwrap();
    assert_eq!(*s.doc().unwrap().foreign, expected);
    s.execute("bclose", &json!({"save":true})).unwrap();
    let mut d = cadcraft_io::read_dxf(cadcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
    let after = dynblock::dynamic_block(&d, "EDIT").unwrap();
    let dynblock::ActionKind::Stretch { frame, vertices, multiplier, angle_offset } = &after.actions[0].kind else { panic!("stretch") };
    let dynblock::ActionKind::Stretch { frame: old_frame, .. } = &before.kind else { panic!("stretch") };
    assert_eq!(frame, old_frame);
    assert_eq!(*multiplier, 2.0);
    assert_eq!(*angle_offset, std::f64::consts::FRAC_PI_2);
    assert_eq!(vertices.len(), 1);
    assert_eq!(vertices[0].0, after.actions[0].selection[0]);
    assert_eq!(vertices[0].1, vec![1]);
    let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    dynblock::set_property(&mut d, reference, "Position", "4").unwrap();
    let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
    let coords: Vec<_> = d
        .block(&ins.block)
        .unwrap()
        .entities
        .iter()
        .map(|e| {
            let EntityKind::Line(l) = &e.kind else { panic!("line") };
            [l.a.x, l.a.y, l.b.x, l.b.y]
        })
        .collect();
    for expected in [[0.0, 0.0, 2.0, 0.0], [0.0, 3.0, 2.0, 7.0]] {
        assert!(coords.iter().any(|got| got.iter().zip(expected).all(|(a, b)| (*a - b).abs() < 1e-9)), "{coords:?} should contain {expected:?}");
    }
}

#[test]
fn saved_rotate_and_scale_current_base_edits_drive_reopened_geometry() {
    for (kind, value, expected) in [("rotate", "90", [2.0, 0.0, 2.0, 2.0]), ("scale", "4", [-1.0, -1.0, 3.0, -1.0])] {
        let mut s = editor_for(kind);
        let h = handles(&s);
        // Base-only edits must not replace the action's selection with the UI selection.
        s.set_selection(vec![h[1]]);
        let graph = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap();
        let action = graph.actions[0].handle;
        let mut expected_foreign = (*s.doc().unwrap().foreign).clone();
        let object = expected_foreign.objects.iter_mut().find(|o| o.handle == action).unwrap();
        let start = object.tags.iter().position(|t| t.code == 100 && t.value == "AcDbBlockActionWithBasePt").unwrap() + 1;
        for code in [1011, 1021] {
            object.tags.iter_mut().skip(start).find(|t| t.code == code).unwrap().value = "1".into();
        }
        s.execute("bactiontool", &json!({"node":2,"base":[1,1]})).unwrap();
        assert_eq!(*s.doc().unwrap().foreign, expected_foreign, "only the current base's X/Y tags may change");
        s.execute("bclose", &json!({"save":true})).unwrap();
        let mut d = cadcraft_io::read_dxf(cadcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
        let reference = d.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
        dynblock::set_property(&mut d, reference, "Position", value).unwrap();
        let EntityKind::Insert(ins) = &d.entity(reference).unwrap().kind else { panic!("insert") };
        let coords: Vec<_> = d
            .block(&ins.block)
            .unwrap()
            .entities
            .iter()
            .map(|e| {
                let EntityKind::Line(l) = &e.kind else { panic!("line") };
                [l.a.x, l.a.y, l.b.x, l.b.y]
            })
            .collect();
        for want in [expected, [0.0, 3.0, 2.0, 3.0]] {
            assert!(coords.iter().any(|got| got.iter().zip(want).all(|(a, b)| (*a - b).abs() < 1e-9)), "{kind}: {coords:?} should contain {want:?}");
        }
    }
}

fn assert_current_base(d: &cadcraft_doc::Drawing, expected: [f64; 3]) {
    let graph = dynblock::dynamic_block(d, "EDIT").unwrap();
    let base = match &graph.actions[0].kind {
        dynblock::ActionKind::Rotate { base } | dynblock::ActionKind::Scale { base } => base,
        _ => panic!("expected Rotate or Scale"),
    };
    assert_eq!([base.x, base.y, base.z], expected);
}

#[test]
fn current_base_noop_keeps_numeric_tag_spelling_and_document_identity() {
    for kind in ["rotate", "scale"] {
        let mut s = editor_for(kind);
        let h = handles(&s);
        let action = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].handle;
        let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
        let object = foreign.objects.iter_mut().find(|o| o.handle == action).unwrap();
        for tag in &mut object.tags {
            if matches!(tag.code, 1011 | 1021 | 1031) {
                tag.value = " 0.000e0 ".into();
            }
        }
        s.execute("bactiontool", &json!({"node":2,"base":[1,1,1]})).unwrap();
        s.execute("undo", &json!({})).unwrap();
        assert!(!s.state().unwrap().redo.is_empty());
        for selection in [vec![], vec![h[1]]] {
            s.set_selection(selection);
            let before = s.state().unwrap().doc.clone();
            let history = (s.state().unwrap().undo.len(), s.state().unwrap().redo.len());
            let unsaved = s.state().unwrap().block_unsaved();
            s.execute("bactiontool", &json!({"node":2,"base":[0,0,0]})).unwrap();
            assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
            assert_eq!((s.state().unwrap().undo.len(), s.state().unwrap().redo.len()), history);
            assert_eq!(s.state().unwrap().block_unsaved(), unsaved);
            assert_eq!(dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].selection, vec![h[0]]);
        }
    }
}

#[test]
fn combined_current_base_and_selection_edits_compose_and_preserve_all_other_tags() {
    use cadcraft_doc::RawTag;
    for kind in ["rotate", "scale"] {
        let mut s = editor_for(kind);
        let h = handles(&s);
        let action = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].handle;
        let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
        let object = foreign.objects.iter_mut().find(|o| o.handle == action).unwrap();
        for tag in &mut object.tags {
            match tag.code {
                1012 => tag.value = "71.000".into(),
                1022 => tag.value = "-72.000".into(),
                1032 => tag.value = "73.000".into(),
                280 => tag.value = "007".into(),
                _ => {}
            }
        }
        object.tags.extend([
            RawTag { code: 100, value: "CadcraftOpaqueBaseData".into() },
            RawTag { code: 1011, value: "opaque X".into() },
            RawTag { code: 1021, value: "opaque Y".into() },
            RawTag { code: 1031, value: "opaque Z".into() },
            RawTag { code: 280, value: "opaque mode".into() },
        ]);
        for (request, selection, base) in [
            (json!({"node":2,"handles":[h[0].hex(),h[1].hex()],"base":[1,2,3]}), vec![h[0], h[1]], [1.0, 2.0, 3.0]),
            (json!({"node":2,"handle":h[1].hex()}), vec![h[1]], [1.0, 2.0, 3.0]),
            (json!({"node":2,"base":[4,5]}), vec![h[1]], [4.0, 5.0, 0.0]),
        ] {
            let mut expected = (*s.doc().unwrap().foreign).clone();
            let object = expected.objects.iter_mut().find(|o| o.handle == action).unwrap();
            let count = object.tags.iter().position(|t| t.code == 71).unwrap();
            let n = object.tags[count].value.parse::<usize>().unwrap();
            if dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].selection != selection {
                object.tags.splice(
                    count..count + 1 + n,
                    std::iter::once(RawTag { code: 71, value: selection.len().to_string() })
                        .chain(selection.iter().map(|h| RawTag { code: 330, value: h.hex() })),
                );
            }
            if request.get("base").is_some() {
                let start = object.tags.iter().position(|t| t.code == 100 && t.value == "AcDbBlockActionWithBasePt").unwrap() + 1;
                for (code, value) in [1011, 1021, 1031].into_iter().zip(base) {
                    let tag = object.tags.iter_mut().skip(start).find(|t| t.code == code).unwrap();
                    if tag.value.trim().parse::<f64>() != Ok(value) {
                        tag.value = value.to_string();
                    }
                }
            }
            s.set_selection(vec![]);
            s.execute("bactiontool", &request).unwrap();
            assert_eq!(*s.doc().unwrap().foreign, expected, "{kind}: {request}");
            assert_current_base(s.doc().unwrap(), base);
            assert_eq!(dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].selection, selection);
        }
    }
}

#[test]
fn current_base_edits_support_undo_redo_recovery_and_discard() {
    for kind in ["rotate", "scale"] {
        let mut s = editor_for(kind);
        let original = s.state().unwrap().doc.clone();
        s.execute("bactiontool", &json!({"node":2,"base":[4,5,6]})).unwrap();
        assert!(s.state().unwrap().block_unsaved());
        let edited = s.state().unwrap().doc.clone();
        s.execute("undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().foreign, original.foreign);
        s.execute("redo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().foreign, edited.foreign);
        let recovered = s.state().unwrap().recovery_drawing().unwrap();
        assert!(Arc::ptr_eq(&edited, &s.state().unwrap().doc));
        let reopened = cadcraft_io::read_dxf(cadcraft_io::write_dxf(&recovered).as_bytes()).unwrap();
        assert_current_base(&reopened, [4.0, 5.0, 6.0]);
        s.execute("bclose", &json!({"save":false})).unwrap();
        assert_eq!(s.doc().unwrap().foreign, original.foreign);
    }
}

#[test]
fn invalid_current_base_requests_and_nonfinite_doc_inputs_are_atomic() {
    use cadcraft_geom::Vec3;
    for kind in ["move", "stretch", "flip", "rotate", "scale"] {
        let mut s = editor_for(kind);
        let h = handles(&s);
        let mut requests = vec![
            json!({"node":2,"base":null}),
            json!({"node":2,"base":[1]}),
            json!({"node":2,"base":[1,2,3,4]}),
            json!({"node":2,"base":[1,"two"]}),
            json!({"node":2,"base":[1,2,null]}),
            json!({"node":2,"base":[1,2],"connections":[]}),
            json!({"node":2,"base":[1,2],"dependent":true}),
            json!({"node":2,"base":[1,2],"handle":"BADBAD"}),
        ];
        if !matches!(kind, "rotate" | "scale") {
            requests.push(json!({"node":2,"base":[1,2],"handle":h[1].hex()}));
        }
        for request in requests {
            let before = s.state().unwrap().doc.clone();
            let error = s.execute("bactiontool", &request).unwrap_err();
            assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{kind}: {error}");
            assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{kind}: {request}");
        }
        for base in [Vec3::new(f64::NAN, 0.0, 0.0), Vec3::new(0.0, f64::INFINITY, 0.0), Vec3::new(0.0, 0.0, f64::NEG_INFINITY)] {
            let before = s.state().unwrap().doc.clone();
            assert!(dynblock::edited_action_fields(s.doc().unwrap(), "EDIT", 2, Some(&[h[1]]), Some(base), None, &s.doc().unwrap().model).is_err());
            assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
        }
    }
}

#[test]
fn damaged_current_base_fields_or_subclass_refuse_combined_edits_without_mutation() {
    use cadcraft_doc::RawTag;
    for kind in ["rotate", "scale"] {
        for damage in [
            "missing subclass",
            "duplicate subclass",
            "identity",
            "missing X",
            "missing Y",
            "missing Z",
            "duplicate X",
            "duplicate Y",
            "duplicate Z",
            "invalid X",
            "invalid Y",
            "invalid Z",
            "reordered XY",
            "nonadjacent Z",
        ] {
            let mut s = editor_for(kind);
            let h = handles(&s);
            let action = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].handle;
            let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
            let object = foreign.objects.iter_mut().find(|o| o.handle == action).unwrap();
            let subclass = object.tags.iter().position(|t| t.code == 100 && t.value == "AcDbBlockActionWithBasePt").unwrap();
            match damage {
                "missing subclass" => object.tags[subclass].value = "CadcraftUnknownBase".into(),
                "duplicate subclass" => object.tags.push(RawTag { code: 100, value: "AcDbBlockActionWithBasePt".into() }),
                "identity" => object.tags.insert(3, RawTag { code: 90, value: "2".into() }),
                "reordered XY" => {
                    let x = object.tags.iter().position(|t| t.code == 1011).unwrap();
                    let y = object.tags.iter().position(|t| t.code == 1021).unwrap();
                    object.tags.swap(x, y);
                }
                "nonadjacent Z" => {
                    let z = object.tags.iter().position(|t| t.code == 1031).unwrap();
                    object.tags.insert(z, RawTag { code: 999, value: "original opaque gap".into() });
                }
                _ => {
                    let code = if damage.ends_with('X') {
                        1011
                    } else if damage.ends_with('Y') {
                        1021
                    } else {
                        1031
                    };
                    let at = object.tags.iter().enumerate().skip(subclass + 1).find(|(_, t)| t.code == code).unwrap().0;
                    if damage.starts_with("missing") {
                        object.tags.remove(at);
                    } else if damage.starts_with("duplicate") {
                        object.tags.insert(at, object.tags[at].clone());
                    } else {
                        object.tags[at].value = if code == 1011 {
                            "not a number"
                        } else if code == 1021 {
                            "NaN"
                        } else {
                            "inf"
                        }
                        .into();
                    }
                }
            }
            for request in [json!({"node":2,"base":[8,9]}), json!({"node":2,"base":[8,9],"handles":[h[0].hex(),h[1].hex()]})] {
                let before = s.state().unwrap().doc.clone();
                let history = (s.state().unwrap().undo.len(), s.state().unwrap().redo.len());
                let error = s.execute("bactiontool", &request).unwrap_err();
                assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{kind}, {damage}: {error}");
                assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{kind}, {damage}");
                assert_eq!((s.state().unwrap().undo.len(), s.state().unwrap().redo.len()), history);
            }
        }
    }
}

#[test]
fn damaged_raw_selection_or_identity_is_not_repaired_by_a_tolerant_projection() {
    use cadcraft_doc::RawTag;
    for damage in ["count", "huge count", "missing handle", "duplicate count", "subclass", "identity"] {
        let mut s = editor();
        let h = handles(&s);
        let action = dynblock::dynamic_block(s.doc().unwrap(), "EDIT").unwrap().actions[0].handle;
        let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
        let object = foreign.objects.iter_mut().find(|o| o.handle == action).unwrap();
        let count = object.tags.iter().position(|t| t.code == 71).unwrap();
        match damage {
            "count" => object.tags[count].value = "2".into(),
            "huge count" => object.tags[count].value = usize::MAX.to_string(),
            "missing handle" => {
                object.tags.remove(count + 1);
            }
            "duplicate count" => object.tags.insert(count, RawTag { code: 71, value: "1".into() }),
            "subclass" => object.tags.push(RawTag { code: 100, value: "AcDbBlockAction".into() }),
            "identity" => object.tags.insert(3, RawTag { code: 90, value: "1".into() }),
            _ => panic!("fixture"),
        }
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bactiontool", &json!({"node":2,"handle":h[1].hex()})).unwrap_err();
        assert!(!matches!(error, cadcraft_engine::EngineError::Internal(..)), "{damage}: {error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{damage}");
    }
}
