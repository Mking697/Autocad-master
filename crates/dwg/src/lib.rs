//! DWG support through a DXF bridge.
//!
//! DWG files are read with the `acadrust` crate (MPL-2.0, used unmodified as a dependency) and
//! converted to DXF bytes, which CADCraft's own DXF reader maps to its document model; saving
//! goes the other way. Keeping the dependency behind this byte-level API isolates it: nothing
//! else in CADCraft depends on its types. Native targets only (it memory-maps files).
//!
//! # Guardrails around the third-party decoder
//!
//! The decoder allocates tables and section buffers from sizes a (possibly damaged or hostile)
//! file declares, and once it starts it cannot be interrupted (an allocation failure aborts the
//! process, which `catch_unwind` cannot recover). Because the dependency is used unmodified, this
//! crate guards it from the outside:
//!
//! - Both directions reject oversized input *before* the decoder runs ([`Limits::max_dwg_bytes`]
//!   for DWG→DXF, [`Limits::max_dxf_bytes`] for DXF→DWG), and the DWG→DXF output is capped while
//!   it is written (`CappedWriter`).
//! - The reader and writer run inside `catch_unwind`, so a decode failure is reported instead of
//!   crashing.
//!
//! These bound the input- and output-size variants. A small file that declares a huge internal
//! table or section can still make the dependency allocate before any size is known; fully fixing
//! that requires an upstream fix in `acadrust` (validate declared sizes against a decoded-memory
//! budget) or running the decode in a separate worker with an OS memory limit. The limits here
//! keep the blast radius bounded in the meantime.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

/// DWG version codes we can write.
pub const VERSIONS: &[(&str, &str)] =
    &[("AC1014", "14"), ("AC1015", "2000"), ("AC1018", "2004"), ("AC1021", "2007"), ("AC1024", "2010"), ("AC1027", "2013"), ("AC1032", "2018")];

/// True when the bytes look like a DWG file (`AC10xx` magic).
pub fn is_dwg(bytes: &[u8]) -> bool {
    bytes.len() > 6 && bytes.starts_with(b"AC10") && bytes.get(4..6).is_some_and(|v| v.iter().all(u8::is_ascii_digit))
}

/// The DWG version code of a file (e.g. "AC1032").
pub fn version(bytes: &[u8]) -> Option<String> {
    is_dwg(bytes).then(|| String::from_utf8_lossy(bytes.get(0..6).unwrap_or_default()).to_string())
}

/// Size limits for reading a DWG file. DWG is compressed and the DXF text it converts to is
/// several times larger (about 6x in our tests: a 10 MB DWG becomes about 60 MB of DXF), so
/// the limits are generous for real drawings. They exist because a damaged file, or one the reader
/// misreads, can make the DWG reader produce a drawing thousands of times larger than the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Largest DWG file read at all (checked before reading starts).
    pub max_dwg_bytes: usize,
    /// Largest DXF rendition of a DWG (checked while it is written).
    pub max_dxf_bytes: usize,
}

impl Limits {
    /// 512 MB of DWG, 1 GB of DXF (more than the DXF reader's group-code limit fills).
    pub const DEFAULT: Limits = Limits { max_dwg_bytes: 512 << 20, max_dxf_bytes: 1 << 30 };
}

/// A byte count in megabytes for messages ("9.9 MB", "1024 MB").
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn mb(n: u64) -> String {
    let m = n as f64 / f64::from(1u32 << 20);
    if m >= 100.0 { format!("{m:.0} MB") } else { format!("{m:.1} MB") }
}

/// A DWG entity's or object's exact source-file record bytes, kept outside the DXF text bridge
/// (which has no way to carry binary data) so that saving an unchanged one back to DWG can write
/// it back verbatim instead of losing it or rejecting the save.
///
/// `acadrust`'s own reader already fills this in on its `UnknownEntity`/`ObjectType::Unknown`
/// when it can't interpret a record, and its own writer already round-trips it losslessly when
/// asked to re-encode the same document (see [`Limits`] module doc and `dwg_writer.rs`'s
/// "compatible raw DWG data is required" check) — nothing here changes that dependency. What's
/// missing is carrying the bytes across CADCraft's own DWG→DXF text→DWG bridge, which otherwise
/// discards them before the writer ever sees them again. [`dwg_to_dxf_noted_native`] captures
/// them on read; [`dxf_to_dwg_as_native`] reattaches them on write, by handle.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct NativePayload {
    /// The DWG object type code the record was read with.
    pub type_code: i16,
    /// Handle-stream bit count the record needs to be re-framed with (R2010+ DWG).
    pub handle_bits: i64,
    /// The DWG version code (e.g. "AC1032") the bytes were read from: a save at a different
    /// version can't reuse them (the record layout isn't the same across versions).
    pub version: String,
    /// The exact merged-stream record bytes, between the length prefix and the CRC trailer.
    pub data: Vec<u8>,
}

/// [`NativePayload`]s by their record's handle (the numeric value, not a `cadcraft_doc::Handle`,
/// to keep this crate free of a dependency on `cadcraft_doc`).
pub type NativePayloads = std::collections::HashMap<u64, NativePayload>;

/// Most records [`NativePayload`]s are captured or reattached for in one document: a file with
/// unbounded unknown records (hostile or merely huge) is capped rather than copying all of it.
const MAX_NATIVE: usize = 200_000;

#[cfg(not(target_arch = "wasm32"))]
mod mleader_style;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::io::{Cursor, Write};
    use std::panic::AssertUnwindSafe;

    use super::{Limits, mb};

    /// Read DWG bytes and return an ASCII DXF rendition, within [`Limits::DEFAULT`].
    pub fn dwg_to_dxf(bytes: &[u8]) -> Result<Vec<u8>, String> {
        dwg_to_dxf_with(bytes, Limits::DEFAULT)
    }

    /// [`dwg_to_dxf`] with explicit limits. Both are checked before the expensive step they
    /// guard: the input size before the DWG reader runs, the DXF size while it is written, so a
    /// runaway conversion stops at the limit instead of filling memory first.
    pub fn dwg_to_dxf_with(bytes: &[u8], limits: Limits) -> Result<Vec<u8>, String> {
        dwg_to_dxf_noted(bytes, limits).map(|(dxf, _)| dxf)
    }

    /// [`dwg_to_dxf_with`], also returning notes on what the read left out. The reader runs in
    /// failsafe mode: an object record it can't decode is skipped instead of failing the whole
    /// file, and the notes say how many were skipped and of which types, so a partial read never
    /// passes for a complete one.
    pub fn dwg_to_dxf_noted(bytes: &[u8], limits: Limits) -> Result<(Vec<u8>, Vec<String>), String> {
        dwg_to_dxf_noted_native(bytes, limits).map(|(dxf, notes, _)| (dxf, notes))
    }

    /// [`dwg_to_dxf_noted`], also returning the exact source bytes of every entity and object
    /// `acadrust` read but doesn't model as one of its own types (proxy entities, other
    /// applications' custom classes, …): see [`super::NativePayload`]. Saving the resulting
    /// drawing back to DWG unchanged can hand these to [`dxf_to_dwg_as_native`] so the record
    /// round-trips byte for byte, instead of CADCraft's own DXF text bridge losing the only copy
    /// of it that could ever write it back.
    pub fn dwg_to_dxf_noted_native(bytes: &[u8], limits: Limits) -> Result<(Vec<u8>, Vec<String>, super::NativePayloads), String> {
        if bytes.len() > limits.max_dwg_bytes {
            return Err(format!("DWG: the file is {}, larger than the {} CADCraft opens", mb(bytes.len() as u64), mb(limits.max_dwg_bytes as u64)));
        }
        let outcome = std::panic::catch_unwind(|| {
            acadrust::DwgReader::from_stream_with_options(Cursor::new(bytes), acadrust::DwgReadOptions::failsafe()).read_with_stats()
        })
        .map_err(|_| "the DWG reader failed on this file".to_string())?
        .map_err(|e| format!("DWG: {e}"))?;
        // Failsafe skips records, not whole files: when the objects stream itself couldn't be
        // read (a damaged header or section map, or not a DWG at all), nothing was read.
        if !outcome.stats.record_stream_read {
            let why = outcome.stats.diagnostics.first().map(|d| d.message.trim_start_matches("Failsafe: ").to_string());
            return Err(format!("DWG: {}", why.unwrap_or_else(|| "the file's objects couldn't be read".to_string())));
        }
        let mut notes = read_notes(&outcome.stats);
        let mut doc = outcome.document;
        current_style_names(&mut doc);
        table_merges(&mut doc);
        table_style_rows(&mut doc, false);
        table_cell_content_overrides_to_style(&mut doc);
        let orphans = drop_orphaned_dgn_components(&mut doc);
        if orphans > 0 {
            let (s, were) = if orphans == 1 { ("", "was") } else { ("s", "were") };
            notes.push(format!("DWG: {orphans} DGN line style component{s} that no line style definition uses {were} left out"));
        }
        let (native, native_truncated) = capture_native(&doc);
        if let Some(note) = native_truncation_note(native_truncated) {
            notes.push(note);
        }
        let mut out = CappedWriter { buf: Vec::new(), limit: limits.max_dxf_bytes, exceeded: false };
        let written = std::panic::catch_unwind(AssertUnwindSafe(|| acadrust::DxfWriter::new(&doc).write_to_writer(&mut out)))
            .map_err(|_| "the DWG→DXF conversion failed on this file".to_string())?;
        if out.exceeded {
            return Err(format!(
                "DWG: converting this {} file produced more than {} of drawing data (the limit); \
                 the file is probably damaged, or uses objects the DWG reader misreads",
                mb(bytes.len() as u64),
                mb(limits.max_dxf_bytes as u64)
            ));
        }
        written.map_err(|e| format!("DWG→DXF: {e}"))?;
        Ok((add_header_vars(out.buf, &doc.header), notes, native))
    }

    /// The DWG version code [`acadrust::DxfVersion`] writes as (`"AC1032"`, …), or `None` for a
    /// code [`super::VERSIONS`] doesn't list (a hostile or future value stored in a drawing).
    fn version_code(version: acadrust::DxfVersion) -> Option<&'static str> {
        super::VERSIONS.iter().map(|(code, _)| *code).find(|code| parse_version(code) == Some(version))
    }

    /// Parses a DWG version code (`"AC1032"`), or `None` for one CADCraft doesn't write.
    fn parse_version(version: &str) -> Option<acadrust::DxfVersion> {
        match version.trim().to_ascii_uppercase().as_str() {
            "AC1014" => Some(acadrust::DxfVersion::AC1014),
            "AC1015" => Some(acadrust::DxfVersion::AC1015),
            "AC1018" => Some(acadrust::DxfVersion::AC1018),
            "AC1021" => Some(acadrust::DxfVersion::AC1021),
            "AC1024" => Some(acadrust::DxfVersion::AC1024),
            "AC1027" => Some(acadrust::DxfVersion::AC1027),
            "AC1032" => Some(acadrust::DxfVersion::AC1032),
            _ => None,
        }
    }

    /// The [`super::NativePayload`]s of every entity and object `doc` holds raw source bytes
    /// for: `acadrust`'s own reader fills `raw_dwg_data` in when it can't interpret a record
    /// (see its `UnknownEntity`/`ObjectType::Unknown` doc comments), which this crate's DXF text
    /// bridge otherwise has no way to carry further. Capped at [`super::MAX_NATIVE`]
    /// records: a hostile file with unbounded unknown records keeps this bounded rather than an
    /// unlimited memory copy of the whole file's payloads. The second value is how many more
    /// otherwise-eligible records were left out — either past that cap, or (see below) because
    /// two eligible records shared the same handle — so the caller can tell the user instead of
    /// the save silently losing them, or silently mixing them up, later (#528/FF1).
    ///
    /// `doc.entities()` and `doc.objects` are two separate collections, but DWG handles are a
    /// single namespace across both: a well-formed file never reuses one, but a hostile or
    /// corrupted file can (`acadrust` itself defends against this on its own read path, see
    /// `document.rs`'s object/table handle-collision resolution). [`super::NativePayloads`] is
    /// one flat map keyed only by that numeric handle, with no room to record which record a
    /// payload came from — so if two eligible records collided, keying by handle alone would
    /// silently let one clobber the other's entry, and [`apply_native`] would then reattach
    /// *that* payload's bytes (and `type_code`) to *both* records by that same handle: not a
    /// loss but active corruption, one record's raw DWG bytes written back under the other's
    /// identity. Every eligible record is gathered first and handles counted before anything is
    /// inserted, so a collision drops every colliding record's payload (counted in `truncated`,
    /// same as the cap) instead of mixing their bytes.
    fn capture_native(doc: &acadrust::CadDocument) -> (super::NativePayloads, usize) {
        use acadrust::entities::{EntityType, ExtendedEntityData};
        use acadrust::objects::{ClassObjectData, ObjectType};
        let mut found: Vec<(u64, super::NativePayload)> = Vec::new();
        for e in doc.entities() {
            let hit = match e {
                EntityType::Unknown(u) => u
                    .raw_dwg_data
                    .as_ref()
                    .zip(u.dwg_source_version.and_then(version_code))
                    .map(|(data, version)| (u.dwg_type_code, u.dwg_handle_bits, version, data)),
                // `LAYOUTPRINTCONFIG` and `Format` (`mcsDbObjectFormat`) aren't `Unknown` records —
                // `acadrust` models them, but its own DXF writer emits only a handful of fixed
                // fields for them (a flag byte, or nothing at all) and leaves the rest of their
                // real content out, same as `Unknown`'s own doc comment describes for its own
                // `raw_dwg_data`. Without capturing these the same way, every DWG→DXF→DWG round
                // trip through CADCraft's bridge silently empties them out, with no note and no
                // error (#528/FF1).
                EntityType::Extended(ext) => match &ext.data {
                    ExtendedEntityData::LayoutPrintConfig(d) => d
                        .raw_dwg_data
                        .as_ref()
                        .zip(d.raw_dwg_version.and_then(version_code))
                        .map(|(data, version)| (0i16, d.raw_dwg_handle_bits, version, data)),
                    ExtendedEntityData::Format(d) => d
                        .raw_dwg_data
                        .as_ref()
                        .zip(d.raw_dwg_version.and_then(version_code))
                        .map(|(data, version)| (0i16, d.raw_dwg_handle_bits, version, data)),
                    _ => None,
                },
                _ => None,
            };
            if let Some((type_code, handle_bits, version, data)) = hit {
                found.push((
                    e.common().handle.value(),
                    super::NativePayload { type_code, handle_bits, version: version.to_string(), data: data.clone() },
                ));
            }
        }
        for o in doc.objects.values() {
            let hit = match o {
                ObjectType::Unknown { handle, raw_dwg_data: Some(data), raw_dwg_handle_bits, raw_dwg_version: Some(version), .. } => {
                    version_code(*version).map(|version| (handle.value(), *raw_dwg_handle_bits, version, data))
                }
                // `CSACDOCUMENTOPTIONS` (`ClassObjectData::CsacDocumentOptions`) is the same
                // kind of case as `LayoutPrintConfig`/`Format` above: a real, class-registered
                // DWG object `acadrust` models structurally, but whose own DXF writer emits only
                // `class_version` (a single field) via `write_class_object_header(object, "")`,
                // leaving the rest of the real payload out — so every DWG→DXF→DWG round trip
                // through CADCraft's bridge silently empties it, with no note and no error
                // (#528/FF1). It carries the identical `raw_dwg_data`/`raw_dwg_handle_bits`/
                // `raw_dwg_version` triple, consulted by `acadrust`'s own DWG object writer for
                // verbatim passthrough the same way `Unknown`'s is.
                ObjectType::ClassObject(c) => match &c.data {
                    ClassObjectData::CsacDocumentOptions(d) => d
                        .raw_dwg_data
                        .as_ref()
                        .zip(d.raw_dwg_version.and_then(version_code))
                        .map(|(data, version)| (c.handle.value(), d.raw_dwg_handle_bits, version, data)),
                    _ => None,
                },
                _ => None,
            };
            if let Some((handle, handle_bits, version, data)) = hit {
                found.push((handle, super::NativePayload { type_code: 0, handle_bits, version: version.to_string(), data: data.clone() }));
            }
        }
        let mut counts: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
        for (handle, _) in &found {
            *counts.entry(*handle).or_insert(0) += 1;
        }
        let mut out = super::NativePayloads::new();
        let mut truncated = 0usize;
        for (handle, payload) in found {
            // More than one eligible record shares this handle (hostile/corrupted input): drop
            // every one of them rather than let the last write silently win and get reattached
            // under another record's identity.
            if counts.get(&handle).copied().unwrap_or(0) > 1 {
                truncated += 1;
                continue;
            }
            if out.len() >= super::MAX_NATIVE {
                truncated += 1;
                continue;
            }
            out.insert(handle, payload);
        }
        (out, truncated)
    }

    /// The user-facing note on records with preservable raw bytes that [`capture_native`] left
    /// out past [`super::MAX_NATIVE`] (`truncated` is its second return value), or `None` when
    /// nothing was left out. Pushed into [`dwg_to_dxf_noted_native`]'s notes the same way the
    /// DGN line style and skipped-record notes are, so a save over the original file losing
    /// these bytes is told to the user instead of happening silently (#528/FF1).
    fn native_truncation_note(truncated: usize) -> Option<String> {
        if truncated == 0 {
            return None;
        }
        let (s, were, them) = if truncated == 1 { ("", "was", "it") } else { ("s", "were", "them") };
        Some(format!(
            "DWG: this file has more than {} entities or objects with raw bytes worth preserving for a lossless \
             save back to DWG; the {truncated} record{s} past that limit {were} left out and saving over the \
             original file would lose {them}",
            super::MAX_NATIVE
        ))
    }

    /// Reattaches `native`'s raw bytes (by handle) onto `doc`'s matching unknown entities and
    /// objects, so `acadrust`'s own DWG writer can round-trip them verbatim instead of rejecting
    /// the save for want of a native encoder. A payload whose [`super::NativePayload::version`]
    /// doesn't match `doc`'s is left unattached: the record layout differs across versions, and
    /// `acadrust`'s writer already rejects a version mismatch on its own raw data the same way,
    /// so this never hands it bytes it could misread as another version's record.
    fn apply_native(doc: &mut acadrust::CadDocument, native: &super::NativePayloads) {
        use acadrust::entities::{EntityType, ExtendedEntityData};
        use acadrust::objects::{ClassObjectData, ObjectType};
        let Some(target) = version_code(doc.version) else { return };
        for e in doc.entities_mut() {
            let handle = e.common().handle.value();
            let Some(p) = native.get(&handle) else { continue };
            if p.version != target {
                continue;
            }
            let Some(version) = parse_version(&p.version) else { continue };
            match e {
                EntityType::Unknown(u) => {
                    u.raw_dwg_data = Some(p.data.clone());
                    u.dwg_handle_bits = p.handle_bits;
                    u.dwg_type_code = p.type_code;
                    u.dwg_source_version = Some(version);
                }
                // See [`capture_native`]'s doc comment: these two carry the same kind of
                // preservable raw bytes `Unknown` does, outside its own variant (#528/FF1).
                EntityType::Extended(ext) => match &mut ext.data {
                    ExtendedEntityData::LayoutPrintConfig(d) => {
                        d.raw_dwg_data = Some(p.data.clone());
                        d.raw_dwg_handle_bits = p.handle_bits;
                        d.raw_dwg_version = Some(version);
                    }
                    ExtendedEntityData::Format(d) => {
                        d.raw_dwg_data = Some(p.data.clone());
                        d.raw_dwg_handle_bits = p.handle_bits;
                        d.raw_dwg_version = Some(version);
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        for o in doc.objects.values_mut() {
            match o {
                ObjectType::Unknown { handle, raw_dwg_data, raw_dwg_handle_bits, raw_dwg_version, .. } => {
                    if let Some(p) = native.get(&handle.value())
                        && p.version == target
                        && let Some(version) = parse_version(&p.version)
                    {
                        *raw_dwg_data = Some(p.data.clone());
                        *raw_dwg_handle_bits = p.handle_bits;
                        *raw_dwg_version = Some(version);
                    }
                }
                // See [`capture_native`]'s doc comment: carries the same kind of preservable
                // raw bytes `Unknown` does, outside its own variant (#528/FF1).
                ObjectType::ClassObject(c) => {
                    if let ClassObjectData::CsacDocumentOptions(d) = &mut c.data
                        && let Some(p) = native.get(&c.handle.value())
                        && p.version == target
                        && let Some(version) = parse_version(&p.version)
                    {
                        d.raw_dwg_data = Some(p.data.clone());
                        d.raw_dwg_handle_bits = p.handle_bits;
                        d.raw_dwg_version = Some(version);
                    }
                }
                _ => {}
            }
        }
    }

    /// A DWG version code's year label from [`super::VERSIONS`] (`"AC1032"` -> `"2018"`), or the
    /// bare code when it isn't one CADCraft recognises (a hostile or future value in a payload).
    fn version_label(code: &str) -> String {
        super::VERSIONS.iter().find(|(c, _)| *c == code).map(|(_, y)| (*y).to_string()).unwrap_or_else(|| code.to_string())
    }

    /// Native payloads in `native` whose matching `Unknown` entity or object still has no raw
    /// DWG bytes attached after [`apply_native`] ran against `doc` — not because the record has
    /// no preservable bytes at all (that's a separate, already-documented limitation: a custom
    /// class that originated from DXF text with no DWG source, which `acadrust`'s writer reports
    /// on its own), but specifically because the only bytes [`capture_native`] ever captured for
    /// it are valid for a different DWG version than `doc.version`. The record layout isn't the
    /// same across versions, so [`apply_native`] correctly left it unattached; what's missing
    /// without this is telling the caller *why*, and how many records this affects, before
    /// `acadrust`'s own writer rejects the whole save on whichever one it happens to reach first
    /// (#528/FF1). Each entry is that payload's own DWG version code (e.g. `"AC1018"`).
    fn version_locked_native(doc: &acadrust::CadDocument, native: &super::NativePayloads) -> Vec<String> {
        use acadrust::entities::{EntityType, ExtendedEntityData};
        use acadrust::objects::{ClassObjectData, ObjectType};
        let mut out = Vec::new();
        for e in doc.entities() {
            let raw_is_none = match e {
                EntityType::Unknown(u) => u.raw_dwg_data.is_none(),
                EntityType::Extended(ext) => match &ext.data {
                    ExtendedEntityData::LayoutPrintConfig(d) => d.raw_dwg_data.is_none(),
                    ExtendedEntityData::Format(d) => d.raw_dwg_data.is_none(),
                    _ => continue,
                },
                _ => continue,
            };
            if raw_is_none && let Some(p) = native.get(&e.common().handle.value()) {
                out.push(p.version.clone());
            }
        }
        for o in doc.objects.values() {
            let (handle, raw_is_none) = match o {
                ObjectType::Unknown { handle, raw_dwg_data: None, .. } => (handle.value(), true),
                ObjectType::ClassObject(c) => match &c.data {
                    ClassObjectData::CsacDocumentOptions(d) => (c.handle.value(), d.raw_dwg_data.is_none()),
                    _ => continue,
                },
                _ => continue,
            };
            if raw_is_none && let Some(p) = native.get(&handle) {
                out.push(p.version.clone());
            }
        }
        out
    }

    /// The user-facing error for a non-empty [`version_locked_native`] result, telling the
    /// caller up front how many records are affected and which source version(s) would actually
    /// keep them, instead of `acadrust`'s own one-entity-at-a-time "compatible raw DWG data is
    /// required" rejection. Reconstructing the bytes for a different version would need the full
    /// ODA DWG specification for every record type ever captured this way (disclosed, genuinely
    /// out of scope); what this closes is the silence around *why* the save is refused (#528/FF1).
    fn version_locked_native_error(locked: &[String], target: &str) -> String {
        let mut versions: Vec<&str> = locked.iter().map(String::as_str).collect();
        versions.sort_unstable();
        versions.dedup();
        let labels: Vec<String> = versions.iter().map(|v| version_label(v)).collect();
        let (s, were, them) = if locked.len() == 1 { ("", "was", "it") } else { ("s", "were", "them") };
        format!(
            "DWG: {} entity{s} or object{s} {were} only preserved as {} DWG bytes, not {}; saving as {} would lose {them} rather than \
             silently drop them, so the save was refused — save as {} instead to keep {them}",
            locked.len(),
            join_or(&labels),
            version_label(target),
            version_label(target),
            join_or(&labels),
        )
    }

    /// `["2013"]` -> `"2013"`, `["2013", "2018"]` -> `"2013 or 2018"`, `["a", "b", "c"]` ->
    /// `"a, b or c"`.
    fn join_or(items: &[String]) -> String {
        match items.split_last() {
            None => String::new(),
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        }
    }

    /// Most record types named in the skipped-records note.
    const NOTE_TYPES: usize = 6;

    /// The note on object records a failsafe read skipped: how many, and how many of each type
    /// (most first), or nothing when the read was complete.
    pub(crate) fn read_notes(stats: &acadrust::ReadStats) -> Vec<String> {
        let skipped = stats.skipped_source_records;
        if skipped == 0 {
            return Vec::new();
        }
        let label = |t: Option<&str>| match t.map(str::parse::<i16>) {
            Some(Ok(code)) => type_name(code).map_or_else(|| format!("type {code}"), str::to_string),
            Some(Err(_)) => t.unwrap_or_default().to_string(),
            None => "unknown".to_string(),
        };
        let mut by_type: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for d in stats.diagnostics.iter().filter(|d| d.record_handle.is_some()) {
            *by_type.entry(label(d.record_type.as_deref())).or_default() += 1;
        }
        let mut types: Vec<(String, usize)> = by_type.into_iter().collect();
        types.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut list: Vec<String> = types.iter().take(NOTE_TYPES).map(|(t, n)| format!("{t} × {n}")).collect();
        if types.len() > NOTE_TYPES {
            list.push(format!("{} more types", types.len() - NOTE_TYPES));
        }
        let of = if stats.source_records > 0 { format!(" of {}", stats.source_records) } else { String::new() };
        let records = if skipped == 1 && of.is_empty() { "object record" } else { "object records" };
        let (were, them) = if skipped == 1 { ("was", "it") } else { ("were", "them") };
        let which = if list.is_empty() { String::new() } else { format!(" ({})", list.join(", ")) };
        vec![format!(
            "DWG: {skipped}{of} {records} couldn't be read and {were} left out{which}; \
             saving over the original file would lose {them}"
        )]
    }

    /// The DXF name of a DWG object type code with a fixed number (classes, 500 and up, are
    /// numbered per file).
    fn type_name(code: i16) -> Option<&'static str> {
        Some(match code {
            1 => "TEXT",
            2 => "ATTRIB",
            3 => "ATTDEF",
            4 => "BLOCK",
            5 => "ENDBLK",
            6 => "SEQEND",
            7 => "INSERT",
            8 => "MINSERT",
            10..=14 => "VERTEX",
            15 | 16 | 29 | 30 => "POLYLINE",
            17 => "ARC",
            18 => "CIRCLE",
            19 => "LINE",
            20..=26 => "DIMENSION",
            27 => "POINT",
            28 => "3DFACE",
            31 => "SOLID",
            32 => "TRACE",
            33 => "SHAPE",
            34 => "VIEWPORT",
            35 => "ELLIPSE",
            36 => "SPLINE",
            37 => "REGION",
            38 => "3DSOLID",
            39 => "BODY",
            40 => "RAY",
            41 => "XLINE",
            42 => "DICTIONARY",
            43 => "OLEFRAME",
            44 => "MTEXT",
            45 => "LEADER",
            46 => "TOLERANCE",
            47 => "MLINE",
            48 => "BLOCK_CONTROL",
            49 => "BLOCK_RECORD",
            50 => "LAYER_CONTROL",
            51 => "LAYER",
            52 => "STYLE_CONTROL",
            53 => "STYLE",
            56 => "LTYPE_CONTROL",
            57 => "LTYPE",
            60 => "VIEW_CONTROL",
            61 => "VIEW",
            62 => "UCS_CONTROL",
            63 => "UCS",
            64 => "VPORT_CONTROL",
            65 => "VPORT",
            66 => "APPID_CONTROL",
            67 => "APPID",
            68 => "DIMSTYLE_CONTROL",
            69 => "DIMSTYLE",
            70 => "VX_CONTROL",
            71 => "VX_TABLE_RECORD",
            72 => "GROUP",
            73 => "MLINESTYLE",
            74 => "OLE2FRAME",
            77 => "LWPOLYLINE",
            78 => "HATCH",
            79 => "XRECORD",
            80 => "ACDBPLACEHOLDER",
            82 => "LAYOUT",
            _ => return None,
        })
    }

    /// Merged table cells onto the cells. acadrust 0.6.3 reads a 2010+ (AC1024+) DWG table's
    /// merged cells into the table's `merged_ranges` only, while its DXF writer writes each cell's
    /// own merge groups (173, 175, 176), so without this the merges would be lost. Tables whose
    /// cells already carry merges are left alone. Each range's first cell gets the span; the
    /// cells it covers are marked merged with no span of their own, as CADCraft's DXF writer does.
    fn table_merges(doc: &mut acadrust::CadDocument) {
        for e in doc.entities_mut() {
            let acadrust::entities::EntityType::Table(t) = e else { continue };
            if t.merged_ranges.is_empty() || t.rows.iter().flat_map(|r| &r.cells).any(|c| c.merge_width > 1 || c.merge_height > 1) {
                continue;
            }
            let (rows, cols) = (t.rows.len(), t.columns.len());
            // A real table has at most one merge per cell; more ranges than that come from a
            // damaged file and would only make this rows × cols × ranges.
            let max_ranges = rows.saturating_mul(cols).min(1 << 16);
            for r in t.merged_ranges.iter().take(max_ranges).cloned().collect::<Vec<_>>() {
                // Clamp to the table: the ranges come from the file.
                let (bottom, right) = (r.bottom_row.min(rows.saturating_sub(1)), r.right_col.min(cols.saturating_sub(1)));
                if r.top_row > bottom || r.left_col > right || rows == 0 || cols == 0 || (r.top_row, r.left_col) == (bottom, right) {
                    continue;
                }
                let span = |n: usize| i32::try_from(n + 1).unwrap_or(i32::MAX);
                for (ri, row) in t.rows.iter_mut().enumerate().take(bottom + 1).skip(r.top_row) {
                    for (ci, cell) in row.cells.iter_mut().enumerate().take(right + 1).skip(r.left_col) {
                        cell.merged = 1;
                        let first = (ri, ci) == (r.top_row, r.left_col);
                        cell.merge_width = if first { span(right - r.left_col) } else { 0 };
                        cell.merge_height = if first { span(bottom - r.top_row) } else { 0 };
                    }
                }
            }
        }
    }

    /// Table styles' title and header suppression between the two places acadrust 0.6.3 keeps
    /// it. 2010+ (AC1024+) DWG stores it only in the style's flags (title 1, header 2), while
    /// acadrust's DXF reader and writer use the `title_suppressed`/`header_suppressed` fields
    /// (groups 280, 281). `to_flags` copies the fields into the flags before a DWG is written;
    /// otherwise the flags are copied into the fields after one is read. Older versions store
    /// both and are left alone.
    fn table_style_rows(doc: &mut acadrust::CadDocument, to_flags: bool) {
        use acadrust::objects::{ObjectType, TableStyleFlags};
        if doc.version < acadrust::DxfVersion::AC1024 {
            return;
        }
        for o in doc.objects.values_mut() {
            let ObjectType::TableStyle(s) = o else { continue };
            for (bit, suppressed) in
                [(TableStyleFlags::TITLE_SUPPRESSED, &mut s.title_suppressed), (TableStyleFlags::HEADER_SUPPRESSED, &mut s.header_suppressed)]
            {
                if to_flags {
                    s.flags.set(bit, *suppressed);
                } else {
                    *suppressed = s.flags.contains(bit);
                }
            }
        }
    }

    /// A cell's own R2010+ (AC1024+) text height, promoted onto its legacy cell-style override
    /// so acadrust 0.6.6's DXF writer (`write_table_cell`, which reads only `TableCell::style`,
    /// never `TableCell::contents`) actually emits it as the cell's DXF group 140. From R2010 on,
    /// a real AutoCAD-authored table can set text height (and alignment, colour, text style) on
    /// a cell's *content* instead of its legacy style record — acadrust's own DWG reader reads
    /// this correctly into `CellContent::text_height`/`format_override_flags` (and its upstream
    /// project has since fixed the DXF writer to resolve it: hakanaktt/acadrust#1377, "DXF
    /// tables: write heights and alignment set on the cell content", not yet in the 0.6.x line
    /// CADCraft depends on) — but until the writer catches up, a cell with only a content-level
    /// override loses it crossing the DWG→DXF text bridge and silently falls back to the table
    /// style's own height. A customer table style left at AutoCAD's unmodified "Standard"
    /// default (0.18, the built-in English-units height, in a drawing authored in millimetres)
    /// then renders every affected cell's text at an invisible fraction of a millimetre, while
    /// its grid still lays out at the real scale (DXF Reference, TABLE and TABLESTYLE group 140;
    /// confirmed against the real customer file: cells with a content-level height override
    /// have no legacy style override of their own, and dropping this fix reproduces exactly the
    /// invisible-text bug). Cells that already carry a legacy override, or whose content sets no
    /// height, are left alone.
    fn table_cell_content_overrides_to_style(doc: &mut acadrust::CadDocument) {
        use acadrust::entities::table::{CellStyle, CellStylePropertyFlags};
        if doc.version < acadrust::DxfVersion::AC1021 {
            return;
        }
        for e in doc.entities_mut() {
            let acadrust::entities::EntityType::Table(t) = e else { continue };
            for row in &mut t.rows {
                for cell in &mut row.cells {
                    if cell.style.as_ref().is_some_and(|s| s.sets(CellStylePropertyFlags::TEXT_HEIGHT)) {
                        continue;
                    }
                    let Some(h) = cell.contents.first().filter(|c| c.sets(CellStylePropertyFlags::TEXT_HEIGHT)).map(|c| c.text_height) else {
                        continue;
                    };
                    if !(h.is_finite() && h > 0.0) {
                        continue;
                    }
                    let mut style = cell.style.take().unwrap_or_else(CellStyle::new);
                    style.text_height = h;
                    style.legacy_override_bits = true;
                    style.override_flags |= 0x20;
                    cell.style = Some(style);
                }
            }
        }
    }

    /// The DWG dimension flags byte. Its bit 1 is DXF group 70's bit 32 (ODA DWG specification,
    /// common dimension data), which acadrust keeps no copy of from DXF: it is set here as
    /// CADCraft's DXF writer always sets it (#1094). Bit 0, the opposite of group 70's bit 128,
    /// acadrust 0.6.5 reads and writes itself.
    fn dimension_flags(doc: &mut acadrust::CadDocument) {
        for e in doc.entities_mut() {
            let acadrust::entities::EntityType::Dimension(d) = e else { continue };
            d.base_mut().dwg_flags_byte |= 0x02;
        }
    }

    /// Leave out DGN line style components (`LS*COMPONENT`) that no line style definition uses
    /// (#1482). A drawing that once came from MicroStation can carry hundreds of thousands of
    /// them, orphaned copies piled up by earlier DGN imports and copy-pastes (AutoCAD's PURGE
    /// removes them as orphaned data): in a real 83 MB site plan they were 888,483 of 889,053
    /// components and made its DXF rendition 1.2 GB, over [`Limits::DEFAULT`], so the file
    /// didn't open at all. No definition that was read refers to them (a definition the reader
    /// skipped can't use them either) and CADCraft doesn't draw DGN line styles, so nothing
    /// visible is lost.
    /// Every component a definition reaches (directly, or through compound and point
    /// components) is kept, as are the definitions; dictionary entries that named a dropped
    /// component go with it. Returns how many were left out.
    fn drop_orphaned_dgn_components(doc: &mut acadrust::CadDocument) -> usize {
        use acadrust::objects::{DgnLineStyleData, ObjectType};
        use std::collections::{HashMap, HashSet};
        // Each component's references, and the definitions' root components to start from.
        let mut refs: HashMap<acadrust::Handle, Vec<acadrust::Handle>> = HashMap::new();
        let mut stack: Vec<acadrust::Handle> = Vec::new();
        for (h, o) in &doc.objects {
            let ObjectType::DgnLineStyle(ls) = o else { continue };
            match &ls.data {
                DgnLineStyleData::Definition { root_component, .. } => stack.push(*root_component),
                DgnLineStyleData::Component { component, .. } => {
                    refs.insert(*h, component.references());
                }
                DgnLineStyleData::Registered { .. } => {}
            }
        }
        if refs.is_empty() {
            return 0;
        }
        // Each component is visited once, so cycles and shared subtrees end.
        let mut used: HashSet<acadrust::Handle> = HashSet::new();
        while let Some(h) = stack.pop() {
            if let Some(r) = refs.get(&h)
                && used.insert(h)
            {
                stack.extend(r.iter().copied());
            }
        }
        let orphans: HashSet<acadrust::Handle> = refs.into_keys().filter(|h| !used.contains(h)).collect();
        if orphans.is_empty() {
            return 0;
        }
        doc.objects.retain(|h, _| !orphans.contains(h));
        doc.dgn_ls_components.retain(|h, _| !orphans.contains(h));
        for o in doc.objects.values_mut() {
            let ObjectType::Dictionary(d) = o else { continue };
            if d.entries.iter().any(|(_, e)| orphans.contains(e)) {
                d.entries.retain(|(_, e)| !orphans.contains(e));
                let keys: HashSet<&str> = d.entries.iter().map(|(k, _)| k.as_str()).collect();
                d.hard_owner_entries.retain(|k| keys.contains(k.as_str()));
            }
        }
        orphans.len()
    }

    /// Header variables the DWG reader fills in but acadrust's DXF writer (0.6.3) leaves out of
    /// the HEADER section: (name, group code, value).
    fn unwritten_header_vars(h: &acadrust::document::HeaderVariables) -> [(&'static str, i32, String); 7] {
        [
            // DWG holds radians; `$ANGBASE` is in degrees.
            ("$ANGBASE", 50, h.angle_base.to_degrees().to_string()),
            ("$ANGDIR", 70, h.angle_direction.to_string()),
            ("$FILLETRAD", 40, h.fillet_radius.to_string()),
            ("$CHAMFERA", 40, h.chamfer_distance_a.to_string()),
            ("$CHAMFERB", 40, h.chamfer_distance_b.to_string()),
            ("$ELEVATION", 40, h.elevation.to_string()),
            ("$THICKNESS", 40, h.thickness.to_string()),
        ]
    }

    /// Add the [`unwritten_header_vars`] to the HEADER section of acadrust's DXF text, before its
    /// ENDSEC; a variable the writer already wrote is left alone. Text of another layout than
    /// acadrust's (`  0\r\nSECTION\r\n  2\r\nHEADER\r\n` … `  0\r\nENDSEC\r\n`) is returned unchanged.
    fn add_header_vars(mut dxf: Vec<u8>, h: &acadrust::document::HeaderVariables) -> Vec<u8> {
        const START: &[u8] = b"  0\r\nSECTION\r\n  2\r\nHEADER\r\n";
        const END: &[u8] = b"\r\n  0\r\nENDSEC\r\n";
        if !dxf.starts_with(START) {
            return dxf;
        }
        let Some(end) = dxf.windows(END.len()).position(|w| w == END).map(|p| p + 2) else { return dxf };
        let section = dxf.get(..end).unwrap_or_default();
        let mut add = String::new();
        for (name, code, value) in unwritten_header_vars(h) {
            let written = section.windows(name.len() + 2).any(|w| w.starts_with(name.as_bytes()) && w.ends_with(b"\r\n"));
            if !written && value.parse::<f64>().is_ok_and(f64::is_finite) {
                add.push_str(&format!("  9\r\n{name}\r\n{code:>3}\r\n{value}\r\n"));
            }
        }
        dxf.splice(end..end, add.into_bytes());
        dxf
    }

    /// Collects the DXF text and fails the write once it would grow past `limit`.
    struct CappedWriter {
        buf: Vec<u8>,
        limit: usize,
        exceeded: bool,
    }

    impl Write for CappedWriter {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            // Sticky: once over, every later write fails too.
            if self.exceeded || self.buf.len().saturating_add(b.len()) > self.limit {
                self.exceeded = true;
                return Err(std::io::Error::other("DXF size limit reached"));
            }
            self.buf.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Oldest DWG version written; older DXF input is written as this version.
    const MIN_DWG_VERSION: acadrust::DxfVersion = acadrust::DxfVersion::AC1018;

    /// Convert DXF bytes into a DWG file of the DXF's version, and at least AutoCAD 2004
    /// (AC1018).
    pub fn dxf_to_dwg(dxf: &[u8]) -> Result<Vec<u8>, String> {
        convert(dxf, None, None)
    }

    /// Convert DXF bytes into a DWG file of `version`, a code from [`super::VERSIONS`] ("AC1032"),
    /// whatever version the DXF declares.
    pub fn dxf_to_dwg_as(dxf: &[u8], version: &str) -> Result<Vec<u8>, String> {
        let v = parse_version(version).ok_or_else(|| super::unsupported(version))?;
        convert(dxf, Some(v), None)
    }

    /// [`dxf_to_dwg_as`], reattaching `native`'s raw record bytes (by handle, see
    /// [`super::NativePayload`]) onto the matching unknown entities and objects before writing,
    /// so a drawing that read them from a DWG and didn't change them writes them back verbatim
    /// instead of CADCraft's DXF text bridge losing them and the save being rejected.
    pub fn dxf_to_dwg_as_native(dxf: &[u8], version: &str, native: &super::NativePayloads) -> Result<Vec<u8>, String> {
        let v = parse_version(version).ok_or_else(|| super::unsupported(version))?;
        convert(dxf, Some(v), Some(native))
    }

    /// The current dimension and text styles' names from their handles: a DWG stores the
    /// handles, and the reader leaves the names at "Standard", so a drawing reopened from DWG
    /// lost its current dimension style (#1051).
    fn current_style_names(doc: &mut acadrust::CadDocument) {
        let h = doc.header.current_dimstyle_handle;
        if let Some(n) = doc.dim_styles.iter().find(|ds| ds.handle == h && !h.is_null()).map(|ds| ds.name.clone()) {
            doc.header.current_dimstyle_name = n;
        }
        let h = doc.header.current_text_style_handle;
        if let Some(n) = doc.text_styles.iter().find(|ts| ts.handle == h && !h.is_null()).map(|ts| ts.name.clone()) {
            doc.header.current_text_style_name = n;
        }
    }

    /// The current dimension style (`$DIMSTYLE`) by its name: the DXF gives the name, and the
    /// handle read with it needn't be the style's in the document, in which case the DWG writer
    /// fell back to Standard and AutoCAD opened the drawing with Standard current (#1051).
    fn current_dimstyle(doc: &mut acadrust::CadDocument) {
        let name = doc.header.current_dimstyle_name.clone();
        if let Some(h) = doc.dim_styles.iter().find(|ds| ds.name.eq_ignore_ascii_case(&name)).map(|ds| ds.handle) {
            doc.header.current_dimstyle_handle = h;
        }
    }

    /// The current text style (`$TEXTSTYLE`) by its name, the same way as [`current_dimstyle`]:
    /// the handle read with the DXF needn't be the style's in the document, in which case the DWG
    /// writer fell back to Standard and AutoCAD opened the drawing with Standard current (#1650).
    fn current_text_style(doc: &mut acadrust::CadDocument) {
        let name = doc.header.current_text_style_name.clone();
        if let Some(h) = doc.text_styles.iter().find(|ts| ts.name.eq_ignore_ascii_case(&name)).map(|ts| ts.handle) {
            doc.header.current_text_style_handle = h;
        }
    }

    fn convert(dxf: &[u8], version: Option<acadrust::DxfVersion>, native: Option<&super::NativePayloads>) -> Result<Vec<u8>, String> {
        // Reject a pathologically large DXF before handing it to the third-party decoder, which
        // allocates tables and section buffers from the input's declared sizes and cannot be
        // interrupted once it starts (CWE-789). This bounds the large-input variant; the decoder
        // runs inside `catch_unwind` so a decode failure is reported rather than crashing.
        if dxf.len() > Limits::DEFAULT.max_dxf_bytes {
            return Err(format!(
                "DXF: the input is {}, larger than the {} CADCraft converts to DWG",
                mb(dxf.len() as u64),
                mb(Limits::DEFAULT.max_dxf_bytes as u64)
            ));
        }
        let data = dxf.to_vec();
        let mut doc = std::panic::catch_unwind(move || acadrust::DxfReader::from_reader(Cursor::new(data)).and_then(|r| r.read()))
            .map_err(|_| "the DXF→DWG conversion failed".to_string())?
            .map_err(|e| format!("DXF: {e}"))?;
        crate::mleader_style::restore(&mut doc, dxf);
        match version {
            Some(v) => doc.version = v,
            // Without a version asked for, write at least AutoCAD 2004 (AC1018) DWG: R2000 DWG
            // has no true colours, transparency, table styles or gradients. The DXF stays R2000;
            // only the DWG is newer.
            None if doc.version < MIN_DWG_VERSION => doc.version = MIN_DWG_VERSION,
            None => {}
        }
        if let Some(native) = native {
            apply_native(&mut doc, native);
            let locked = version_locked_native(&doc, native);
            if !locked.is_empty() {
                let target = version_code(doc.version).unwrap_or("?");
                return Err(version_locked_native_error(&locked, target));
            }
        }
        other_layout_owners(&mut doc);
        table_style_rows(&mut doc, true);
        dimension_flags(&mut doc);
        // Keep unsupported records: the writer must reject them, never report a lossy save as successful.
        current_dimstyle(&mut doc);
        add_variable_dictionary(&mut doc);
        current_text_style(&mut doc);
        std::panic::catch_unwind(AssertUnwindSafe(|| acadrust::DwgWriter::write_to_vec(&doc)))
            .map_err(|_| "the DWG writer failed on this drawing".to_string())?
            .map_err(|e| format!("DWG write: {e}"))
    }

    /// AutoCAD's entry name for the drawing variables dictionary (the DXF Reference calls it the
    /// ACDBVARIABLEDICTIONARY; dictionary keys are case-insensitive).
    const VARIABLE_DICTIONARY: &str = "AcDbVariableDictionary";

    /// A style or scale name, or `default` when the drawing has none.
    fn name_or_default(name: &str, default: &str) -> String {
        let name = name.trim();
        if name.is_empty() { default.to_string() } else { name.to_string() }
    }

    /// A drawing variable's value as text, or `default` when the header holds a value the
    /// variable doesn't accept (a hostile file can put any integer in it).
    fn variable_value(value: i16, valid: &[i16], default: i16) -> String {
        if valid.contains(&value) { value.to_string() } else { default.to_string() }
    }

    /// Add the drawing variables dictionary AutoCAD always writes into the named object
    /// dictionary, with the variables it keeps there, when the drawing has none (#1813).
    /// Vectric Aspire 10.5 reads a 2004 (AC1018) DWG without it as empty ("No data was imported
    /// from the DXF / DWG file"), though it reads the same drawing as DXF — which has no such
    /// dictionary either, as CADCraft's and ezdxf's writers don't make one. AutoCAD's AC1032 DWGs
    /// read there without it, so newer output is left as it was, and a dictionary the drawing
    /// does have keeps its own entries and values.
    fn add_variable_dictionary(doc: &mut acadrust::CadDocument) {
        use acadrust::objects::{Dictionary, DictionaryVariable, ObjectType};
        if doc.version >= acadrust::DxfVersion::AC1032 {
            return;
        }
        let root_handle = doc.header.named_objects_dict_handle;
        match doc.objects.get(&root_handle) {
            Some(ObjectType::Dictionary(root)) => {
                if root.get(VARIABLE_DICTIONARY).is_some() {
                    return;
                }
            }
            _ => return,
        }
        // The variables AutoCAD writes for a drawing with default styles and a 1:1 annotation
        // scale. DIMASSOC and HIDETEXT keep the drawing's own header values; LAYEREVAL and
        // LAYERNOTIFY have no DXF header variable.
        let variables = [
            ("CMLEADERSTYLE", name_or_default(&doc.header.current_mleader_style_name, "Standard")),
            ("CTABLESTYLE", name_or_default(&doc.header.current_table_style_name, "Standard")),
            ("CANNOSCALE", name_or_default(&doc.header.current_annotation_scale, "1:1")),
            ("DIMASSOC", variable_value(doc.header.dimension_associativity, &[0, 1, 2], 2)),
            ("HIDETEXT", variable_value(doc.header.hide_text, &[0, 1], 1)),
            ("LAYEREVAL", "0".to_string()),
            ("LAYERNOTIFY", "0".to_string()),
        ];
        let dictionary_handle = doc.allocate_handle();
        let mut dictionary = Dictionary::new();
        dictionary.handle = dictionary_handle;
        dictionary.owner = root_handle;
        for (name, value) in variables {
            let handle = doc.allocate_handle();
            let mut variable = DictionaryVariable::new(name, &value);
            variable.handle = handle;
            variable.owner_handle = dictionary_handle;
            dictionary.add_entry(name, handle);
            doc.objects.insert(handle, ObjectType::DictionaryVariable(variable));
        }
        doc.objects.insert(dictionary_handle, ObjectType::Dictionary(dictionary));
        if let Some(ObjectType::Dictionary(root)) = doc.objects.get_mut(&root_handle) {
            root.add_entry(VARIABLE_DICTIONARY, dictionary_handle);
        }
    }

    /// Entities of a layout other than the one in `*Paper_Space` are written owned by their block
    /// (entity mode 0, with its handle). acadrust writes every paper-space entity with mode 1,
    /// "paper space", which AutoCAD reads as the `*Paper_Space` block's: everything drawn on a
    /// second layout landed on the first one, and the second stayed empty (#1057).
    fn other_layout_owners(doc: &mut acadrust::CadDocument) {
        let others: std::collections::HashSet<acadrust::Handle> = doc
            .block_records
            .iter()
            .filter(|br| {
                let n = br.name.to_ascii_uppercase();
                n.len() > 12 && n.starts_with("*PAPER_SPACE") && n[12..].bytes().all(|b| b.is_ascii_digit())
            })
            .map(|br| br.handle)
            .collect();
        if others.is_empty() {
            return;
        }
        for e in doc.entities_mut() {
            let c = e.common_mut();
            if others.contains(&c.owner_handle) {
                c.entity_mode = Some(0);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use acadrust::entities::{EntityCommon, EntityType, ExtendedEntity, ExtendedEntityData, FormatData, LayoutPrintConfigData, UnknownEntity};
        use acadrust::objects::{ClassObject, ClassObjectData, CsacDocumentOptions};

        /// #528/FF1 limitation 2: a document with more unmodelled records carrying preservable
        /// raw bytes than [`super::super::MAX_NATIVE`] has the excess silently dropped instead of
        /// just capped — wired to the same notes mechanism as the DGN line style and skipped-
        /// record notes so the user is told, instead of a save quietly losing bytes past the cap.
        #[test]
        fn native_capture_past_the_cap_is_reported_not_silent() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;
            let extra = 7;
            for _ in 0..(super::super::MAX_NATIVE + extra) {
                let mut u = UnknownEntity::new("ACAD_PROXY_ENTITY");
                u.dwg_type_code = 500;
                u.raw_dwg_data = Some(vec![1, 2, 3, 4]);
                u.dwg_source_version = Some(doc.version);
                doc.add_entity(EntityType::Unknown(u)).expect("add_entity");
            }
            assert_eq!(doc.entities().count(), super::super::MAX_NATIVE + extra, "the fixture doesn't have the entities we just added");

            // capture_native itself still caps at MAX_NATIVE, and now also counts what it left out.
            let (native, truncated) = capture_native(&doc);
            assert_eq!(native.len(), super::super::MAX_NATIVE, "the cap itself must still hold");
            assert_eq!(truncated, extra, "every record past the cap must be counted, not just dropped");

            // The exact composition dwg_to_dxf_noted_native runs: capture_native's truncated
            // count reaches a real, specific user-facing note instead of nothing at all.
            let note = native_truncation_note(truncated).expect("a note must be produced when records are truncated");
            assert!(note.starts_with("DWG:"), "{note}");
            assert!(note.contains(&extra.to_string()) && note.to_ascii_lowercase().contains("left out"), "{note}");
        }

        /// No records truncated ([`capture_native`]'s normal, non-hostile case) must produce no
        /// note at all: a save under the cap is not told it lost anything, because it didn't.
        #[test]
        fn native_truncation_note_is_silent_when_nothing_was_truncated() {
            assert_eq!(native_truncation_note(0), None);
        }

        /// Singular vs plural wording, so the note reads naturally for exactly one record left out.
        #[test]
        fn native_truncation_note_wording_matches_count() {
            let one = native_truncation_note(1).expect("a note");
            assert!(one.contains("1 record ") && !one.contains("1 records"), "{one}");
            let many = native_truncation_note(3).expect("a note");
            assert!(many.contains("3 records "), "{many}");
        }

        /// [`join_or`]'s english-list joining for 0, 1, 2 and 3+ items.
        #[test]
        fn join_or_lists_naturally() {
            assert_eq!(join_or(&[]), "");
            assert_eq!(join_or(&["2018".to_string()]), "2018");
            assert_eq!(join_or(&["2013".to_string(), "2018".to_string()]), "2013 or 2018");
            assert_eq!(join_or(&["2004".to_string(), "2013".to_string(), "2018".to_string()]), "2004, 2013 or 2018");
        }

        /// A DWG version code [`version_label`] doesn't recognise (hostile/future) is shown as
        /// itself rather than panicking or silently vanishing from the message.
        #[test]
        fn version_label_falls_back_to_the_raw_code() {
            assert_eq!(version_label("AC1032"), "2018");
            assert_eq!(version_label("AC9999"), "AC9999");
            assert_eq!(version_label(""), "");
        }

        /// #528/FF1 remainder: a native payload captured at one DWG version but saved at a
        /// different one is correctly left unattached by [`apply_native`] (the record layout
        /// isn't the same across versions) — but until now the only thing the caller ever saw
        /// was `acadrust`'s own "compatible raw DWG data is required" error naming a single
        /// entity, with no indication of how many records this affects or which version would
        /// actually keep them. [`version_locked_native`] finds every such record up front.
        #[test]
        fn version_locked_native_finds_every_mismatched_record_not_just_the_first() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032; // the save target
            let mut native = super::super::NativePayloads::new();
            for i in 0..3u64 {
                let mut u = UnknownEntity::new("ACAD_PROXY_ENTITY");
                u.dwg_type_code = 500;
                u.common.handle = acadrust::Handle::new(100 + i);
                doc.add_entity(EntityType::Unknown(u)).expect("add_entity");
                // Captured at AC1024 (2010), not the AC1032 (2018) target: apply_native must
                // leave these unattached (raw_dwg_data stays None).
                native.insert(100 + i, super::super::NativePayload { type_code: 500, handle_bits: 0, version: "AC1024".into(), data: vec![1] });
            }
            // A fourth record, captured at the matching version, must NOT be reported.
            let mut matching = UnknownEntity::new("ACAD_PROXY_ENTITY");
            matching.dwg_type_code = 500;
            matching.common.handle = acadrust::Handle::new(200);
            doc.add_entity(EntityType::Unknown(matching)).expect("add_entity");
            native.insert(200, super::super::NativePayload { type_code: 500, handle_bits: 0, version: "AC1032".into(), data: vec![2] });

            apply_native(&mut doc, &native);
            let locked = version_locked_native(&doc, &native);
            assert_eq!(locked.len(), 3, "exactly the 3 mismatched records, not the matching 4th: {locked:?}");
            assert!(locked.iter().all(|v| v == "AC1024"), "{locked:?}");

            let err = version_locked_native_error(&locked, "AC1032");
            assert!(err.starts_with("DWG:"), "{err}");
            assert!(err.contains('3'), "{err}");
            assert!(err.contains("2010"), "names the version that would keep them: {err}");
            assert!(err.contains("2018"), "names the version that was asked for: {err}");
        }

        /// A stray native entry (corrupt/forged handle, or an empty/garbage version string) must
        /// never panic [`version_locked_native`] — it only ever reads, never indexes, and a
        /// version string [`version_label`] doesn't recognise still produces a message, just
        /// with the raw code instead of a year (#528/FF1).
        #[test]
        fn version_locked_native_hostile_input_does_not_panic() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;
            let mut u = UnknownEntity::new("ACAD_PROXY_ENTITY");
            u.common.handle = acadrust::Handle::new(1);
            doc.add_entity(EntityType::Unknown(u)).expect("add_entity");
            let mut native = super::super::NativePayloads::new();
            // Garbage version string, a handle the document doesn't have, and an empty version.
            native.insert(1, super::super::NativePayload { type_code: -1, handle_bits: i64::MAX, version: "not a version".into(), data: vec![] });
            native.insert(0xDEAD_BEEF, super::super::NativePayload { type_code: 0, handle_bits: 0, version: String::new(), data: vec![] });

            let locked = version_locked_native(&doc, &native);
            assert_eq!(locked, vec!["not a version".to_string()], "only the real, unmatched handle is reported");
            let err = version_locked_native_error(&locked, "AC1032");
            assert!(err.contains("not a version"), "{err}");
        }

        /// #528/FF1 remainder: `doc.entities()` and `doc.objects` are two separate collections,
        /// but DWG handles are one namespace across both — a well-formed file never reuses one,
        /// but a hostile or corrupted file can. Before this fix, [`capture_native`] keyed its one
        /// flat map purely by that numeric handle: an `Unknown` entity and a `CsacDocumentOptions`
        /// object colliding on the same handle would have the second silently clobber the
        /// first's map entry, and [`apply_native`] would then reattach *that* payload's bytes
        /// under *both* records' identity on the next save — not a loss but active corruption.
        /// Every colliding record's payload must now be dropped instead (and counted, same as
        /// the [`super::MAX_NATIVE`] cap), never mixed.
        #[test]
        fn capture_native_drops_colliding_handles_instead_of_mixing_record_types() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;

            // An `Unknown` entity and a `CsacDocumentOptions` object sharing the same handle:
            // only possible in a hostile/corrupted file, but never a panic and never a mix-up.
            let mut u = UnknownEntity::new("ACAD_PROXY_ENTITY");
            u.common.handle = acadrust::Handle::new(5);
            u.dwg_type_code = 500;
            u.dwg_handle_bits = 7;
            u.raw_dwg_data = Some(vec![0xAA, 0xBB]);
            u.dwg_source_version = Some(doc.version);
            doc.add_entity(EntityType::Unknown(u)).expect("add_entity");

            let mut c = ClassObject::new(ClassObjectData::CsacDocumentOptions(CsacDocumentOptions {
                raw_dwg_data: Some(vec![0xCC, 0xDD, 0xEE]),
                raw_dwg_handle_bits: 3,
                raw_dwg_version: Some(doc.version),
                ..CsacDocumentOptions::default()
            }));
            c.handle = acadrust::Handle::new(5);
            doc.objects.insert(c.handle, acadrust::objects::ObjectType::ClassObject(c));

            // An unrelated, non-colliding record at a different handle must be unaffected.
            let mut other = UnknownEntity::new("ACAD_PROXY_ENTITY");
            other.common.handle = acadrust::Handle::new(6);
            other.dwg_type_code = 500;
            other.raw_dwg_data = Some(vec![1, 2, 3]);
            other.dwg_source_version = Some(doc.version);
            doc.add_entity(EntityType::Unknown(other)).expect("add_entity");

            let (native, truncated) = capture_native(&doc);
            assert!(!native.contains_key(&5), "a colliding handle must capture neither record's bytes: {native:?}");
            assert_eq!(native.get(&6).map(|p| p.data.clone()), Some(vec![1, 2, 3]), "the non-colliding record must still be captured");
            assert_eq!(truncated, 2, "both colliding records are counted as left out, not silently merged: {truncated}");
        }

        /// The same collision as
        /// [`capture_native_drops_colliding_handles_instead_of_mixing_record_types`], carried
        /// through [`apply_native`] on a fresh document: because [`capture_native`] now drops
        /// both colliding payloads up front, [`apply_native`] has nothing to (mis)attach for that
        /// handle, so neither record on the target ends up with the other's raw DWG bytes.
        #[test]
        fn capture_native_collision_never_misattaches_through_apply_native() {
            let mut source = acadrust::CadDocument::new();
            source.version = acadrust::DxfVersion::AC1032;
            let mut u = UnknownEntity::new("ACAD_PROXY_ENTITY");
            u.common.handle = acadrust::Handle::new(5);
            u.dwg_type_code = 500;
            u.raw_dwg_data = Some(vec![0xAA, 0xBB]);
            u.dwg_source_version = Some(source.version);
            source.add_entity(EntityType::Unknown(u)).expect("add_entity");
            let mut c = ClassObject::new(ClassObjectData::CsacDocumentOptions(CsacDocumentOptions {
                raw_dwg_data: Some(vec![0xCC, 0xDD, 0xEE]),
                raw_dwg_version: Some(source.version),
                ..CsacDocumentOptions::default()
            }));
            c.handle = acadrust::Handle::new(5);
            source.objects.insert(c.handle, acadrust::objects::ObjectType::ClassObject(c));
            let (native, truncated) = capture_native(&source);
            assert_eq!(truncated, 2);

            // A fresh target document with the same two colliding records, but no raw bytes of
            // its own (standing in for the DXF text bridge, which can't carry binary data at all).
            let mut target = acadrust::CadDocument::new();
            target.version = acadrust::DxfVersion::AC1032;
            let mut u2 = UnknownEntity::new("ACAD_PROXY_ENTITY");
            u2.common.handle = acadrust::Handle::new(5);
            target.add_entity(EntityType::Unknown(u2)).expect("add_entity");
            let mut c2 = ClassObject::new(ClassObjectData::CsacDocumentOptions(CsacDocumentOptions::default()));
            c2.handle = acadrust::Handle::new(5);
            target.objects.insert(c2.handle, acadrust::objects::ObjectType::ClassObject(c2));

            apply_native(&mut target, &native);
            for e in target.entities() {
                if let EntityType::Unknown(u) = e {
                    assert!(u.raw_dwg_data.is_none(), "the entity must not receive the object's bytes under its own identity");
                }
            }
            for o in target.objects.values() {
                if let acadrust::objects::ObjectType::ClassObject(c) = o
                    && let ClassObjectData::CsacDocumentOptions(d) = &c.data
                {
                    assert!(d.raw_dwg_data.is_none(), "the object must not receive the entity's bytes under its own identity");
                }
            }
        }

        /// A minimal `ExtendedEntity` wrapping `data`, with `handle` set so it lands in the
        /// document at a known handle instead of an auto-allocated one.
        fn extended_entity(handle: u64, data: ExtendedEntityData) -> EntityType {
            let mut common = EntityCommon::new();
            common.handle = acadrust::Handle::new(handle);
            EntityType::Extended(Box::new(ExtendedEntity { common, data }))
        }

        /// #528/FF1 remainder: `LAYOUTPRINTCONFIG` and `Format` (`mcsDbObjectFormat`) objects
        /// aren't `EntityType::Unknown` — `acadrust` models them — but its own DXF writer only
        /// emits a `flag` byte for the first and nothing at all for the second (see
        /// `capture_native`'s doc comment), so every DWG→DXF→DWG round trip through CADCraft's
        /// bridge silently emptied out their real content until now, with no note and no error.
        /// [`capture_native`] must capture both the same way it already does `Unknown`.
        #[test]
        fn extended_entity_native_bytes_are_captured_not_dropped() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;
            let layout = LayoutPrintConfigData {
                flag: 3,
                raw_dwg_data: Some(vec![9, 8, 7, 6, 5]),
                raw_dwg_handle_bits: 11,
                raw_dwg_version: Some(doc.version),
                ..LayoutPrintConfigData::default()
            };
            let format =
                FormatData { raw_dwg_data: Some(vec![1, 2, 3]), raw_dwg_handle_bits: 0, raw_dwg_version: Some(doc.version), raw_dxf_codes: None };
            doc.add_entity(extended_entity(10, ExtendedEntityData::LayoutPrintConfig(layout))).expect("add_entity");
            doc.add_entity(extended_entity(11, ExtendedEntityData::Format(format))).expect("add_entity");
            // A third Extended variant with no preservable bytes (e.g. a camera) must not be
            // captured at all — only the two that actually carry `raw_dwg_data`.
            doc.add_entity(extended_entity(12, ExtendedEntityData::Camera { view_handle: acadrust::Handle::NULL })).expect("add_entity");

            let (native, truncated) = capture_native(&doc);
            assert_eq!(truncated, 0);
            assert_eq!(native.len(), 2, "exactly LayoutPrintConfig and Format, not the Camera: {native:?}");
            assert_eq!(native.get(&10).map(|p| p.data.clone()), Some(vec![9, 8, 7, 6, 5]));
            assert_eq!(native.get(&11).map(|p| p.data.clone()), Some(vec![1, 2, 3]));
        }

        /// Byte round-trip proof: bytes [`capture_native`] captured from a "source" document
        /// reattach, unchanged, onto a "target" document whose matching entities have lost them
        /// (standing in for the DXF text bridge, which can't carry binary data at all) —
        /// [`apply_native`] must restore `LayoutPrintConfig`/`Format` the same way it already
        /// does `Unknown` (#528/FF1).
        #[test]
        fn extended_entity_native_bytes_round_trip_through_apply() {
            let mut source = acadrust::CadDocument::new();
            source.version = acadrust::DxfVersion::AC1032;
            let layout = LayoutPrintConfigData {
                flag: 3,
                raw_dwg_data: Some(vec![9, 8, 7, 6, 5]),
                raw_dwg_handle_bits: 11,
                raw_dwg_version: Some(source.version),
                ..LayoutPrintConfigData::default()
            };
            let format =
                FormatData { raw_dwg_data: Some(vec![1, 2, 3]), raw_dwg_handle_bits: 0, raw_dwg_version: Some(source.version), raw_dxf_codes: None };
            source.add_entity(extended_entity(10, ExtendedEntityData::LayoutPrintConfig(layout))).expect("add_entity");
            source.add_entity(extended_entity(11, ExtendedEntityData::Format(format))).expect("add_entity");
            let (native, truncated) = capture_native(&source);
            assert_eq!(truncated, 0);

            // Same handles, same version, but the raw bytes are gone — exactly what the DXF
            // text bridge leaves behind (just `flag`/nothing) after a round trip.
            let mut target = acadrust::CadDocument::new();
            target.version = acadrust::DxfVersion::AC1032;
            target
                .add_entity(extended_entity(
                    10,
                    ExtendedEntityData::LayoutPrintConfig(LayoutPrintConfigData { flag: 3, ..LayoutPrintConfigData::default() }),
                ))
                .expect("add_entity");
            target.add_entity(extended_entity(11, ExtendedEntityData::Format(FormatData::default()))).expect("add_entity");

            apply_native(&mut target, &native);
            assert!(version_locked_native(&target, &native).is_empty(), "both must now be attached, not locked out");

            let mut found = (false, false);
            for e in target.entities() {
                if let EntityType::Extended(ext) = e {
                    match &ext.data {
                        ExtendedEntityData::LayoutPrintConfig(d) => {
                            assert_eq!(d.raw_dwg_data, Some(vec![9, 8, 7, 6, 5]), "LayoutPrintConfig bytes must round-trip exactly");
                            found.0 = true;
                        }
                        ExtendedEntityData::Format(d) => {
                            assert_eq!(d.raw_dwg_data, Some(vec![1, 2, 3]), "Format bytes must round-trip exactly");
                            found.1 = true;
                        }
                        _ => {}
                    }
                }
            }
            assert_eq!(found, (true, true), "both entities must have been visited and checked");
        }

        /// The same version-lock diagnostic [`version_locked_native`] already gives `Unknown`
        /// records must also cover `LayoutPrintConfig`/`Format`: a payload captured at one DWG
        /// version and saved at another is correctly left unattached by [`apply_native`] (the
        /// record layout isn't the same across versions), and the caller must be told, not left
        /// to find an empty `LAYOUTPRINTCONFIG`/`Format` with no idea why (#528/FF1).
        #[test]
        fn extended_entity_version_mismatch_is_locked_not_silently_lost() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032; // the save target
            doc.add_entity(extended_entity(20, ExtendedEntityData::LayoutPrintConfig(LayoutPrintConfigData::default()))).expect("add_entity");
            doc.add_entity(extended_entity(21, ExtendedEntityData::Format(FormatData::default()))).expect("add_entity");
            let mut native = super::super::NativePayloads::new();
            // Captured at AC1024 (2010), not the AC1032 (2018) target.
            native.insert(20, super::super::NativePayload { type_code: 0, handle_bits: 0, version: "AC1024".into(), data: vec![1, 2] });
            native.insert(21, super::super::NativePayload { type_code: 0, handle_bits: 0, version: "AC1024".into(), data: vec![3, 4] });

            apply_native(&mut doc, &native);
            let locked = version_locked_native(&doc, &native);
            assert_eq!(locked.len(), 2, "both records must be reported, not silently empty: {locked:?}");
            assert!(locked.iter().all(|v| v == "AC1024"), "{locked:?}");

            let err = version_locked_native_error(&locked, "AC1032");
            assert!(err.starts_with("DWG:"), "{err}");
            assert!(err.contains('2'), "{err}");
            assert!(err.contains("2010") && err.contains("2018"), "{err}");
        }

        /// Corrupted/hostile native payloads (garbage bytes, a nonsensical handle-bit count, a
        /// forged handle no entity has) for `LayoutPrintConfig`/`Format` must never panic
        /// [`capture_native`], [`apply_native`] or [`version_locked_native`] — only ever `Err`
        /// or a clean (no-op) result, the same guarantee `Unknown` already has (#528/FF1).
        #[test]
        fn extended_entity_hostile_native_payload_does_not_panic() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;
            let hostile = LayoutPrintConfigData {
                flag: i16::MIN,
                raw_dwg_data: Some(vec![0xFF; 3]),
                raw_dwg_handle_bits: i64::MAX,
                raw_dwg_version: Some(doc.version),
                ..LayoutPrintConfigData::default()
            };
            doc.add_entity(extended_entity(30, ExtendedEntityData::LayoutPrintConfig(hostile))).expect("add_entity");
            let (native, _truncated) = capture_native(&doc);

            let mut target = acadrust::CadDocument::new();
            target.version = acadrust::DxfVersion::AC1032;
            target.add_entity(extended_entity(30, ExtendedEntityData::LayoutPrintConfig(LayoutPrintConfigData::default()))).expect("add_entity");
            // A stray entry for a handle the document doesn't have at all, and an empty payload.
            let mut native = native;
            native.insert(0xDEAD_BEEF, super::super::NativePayload { type_code: -1, handle_bits: i64::MIN, version: String::new(), data: vec![] });

            apply_native(&mut target, &native);
            let _ = version_locked_native(&target, &native);
            let _ = version_locked_native_error(&["garbage version".to_string()], "AC1032");
        }

        /// The [`super::super::MAX_NATIVE`] cap and its truncation count are shared across
        /// `Unknown` and the new `LayoutPrintConfig`/`Format` records, not a separate budget per
        /// kind — otherwise a file with many of one kind and few of the other could both stay
        /// under the documented cap yet still copy more than it into memory (#528/FF1).
        #[test]
        fn extended_entity_native_bytes_share_the_same_cap_as_unknown() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;
            for i in 0..(super::super::MAX_NATIVE as u64) {
                let mut u = UnknownEntity::new("ACAD_PROXY_ENTITY");
                u.common.handle = acadrust::Handle::new(1000 + i);
                u.dwg_type_code = 500;
                u.raw_dwg_data = Some(vec![1]);
                u.dwg_source_version = Some(doc.version);
                doc.add_entity(EntityType::Unknown(u)).expect("add_entity");
            }
            let layout =
                LayoutPrintConfigData { raw_dwg_data: Some(vec![9]), raw_dwg_version: Some(doc.version), ..LayoutPrintConfigData::default() };
            doc.add_entity(extended_entity(1, ExtendedEntityData::LayoutPrintConfig(layout))).expect("add_entity");

            let (native, truncated) = capture_native(&doc);
            assert_eq!(native.len(), super::super::MAX_NATIVE, "the shared cap must still hold");
            assert_eq!(truncated, 1, "the LayoutPrintConfig past the cap must be counted, not silently dropped");
        }

        /// A `CsacDocumentOptions` object with `raw_dwg_data` set.
        fn csac_object(handle: u64, raw_dwg_data: Option<Vec<u8>>, raw_dwg_version: Option<acadrust::DxfVersion>) -> ClassObject {
            let mut object = ClassObject::new(ClassObjectData::CsacDocumentOptions(CsacDocumentOptions {
                class_version: 1,
                raw_dwg_data,
                raw_dwg_handle_bits: 7,
                raw_dwg_version,
            }));
            object.handle = acadrust::Handle::new(handle);
            object
        }

        /// #528/FF1 remainder: `CSACDOCUMENTOPTIONS` (`ObjectType::ClassObject(ClassObjectData::
        /// CsacDocumentOptions)`) is the same kind of still-unmodelled case `LayoutPrintConfig`/
        /// `Format` were before this fix — `acadrust` models it as a real class-registered object,
        /// but its own DXF writer emits only its fixed-field header with no class name and no
        /// fields at all (`write_class_object_header(object, "")`), so every DWG→DXF→DWG round
        /// trip through CADCraft's bridge silently emptied its real content, same as the other
        /// two. [`capture_native`] must capture it the same way.
        #[test]
        fn class_object_csac_document_options_native_bytes_are_captured_not_dropped() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;
            let object = csac_object(40, Some(vec![0xAB, 0xCD, 0xEF]), Some(doc.version));
            doc.objects.insert(object.handle, acadrust::objects::ObjectType::ClassObject(object));
            // A CsacDocumentOptions with no raw bytes at all must not be captured.
            let empty = csac_object(41, None, None);
            doc.objects.insert(empty.handle, acadrust::objects::ObjectType::ClassObject(empty));

            let (native, truncated) = capture_native(&doc);
            assert_eq!(truncated, 0);
            assert_eq!(native.len(), 1, "exactly the one CsacDocumentOptions with real bytes: {native:?}");
            assert_eq!(native.get(&40).map(|p| p.data.clone()), Some(vec![0xAB, 0xCD, 0xEF]));
        }

        /// Byte round-trip proof for `CsacDocumentOptions`, mirroring
        /// `extended_entity_native_bytes_round_trip_through_apply`: bytes [`capture_native`]
        /// captured from a "source" document reattach, unchanged, onto a "target" document
        /// whose matching object has lost them (standing in for the DXF text bridge) — proving
        /// the previously-lost content now survives a save/reopen cycle (#528/FF1).
        #[test]
        fn class_object_csac_document_options_native_bytes_round_trip_through_apply() {
            let mut source = acadrust::CadDocument::new();
            source.version = acadrust::DxfVersion::AC1032;
            let object = csac_object(40, Some(vec![0xAB, 0xCD, 0xEF]), Some(source.version));
            source.objects.insert(object.handle, acadrust::objects::ObjectType::ClassObject(object));
            let (native, truncated) = capture_native(&source);
            assert_eq!(truncated, 0);

            // Same handle, same version, but the raw bytes are gone — exactly what the DXF
            // text bridge leaves behind (nothing at all) after a round trip.
            let mut target = acadrust::CadDocument::new();
            target.version = acadrust::DxfVersion::AC1032;
            let emptied = csac_object(40, None, None);
            target.objects.insert(emptied.handle, acadrust::objects::ObjectType::ClassObject(emptied));

            apply_native(&mut target, &native);
            assert!(version_locked_native(&target, &native).is_empty(), "must now be attached, not locked out");

            let mut found = false;
            for o in target.objects.values() {
                if let acadrust::objects::ObjectType::ClassObject(c) = o
                    && let ClassObjectData::CsacDocumentOptions(d) = &c.data
                {
                    assert_eq!(d.raw_dwg_data, Some(vec![0xAB, 0xCD, 0xEF]), "CsacDocumentOptions bytes must round-trip exactly");
                    found = true;
                }
            }
            assert!(found, "the object must have been visited and checked");
        }

        /// The same version-lock diagnostic `LayoutPrintConfig`/`Format`/`Unknown` already get
        /// must also cover `CsacDocumentOptions`: a payload captured at one DWG version and
        /// saved at another is correctly left unattached by [`apply_native`], and the caller
        /// must be told, not left to find an empty `CSACDOCUMENTOPTIONS` with no idea why
        /// (#528/FF1).
        #[test]
        fn class_object_csac_document_options_version_mismatch_is_locked_not_silently_lost() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032; // the save target
            let object = csac_object(50, None, None);
            doc.objects.insert(object.handle, acadrust::objects::ObjectType::ClassObject(object));
            let mut native = super::super::NativePayloads::new();
            // Captured at AC1024 (2010), not the AC1032 (2018) target.
            native.insert(50, super::super::NativePayload { type_code: 0, handle_bits: 0, version: "AC1024".into(), data: vec![1, 2] });

            apply_native(&mut doc, &native);
            let locked = version_locked_native(&doc, &native);
            assert_eq!(locked, vec!["AC1024".to_string()], "the mismatched record must be reported, not silently empty: {locked:?}");

            let err = version_locked_native_error(&locked, "AC1032");
            assert!(err.starts_with("DWG:"), "{err}");
            assert!(err.contains("2010") && err.contains("2018"), "{err}");
        }

        /// Corrupted/hostile native payloads for `CsacDocumentOptions` must never panic
        /// [`capture_native`], [`apply_native`] or [`version_locked_native`] — only ever a clean
        /// (no-op) result, the same guarantee `Unknown`/`LayoutPrintConfig`/`Format` already
        /// have (#528/FF1).
        #[test]
        fn class_object_csac_document_options_hostile_native_payload_does_not_panic() {
            let mut doc = acadrust::CadDocument::new();
            doc.version = acadrust::DxfVersion::AC1032;
            let hostile = csac_object(60, Some(vec![0xFF; 3]), Some(doc.version));
            doc.objects.insert(hostile.handle, acadrust::objects::ObjectType::ClassObject(hostile));
            let (native, _truncated) = capture_native(&doc);

            let mut target = acadrust::CadDocument::new();
            target.version = acadrust::DxfVersion::AC1032;
            let emptied = csac_object(60, None, None);
            target.objects.insert(emptied.handle, acadrust::objects::ObjectType::ClassObject(emptied));
            // A stray entry for a handle the document doesn't have at all, and an empty payload.
            let mut native = native;
            native.insert(0xDEAD_BEEF, super::super::NativePayload { type_code: -1, handle_bits: i64::MIN, version: String::new(), data: vec![] });

            apply_native(&mut target, &native);
            let _ = version_locked_native(&target, &native);
        }

        /// Regression coverage for [`table_cell_content_overrides_to_style`] (customer file
        /// `HK-272-(A3-S2).dwg`): a cell with only a content-level R2010+ text-height override,
        /// and no legacy cell-style override of its own, must survive the DWG→DXF bridge by
        /// being promoted onto `TableCell::style` — otherwise acadrust 0.6.6's DXF writer drops
        /// it and the cell silently falls back to the table style's own (possibly tiny, e.g. the
        /// built-in `0.18` "Standard" default) height.
        mod table_cell_content_height {
            use super::*;
            use acadrust::entities::table::{CellStyle, CellStylePropertyFlags, Table};
            use acadrust::types::Vector3;

            fn set_content_text_height(table: &mut Table, height: f64) {
                use acadrust::entities::table::CellContent;
                let cell = &mut table.rows[0].cells[0];
                if cell.contents.is_empty() {
                    cell.contents.push(CellContent::new());
                }
                let content = &mut cell.contents[0];
                content.text_height = height;
                content.format_property_flags = CellStylePropertyFlags::TEXT_HEIGHT.bits() as i32;
            }

            #[test]
            fn content_level_text_height_is_promoted_onto_cell_style() {
                let mut doc = acadrust::CadDocument::new();
                doc.version = acadrust::DxfVersion::AC1024; // R2010+: content overrides exist
                let mut table = Table::new(Vector3::new(0.0, 0.0, 0.0), 1, 1);
                set_content_text_height(&mut table, 173.0);
                assert!(table.rows[0].cells[0].style.is_none(), "test setup: no legacy override yet");
                doc.add_entity(EntityType::Table(Box::new(table))).expect("add table entity");

                table_cell_content_overrides_to_style(&mut doc);

                let EntityType::Table(t) = doc.entities_mut().next().expect("table entity") else {
                    panic!("expected a Table entity");
                };
                let style = t.rows[0].cells[0].style.as_ref().expect("content height must be promoted to a cell style");
                assert_eq!(style.text_height, 173.0);
                // The DXF writer (`write_table_cell`) emits group 140 purely from
                // `style.override_flags`'s bit 0x20, independent of `legacy_override_bits` —
                // that's the exact bit this fix must set for the height to survive the bridge.
                assert_eq!(style.override_flags & 0x20, 0x20);
            }

            /// A cell that already has its own legacy style override must be left alone, even
            /// if its content also carries a (possibly different) height — the legacy override
            /// is what real AutoCAD-authored files actually render, and promoting the content
            /// value over it would silently change the resolved height instead of fixing a
            /// missing one.
            #[test]
            fn existing_legacy_cell_style_override_is_not_overwritten() {
                let mut doc = acadrust::CadDocument::new();
                doc.version = acadrust::DxfVersion::AC1024;
                let mut table = Table::new(Vector3::new(0.0, 0.0, 0.0), 1, 1);
                set_content_text_height(&mut table, 999.0);
                let mut style = CellStyle::new();
                style.text_height = 42.0;
                style.property_flags = CellStylePropertyFlags::TEXT_HEIGHT;
                table.rows[0].cells[0].style = Some(style);
                doc.add_entity(EntityType::Table(Box::new(table))).expect("add table entity");

                table_cell_content_overrides_to_style(&mut doc);

                let EntityType::Table(t) = doc.entities_mut().next().expect("table entity") else {
                    panic!("expected a Table entity");
                };
                assert_eq!(t.rows[0].cells[0].style.as_ref().expect("style untouched").text_height, 42.0);
            }

            /// A content height of `0.0`, negative, `NaN` or infinite must never be promoted —
            /// only a genuinely finite, positive height is ever a believable real override
            /// (hostile/corrupt DWG data must never panic nor silently create a nonsensical
            /// cell style).
            #[test]
            fn non_finite_or_non_positive_content_height_is_never_promoted() {
                for height in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                    let mut doc = acadrust::CadDocument::new();
                    doc.version = acadrust::DxfVersion::AC1024;
                    let mut table = Table::new(Vector3::new(0.0, 0.0, 0.0), 1, 1);
                    set_content_text_height(&mut table, height);
                    doc.add_entity(EntityType::Table(Box::new(table))).expect("add table entity");

                    table_cell_content_overrides_to_style(&mut doc);

                    let EntityType::Table(t) = doc.entities_mut().next().expect("table entity") else {
                        panic!("expected a Table entity");
                    };
                    assert!(t.rows[0].cells[0].style.is_none(), "height {height} must not be promoted");
                }
            }

            /// Pre-R2010 (AC1021 and earlier) DWGs have no content-level cell overrides at all
            /// in real AutoCAD; the promotion must be skipped entirely on those versions rather
            /// than acting on whatever default `CellContent::new()` happens to carry.
            #[test]
            fn pre_r2010_versions_are_left_alone() {
                let mut doc = acadrust::CadDocument::new();
                doc.version = acadrust::DxfVersion::AC1018; // 2004, below the AC1021 threshold
                let mut table = Table::new(Vector3::new(0.0, 0.0, 0.0), 1, 1);
                set_content_text_height(&mut table, 173.0);
                doc.add_entity(EntityType::Table(Box::new(table))).expect("add table entity");

                table_cell_content_overrides_to_style(&mut doc);

                let EntityType::Table(t) = doc.entities_mut().next().expect("table entity") else {
                    panic!("expected a Table entity");
                };
                assert!(t.rows[0].cells[0].style.is_none(), "pre-R2010 versions must not be touched");
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{dwg_to_dxf, dwg_to_dxf_noted, dwg_to_dxf_noted_native, dwg_to_dxf_with, dxf_to_dwg, dxf_to_dwg_as, dxf_to_dwg_as_native};

/// The error for a DWG version CADCraft can't write.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn unsupported(version: &str) -> String {
    let list: Vec<&str> = VERSIONS.iter().map(|(_, year)| *year).collect();
    format!("DWG version `{version}` can't be written (CADCraft writes {})", list.join(", "))
}

#[cfg(target_arch = "wasm32")]
pub fn dwg_to_dxf(_bytes: &[u8]) -> Result<Vec<u8>, String> {
    Err("DWG files can't be opened in the web build yet; save as DXF".into())
}
#[cfg(target_arch = "wasm32")]
pub fn dwg_to_dxf_noted(_bytes: &[u8], _limits: Limits) -> Result<(Vec<u8>, Vec<String>), String> {
    Err("DWG files can't be opened in the web build yet; save as DXF".into())
}
#[cfg(target_arch = "wasm32")]
pub fn dwg_to_dxf_noted_native(_bytes: &[u8], _limits: Limits) -> Result<(Vec<u8>, Vec<String>, NativePayloads), String> {
    Err("DWG files can't be opened in the web build yet; save as DXF".into())
}
#[cfg(target_arch = "wasm32")]
pub fn dwg_to_dxf_with(_bytes: &[u8], _limits: Limits) -> Result<Vec<u8>, String> {
    Err("DWG files can't be opened in the web build yet; save as DXF".into())
}
#[cfg(target_arch = "wasm32")]
pub fn dxf_to_dwg(_dxf: &[u8]) -> Result<Vec<u8>, String> {
    Err("DWG files can't be written in the web build yet; save as DXF".into())
}
#[cfg(target_arch = "wasm32")]
pub fn dxf_to_dwg_as(_dxf: &[u8], _version: &str) -> Result<Vec<u8>, String> {
    Err("DWG files can't be written in the web build yet; save as DXF".into())
}
#[cfg(target_arch = "wasm32")]
pub fn dxf_to_dwg_as_native(_dxf: &[u8], _version: &str, _native: &NativePayloads) -> Result<Vec<u8>, String> {
    Err("DWG files can't be written in the web build yet; save as DXF".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_magic() {
        assert!(is_dwg(b"AC1032\0\0\0\0"));
        assert!(!is_dwg(b"  0\r\nSECTION"));
        assert_eq!(version(b"AC1018xxxx").as_deref(), Some("AC1018"));
    }

    /// A DXF with ROMANS as `$TEXTSTYLE` gives a DWG whose current text style is ROMANS, not
    /// Standard: the DXF names the style, and the handle read with it was Standard's (#1650).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn current_text_style_reaches_the_dwg() {
        let header = "  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1032\n  9\n$TEXTSTYLE\n  7\nROMANS\n  0\nENDSEC\n";
        let style = "  0\nSTYLE\n  5\n1F0\n100\nAcDbSymbolTableRecord\n100\nAcDbTextStyleTableRecord\n  2\nROMANS\n 70\n0\n";
        let style = format!("{style} 40\n0\n 41\n1\n 50\n0\n 71\n0\n 42\n2.5\n  3\nromans.shx\n  4\n\n");
        let dxf = format!("{header}  0\nSECTION\n  2\nTABLES\n  0\nTABLE\n  2\nSTYLE\n 70\n1\n{style}  0\nENDTAB\n  0\nENDSEC\n  0\nEOF\n");
        let dwg = dxf_to_dwg(dxf.as_bytes()).unwrap();
        let doc = acadrust::DwgReader::from_stream(std::io::Cursor::new(&dwg)).read().unwrap();
        let romans = doc.text_styles.iter().find(|ts| ts.name == "ROMANS").map(|ts| ts.handle);
        assert!(romans.is_some(), "ROMANS is missing from the DWG");
        assert_eq!(Some(doc.header.current_text_style_handle), romans);
    }

    #[test]
    fn garbage_is_an_error_not_a_crash() {
        assert!(dwg_to_dxf(b"AC1032 this is not a dwg file at all").is_err());
        assert!(dwg_to_dxf(b"").is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn dxf_to_dwg_rejects_garbage_without_crashing() {
        // The DXF→DWG path runs the third-party reader inside catch_unwind and reports failures
        // rather than crashing (and rejects oversized input before decoding).
        assert!(dxf_to_dwg(b"not a dxf file").is_err());
        assert!(dxf_to_dwg(b"").is_err());
    }

    /// A corrupted or hostile native payload (garbage data, a nonsensical handle-bit count, a
    /// made-up type code) handed to [`dxf_to_dwg_as_native`] for reattachment must only ever
    /// surface as an `Err` (or a clean write), never as a panic escaping the DWG writer (#528/FF1).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn malformed_native_payload_does_not_panic() {
        let dxf = b"  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1032\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n  0\nACAD_PROXY_ENTITY\n  5\n2\n  8\n0\n  0\nENDSEC\n  0\nEOF\n";
        let mut native = NativePayloads::new();
        native.insert(2, NativePayload { type_code: -1, handle_bits: i64::MAX, version: "AC1032".into(), data: vec![0xFF, 0x00, 0x7F, 0x80] });
        // Whether this ends up as a clean error or a successful write is secondary; the point
        // is that reaching this line at all (instead of the test harness reporting a panic)
        // proves the malformed payload didn't escape as an unwind.
        let _ = dxf_to_dwg_as_native(dxf, "AC1032", &native);

        // Truncated to nothing at all is just as hostile.
        native.insert(2, NativePayload { type_code: 0, handle_bits: 0, version: "AC1032".into(), data: vec![] });
        let _ = dxf_to_dwg_as_native(dxf, "AC1032", &native);
    }

    /// A [`NativePayloads`] map can carry entries for handles the document being written has no
    /// entity or object for at all — a corrupt/forged handle reference, or leftovers from a
    /// different capture entirely. [`apply_native`] only ever looks a handle up while walking
    /// the document's own entities and objects, so a stray entry with no matching record is
    /// inert: never mis-attached to the wrong record, never a panic (#528/FF1).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_payloads_with_handles_the_document_does_not_have_are_ignored_not_panicking() {
        // A genuine `Unknown` entity needs its own CLASSES entry (a bare `ACAD_PROXY_ENTITY`
        // with no class record reads back as acadrust's own built-in proxy type instead, which
        // can be written with no raw data at all — not what this hostile-handle case needs).
        let dxf = b"  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1032\n  0\nENDSEC\n  0\nSECTION\n  2\nCLASSES\n  0\nCLASS\n  1\nACME_WIDGET\n  2\nAcmeWidget\n  3\nAcmeApp\n 90\n1025\n280\n0\n281\n1\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n  0\nACME_WIDGET\n  5\n2\n  8\n0\n100\nAcDbEntity\n100\nAcmeWidget\n  0\nENDSEC\n  0\nEOF\n";
        let mut native = NativePayloads::new();
        // Neither of these handles exists in the document at all (the one real entity is 2).
        native.insert(0xDEAD_BEEF, NativePayload { type_code: 1, handle_bits: 0, version: "AC1032".into(), data: vec![1, 2, 3] });
        native.insert(u64::MAX, NativePayload { type_code: -1, handle_bits: i64::MAX, version: String::new(), data: vec![] });
        // Must not panic, and since handle 2's entity still has no raw data attached (no entry
        // for it), the writer's own validation is expected to reject the write, not accept one
        // quietly missing the bytes.
        let error = dxf_to_dwg_as_native(dxf, "AC1032", &native).expect_err("no attachable payload exists for the real entity");
        assert!(error.contains("compatible raw DWG data is required"), "{error}");

        // Adding a real match (handle 2) alongside the stray entries must still work normally:
        // the garbage entries stay harmless rather than confusing which record gets which bytes.
        native.insert(2, NativePayload { type_code: 500, handle_bits: 0, version: "AC1032".into(), data: vec![0xDE, 0xAD, 0xBE, 0xEF] });
        assert!(dxf_to_dwg_as_native(dxf, "AC1032", &native).is_ok(), "the real match must still attach despite the unrelated stray entries");
    }

    /// #528/FF1 remainder: through the real public API, saving a document whose only preserved
    /// bytes for an unmodelled custom class are from a different DWG version than the one asked
    /// for now names the count and both versions, instead of `acadrust`'s own one-entity opaque
    /// "compatible raw DWG data is required" (still exact for the case this isn't: a class with
    /// no preservable bytes at all, kept unchanged by `native_payloads_with_handles_the_document_
    /// does_not_have_are_ignored_not_panicking` just above).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn saving_a_version_locked_native_payload_at_a_different_version_names_the_count_and_versions() {
        let dxf = b"  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1032\n  0\nENDSEC\n  0\nSECTION\n  2\nCLASSES\n  0\nCLASS\n  1\nACME_WIDGET\n  2\nAcmeWidget\n  3\nAcmeApp\n 90\n1025\n280\n0\n281\n1\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n  0\nACME_WIDGET\n  5\n2\n  8\n0\n100\nAcDbEntity\n100\nAcmeWidget\n  0\nENDSEC\n  0\nEOF\n";
        let mut native = NativePayloads::new();
        // Captured at AC1024 (2010), asked to save at AC1032 (2018): the record layout differs
        // across versions, so this is correctly left unattached, not mis-reattached.
        native.insert(2, NativePayload { type_code: 500, handle_bits: 0, version: "AC1024".into(), data: vec![0xDE, 0xAD, 0xBE, 0xEF] });
        let error = dxf_to_dwg_as_native(dxf, "AC1032", &native).expect_err("the save must still be refused, just with a clearer reason");
        assert!(error.starts_with("DWG:"), "{error}");
        assert!(error.contains('1'), "names how many records are affected: {error}");
        assert!(error.contains("2010"), "names the version that would keep it: {error}");
        assert!(error.contains("2018"), "names the version that was asked for: {error}");

        // Saving at the matching version (AC1024) instead must attach and succeed normally.
        assert!(dxf_to_dwg_as_native(dxf, "AC1024", &native).is_ok(), "the same payload at its own version must still work");
    }

    /// A DXF with one DIMENSION per (text, group 70, subclass, points) row.
    #[cfg(not(target_arch = "wasm32"))]
    fn dims_dxf(dims: &[(&str, i64, &str, &[(i32, [f64; 2])])]) -> String {
        let mut s = String::from("  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1032\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n");
        for (text, flags, sub, pts) in dims {
            s += "  0\nDIMENSION\n  8\n0\n100\nAcDbEntity\n100\nAcDbDimension\n 10\n0\n 20\n0\n 30\n0\n";
            s += &format!(" 11\n50\n 21\n-20\n 31\n0\n 70\n{flags}\n  1\n{text}\n  3\nStandard\n100\n{sub}\n");
            for (code, [x, y]) in pts.iter() {
                s += &format!("{code:>3}\n{x}\n{:>3}\n{y}\n{:>3}\n0\n", code + 10, code + 20);
            }
        }
        s + "  0\nENDSEC\n  0\nEOF\n"
    }

    /// DWG stores DXF group 70's bit 128 inverted, in bit 0 of the dimension flags byte (set:
    /// the text is at its default position), and bit 32 in bit 1 (ODA DWG specification, common
    /// dimension data). The bytes are read back raw, so a reader that inverts bit 0 the same way
    /// as the writer can't hide a wrong byte.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn dimension_text_position_flags_reach_the_dwg_as_autocad_reads_them() {
        let linear: &[(i32, [f64; 2])] = &[(13, [0.0, 0.0]), (14, [100.0, 0.0])];
        let radius: &[(i32, [f64; 2])] = &[(15, [10.0, 0.0])];
        let angular: &[(i32, [f64; 2])] = &[(13, [0.0, 0.0]), (14, [10.0, 0.0]), (15, [0.0, 0.0]), (16, [0.0, 10.0])];
        let kinds = [
            (0, "AcDbAlignedDimension", linear),
            (1, "AcDbAlignedDimension", linear),
            (4, "AcDbRadialDimension", radius),
            (2, "AcDb2LineAngularDimension", angular),
        ];
        let mut dims = Vec::new();
        for (ty, sub, pts) in kinds {
            dims.push(("HOME", ty | 32, sub, pts));
            dims.push(("MOVED", ty | 32 | 128, sub, pts));
        }
        let dwg = dxf_to_dwg(dims_dxf(&dims).as_bytes()).unwrap();
        let doc = acadrust::DwgReader::from_stream(std::io::Cursor::new(&dwg)).read().unwrap();
        let mut seen = Vec::new();
        for e in doc.entities() {
            let acadrust::entities::EntityType::Dimension(d) = e else { continue };
            let (text, byte) = (d.base().text_override().unwrap_or_default(), d.base().dwg_flags_byte);
            seen.push((text.to_string(), byte & 0x03));
            assert_eq!(byte & 0x02, 0x02, "{text} {:?}: bit 32 of group 70 is lost (flags byte {byte:#04x})", d.base().dimension_type);
            let default_pos = text == "HOME";
            assert_eq!(byte & 0x01 != 0, default_pos, "{text} {:?}: flags byte {byte:#04x}", d.base().dimension_type);
        }
        for text in ["HOME", "MOVED"] {
            assert_eq!(seen.iter().filter(|(t, _)| t == text).count(), 4, "{seen:?}");
        }

        // And CADCraft reads its own DWG back as it wrote it: 128 only on the moved texts.
        let dxf = String::from_utf8(dwg_to_dxf(&dwg).unwrap()).unwrap();
        let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
        let mut flags = Vec::new();
        for rec in lines.chunks(2).collect::<Vec<_>>().split(|p| p.first() == Some(&"0")) {
            let value = |code: &str| rec.iter().find(|p| p.first() == Some(&code)).and_then(|p| p.get(1).copied());
            if let (Some(text @ ("HOME" | "MOVED")), Some(v)) = (value("1"), value("70")) {
                flags.push((text, v.parse::<i64>().unwrap_or(-1) & 128));
            }
        }
        assert_eq!(flags.len(), 8, "{flags:?}");
        assert!(flags.iter().all(|(l, f)| (*f == 128) == (*l == "MOVED")), "{flags:?}");
    }

    /// The handles a DXF text refers to or gives its records (groups 5, 105 and 330–369).
    #[cfg(not(target_arch = "wasm32"))]
    fn dxf_handles(dxf: &str) -> std::collections::HashSet<u64> {
        let lines: Vec<&str> = dxf.lines().collect();
        lines
            .chunks(2)
            .filter_map(|p| match p {
                [c, v] if matches!(c.trim().parse::<i32>(), Ok(5 | 105 | 330..=369)) => u64::from_str_radix(v.trim(), 16).ok(),
                _ => None,
            })
            .collect()
    }

    /// Issue #1482: a DWG that once came from MicroStation can carry hundreds of thousands of DGN
    /// line style components no definition uses (a real 83 MB site plan: 888,483 of 889,053, a
    /// 1.2 GB DXF rendition over the limit, so it didn't open). They're left out with a note, and
    /// their dictionary entries with them; the definition and every component it reaches —
    /// through compound and point components, around a cycle — are kept.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn orphaned_dgn_line_style_components_are_left_out() {
        use acadrust::objects::*;
        let mut doc = acadrust::CadDocument::new();
        let container = doc.allocate_handle();
        let nod = doc.header.named_objects_dict_handle;
        let Some(ObjectType::Dictionary(root)) = doc.objects.get_mut(&nod) else { panic!("no named object dictionary") };
        root.entries.push(("ACAD_DGNLINESTYLECOMP".into(), container));
        let pattern = || DgnLsStrokePattern {
            has_iteration_limit: false,
            is_single_segment: false,
            iteration_limit: 0,
            auto_phase: 0.0,
            phase: 0.0,
            phase_mode: DgnLsPhaseMode::Distance,
            strokes: vec![DgnLsStroke {
                is_dash: true,
                bypass_corner: false,
                can_be_scaled: true,
                invert_at_origin: false,
                invert_at_end: false,
                length: 2.5,
                start_width: 0.0,
                end_width: 0.0,
                width_mode: 0,
                cap_mode: 0,
            }],
        };
        let kind = |c: &DgnLsComponentData| match c {
            DgnLsComponentData::Symbol(_) => DgnLsComponentType::Symbol,
            DgnLsComponentData::Compound(_) => DgnLsComponentType::Compound,
            DgnLsComponentData::Stroke(_) => DgnLsComponentType::Stroke,
            DgnLsComponentData::Point(_) => DgnLsComponentType::Point,
            DgnLsComponentData::Internal(_) => DgnLsComponentType::Internal,
        };
        let compound = |of: &[acadrust::Handle]| {
            DgnLsComponentData::Compound(DgnLsCompoundComponent {
                entries: of.iter().map(|&component| DgnLsCompoundEntry { component, offset: 0.0 }).collect(),
            })
        };
        let mut entries = Vec::new();
        let mut put = |doc: &mut acadrust::CadDocument, h: acadrust::Handle, data: DgnLineStyleData| {
            entries.push((format!("{:X}", h.value()), h));
            let reactors = vec![container];
            doc.objects
                .insert(h, ObjectType::DgnLineStyle(DgnLineStyleObject { handle: h, owner: container, reactors, xdictionary_handle: None, data }));
        };
        let component = |c: DgnLsComponentData| DgnLineStyleData::Component {
            kind: kind(&c),
            description: "dash".into(),
            version: 1,
            component_uid: [7; 16],
            scale: 1.0,
            property_flags: 0,
            component: c,
            properties: vec![],
        };
        let h: Vec<acadrust::Handle> = (0..9).map(|_| doc.allocate_handle()).collect();
        let [def, root, stroke, point, back, orphan, orphan_cycle, internal, shared] = h[..] else { panic!("nine handles") };
        put(
            &mut doc,
            def,
            DgnLineStyleData::Definition {
                description: "{ dash }".into(),
                version: 1,
                style_number: 1,
                component_uid: [1; 16],
                is_continuous: false,
                unit_definition: 1.0,
                unit_scale: 1.0,
                units_type: 0,
                is_element: false,
                is_physical: false,
                is_scale_independent: false,
                is_snappable: false,
                root_component: root,
                properties: vec![],
            },
        );
        // Used: def → root → {stroke, point → shared, back → root (a cycle)}.
        put(&mut doc, root, component(compound(&[stroke, point, back])));
        put(&mut doc, stroke, component(DgnLsComponentData::Stroke(pattern())));
        put(&mut doc, point, component(DgnLsComponentData::Point(DgnLsPointComponent { stroke_component: shared, symbols: vec![] })));
        put(&mut doc, back, component(compound(&[root])));
        put(&mut doc, shared, component(DgnLsComponentData::Stroke(pattern())));
        // Orphans: an internal component, and two compounds that refer to each other and to a
        // used component (which stays).
        let pattern_internal =
            DgnLsInternalComponent { pattern: pattern(), internal_version: 0, hardware_style: 0, is_hardware_style: false, line_code: 0 };
        put(&mut doc, internal, component(DgnLsComponentData::Internal(pattern_internal)));
        put(&mut doc, orphan, component(compound(&[orphan_cycle, shared])));
        put(&mut doc, orphan_cycle, component(compound(&[orphan])));
        let mut dict = Dictionary::new();
        dict.handle = container;
        dict.owner = nod;
        dict.entries = entries;
        doc.objects.insert(container, ObjectType::Dictionary(dict));
        let dwg = acadrust::DwgWriter::write_to_vec(&doc).unwrap();

        let (dxf, notes) = dwg_to_dxf_noted(&dwg, Limits::DEFAULT).unwrap();
        let dxf = String::from_utf8(dxf).unwrap();
        let handles = dxf_handles(&dxf);
        for kept in [def, root, stroke, point, back, shared] {
            assert!(handles.contains(&kept.value()), "{:X} was left out", kept.value());
        }
        for gone in [internal, orphan, orphan_cycle] {
            assert!(!handles.contains(&gone.value()), "{:X} was kept or is still referred to", gone.value());
        }
        let lines: Vec<&str> = dxf.lines().collect();
        let ls: Vec<&str> = lines.chunks(2).filter_map(|p| p.get(1).filter(|_| p[0].trim() == "0" && p[1].starts_with("LS")).copied()).collect();
        assert_eq!(ls.iter().filter(|t| t.ends_with("COMPONENT")).count(), 5, "{ls:?}");
        assert!(ls.contains(&"LSDEFINITION") && !ls.contains(&"LSINTERNALCOMPONENT"), "{ls:?}");
        assert_eq!(notes, ["DWG: 3 DGN line style components that no line style definition uses were left out"]);
    }
}
