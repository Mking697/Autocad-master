//! Carries DWG entities' and objects' raw source bytes across CADCraft's own DWG↔DXF text
//! bridge (`crates/dwg`), which otherwise has no way to hold binary data and so loses the only
//! copy that could ever write an unmodelled record back to DWG losslessly (#528/FF1).
//!
//! `acadrust` (the vendored DWG dependency, used unmodified) already keeps these bytes on its
//! own `UnknownEntity`/`ObjectType::Unknown` when it can't interpret a record, and its own DWG
//! writer already round-trips them verbatim when asked to re-encode the same document — nothing
//! here changes that dependency. What's missing is getting the bytes from one `acadrust` call to
//! the next through CADCraft's `Drawing`, since the DXF text in between can't carry them: [`read`]
//! attaches them (by handle) onto the matching [`cadcraft_doc::Unknown`] entities and
//! [`cadcraft_doc::ForeignObject`]s after the DXF is parsed; [`collect`] gathers them back up
//! before the DWG bridge writes.

use std::collections::HashMap;
use std::sync::Arc;

use cadcraft_doc::{Drawing, EntityKind, EntityStore, Handle, NativeDwg};
use cadcraft_dwg::{NativePayload, NativePayloads};

fn to_doc(p: &NativePayload) -> NativeDwg {
    NativeDwg { type_code: p.type_code, handle_bits: p.handle_bits, version: p.version.clone(), data: p.data.clone() }
}

fn to_dwg(n: &NativeDwg) -> NativePayload {
    NativePayload { type_code: n.type_code, handle_bits: n.handle_bits, version: n.version.clone(), data: n.data.clone() }
}

/// Attaches `native`'s raw bytes (by handle) onto `d`'s matching `Unknown` entities and foreign
/// objects, after the DXF the DWG bridge converted to has already been read into `d`.
pub(crate) fn read(d: &mut Drawing, native: &NativePayloads) {
    if native.is_empty() {
        return;
    }
    let attach = |store: &mut EntityStore| {
        let handles: Vec<Handle> = store.iter().filter(|e| matches!(e.kind, EntityKind::Unknown(_))).map(|e| e.handle).collect();
        for h in handles {
            if let Some(p) = native.get(&h.0) {
                store.modify(h, |e| {
                    if let EntityKind::Unknown(u) = &mut e.kind {
                        u.native_dwg = Some(to_doc(p));
                    }
                });
            }
        }
    };
    attach(&mut d.model);
    for l in &mut d.layouts {
        attach(&mut l.entities);
    }
    for b in d.blocks.values_mut() {
        attach(&mut Arc::make_mut(b).entities);
    }
    if d.foreign.objects.iter().any(|o| native.contains_key(&o.handle.0)) {
        let f = Arc::make_mut(&mut d.foreign);
        for o in &mut f.objects {
            if let Some(p) = native.get(&o.handle.0) {
                o.native_dwg = Some(to_doc(p));
            }
        }
    }
}

/// Every `NativeDwg` payload `d` carries, by handle, ready for the DWG bridge to reattach onto
/// its matching unknown entity or object before writing — the reverse of [`read`].
pub(crate) fn collect(d: &Drawing) -> NativePayloads {
    let mut out: NativePayloads = HashMap::new();
    let mut take = |h: Handle, n: &NativeDwg| {
        out.insert(h.0, to_dwg(n));
    };
    for e in d.model.iter() {
        if let EntityKind::Unknown(u) = &e.kind
            && let Some(n) = &u.native_dwg
        {
            take(e.handle, n);
        }
    }
    for l in &d.layouts {
        for e in l.entities.iter() {
            if let EntityKind::Unknown(u) = &e.kind
                && let Some(n) = &u.native_dwg
            {
                take(e.handle, n);
            }
        }
    }
    for b in d.blocks.values() {
        for e in b.entities.iter() {
            if let EntityKind::Unknown(u) = &e.kind
                && let Some(n) = &u.native_dwg
            {
                take(e.handle, n);
            }
        }
    }
    for o in &d.foreign.objects {
        if let Some(n) = &o.native_dwg {
            take(o.handle, n);
        }
    }
    out
}
