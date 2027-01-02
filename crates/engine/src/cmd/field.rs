//! FIELD and UPDATEFIELD (`docs/gaps.md`'s Phase 2 "Annotation depth" row): real AutoCAD FIELD
//! objects — text whose displayed value is computed, not typed — for TEXT, MTEXT and block
//! attribute text.
//!
//! **Confirmed field-code syntax** (Autodesk's own `FieldCode` ActiveX reference,
//! `help.autodesk.com/cloudhelp/…/GUID-FE0C5004-…`, whose own example literally sets
//! `text = "%<\AcVar Date \f \"M/d/yyyy\"%>%"` — corrected here to the real closing order
//! `">%"`, confirmed by every other independent source below — on a `TEXT` entity and reads it
//! back via `FieldCode`; cadforum.cz/CADTips #15138's field-formatting-code list; multiple
//! forums.autodesk.com threads quoting `%<\AcVar Filename \f "%fn7">%` and `%<\AcVar clayer \f
//! "%tc1">%` as the field code a hand-typed `FIELD` command or `GetFieldCode` produces). The
//! general shape is `%<` `\AcVar` *name* [`\f "`*format*`"`] `>%`; this module recognizes exactly
//! two system-variable names, **Date** and **Filename** (see "what this does NOT support"
//! below), matching the two field types `docs/gaps.md`'s row names as the minimum bounded slice.
//! No GPL/LGPL/AGPL source (LibreDWG, LibreCAD, QCAD, FreeCAD, …) was read to write this.
//!
//! **Why a separate FIELD object graph isn't modelled.** Real AutoCAD, once a field-bearing
//! object is saved, points at a separate `FIELD` object in the OBJECTS section; this slice
//! follows the exact same simplification `cadcraft-io`'s `dxf_field` module already shipped for
//! TABLE cell formulas (`docs/gaps.md`'s prior F11 entry): the field code is kept as the entity's
//! own text (`Text::value`/`MText::contents`/`Attrib::text::value`), which already round-trips
//! through every existing TEXT/MTEXT/ATTRIB DXF path unchanged (it is just characters) — no new
//! `io`-crate code is needed. [`evaluate_field_codes`] replaces a recognized span with its
//! computed value **in place**, the same "flatten on demand" shape AutoCAD's own UPDATEFIELD
//! command has from the user's point of view (objects show the live value after running it);
//! unlike real AutoCAD, calling it again finds no more field code once a span has been flattened
//! — a disclosed, narrower behaviour (no persistent re-evaluation after the first UPDATEFIELD),
//! not a silent wrong value.
//!
//! **What this does NOT support (disclosed, out of scope):**
//! - Field types other than `AcVar Date`/`AcVar Filename`: other system variables, object
//!   properties (`AcObjProp`), DIESEL (`AcDiesel`), Sheet Set fields, block/table references, or
//!   any field nested inside another — recognized as "not our syntax" and left as plain text,
//!   exactly like `dxf_field::parse_field_formula` already does for table formulas.
//! - Named month/weekday date tokens (`MMM`, `MMMM`, `ddd`, `dddd`) and any format letter run
//!   longer than two: left in the output **literally**, not evaluated (documented in
//!   [`date_token`]) — only the numeric subset (`y`/`yy`/`yyyy`, `M`/`MM`, `d`/`dd`, `H`/`HH`,
//!   `h`/`hh`, `m`/`mm`, `s`/`ss`, `t`/`tt`) is translated.
//! - Filename format codes other than `%fn1` (path only), `%fn2` (name, no extension), `%fn3`
//!   (path + name, no extension), `%fn6` (name with extension) and `%fn7` (path + name with
//!   extension) — CADTips #15138's own list has more (`%fn4`, `%fn5`, case-conversion `%tcN`,
//!   decimal-place `%.Nf`, …); an unrecognized filename format is left unevaluated rather than
//!   guessed.
//! - On `wasm32` there is no native wall clock in this crate (see `atomic_write.rs`'s and
//!   `autosave.rs`'s own wasm notes for the same constraint elsewhere in this codebase):
//!   `updatefield` requires an explicit `now` parameter there instead of silently using a wrong
//!   time.

use std::path::Path;

use cadcraft_doc::{EntityKind, Handle};
use serde_json::{Value, json};

use super::{CommandSpec, bad};
use crate::{Result, Session};

/// Handles accepted in one `updatefield` call (hostile-input bound; matches the order of
/// magnitude of other per-call entity caps in this codebase, e.g. `table`'s `MAX_ROWS`/`MAX_COLS`
/// combined).
const MAX_TARGETS: usize = 200_000;
/// Longest text one `updatefield` call scans for field codes; longer text is left untouched
/// (never panics, never a quadratic scan of a hostile-sized string).
const MAX_FIELD_TEXT_LEN: usize = 200_000;
/// Field codes recognized and replaced per text; bounds the work of a single entity with many
/// (or pathologically repeated) field codes.
const MAX_FIELDS_PER_TEXT: usize = 256;
/// Bytes scanned looking for one field code's closing `>%` before giving up on the rest of the
/// text (an unterminated `%<` doesn't make the scan quadratic).
const MAX_FIELD_SPAN: usize = 4096;
/// Longest `\f "…"` format string accepted, by the `field` command and when evaluating one found
/// in a drawing.
const MAX_FORMAT_LEN: usize = 128;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("field", "Field...", run_field)
            .menu(&["Insert", "Field..."])
            .params(
                "{type: \"date\"|\"filename\", format?} → {code}: the real AutoCAD field-code \
                 text (%<\\AcVar …>%) to paste into a TEXT/MTEXT/attribute's own text content; \
                 UPDATEFIELD later evaluates it",
            )
            .noundo(),
        CommandSpec::new("updatefield", "Update Fields", run_update_field).params(
            "{handles? (default: every TEXT/MTEXT/attribute in the current space), now? \
             (seconds since 1970 UTC; default: the real wall clock off wasm32)} → \
             {updated, fields}",
        ),
    ]
}

/// A system variable this slice's `%<\AcVar …>%` field codes can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldKind {
    Date,
    Filename,
}

impl FieldKind {
    fn name(self) -> &'static str {
        match self {
            FieldKind::Date => "Date",
            FieldKind::Filename => "Filename",
        }
    }
    /// CADCraft's own chosen default when no `\f "…"` is given — not reverse-engineered AutoCAD
    /// behaviour (its own default depends on locale/dialog state), disclosed as our convention,
    /// the same way `cadcraft-io::dxf_field`'s `%lu2%prN` suffix is CADCraft's own formatting.
    fn default_format(self) -> &'static str {
        match self {
            FieldKind::Date => "M/d/yyyy",
            FieldKind::Filename => "%fn6",
        }
    }
}

/// `{type, format?}` → the real field-code text for that system variable.
fn run_field(_s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "field";
    let kind = match p.get("type").and_then(Value::as_str).map(str::to_ascii_lowercase).as_deref() {
        Some("date") => FieldKind::Date,
        Some("filename") => FieldKind::Filename,
        _ => return Err(bad(CMD, "`type` must be \"date\" or \"filename\"")),
    };
    let format = match p.get("format") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().ok_or_else(|| bad(CMD, "`format` must be a string"))?),
    };
    Ok(json!({ "code": field_code(kind, format).map_err(|e| bad(CMD, e.to_string()))? }))
}

/// The real `%<\AcVar name \f "format">%` text for `kind`, rejecting a format that couldn't be
/// ours (quotes/backslashes would break the `\f "…"` syntax it is embedded in; control
/// characters and an oversized string are hostile input, not a formatting choice).
fn field_code(kind: FieldKind, format: Option<&str>) -> std::result::Result<String, &'static str> {
    let format = format.unwrap_or_else(|| kind.default_format());
    if format.is_empty() || format.chars().count() > MAX_FORMAT_LEN || format.contains(['"', '\\']) || format.chars().any(char::is_control) {
        return Err("`format` must be a short format string without quotes, backslashes or control characters");
    }
    Ok(format!("%<\\AcVar {} \\f \"{format}\">%", kind.name()))
}

/// `{handles?, now?}`: evaluate every recognized field code found in the targeted TEXT/MTEXT/
/// attribute text, in place.
fn run_update_field(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "updatefield";
    let now = now_param(p, CMD)?;
    let (path, title) = {
        let st = s.state()?;
        (st.path.clone(), st.title.clone())
    };
    let handles = target_handles(s, p, CMD)?;
    let mut updated = 0usize;
    let mut fields = 0usize;
    for h in handles {
        let Some(kind) = s.doc()?.entity(h).map(|e| e.kind.clone()) else { continue };
        let mut n = 0usize;
        let new_kind = match kind {
            EntityKind::Text(mut t) => {
                let (text, m) = evaluate_field_codes(&t.value, now, path.as_deref(), &title);
                n += m;
                t.value = text;
                (m > 0).then_some(EntityKind::Text(t))
            }
            EntityKind::MText(mut t) => {
                let (text, m) = evaluate_field_codes(&t.contents, now, path.as_deref(), &title);
                n += m;
                t.contents = text;
                (m > 0).then_some(EntityKind::MText(t))
            }
            EntityKind::Insert(mut ins) => {
                for a in ins.attribs.iter_mut() {
                    let (text, m) = evaluate_field_codes(&a.text.value, now, path.as_deref(), &title);
                    if m > 0 {
                        a.text.value = text;
                        n += m;
                    }
                }
                (n > 0).then_some(EntityKind::Insert(ins))
            }
            _ => None,
        };
        if let Some(k) = new_kind {
            s.doc_mut()?.modify_entity(h, |e| e.kind = k)?;
            updated += 1;
            fields += n;
        }
    }
    Ok(json!({ "updated": updated, "fields": fields }))
}

/// `now` (seconds since 1970 UTC): the caller's explicit value, or the real wall clock off
/// wasm32. Never guesses a wrong time: on wasm32 without `now`, this is a clean error.
fn now_param(p: &Value, cmd: &str) -> Result<u64> {
    if let Some(v) = p.get("now") {
        return v.as_u64().ok_or_else(|| bad(cmd, "`now` must be a whole number of seconds since 1970 (UTC)"));
    }
    real_now().ok_or_else(|| bad(cmd, "the current date/time isn't available on this platform; pass `now` (seconds since 1970, UTC) explicitly"))
}

#[cfg(not(target_arch = "wasm32"))]
fn real_now() -> Option<u64> {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}
#[cfg(target_arch = "wasm32")]
fn real_now() -> Option<u64> {
    None
}

/// Handles to scan: `handles` if given (a bad entry is an error, never a silent skip, matching
/// `super::targets`'s own rule); otherwise every entity of the current space (bounded, no new
/// DoS surface beyond the document's own size).
fn target_handles(s: &Session, p: &Value, cmd: &str) -> Result<Vec<Handle>> {
    match p.get("handles") {
        None | Some(Value::Null) => {
            let st = s.state()?;
            Ok(st.doc.space(&st.space).map(|store| store.iter().map(|e| e.handle).collect()).unwrap_or_default())
        }
        Some(Value::Array(a)) => {
            if a.len() > MAX_TARGETS {
                return Err(bad(cmd, format!("`handles` must have at most {MAX_TARGETS} entries")));
            }
            a.iter()
                .map(|v| {
                    v.as_str()
                        .and_then(Handle::parse_hex)
                        .or_else(|| v.as_u64().map(Handle))
                        .ok_or_else(|| bad(cmd, format!("`handles`: {v} is not an object handle (a hex string such as \"1A2\")")))
                })
                .collect()
        }
        Some(v) => Err(bad(cmd, format!("`handles` must be an array of object handles, got {v}"))),
    }
}

/// The next balanced `%<…>%` span at or after `from`: `(start, end)` byte offsets (end
/// exclusive, covering both markers) and whether it nests another `%<` inside (unsupported — the
/// caller leaves a nested span untouched). `None` once no complete span remains within
/// [`MAX_FIELD_SPAN`] of its own `%<`; always terminates since `pos` strictly grows each pass.
fn next_span(text: &str, from: usize) -> Option<(usize, usize, bool)> {
    let start = from + text.get(from..)?.find("%<")?;
    let mut depth = 1u32;
    let mut nested = false;
    let mut pos = start + 2;
    loop {
        if pos.saturating_sub(start) > MAX_FIELD_SPAN {
            return None;
        }
        let tail = text.get(pos..)?;
        let next_open = tail.find("%<");
        let next_close = tail.find(">%");
        match (next_open, next_close) {
            (Some(o), Some(c)) if o < c => {
                depth = depth.saturating_add(1);
                nested = true;
                pos += o + 2;
            }
            (_, Some(c)) => {
                depth -= 1;
                pos += c + 2;
                if depth == 0 {
                    return Some((start, pos, nested));
                }
            }
            _ => return None,
        }
    }
}

/// Case-insensitive ASCII prefix strip, safe on any UTF-8 input (never slices off a char
/// boundary: `prefix` is ASCII-only here, and a byte-for-byte ASCII-case match at that length
/// guarantees the matched bytes are themselves single-byte ASCII, so the split point is always a
/// boundary).
fn strip_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let bytes = s.as_bytes();
    (bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())).then(|| &s[prefix.len()..])
}

/// Parse `inner` (the text between `%<` and `>%`, already confirmed not to nest another field)
/// as `\AcVar name [\f "format"]`. `None` for anything else — a different evaluator, a malformed
/// or oversized format, or trailing junk after the format — never guessed at.
fn parse_acvar(inner: &str) -> Option<(FieldKind, Option<String>)> {
    let after_slash = inner.trim().strip_prefix('\\')?;
    let after_kw = strip_ci(after_slash, "AcVar")?;
    if !after_kw.starts_with(char::is_whitespace) {
        return None;
    }
    let after_kw = after_kw.trim_start();
    let name_end = after_kw.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(after_kw.len());
    let (name, rest) = after_kw.split_at(name_end);
    let kind = if name.eq_ignore_ascii_case("date") {
        FieldKind::Date
    } else if name.eq_ignore_ascii_case("filename") {
        FieldKind::Filename
    } else {
        return None;
    };
    let rest = rest.trim_start();
    if rest.is_empty() {
        return Some((kind, None));
    }
    let rest = strip_ci(rest, "\\f")?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let q_end = rest.find('"')?;
    if q_end > MAX_FORMAT_LEN {
        return None;
    }
    if !rest.get(q_end + 1..)?.trim().is_empty() {
        return None;
    }
    Some((kind, Some(rest.get(..q_end)?.to_string())))
}

/// Replace every recognized `%<\AcVar Date|Filename …>%` span in `text` with its evaluated
/// value, returning the new text and how many spans were replaced. Bounded and panic-free on any
/// input: oversized text is returned unchanged, unterminated/nested/foreign fields are left as
/// plain text, and at most [`MAX_FIELDS_PER_TEXT`] spans are evaluated.
pub(super) fn evaluate_field_codes(text: &str, now: u64, path: Option<&str>, title: &str) -> (String, usize) {
    if text.chars().count() > MAX_FIELD_TEXT_LEN {
        return (text.to_string(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    let mut pos = 0usize;
    let mut count = 0usize;
    while count < MAX_FIELDS_PER_TEXT {
        let Some((start, end, nested)) = next_span(text, pos) else { break };
        pos = end;
        if nested {
            continue;
        }
        let Some(inner) = text.get(start + 2..end - 2) else { continue };
        let Some((kind, format)) = parse_acvar(inner) else { continue };
        let Some(value) = evaluate(kind, format.as_deref(), now, path, title) else { continue };
        out.push_str(text.get(last..start).unwrap_or(""));
        out.push_str(&value);
        last = end;
        count += 1;
    }
    out.push_str(text.get(last..).unwrap_or(""));
    (out, count)
}

fn evaluate(kind: FieldKind, format: Option<&str>, now: u64, path: Option<&str>, title: &str) -> Option<String> {
    match kind {
        FieldKind::Date => Some(eval_date(format.unwrap_or(FieldKind::Date.default_format()), now)),
        FieldKind::Filename => eval_filename(format.unwrap_or(FieldKind::Filename.default_format()), &FileParts::of(path, title)),
    }
}

/// `now` (seconds since 1970 UTC) as (year, month, day, hour, minute, second), UTC. The same
/// 400-year-cycle technique `crates/ui-egui/src/autosave.rs::civil_from_days` already uses
/// (layering forbids `engine` depending on `ui-egui`, so this is its own small copy, matching
/// this codebase's established "duplicate a small helper rather than invert layering" convention
/// — see `cmd::revolve`'s own doc comment on `cmd::hatch::closed_loop`/`cmd::extrude::profile_of`
/// being independent copies of the same idea).
fn civil_from_unix(now: u64) -> (i64, u32, u32, u32, u32, u32) {
    use chrono::Datelike;
    let days = now / 86_400;
    let secs = now % 86_400;
    let (h, mi, se) = ((secs / 3600) as u32, ((secs % 3600) / 60) as u32, (secs % 60) as u32);
    let (cycles, rest) = (days / 146_097, days % 146_097);
    let (y, mo, d) = match i32::try_from(rest + 719_163).ok().and_then(chrono::NaiveDate::from_num_days_from_ce_opt) {
        Some(nd) => {
            let y = i128::from(nd.year()) + i128::from(cycles) * 400;
            (i64::try_from(y).unwrap_or(i64::MAX), nd.month(), nd.day())
        }
        None => (1970, 1, 1),
    };
    (y, mo, d, h, mi, se)
}

/// One letter-run of a date format (`"yyyy"`, `"MM"`, …) to its value. Runs of 3+ for `M`/`d`/
/// `H`/`h`/`m`/`s`/`t` (named month/weekday, or any length this slice doesn't define) and any
/// other character are passed through literally — disclosed above, never guessed.
fn date_token(c: char, run: usize, y: i64, mo: u32, d: u32, h: u32, mi: u32, se: u32) -> String {
    let two = |v: u32| format!("{v:02}");
    match c {
        'y' if run >= 4 => format!("{y:04}"),
        'y' => two((y.rem_euclid(100)) as u32),
        'M' if run == 1 => mo.to_string(),
        'M' if run == 2 => two(mo),
        'd' if run == 1 => d.to_string(),
        'd' if run == 2 => two(d),
        'H' if run == 1 => h.to_string(),
        'H' if run == 2 => two(h),
        'h' if run == 1 => (if h.is_multiple_of(12) { 12 } else { h % 12 }).to_string(),
        'h' if run == 2 => two(if h.is_multiple_of(12) { 12 } else { h % 12 }),
        'm' if run == 1 => mi.to_string(),
        'm' if run == 2 => two(mi),
        's' if run == 1 => se.to_string(),
        's' if run == 2 => two(se),
        't' if run == 1 => (if h < 12 { "A" } else { "P" }).to_string(),
        't' if run == 2 => (if h < 12 { "AM" } else { "PM" }).to_string(),
        _ => c.to_string().repeat(run),
    }
}

fn eval_date(format: &str, now: u64) -> String {
    let (y, mo, d, h, mi, se) = civil_from_unix(now);
    let chars: Vec<char> = format.chars().take(MAX_FORMAT_LEN).collect();
    let mut out = String::with_capacity(chars.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if "yMdHhmst".contains(c) {
            let mut j = i + 1;
            while j < chars.len() && chars[j] == c {
                j += 1;
            }
            out.push_str(&date_token(c, j - i, y, mo, d, h, mi, se));
            i = j;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The drawing's file name split into directory (with a trailing separator, empty if none),
/// stem and extension — an unsaved drawing (`path` is `None`) has no directory or extension, and
/// `title` (e.g. "Drawing1") stands in for the stem.
struct FileParts {
    dir: String,
    stem: String,
    ext: String,
}
impl FileParts {
    fn of(path: Option<&str>, title: &str) -> FileParts {
        let Some(p) = path else { return FileParts { dir: String::new(), stem: title.to_string(), ext: String::new() } };
        let path = Path::new(p);
        let dir = path
            .parent()
            .map(|d| d.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("{s}{}", std::path::MAIN_SEPARATOR))
            .unwrap_or_default();
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| title.to_string());
        let ext = path.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        FileParts { dir, stem, ext }
    }
    fn with_ext(&self) -> String {
        if self.ext.is_empty() { self.stem.clone() } else { format!("{}.{}", self.stem, self.ext) }
    }
}

fn eval_filename(format: &str, parts: &FileParts) -> Option<String> {
    match format.trim() {
        "%fn1" => Some(parts.dir.clone()),
        "%fn2" => Some(parts.stem.clone()),
        "%fn3" => Some(format!("{}{}", parts.dir, parts.stem)),
        "%fn6" => Some(parts.with_ext()),
        "%fn7" => Some(format!("{}{}", parts.dir, parts.with_ext())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_code_generates_the_real_syntax() {
        assert_eq!(field_code(FieldKind::Date, Some("M/d/yyyy")).unwrap(), "%<\\AcVar Date \\f \"M/d/yyyy\">%");
        assert_eq!(field_code(FieldKind::Filename, Some("%fn7")).unwrap(), "%<\\AcVar Filename \\f \"%fn7\">%");
        // No format: CADCraft's own disclosed default.
        assert_eq!(field_code(FieldKind::Date, None).unwrap(), "%<\\AcVar Date \\f \"M/d/yyyy\">%");
    }

    #[test]
    fn field_code_rejects_hostile_formats() {
        assert!(field_code(FieldKind::Date, Some("")).is_err());
        assert!(field_code(FieldKind::Date, Some("has \"quote\"")).is_err());
        assert!(field_code(FieldKind::Date, Some("back\\slash")).is_err());
        assert!(field_code(FieldKind::Date, Some("line\nbreak")).is_err());
        assert!(field_code(FieldKind::Date, Some(&"M".repeat(10_000))).is_err());
    }

    /// 2027-01-02 10:30:45 UTC.
    const SAMPLE_NOW: u64 = 1_798_885_845;

    #[test]
    fn date_field_evaluates_numeric_tokens() {
        assert_eq!(eval_date("M/d/yyyy", SAMPLE_NOW), "1/2/2027");
        assert_eq!(eval_date("MM/dd/yyyy", SAMPLE_NOW), "01/02/2027");
        assert_eq!(eval_date("yy", SAMPLE_NOW), "27");
        assert_eq!(eval_date("h:mm:ss tt", SAMPLE_NOW), "10:30:45 AM");
        assert_eq!(eval_date("HH:mm", SAMPLE_NOW), "10:30");
    }

    #[test]
    fn date_field_leaves_named_month_and_weekday_tokens_literal() {
        // Disclosed scope: MMMM/dddd aren't translated, just passed through unevaluated.
        assert_eq!(eval_date("MMMM d, yyyy", SAMPLE_NOW), "MMMM 2, 2027");
        assert_eq!(eval_date("dddd", SAMPLE_NOW), "dddd");
    }

    #[test]
    fn filename_field_evaluates_the_supported_codes() {
        let sep = std::path::MAIN_SEPARATOR;
        let saved = FileParts::of(Some("/home/user/drawings/Shop Floor.dwg"), "Drawing1");
        let dir = eval_filename("%fn1", &saved).unwrap();
        assert!(dir.ends_with(sep) && dir.contains("drawings"), "{dir}");
        assert_eq!(eval_filename("%fn2", &saved).as_deref(), Some("Shop Floor"));
        assert_eq!(eval_filename("%fn6", &saved).as_deref(), Some("Shop Floor.dwg"));
        assert!(eval_filename("%fn7", &saved).unwrap().ends_with("Shop Floor.dwg"));

        let unsaved = FileParts::of(None, "Drawing1");
        assert_eq!(eval_filename("%fn6", &unsaved).as_deref(), Some("Drawing1"));
        assert_eq!(eval_filename("%fn1", &unsaved).as_deref(), Some(""));
    }

    #[test]
    fn filename_field_refuses_unsupported_format_codes() {
        assert_eq!(eval_filename("%fn4", &FileParts::of(None, "Drawing1")), None);
        assert_eq!(eval_filename("%tc1", &FileParts::of(None, "Drawing1")), None);
    }

    #[test]
    fn evaluate_field_codes_replaces_recognized_spans_and_counts_them() {
        let text = "Drawn %<\\AcVar Date \\f \"M/d/yyyy\">% by %<\\AcVar Filename \\f \"%fn2\">%";
        let (out, n) = evaluate_field_codes(text, SAMPLE_NOW, Some("/x/Job 12.dwg"), "Drawing1");
        assert_eq!(out, "Drawn 1/2/2027 by Job 12");
        assert_eq!(n, 2);
    }

    #[test]
    fn evaluate_field_codes_is_idempotent_after_flattening() {
        // Disclosed scope: once flattened, a second pass finds no more field code (no silent
        // wrong value — just nothing left to update, matching the module doc's own note).
        let text = "%<\\AcVar Date \\f \"M/d/yyyy\">%";
        let (once, n1) = evaluate_field_codes(text, SAMPLE_NOW, None, "Drawing1");
        let (twice, n2) = evaluate_field_codes(&once, SAMPLE_NOW, None, "Drawing1");
        assert_eq!(n1, 1);
        assert_eq!(n2, 0);
        assert_eq!(once, twice);
    }

    #[test]
    fn evaluate_field_codes_leaves_foreign_and_nested_fields_untouched() {
        let cases = [
            "%<\\AcObjProp Object(%<\\_ObjId 123>%).Area>%",
            "%<\\AcExpr (Sum(A1:A3))>%",
            "%<\\AcDiesel $(edtime,$(getvar,date),DD)>%",
            "%<\\AcVar Unknown>%",
            "no field at all here",
        ];
        for text in cases {
            let (out, n) = evaluate_field_codes(text, SAMPLE_NOW, None, "Drawing1");
            assert_eq!(n, 0, "{text}");
            assert_eq!(out, text);
        }
    }

    #[test]
    fn evaluate_field_codes_never_panics_on_hostile_input() {
        let hostile = [
            String::new(),
            "%<".to_string(),
            ">%".to_string(),
            "%<%<%<%<%<".repeat(5000),
            format!("%<\\AcVar Date \\f \"{}", "x".repeat(50_000)),
            "%<\\AcVar Date \\f \"unterminated".repeat(1000),
            "%<\\AcVar Date \\f \"M/d/yyyy\">%".repeat(10_000),
            "x".repeat(1_000_000),
            "%<\\AcVar Date \\f \"\u{1b}bad\">%".to_string(),
        ];
        for text in hostile {
            let (_out, _n) = evaluate_field_codes(&text, SAMPLE_NOW, None, "Drawing1");
        }
    }

    #[test]
    fn parse_acvar_is_case_insensitive_and_rejects_trailing_junk() {
        assert_eq!(parse_acvar("\\acvar date").map(|(k, _)| k), Some(FieldKind::Date));
        assert_eq!(parse_acvar("\\AcVar FILENAME \\F \"%fn2\"").map(|(k, _)| k), Some(FieldKind::Filename));
        assert_eq!(parse_acvar("\\AcVar Date \\f \"M/d/yyyy\"extra"), None);
        assert_eq!(parse_acvar("\\AcVarDate"), None);
        assert_eq!(parse_acvar("\\AcVar Unknown"), None);
    }
}
