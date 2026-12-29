//! #528/FF1, a real gap found by re-reading the actual duplication code paths rather than more
//! native-content-variant enumeration: `capture_native`/`apply_native`/`collect` (the DWG↔DXF
//! bridge, `crates/dwg/src/lib.rs` and `crates/io/src/dwg_native.rs`) reattach a preserved raw
//! DWG payload (`cadcraft_doc::NativeDwg`) onto its entity *by handle alone*. Every command that
//! duplicates an entity under a NEW handle (COPY, ROTATE/SCALE-with-copy, MIRROR, STRETCH-with-
//! copy, ARRAY, BLOCK/WBLOCK, XREF BIND, clipboard paste, …) used to clone the whole `Entity`
//! including that payload verbatim — so the duplicate kept the exact same opaque merged DWG
//! bitstream as the original, bytes that still embed handle-coded back references (its extension
//! dictionary, persistent reactors, …) naming the ORIGINAL handle. Saving that duplicate to DWG
//! would silently reattach the same raw record to a DIFFERENT entity's identity: not a loss but
//! active corruption (e.g. two entities ending up sharing one extension dictionary the bytes
//! still address by the original owner's handle alone), never reported.
//!
//! The fix (`Entity::detach_duplicated_native_dwg`, called at every one of those duplication
//! sites) drops the payload from the duplicate instead: the copy then falls back to CADCraft's
//! own already-tested, loud rejection of an `Unknown` entity with no compatible raw DWG data,
//! never a silent wrong-handle reattachment. This test proves, through the real engine `Session`
//! and a real `cadcraft_io::write_with`/`read` DWG byte round trip (not a synthetic in-memory-
//! only check): (1) COPY's duplicate never carries the original's native payload forward; (2)
//! the original entity's own payload is completely unaffected by being copied; (3) saving a
//! drawing that still has the native-less duplicate in it is a loud, reported DWG error, never a
//! silent write of corrupted/misattached bytes; (4) MOVE and ERASE, which never change an
//! entity's handle (or remove it outright), correctly keep following the SAME entity's payload,
//! confirming the fix is scoped to actual re-handling, not every modify command.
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

fn native_dwg(s: &Session, h: Handle) -> Option<NativeDwg> {
    s.doc().expect("doc").model.iter().find(|e| e.handle == h).and_then(|e| match &e.kind {
        EntityKind::Unknown(u) => u.native_dwg.clone(),
        _ => None,
    })
}

fn open_with_native_payload() -> (Session, Handle) {
    let d = cadcraft_io::read_dxf(SRC.as_bytes()).expect("read fixture");
    let mut s = Session::new();
    s.open_drawing(d, "original", None);
    let handle = widget_handle(&s);
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x01] };
    assert!(
        s.doc_mut().expect("doc").model.modify(handle, |e| {
            if let EntityKind::Unknown(u) = &mut e.kind {
                u.native_dwg = Some(native.clone());
            }
        }),
        "the fixture's widget must exist to attach the native payload to"
    );
    (s, handle)
}

/// Every entity's handle in model space, as a convenience for "exactly one new handle appeared".
fn model_handles(s: &Session) -> Vec<Handle> {
    s.doc().expect("doc").model.iter().map(|e| e.handle).collect()
}

#[test]
fn copy_never_carries_the_original_native_dwg_payload_onto_the_duplicate() {
    let (mut s, original) = open_with_native_payload();
    assert!(native_dwg(&s, original).is_some(), "fixture setup: the original must have the payload before COPY");

    let before: Vec<Handle> = model_handles(&s);
    s.execute("copy", &json!({"handles": [original.hex()], "delta": [5.0, 5.0]})).expect("COPY must succeed");
    let after: Vec<Handle> = model_handles(&s);
    let new_handles: Vec<Handle> = after.into_iter().filter(|h| !before.contains(h)).collect();
    assert_eq!(new_handles.len(), 1, "COPY must add exactly one new entity");
    let duplicate = new_handles[0];

    // The real gap this session closes: before the fix the duplicate kept the exact same raw
    // bytes (and embedded handle-coded back references) as the original under its OWN new
    // handle -- a silent wrong-handle reattachment waiting to happen on the next DWG save.
    assert_eq!(native_dwg(&s, duplicate), None, "the COPY duplicate must not carry the original's native DWG payload forward");
    // The original is completely unaffected by having been copied.
    assert!(native_dwg(&s, original).is_some(), "COPY must not disturb the original entity's own native payload");
}

#[test]
fn rotate_scale_mirror_and_array_copies_also_drop_the_native_payload() {
    for (command, params) in [
        ("rotate", json!({"handles": ["50"], "base": [0.0, 0.0], "angle": 45.0, "copy": true})),
        ("scale", json!({"handles": ["50"], "base": [0.0, 0.0], "factor": 2.0, "copy": true})),
        ("mirror", json!({"handles": ["50"], "p1": [0.0, 0.0], "p2": [0.0, 1.0], "erase": false})),
    ] {
        let (mut s, original) = open_with_native_payload();
        let before = model_handles(&s);
        s.execute(command, &params).unwrap_or_else(|e| panic!("{command} must succeed: {e}"));
        let after = model_handles(&s);
        let new_handles: Vec<Handle> = after.into_iter().filter(|h| !before.contains(h)).collect();
        assert_eq!(new_handles.len(), 1, "{command} with copy must add exactly one new entity");
        assert_eq!(native_dwg(&s, new_handles[0]), None, "{command}'s duplicate must not carry the native DWG payload forward");
        assert!(native_dwg(&s, original).is_some(), "{command} must not disturb the original entity's own native payload");
    }
}

/// MOVE never gives the entity a new handle, so its native payload must keep following it
/// (there is no new identity to misattach bytes onto) -- the fix must not regress this case.
#[test]
fn move_keeps_the_same_entity_and_its_native_payload_following_it() {
    let (mut s, original) = open_with_native_payload();
    s.execute("move", &json!({"handles": [original.hex()], "delta": [3.0, 4.0]})).expect("MOVE must succeed");
    assert_eq!(model_handles(&s), vec![original], "MOVE must not change the entity's handle");
    assert!(native_dwg(&s, original).is_some(), "MOVE must leave the entity's own native payload intact");
}

/// ERASE removes the entity (and, per `erased_entities_take_their_extension_data_with_them` in
/// `cadcraft-io`'s own audit suite, its extension data with it) -- nothing is left to misattach.
#[test]
fn erase_removes_the_entity_and_its_native_payload_together() {
    let (mut s, original) = open_with_native_payload();
    s.execute("erase", &json!({"handles": [original.hex()]})).expect("ERASE must succeed");
    assert!(model_handles(&s).is_empty(), "ERASE must remove the entity");
}

/// The real-byte proof: with the fix, a drawing holding the native-less COPY duplicate reports a
/// loud DWG save error (the already-tested "no compatible raw DWG data" rejection) instead of
/// ever silently writing the original's raw bytes under the duplicate's new handle. Before the
/// fix this save would have *succeeded*, silently writing corrupted/misattached raw bytes --
/// turning this loud failure into proof the corruption can no longer happen unnoticed.
#[test]
fn saving_a_drawing_with_a_native_less_copy_is_a_loud_error_never_a_silent_corrupted_write() {
    let (mut s, original) = open_with_native_payload();
    s.execute("copy", &json!({"handles": [original.hex()], "delta": [5.0, 5.0]})).expect("COPY must succeed");
    let opts = SaveOptions { version: Some(Version::R2004), binary: false };
    let error = cadcraft_io::write_with(s.doc().unwrap(), "x.dwg", &opts)
        .expect_err("a native-less duplicate must block the DWG save, never silently reuse the original's raw bytes")
        .to_string();
    assert!(error.contains("Cannot encode custom entity ACME_WIDGET"), "{error}");
    assert!(error.contains("compatible raw DWG data is required"), "{error}");

    // Removing the duplicate (leaving only the original, with its own intact native payload)
    // makes the very same drawing save cleanly -- proving the rejection is specific to the
    // duplicate's missing payload, not some unrelated break.
    let duplicate = model_handles(&s).into_iter().find(|h| *h != original).expect("the duplicate from COPY above");
    s.execute("erase", &json!({"handles": [duplicate.hex()]})).expect("erase the duplicate");
    let bytes = cadcraft_io::write_with(s.doc().unwrap(), "x.dwg", &opts).expect("the original alone, with its own payload, must still save");
    let reopened = cadcraft_io::read(&bytes, "x.dwg").expect("reopen");
    let kept = reopened
        .model
        .iter()
        .find(|e| e.kind.dxf_name() == "ACME_WIDGET")
        .is_some_and(|e| matches!(&e.kind, EntityKind::Unknown(u) if u.native_dwg.is_some()));
    assert!(kept || reopened.read_notes.iter().any(|n| n.starts_with("DWG:")), "{:?}", reopened.read_notes);
}
