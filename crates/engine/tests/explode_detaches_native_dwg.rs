//! #528/FF1 round 5, found by exhaustively grepping every `new_handle()` call site in
//! `crates/engine` (not just the areas rounds 3-4 already checked) and cross-checking each
//! against whether `detach_duplicated_native_dwg()` is already called there.
//!
//! EXPLODE (and BURST, via the shared `explode_with` in `crates/engine/src/cmd/modify.rs`) and
//! INSERT's own "explode: true" option (`crates/engine/src/cmd/blocks/insert_file.rs`,
//! `explode_insert`) both replace a block reference by copies of the block's own entities
//! (`explode_block_ref`'s `(**be).clone()`) under BRAND-NEW handles in the host space. Neither
//! call site called `Entity::detach_duplicated_native_dwg()` on the clone -- the exact
//! "same bytes, different identity" silent-corruption shape rounds 3-4 closed at every other
//! rehandling site (COPY, ARRAY, BLOCK/WBLOCK, XREF BIND, INSERT-from-file, clipboard paste,
//! grip-stretch, REFSET/REFCLOSE), just two more sites those rounds missed. One line at each site
//! closes it. This test proves it through the real engine `Session` (EXPLODE run exactly as a
//! user or MCP caller would) and a real `cadcraft_io::write_with` DWG byte round trip.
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

fn native_dwg_anywhere(s: &Session) -> Vec<Option<NativeDwg>> {
    let d = s.doc().expect("doc");
    d.model
        .iter()
        .chain(d.blocks.values().flat_map(|b| b.entities.iter()))
        .filter(|e| e.kind.dxf_name() == "ACME_WIDGET")
        .map(|e| match &e.kind {
            EntityKind::Unknown(u) => u.native_dwg.clone(),
            _ => None,
        })
        .collect()
}

/// A block "W" whose OWN entity is the native-payload-carrying widget (built directly, not via
/// the BLOCK command, which itself re-handles and correctly detaches -- that is a separate,
/// already-proven path; see `copy_detaches_native_dwg.rs`), with an INSERT referencing it.
/// Returns the session and the INSERT reference's handle.
fn setup() -> (Session, Handle) {
    let d = cadcraft_io::read_dxf(SRC.as_bytes()).expect("read fixture");
    let mut s = Session::new();
    s.open_drawing(d, "original", None);
    let widget = widget_handle(&s);
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x04] };
    let doc = s.doc_mut().expect("doc");
    assert!(doc.model.modify(widget, |e| {
        if let EntityKind::Unknown(u) = &mut e.kind {
            u.native_dwg = Some(native.clone());
        }
    }));
    let widget_entity = doc.model.iter().find(|e| e.handle == widget).cloned().expect("the widget entity");
    doc.model.remove(widget);
    let mut block = cadcraft_doc::Block::new("W");
    let mut store = cadcraft_doc::EntityStore::new();
    store.push((*widget_entity).clone());
    block.entities = store;
    doc.blocks.insert("W".to_string(), std::sync::Arc::new(block));
    let insert_h = doc.new_handle();
    let insert = cadcraft_doc::Insert {
        block: "W".to_string(),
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
    (s, insert_h)
}

#[test]
fn explode_never_carries_the_block_objects_native_dwg_payload_onto_the_exploded_copy() {
    let (mut s, insert) = setup();
    // The block's own object must still have the payload before EXPLODE.
    let before = native_dwg_anywhere(&s);
    assert_eq!(before.len(), 1, "fixture setup: exactly one widget, inside block W");
    assert!(before[0].is_some(), "fixture setup: the block's own widget must have the payload before EXPLODE");

    s.execute("explode", &json!({"handles": [insert.hex()]})).expect("EXPLODE must succeed");

    // EXPLODE replaces the INSERT by copies of the block's entities in model space; the block
    // definition "W" itself is untouched (AutoCAD never deletes the definition on explode).
    let d = s.doc().unwrap();
    assert!(d.model.iter().all(|e| !matches!(e.kind, EntityKind::Insert(_))), "EXPLODE must remove the reference");
    let exploded = d.model.iter().find(|e| e.kind.dxf_name() == "ACME_WIDGET").expect("the exploded widget copy must land in model space");

    // The real gap this test closes: before the fix the exploded copy kept the exact same raw
    // bytes (and embedded handle-coded back references) as the block's own object, under its OWN
    // brand-new handle -- while the block definition's own object, untouched, still has them too.
    assert!(
        matches!(&exploded.kind, EntityKind::Unknown(u) if u.native_dwg.is_none()),
        "EXPLODE's copy of a block object must not carry its native DWG payload forward onto the new handle"
    );
    // The block definition's own object is completely unaffected by being exploded elsewhere.
    let in_block =
        d.block("W").expect("block W still exists").entities.iter().find(|e| e.kind.dxf_name() == "ACME_WIDGET").expect("the block's own widget");
    assert!(matches!(&in_block.kind, EntityKind::Unknown(u) if u.native_dwg.is_some()), "EXPLODE must not disturb the block definition's own object");
}

/// The real-byte proof: saving the drawing after EXPLODE is a loud, already-tested DWG rejection
/// of the native-less exploded copy, never a silent write of bytes misattached to its new handle.
#[test]
fn saving_after_explode_is_a_loud_error_never_a_silent_corrupted_write() {
    let (mut s, insert) = setup();
    s.execute("explode", &json!({"handles": [insert.hex()]})).expect("EXPLODE must succeed");
    let opts = SaveOptions { version: Some(Version::R2004), binary: false };
    let error = cadcraft_io::write_with(s.doc().unwrap(), "x.dwg", &opts)
        .expect_err("a native-less exploded copy must block the DWG save, never silently reuse the block object's raw bytes")
        .to_string();
    assert!(error.contains("Cannot encode custom entity ACME_WIDGET"), "{error}");
    assert!(error.contains("compatible raw DWG data is required"), "{error}");
}

/// INSERT's own "explode: true" option takes a SEPARATE code path (`insert_file::explode_insert`,
/// not `modify::explode_with`) but has exactly the same shape and needed the same fix.
#[test]
fn insert_with_explode_true_also_drops_the_native_dwg_payload() {
    let d = cadcraft_io::read_dxf(SRC.as_bytes()).expect("read fixture");
    let mut s = Session::new();
    s.open_drawing(d, "original", None);
    let widget = widget_handle(&s);
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x05] };
    assert!(s.doc_mut().expect("doc").model.modify(widget, |e| {
        if let EntityKind::Unknown(u) = &mut e.kind {
            u.native_dwg = Some(native.clone());
        }
    }));
    let doc = s.doc_mut().expect("doc");
    let widget_entity = doc.model.iter().find(|e| e.handle == widget).cloned().expect("the widget entity");
    doc.model.remove(widget);
    let mut block = cadcraft_doc::Block::new("W2");
    let mut store = cadcraft_doc::EntityStore::new();
    store.push((*widget_entity).clone());
    block.entities = store;
    doc.blocks.insert("W2".to_string(), std::sync::Arc::new(block));

    s.execute("insert", &json!({"name": "W2", "at": [10.0, 0.0], "explode": true})).expect("INSERT with explode:true must succeed");

    let d = s.doc().unwrap();
    assert!(d.model.iter().all(|e| !matches!(e.kind, EntityKind::Insert(_))), "an exploding INSERT must leave no reference behind");
    let copies: Vec<_> = d.model.iter().filter(|e| e.kind.dxf_name() == "ACME_WIDGET").collect();
    assert_eq!(copies.len(), 1, "exactly one exploded widget copy");
    assert!(
        matches!(&copies[0].kind, EntityKind::Unknown(u) if u.native_dwg.is_none()),
        "INSERT explode:true's copy of a block object must not carry its native DWG payload forward"
    );
}

/// MOVE never gives any entity a new handle; this fix is scoped to the EXPLODE paths and must
/// not regress ordinary modify commands.
#[test]
fn unrelated_modify_commands_are_unaffected() {
    let (mut s, insert) = setup();
    s.execute("move", &json!({"handles": [insert.hex()], "delta": [1.0, 1.0]})).expect("MOVE must succeed");
    let still_has_payload = s
        .doc()
        .unwrap()
        .block("W")
        .expect("block W")
        .entities
        .iter()
        .find(|e| e.kind.dxf_name() == "ACME_WIDGET")
        .is_some_and(|e| matches!(&e.kind, EntityKind::Unknown(u) if u.native_dwg.is_some()));
    assert!(still_has_payload, "MOVE of the reference must not touch the block definition's own object");
    let _ = Vec3::ZERO; // geometry import kept in step with sibling tests' style
}
