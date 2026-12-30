//! F3 general graph editing: BPARAMETER.REMOVE, BACTIONTOOL.REMOVE and BACTIONTOOL.REWIRE let a
//! block's existing parameter/action graph be freely edited — removed, or an action's own
//! driving connection moved onto a different parameter — rather than only ever appended to,
//! the gap `plan/STATUS.md`'s F3 rows left open across 6 prior alpha-gate rounds. Every test
//! here proves a real, saved graph (BSAVE'd, BCLOSE'd) survives the edit and round-trips
//! through DXF with full fidelity, and through DWG without corrupting or panicking (DWG
//! fidelity for `ACAD_EVALUATION_GRAPH` foreign data is a separate, pre-existing, already
//! disclosed architecture gap — confirmed here, before any of this slice's own edits, by
//! [`dwg_round_trip_of_an_unmodified_graph_already_loses_the_foreign_data`] — the same class of
//! limitation `plan/STATUS.md`'s FF1 rows describe for "lossless DWG save"; this slice's own
//! job is to never make that pre-existing gap worse, not to close it).
use std::sync::Arc;

use cadcraft_doc::dynblock::{self, ActionKind, ParameterKind};
use cadcraft_doc::{EntityKind, RawTag};
use cadcraft_engine::{EngineError, Session};
use serde_json::json;

/// A "GRAPH" block: one line (0,0)-(2,0), a reference at (10,0), open in BEDIT with a Linear
/// parameter (node 1, "Width") paired with a Stretch action (node 2) already saved — the same
/// minimal vertical slice every other F3 test fixture starts from.
fn linear_stretch_block() -> Session {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "GRAPH", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "GRAPH", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    let selected = s.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).unwrap().handle;
    s.execute("bparameter", &json!({"type": "linear", "base": [0, 0], "end": [2, 0], "label": "Width"})).unwrap();
    s.execute("bactiontool", &json!({"type": "stretch", "handles": [selected.hex()], "frame": [[1, -1], [3, 1]], "name": "Stretch1"})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    s
}

/// `s`'s current drawing, round-tripped through real DXF bytes (not just the in-memory
/// `Drawing`) — the saved graph's own fidelity proof. Also exercises a DWG write+read of the
/// same drawing to prove it never panics or returns a corrupt/unreadable result (see this
/// module's own doc comment for why DWG fidelity itself isn't asserted here).
fn dxf_round_trip(s: &Session) -> cadcraft_doc::Drawing {
    let doc = s.doc().unwrap();
    let dwg_bytes = cadcraft_io::write(doc, "graph.dwg").expect("DWG write must not error");
    cadcraft_io::read(&dwg_bytes, "graph.dwg").expect("DWG read-back must not error or panic");
    let dxf_bytes = cadcraft_io::write_dxf(doc);
    cadcraft_io::read_dxf(dxf_bytes.as_bytes()).unwrap()
}

/// Confirms, independently of any edit this slice makes, that a round trip through
/// `cadcraft_io::write`/`read` with a `.dwg` name already loses an `ACAD_EVALUATION_GRAPH`'s
/// own parameters/actions for an *unmodified* graph (no BPARAMETER.REMOVE/BACTIONTOOL.REMOVE/
/// BACTIONTOOL.REWIRE involved at all) — proving this slice's DWG test coverage correctly
/// asserts "doesn't panic/error" rather than "preserves the graph", because the latter was
/// never true to begin with, not something these 3 new operations introduced or regressed.
#[test]
fn dwg_round_trip_of_an_unmodified_graph_already_loses_the_foreign_data() {
    let s = linear_stretch_block();
    let doc = s.doc().unwrap();
    let before = dynblock::dynamic_block(doc, "GRAPH").unwrap();
    assert_eq!((before.parameters.len(), before.actions.len()), (1, 1));
    let dwg_bytes = cadcraft_io::write(doc, "graph.dwg").unwrap();
    let from_dwg = cadcraft_io::read(&dwg_bytes, "graph.dwg").unwrap();
    let after = dynblock::dynamic_block(&from_dwg, "GRAPH");
    assert_ne!(
        after.map(|g| (g.parameters.len(), g.actions.len())),
        Some((1, 1)),
        "pre-existing DWG-bridge gap, confirmed independent of this slice"
    );
}

#[test]
fn remove_action_deletes_it_and_round_trips() {
    let mut s = linear_stretch_block();
    let before = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    assert_eq!((before.parameters.len(), before.actions.len()), (1, 1));
    s.execute("bactiontool.remove", &json!({"node": 2})).unwrap();
    let after = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    assert_eq!((after.parameters.len(), after.actions.len()), (1, 0), "the action is gone, the parameter untouched");
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let in_memory = Arc::new(s.doc().unwrap().clone());
    let graph_in_memory = dynblock::dynamic_block(&in_memory, "GRAPH").unwrap();
    assert_eq!((graph_in_memory.parameters.len(), graph_in_memory.actions.len()), (1, 0), "host doc right after BCLOSE");
    let round_tripped = Arc::new(dxf_round_trip(&s));
    let graph_round_tripped = dynblock::dynamic_block(&round_tripped, "GRAPH").unwrap();
    assert_eq!((graph_round_tripped.parameters.len(), graph_round_tripped.actions.len()), (1, 0), "after a real DXF round trip");
    for d in [in_memory, round_tripped] {
        let graph = dynblock::dynamic_block(&d, "GRAPH").unwrap();
        assert_eq!((graph.parameters.len(), graph.actions.len()), (1, 0));
        assert!(matches!(graph.parameters[0].kind, ParameterKind::Linear { .. }));
    }
}

#[test]
fn remove_parameter_without_cascade_refuses_when_an_action_still_depends_on_it() {
    let mut s = linear_stretch_block();
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bparameter.remove", &json!({"node": 1})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)), "{error}");
    assert!(error.to_string().contains("Stretch1"), "names the dependent action: {error}");
    assert!(error.to_string().contains("cascade"), "points at the escape hatch: {error}");
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "a refused removal must change nothing");
    // The graph still reads exactly as before.
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    assert_eq!((graph.parameters.len(), graph.actions.len()), (1, 1));
}

#[test]
fn remove_parameter_with_cascade_removes_the_dependent_action_too_and_round_trips() {
    let mut s = linear_stretch_block();
    let r = s.execute("bparameter.remove", &json!({"node": 1, "cascade": true})).unwrap();
    assert_eq!(r["removed"], 2, "the parameter and its one dependent action");
    let detached = r["detachedActions"].as_array().unwrap();
    assert_eq!(detached.len(), 1);
    assert_eq!(detached[0]["node"], 2);
    assert_eq!(detached[0]["name"], "Stretch1");
    let after = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH");
    assert!(after.is_none_or(|g| g.parameters.is_empty() && g.actions.is_empty()), "no dangling reference remains");
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let d = dxf_round_trip(&s);
    let graph = dynblock::dynamic_block(&d, "GRAPH");
    assert!(graph.is_none_or(|g| g.parameters.is_empty() && g.actions.is_empty()), "the removal survives a real DXF round trip too");
}

#[test]
fn remove_parameter_rejects_unknown_and_ambiguous_nodes_without_mutating() {
    let mut s = linear_stretch_block();
    for request in [json!({"node": 999}), json!({"node": 2}), json!({"node": "1"}), json!({})] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter.remove", &request).expect_err(&request.to_string());
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    }
}

#[test]
fn remove_action_rejects_unknown_and_ambiguous_nodes_without_mutating() {
    let mut s = linear_stretch_block();
    for request in [json!({"node": 999}), json!({"node": 1}), json!({"node": "2"}), json!({})] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bactiontool.remove", &request).expect_err(&request.to_string());
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    }
}

#[test]
fn malformed_graph_members_never_panic_on_remove() {
    for damage in ["missing node id", "duplicate handle in member list", "non-360 member tag"] {
        let mut s = linear_stretch_block();
        let handle = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap().parameters[0].handle;
        let foreign = Arc::make_mut(&mut s.doc_mut().unwrap().foreign);
        match damage {
            "missing node id" => {
                let object = foreign.objects.iter_mut().find(|o| o.handle == handle).unwrap();
                let at = object.tags.iter().position(|t| t.code == 90).unwrap();
                object.tags.remove(at);
            }
            "duplicate handle in member list" => {
                let graph_obj = foreign.objects.iter_mut().find(|o| o.kind.eq_ignore_ascii_case("ACAD_EVALUATION_GRAPH")).unwrap();
                let first = graph_obj.tags.iter().find(|t| t.code == 360).unwrap().clone();
                graph_obj.tags.push(first);
            }
            "non-360 member tag" => {
                let graph_obj = foreign.objects.iter_mut().find(|o| o.kind.eq_ignore_ascii_case("ACAD_EVALUATION_GRAPH")).unwrap();
                graph_obj.tags.push(RawTag { code: 999, value: "opaque".into() });
            }
            _ => unreachable!(),
        }
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bparameter.remove", &json!({"node": 1, "cascade": true})).expect_err(damage);
        assert!(!matches!(error, EngineError::Internal(..)), "{damage}: {error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "{damage}");
    }
}

#[test]
fn removal_is_unavailable_while_authoring_is_pending() {
    let mut s = linear_stretch_block();
    s.execute("bparameter", &json!({"type": "point", "at": [5, 5], "label": "Pos1"})).unwrap();
    let error = s.execute("bparameter.remove", &json!({"node": 1})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)));
    assert!(error.to_string().contains("pending"));
    let error = s.execute("bactiontool.remove", &json!({"node": 2})).unwrap_err();
    assert!(error.to_string().contains("pending"));
}

/// A second Rotation parameter/Rotate action pair saved alongside `linear_stretch_block`'s own
/// Linear/Stretch, so a rewire has a real, compatible target to move onto.
fn two_pairs_block() -> Session {
    let mut s = linear_stretch_block();
    s.execute("bparameter", &json!({"type": "rotation", "base": [0, 0], "end": [0, 2], "label": "Angle1"})).unwrap();
    let selected = {
        let b = s.doc().unwrap();
        b.model.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).unwrap().handle
    };
    s.execute("bactiontool", &json!({"type": "rotate", "handles": [selected.hex()], "name": "Rotate1"})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    s
}

#[test]
fn rewire_stretch_to_a_different_compatible_parameter_and_round_trips() {
    let mut s = two_pairs_block();
    let before = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    assert_eq!(before.actions[0].connections[0].0, 1, "Stretch1 originally follows node 1 (Linear)");
    s.execute("bactiontool.rewire", &json!({"node": 2, "target": 3})).unwrap();
    let after = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    let stretch = after.actions.iter().find(|a| a.node == 2).unwrap();
    assert!(stretch.connections.iter().all(|(n, _)| *n == 3), "every connection now names node 3 (Rotation)");
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    let d = dxf_round_trip(&s);
    let graph = dynblock::dynamic_block(&d, "GRAPH").unwrap();
    let stretch = graph.actions.iter().find(|a| a.node == 2).unwrap();
    assert!(stretch.connections.iter().all(|(n, _)| *n == 3), "the rewire survives a real DXF round trip too");
}

#[test]
fn rewire_rejects_an_incompatible_target_parameter_kind() {
    let mut s = two_pairs_block();
    // Rotate (node 4) needs a two-point (`Val::Points`) parameter; node 1 (Linear) IS
    // compatible, so first prove the *compatible* cross-kind rewire works…
    let before = s.state().unwrap().doc.clone();
    s.execute("bactiontool.rewire", &json!({"node": 4, "target": 1})).unwrap();
    assert!(!Arc::ptr_eq(&before, &s.state().unwrap().doc));
    // …then add an incompatible one-point Point parameter and prove Rotate refuses it.
    s.execute("bparameter", &json!({"type": "point", "at": [9, 9], "label": "Pos1"})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    let before = s.state().unwrap().doc.clone();
    let point_node =
        dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap().parameters.iter().find(|p| p.kind.label() == Some("Pos1")).unwrap().node;
    let error = s.execute("bactiontool.rewire", &json!({"node": 4, "target": point_node})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)), "{error}");
    assert!(error.to_string().contains("incompatible"), "{error}");
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "a refused rewire must change nothing");
}

#[test]
fn rewire_rejects_a_missing_target_and_a_self_rewire_is_a_harmless_noop() {
    let mut s = two_pairs_block();
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bactiontool.rewire", &json!({"node": 2, "target": 999})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)), "{error}");
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    // Rewiring to the parameter already connected changes nothing (not an error).
    s.execute("bactiontool.rewire", &json!({"node": 2, "target": 1})).unwrap();
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc), "a no-op rewire must not mutate the document");
}

#[test]
fn rewire_rejects_unknown_action_and_malformed_requests_without_mutating() {
    let mut s = two_pairs_block();
    for request in [json!({"node": 999, "target": 1}), json!({"node": 1, "target": 3}), json!({"node": 2}), json!({"target": 1})] {
        let before = s.state().unwrap().doc.clone();
        let error = s.execute("bactiontool.rewire", &request).expect_err(&request.to_string());
        assert!(!matches!(error, EngineError::Internal(..)), "{error}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    }
}

#[test]
fn rewire_is_unavailable_while_authoring_is_pending() {
    let mut s = two_pairs_block();
    s.execute("bparameter", &json!({"type": "point", "at": [5, 5], "label": "Pos1"})).unwrap();
    let error = s.execute("bactiontool.rewire", &json!({"node": 2, "target": 3})).unwrap_err();
    assert!(error.to_string().contains("pending"));
}

/// A Flip action can only ever be rewired onto another Flip parameter (its connection is
/// matched by literal parameter-kind identity in `apply.rs`, not by value shape) — never onto a
/// value-shape-compatible Linear/Rotation parameter, unlike Stretch/Move/Array/PolarStretch.
#[test]
fn flip_action_rewiring_accepts_only_another_flip_parameter() {
    let mut s = linear_stretch_block();
    s.execute("bparameter", &json!({"type": "flip", "base": [0, 0], "end": [0, 2], "label": "Flip1"})).unwrap();
    let selected = {
        let b = s.doc().unwrap();
        b.model.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).unwrap().handle
    };
    s.execute("bactiontool", &json!({"type": "flip", "handles": [selected.hex()], "name": "Flip1"})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bparameter", &json!({"type": "flip", "base": [5, 0], "end": [5, 2], "label": "Flip2"})).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    let flip_action = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Flip)).unwrap();
    let other_flip_param = graph.parameters.iter().find(|p| p.kind.label() == Some("Flip2")).unwrap().node;
    let linear_param = graph.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).unwrap().node;
    // Linear is value-shape compatible with Stretch/Move but not with Flip's identity match.
    let error = s.execute("bactiontool.rewire", &json!({"node": flip_action.node, "target": linear_param})).unwrap_err();
    assert!(error.to_string().contains("incompatible"), "{error}");
    // Another Flip parameter is accepted.
    s.execute("bactiontool.rewire", &json!({"node": flip_action.node, "target": other_flip_param})).unwrap();
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    let flip_action = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Flip)).unwrap();
    assert_eq!(flip_action.connections[0].0, other_flip_param);
}

#[test]
fn rewiring_a_lookup_action_is_refused_with_a_clear_reason() {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "GRAPH", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "GRAPH", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    s.execute("bparameter", &json!({"type": "lookup", "at": [2.0, 1.0], "label": "Size1"})).unwrap();
    s.execute(
        "bactiontool",
        &json!({"type": "lookup", "input": {"base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width"}, "rows": [["2", "Small"]], "unmatched": "Custom", "name": "Lookup1"}),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    let lookup_action = graph.actions.iter().find(|a| matches!(a.kind, ActionKind::Lookup { .. })).unwrap();
    let input_node = graph.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).unwrap().node;
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bactiontool.rewire", &json!({"node": lookup_action.node, "target": input_node})).unwrap_err();
    assert!(!matches!(error, EngineError::Internal(..)), "{error}");
    assert!(error.to_string().contains("Lookup"), "{error}");
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

/// Removing a parameter that drives a Lookup action's own table (as an input column, or the
/// output Lookup parameter itself) counts as a dependent — cascading removes the whole table
/// rather than leaving a column with no parameter behind it.
#[test]
fn removing_a_lookup_input_parameter_cascades_the_whole_lookup_action() {
    let mut s = Session::new();
    let line = s.execute("line", &json!({"points": [[0, 0], [2, 0]]})).unwrap();
    s.execute("block", &json!({"name": "GRAPH", "base": [0, 0], "handles": line["handles"], "keep": "retain"})).unwrap();
    s.execute("insert", &json!({"name": "GRAPH", "at": [10, 0]})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    s.execute("bparameter", &json!({"type": "lookup", "at": [2.0, 1.0], "label": "Size1"})).unwrap();
    s.execute(
        "bactiontool",
        &json!({"type": "lookup", "input": {"base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width"}, "rows": [["2", "Small"]], "unmatched": "Custom", "name": "Lookup1"}),
    )
    .unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("bclose", &json!({"save": true})).unwrap();
    s.execute("bedit", &json!({"name": "GRAPH"})).unwrap();
    let graph = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    let input_node = graph.parameters.iter().find(|p| matches!(p.kind, ParameterKind::Linear { .. })).unwrap().node;
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("bparameter.remove", &json!({"node": input_node})).unwrap_err();
    assert!(error.to_string().contains("Lookup1"), "{error}");
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    let r = s.execute("bparameter.remove", &json!({"node": input_node, "cascade": true})).unwrap();
    assert_eq!(r["removed"], 2, "the input parameter and the whole Lookup action");
    let after = dynblock::dynamic_block(s.doc().unwrap(), "GRAPH").unwrap();
    // Only the standalone Lookup parameter (output) remains; the input and the table are gone.
    assert_eq!(after.actions.len(), 0);
    assert!(!after.parameters.iter().any(|p| matches!(p.kind, ParameterKind::Linear { .. })));
}
