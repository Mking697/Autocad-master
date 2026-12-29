//! #528/FF1 round 5: exhaustively grepping every `new_handle()` call site in `crates/engine`
//! found a fourth gap, this time in COMPAREEXPORT (`crates/engine/src/cmd/file/compare/export.rs`,
//! `add_block`). It builds a NEW snapshot drawing holding copies of the compared objects (each
//! under a brand-new handle, via `Entity { handle: h, ..(*e).clone() }`) inside freshly named
//! block definitions, then calls a local `detach()` helper meant to strip the copy's now-invalid
//! cross-references -- but `detach()` only cleared an associative dimension's or hatch's links,
//! never an `Unknown` entity's native DWG payload. The payload, captured for the SOURCE object's
//! OLD handle (with its own handle-coded back references baked into the bytes), rode along
//! unchanged onto the snapshot copy's brand-new handle: the same "same bytes, different identity"
//! corruption shape rounds 3-4 closed at every other duplication site, just reachable here
//! through COMPAREEXPORT instead of a copy/array/block command. `detach()` now also clears
//! `Unknown::native_dwg`, closing all three call sites that share it in one place.
#![cfg(not(target_arch = "wasm32"))]

use cadcraft_doc::{EntityKind, Handle, NativeDwg};
use cadcraft_engine::Session;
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

/// Opens the fixture, attaches a real native DWG payload to the lone widget, then opens an
/// identical clone as a second document (so COMPARE sees no differences at all -- the widget is
/// "common" to both, which is exactly the case COMPAREEXPORT still copies into both snapshot
/// blocks). Returns the session, now on the clone, with the original pushed to `s.docs[0]`.
fn setup() -> Session {
    let d = cadcraft_io::read_dxf(SRC.as_bytes()).expect("read fixture");
    let mut s = Session::new();
    s.open_drawing(d, "Original", None);
    let widget = widget_handle(&s);
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x08] };
    assert!(
        s.doc_mut().expect("doc").model.modify(widget, |e| {
            if let EntityKind::Unknown(u) = &mut e.kind {
                u.native_dwg = Some(native.clone());
            }
        }),
        "fixture setup: the widget must exist to attach the native payload to"
    );
    let clone = s.doc().unwrap().clone();
    s.open_drawing(clone, "Clone", None);
    s
}

#[test]
fn compareexport_never_carries_the_source_objects_native_dwg_payload_onto_the_snapshot_copies() {
    let mut s = setup();
    s.execute("compare", &json!({"document": 0})).expect("COMPARE must succeed");
    let r = s.execute("compareexport", &json!({})).expect("COMPAREEXPORT must succeed");

    // The snapshot is now the current (untitled) drawing; both comparison blocks hold a copy of
    // the widget (it is "common" to both sides, which COMPAREEXPORT still duplicates into each).
    let found = native_dwg_anywhere(&s);
    assert!(!found.is_empty(), "the snapshot must contain at least one copy of the widget: {r:#}");

    // The real gap this test closes: before the fix every snapshot copy kept the exact same raw
    // bytes (and embedded handle-coded back references) as the source, under its OWN brand-new
    // handle -- a silent wrong-handle reattachment waiting to happen on the next DWG save.
    assert!(found.iter().all(Option::is_none), "COMPAREEXPORT's copies must not carry the source's native DWG payload forward: {found:?}");
}

/// The real-byte proof: saving the snapshot drawing is a loud, already-tested DWG rejection of
/// the native-less copies, never a silent write of bytes misattached to their new handles.
#[test]
fn saving_the_compareexport_snapshot_is_a_loud_error_never_a_silent_corrupted_write() {
    let mut s = setup();
    s.execute("compare", &json!({"document": 0})).expect("COMPARE must succeed");
    s.execute("compareexport", &json!({})).expect("COMPAREEXPORT must succeed");

    let opts = SaveOptions { version: Some(Version::R2004), binary: false };
    let error = cadcraft_io::write_with(s.doc().unwrap(), "x.dwg", &opts)
        .expect_err("a native-less snapshot copy must block the DWG save, never silently reuse the source's raw bytes")
        .to_string();
    assert!(error.contains("Cannot encode custom entity ACME_WIDGET"), "{error}");
    assert!(error.contains("compatible raw DWG data is required"), "{error}");
}

/// Neither original document (the comparison's two SOURCES, never touched by the snapshot build)
/// loses its own native payload -- this fix is scoped to the snapshot's copies alone.
#[test]
fn the_compared_documents_own_native_payloads_are_unaffected() {
    let mut s = setup();
    s.execute("compare", &json!({"document": 0})).expect("COMPARE must succeed");
    s.execute("compareexport", &json!({})).expect("COMPAREEXPORT must succeed");
    let untouched = s.docs.iter().any(|st| st.doc.model.iter().any(|e| matches!(&e.kind, EntityKind::Unknown(u) if u.native_dwg.is_some())));
    assert!(untouched, "at least one originally-compared document must still carry its own native payload, docs: {}", s.docs.len());
}
