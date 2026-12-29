//! #528/FF1 round 5: exhaustively grepping every `new_handle()` call site in `crates/engine`
//! found one more gap, this time in AUDIT itself rather than a duplication command. AUDIT's own
//! handle-collision fix (`crates/engine/src/audit.rs`, `Action::Rehandle`) resolves two objects
//! sharing the same handle (reachable from a hostile/hand-edited DXF/DWG file, per AGENTS.md's
//! "input-derived numbers are hostile" standard) by removing the colliding object and re-pushing
//! it under a brand-new handle. It never called `Entity::detach_duplicated_native_dwg()` on that
//! object. If the colliding object is an `Unknown` entity carrying a raw merged DWG payload
//! (captured for its OLD, now-discarded handle, with handle-coded back references baked into its
//! own bytes), the payload rides along unchanged onto the brand-new handle: the next DWG save
//! would silently reattach those bytes to a DIFFERENT record's identity -- the exact "same bytes,
//! different identity" corruption shape rounds 3-4 closed at every duplication site, just
//! reachable here through AUDIT's handle-collision repair instead of a copy/array/block command.
#![cfg(not(target_arch = "wasm32"))]

use cadcraft_doc::{Common, Drawing, Entity, EntityKind, Handle, NativeDwg, Unknown};
use cadcraft_engine::Session;
use cadcraft_io::{SaveOptions, Version};
use serde_json::json;

const COLLIDING_HANDLE: Handle = Handle(0x50);

/// A drawing with a good line at handle 0x50 in model space, then a SEPARATE object -- an
/// `Unknown` entity carrying a native DWG payload -- in a block definition's own entities at the
/// SAME handle (`EntityStore::push` dedupes within one store, so a genuine collision must span
/// two different locations, exactly like the existing `objects()` test's "same handle in model
/// space and in a layout" case). AUDIT's `objects()` shares one `seen` set across every location
/// in `Model`-then-layouts-then-blocks order, so the block's widget (seen second) is the one
/// AUDIT rehandles.
fn drawing_with_colliding_unknown_native_entity() -> Drawing {
    let mut d = Drawing::new_metric();
    d.model.push(Entity {
        handle: COLLIDING_HANDLE,
        common: Common { layer: "0".into(), ..Common::default() },
        kind: EntityKind::Line(cadcraft_doc::Line { a: cadcraft_geom::Vec3::ZERO, b: cadcraft_geom::Vec3::new(10.0, 0.0, 0.0) }),
    });
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x06] };
    let mut b = cadcraft_doc::Block::new("W");
    b.entities.push(Entity {
        handle: COLLIDING_HANDLE,
        common: Common { layer: "0".into(), ..Common::default() },
        kind: EntityKind::Unknown(Unknown { dxf_type: "ACME_WIDGET".into(), tags: Vec::new(), native_dwg: Some(native) }),
    });
    d.blocks.insert("W".into(), std::sync::Arc::new(b));
    d
}

fn native_dwg_of_widget(d: &Drawing) -> Option<NativeDwg> {
    d.model.iter().chain(d.blocks.values().flat_map(|b| b.entities.iter())).find(|e| e.kind.dxf_name() == "ACME_WIDGET").and_then(|e| match &e.kind {
        EntityKind::Unknown(u) => u.native_dwg.clone(),
        _ => None,
    })
}

#[test]
fn audit_fix_rehandling_a_colliding_unknown_entity_drops_its_native_dwg_payload() {
    let d = drawing_with_colliding_unknown_native_entity();
    assert_eq!(d.model.iter().filter(|e| e.handle == COLLIDING_HANDLE).count(), 1, "fixture setup: the line alone, in model space");
    assert_eq!(
        d.block("W").expect("block W").entities.iter().filter(|e| e.handle == COLLIDING_HANDLE).count(),
        1,
        "fixture setup: the widget alone, in block W, sharing the line's handle"
    );
    assert!(native_dwg_of_widget(&d).is_some(), "fixture setup: the widget must have the payload before AUDIT");

    let mut s = Session::new();
    s.open_drawing(d, "collision.dxf", None);
    let r = s.execute("audit", &json!({"fix": true})).expect("AUDIT fix must succeed");
    assert!(r["fixed"].as_u64().unwrap_or(0) >= 1, "AUDIT must report at least one fix: {r:#}");

    let d = s.doc().expect("doc");
    assert_eq!(d.model.iter().find(|e| e.handle == COLLIDING_HANDLE).map(|e| e.kind.dxf_name()), Some("LINE"), "the line keeps its original handle");
    let in_block =
        d.block("W").expect("block W").entities.iter().find(|e| e.kind.dxf_name() == "ACME_WIDGET").expect("the widget must still be in block W");
    assert_ne!(in_block.handle, COLLIDING_HANDLE, "the colliding widget must be rehandled, not the line seen first");

    // The real gap this test closes: before the fix the rehandled widget kept the exact same raw
    // bytes (and embedded handle-coded back references) under its OWN brand-new handle.
    assert!(
        matches!(&in_block.kind, EntityKind::Unknown(u) if u.native_dwg.is_none()),
        "AUDIT's handle-collision fix must drop the rehandled Unknown entity's native DWG payload, not carry it forward onto the new handle"
    );
}

/// The real-byte proof: saving after AUDIT's fix is a loud, already-tested DWG rejection of the
/// native-less rehandled widget, never a silent write of bytes misattached to its new handle.
#[test]
fn saving_after_audit_rehandles_the_collision_is_a_loud_error_never_a_silent_corrupted_write() {
    let d = drawing_with_colliding_unknown_native_entity();
    let mut s = Session::new();
    s.open_drawing(d, "collision.dxf", None);
    s.execute("audit", &json!({"fix": true})).expect("AUDIT fix must succeed");

    let opts = SaveOptions { version: Some(Version::R2004), binary: false };
    let error = cadcraft_io::write_with(s.doc().unwrap(), "x.dwg", &opts)
        .expect_err("a native-less rehandled widget must block the DWG save, never silently reuse the original's raw bytes")
        .to_string();
    assert!(error.contains("Cannot encode custom entity ACME_WIDGET"), "{error}");
    assert!(error.contains("compatible raw DWG data is required"), "{error}");
}

/// AUDIT without a collision (an ordinary Unknown entity, unique handle) must not touch its
/// native payload at all -- this fix is scoped to the actual rehandling action.
#[test]
fn audit_fix_leaves_a_non_colliding_unknown_entitys_native_payload_untouched() {
    let mut d = Drawing::new_metric();
    let native = NativeDwg { type_code: 500, handle_bits: 0, version: Version::R2004.code().into(), data: vec![0xC5, 0xAC, 0xFE, 0xED, 0x00, 0x07] };
    let h = d.new_handle();
    d.model.push(Entity {
        handle: h,
        common: Common { layer: "0".into(), ..Common::default() },
        kind: EntityKind::Unknown(Unknown { dxf_type: "ACME_WIDGET".into(), tags: Vec::new(), native_dwg: Some(native) }),
    });
    let mut s = Session::new();
    s.open_drawing(d, "clean.dxf", None);
    s.execute("audit", &json!({"fix": true})).expect("AUDIT fix must succeed");
    assert!(native_dwg_of_widget(s.doc().unwrap()).is_some(), "AUDIT must not disturb an Unknown entity with no handle collision");
}
