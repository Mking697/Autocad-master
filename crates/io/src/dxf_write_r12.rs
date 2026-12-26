//! Drawing → genuine AutoCAD R12 (AC1009) ASCII DXF.
//!
//! R12 predates the AC1013 (R13) format break that introduced subclass (`100`) markers,
//! mandatory object handles and the `OBJECTS`/`CLASSES` sections, so this is a deliberately
//! separate, structurally different writer rather than a version gate inside [`crate::dxf_write`]
//! (whose tag shapes are all built around that later structure). Reusing the generic writer and
//! merely omitting a few groups would still emit `100` subclass markers and `330` owner-handle
//! groups no R12 reader expects.
//!
//! The *binary* DXF encoding (group code + value as bytes instead of text pairs) is a separate
//! concern from this structural break: both pre- and post-R13 binary DXF wrap the same flat
//! group-code/value stream [`cadcraft_dxf::write_binary`] already encodes for every other
//! version, so [`write_r12_binary`] reuses it directly over this writer's logical R12 output
//! rather than a second, duplicated encoder.
//!
//! # What this writer supports
//! - Entities: LINE, POINT, CIRCLE, ARC, TEXT, POLYLINE (model space only) and INSERT, with their
//!   referenced block definitions (bounded, cycle-safe traversal).
//! - LWPOLYLINE degrades to POLYLINE + VERTEX + SEQEND: LWPOLYLINE itself was introduced in
//!   AutoCAD R14, so no R12 reader knows it (DXF Reference, "LWPOLYLINE").
//! - MTEXT degrades to one TEXT entity per line: R12 has no MTEXT (introduced AC1013/R13). The
//!   formatting codes (`\P`, `{\fArial|b1;...}`, `\S1/2;`…) are stripped to plain text with
//!   [`cadcraft_fonts::plain_mtext`] — the same helper the DXF *reader* already uses to show an
//!   unsupported-version MTEXT as read-only plain text — and each resulting line becomes its own
//!   TEXT at the matching row/column of the original attachment point, stepped down the MTEXT's
//!   own line pitch (`height * line_spacing * 5/3`, the same pitch this crate's own layout code
//!   already uses for "at least" line spacing) along its rotation. A purely visual approximation,
//!   not a lossless round-trip: inline formatting, per-run colour, width/columns are lost, and
//!   per-line horizontal centring is left to the TEXT reader's own alignment groups (`72`/`73`),
//!   exactly as every other aligned TEXT this writer emits.
//! - ELLIPSE degrades to a POLYLINE approximation: R12 has no ELLIPSE (introduced AC1013/R13).
//!   Tessellated with [`cadcraft_geom::Ellipse::tessellate`] — the same ellipse-flattening helper
//!   [`cadcraft_render`]'s clip path and the constraint solver's shape model already reuse rather
//!   than a second, duplicated tessellation — at a tolerance scaled to the ellipse's own size, so
//!   a degenerate (zero-radius or non-finite) ellipse still bounds to a handful of coincident
//!   points instead of a runaway vertex count. A full ellipse closes the POLYLINE (`70` bit 1) and
//!   drops the tessellator's duplicated closing vertex; a trimmed elliptical arc stays open.
//! - DIMENSION: linear (rotated/horizontal/vertical), aligned, radius and diameter dimensions are
//!   written, using the real group codes the genuine AutoCAD Release 12 DXF Reference lists for
//!   DIMENSION (`2`, `3`, `10`/`20`/`30`, `11`/`21`/`31`, `70`, `1`, `13`/`23`/`33`, `14`/`24`/`34`,
//!   `15`/`25`/`35`, `40`, `50`, `53`). Group `70`'s bit `32` is never set: later editions of the
//!   same Reference say that bit is "always set in R13 and later releases", implying it postdates
//!   R12. The pseudo-block (group `2`) that would hold the dimension's rendered picture (arrows,
//!   lines, text glyphs) is written empty rather than generated — see [`dimension_to_r12`]'s own
//!   doc comment. Angular (2-line and 3-point), ordinate and arc-length dimensions are left out
//!   entirely rather than guessed at.
//! - Colour is ACI only (`62`): a true-colour (24-bit) value is mapped to its nearest ACI index
//!   with [`Color::to_aci`] (true colour itself did not exist before AutoCAD 2004).
//! - No object handles (`5`/`330`), no XDATA, no extension dictionaries, no plot styles, no
//!   lineweights, no transparency: none of these existed in R12. A hostile or unusual drawing
//!   that uses them simply has those properties omitted from the R12 file; it is never rejected
//!   and never panics.
//!
//! # What is left out (documented, not silently approximated)
//! - Paper space / layouts: R12 has no layout tabs (introduced in AC1015/R2000); only model space
//!   is written.
//! - Angular (2-line and 3-point), ordinate and arc-length dimensions, and the DIMENSION
//!   pseudo-block's own rendered geometry (arrows, extension lines, text glyphs) — see the
//!   DIMENSION bullet above and [`dimension_to_r12`].
//! - Any entity kind besides the ones above (HATCH, SPLINE, 3D solids, images, tables, leaders,
//!   multileaders, tolerances, viewports…) is left out of the file. Most either postdate R12 or
//!   have no R12-era equivalent CADCraft can degrade to.
//! - Attributes on block references (ATTRIB) are left out; only the reference's own geometry (its
//!   block) is written.
//! - Dimension, UCS, VIEW and VPORT tables are not written: nothing in the supported entity set
//!   refers to them, and R12 readers default them when absent.
#![allow(clippy::too_many_lines)]

use cadcraft_color::Color;
use cadcraft_doc::{Common, DimKind, Dimension, Drawing, Entity, EntityKind, MAX_BLOCK_DEPTH};
use cadcraft_dxf::Tag;
use cadcraft_geom::Vec3;

/// Largest number of blocks written to a R12 file, so a drawing with a pathological number of
/// block definitions (hostile or just huge) cannot make this allocate without bound.
const MAX_BLOCKS: usize = 1 << 16;

struct W {
    t: Vec<Tag>,
}

impl W {
    fn s(&mut self, c: i32, v: impl Into<String>) {
        self.t.push(Tag::s(c, v));
    }
    fn f(&mut self, c: i32, v: f64) {
        self.t.push(Tag::f(c, v));
    }
    fn i(&mut self, c: i32, v: i64) {
        self.t.push(Tag::i(c, v));
    }
    fn p(&mut self, c: i32, p: Vec3) {
        self.f(c, p.x);
        self.f(c + 10, p.y);
        self.f(c + 20, p.z);
    }
}

/// The drawing's genuine R12 structure as a flat DXF group-code stream, before it is encoded
/// either as ASCII text pairs ([`write_r12`]) or as binary DXF bytes ([`write_r12_binary`]): R12
/// predates the AC1013 structure break but not the binary DXF *encoding* itself (DXF Reference,
/// "Binary DXF Files" — the group-code/value byte layout, not the section/entity structure, is
/// what differs between binary and ASCII). Both callers share this one logical builder so the
/// two encodings can never drift apart entity-by-entity.
fn tags(d: &Drawing) -> Vec<Tag> {
    let mut w = W { t: Vec::new() };
    header(&mut w, d);
    tables(&mut w, d);
    let blocks = used_blocks(d);
    write_blocks_section(&mut w, d, &blocks);
    w.s(0, "SECTION");
    w.s(2, "ENTITIES");
    for e in d.model.iter() {
        entity(&mut w, d, e);
    }
    w.s(0, "ENDSEC");
    w.s(0, "EOF");
    w.t
}

/// The drawing as genuine R12 ASCII DXF (`$ACADVER` `AC1009`).
pub fn write_r12(d: &Drawing) -> String {
    cadcraft_dxf::write_ascii(&tags(d))
}

/// The drawing as genuine R12 *binary* DXF (`$ACADVER` `AC1009`): the same logical
/// section/entity stream as [`write_r12`], encoded with [`cadcraft_dxf::write_binary`]'s
/// group-code/value byte layout instead of ASCII text pairs. R12 predates UTF-8 text in DXF
/// (introduced R2007), so text is always escaped (`utf8=false`), exactly as [`write_r12`] does.
pub fn write_r12_binary(d: &Drawing) -> Vec<u8> {
    cadcraft_dxf::write_binary(&tags(d), false)
}

fn header(w: &mut W, d: &Drawing) {
    w.s(0, "SECTION");
    w.s(2, "HEADER");
    w.s(9, "$ACADVER");
    w.s(1, "AC1009");
    w.s(9, "$INSBASE");
    w.p(10, Vec3::ZERO);
    let ext = d.extents(&cadcraft_doc::Space::Model);
    let (lo, hi) = if ext.is_empty() { (Vec3::ZERO, Vec3::ZERO) } else { (ext.min.to3(0.0), ext.max.to3(0.0)) };
    w.s(9, "$EXTMIN");
    w.p(10, lo);
    w.s(9, "$EXTMAX");
    w.p(10, hi);
    w.s(9, "$LIMMIN");
    w.f(10, lo.x);
    w.f(20, lo.y);
    w.s(9, "$LIMMAX");
    w.f(10, hi.x);
    w.f(20, hi.y);
    w.s(0, "ENDSEC");
}

/// LTYPE, LAYER and STYLE tables (R12 readers default VIEW/UCS/VPORT/DIMSTYLE when absent, and
/// nothing this writer emits refers to them).
fn tables(w: &mut W, d: &Drawing) {
    w.s(0, "SECTION");
    w.s(2, "TABLES");

    w.s(0, "TABLE");
    w.s(2, "LTYPE");
    w.i(70, i64::try_from(d.linetypes.len()).unwrap_or(i64::MAX));
    for lt in &d.linetypes {
        // ByLayer/ByBlock are pseudo-linetypes CADCraft never looks up by name in the LTYPE
        // table; AutoCAD itself never writes them as real table records either.
        if lt.name.eq_ignore_ascii_case("bylayer") || lt.name.eq_ignore_ascii_case("byblock") {
            continue;
        }
        w.s(0, "LTYPE");
        w.s(2, &lt.name);
        w.i(70, 0);
        w.s(3, &lt.description);
        w.i(72, 65);
        w.i(73, i64::try_from(lt.pattern.len()).unwrap_or(0));
        w.f(40, lt.pattern_length());
        for dash in &lt.pattern {
            w.f(49, dash.length);
        }
    }
    w.s(0, "ENDTAB");

    w.s(0, "TABLE");
    w.s(2, "LAYER");
    w.i(70, i64::try_from(d.layers.len()).unwrap_or(i64::MAX));
    for l in &d.layers {
        w.s(0, "LAYER");
        w.s(2, &l.name);
        let flags = if l.frozen { 1 } else { 0 };
        w.i(70, flags);
        // R12 has no "off" flag bit of its own: a layer is turned off by writing its colour
        // negated (DXF Reference, LAYER group 62), the same trick AutoCAD itself still uses.
        let aci = l.color.to_aci().clamp(1, 255);
        w.i(62, i64::from(if l.on { aci } else { -aci }));
        w.s(6, &l.linetype);
    }
    w.s(0, "ENDTAB");

    w.s(0, "TABLE");
    w.s(2, "STYLE");
    w.i(70, i64::try_from(d.text_styles.len().max(1)).unwrap_or(1));
    for st in &d.text_styles {
        w.s(0, "STYLE");
        w.s(2, &st.name);
        w.i(70, 0);
        w.f(40, st.height.max(0.0));
        w.f(41, if st.width_factor > 0.0 { st.width_factor } else { 1.0 });
        w.f(50, st.oblique);
        w.i(71, 0);
        w.f(42, if st.height > 0.0 { st.height } else { 2.5 });
        // R12 has no TrueType style flag; every style is a font file name, and CADCraft's own
        // stroke font (never a real AutoCAD asset) has no `.shx` of its own, so it stands in
        // for whatever face is named.
        w.s(3, "txt.shx");
        w.s(4, "");
    }
    w.s(0, "ENDTAB");

    w.s(0, "ENDSEC");
}

/// Every block name a model-space (or nested) INSERT refers to, bounded and cycle-safe: a
/// hostile or malformed drawing's INSERT chain cannot make this loop forever or explode in size.
fn used_blocks(d: &Drawing) -> Vec<String> {
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut queue: Vec<(String, usize)> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Insert(i) => Some((i.block.clone(), 0)),
            _ => None,
        })
        .collect();
    while let Some((name, depth)) = queue.pop() {
        if seen.len() >= MAX_BLOCKS || depth >= MAX_BLOCK_DEPTH || !seen.insert(name.clone()) {
            continue;
        }
        let Some(b) = d.block(&name) else { continue };
        for e in b.entities.iter() {
            if let EntityKind::Insert(i) = &e.kind {
                queue.push((i.block.clone(), depth + 1));
            }
        }
    }
    seen.into_iter().collect()
}

fn write_blocks_section(w: &mut W, d: &Drawing, names: &[String]) {
    w.s(0, "SECTION");
    w.s(2, "BLOCKS");
    for name in names {
        let Some(b) = d.block(name) else { continue };
        w.s(0, "BLOCK");
        w.s(8, "0");
        w.s(2, &b.name);
        w.i(70, 0);
        w.p(10, b.base);
        w.s(3, &b.name);
        w.s(1, "");
        for e in b.entities.iter() {
            entity(w, d, e);
        }
        w.s(0, "ENDBLK");
        w.s(8, "0");
    }
    w.s(0, "ENDSEC");
}

/// An entity's ACI colour (`62`), when it isn't ByLayer: R12 has no true colour, lineweight,
/// transparency or named plot style, so none of those [`Common`] fields are written at all.
fn color_and_layer(w: &mut W, c: &Common) {
    w.s(8, &c.layer);
    if !c.linetype.eq_ignore_ascii_case("bylayer") {
        w.s(6, &c.linetype);
    }
    match c.color {
        Color::ByLayer => {}
        other => w.i(62, i64::from(other.to_aci())),
    }
}

/// One TEXT entity's groups, shared by real `EntityKind::Text` entities and by each line an
/// MTEXT degrades into, so both paths agree on truncation and alignment-group rules.
fn write_text(w: &mut W, common: &Common, t: &cadcraft_doc::Text) {
    w.s(0, "TEXT");
    color_and_layer(w, common);
    w.p(10, t.insert);
    w.f(40, t.height.max(0.0));
    // A 255-byte cap matches the limit a single DXF string group can hold at all.
    let cut = t.value.char_indices().map(|(i, c)| i + c.len_utf8()).take_while(|end| *end <= 255).last().unwrap_or(0);
    w.s(1, t.value.get(..cut).unwrap_or_default());
    if t.rotation != 0.0 {
        w.f(50, t.rotation.to_degrees());
    }
    if (t.width_factor - 1.0).abs() > 1e-12 {
        w.f(41, t.width_factor);
    }
    if t.oblique != 0.0 {
        w.f(51, t.oblique.to_degrees());
    }
    if !t.style.trim().is_empty() && !t.style.eq_ignore_ascii_case("standard") {
        w.s(7, &t.style);
    }
    let halign = match t.halign {
        cadcraft_doc::HAlign::Left => 0,
        cadcraft_doc::HAlign::Center => 1,
        cadcraft_doc::HAlign::Right => 2,
        cadcraft_doc::HAlign::Aligned => 3,
        cadcraft_doc::HAlign::Middle => 4,
        cadcraft_doc::HAlign::Fit => 5,
    };
    let valign = match t.valign {
        cadcraft_doc::VAlign::Baseline => 0,
        cadcraft_doc::VAlign::Bottom => 1,
        cadcraft_doc::VAlign::Middle => 2,
        cadcraft_doc::VAlign::Top => 3,
    };
    if halign != 0 {
        w.i(72, halign);
    }
    if valign != 0 {
        w.i(73, valign);
    }
    if halign != 0 || valign != 0 {
        w.p(11, t.align_pt.unwrap_or(t.insert));
    }
}

/// Largest number of TEXT entities one degraded MTEXT can expand into, so a hostile or merely
/// huge MTEXT (megabytes of content, or content that is mostly `\P` paragraph breaks) cannot
/// make this allocate or emit an unbounded number of entities.
const MAX_MTEXT_LINES: usize = 10_000;

/// MTEXT degraded to one TEXT entity per plain-text line: R12 (AC1009) predates MTEXT, which
/// AutoCAD introduced in R13. See the module doc comment for the approximation this makes
/// (formatting lost, horizontal centring left to the TEXT alignment groups).
fn mtext_to_r12_text(w: &mut W, common: &Common, t: &cadcraft_doc::MText) {
    let plain = cadcraft_fonts::plain_mtext(&t.contents);
    let lines: Vec<&str> = plain.lines().take(MAX_MTEXT_LINES).collect();
    if lines.is_empty() {
        return;
    }
    let height = if t.height.is_finite() { t.height.max(0.0) } else { 0.0 };
    let spacing = if t.line_spacing.is_finite() && t.line_spacing > 0.0 { t.line_spacing } else { 1.0 };
    let pitch = height * spacing * 5.0 / 3.0;
    let n = lines.len();
    let total_height = height + (n.saturating_sub(1) as f64) * pitch;
    let rotation = if t.rotation.is_finite() { t.rotation } else { 0.0 };
    // The axis lines step down along, perpendicular to the text direction and rotated with it
    // ((0, -1) when `rotation` is zero, i.e. straight down in an unrotated MTEXT).
    let down = Vec3::new(rotation.sin(), -rotation.cos(), 0.0);
    let attach = t.attach.clamp(1, 9) - 1;
    let row = attach / 3;
    let col = attach % 3;
    let top_offset = match row {
        0 => 0.0,
        1 => -total_height / 2.0,
        _ => -total_height,
    };
    let halign = match col {
        0 => cadcraft_doc::HAlign::Left,
        1 => cadcraft_doc::HAlign::Center,
        _ => cadcraft_doc::HAlign::Right,
    };
    for (i, line) in lines.iter().enumerate() {
        let pos = t.insert + down * (top_offset + i as f64 * pitch);
        let line_text = cadcraft_doc::Text {
            insert: pos,
            align_pt: Some(pos),
            height,
            value: (*line).to_string(),
            rotation,
            width_factor: 1.0,
            oblique: 0.0,
            style: t.style.clone(),
            halign,
            valign: cadcraft_doc::VAlign::Top,
        };
        write_text(w, common, &line_text);
    }
}

/// ELLIPSE degraded to a POLYLINE approximation: R12 (AC1009) predates ELLIPSE, which AutoCAD
/// introduced in R13. Reuses [`cadcraft_geom::Ellipse::tessellate`] — the same tessellator
/// `cadcraft-render`'s clip path and the constraint model already call for this entity kind —
/// rather than a second, duplicated flattening routine.
fn ellipse_to_r12_polyline(w: &mut W, common: &Common, el: &cadcraft_doc::Ellipse) {
    let ge = cadcraft_geom::Ellipse { center: el.center.xy(), major: el.major.xy(), ratio: el.ratio, start: el.start, end: el.end };
    let r = ge.major.len().max(0.0);
    let tol = r * el.ratio.clamp(0.0, 1.0) * 2e-3;
    let mut pts = Vec::new();
    ge.tessellate(tol, &mut pts);
    let closed = ge.is_full();
    // The tessellator includes both sweep endpoints; on a full ellipse they coincide, so drop
    // the duplicated closing vertex rather than writing it twice.
    if closed && pts.len() > 1 {
        let (first, last) = (pts[0], pts[pts.len() - 1]);
        if first.dist(last) < 1e-9 {
            pts.pop();
        }
    }
    if pts.is_empty() {
        return;
    }
    w.s(0, "POLYLINE");
    color_and_layer(w, common);
    w.i(66, 1);
    w.p(10, Vec3::new(0.0, 0.0, el.center.z));
    w.i(70, i64::from(closed));
    for p in &pts {
        w.s(0, "VERTEX");
        w.s(8, &common.layer);
        w.p(10, Vec3::new(p.x, p.y, el.center.z));
    }
    w.s(0, "SEQEND");
}

/// One supported entity's groups (model space or inside a block definition). An entity kind this
/// writer does not support for R12 (see the module doc comment) is left out, not an error: a
/// drawing with, say, a spline or a dimension still saves everything R12 can represent.
fn entity(w: &mut W, d: &Drawing, e: &Entity) {
    match &e.kind {
        EntityKind::Line(l) => {
            w.s(0, "LINE");
            color_and_layer(w, &e.common);
            w.p(10, l.a);
            w.p(11, l.b);
        }
        EntityKind::Point(p) => {
            w.s(0, "POINT");
            color_and_layer(w, &e.common);
            w.p(10, p.p);
        }
        EntityKind::Circle(c) => {
            w.s(0, "CIRCLE");
            color_and_layer(w, &e.common);
            w.p(10, c.center);
            w.f(40, c.radius);
        }
        EntityKind::Ellipse(el) => ellipse_to_r12_polyline(w, &e.common, el),
        EntityKind::Arc(a) => {
            w.s(0, "ARC");
            color_and_layer(w, &e.common);
            w.p(10, a.center);
            w.f(40, a.radius);
            w.f(50, a.start.to_degrees());
            w.f(51, a.end.to_degrees());
        }
        EntityKind::Text(t) => write_text(w, &e.common, t),
        // LWPOLYLINE postdates R12 (it was introduced in AutoCAD R14): degrade to the classic
        // POLYLINE + VERTEX + SEQEND representation R12 always had.
        EntityKind::LwPolyline(p) => {
            w.s(0, "POLYLINE");
            color_and_layer(w, &e.common);
            w.i(66, 1);
            w.p(10, Vec3::new(0.0, 0.0, p.elevation));
            let flags = i64::from(p.closed) | if p.const_width > 0.0 { 8 } else { 0 } | if p.plinegen { 128 } else { 0 };
            w.i(70, flags);
            if p.const_width > 0.0 {
                w.f(40, p.const_width);
                w.f(41, p.const_width);
            }
            for v in &p.vertices {
                w.s(0, "VERTEX");
                w.s(8, &e.common.layer);
                w.p(10, Vec3::new(v.p.x, v.p.y, p.elevation));
                if v.start_width > 0.0 || v.end_width > 0.0 {
                    w.f(40, v.start_width);
                    w.f(41, v.end_width);
                }
                if v.bulge != 0.0 {
                    w.f(42, v.bulge);
                }
            }
            w.s(0, "SEQEND");
        }
        EntityKind::Insert(ins) => {
            w.s(0, "INSERT");
            color_and_layer(w, &e.common);
            w.s(2, &ins.block);
            w.p(10, ins.insert);
            if (ins.scale.x - 1.0).abs() > 1e-12 {
                w.f(41, ins.scale.x);
            }
            if (ins.scale.y - 1.0).abs() > 1e-12 {
                w.f(42, ins.scale.y);
            }
            if (ins.scale.z - 1.0).abs() > 1e-12 {
                w.f(43, ins.scale.z);
            }
            if ins.rotation != 0.0 {
                w.f(50, ins.rotation.to_degrees());
            }
            if ins.cols > 1 {
                w.i(70, i64::from(ins.cols));
            }
            if ins.rows > 1 {
                w.i(71, i64::from(ins.rows));
            }
            if ins.col_spacing != 0.0 {
                w.f(44, ins.col_spacing);
            }
            if ins.row_spacing != 0.0 {
                w.f(45, ins.row_spacing);
            }
        }
        EntityKind::MText(t) => mtext_to_r12_text(w, &e.common, t),
        EntityKind::Dimension(dm) => dimension_to_r12(w, d, &e.common, dm),
        // Everything else (HATCH, SPLINE, 3D solids, images, tables, leaders,
        // multileaders, tolerances, viewports, unknown/foreign entities…) has no R12
        // representation CADCraft writes; see the module doc comment.
        _ => {}
    }
}

/// DIMENSION degrades to a linear/aligned/radius/diameter R12 representation, using the real
/// group codes the genuine AutoCAD Release 12 DXF Reference lists under "DIMENSION" (`2`, `3`,
/// `10`/`20`/`30`, `11`/`21`/`31`, `70`, `1`, `13`/`23`/`33`, `14`/`24`/`34`, `15`/`25`/`35`,
/// `40`, `50`, `53`): R12 predates the `AcDbDimension` subclass structure but has always had a
/// DIMENSION entity. Group `70` is NOT OR'd with bit `32` here: that bit ("block reference used
/// only by this dimension") is an R13-and-later addition — later editions of Autodesk's own DXF
/// Reference say so explicitly ("value 32 is always set in R13 and later releases"), and R12's
/// own reference table never mentions it, so this writer treats it as R13+-only rather than
/// guessing.
///
/// Radius (dimension type `4`) and diameter (type `3`) write `15`/`25`/`35` as the point on the
/// circle/arc (`p15`) and `10`/`20`/`30` as the circle's centre (`defpt`): Autodesk's "Radial and
/// Diameter Dimension Group Codes" table states this explicitly ("the point (15,25,35) specifies
/// the first point of the dimension line on the circle/arc and the point (10,20,30) specifies the
/// centre of the circle/arc"), and matches how [`cadcraft_render::dimension_geometry`] and the
/// DXF *reader* (`dxf_read.rs`) already interpret those same two fields for these two dimension
/// kinds. Group `40` ("leader length for radius and diameter dimensions") is written as the
/// distance from that circle point to the rendered text position: CADCraft has no dedicated
/// dog-leg/leader-length field of its own (the house dimension model, unlike AutoCAD's, keeps no
/// separate bend point), so this is the straight-leader case of that same measurement rather than
/// a literal stored value — a documented approximation, not a guess at the group code itself.
///
/// Group `13`/`14` (extension-line origins) are written only for linear/aligned dimensions:
/// Autodesk's own tables list them under "Common Dimension Group Codes" for linear/angular use
/// only, and `Dimension::p13`/`p14` are meaningless (left at their default) for radius/diameter.
///
/// The pseudo-block (`2`) that would hold the dimension's *rendered* picture (arrows, extension
/// lines, dimension line, the text glyphs) is written empty: generating that anonymous block's
/// own geometry is a separate, bigger piece of work this change does not attempt. A reader that
/// regenerates dimension graphics from the definition points alone (as AutoCAD itself does on
/// open) displays this correctly; a reader that only plays back the pseudo-block's own entities
/// would see nothing. This is a documented limitation, not a silent gap — see the module doc
/// comment and `docs/gaps.md`'s FF3 row.
///
/// Angular (2-line and 3-point), ordinate and arc-length dimensions are left out entirely rather
/// than guessed at: their own group codes (`16`/`26`/`36` and others) depend on which geometry
/// each subtype's `p13`..`p16` fields actually mean, and getting that mapping wrong would write a
/// DIMENSION entity that *looks* valid but measures or draws the wrong thing — worse than
/// omitting it. See the module doc comment.
fn dimension_to_r12(w: &mut W, d: &Drawing, common: &Common, dm: &Dimension) {
    let (ty, rotation): (i64, Option<f64>) = match dm.kind {
        DimKind::Linear { rotation } => (0, Some(rotation)),
        DimKind::Aligned => (1, None),
        DimKind::Diameter => (3, None),
        DimKind::Radius => (4, None),
        // Angular/Angular3P/Ordinate/ArcLength: not written for R12 (see above).
        _ => return,
    };
    w.s(0, "DIMENSION");
    color_and_layer(w, common);
    w.s(2, String::new());
    w.p(10, dm.defpt);
    let style = d.dim_style(&dm.style).cloned().unwrap_or_default();
    let g = cadcraft_render::dimension_geometry(dm, &style, d.header.f64("DIMSCALE", 1.0));
    w.p(11, if dm.user_text_pos { dm.text_mid } else { g.text_pos.to3(0.0) });
    w.i(70, ty | if dm.user_text_pos { 128 } else { 0 });
    if !dm.text.is_empty() {
        w.s(1, &dm.text);
    }
    match dm.kind {
        DimKind::Radius | DimKind::Diameter => {
            w.p(15, dm.p15);
            w.f(40, dm.p15.xy().dist(g.text_pos));
        }
        // Linear/Aligned (the only other kinds reaching this point): extension-line origins.
        _ => {
            w.p(13, dm.p13);
            w.p(14, dm.p14);
        }
    }
    if let Some(rotation) = rotation {
        w.f(50, rotation.to_degrees());
    }
    if dm.text_rotation != 0.0 {
        w.f(53, dm.text_rotation.to_degrees());
    }
    w.s(3, &dm.style);
}

#[cfg(test)]
mod tests {
    use cadcraft_doc::{Arc, Circle, Drawing, Entity, EntityKind, Handle, Insert, Line, LwPolyline, Point, Text};
    use cadcraft_geom::{PolyVertex, Vec2, Vec3};

    use super::*;

    fn h(n: u64) -> Handle {
        Handle(n)
    }

    #[test]
    fn writes_header_acadver_as_r12() {
        let d = Drawing::new_imperial();
        let dxf = write_r12(&d);
        assert!(dxf.contains("AC1009"), "{dxf}");
        assert!(!dxf.contains("AC1015"), "a real AC1015 structure must not leak into R12 output");
    }

    #[test]
    fn never_writes_subclass_markers_or_handles() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(1.0, 1.0, 0.0) })));
        d.model.push(Entity::new(h(2), EntityKind::Circle(Circle { center: Vec3::ZERO, radius: 2.0 })));
        let dxf = write_r12(&d);
        // No `100` subclass-marker groups and no `5`/`330` handle groups: both postdate R12.
        let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
        for pair in lines.chunks(2) {
            let [code, _] = pair else { continue };
            assert_ne!(*code, "100", "subclass markers don't exist in R12: {dxf}");
        }
    }

    #[test]
    fn lwpolyline_degrades_to_classic_polyline() {
        let mut d = Drawing::new_imperial();
        let p = LwPolyline {
            vertices: vec![
                PolyVertex::new(Vec2::new(0.0, 0.0)),
                PolyVertex::new(Vec2::new(10.0, 0.0)),
                PolyVertex::with_bulge(Vec2::new(10.0, 10.0), 0.5),
            ],
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        };
        d.model.push(Entity::new(h(1), EntityKind::LwPolyline(p)));
        let dxf = write_r12(&d);
        assert!(dxf.contains("POLYLINE"), "{dxf}");
        assert!(!dxf.contains("LWPOLYLINE"), "LWPOLYLINE postdates R12: {dxf}");
        assert_eq!(dxf.matches("VERTEX").count(), 3, "{dxf}");
        assert!(dxf.contains("SEQEND"), "{dxf}");
    }

    #[test]
    fn true_color_degrades_to_nearest_aci() {
        let mut d = Drawing::new_imperial();
        let mut e = Entity::new(h(1), EntityKind::Point(Point { p: Vec3::ZERO, angle: 0.0 }));
        e.common.color = cadcraft_color::Color::True(cadcraft_color::Rgb(255, 0, 0));
        d.model.push(e);
        let dxf = write_r12(&d);
        assert!(!dxf.contains("\r\n420\r\n"), "no true colour group in R12: {dxf}");
        let aci = cadcraft_color::nearest_aci(cadcraft_color::Rgb(255, 0, 0));
        assert!(dxf.contains(&format!("62\r\n{aci}\r\n")), "{dxf}");
    }

    #[test]
    fn insert_writes_its_blocks_section_with_bounded_cyclic_nesting() {
        let mut d = Drawing::new_imperial();
        // A block that (hostilely) inserts itself: must not recurse forever.
        let mut block = cadcraft_doc::Block::new("SELF");
        block.entities.push(Entity::new(h(10), EntityKind::Insert(Insert { block: "SELF".into(), insert: Vec3::ZERO, ..default_insert() })));
        d.blocks.insert("SELF".into(), std::sync::Arc::new(block));
        d.model.push(Entity::new(h(1), EntityKind::Insert(Insert { block: "SELF".into(), insert: Vec3::ZERO, ..default_insert() })));
        let dxf = write_r12(&d);
        assert!(dxf.contains("BLOCKS"), "{dxf}");
        assert!(dxf.contains("SELF"), "{dxf}");
    }

    #[test]
    fn unsupported_entities_are_left_out_without_panicking() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(
            h(1),
            EntityKind::Text(Text {
                insert: Vec3::ZERO,
                align_pt: None,
                height: 1.0,
                value: "hi".into(),
                rotation: 0.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: cadcraft_doc::HAlign::Left,
                valign: cadcraft_doc::VAlign::Baseline,
            }),
        ));
        d.model.push(Entity::new(
            h(2),
            EntityKind::Unknown(cadcraft_doc::Unknown { dxf_type: "ACAD_PROXY_ENTITY".into(), tags: vec![], native_dwg: None }),
        ));
        let dxf = write_r12(&d);
        assert!(dxf.contains("TEXT"), "{dxf}");
        assert!(!dxf.contains("PROXY"), "unmodeled/foreign entities are left out, not forwarded raw: {dxf}");
    }

    #[test]
    fn arc_with_hostile_nan_fields_does_not_panic() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(
            h(1),
            EntityKind::Arc(Arc { center: Vec3::new(f64::NAN, f64::INFINITY, 0.0), radius: f64::NAN, start: f64::NAN, end: f64::NAN }),
        ));
        let _ = write_r12(&d); // must not panic
    }

    fn default_insert() -> Insert {
        Insert {
            block: String::new(),
            insert: Vec3::ZERO,
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: vec![],
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        }
    }

    fn default_mtext(contents: &str) -> cadcraft_doc::MText {
        cadcraft_doc::MText {
            insert: Vec3::ZERO,
            height: 2.5,
            width: 0.0,
            attach: 1,
            rotation: 0.0,
            style: "Standard".into(),
            contents: contents.into(),
            line_spacing: 1.0,
            line_spacing_exact: false,
            columns: None,
        }
    }

    /// `dxf` as trimmed lines (every group is a `code` line then a `value` line); pairing them
    /// up lets a test check an exact adjacent (code, value) group without depending on the
    /// writer's line ending convention.
    fn pairs(dxf: &str) -> Vec<(String, String)> {
        let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
        lines.chunks(2).filter_map(|c| if let [a, b] = c { Some((a.to_string(), b.to_string())) } else { None }).collect()
    }
    fn count_pair(dxf: &str, code: &str, value: &str) -> usize {
        pairs(dxf).iter().filter(|(c, v)| c == code && v == value).count()
    }
    fn has_pair(dxf: &str, code: &str, value: &str) -> bool {
        count_pair(dxf, code, value) > 0
    }

    #[test]
    fn mtext_degrades_to_one_text_per_line() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::MText(default_mtext("first\\Psecond\\Pthird"))));
        let dxf = write_r12(&d);
        assert!(!has_pair(&dxf, "0", "MTEXT"), "MTEXT postdates R12: {dxf}");
        assert_eq!(count_pair(&dxf, "0", "TEXT"), 3, "{dxf}");
        assert!(dxf.contains("first"), "{dxf}");
        assert!(dxf.contains("second"), "{dxf}");
        assert!(dxf.contains("third"), "{dxf}");
    }

    #[test]
    fn mtext_formatting_codes_are_stripped() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::MText(default_mtext("{\\fArial|b1;Bold} 1\\S1/2;\""))));
        let dxf = write_r12(&d);
        assert!(dxf.contains("Bold 1 1/2\""), "{dxf}");
        assert!(!dxf.contains("\\f"), "formatting codes must not leak into R12 TEXT: {dxf}");
    }

    #[test]
    fn mtext_lines_step_down_by_line_pitch() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::MText(default_mtext("one\\Ptwo"))));
        let dxf = write_r12(&d);
        // height 2.5, spacing 1.0 → pitch = 2.5 * 5/3; the second line's insert (group 20, the
        // TEXT entity's Y) sits that far below the first (y = 0 → y = -pitch).
        let pitch = 2.5 * 5.0 / 3.0;
        let formatted = pairs(&dxf).into_iter().filter(|(c, _)| c == "20").any(|(_, v)| v.parse::<f64>().is_ok_and(|y| (y - -pitch).abs() < 1e-6));
        assert!(formatted, "{dxf}");
    }

    #[test]
    fn hostile_mtext_does_not_panic_and_is_bounded() {
        let mut d = Drawing::new_imperial();
        let huge = "x".repeat(2_000_000);
        let many_lines = "\\P".repeat(50_000);
        d.model.push(Entity::new(h(1), EntityKind::MText(default_mtext(&huge))));
        d.model.push(Entity::new(
            h(2),
            EntityKind::MText(cadcraft_doc::MText { height: f64::NAN, rotation: f64::INFINITY, attach: 255, ..default_mtext(&many_lines) }),
        ));
        let dxf = write_r12(&d); // must not panic
        assert!(count_pair(&dxf, "0", "TEXT") <= 1 + MAX_MTEXT_LINES, "{dxf}");
    }

    #[test]
    fn ellipse_degrades_to_closed_polyline() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(
            h(1),
            EntityKind::Ellipse(cadcraft_doc::Ellipse {
                center: Vec3::ZERO,
                major: Vec3::new(5.0, 0.0, 0.0),
                ratio: 0.5,
                start: 0.0,
                end: std::f64::consts::TAU,
            }),
        ));
        let dxf = write_r12(&d);
        assert!(!has_pair(&dxf, "0", "ELLIPSE"), "ELLIPSE postdates R12: {dxf}");
        assert!(has_pair(&dxf, "0", "POLYLINE"), "{dxf}");
        assert!(has_pair(&dxf, "0", "SEQEND"), "{dxf}");
        // Closed (group 70 bit 1 set).
        assert!(has_pair(&dxf, "70", "1"), "{dxf}");
        assert!(dxf.matches("VERTEX").count() >= 8, "{dxf}");
    }

    #[test]
    fn ellipse_arc_degrades_to_open_polyline() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(
            h(1),
            EntityKind::Ellipse(cadcraft_doc::Ellipse {
                center: Vec3::ZERO,
                major: Vec3::new(5.0, 0.0, 0.0),
                ratio: 0.5,
                start: 0.0,
                end: std::f64::consts::PI,
            }),
        ));
        let dxf = write_r12(&d);
        assert!(has_pair(&dxf, "70", "0"), "an elliptical arc is not closed: {dxf}");
    }

    #[test]
    fn hostile_ellipse_does_not_panic() {
        let mut d = Drawing::new_imperial();
        // Zero-radius (degenerate) ellipse.
        d.model.push(Entity::new(
            h(1),
            EntityKind::Ellipse(cadcraft_doc::Ellipse { center: Vec3::ZERO, major: Vec3::ZERO, ratio: 0.0, start: 0.0, end: std::f64::consts::TAU }),
        ));
        // NaN/infinite fields.
        d.model.push(Entity::new(
            h(2),
            EntityKind::Ellipse(cadcraft_doc::Ellipse {
                center: Vec3::new(f64::NAN, f64::INFINITY, 0.0),
                major: Vec3::new(f64::NAN, f64::NAN, 0.0),
                ratio: f64::NAN,
                start: f64::NAN,
                end: f64::NAN,
            }),
        ));
        let _ = write_r12(&d); // must not panic
    }

    /// A linear (rotated/horizontal) dimension with every field filled; a test can override just
    /// the fields it's exercising.
    fn default_dim(kind: cadcraft_doc::DimKind) -> cadcraft_doc::Dimension {
        cadcraft_doc::Dimension {
            kind,
            defpt: Vec3::new(0.0, 2.0, 0.0),
            text_mid: Vec3::new(5.0, 2.5, 0.0),
            p13: Vec3::ZERO,
            p14: Vec3::new(10.0, 0.0, 0.0),
            p15: Vec3::ZERO,
            p16: Vec3::ZERO,
            text: String::new(),
            style: "Standard".into(),
            measurement: 0.0,
            text_rotation: 0.0,
            user_text_pos: false,
            block: None,
            overrides: Default::default(),
            assoc: Vec::new(),
            marks: Default::default(),
        }
    }

    #[test]
    fn linear_dimension_writes_real_r12_group_codes() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::Dimension(default_dim(cadcraft_doc::DimKind::Linear { rotation: 0.0 }))));
        let dxf = write_r12(&d);
        assert!(has_pair(&dxf, "0", "DIMENSION"), "{dxf}");
        // No subclass markers: R12 predates AcDbDimension.
        assert!(!dxf.contains("AcDbDimension"), "{dxf}");
        assert!(!dxf.contains("AcDbAlignedDimension"), "{dxf}");
        assert!(!dxf.contains("AcDbRotatedDimension"), "{dxf}");
        // Dimension type 0 = rotated/horizontal/vertical linear, bit 32 never set for R12.
        assert!(has_pair(&dxf, "70", "0"), "{dxf}");
        // Definition point (10/20/30).
        assert!(has_pair(&dxf, "10", "0.0"), "{dxf}");
        assert!(has_pair(&dxf, "20", "2.0"), "{dxf}");
        // Extension line points (13/23/33, 14/24/34).
        assert!(has_pair(&dxf, "13", "0.0"), "{dxf}");
        assert!(has_pair(&dxf, "14", "10.0"), "{dxf}");
        // Rotation angle (50), in degrees.
        assert!(has_pair(&dxf, "50", "0.0"), "{dxf}");
        // Dimension style name (3).
        assert!(has_pair(&dxf, "3", "Standard"), "{dxf}");
        // Pseudo-block name (2) is written, empty: geometry generation is deferred.
        assert_eq!(count_pair(&dxf, "2", ""), 1, "{dxf}");
    }

    #[test]
    fn aligned_dimension_writes_type_one_and_no_rotation_group() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::Dimension(default_dim(cadcraft_doc::DimKind::Aligned))));
        let dxf = write_r12(&d);
        assert!(has_pair(&dxf, "0", "DIMENSION"), "{dxf}");
        assert!(has_pair(&dxf, "70", "1"), "aligned = dimension type 1: {dxf}");
        assert!(has_pair(&dxf, "13", "0.0"), "{dxf}");
        assert!(has_pair(&dxf, "14", "10.0"), "{dxf}");
        // Linear's own rotation-angle group (50) must not leak into the DIMENSION entity itself
        // (the HEADER/TABLES sections may coincidentally contain an unrelated group 50, e.g. a
        // text style's oblique angle, so this checks only the entity's own tag run).
        let entities_dxf = dxf.split("ENTITIES").nth(1).unwrap_or("");
        assert!(!has_pair(entities_dxf, "50", "0.0"), "{dxf}");
    }

    #[test]
    fn user_positioned_dimension_text_sets_bit_128_and_the_given_point() {
        let mut d = Drawing::new_imperial();
        let mut dim = default_dim(cadcraft_doc::DimKind::Aligned);
        dim.user_text_pos = true;
        dim.text_mid = Vec3::new(42.0, 7.0, 0.0);
        dim.text = "7.50".into();
        d.model.push(Entity::new(h(1), EntityKind::Dimension(dim)));
        let dxf = write_r12(&d);
        assert!(has_pair(&dxf, "70", "129"), "aligned (1) | user-positioned (128): {dxf}");
        assert!(has_pair(&dxf, "11", "42.0"), "{dxf}");
        assert!(has_pair(&dxf, "1", "7.50"), "{dxf}");
    }

    /// A radius/diameter dimension with `defpt` at the circle's centre and `p15` on the
    /// circle/arc, overriding just those two fields of [`default_dim`] (whose own `defpt`/`p14`
    /// values mean extension-line origins for linear/aligned, not centre/circle-point).
    fn default_radial_dim(kind: cadcraft_doc::DimKind) -> cadcraft_doc::Dimension {
        cadcraft_doc::Dimension { defpt: Vec3::ZERO, p15: Vec3::new(5.0, 0.0, 0.0), ..default_dim(kind) }
    }

    #[test]
    fn radius_dimension_writes_type_four_and_circle_point() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::Dimension(default_radial_dim(cadcraft_doc::DimKind::Radius))));
        let dxf = write_r12(&d);
        assert!(has_pair(&dxf, "0", "DIMENSION"), "{dxf}");
        // Dimension type 4 = radius (Autodesk's DXF Reference, "Dimension type").
        assert!(has_pair(&dxf, "70", "4"), "{dxf}");
        // Centre (10/20/30).
        assert!(has_pair(&dxf, "10", "0.0"), "{dxf}");
        assert!(has_pair(&dxf, "20", "0.0"), "{dxf}");
        // Point on the circle (15/25/35).
        assert!(has_pair(&dxf, "15", "5.0"), "{dxf}");
        assert!(has_pair(&dxf, "25", "0.0"), "{dxf}");
        // No extension-line-origin groups: radius dimensions don't use them.
        assert!(!has_pair(&dxf, "13", "0.0"), "{dxf}");
        // Leader length (40, group 40 of the real R12/R13 DIMENSION spec) is written, and is a
        // finite, non-negative length (the distance from the circle point to the text).
        let leader = pairs(&dxf).into_iter().find(|(c, _)| c == "40").map(|(_, v)| v.parse::<f64>().unwrap_or(f64::NAN));
        assert!(leader.is_some_and(|v| v.is_finite() && v >= 0.0), "{dxf}");
    }

    #[test]
    fn diameter_dimension_writes_type_three() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::Dimension(default_radial_dim(cadcraft_doc::DimKind::Diameter))));
        let dxf = write_r12(&d);
        assert!(has_pair(&dxf, "0", "DIMENSION"), "{dxf}");
        // Dimension type 3 = diameter.
        assert!(has_pair(&dxf, "70", "3"), "{dxf}");
        assert!(has_pair(&dxf, "15", "5.0"), "{dxf}");
    }

    #[test]
    fn hostile_radius_dimension_does_not_panic() {
        let mut d = Drawing::new_imperial();
        // Zero-radius (degenerate): centre and circle point coincide.
        let mut degenerate = default_radial_dim(cadcraft_doc::DimKind::Radius);
        degenerate.p15 = Vec3::ZERO;
        d.model.push(Entity::new(h(1), EntityKind::Dimension(degenerate)));
        // NaN/Infinity centre and circle point.
        let mut hostile = default_radial_dim(cadcraft_doc::DimKind::Diameter);
        hostile.defpt = Vec3::new(f64::NAN, f64::INFINITY, 0.0);
        hostile.p15 = Vec3::new(f64::NAN, f64::NEG_INFINITY, 0.0);
        hostile.text_rotation = f64::INFINITY;
        d.model.push(Entity::new(h(2), EntityKind::Dimension(hostile)));
        let _ = write_r12(&d); // must not panic
    }

    #[test]
    fn unsupported_dimension_kinds_are_left_out_without_panicking() {
        let mut d = Drawing::new_imperial();
        d.model.push(Entity::new(h(1), EntityKind::Dimension(default_dim(cadcraft_doc::DimKind::Angular))));
        d.model.push(Entity::new(h(2), EntityKind::Dimension(default_dim(cadcraft_doc::DimKind::Angular3P))));
        d.model.push(Entity::new(h(3), EntityKind::Dimension(default_dim(cadcraft_doc::DimKind::Ordinate { x_type: true }))));
        d.model.push(Entity::new(h(4), EntityKind::Dimension(default_dim(cadcraft_doc::DimKind::ArcLength))));
        d.model.push(Entity::new(h(5), EntityKind::Dimension(default_dim(cadcraft_doc::DimKind::Linear { rotation: 0.0 }))));
        d.model.push(Entity::new(h(6), EntityKind::Dimension(default_radial_dim(cadcraft_doc::DimKind::Radius))));
        d.model.push(Entity::new(h(7), EntityKind::Dimension(default_radial_dim(cadcraft_doc::DimKind::Diameter))));
        let dxf = write_r12(&d); // must not panic
        // Only the genuinely-supported kinds (linear, radius, diameter) are written.
        assert_eq!(count_pair(&dxf, "0", "DIMENSION"), 3, "{dxf}");
    }

    #[test]
    fn hostile_dimension_does_not_panic() {
        let mut d = Drawing::new_imperial();
        // Zero-length (degenerate) linear dimension: both extension origins coincide.
        let mut degenerate = default_dim(cadcraft_doc::DimKind::Aligned);
        degenerate.p13 = Vec3::ZERO;
        degenerate.p14 = Vec3::ZERO;
        d.model.push(Entity::new(h(1), EntityKind::Dimension(degenerate)));
        // NaN/Infinity points and angle.
        let mut hostile = default_dim(cadcraft_doc::DimKind::Linear { rotation: f64::NAN });
        hostile.defpt = Vec3::new(f64::NAN, f64::INFINITY, 0.0);
        hostile.text_mid = Vec3::new(f64::NAN, f64::NAN, f64::NEG_INFINITY);
        hostile.p13 = Vec3::new(f64::INFINITY, f64::NEG_INFINITY, 0.0);
        hostile.p14 = Vec3::new(f64::NAN, f64::NAN, 0.0);
        hostile.text_rotation = f64::INFINITY;
        d.model.push(Entity::new(h(2), EntityKind::Dimension(hostile)));
        let _ = write_r12(&d); // must not panic
    }
}
