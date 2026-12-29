//! #528/FF1 round 4, found by the same method as round 3 (reading the actual entity-duplication
//! code paths rather than enumerating native-content variants): REFEDIT/REFSET/REFCLOSE's
//! working-set machinery is another place an entity can be cloned under a brand-new handle.
//!
//! REFSET `add` lets an ordinary, already-existing drawing object (any kind, by handle alone --
//! the JSON form does no kind filtering) join the block reference's working set with
//! `WorkItem { source: None }`. REFCLOSE Save's `commit_block` then moves every such object into
//! the block definition it belongs to now, and -- for exactly that "moved" case -- had to give it
//! a BRAND-NEW handle (`nd.new_handle()`) because it is joining the block for the first time,
//! while cloning the entity's data verbatim via `to_block`. Before this fix, an `Unknown` entity
//! carrying a raw merged DWG payload (`cadcraft_doc::NativeDwg`, captured for its OLD handle,
//! with handle-coded back references embedded in its own bytes) rode along onto that new handle
//! unchanged: the exact same "same bytes, different identity" silent-corruption shape round 3's
//! `Entity::detach_duplicated_native_dwg` was built to close everywhere else. The fix calls it at
//! this site too. `source: Some` moves (restoring the block's own pre-existing objects to their
//! original handle) are intentionally NOT touched -- same handle, same identity, nothing to drop.
//!
//! This test proves it through the real engine `Session` (REFEDIT/REFSET/REFCLOSE exactly as a
//! user or MCP caller would run them) and a real `cadcraft_io::write_with` DWG byte round trip.
#![cfg(not(target_arch = "wasm32"))]

use cadcraft_doc::{EntityKind, Handle, NativeDwg};
use cadcraft_engine::Session;
use cadcraft_geom::Vec3;
use cadcraft_io::{SaveOptions, Version};
use serde_json::json;

const SRC: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1018\n0\nENDSEC\n\
0\nSECTION\n2\nCLASSES\n0\nCLASS\n1\nACME_WIDGET\n2\nAcmeWidget\n3\nAcmeApp\n90\n1025\n280\n0\n281\n1\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nACME_WIDGET\n5\n50\n330\n1F\n100\nAcDbEntity\n8\n0\n100\nAcDbAcmeWidget\n10\n1\n20\n2\n30\n0\n1\nsolo-widget\n0\nENDSEC\n\
0\nEOF\n";

fn widget_handle(s: &Session) -> Handle {
    s.doc().expect("doc").model.iter().find(|e| e.kind.dxf_name() == "ACME_WIDGET").map(|e| e.handle).expect("ACME_WIDGET in model space")
}

fn native_dwg_of_widget_anywhere(s: &Session) -> Option<NativeDwg> {
    let d = s.doc().expect("doc");
    d.model.iter().chain(d.blocks.values().flat_map(|b| b.entities.iter())).find(|e| e.kind.dxf_name() == "ACME_WIDGET").and_then(|e| match &e.kind {
        EntityKind::Unknown(u) => u.native_dwg.clone(),
        _ => None,
    })
}

/// Opens the fixture, attaches a real native DWG payload to the lone ACME_WIDGET entity, draws a
/// LINE and converts it to a block "B" with an INSERT reference -- the reference REFEDIT will
/// edit. Returns the session and the widget's (host-level, not-yet-in-any-block) handle.
fn setup() -> (Session, Handle) {
    let d = cadcraft_io::read_dxf(SRC.as_bytes()).expect("read fixture");
    let mut s = Session::new();
    s.open_drawing(d, "original", None);
    let widget = widget_handle(&s);
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x02] };
    assert!(
        s.doc_mut().expect("doc").model.modify(widget, |e| {
            if let EntityKind::Unknown(u) = &mut e.kind {
                u.native_dwg = Some(native.clone());
            }
        }),
        "fixture setup: the widget must exist to attach the native payload to"
    );

    s.execute("line", &json!({"points": [[0.0, 0.0], [10.0, 0.0]]})).expect("LINE must succeed");
    let line = s.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).map(|e| e.handle).expect("the LINE just drawn");
    s.execute("block", &json!({"name": "B", "base": [0.0, 0.0], "handles": [line.hex()], "keep": "convert"})).expect("BLOCK must succeed");
    (s, widget)
}

/// REFEDIT the "B" reference, REFSET-add the widget (still an ordinary host object at this
/// point, untouched by the block conversion above) into the working set, then REFCLOSE Save.
fn sweep_widget_into_block_via_refedit(s: &mut Session, widget: Handle) {
    s.execute("refedit", &json!({"name": "B"})).expect("REFEDIT must succeed");
    s.execute("refset", &json!({"add": [widget.hex()]})).expect("REFSET add must succeed");
    s.execute("refclose", &json!({"option": "save"})).expect("REFCLOSE Save must succeed");
}

#[test]
fn refclose_moving_a_swept_in_object_into_the_block_drops_its_native_dwg_payload() {
    let (mut s, widget) = setup();
    assert!(native_dwg_of_widget_anywhere(&s).is_some(), "fixture setup: the widget must have the payload before REFEDIT");

    sweep_widget_into_block_via_refedit(&mut s, widget);

    // The widget must now live inside block "B" (REFCLOSE moved it there), not in model space.
    let d = s.doc().unwrap();
    assert!(d.model.iter().all(|e| e.kind.dxf_name() != "ACME_WIDGET"), "the widget must have left model space");
    let b = d.block("B").expect("block B");
    let in_block = b.entities.iter().find(|e| e.kind.dxf_name() == "ACME_WIDGET").expect("the widget must now be one of block B's own objects");

    // The real gap this session closes: before the fix, the widget's native DWG payload --
    // captured for its OLD host-level handle -- rode along unchanged onto this NEW block-object
    // handle, a silent wrong-handle reattachment waiting to happen on the next DWG save.
    assert!(
        matches!(&in_block.kind, EntityKind::Unknown(u) if u.native_dwg.is_none()),
        "REFCLOSE moving a REFSET-swept-in object into the block must drop its native DWG payload, not carry it forward onto the new handle"
    );
}

/// The real-byte proof: saving the drawing after the sweep is a loud, already-tested DWG
/// rejection of the native-less widget, never a silent write of bytes misattached to its new
/// handle. Before the fix this save would have *succeeded*, silently writing the original's raw
/// bytes under the wrong identity.
#[test]
fn saving_after_the_sweep_is_a_loud_error_never_a_silent_corrupted_write() {
    let (mut s, widget) = setup();
    sweep_widget_into_block_via_refedit(&mut s, widget);

    let opts = SaveOptions { version: Some(Version::R2004), binary: false };
    let error = cadcraft_io::write_with(s.doc().unwrap(), "x.dwg", &opts)
        .expect_err("a native-less swept-in object must block the DWG save, never silently reuse the original's raw bytes")
        .to_string();
    assert!(error.contains("Cannot encode custom entity ACME_WIDGET"), "{error}");
    assert!(error.contains("compatible raw DWG data is required"), "{error}");
}

/// Objects REFSET restores to the block (restoring a `source: Some` working-set item to its
/// ORIGINAL handle) never lose the handle they always had -- this fix must not regress that
/// already-correct same-identity path. Proven by round trip: open -> REFEDIT -> (no REFSET
/// changes) -> REFCLOSE Save must still save cleanly, the block's own object keeping its payload.
#[test]
fn refedit_refclose_with_no_refset_changes_leaves_the_blocks_own_native_payload_intact() {
    // Built directly (not via the BLOCK command, which itself re-handles and correctly detaches
    // -- that is a separate, already-proven path): a block "B" whose OWN entity is the native-
    // payload-carrying widget, under its original handle, with an INSERT referencing it. This
    // isolates REFCLOSE's `source: Some` restore path (same handle in, same handle out) from the
    // `source: None` swept-in path the two tests above cover.
    let d = cadcraft_io::read_dxf(SRC.as_bytes()).expect("read fixture");
    let mut s = Session::new();
    s.open_drawing(d, "original", None);
    let widget = widget_handle(&s);
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x03] };
    let doc = s.doc_mut().expect("doc");
    assert!(doc.model.modify(widget, |e| {
        if let EntityKind::Unknown(u) = &mut e.kind {
            u.native_dwg = Some(native.clone());
        }
    }));
    let widget_entity = doc.model.iter().find(|e| e.handle == widget).cloned().expect("the widget entity");
    doc.model.remove(widget);
    let mut block = cadcraft_doc::Block::new("B");
    let mut store = cadcraft_doc::EntityStore::new();
    store.push((*widget_entity).clone());
    block.entities = store;
    doc.blocks.insert("B".to_string(), std::sync::Arc::new(block));
    let insert_h = doc.new_handle();
    let insert = cadcraft_doc::Insert {
        block: "B".to_string(),
        insert: Vec3::ZERO,
        scale: Vec3::new(1.0, 1.0, 1.0),
        rotation: 0.0,
        attribs: Vec::new(),
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip: None,
    };
    doc.model.push(cadcraft_doc::Entity::new(insert_h, EntityKind::Insert(insert)));

    s.execute("refedit", &json!({"name": "B"})).expect("REFEDIT must succeed");
    s.execute("refclose", &json!({"option": "save"})).expect("REFCLOSE Save must succeed");

    let d = s.doc().unwrap();
    let b = d.block("B").expect("block B");
    let kept = b.entities.iter().find(|e| e.kind.dxf_name() == "ACME_WIDGET").expect("the block's own widget object");
    assert_eq!(kept.handle, widget, "REFCLOSE must restore the block's own object to its OWN original handle, not a new one");
    assert!(
        matches!(&kept.kind, EntityKind::Unknown(u) if u.native_dwg.is_some()),
        "REFCLOSE restoring the block's own object to its OWN original handle must keep its native payload intact"
    );
}
