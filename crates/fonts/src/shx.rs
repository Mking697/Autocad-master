//! SHX binary shape/font file reading: the container/shape byte-code format, character advance
//! widths ([`ShxFont::advance_width`]) **and** drawable vector/arc outlines
//! ([`ShxFont::glyph_outline`]), wired into the real text pipeline through [`find`] (a
//! user-supplied `.shx`/`.shp` file, resolved by [`crate::TextFont::resolve`]) and
//! [`shape`]/[`width`] (consumed by [`crate::shape_line`]/[`crate::text_width`], so every caller —
//! TEXT, MTEXT wrapping, dimension text placement, PDF/SVG/canvas export — already gets it).
//!
//! This parses the *container and shape byte-code format* that AutoCAD's `COMPILE` command
//! produces from a `.shp` shape/font description, so that a user's own, already-installed SHX
//! font file can be drawn and measured the way AutoCAD draws and measures it (its glyph shapes
//! and widths are not stored anywhere else: a text style that names an SHX font this module
//! can't find or parse falls back to this crate's own stroke font or FONTALT, whose shapes and
//! widths differ from the real font's).
//!
//! No Autodesk SHX file, nor any text copied from one, appears anywhere in this module, its
//! tests, or its development history: per `AGENTS.md`'s clean-room rule, an SHX file is a
//! forbidden asset in this repository. What *is* used, clean-room, is:
//! - the per-glyph vector/arc byte codes, which Autodesk documents for *authors* of custom
//!   shapes and fonts in the (publicly published) AutoCAD Customization Guide, "Shape and Font
//!   Files" / "Special Codes Reference" / "About Unicode Font Descriptions"
//!   (<https://help.autodesk.com/view/OARX/2018/ENU/?guid=GUID-DE941DB5-7044-433C-AA68-2A9AE98A5713>,
//!   and the per-code pages linked from it) — this is the same kind of published format
//!   reference AGENTS.md already allows for DXF;
//! - the container layout (signature strings, index table, the `0x17`/`0x18` header length,
//!   the vector direction/length table and the arc endpoint arithmetic), cross-checked against
//!   the MIT-licensed `ezdxf` library's independent implementation
//!   (`ezdxf/fonts/shapefile.py`, copyright Manfred Moitzi, MIT License — a "CAD interoperability
//!   library with a permissive license", not GPL/LGPL/AGPL) and corroborated by public,
//!   independent descriptions of the same three signature strings and index-table shape
//!   (an Autodesk Forums thread and `file-extensions.org`'s SHX page). No GPL/LGPL/AGPL source
//!   (LibreCAD, QCAD, LibreDWG or similar) was read for this module.
//!
//! A fourth container, `AutoCAD-86 bigfont 1.0` ("big fonts", used to add CJK glyphs beyond a
//! primary SHX font's own table), is also parsed ([`parse_bigfont`]): a lead-byte range table
//! (kept only for information — see below) followed by an index of `(code, byte_len,
//! absolute_offset)` triples, each pointing at a NUL-terminated name and its shape byte-code
//! program, exactly like [`parse_old`]'s and [`parse_unifont`]'s records. [`ShxFont::parse`]
//! makes no format-specific distinction once parsed: a big font is read into the very same
//! [`ShxFont`] (its `0`-numbered record is still the header, as it is for a plain shapes file),
//! so [`ShxFont::glyph_outline`]/[`ShxFont::advance_width`] and the shape byte-code interpreter
//! below never needed a separate code path for it. A style's *big* font ([`crate::TextFont::Shx`]'s
//! second field, resolved by [`crate::TextFont::resolve_with_big_font`]) is only ever consulted
//! for a character the primary SHX font doesn't define, the same chokepoint
//! ([`shape`]/[`width`]) every other SHX character already goes through.
//!
//! Cross-checked, since the format isn't described at this byte level in Autodesk's published
//! Customization Guide (which documents only the plain-text `.shp` source a `BIGFONT`-linked
//! font compiles from — "About Defining a Big Font", "About Defining an Extended Big Font
//! File") and `ezdxf`'s `shapefile.py` explicitly declines to parse it ("BIGFONT shapes are not
//! supported yet"): against independent, mutually consistent, non-GPL/LGPL/AGPL third-party
//! descriptions of the same byte layout (an index entry size of 8, a `u16` record count, a
//! `u16` lead-byte-range count, then that many 2-`u16` ranges, then that many 8-byte
//! `(u16 code, u16 length, u32 offset)` entries) — the same kind of public corroboration this
//! module already leans on for the other three containers' index-table shape.
//!
//! ## What this wiring does *not* cover
//! Disclosed explicitly, rather than left to be discovered as a bug:
//! - **Code-page translation**: a big font's characters are looked up by the drawn character's
//!   own Unicode code point (the same convention [`parse_unifont`] already uses for its shape
//!   numbers), not by first re-encoding it into the double-byte code page (GB2312, Big5, KSC
//!   5601, Shift-JIS…) a real CJK big font's codes are actually numbered in. A synthetic big
//!   font built with Unicode-valued codes (this module's own tests) round-trips exactly; a real
//!   DBCS-numbered big font's glyphs for characters above the ranges it declares (ASCII-range
//!   codes, typically) won't line up without that translation, so they draw like a character
//!   neither font defines (the missing-glyph box) rather than the wrong glyph.
//! - **Composite ("extended") big-font characters**, whose shapes combine scaled, positioned
//!   *primitives* via a `code,0,primitive#,basepoint-x,basepoint-y,width,height` form of
//!   subshape call (Autodesk's "About Defining an Extended Big Font File"), are not specially
//!   interpreted: only the plain subshape call (code 7, a 2-byte reference, matching
//!   [`parse_unifont`]'s convention) is read, so an extended composite character whose first
//!   code happens to be 7 may call the wrong subshape or draw with the wrong placement/scale.
//! - **Embedded font linking** (one SHX "extending" another's shape table for accented/extra
//!   glyphs) is not implemented: only shapes the file defines itself are drawn.
//! - **Vertical text** (code 14's flag, Asian vertical-writing SHX fonts) is not laid out
//!   vertically; as for [`ShxFont::advance_width`], code 14 only skips its one following code's
//!   effect, matching what AutoCAD does for a non-vertical style.
//! - **Mode/direction header bits** beyond `above`/`below` (shape 0's remaining bytes) are not
//!   read or applied.
//! - **Bulge curvature** on codes 12/13 (2D displacement/polyline with an arc-bulge byte) draws
//!   as a straight segment to the same endpoint the bulge would reach; only the curve itself is
//!   approximated away (the endpoint, and so layout width, is exact either way).
//! - **Fallback to an installed TrueType font** for a character the SHX file doesn't define
//!   (CJK in a Latin SHX font, for instance) is not implemented: such a character draws as the
//!   stroke font's plain missing-glyph box, the way an unmapped stroke-font character without an
//!   installed fallback already does.
//! - **Discovery** is a directory list in `CADCRAFT_SHX_DIRS` (semicolon/comma-separated,
//!   scanned for `.shx`/`.shp` files by file stem), the same convention as `ttf`'s `FONTALT` /
//!   `FONTFALLBACK` environment-variable settings; CADCraft ships no SHX file of its own (never
//!   may, per `AGENTS.md`), so without a configured directory (or [`register`], used by this
//!   module's own tests) an SHX-named style always reports "not found" and falls back, never
//!   panics.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// Why an SHX byte stream could not be read as metrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShxError {
    /// Too short to hold even the fixed header, or truncated inside it.
    Truncated,
    /// Doesn't start with a known SHX signature.
    BadSignature,
    /// A recognised signature whose specific index layout this reader doesn't know: currently
    /// only a big font ([`parse_bigfont`]) whose declared index-entry size isn't the `8` bytes
    /// every cross-checked example uses, since that would mean a revision this module can't
    /// safely assume the rest of the layout for.
    Unsupported,
    /// The index table or a record size doesn't fit inside the file.
    Malformed,
}

const OLD_SIGNATURES: [&[u8]; 2] = [b"AutoCAD-86 shapes 1.0", b"AutoCAD-86 shapes 1.1"];
const UNIFONT_SIGNATURE: &[u8] = b"AutoCAD-86 unifont 1.0";
const BIGFONT_SIGNATURE: &[u8] = b"AutoCAD-86 bigfont 1.0";

/// Where the old-format header ends and the `0x1A` sentinel + index table start.
const OLD_HEADER_LEN: usize = 0x17;
/// Where the unifont header ends and the `0x1A` sentinel + font definition start.
const UNIFONT_HEADER_LEN: usize = 0x18;
/// Where the bigfont header ends and the `0x1A` sentinel + range/index tables start: the
/// signature text is the same length as the unifont one, so the sentinel lands at the same
/// offset.
const BIGFONT_HEADER_LEN: usize = UNIFONT_HEADER_LEN;

/// Bound on the bigfont range/index table entry counts this reader will walk: each entry is a
/// `u16` count field, so this is already the most a well-formed file could claim; checked
/// before trusting it as an allocation/loop bound (CWE-400).
const MAX_BIGFONT_ENTRIES: usize = u16::MAX as usize;

/// Bounds against a crafted or truncated file turning parsing into unbounded work: a shape
/// program longer than this, prouder recursion, or a push/pop stack deeper than this, is
/// reported as [`ShxError::Malformed`]/[`AdvanceError`] rather than walked.
const MAX_SUBSHAPE_DEPTH: u32 = 16;
const MAX_STACK_DEPTH: usize = 64;
const MAX_STEPS: u32 = 1 << 16;

/// A parsed SHX font: per-shape-number byte-code programs and the two header metrics AutoCAD
/// authors as the font's cap height (`above`) and descender depth (`below`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShxFont {
    pub above: u8,
    pub below: u8,
    /// Shape/character number (Unicode code point for a unifont; a shape number, often an ASCII
    /// code, for an old-format font) to its byte-code program (not including its name).
    shapes: BTreeMap<u32, Vec<u8>>,
    /// Unifont subshape references (code 7) are 2 bytes; old-format ones are 1 byte.
    wide_subshapes: bool,
}

impl ShxFont {
    pub fn glyph_count(&self) -> usize {
        self.shapes.len()
    }
    pub fn has_shape(&self, number: u32) -> bool {
        self.shapes.contains_key(&number)
    }
    /// The advance width of shape/character `number`: the horizontal distance its byte-code
    /// program moves the pen, in the font's own vector units (`above` units make one cap
    /// height). `None` when the font has no such shape or its program is malformed (a push
    /// without a matching pop, a subshape cycle, or more work than [`MAX_STEPS`]).
    pub fn advance_width(&self, number: u32) -> Option<f64> {
        if !self.shapes.contains_key(&number) {
            return None;
        }
        let mut engine = Engine { stack: Vec::new(), steps: MAX_STEPS, wide: self.wide_subshapes, x: 0.0, y: 0.0, vector_length: 1.0 };
        engine.run(&self.shapes, number, 0).ok()?;
        Some(engine.x)
    }
}

/// Parse an SHX (or the equivalent compiled bytes of an SHP) font from its bytes.
pub fn parse(data: &[u8]) -> Result<ShxFont, ShxError> {
    if OLD_SIGNATURES.iter().any(|s| data.starts_with(s)) {
        parse_old(data)
    } else if data.starts_with(UNIFONT_SIGNATURE) {
        parse_unifont(data)
    } else if data.starts_with(BIGFONT_SIGNATURE) {
        parse_bigfont(data)
    } else {
        Err(ShxError::BadSignature)
    }
}

fn u16_at(data: &[u8], i: usize) -> Option<u16> {
    Some(u16::from(*data.get(i)?) | (u16::from(*data.get(i + 1)?) << 8))
}

fn u32_at(data: &[u8], i: usize) -> Option<u32> {
    Some(u32::from(*data.get(i)?) | (u32::from(*data.get(i + 1)?) << 8) | (u32::from(*data.get(i + 2)?) << 16) | (u32::from(*data.get(i + 3)?) << 24))
}

/// The two 1.0/1.1 "old" formats: a `0x1A` sentinel, `first`/`last`/`count` shape numbers, a
/// `count`-entry `(shape_number, byte_len)` index table, then the records themselves
/// concatenated in table order, each a nul-terminated name followed by its byte-code program.
fn parse_old(data: &[u8]) -> Result<ShxFont, ShxError> {
    if data.get(OLD_HEADER_LEN).copied() != Some(0x1A) {
        return Err(ShxError::Truncated);
    }
    let mut pos = OLD_HEADER_LEN + 1;
    let count = usize::from(u16_at(data, pos + 4).ok_or(ShxError::Truncated)?);
    pos += 6;
    // Capped by u16, so the index table itself can never be more than ~256 KiB; still check it
    // fits the file before trusting any entry.
    let table_end = pos.checked_add(count.checked_mul(4).ok_or(ShxError::Malformed)?).ok_or(ShxError::Malformed)?;
    if table_end > data.len() {
        return Err(ShxError::Malformed);
    }
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let e = pos + i * 4;
        let number = u16_at(data, e).ok_or(ShxError::Malformed)?;
        let len = usize::from(u16_at(data, e + 2).ok_or(ShxError::Malformed)?);
        entries.push((u32::from(number), len));
    }
    let mut shapes = BTreeMap::new();
    let mut body = table_end;
    for (number, len) in entries {
        let rec = data.get(body..body.checked_add(len).ok_or(ShxError::Malformed)?).ok_or(ShxError::Malformed)?;
        body += len;
        let name_len = rec.iter().position(|&b| b == 0).ok_or(ShxError::Malformed)?;
        shapes.insert(number, rec[name_len + 1..].to_vec());
    }
    // Shape 0 (old-format fonts only) carries the font's own above/below/mode instead of a glyph.
    let (above, below) = shapes.remove(&0).and_then(|v| Some((*v.first()?, *v.get(1)?))).unwrap_or((0, 0));
    Ok(ShxFont { above, below, shapes, wide_subshapes: false })
}

/// The `unifont 1.0` format: a `0x1A` sentinel, 6 reserved bytes, a nul-terminated font name,
/// five header bytes (`above`, `below`, `mode`, `encoding`, `embed`), a nul terminator, then
/// records back-to-back: `u16 number`, `u16 byte_len`, a nul-terminated name, then
/// `byte_len - name_len - 1` program bytes.
fn parse_unifont(data: &[u8]) -> Result<ShxFont, ShxError> {
    if data.get(UNIFONT_HEADER_LEN).copied() != Some(0x1A) {
        return Err(ShxError::Truncated);
    }
    let mut pos = UNIFONT_HEADER_LEN + 1 + 6;
    let name_len = data.get(pos..).ok_or(ShxError::Truncated)?.iter().position(|&b| b == 0).ok_or(ShxError::Truncated)?;
    pos += name_len + 1;
    let above = *data.get(pos).ok_or(ShxError::Truncated)?;
    let below = *data.get(pos + 1).ok_or(ShxError::Truncated)?;
    pos += 5 + 1; // above, below, mode, encoding, embed, then the 0x00 terminator.
    let mut shapes = BTreeMap::new();
    while pos < data.len() {
        let number = u32::from(u16_at(data, pos).ok_or(ShxError::Malformed)?);
        let byte_len = usize::from(u16_at(data, pos + 2).ok_or(ShxError::Malformed)?);
        pos += 4;
        let rec = data.get(pos..pos.checked_add(byte_len).ok_or(ShxError::Malformed)?).ok_or(ShxError::Malformed)?;
        let name_len = rec.iter().position(|&b| b == 0).ok_or(ShxError::Malformed)?;
        shapes.insert(number, rec[name_len + 1..].to_vec());
        pos += byte_len;
    }
    Ok(ShxFont { above, below, shapes, wide_subshapes: true })
}

/// The `bigfont 1.0` format: a `0x1A` sentinel, then `u16` index-entry size (must be `8`, the
/// only size cross-checked examples use), `u16` record count, `u16` lead-byte-range count, that
/// many `(u16 first, u16 last)` ranges (kept only as data — a character is looked up by its own
/// code point, not by re-deriving a code page's lead/trail split; see the module doc), then
/// `count` 8-byte `(u16 code, u16 byte_len, u32 absolute_offset)` index entries, each pointing
/// elsewhere in the file at a NUL-terminated name followed by `byte_len - name_len - 1` program
/// bytes. Record `0`'s program carries the font's own `above`/`below`, exactly as [`parse_old`]
/// and [`parse_unifont`] do for theirs.
fn parse_bigfont(data: &[u8]) -> Result<ShxFont, ShxError> {
    if data.get(BIGFONT_HEADER_LEN).copied() != Some(0x1A) {
        return Err(ShxError::Truncated);
    }
    let mut pos = BIGFONT_HEADER_LEN + 1;
    let entry_size = usize::from(u16_at(data, pos).ok_or(ShxError::Truncated)?);
    let count = usize::from(u16_at(data, pos + 2).ok_or(ShxError::Truncated)?);
    let range_count = usize::from(u16_at(data, pos + 4).ok_or(ShxError::Truncated)?);
    pos += 6;
    if range_count > MAX_BIGFONT_ENTRIES {
        return Err(ShxError::Malformed);
    }
    let ranges_end = pos.checked_add(range_count.checked_mul(4).ok_or(ShxError::Malformed)?).ok_or(ShxError::Malformed)?;
    if ranges_end > data.len() {
        return Err(ShxError::Malformed);
    }
    pos = ranges_end;
    // An index-entry size other than 8 bytes is a bigfont revision this reader doesn't know
    // the rest of the layout for (reported distinctly from a merely malformed table).
    if entry_size != 8 {
        return Err(ShxError::Unsupported);
    }
    if count > MAX_BIGFONT_ENTRIES {
        return Err(ShxError::Malformed);
    }
    let table_end = pos.checked_add(count.checked_mul(entry_size).ok_or(ShxError::Malformed)?).ok_or(ShxError::Malformed)?;
    if table_end > data.len() {
        return Err(ShxError::Malformed);
    }
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let e = pos + i * entry_size;
        let code = u16_at(data, e).ok_or(ShxError::Malformed)?;
        let len = usize::from(u16_at(data, e + 2).ok_or(ShxError::Malformed)?);
        let off = u32_at(data, e + 4).ok_or(ShxError::Malformed)?;
        entries.push((u32::from(code), len, usize::try_from(off).map_err(|_| ShxError::Malformed)?));
    }
    let mut shapes = BTreeMap::new();
    let mut above = 0u8;
    let mut below = 0u8;
    for (code, len, off) in entries {
        let rec = data.get(off..off.checked_add(len).ok_or(ShxError::Malformed)?).ok_or(ShxError::Malformed)?;
        let name_len = rec.iter().position(|&b| b == 0).ok_or(ShxError::Malformed)?;
        let body = rec.get(name_len + 1..).ok_or(ShxError::Malformed)?;
        if code == 0 {
            above = *body.first().unwrap_or(&0);
            below = *body.get(1).unwrap_or(&0);
        } else {
            shapes.insert(code, body.to_vec());
        }
    }
    Ok(ShxFont { above, below, shapes, wide_subshapes: true })
}

/// Unit vectors for the 16 vector directions a plain vector code (`code > 15`) draws in: index
/// `code & 0xF`, scaled by the vector's length nibble `(code >> 4) & 0xF`.
const VEC_X: [f64; 16] = [1.0, 1.0, 1.0, 0.5, 0.0, -0.5, -1.0, -1.0, -1.0, -1.0, -1.0, -0.5, 0.0, 0.5, 1.0, 1.0];
const VEC_Y: [f64; 16] = [0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, -0.5, -1.0, -1.0, -1.0, -1.0, -1.0, -0.5];

/// Decodes an octant arc's start octant / span / direction from its signed specification byte
/// (AutoCAD's "Special Codes Reference", codes 10/11): negative means clockwise.
fn octant_specs(b: i16) -> (f64, f64, bool) {
    let (ccw, b) = if b < 0 { (false, -b) } else { (true, b) };
    (f64::from((b >> 4) & 0xF), f64::from(b & 0xF), ccw)
}

/// Reads a code-10/11 "octant" byte as AutoCAD's signed-magnitude byte (bit 7 is the sign, not
/// two's complement).
fn signed_magnitude(b: u8) -> i16 {
    if b & 0x80 != 0 { -i16::from(b & 0x7F) } else { i16::from(b) }
}

/// A bounded interpreter for one SHX shape-code program (and whatever subshapes it calls): only
/// tracks the pen position, to compute advance width, not the strokes drawn.
struct Engine {
    stack: Vec<(f64, f64)>,
    steps: u32,
    wide: bool,
    x: f64,
    y: f64,
    vector_length: f64,
}

/// Why interpreting a shape program stopped partway: never surfaced beyond `None` to callers,
/// but kept as a distinct type so `run`'s `?` stays readable.
struct AdvanceError;

impl Engine {
    fn displace(&mut self, dx: f64, dy: f64) {
        self.x += dx * self.vector_length;
        self.y += dy * self.vector_length;
    }

    fn run(&mut self, shapes: &BTreeMap<u32, Vec<u8>>, number: u32, depth: u32) -> Result<(), AdvanceError> {
        if depth > MAX_SUBSHAPE_DEPTH {
            return Err(AdvanceError);
        }
        let Some(bytes) = shapes.get(&number) else { return Ok(()) };
        let mut i = 0usize;
        let mut skip_next = false;
        while let Some(&code) = bytes.get(i) {
            i += 1;
            self.steps = self.steps.checked_sub(1).ok_or(AdvanceError)?;
            match code {
                0 => break,
                1 | 2 => {}
                3 | 4 => {
                    let factor = *bytes.get(i).ok_or(AdvanceError)?;
                    i += 1;
                    if !skip_next && factor != 0 {
                        if code == 3 {
                            self.vector_length /= f64::from(factor);
                        } else {
                            self.vector_length *= f64::from(factor);
                        }
                    }
                }
                5 => {
                    if !skip_next {
                        if self.stack.len() >= MAX_STACK_DEPTH {
                            return Err(AdvanceError);
                        }
                        self.stack.push((self.x, self.y));
                    }
                }
                6 => {
                    if !skip_next {
                        let (x, y) = self.stack.pop().ok_or(AdvanceError)?;
                        self.x = x;
                        self.y = y;
                    }
                }
                7 => {
                    let sub = if self.wide {
                        let v = u16_at(bytes, i).ok_or(AdvanceError)?;
                        i += 2;
                        u32::from(v)
                    } else {
                        let v = *bytes.get(i).ok_or(AdvanceError)?;
                        i += 1;
                        u32::from(v)
                    };
                    if !skip_next {
                        self.run(shapes, sub, depth + 1)?;
                    }
                }
                8 => {
                    let dx = f64::from(*bytes.get(i).ok_or(AdvanceError)? as i8);
                    let dy = f64::from(*bytes.get(i + 1).ok_or(AdvanceError)? as i8);
                    i += 2;
                    if !skip_next {
                        self.displace(dx, dy);
                    }
                }
                9 => loop {
                    let x = *bytes.get(i).ok_or(AdvanceError)? as i8;
                    let y = *bytes.get(i + 1).ok_or(AdvanceError)? as i8;
                    i += 2;
                    if x == 0 && y == 0 {
                        break;
                    }
                    self.steps = self.steps.checked_sub(1).ok_or(AdvanceError)?;
                    if !skip_next {
                        self.displace(f64::from(x), f64::from(y));
                    }
                },
                10 => {
                    let radius = f64::from(*bytes.get(i).ok_or(AdvanceError)?);
                    let specs = signed_magnitude(*bytes.get(i + 1).ok_or(AdvanceError)?);
                    i += 2;
                    if !skip_next {
                        let (start_oct, mut span, ccw) = octant_specs(specs);
                        if span == 0.0 {
                            span = 8.0;
                        }
                        let start = (start_oct * 45.0).to_radians();
                        let sweep = (span * 45.0).to_radians();
                        let end = if ccw { start + sweep } else { start - sweep };
                        self.arc_delta(radius, start, end, ccw);
                    }
                }
                11 => {
                    let start_off = f64::from(*bytes.get(i).ok_or(AdvanceError)?);
                    let mut end_off = f64::from(*bytes.get(i + 1).ok_or(AdvanceError)?);
                    let radius = f64::from(u16_at(bytes, i + 2).ok_or(AdvanceError)?);
                    let specs = signed_magnitude(*bytes.get(i + 4).ok_or(AdvanceError)?);
                    i += 5;
                    if !skip_next {
                        if end_off == 0.0 {
                            end_off = 256.0;
                        }
                        let (start_oct, span, ccw) = octant_specs(specs);
                        let deg = 45.0 / 256.0;
                        let (start, end) = if ccw {
                            (start_oct * 45.0 + start_off * deg, (start_oct + span - 1.0) * 45.0 + end_off * deg)
                        } else {
                            (start_oct * 45.0 - start_off * deg, (start_oct - span + 1.0) * 45.0 - end_off * deg)
                        };
                        self.arc_delta(radius, start.to_radians(), end.to_radians(), ccw);
                    }
                }
                12 => {
                    let dx = f64::from(*bytes.get(i).ok_or(AdvanceError)? as i8);
                    let dy = f64::from(*bytes.get(i + 1).ok_or(AdvanceError)? as i8);
                    i += 3; // dx, dy, bulge: the bulge only curves the stroke, not its endpoint.
                    if !skip_next {
                        self.displace(dx, dy);
                    }
                }
                13 => loop {
                    let x = *bytes.get(i).ok_or(AdvanceError)? as i8;
                    let y = *bytes.get(i + 1).ok_or(AdvanceError)? as i8;
                    i += 2;
                    if x == 0 && y == 0 {
                        break;
                    }
                    i += 1; // bulge byte.
                    self.steps = self.steps.checked_sub(1).ok_or(AdvanceError)?;
                    if !skip_next {
                        self.displace(f64::from(x), f64::from(y));
                    }
                },
                14 => {
                    // Vertical-text flag: we only measure horizontal text, so (as AutoCAD does
                    // for a non-vertical style) skip just the next code's effect.
                    skip_next = true;
                    continue;
                }
                _ => {
                    let dir = usize::from(code & 0x0F);
                    let len = f64::from((code >> 4) & 0x0F);
                    if !skip_next {
                        self.displace(VEC_X[dir] * len, VEC_Y[dir] * len);
                    }
                }
            }
            skip_next = false;
        }
        Ok(())
    }

    /// Advances the pen by an arc's endpoint displacement only (its curve doesn't matter for an
    /// advance width): `radius` is in vector units (scaled by `self.vector_length` here, as
    /// AutoCAD scales both plain vectors and arc radii by it), `start`/`end` in radians.
    fn arc_delta(&mut self, radius: f64, start: f64, end: f64, ccw: bool) {
        let r = radius * self.vector_length;
        let p0 = (r * start.cos(), r * start.sin());
        let p1 = (r * end.cos(), r * end.sin());
        let (dx, dy) = if ccw { (p1.0 - p0.0, p1.1 - p0.1) } else { (p0.0 - p1.0, p0.1 - p1.1) };
        self.x += dx;
        self.y += dy;
    }
}

/// Bound on path points one glyph's outline may retain (CWE-400: a crafted shape program could
/// otherwise expand into far more geometry than its byte length suggests, since one arc
/// instruction samples several points): once hit, the glyph's drawable geometry is discarded
/// (its advance width, computed the same way regardless, is unaffected).
const MAX_GLYPH_POINTS: usize = 20_000;

/// A glyph's drawable vector/arc shape and advance width, both in the font's own vector units
/// (as [`ShxFont::advance_width`]; `above` units make one cap height).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShxGlyph {
    /// Open polyline strokes (never filled, like the built-in stroke font's): a shape's `push`
    /// (code 5) later `pop`ped (code 6), or its "pen up" code 2, ends whatever stroke the pen
    /// was drawing and starts a new one, since neither teleport draws a line.
    pub strokes: Vec<Vec<(f64, f64)>>,
    pub advance: f64,
}

impl ShxFont {
    /// The glyph's drawable shape: `None` when the font has no such shape or its program is
    /// malformed, the same conditions [`ShxFont::advance_width`] reports as `None`.
    pub fn glyph_outline(&self, number: u32) -> Option<ShxGlyph> {
        if !self.shapes.contains_key(&number) {
            return None;
        }
        let mut o = Outliner {
            stack: Vec::new(),
            steps: MAX_STEPS,
            wide: self.wide_subshapes,
            x: 0.0,
            y: 0.0,
            vector_length: 1.0,
            drawing: true,
            cur: Vec::new(),
            strokes: Vec::new(),
            points: 0,
            truncated: false,
        };
        o.run(&self.shapes, number, 0).ok()?;
        o.flush();
        Some(ShxGlyph { strokes: o.strokes, advance: o.x })
    }
}

/// A bounded interpreter for one SHX shape-code program (and whatever subshapes it calls) that
/// records the pen's path as open strokes, not just its final position (unlike [`Engine`]).
struct Outliner {
    stack: Vec<(f64, f64)>,
    steps: u32,
    wide: bool,
    x: f64,
    y: f64,
    vector_length: f64,
    /// Code 2 ("pen up") clears this until code 1 ("pen down"): displacement still moves the
    /// pen but is not recorded as a visible stroke.
    drawing: bool,
    cur: Vec<(f64, f64)>,
    strokes: Vec<Vec<(f64, f64)>>,
    points: usize,
    truncated: bool,
}

impl Outliner {
    fn ensure_started(&mut self) {
        if self.cur.is_empty() {
            self.emit(self.x, self.y);
        }
    }
    fn emit(&mut self, x: f64, y: f64) {
        if self.truncated {
            return;
        }
        if self.points >= MAX_GLYPH_POINTS {
            self.truncated = true;
            self.cur.clear();
            self.strokes.clear();
            return;
        }
        self.points += 1;
        self.cur.push((x, y));
    }
    /// Ends the open stroke, if any (it has nothing to connect to beyond this point).
    fn flush(&mut self) {
        if self.cur.len() > 1 {
            self.strokes.push(std::mem::take(&mut self.cur));
        } else {
            self.cur.clear();
        }
    }
    fn displace(&mut self, dx: f64, dy: f64) {
        if self.drawing {
            self.ensure_started();
        }
        self.x += dx * self.vector_length;
        self.y += dy * self.vector_length;
        if self.drawing {
            self.emit(self.x, self.y);
        }
    }
    /// Samples a circular arc's path (unlike [`Engine::arc_delta`], the whole curve, not just
    /// its endpoint displacement): a bounded number of segments so a crafted radius/sweep can't
    /// expand into unbounded points. `start`/`end` in radians.
    fn arc(&mut self, radius: f64, start: f64, end: f64) {
        if self.drawing {
            self.ensure_started();
        }
        let r = radius * self.vector_length;
        let cx = self.x - r * start.cos();
        let cy = self.y - r * start.sin();
        let sweep = end - start;
        if self.drawing {
            let steps = ((sweep.abs() / 10f64.to_radians()).ceil() as usize).clamp(1, 36);
            for i in 1..=steps {
                let t = start + sweep * (f64::from(i as u32) / f64::from(steps as u32));
                self.emit(cx + r * t.cos(), cy + r * t.sin());
            }
        }
        self.x = cx + r * end.cos();
        self.y = cy + r * end.sin();
    }

    fn run(&mut self, shapes: &BTreeMap<u32, Vec<u8>>, number: u32, depth: u32) -> Result<(), AdvanceError> {
        if depth > MAX_SUBSHAPE_DEPTH {
            return Err(AdvanceError);
        }
        let Some(bytes) = shapes.get(&number) else { return Ok(()) };
        let mut i = 0usize;
        let mut skip_next = false;
        while let Some(&code) = bytes.get(i) {
            i += 1;
            self.steps = self.steps.checked_sub(1).ok_or(AdvanceError)?;
            match code {
                0 => break,
                1 => {
                    if !skip_next {
                        self.drawing = true;
                    }
                }
                2 => {
                    if !skip_next {
                        self.flush();
                        self.drawing = false;
                    }
                }
                3 | 4 => {
                    let factor = *bytes.get(i).ok_or(AdvanceError)?;
                    i += 1;
                    if !skip_next && factor != 0 {
                        if code == 3 {
                            self.vector_length /= f64::from(factor);
                        } else {
                            self.vector_length *= f64::from(factor);
                        }
                    }
                }
                5 => {
                    if !skip_next {
                        if self.stack.len() >= MAX_STACK_DEPTH {
                            return Err(AdvanceError);
                        }
                        self.stack.push((self.x, self.y));
                    }
                }
                6 => {
                    if !skip_next {
                        let (x, y) = self.stack.pop().ok_or(AdvanceError)?;
                        self.flush();
                        self.x = x;
                        self.y = y;
                    }
                }
                7 => {
                    let sub = if self.wide {
                        let v = u16_at(bytes, i).ok_or(AdvanceError)?;
                        i += 2;
                        u32::from(v)
                    } else {
                        let v = *bytes.get(i).ok_or(AdvanceError)?;
                        i += 1;
                        u32::from(v)
                    };
                    if !skip_next {
                        self.run(shapes, sub, depth + 1)?;
                    }
                }
                8 => {
                    let dx = f64::from(*bytes.get(i).ok_or(AdvanceError)? as i8);
                    let dy = f64::from(*bytes.get(i + 1).ok_or(AdvanceError)? as i8);
                    i += 2;
                    if !skip_next {
                        self.displace(dx, dy);
                    }
                }
                9 => loop {
                    let x = *bytes.get(i).ok_or(AdvanceError)? as i8;
                    let y = *bytes.get(i + 1).ok_or(AdvanceError)? as i8;
                    i += 2;
                    if x == 0 && y == 0 {
                        break;
                    }
                    self.steps = self.steps.checked_sub(1).ok_or(AdvanceError)?;
                    if !skip_next {
                        self.displace(f64::from(x), f64::from(y));
                    }
                },
                10 => {
                    let radius = f64::from(*bytes.get(i).ok_or(AdvanceError)?);
                    let specs = signed_magnitude(*bytes.get(i + 1).ok_or(AdvanceError)?);
                    i += 2;
                    if !skip_next {
                        let (start_oct, mut span, ccw) = octant_specs(specs);
                        if span == 0.0 {
                            span = 8.0;
                        }
                        let start = (start_oct * 45.0).to_radians();
                        let sweep = (span * 45.0).to_radians();
                        let end = if ccw { start + sweep } else { start - sweep };
                        self.arc(radius, start, end);
                    }
                }
                11 => {
                    let start_off = f64::from(*bytes.get(i).ok_or(AdvanceError)?);
                    let mut end_off = f64::from(*bytes.get(i + 1).ok_or(AdvanceError)?);
                    let radius = f64::from(u16_at(bytes, i + 2).ok_or(AdvanceError)?);
                    let specs = signed_magnitude(*bytes.get(i + 4).ok_or(AdvanceError)?);
                    i += 5;
                    if !skip_next {
                        if end_off == 0.0 {
                            end_off = 256.0;
                        }
                        let (start_oct, span, ccw) = octant_specs(specs);
                        let deg = 45.0 / 256.0;
                        let (start, end) = if ccw {
                            (start_oct * 45.0 + start_off * deg, (start_oct + span - 1.0) * 45.0 + end_off * deg)
                        } else {
                            (start_oct * 45.0 - start_off * deg, (start_oct - span + 1.0) * 45.0 - end_off * deg)
                        };
                        self.arc(radius, start.to_radians(), end.to_radians());
                    }
                }
                12 => {
                    // dx, dy, then a bulge byte: only the straight endpoint is drawn (see the
                    // module doc's disclosed limitation), not the bulge's curvature.
                    let dx = f64::from(*bytes.get(i).ok_or(AdvanceError)? as i8);
                    let dy = f64::from(*bytes.get(i + 1).ok_or(AdvanceError)? as i8);
                    i += 3;
                    if !skip_next {
                        self.displace(dx, dy);
                    }
                }
                13 => loop {
                    let x = *bytes.get(i).ok_or(AdvanceError)? as i8;
                    let y = *bytes.get(i + 1).ok_or(AdvanceError)? as i8;
                    i += 2;
                    if x == 0 && y == 0 {
                        break;
                    }
                    i += 1; // bulge byte: curvature not drawn, as code 12 above.
                    self.steps = self.steps.checked_sub(1).ok_or(AdvanceError)?;
                    if !skip_next {
                        self.displace(f64::from(x), f64::from(y));
                    }
                },
                14 => {
                    // Vertical-text flag: as for Engine, we only lay text out horizontally, so
                    // (as AutoCAD does for a non-vertical style) skip just the next code's effect.
                    skip_next = true;
                    continue;
                }
                _ => {
                    let dir = usize::from(code & 0x0F);
                    let len = f64::from((code >> 4) & 0x0F);
                    if !skip_next {
                        self.displace(VEC_X[dir] * len, VEC_Y[dir] * len);
                    }
                }
            }
            skip_next = false;
        }
        Ok(())
    }
}

/// Resolves and parses a user-supplied `.shx`/`.shp` file by [`crate::TextFont::resolve`],
/// caching (or registering, for tests) its already-parsed font by file stem.
#[derive(Default)]
struct ShxDb {
    scanned: bool,
    /// File stem (lower-case) to its path, from the last directory scan.
    paths: std::collections::HashMap<String, PathBuf>,
    /// Already-parsed fonts (from disk, or [`register`]ed directly) by file stem.
    fonts: std::collections::HashMap<String, Arc<ShxFont>>,
}

/// Fonts cached in memory at once: a drawing naming many distinct SHX files can't grow this
/// without bound.
const MAX_CACHED_SHX_FONTS: usize = 256;
/// Largest SHX/SHP file this module will read: not an Autodesk file's typical size (tens of
/// KB), but bounded all the same against a misconfigured directory holding something huge.
const MAX_SHX_FILE_BYTES: u64 = 16 << 20;

fn lock() -> MutexGuard<'static, ShxDb> {
    static DB: OnceLock<Mutex<ShxDb>> = OnceLock::new();
    DB.get_or_init(|| Mutex::new(ShxDb::default())).lock().unwrap_or_else(PoisonError::into_inner)
}

/// Directories to search for `.shx`/`.shp` files: `CADCRAFT_SHX_DIRS`, semicolon- or
/// comma-separated (the same env-configured convention as `ttf`'s `CADCRAFT_FONTALT` /
/// `CADCRAFT_FONTFALLBACK`). CADCraft bundles no SHX file, so this is empty unless the user (or
/// the environment CADCraft runs in) sets it to a real directory of their own font files.
#[cfg(not(target_arch = "wasm32"))]
fn configured_dirs() -> Vec<PathBuf> {
    std::env::var("CADCRAFT_SHX_DIRS")
        .unwrap_or_default()
        .split([';', ','])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .take(64)
        .collect()
}
#[cfg(target_arch = "wasm32")]
fn configured_dirs() -> Vec<PathBuf> {
    Vec::new()
}

/// Scans [`configured_dirs`] for `.shx`/`.shp` files, by lower-case file stem; bounded against
/// a directory with an unreasonable number of entries (CWE-400).
fn scan() -> std::collections::HashMap<String, PathBuf> {
    let mut out = std::collections::HashMap::new();
    let mut stack = configured_dirs();
    let mut seen = 0usize;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 20_000 {
                return out;
            }
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let ext = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if !matches!(ext.as_str(), "shx" | "shp") {
                continue;
            }
            if let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()) {
                out.entry(stem).or_insert(p);
            }
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn read_file(path: &Path) -> Option<Vec<u8>> {
    if std::fs::metadata(path).ok()?.len() > MAX_SHX_FILE_BYTES {
        return None;
    }
    std::fs::read(path).ok()
}
#[cfg(target_arch = "wasm32")]
fn read_file(_path: &Path) -> Option<Vec<u8>> {
    None
}

/// Normalise a text style's font name ("ROMANS.SHX", "myshapes.shp") to a lookup key.
fn key(name: &str) -> String {
    let n = name.trim().to_ascii_lowercase();
    n.trim_end_matches(".shx").trim_end_matches(".shp").to_string()
}

/// The already-parsed SHX/SHP font named by a text style's font field, if one was [`register`]ed
/// or is found under [`configured_dirs`] and parses; `None` otherwise (never panics: a missing,
/// unreadable or malformed file is reported exactly like a font this module doesn't have).
pub fn find(name: &str) -> Option<Arc<ShxFont>> {
    let stem = key(name);
    if stem.is_empty() {
        return None;
    }
    let mut g = lock();
    if let Some(f) = g.fonts.get(&stem) {
        return Some(f.clone());
    }
    if !g.scanned {
        g.scanned = true;
        g.paths = scan();
    }
    let path = g.paths.get(&stem)?.clone();
    let bytes = read_file(&path)?;
    let font = Arc::new(parse(&bytes).ok()?);
    if g.fonts.len() < MAX_CACHED_SHX_FONTS {
        g.fonts.insert(stem, font.clone());
    }
    Some(font)
}

/// Register already-read SHX/SHP bytes under a name, taking priority over a disk scan: used by
/// this module's own tests (never a real Autodesk file) and available to embedding hosts (the
/// web has no file system to scan).
pub fn register(name: &str, bytes: &[u8]) -> Result<(), ShxError> {
    let font = parse(bytes)?;
    lock().fonts.insert(key(name), Arc::new(font));
    Ok(())
}

/// Draws (into `out`) and returns the advance of character `number` from `font` at `scale`
/// (font units to drawing units), if `font` defines it; `None` when it doesn't, so a caller can
/// fall back to another font (a linked big font) or the missing-glyph box. Shared by [`shape`]'s
/// primary-font and big-font lookups so neither duplicates the stroke-placement arithmetic.
fn draw_shx_char(out: &mut crate::Shaped, font: &ShxFont, number: u32, x: f64, scale: f64, wf: f64, shear: f64) -> Option<f64> {
    if !font.has_shape(number) {
        return None;
    }
    if let Some(g) = font.glyph_outline(number) {
        for st in g.strokes {
            let pts: Vec<cadcraft_geom::Vec2> = st
                .iter()
                .map(|&(gx, gy)| {
                    let gy = gy * scale;
                    cadcraft_geom::Vec2::new(x + gx * scale * wf + gy * shear, gy)
                })
                .collect();
            if pts.len() > 1 {
                out.strokes.push(pts);
            }
        }
    }
    Some(font.advance_width(number).map(|a| a * scale * wf).unwrap_or(0.0))
}

/// Shape one line in an SHX font: open vector/arc strokes (never filled, the same single-stroke
/// convention as the built-in stroke font), baseline at y = 0, x from 0, using the file's own
/// real glyph shapes and (through [`ShxFont::advance_width`]) its own real advance widths. A
/// character the primary font doesn't define is drawn from `big` (a text style's linked
/// `BIGFONT`, looked up by the character's own Unicode code point — see the module doc's
/// disclosed code-page-translation limitation) when it has one, else as the stroke font's
/// missing-glyph box (see the module doc for what else isn't covered).
pub fn shape(font: &ShxFont, big: Option<&ShxFont>, s: &str, height: f64, width_factor: f64, oblique: f64) -> crate::Shaped {
    let h = if height.is_finite() && height > 0.0 { height } else { 1.0 };
    let wf = if width_factor.is_finite() && width_factor.abs() > 1e-6 { width_factor } else { 1.0 };
    let shear = oblique.tan().clamp(-10.0, 10.0);
    let scale = h / f64::from(font.above).max(1.0);
    let big_scale = big.map(|b| h / f64::from(b.above).max(1.0));
    let mut out = crate::Shaped::default();
    let mut spans = Vec::new();
    let mut x = 0.0;
    for (c, under, over) in crate::decode_controls(s) {
        if crate::bidi::is_format_control(c) {
            continue;
        }
        let number = u32::from(c);
        let adv = draw_shx_char(&mut out, font, number, x, scale, wf, shear)
            .or_else(|| big.zip(big_scale).and_then(|(b, bs)| draw_shx_char(&mut out, b, number, x, bs, wf, shear)))
            .unwrap_or_else(|| {
                if c.is_whitespace() {
                    crate::char_advance(c) * h * wf
                } else {
                    crate::missing_glyph_box(&mut out, x, h, scale * wf);
                    crate::char_advance(c) * h * wf
                }
            });
        spans.push((x, x + adv, under, over));
        x += adv;
    }
    out.strokes.extend(crate::decorations(&spans, h));
    out.width = x;
    out
}

/// Width of one line set in an SHX font, from its own real advance widths
/// ([`ShxFont::advance_width`]) without building its outlines. As [`shape`], a character the
/// primary font doesn't define is measured from `big` when it has one.
pub fn width(font: &ShxFont, big: Option<&ShxFont>, s: &str, height: f64, width_factor: f64) -> f64 {
    let h = if height.is_finite() && height > 0.0 { height } else { 1.0 };
    let wf = if width_factor.is_finite() && width_factor.abs() > 1e-6 { width_factor } else { 1.0 };
    let scale = h / f64::from(font.above).max(1.0);
    let big_scale = big.map(|b| h / f64::from(b.above).max(1.0));
    crate::decode_controls(s)
        .iter()
        .filter(|(c, _, _)| !crate::bidi::is_format_control(*c))
        .map(|(c, _, _)| {
            let number = u32::from(*c);
            font.advance_width(number)
                .map(|a| a * scale * wf)
                .or_else(|| big.zip(big_scale).and_then(|(b, bs)| b.advance_width(number).map(|a| a * bs * wf)))
                .unwrap_or_else(|| crate::char_advance(*c) * h * wf)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal, synthetic "AutoCAD-86 shapes 1.0" file (never a real Autodesk one) with
    /// shape 0 (font header: above=6, below=2) and one glyph, `number`, whose program is `codes`.
    fn synth_old(number: u16, codes: &[u8]) -> Vec<u8> {
        let mut rec0 = b"0\0".to_vec(); // name "0", then the font-header bytes.
        rec0.extend_from_slice(&[6, 2, 0, 0]); // above, below, mode, terminator.
        let mut rec1 = b"A\0".to_vec();
        rec1.extend_from_slice(codes);

        let mut out = b"AutoCAD-86 shapes 1.0\r\n".to_vec();
        out.resize(OLD_HEADER_LEN, 0);
        out.push(0x1A);
        out.extend_from_slice(&0u16.to_le_bytes()); // first shape number.
        out.extend_from_slice(&number.to_le_bytes()); // last shape number.
        out.extend_from_slice(&2u16.to_le_bytes()); // count.
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        out.extend_from_slice(&number.to_le_bytes());
        out.extend_from_slice(&(rec1.len() as u16).to_le_bytes());
        out.extend_from_slice(&rec0);
        out.extend_from_slice(&rec1);
        out.extend_from_slice(b"EOF");
        out
    }

    #[test]
    fn unknown_signature_is_rejected() {
        assert_eq!(parse(b"not an shx file"), Err(ShxError::BadSignature));
        assert_eq!(parse(b""), Err(ShxError::BadSignature));
    }

    #[test]
    fn bigfont_header_without_the_sentinel_is_truncated_not_guessed() {
        // A bare signature, with no `0x1A` sentinel/table following it, is reported as
        // truncated, the same as a handful of bytes of any other container: it is never
        // guessed into a (wrong) font.
        assert_eq!(parse(b"AutoCAD-86 bigfont 1.0\r\n"), Err(ShxError::Truncated));
    }

    /// Builds a minimal, synthetic "AutoCAD-86 bigfont 1.0" file (never a real Autodesk one):
    /// one lead-byte range (informational only), shape 0 (font header: above=6, below=2) and
    /// one glyph at the 2-byte extended code `code`, whose program is `codes`.
    fn synth_bigfont(code: u16, codes: &[u8]) -> Vec<u8> {
        let mut rec0 = b"0\0".to_vec();
        rec0.extend_from_slice(&[6, 2]);
        let mut rec1 = b"BF\0".to_vec();
        rec1.extend_from_slice(codes);

        let mut out = b"AutoCAD-86 bigfont 1.0\r\n".to_vec();
        out.push(0x1A);
        out.extend_from_slice(&8u16.to_le_bytes()); // index entry size.
        out.extend_from_slice(&2u16.to_le_bytes()); // record count (header + one glyph).
        out.extend_from_slice(&1u16.to_le_bytes()); // one lead-byte range.
        out.extend_from_slice(&0xA1u16.to_le_bytes());
        out.extend_from_slice(&0xFEu16.to_le_bytes());
        // Records sit right after the two 8-byte index entries about to be written.
        let table_start = out.len() + 2 * 8;
        let off0 = table_start;
        let off1 = table_start + rec0.len();
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        out.extend_from_slice(&(off0 as u32).to_le_bytes());
        out.extend_from_slice(&code.to_le_bytes());
        out.extend_from_slice(&(rec1.len() as u16).to_le_bytes());
        out.extend_from_slice(&(off1 as u32).to_le_bytes());
        out.extend_from_slice(&rec0);
        out.extend_from_slice(&rec1);
        out
    }

    #[test]
    fn bigfont_round_trips_a_synthetic_cjk_glyph() {
        // A +4-unit-in-X vector at the double-byte code 0xA1A1 (a plausible GB2312/Big5-range
        // code, never a real Autodesk shape): header metrics and the glyph's real outline and
        // advance must come from the file, not a guess or an empty/fallback glyph.
        let data = synth_bigfont(0xA1A1, &[0x40, 0]);
        let font = parse(&data).expect("parses");
        assert_eq!(font.above, 6);
        assert_eq!(font.below, 2);
        assert!(font.has_shape(0xA1A1));
        assert!(!font.has_shape(0xA1A2));
        let g = font.glyph_outline(0xA1A1).expect("has an outline");
        assert_eq!(g.strokes, vec![vec![(0.0, 0.0), (4.0, 0.0)]]);
        assert_eq!(font.advance_width(0xA1A1), Some(4.0));
    }

    #[test]
    fn bigfont_subshape_reference_is_followed() {
        // A big font's subshape references are 2 bytes wide (`wide_subshapes`), like a
        // unifont's: code 7 followed by the little-endian subshape code, here calling a
        // +4-in-X subshape at code 2.
        let mut rec0 = b"0\0".to_vec();
        rec0.extend_from_slice(&[6, 2]);
        let mut sub = b"s\0".to_vec();
        sub.extend_from_slice(&[0x40, 0]);
        let mut main = b"A\0".to_vec();
        main.extend_from_slice(&[7, 2, 0, 0]); // subshape 2 (2 bytes, little-endian), then end.

        let mut out = b"AutoCAD-86 bigfont 1.0\r\n".to_vec();
        out.push(0x1A);
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&3u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        let table_start = out.len() + 3 * 8;
        let off0 = table_start;
        let off1 = off0 + rec0.len();
        let off2 = off1 + sub.len();
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        out.extend_from_slice(&(off0 as u32).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&(sub.len() as u16).to_le_bytes());
        out.extend_from_slice(&(off1 as u32).to_le_bytes());
        out.extend_from_slice(&0xA1A1u16.to_le_bytes());
        out.extend_from_slice(&(main.len() as u16).to_le_bytes());
        out.extend_from_slice(&(off2 as u32).to_le_bytes());
        out.extend_from_slice(&rec0);
        out.extend_from_slice(&sub);
        out.extend_from_slice(&main);

        let font = parse(&out).expect("parses");
        assert_eq!(font.advance_width(0xA1A1), Some(4.0));
    }

    #[test]
    fn bigfont_hostile_truncated_bytes_never_panic() {
        let full = synth_bigfont(0xA1A1, &[0x40, 0]);
        for n in 0..full.len() {
            let _ = parse(&full[..n]);
        }
        for n in 0..10 {
            let _ = parse(&vec![0u8; n]);
        }
    }

    #[test]
    fn bigfont_hostile_unknown_entry_size_is_unsupported_not_guessed() {
        let mut data = synth_bigfont(0xA1A1, &[0x40, 0]);
        // The entry-size field sits right after the sentinel (signature header + 1 byte).
        let pos = BIGFONT_HEADER_LEN + 1;
        data[pos..pos + 2].copy_from_slice(&4u16.to_le_bytes());
        assert_eq!(parse(&data), Err(ShxError::Unsupported));
    }

    #[test]
    fn bigfont_hostile_oversized_count_is_rejected_not_allocated() {
        let mut out = b"AutoCAD-86 bigfont 1.0\r\n".to_vec();
        out.push(0x1A);
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes()); // claims 65535 index entries.
        out.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(parse(&out), Err(ShxError::Malformed));
    }

    #[test]
    fn bigfont_hostile_out_of_bounds_offset_never_panics() {
        let mut data = synth_bigfont(0xA1A1, &[0x40, 0]);
        // Corrupt the first index entry's absolute offset (code, len, then the u32 offset) to
        // point far past the end of the file.
        let table_start = BIGFONT_HEADER_LEN + 1 + 6 + 4; // header fields + one range.
        let off_pos = table_start + 4;
        data[off_pos..off_pos + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(parse(&data), Err(ShxError::Malformed));
    }

    #[test]
    fn round_trips_a_synthetic_plain_vector_glyph() {
        // Direction 0 (code & 0xF == 0) is +X; length nibble 4 is 4 units. Code 0x40 then ends
        // (code 0): advance width should be exactly 4 font units, cap height (above) 6.
        let data = synth_old(b'A' as u16, &[0x40, 0]);
        let font = parse(&data).expect("parses");
        assert_eq!(font.above, 6);
        assert_eq!(font.below, 2);
        assert!(font.has_shape(u32::from(b'A')));
        assert!(!font.has_shape(u32::from(b'B')));
        assert_eq!(font.advance_width(u32::from(b'A')), Some(4.0));
    }

    #[test]
    fn displacement_and_scale_codes_affect_width() {
        // code 4 (multiply) by 2, then an 8,x,y displacement of (3,-1): advance = 3 * 2 = 6.
        let data = synth_old(b'A' as u16, &[4, 2, 8, 3, (-1i8) as u8, 0]);
        let font = parse(&data).expect("parses");
        assert_eq!(font.advance_width(u32::from(b'A')), Some(6.0));
    }

    #[test]
    fn subshape_reference_is_followed() {
        let mut rec0 = b"0\0".to_vec();
        rec0.extend_from_slice(&[6, 2, 0, 0]);
        let mut sub = b"s\0".to_vec();
        sub.extend_from_slice(&[0x40, 0]); // +4 in x.
        let mut main = b"A\0".to_vec();
        main.extend_from_slice(&[7, 2, 0]); // subshape 2, then end.

        let mut out = b"AutoCAD-86 shapes 1.1\r\n".to_vec();
        out.resize(OLD_HEADER_LEN, 0);
        out.push(0x1A);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(b'A' as u16).to_le_bytes());
        out.extend_from_slice(&3u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&(sub.len() as u16).to_le_bytes());
        out.extend_from_slice(&(b'A' as u16).to_le_bytes());
        out.extend_from_slice(&(main.len() as u16).to_le_bytes());
        out.extend_from_slice(&rec0);
        out.extend_from_slice(&sub);
        out.extend_from_slice(&main);
        out.extend_from_slice(b"EOF");

        let font = parse(&out).expect("parses");
        assert_eq!(font.advance_width(u32::from(b'A')), Some(4.0));
    }

    #[test]
    fn hostile_truncated_bytes_never_panic() {
        let full = synth_old(b'A' as u16, &[0x40, 0]);
        for n in 0..full.len() {
            let _ = parse(&full[..n]);
        }
        for n in 0..10 {
            let _ = parse(&vec![0u8; n]);
        }
    }

    #[test]
    fn hostile_oversized_count_is_rejected_not_allocated() {
        let mut out = b"AutoCAD-86 shapes 1.0\r\n".to_vec();
        out.resize(OLD_HEADER_LEN, 0);
        out.push(0x1A);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes()); // claims 65535 index entries.
        assert_eq!(parse(&out), Err(ShxError::Malformed));
    }

    #[test]
    fn hostile_self_referencing_subshape_does_not_loop_forever() {
        let mut rec0 = b"0\0".to_vec();
        rec0.extend_from_slice(&[6, 2, 0, 0]);
        let mut main = b"A\0".to_vec();
        main.extend_from_slice(&[7, b'A', 0]); // calls itself.

        let mut out = b"AutoCAD-86 shapes 1.0\r\n".to_vec();
        out.resize(OLD_HEADER_LEN, 0);
        out.push(0x1A);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(b'A' as u16).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        out.extend_from_slice(&(b'A' as u16).to_le_bytes());
        out.extend_from_slice(&(main.len() as u16).to_le_bytes());
        out.extend_from_slice(&rec0);
        out.extend_from_slice(&main);
        out.extend_from_slice(b"EOF");

        let font = parse(&out).expect("parses");
        // Bounded recursion: reports no usable width rather than looping or overflowing a stack.
        assert_eq!(font.advance_width(u32::from(b'A')), None);
    }

    #[test]
    fn hostile_unbalanced_pop_never_panics() {
        let data = synth_old(b'A' as u16, &[6, 0]); // pop with nothing pushed.
        let font = parse(&data).expect("parses");
        assert_eq!(font.advance_width(u32::from(b'A')), None);
    }

    #[test]
    fn unifont_container_round_trips() {
        let mut out = b"AutoCAD-86 unifont 1.0\r\n".to_vec();
        out.resize(UNIFONT_HEADER_LEN, 0);
        out.push(0x1A);
        out.extend_from_slice(&[0u8; 6]);
        out.extend_from_slice(b"TestFont\0");
        out.extend_from_slice(&[6, 2, 0, 0, 0, 0]); // above, below, mode, encoding, embed, term.
        let mut rec = b"A\0".to_vec();
        rec.extend_from_slice(&[0x40, 0]);
        out.extend_from_slice(&(u32::from(b'A') as u16).to_le_bytes());
        out.extend_from_slice(&(rec.len() as u16).to_le_bytes());
        out.extend_from_slice(&rec);

        let font = parse(&out).expect("parses");
        assert_eq!(font.above, 6);
        assert_eq!(font.advance_width(u32::from(b'A')), Some(4.0));
    }

    #[test]
    fn octant_arc_endpoint_is_a_quarter_turn() {
        // A 90-degree (2-octant) counter-clockwise arc of radius 4 starting due east ends due
        // north of the arc's centre, i.e. the pen moves (-4, +4) from its start.
        let data = synth_old(b'A' as u16, &[10, 4, 2, 0]);
        let font = parse(&data).expect("parses");
        let w = font.advance_width(u32::from(b'A')).expect("some width");
        assert!((w - -4.0).abs() < 1e-9, "{w}");
    }

    #[test]
    fn glyph_outline_draws_a_real_line_segment_not_a_fallback_box() {
        // Same glyph as `round_trips_a_synthetic_plain_vector_glyph`: a single +X vector of
        // length 4. The outline must be one real 2-point stroke from (0,0) to (4,0), not empty.
        let data = synth_old(b'A' as u16, &[0x40, 0]);
        let font = parse(&data).expect("parses");
        let g = font.glyph_outline(u32::from(b'A')).expect("has an outline");
        assert_eq!(g.strokes, vec![vec![(0.0, 0.0), (4.0, 0.0)]]);
        assert_eq!(g.advance, 4.0);
    }

    #[test]
    fn glyph_outline_samples_a_real_arc_not_just_its_endpoint() {
        // The same 90-degree arc as `octant_arc_endpoint_is_a_quarter_turn`: its outline must
        // have more than the two endpoints (a real curve), and every sampled point must sit on
        // the circle of radius 4 around the arc's centre.
        let data = synth_old(b'A' as u16, &[10, 4, 2, 0]);
        let font = parse(&data).expect("parses");
        let g = font.glyph_outline(u32::from(b'A')).expect("has an outline");
        assert_eq!(g.strokes.len(), 1);
        let pts = &g.strokes[0];
        assert!(pts.len() > 2, "a sampled arc, not just two endpoints: {pts:?}");
        // Arc starts due east of its centre at (0,0): the pen starts there, so the centre is
        // 4 units west of the first point, i.e. at (-4, 0).
        for &(x, y) in pts {
            let r = ((x - -4.0).powi(2) + y.powi(2)).sqrt();
            assert!((r - 4.0).abs() < 1e-6, "({x},{y}) off the radius-4 circle: r={r}");
        }
        let (lx, ly) = *pts.last().expect("endpoint");
        assert!((lx - -4.0).abs() < 1e-9 && (ly - 4.0).abs() < 1e-9, "({lx},{ly})");
    }

    #[test]
    fn pen_up_code_splits_the_outline_into_two_strokes() {
        // Draw +4 in X (pen down, the default), lift the pen (code 2), move +4 in Y without
        // drawing, put the pen down again (code 1) and draw +4 in X again: two disjoint strokes.
        let data = synth_old(b'A' as u16, &[0x40, 2, 0x44, 1, 0x40, 0]);
        let font = parse(&data).expect("parses");
        let g = font.glyph_outline(u32::from(b'A')).expect("has an outline");
        assert_eq!(g.strokes, vec![vec![(0.0, 0.0), (4.0, 0.0)], vec![(4.0, 4.0), (8.0, 4.0)]]);
        assert_eq!(g.advance, 8.0);
    }

    #[test]
    fn push_pop_splits_the_outline_at_the_teleport() {
        // Push, draw +4 in X, pop (back to the pushed origin): the pen teleports back, so the
        // pre-pop drawing and whatever comes after are two different strokes, not joined.
        let mut rec0 = b"0\0".to_vec();
        rec0.extend_from_slice(&[6, 2, 0, 0]);
        let mut main = b"A\0".to_vec();
        main.extend_from_slice(&[5, 0x40, 6, 0x44, 0]); // push; +4 x; pop; +4 y; end.
        let mut out = b"AutoCAD-86 shapes 1.0".to_vec();
        out.resize(OLD_HEADER_LEN, 0);
        out.push(0x1A);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(b'A' as u16).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        out.extend_from_slice(&(b'A' as u16).to_le_bytes());
        out.extend_from_slice(&(main.len() as u16).to_le_bytes());
        out.extend_from_slice(&rec0);
        out.extend_from_slice(&main);
        out.extend_from_slice(b"EOF");

        let font = parse(&out).expect("parses");
        let g = font.glyph_outline(u32::from(b'A')).expect("has an outline");
        assert_eq!(g.strokes, vec![vec![(0.0, 0.0), (4.0, 0.0)], vec![(0.0, 0.0), (0.0, 4.0)]]);
        assert_eq!(g.advance, 0.0); // popped back to the origin before the final +4 y.
    }

    #[test]
    fn missing_or_malformed_glyph_outline_is_none_not_a_panic() {
        let data = synth_old(b'A' as u16, &[0x40, 0]);
        let font = parse(&data).expect("parses");
        assert!(font.glyph_outline(u32::from(b'B')).is_none());
        // Unbalanced pop (no matching push): None, not a panic, same as `advance_width`.
        let data2 = synth_old(b'A' as u16, &[6, 0]);
        let font2 = parse(&data2).expect("parses");
        assert!(font2.glyph_outline(u32::from(b'A')).is_none());
    }

    #[test]
    fn shape_draws_real_outline_strokes_and_a_different_width_than_truetype() {
        // A 4-unit-wide glyph in a font whose cap height ("above") is 8 units: at text height
        // 8, the glyph should be a real 2-point stroke scaled to width 4 (not a missing-glyph
        // box, not empty).
        let mut rec0 = b"0\0".to_vec();
        rec0.extend_from_slice(&[8, 2, 0, 0]); // above = 8.
        let mut rec1 = b"A\0".to_vec();
        rec1.extend_from_slice(&[0x40, 0]); // +4 in X.
        let mut data = b"AutoCAD-86 shapes 1.0".to_vec();
        data.resize(OLD_HEADER_LEN, 0);
        data.push(0x1A);
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(b'A' as u16).to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        data.extend_from_slice(&(b'A' as u16).to_le_bytes());
        data.extend_from_slice(&(rec1.len() as u16).to_le_bytes());
        data.extend_from_slice(&rec0);
        data.extend_from_slice(&rec1);
        data.extend_from_slice(b"EOF");
        let font = parse(&data).expect("parses");

        let sh = shape(&font, None, "A", 8.0, 1.0, 0.0);
        assert_eq!(sh.strokes, vec![vec![cadcraft_geom::Vec2::new(0.0, 0.0), cadcraft_geom::Vec2::new(4.0, 0.0)]]);
        assert!((sh.width - 4.0).abs() < 1e-9);
        assert!((width(&font, None, "A", 8.0, 1.0) - sh.width).abs() < 1e-9);

        // A character this font doesn't define draws the stroke font's missing-glyph box, not
        // nothing: real fallback geometry, never a silent drop.
        let sh2 = shape(&font, None, "Z", 8.0, 1.0, 0.0);
        assert!(!sh2.strokes.is_empty(), "missing-glyph box expected");
    }

    #[test]
    fn find_and_register_never_panic_on_a_missing_or_hostile_file() {
        assert!(find("romans.shx").is_none(), "no CADCRAFT_SHX_DIRS configured in tests");
        assert!(find("").is_none());
        assert!(register("test-hostile.shx", b"not an shx file").is_err());
        assert!(find("test-hostile.shx").is_none());
    }

    #[test]
    fn register_makes_a_font_findable_by_several_name_spellings() {
        let data = synth_old(b'A' as u16, &[0x40, 0]);
        register("cadcraft-shx-test-roundtrip.shx", &data).expect("registers");
        let f1 = find("cadcraft-shx-test-roundtrip.shx").expect("found by exact name");
        let f2 = find("CADCRAFT-SHX-TEST-ROUNDTRIP.SHX").expect("found case-insensitively");
        let f3 = find("cadcraft-shx-test-roundtrip").expect("found without the extension");
        assert_eq!(f1.advance_width(u32::from(b'A')), Some(4.0));
        assert_eq!(f2.advance_width(u32::from(b'A')), Some(4.0));
        assert_eq!(f3.advance_width(u32::from(b'A')), Some(4.0));
    }
}
