//! Table cell formulas as real AutoCAD FIELD-object text, not CADCraft-only state
//! ([`docs/gaps.md`] F11).
//!
//! **What this supports.** AutoCAD table cell formulas (the ones the TABLE command's "Sum",
//! "Average" and "Count" buttons, and hand-typed formulas, produce) are stored as a `FIELD`
//! object whose evaluator is `AcExpr` and whose field code, embedded directly in the cell's own
//! text, looks like:
//!
//! ```text
//! %<\AcExpr (Sum(A2:A4)) \f "%lu2%pr2">%
//! ```
//!
//! i.e. `%<` `\AcExpr` *(expression)* `\f "format"` `>%`, where *expression* is the same
//! `Sum`/`Average`/`Count`/`Min`/`Max`/arithmetic/cell-range syntax CADCraft's own formula
//! engine (`cadcraft-engine`'s `cmd::table::formula`) already parses, addressed the same way
//! (`A1`-style, 1-based rows). This is documented behaviour, not reverse-engineered: Autodesk's
//! own published *DXF Reference* (TABLE group 344 / FIELD object, "Evaluator ID" group 1 /
//! "Field code string" group 2) describes the FIELD object this text represents, and Autodesk's
//! own engineering blog (Kean Walmsley, "Creating a table of block attributes in AutoCAD using
//! .NET — Part 2", keanw.com, 2007) shows `SetCellText` being given exactly this string
//! (`"%<\AcExpr (Sum(A2:A4)) \f \"%lu2%pr2\">%"`) to put a live formula in a cell; AutoCAD forum
//! threads (forums.autodesk.com) and cadforum.cz confirm the same syntax from the FIELD command
//! and `GetFieldCode`. No GPL/LGPL/AGPL source (LibreDWG, LibreCAD, QCAD, FreeCAD, …) was read.
//!
//! **What this does NOT support (explicitly out of scope).**
//! - The full native persisted form: AutoCAD itself, when it *saves* a field-bearing cell,
//!   writes a separate `FIELD` object in the OBJECTS section and points at it with the cell's
//!   own group 344 ("Hard pointer ID of the FIELD object"), at which point groups 1/2 (the plain
//!   text) are documented as ignored. We don't emit that object graph (it needs a handle, an
//!   owner dictionary and object bookkeeping this slice doesn't add) — we write/read the field
//!   code directly as the cell's own text (groups 1/2), the same string form AutoCAD's own API
//!   accepts when a caller (a LISP routine, an ObjectARX/.NET add-in) sets a cell's text
//!   programmatically. A reader that only trusts group 344 won't find one; a reader that reads
//!   the cell's text and understands field-code syntax (as this one does) still gets the live
//!   formula.
//! - References to other tables/objects (`Table(%<\_ObjId …>%).E8`, `%<\_FldPtr …>%`) or any
//!   field nesting another field: recognized as "not our syntax" and treated as plain text
//!   (never as a parse error, never a panic).
//! - Field types other than `AcExpr` (dates, sheet set fields, object properties, DIESEL, …).
//! - The `\f "format"` suffix's exact codes are written (as `%lu2%prN`, decimal units at the
//!   cell style's own precision) but not parsed back; CADCraft keeps its own number formatting
//!   (the cell style's `CellFormat`/`precision`) and ignores a foreign file's format string.

/// Longest field-code text accepted, in characters; longer text is never a formula we wrote and
/// is treated as plain text (bounds the scan below against hostile/huge cell text).
const MAX_FIELD_CODE_LEN: usize = 2048;
/// Longest formula body accepted inside a field code (matches the order of magnitude of
/// `cadcraft-engine`'s own `MAX_FORMULA_LEN`; the two crates can't share the constant — `io` is
/// layered below `engine` — so each enforces its own bound).
const MAX_FIELD_BODY_LEN: usize = 1024;
/// Parenthesis nesting depth before a field code is rejected as hostile input.
const MAX_FIELD_DEPTH: u32 = 64;

/// The field-code text a formula cell's DXF text (groups 1/2) gets: the real
/// `%<\AcExpr (…) \f "…">%` syntax described above, wrapping `formula` (with or without its
/// leading `=`) and formatted at `precision` decimal places (clamped 0..=8, the cell style's
/// own range).
pub(crate) fn field_code_text(formula: &str, precision: u8) -> String {
    let body = formula.trim();
    let body = body.strip_prefix('=').unwrap_or(body).trim();
    format!("%<\\AcExpr ({body}) \\f \"%lu2%pr{}\">%", precision.min(8))
}

/// Recognize a cell's DXF text as our/AutoCAD's own `%<\AcExpr (…) …>%` table-formula field code
/// and return the formula body (without its leading `=`); `None` for plain text, a different
/// field type, or a field code this reader doesn't understand (e.g. one nesting another field) —
/// callers must treat `None` as "just text", never as an error. Bounded and panic-free on any
/// input, including truncated, unbalanced or oversized text.
pub(crate) fn parse_field_formula(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > MAX_FIELD_CODE_LEN {
        return None;
    }
    let inner = t.strip_prefix("%<")?.strip_suffix(">%")?;
    // A field nested inside this one (a cross-object reference, a `\_FldPtr`/`\_ObjId` pointer,
    // …) needs resolving another field/object; unsupported, so bail out as "not our syntax"
    // rather than trying to parse through it.
    if inner.contains("%<") || inner.contains(">%") {
        return None;
    }
    let after_slash = inner.trim_start().strip_prefix('\\')?;
    let after_eval = after_slash.strip_prefix("AcExpr")?;
    let body_src = after_eval.trim_start().strip_prefix('(')?;
    let bytes = body_src.as_bytes();
    let mut depth: u32 = 1;
    let mut end = None;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'(' => {
                depth += 1;
                if depth > MAX_FIELD_DEPTH {
                    return None;
                }
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let body = body_src.get(..end?)?.trim();
    if body.is_empty() || body.chars().count() > MAX_FIELD_BODY_LEN {
        return None;
    }
    Some(body.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_real_field_code_syntax() {
        assert_eq!(field_code_text("=Sum(A2:A4)", 2), "%<\\AcExpr (Sum(A2:A4)) \\f \"%lu2%pr2\">%");
        assert_eq!(field_code_text("Sum(A2:A4)", 7), "%<\\AcExpr (Sum(A2:A4)) \\f \"%lu2%pr7\">%");
    }

    #[test]
    fn parses_the_real_field_code_syntax_back() {
        assert_eq!(parse_field_formula("%<\\AcExpr (Sum(A2:A4)) \\f \"%lu2%pr2\">%").as_deref(), Some("Sum(A2:A4)"));
        // No format suffix at all is still valid (the suffix is optional in real field codes).
        assert_eq!(parse_field_formula("%<\\AcExpr (A1+A2)>%").as_deref(), Some("A1+A2"));
        // Nested parens inside the expression itself.
        assert_eq!(parse_field_formula("%<\\AcExpr ((A1+2)*-B2^2/3) \\f \"%lu2%pr2\">%").as_deref(), Some("(A1+2)*-B2^2/3"));
    }

    #[test]
    fn round_trips() {
        for f in ["=Sum(A1:A3)", "=A1*2+B1", "=Average(B2:B9)"] {
            let text = field_code_text(f, 3);
            let body = parse_field_formula(&text).expect("recognized");
            assert_eq!(format!("={body}"), f);
        }
    }

    #[test]
    fn hostile_field_code_text_never_panics_and_is_rejected() {
        let hostile = [
            "",
            "plain text",
            "%<",
            ">%",
            "%<>%",
            "%<\\AcExpr>%",
            "%<\\AcExpr (>%",
            "%<\\AcExpr (((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((>%",
            "%<\\AcExpr (Sum(A1:A3))>%extra",
            "%<\\AcObjProp Object(%<\\_ObjId 123>%).Area>%",
            "%<\\AcExpr (Table(%<\\_ObjId 123>%).E8)>%",
            &"%<\\AcExpr (".to_string().repeat(10_000),
            &format!("%<\\AcExpr ({})>%", "1+".repeat(10_000)),
        ];
        for h in hostile {
            // Must not panic; most are simply not recognized.
            let _ = parse_field_formula(h);
        }
        assert_eq!(parse_field_formula(""), None);
        assert_eq!(parse_field_formula("plain text"), None);
        assert_eq!(parse_field_formula("%<\\AcObjProp Object(%<\\_ObjId 123>%).Area>%"), None);
        assert_eq!(parse_field_formula("%<\\AcExpr (Table(%<\\_ObjId 123>%).E8)>%"), None);
    }
}
