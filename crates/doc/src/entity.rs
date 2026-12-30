//! Entities: the graphical objects of a drawing.

use cadcraft_color::Color;
use cadcraft_geom::{
    Arc as GArc, Bounds2, Circle as GCircle, Ellipse as GEllipse, Line as GLine, Mat3, PolyVertex, Polyline, Segment, Spline as GSpline, TriMesh,
    Vec2, Vec3,
};
use serde::{Deserialize, Serialize};

mod mline;
pub use mline::*;

/// A database handle (DXF group 5), unique per drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Handle(pub u64);

impl Handle {
    pub fn hex(self) -> String {
        format!("{:X}", self.0)
    }
    pub fn parse_hex(s: &str) -> Option<Handle> {
        let s = s.trim();
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(s, 16).ok().map(Handle)
    }
}

/// Lineweight in hundredths of a millimetre, or a logical value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lineweight {
    #[default]
    ByLayer,
    ByBlock,
    Default,
    /// 0..=211 (hundredths of mm).
    Mm100(u16),
}

impl Lineweight {
    /// The standard lineweight values (mm × 100).
    pub const STANDARD: [u16; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
    pub fn to_dxf(self) -> i16 {
        match self {
            Lineweight::ByLayer => -1,
            Lineweight::ByBlock => -2,
            Lineweight::Default => -3,
            Lineweight::Mm100(v) => v.min(211) as i16,
        }
    }
    pub fn from_dxf(v: i16) -> Lineweight {
        match v {
            -2 => Lineweight::ByBlock,
            -3 => Lineweight::Default,
            0..=211 => Lineweight::Mm100(v as u16),
            _ => Lineweight::ByLayer,
        }
    }
    pub fn name(self) -> String {
        match self {
            Lineweight::ByLayer => "ByLayer".into(),
            Lineweight::ByBlock => "ByBlock".into(),
            Lineweight::Default => "Default".into(),
            Lineweight::Mm100(v) => format!("{:.2} mm", f64::from(v) / 100.0),
        }
    }
}

/// Transparency: ByLayer, ByBlock, or 0..=90 percent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Transparency {
    #[default]
    ByLayer,
    ByBlock,
    Percent(u8),
}

impl Transparency {
    /// "ByLayer", "ByBlock" or the percentage ("50").
    pub fn name(&self) -> String {
        match self {
            Transparency::ByLayer => "ByLayer".into(),
            Transparency::ByBlock => "ByBlock".into(),
            Transparency::Percent(p) => p.to_string(),
        }
    }
}

/// Properties every entity has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Common {
    pub layer: String,
    pub color: Color,
    pub linetype: String,
    pub lineweight: Lineweight,
    pub ltscale: f64,
    pub transparency: Transparency,
    pub visible: bool,
    pub thickness: f64,
    pub extrusion: Vec3,
    /// Named plot style: `ByLayer`, `ByBlock` or a style of the layout's named (`.stb`) plot
    /// style table.
    pub plot_style: String,
    /// The annotation scales an annotative object supports (empty: not annotative).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub anno_scales: Vec<crate::AnnoScale>,
    /// Reserved per-scale position-offset metadata (case-insensitive scale name → offset).
    /// Rendering and MOVE do not use this yet; ANNORESET clears the metadata (this map and
    /// `scale_rotation_overrides`).
    /// Serialized in the native document, but not round-tripped to DXF/DWG.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub scale_position_overrides: std::collections::BTreeMap<String, Vec2>,
    /// Reserved per-scale rotation-offset metadata (case-insensitive scale name → radians added
    /// to the object's base rotation at that scale). Rendering and MOVE/ROTATE do not use this
    /// yet; ANNORESET clears it along with `scale_position_overrides`.
    /// Serialized in the native document, but not round-tripped to DXF/DWG.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub scale_rotation_overrides: std::collections::BTreeMap<String, f64>,
    /// Other applications' extended data (xdata) as read from the drawing file: whole
    /// applications, each from its `1001` group on. It is part of the object, so a copy of the
    /// object (COPY, MIRROR, ARRAY, paste) carries it, as in AutoCAD.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub xdata: Vec<RawTag>,
}

impl Default for Common {
    fn default() -> Self {
        Common {
            layer: "0".into(),
            color: Color::ByLayer,
            linetype: "ByLayer".into(),
            lineweight: Lineweight::ByLayer,
            ltscale: 1.0,
            transparency: Transparency::ByLayer,
            visible: true,
            thickness: 0.0,
            extrusion: Vec3::Z,
            plot_style: "ByLayer".into(),
            anno_scales: Vec::new(),
            scale_position_overrides: std::collections::BTreeMap::new(),
            scale_rotation_overrides: std::collections::BTreeMap::new(),
            xdata: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub handle: Handle,
    #[serde(default)]
    pub common: Common,
    pub kind: EntityKind,
}

impl Entity {
    pub fn new(handle: Handle, kind: EntityKind) -> Self {
        Entity { handle, common: Common::default(), kind }
    }

    /// Drops a raw DWG native payload bound to this entity's *previous* identity: call this on
    /// every clone of an existing entity that is about to be given a different handle (COPY,
    /// ROTATE/SCALE/MIRROR with `copy`, ARRAY's own item/source-block duplication, BLOCK/WBLOCK,
    /// XREF BIND, INSERT/BREAKLINE's imported-block entities, clipboard paste, a grip-stretch
    /// copy, …). [`crate::Unknown::native_dwg`] is the entity's entire opaque merged DWG
    /// bitstream — type, common data and handle-coded back references (its extension
    /// dictionary, persistent reactors, …) all in one — captured for exactly the handle it was
    /// read under. Carrying it forward unchanged onto a duplicate under a *different* handle
    /// would make the next DWG save reattach those same bytes (and the same embedded
    /// back-references) to a different record's identity: not a lossy drop but active silent
    /// corruption — e.g. two entities ending up sharing one extension dictionary the bytes still
    /// name by its original owner's handle alone. Dropping it instead leaves the duplicate to
    /// `acadrust`'s own already-tested, loud rejection of an `Unknown` entity with no compatible
    /// raw data for a DWG save (or a plain proxy fallback for everything else), never a silent
    /// wrong-handle reattachment (#528/FF1).
    pub fn detach_duplicated_native_dwg(&mut self) {
        if let EntityKind::Unknown(u) = &mut self.kind {
            u.native_dwg = None;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub a: Vec3,
    pub b: Vec3,
}

/// CENTERMARK/CENTERLINE associativity of one `Line` arm: which source(s) it was derived from
/// and how to derive it again, mirroring `DimAssoc` for dimensions. Kept in
/// [`Drawing::center_assoc`] (a side table keyed by the line's handle, the same way a hatch's
/// boundary reactors are tracked) rather than on `Line` itself, so every existing `Line { a, b
/// }` construction site in the codebase is unaffected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CenterAssoc {
    pub kind: CenterAssocKind,
    /// One source (the circle/arc) for a center mark; two (the lines) for a center line.
    pub sources: Vec<Handle>,
    /// Which arm of the cross this line is, for a center mark; unused for a center line.
    #[serde(default)]
    pub axis: Option<CenterAxis>,
    /// The extension length (CENTEREXE at creation): beyond the circle/arc's radius for a
    /// center mark, beyond the midpoints for a center line.
    pub ext: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CenterAssocKind {
    Mark,
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CenterAxis {
    X,
    Y,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub p: Vec3,
    #[serde(default)]
    pub angle: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Circle {
    pub center: Vec3,
    pub radius: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arc {
    pub center: Vec3,
    pub radius: f64,
    /// Radians, CCW.
    pub start: f64,
    pub end: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ellipse {
    pub center: Vec3,
    pub major: Vec3,
    pub ratio: f64,
    pub start: f64,
    pub end: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LwPolyline {
    pub vertices: Vec<PolyVertex>,
    pub closed: bool,
    #[serde(default)]
    pub const_width: f64,
    #[serde(default)]
    pub elevation: f64,
    /// Polyline linetype generation (PLINEGEN).
    #[serde(default)]
    pub plinegen: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Polyline3d {
    pub points: Vec<Vec3>,
    pub closed: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
    Aligned,
    Middle,
    Fit,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VAlign {
    #[default]
    Baseline,
    Bottom,
    Middle,
    Top,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub insert: Vec3,
    #[serde(default)]
    pub align_pt: Option<Vec3>,
    pub height: f64,
    pub value: String,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "one")]
    pub width_factor: f64,
    #[serde(default)]
    pub oblique: f64,
    #[serde(default = "standard")]
    pub style: String,
    #[serde(default)]
    pub halign: HAlign,
    #[serde(default)]
    pub valign: VAlign,
}
impl Text {
    /// The point the text is placed by, as the Insertion snap and the grip show it: the alignment
    /// point (DXF group 11) of justified text, the start point (group 10) of left-baseline,
    /// aligned and fit text.
    pub fn justify_point(&self) -> Vec2 {
        match (self.halign, self.valign) {
            (HAlign::Left, VAlign::Baseline) | (HAlign::Aligned | HAlign::Fit, _) => self.insert.xy(),
            _ => self.align_pt.unwrap_or(self.insert).xy(),
        }
    }
}
fn one() -> f64 {
    1.0
}
fn standard() -> String {
    "Standard".into()
}

mod helix;
pub use helix::*;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MText {
    pub insert: Vec3,
    pub height: f64,
    /// Reference rectangle width (0 = no wrapping).
    #[serde(default)]
    pub width: f64,
    /// 1..=9: TL TC TR ML MC MR BL BC BR.
    #[serde(default = "attach_tl")]
    pub attach: u8,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "standard")]
    pub style: String,
    /// Raw MTEXT contents with inline codes (\P, {\fArial|b1;...}, \S1/2; …).
    pub contents: String,
    #[serde(default = "one")]
    pub line_spacing: f64,
    /// Line spacing style (DXF 73): Exactly (`true`) keeps `line_spacing` whatever the character
    /// heights; At least (`false`, the default) lets taller characters push lines apart.
    #[serde(default)]
    pub line_spacing_exact: bool,
    /// Columns the text flows through, each `width` wide (DXF 75/76/78/79/48/49/50); `None`:
    /// one column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<MTextColumns>,
}
fn attach_tl() -> u8 {
    1
}

/// Static columns: a fixed number of columns of one height. Dynamic columns: as many columns
/// as the text needs, of one height (auto height) or each its own (manual heights).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MTextColumnType {
    #[default]
    Static,
    Dynamic,
}

/// MTEXT columns (MTEXT Columns option, DXF Reference MTEXT groups 75–79, 48–50).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MTextColumns {
    #[serde(rename = "type")]
    pub kind: MTextColumnType,
    /// Number of columns (static columns: the columns there are).
    pub count: u16,
    /// Space between two columns.
    pub gutter: f64,
    /// Height of every column (static, and dynamic with auto height).
    pub height: f64,
    /// Dynamic columns: one height for all columns (`height`) instead of `heights`.
    pub auto_height: bool,
    /// Dynamic columns with manual heights: the height of each column.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub heights: Vec<f64>,
    /// Columns run right to left.
    pub flow_reversed: bool,
}

impl MTextColumns {
    /// The width of `count` columns of `column_width` and their gutters.
    pub fn total_width(&self, column_width: f64) -> f64 {
        let n = f64::from(self.count.max(1));
        column_width * n + self.gutter.max(0.0) * (n - 1.0)
    }

    /// The tallest column.
    pub fn max_height(&self) -> f64 {
        self.heights.iter().copied().fold(self.height, f64::max).max(0.0)
    }

    /// Scale every length (SCALE, block insertion).
    pub fn scale(&mut self, s: f64) {
        self.gutter *= s;
        self.height *= s;
        self.heights.iter_mut().for_each(|h| *h *= s);
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attrib {
    pub tag: String,
    pub text: Text,
    #[serde(default)]
    pub invisible: bool,
    #[serde(default)]
    pub constant: bool,
    #[serde(default)]
    pub prompt: String,
    /// An attribute's own properties; each one left unset follows the attribute definition.
    #[serde(default, skip_serializing_if = "AttribProps::is_empty")]
    pub props: AttribProps,
    /// A multiline attribute (DXF attribute type 2, or 4 for a definition): its text as
    /// multiline text. `text.value` holds the plain text, which value edits change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiline: Option<MultilineAttrib>,
    /// Its other modes: Verify, Preset and Lock position.
    #[serde(default, skip_serializing_if = "AttribModes::is_default")]
    pub modes: AttribModes,
}

/// An attribute's modes beyond invisible and constant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttribModes {
    /// Verify: the value is asked for twice when the block is inserted (DXF flag 4).
    #[serde(default)]
    pub verify: bool,
    /// Preset: the default value is used without asking (DXF flag 8).
    #[serde(default)]
    pub preset: bool,
    /// Lock position: the attribute can't be moved on its own within a reference (DXF group
    /// 280 after the flags). A reference's attributes take it from their definitions.
    #[serde(default)]
    pub lock_position: bool,
}

impl AttribModes {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// The modes of a reference's attribute made from a definition with these: AutoCAD keeps
    /// only Lock position there.
    pub fn for_reference(self) -> Self {
        AttribModes { lock_position: self.lock_position, ..Self::default() }
    }
}

/// The multiline text of a multiline attribute.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultilineAttrib {
    pub mtext: MText,
    /// The plain text `mtext`'s contents read as: an attribute whose value differs was edited
    /// since, and its value replaces the contents.
    pub read_as: String,
}

impl MultilineAttrib {
    /// This text placed by `m` (a block reference's transform, for its attribute made from a
    /// definition).
    pub fn transformed(&self, m: &Mat3) -> MultilineAttrib {
        let mut k = EntityKind::MText(self.mtext.clone());
        k.transform(m);
        let mtext = if let EntityKind::MText(t) = k { t } else { self.mtext.clone() };
        MultilineAttrib { mtext, read_as: self.read_as.clone() }
    }
}

impl Attrib {
    /// Move a multiline attribute's text by `m` along with the attribute (nothing for others).
    pub fn transform_multiline(&mut self, m: &Mat3) {
        if let Some(ml) = &mut self.multiline {
            *ml = ml.transformed(m);
        }
    }

    /// A multiline attribute's text as drawn and saved: its multiline text, with the contents
    /// replaced by the value when the value was edited since it was read.
    pub fn multiline_text(&self) -> Option<MText> {
        let m = self.multiline.as_ref()?;
        let mut t = m.mtext.clone();
        if self.text.value != m.read_as {
            t.contents = mtext_literal(&self.text.value);
        }
        Some(t)
    }
}

/// `s` as MTEXT contents that read back as `s`: backslashes and braces escaped, line breaks as
/// paragraph breaks.
pub fn mtext_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\P"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Properties set on one attribute of a block reference (an ATTRIB's layer, colour, linetype and
/// lineweight), overriding those of its definition.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AttribProps {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linetype: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lineweight: Option<Lineweight>,
}

impl AttribProps {
    /// Nothing set: the attribute is drawn with its definition's properties.
    pub fn is_empty(&self) -> bool {
        *self == AttribProps::default()
    }
    /// `base` (the definition's properties) with the ones set here in place.
    pub fn over(&self, base: &Common) -> Common {
        Common {
            layer: self.layer.clone().unwrap_or_else(|| base.layer.clone()),
            color: self.color.unwrap_or(base.color),
            linetype: self.linetype.clone().unwrap_or_else(|| base.linetype.clone()),
            lineweight: self.lineweight.unwrap_or(base.lineweight),
            ..base.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Insert {
    pub block: String,
    pub insert: Vec3,
    #[serde(default = "unit_scale")]
    pub scale: Vec3,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default)]
    pub attribs: Vec<Attrib>,
    #[serde(default = "one_u")]
    pub cols: u32,
    #[serde(default = "one_u")]
    pub rows: u32,
    #[serde(default)]
    pub col_spacing: f64,
    #[serde(default)]
    pub row_spacing: f64,
    /// Independent XCLIP boundary in block-definition coordinates. Rendering shares
    /// the viewport clipping pipeline; IO persists normal clips as SPATIAL_FILTER.
    /// Inverted native saves are refused, and depth values remain metadata only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<InsertClip>,
}
/// A reference's independent clipping region. Uses the same closed polyline geometry as
/// viewport boundaries, but owns it rather than referring to a drawable boundary entity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InsertClip {
    pub boundary: LwPolyline,
    #[serde(default = "yes")]
    pub on: bool,
    #[serde(default)]
    pub inverted: bool,
    #[serde(default)]
    pub front: Option<f64>,
    #[serde(default)]
    pub back: Option<f64>,
}
fn unit_scale() -> Vec3 {
    Vec3::new(1.0, 1.0, 1.0)
}
fn one_u() -> u32 {
    1
}
impl Insert {
    /// Block-to-world transform (2D part).
    pub fn transform(&self, base: Vec2) -> Mat3 {
        Mat3::translate(self.insert.xy())
            .then_before(Mat3::rotate(self.rotation))
            .then_before(Mat3::scale(self.scale.x, self.scale.y))
            .then_before(Mat3::translate(-base))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DimKind {
    /// Rotated linear dimension (horizontal = 0, vertical = 90°).
    Linear {
        rotation: f64,
    },
    Aligned,
    Angular,
    Angular3P,
    Diameter,
    Radius,
    Ordinate {
        x_type: bool,
    },
    ArcLength,
}
/// A dimension. Definition points follow DXF: `defpt` (10: dimension line point),
/// `p13`/`p14` (extension origins), `p15`/`p16` (arc/angle points), `text_mid` (11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dimension {
    pub kind: DimKind,
    pub defpt: Vec3,
    pub text_mid: Vec3,
    #[serde(default)]
    pub p13: Vec3,
    #[serde(default)]
    pub p14: Vec3,
    #[serde(default)]
    pub p15: Vec3,
    #[serde(default)]
    pub p16: Vec3,
    /// "" = measured value, "<>" inside = measurement placeholder, " " = suppressed.
    #[serde(default)]
    pub text: String,
    #[serde(default = "standard")]
    pub style: String,
    #[serde(default)]
    pub measurement: f64,
    #[serde(default)]
    pub text_rotation: f64,
    /// User moved the text (text_mid is authoritative).
    #[serde(default)]
    pub user_text_pos: bool,
    /// Anonymous block with the rendered geometry (from files); regenerated when edited.
    #[serde(default)]
    pub block: Option<String>,
    /// Per-dimension style overrides (DIMOVERRIDE): DimStyle field names (camelCase) → values,
    /// merged over the named style.
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub overrides: serde_json::Map<String, serde_json::Value>,
    /// Associativity: which definition points follow which objects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assoc: Vec<DimAssoc>,
    /// Oblique extension lines, jogs, breaks and inspection frames.
    #[serde(default, skip_serializing_if = "DimMarks::is_empty")]
    pub marks: DimMarks,
}

/// What dimension edits add to a dimension's drawing: DIMEDIT Oblique, DIMJOGLINE, DIMJOGGED,
/// DIMBREAK and DIMINSPECT.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DimMarks {
    /// Angle (radians) of the extension lines of a linear or aligned dimension; None =
    /// perpendicular to the dimension line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oblique: Option<f64>,
    /// A jog on the dimension line of a linear or aligned dimension, at this point (DIMJOGLINE).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jog_line: Option<Vec3>,
    /// A jogged radius dimension (DIMJOGGED).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jogged: Option<JoggedRadius>,
    /// Gaps in the dimension and extension lines (DIMBREAK).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub breaks: Vec<DimBreak>,
    /// Inspection frame, label and rate (DIMINSPECT).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inspect: Option<Inspection>,
    /// Flip that end's arrowhead to point the other way (grip right-click "Flip Arrow"; cosmetic
    /// only, like AutoCAD's — the measurement and extension lines are unchanged). For a linear
    /// or aligned dimension, `flip1` is the `p13`/first-extension-line end, `flip2` the
    /// `p14`/second. A radius or diameter dimension has only one arrowhead, at `defpt`; its grip
    /// reuses `flip1` (`flip2` is unused for those dimension kinds, so there is no clash).
    #[serde(default)]
    pub flip1: bool,
    #[serde(default)]
    pub flip2: bool,
}

impl DimMarks {
    pub fn is_empty(&self) -> bool {
        *self == DimMarks::default()
    }

    /// Transform the points and angles (part of [`EntityKind::transform`]).
    fn transform(&mut self, t3: &dyn Fn(&mut Vec3), rot: f64, s: f64, mirror: bool) {
        if let Some(a) = &mut self.oblique {
            *a = cadcraft_geom::norm_angle(if mirror { rot - (*a - rot) } else { *a + rot });
        }
        if let Some(j) = &mut self.jog_line {
            t3(j);
        }
        if let Some(j) = &mut self.jogged {
            t3(&mut j.center);
            t3(&mut j.jog);
        }
        for b in &mut self.breaks {
            t3(&mut b.at);
            b.size *= s;
        }
    }
}

/// The definition of a jogged radius dimension: the dimension line starts at an overriding
/// centre and jogs on its way to the arc.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JoggedRadius {
    /// Where the dimension line starts instead of the true centre.
    pub center: Vec3,
    /// The middle of the jog.
    pub jog: Vec3,
}

/// A gap in a dimension's lines: everything within `size / 2` of `at` is left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DimBreak {
    pub at: Vec3,
    pub size: f64,
    /// Made by DIMBREAK Auto (recomputed by the next Auto) rather than picked by hand.
    pub auto: bool,
}

/// An inspection dimension (DIMINSPECT).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Inspection {
    /// Frame shape: 0 round ends, 1 angular ends, 2 none.
    pub shape: u8,
    /// Text left of the value ("" = none).
    pub label: String,
    /// Inspection rate right of the value ("" = none).
    pub rate: String,
}

/// A dimension definition point that follows an object (associative dimensions).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DimAssoc {
    /// Definition point: "defpt", "p13", "p14", "p15" or "p16".
    pub point: String,
    /// The object it is attached to.
    pub handle: Handle,
    pub snap: AssocSnap,
}

/// Where on the object an associative definition point sits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssocSnap {
    /// Start point of a line/arc (or polyline vertex 0).
    Start,
    /// End point of a line/arc.
    End,
    Mid,
    /// Centre of a circle/arc.
    Center,
    /// On a circle/arc at a fixed angle (radians) from its centre.
    OnCircle {
        angle: f64,
    },
    /// Intersection of this (line) object with another line.
    Intersection {
        other: Handle,
    },
    /// Vertex `index` of a polyline.
    Vertex {
        index: usize,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leader {
    pub vertices: Vec<Vec3>,
    #[serde(default = "yes")]
    pub arrow: bool,
    #[serde(default)]
    pub spline: bool,
    #[serde(default = "standard")]
    pub style: String,
}
fn yes() -> bool {
    true
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MLeader {
    pub leaders: Vec<Vec<Vec3>>,
    pub landing: Vec3,
    pub dogleg: f64,
    pub text: Option<MText>,
    #[serde(default = "standard")]
    pub style: String,
    #[serde(default = "one")]
    pub arrow_size: f64,
    /// Leader lines are smooth curves through their points (leader type Spline). An empty
    /// `leaders` is a multileader without a leader line (leader type None).
    #[serde(default)]
    pub spline: bool,
    /// Block content in place of the text: a block reference placed at the landing.
    #[serde(default)]
    pub block: Option<Insert>,
    /// Per-instance leader line colour override (DXF MULTILEADER group 91, "Leader Line
    /// Color"). `None` inherits the entity's own layer/ByLayer colour, as for any other leader
    /// line; `Some` overrides it regardless of the object's own `Common::color`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader_color: Option<Color>,
    /// Per-instance leader line linetype override (DXF MULTILEADER group 341, "Leader
    /// LineType ID", a handle to a loaded LTYPE; here, its name). `None` inherits the entity's
    /// own `Common::linetype`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader_linetype: Option<String>,
    /// Per-instance arrowhead override (DXF MULTILEADER group 342, "Arrowhead ID", a handle to
    /// the arrow's block; here, its name — the same DIMBLK-style name `DimStyle::arrow_block1`/
    /// `arrow_block2` already use). `None` inherits the closed-filled default. A custom
    /// (non-built-in) name is stored and round-tripped faithfully but rendered as closed
    /// filled: the same documented, already-precedented limitation as DimStyle's own custom
    /// arrow blocks (docs/gaps.md F7) — no custom arrow-block geometry renderer exists yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrowhead: Option<String>,
    /// Draw a rectangle around the text content's own bounding box (DXF MULTILEADER group 292,
    /// "Enable Frame Text"). Only meaningful with MText content; has no effect on block content.
    #[serde(default)]
    pub text_frame: bool,
}

impl MLeader {
    /// Each leader line as drawn: through its points to the landing, smoothed for spline leaders.
    pub fn leader_paths(&self) -> Vec<Vec<Vec2>> {
        self.leaders
            .iter()
            .map(|l| {
                let pts: Vec<Vec2> = l.iter().map(|v| v.xy()).chain(std::iter::once(self.landing.xy())).collect();
                if self.spline && pts.len() > 2 { GSpline::from_fit_points(&pts).tessellate(1e-3) } else { pts }
            })
            .collect()
    }
}
/// A hatch boundary loop: closed polyline with bulges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HatchLoop {
    pub vertices: Vec<PolyVertex>,
    #[serde(default)]
    pub outer: bool,
    /// The objects the loop was made from (DXF group 97 count, 330 handles): an associative
    /// hatch re-fills the loop from them when they change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Handle>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hatch {
    pub pattern: String,
    pub solid: bool,
    pub loops: Vec<HatchLoop>,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default)]
    pub angle: f64,
    #[serde(default)]
    pub associative: bool,
    /// 0 normal (odd parity), 1 outer, 2 ignore.
    #[serde(default)]
    pub style: u8,
    #[serde(default)]
    pub elevation: f64,
    /// Gradient fill: name + second colour.
    #[serde(default)]
    pub gradient: Option<Gradient>,
    #[serde(default)]
    pub origin: Vec2,
    #[serde(default)]
    pub background: Option<Color>,
    /// The pattern's line families as a file defined them, for a pattern that isn't in the
    /// standard library (unit scale and angle, like the library's; empty otherwise).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pattern_lines: Vec<crate::library::PatternLine>,
    /// True for an MPOLYGON (DXF group 70, its version, is unrelated; CADCraft draws and edits
    /// an MPolygon exactly like a Hatch — AutoCAD's own ObjectARX reference describes
    /// AcDbMPolygon as wrapping an internal AcDbHatch — and keeps only this flag to tell MPOLYGON
    /// and HATCH apart on save).
    #[serde(default)]
    pub mpolygon: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gradient {
    pub name: String,
    pub color1: Color,
    pub color2: Color,
    #[serde(default)]
    pub angle: f64,
    #[serde(default)]
    pub centered: bool,
}
/// SOLID / TRACE: up to four corners (DXF order 1,2,4,3 when drawn).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solid {
    pub corners: [Vec3; 4],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face3d {
    pub corners: [Vec3; 4],
    #[serde(default)]
    pub hidden_edges: u8,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RayLine {
    pub base: Vec3,
    pub dir: Vec3,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub center: Vec3,
    pub width: f64,
    pub height: f64,
    /// Model-space WCS point at the paper viewport's center (not the DXF DCS offset).
    pub view_center: Vec2,
    pub view_height: f64,
    /// Plan-view rotation from model WCS to display axes, in radians (DXF group 51).
    #[serde(default)]
    pub twist: f64,
    /// Native WCS view target; retained separately from the effective WCS center.
    #[serde(default)]
    pub view_target: Vec3,
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub frozen_layers: Vec<String>,
    /// Per-viewport layer colour overrides (VP Color in the Layer Properties Manager).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer_colors: Vec<(String, Color)>,
    /// The paper-space entity whose outline clips the viewport (a closed polyline, circle,
    /// ellipse or spline; DXF group 340). `None`: the rectangle `center`/`width`/`height`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Handle>,
    /// Display on (MVIEW ON/OFF). An off viewport shows its border but no model space.
    #[serde(default = "yes")]
    pub on: bool,
}
impl Default for Viewport {
    fn default() -> Self {
        Viewport {
            center: Vec3::ZERO,
            width: 1.0,
            height: 1.0,
            view_center: Vec2::ZERO,
            view_height: 1.0,
            twist: 0.0,
            view_target: Vec3::ZERO,
            id: 0,
            locked: false,
            frozen_layers: Vec::new(),
            layer_colors: Vec::new(),
            clip: None,
            on: true,
        }
    }
}
impl Viewport {
    /// Shared plan-view projection for rendering, snapping, MSPACE and CHSPACE.
    /// Invalid input-derived geometry has no usable projection.
    pub fn model_to_paper(&self) -> Option<Mat3> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if !self.center.is_finite()
            || !self.view_center.is_finite()
            || !self.view_target.is_finite()
            || !self.twist.is_finite()
            || ![self.width, self.height, self.view_height].into_iter().all(positive)
        {
            return None;
        }
        let scale = self.height / self.view_height;
        if !positive(scale) || !positive(1.0 / scale) {
            return None;
        }
        let xf = Mat3::translate(self.center.xy())
            .then_before(Mat3::scale(scale, scale))
            .then_before(Mat3::rotate(self.twist))
            .then_before(Mat3::translate(-self.view_center));
        [xf.a, xf.b, xf.c, xf.d, xf.e, xf.f].into_iter().all(f64::is_finite).then_some(xf)
    }

    pub fn paper_to_model(&self) -> Option<Mat3> {
        let xf = self.model_to_paper()?.inverse()?;
        [xf.a, xf.b, xf.c, xf.d, xf.e, xf.f].into_iter().all(f64::is_finite).then_some(xf)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub insert: Vec3,
    /// One pixel's width (U) and height (V) vectors in drawing units.
    pub u: Vec3,
    pub v: Vec3,
    /// Image size in pixels.
    pub size: Vec2,
    /// The image file (its IMAGEDEF object's path).
    pub path: String,
    /// The image definition's name (its key in the drawing's image dictionary).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Clip boundary in pixel coordinates (origin at the top-left corner of the image, y down):
    /// two opposite corners of a rectangle, or a polygon's vertices. Empty: the whole image.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clip: Vec<Vec2>,
    /// The clip boundary is applied.
    #[serde(default)]
    pub clipping: bool,
    /// Display flags: 1 show the image, 2 show it when not aligned with the screen, 4 use the
    /// clip boundary, 8 transparency on.
    #[serde(default = "image_display")]
    pub display: u16,
    /// Brightness, contrast and fade, 0..=100.
    #[serde(default = "image_fifty")]
    pub brightness: u8,
    #[serde(default = "image_fifty")]
    pub contrast: u8,
    #[serde(default)]
    pub fade: u8,
    /// The definition's default size of one pixel and its resolution unit (0 none, 2 cm, 5 inch).
    #[serde(default = "image_pixel")]
    pub pixel_size: Vec2,
    #[serde(default)]
    pub resolution_units: u8,
}
fn image_display() -> u16 {
    7
}
fn image_fifty() -> u8 {
    50
}
fn image_pixel() -> Vec2 {
    Vec2::new(1.0, 1.0)
}
impl Default for Image {
    fn default() -> Self {
        Image {
            insert: Vec3::ZERO,
            u: Vec3::new(1.0, 0.0, 0.0),
            v: Vec3::new(0.0, 1.0, 0.0),
            size: Vec2::new(1.0, 1.0),
            path: String::new(),
            name: String::new(),
            clip: Vec::new(),
            clipping: false,
            display: image_display(),
            brightness: image_fifty(),
            contrast: image_fifty(),
            fade: 0,
            pixel_size: image_pixel(),
            resolution_units: 0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wipeout {
    pub boundary: Vec<Vec2>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableCell {
    pub text: String,
    #[serde(default)]
    pub merged: Option<(u32, u32)>,
    /// The cell's own cell style; empty: its row's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// A formula (`=Sum(A1:B3)`); `text` holds its value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// The cell's own text height (DXF 140 in the cell record), before the table's scale;
    /// `None`: its cell style's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_height: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub insert: Vec3,
    pub col_widths: Vec<f64>,
    pub row_heights: Vec<f64>,
    pub cells: Vec<Vec<TableCell>>,
    #[serde(default = "standard")]
    pub style: String,
    #[serde(default = "default_text_h")]
    pub text_height: f64,
    /// First row is a title (merged across, larger text).
    #[serde(default)]
    pub title: bool,
    /// The row after the title holds column headers.
    #[serde(default)]
    pub header: bool,
    /// The cell style of each row; missing or empty: by position (Title, Header, Data).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub row_styles: Vec<String>,
    /// Table breaking (TABLEBREAK): the table drawn in several parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breaks: Option<crate::TableBreak>,
    /// The CSV file the cells come from (DATALINK).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_link: Option<crate::DataLink>,
}
fn default_text_h() -> f64 {
    0.18
}
mod region;
pub use region::*;

/// The `PE_URL` extended-data application name an entity's hyperlink is stored under (matches
/// Autodesk's own convention, read by `cadcraft_io::pdf`'s PDF export and
/// [`Common::hyperlink`]/[`Common::set_hyperlink`]).
pub const HYPERLINK_APP: &str = "PE_URL";

/// Hostile-input cap on a hyperlink's length, mirroring `cadcraft_io::pdf`'s own `MAX_URL`.
pub const MAX_HYPERLINK_LEN: usize = 2048;

impl Common {
    /// This entity's hyperlink (`PE_URL` extended data), if any.
    pub fn hyperlink(&self) -> Option<String> {
        let start = self.xdata.iter().position(|t| t.code == 1001 && t.value.eq_ignore_ascii_case(HYPERLINK_APP))?;
        self.xdata.get(start + 1..)?.iter().take_while(|t| t.code != 1001).find(|t| t.code == 1000).map(|t| t.value.clone())
    }

    /// Set (`Some`) or clear (`None`) this entity's hyperlink, replacing any existing `PE_URL`
    /// extended-data app block in place (other applications' xdata is untouched). The caller is
    /// responsible for validating `url` first (see `cmd::props::run_hyperlink`'s scheme/length
    /// checks) — this just stores whatever string it is given.
    pub fn set_hyperlink(&mut self, url: Option<&str>) {
        if let Some(start) = self.xdata.iter().position(|t| t.code == 1001 && t.value.eq_ignore_ascii_case(HYPERLINK_APP)) {
            let end = self.xdata[start + 1..].iter().position(|t| t.code == 1001).map_or(self.xdata.len(), |i| start + 1 + i);
            self.xdata.drain(start..end);
        }
        if let Some(u) = url {
            self.xdata.push(RawTag { code: 1001, value: HYPERLINK_APP.into() });
            self.xdata.push(RawTag { code: 1000, value: u.to_string() });
        }
    }
}

/// A raw DXF group: kept for round-tripping entities we do not model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawTag {
    pub code: i32,
    pub value: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unknown {
    pub dxf_type: String,
    pub tags: Vec<RawTag>,
    /// Exact source-file record bytes of a DWG entity whose binary layout CADCraft's DWG bridge
    /// doesn't model (a proxy entity, another application's custom class, …): present only when
    /// the entity was read from a DWG whose decoder kept its raw bytes for a lossless round
    /// trip. Saving back to DWG at the same version reuses them verbatim instead of CADCraft's
    /// DXF text bridge losing the only copy that could ever write the entity back (#528/FF1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_dwg: Option<NativeDwg>,
}

/// A DWG entity's or non-graphical object's raw merged-stream record, kept so an unchanged one
/// writes back to DWG byte for byte instead of CADCraft's DXF intermediate bridge losing it (the
/// bridge carries text group codes, not binary records) and the save falling back to a rejection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NativeDwg {
    /// The DWG object type code the record was read with (0 for objects, which have none).
    pub type_code: i16,
    /// Handle-stream bit count the record needs to be re-framed with (R2010+ DWG).
    pub handle_bits: i64,
    /// The DWG version code (e.g. `"AC1032"`) the bytes are valid for: a save at a different
    /// version can't reuse them, since the record layout isn't the same across versions.
    pub version: String,
    /// The exact merged-stream record bytes, between the length prefix and the CRC trailer.
    pub data: Vec<u8>,
}

/// A clean-room, axis-aligned 3D box solid primitive — Phase 3's first solid kind.
///
/// This is deliberately **not** a real `3DSOLID`/ACIS BREP (no public specification describes
/// ACIS's binary format in enough detail to reproduce clean-room, and the repo's own ADR
/// (`plan/adr/0001-geometry-libraries.md`) rejects GPL/LGPL kernels such as OpenCASCADE that
/// could read/write it). It is CADCraft's own simplified representation: one minimum corner
/// plus positive extents along X/Y/Z, always axis-aligned to the WCS. [`BoxUnion`] is the only
/// boolean result kind that exists yet, built from the same AABB-slicing math two boxes allow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Box3d {
    /// The minimum (lowest x/y/z) corner.
    pub corner: Vec3,
    /// Positive extents along X, Y and Z from `corner`. Zero or negative on any axis is a
    /// degenerate box; callers (the `box` command) reject it before an entity is ever created.
    pub size: Vec3,
}

impl Box3d {
    /// The maximum (highest x/y/z) corner.
    pub fn max_corner(&self) -> Vec3 {
        Vec3::new(self.corner.x + self.size.x, self.corner.y + self.size.y, self.corner.z + self.size.z)
    }

    /// All finite and strictly positive on every axis.
    pub fn is_valid(&self) -> bool {
        self.corner.is_finite() && self.size.is_finite() && self.size.x > 1e-9 && self.size.y > 1e-9 && self.size.z > 1e-9
    }

    /// The 8 corners, low-Z face first then high-Z face, both in the same XY winding order.
    pub fn corners(&self) -> [Vec3; 8] {
        let c = self.corner;
        let m = self.max_corner();
        [
            Vec3::new(c.x, c.y, c.z),
            Vec3::new(m.x, c.y, c.z),
            Vec3::new(m.x, m.y, c.z),
            Vec3::new(c.x, m.y, c.z),
            Vec3::new(c.x, c.y, m.z),
            Vec3::new(m.x, c.y, m.z),
            Vec3::new(m.x, m.y, m.z),
            Vec3::new(c.x, m.y, m.z),
        ]
    }

    /// Axis-aligned overlap of two boxes, or `None` when they don't intersect on every axis
    /// (touching-but-not-overlapping, i.e. zero-volume contact, counts as no overlap).
    pub fn intersection(&self, other: &Box3d) -> Option<Box3d> {
        let a_max = self.max_corner();
        let b_max = other.max_corner();
        let lo = Vec3::new(self.corner.x.max(other.corner.x), self.corner.y.max(other.corner.y), self.corner.z.max(other.corner.z));
        let hi = Vec3::new(a_max.x.min(b_max.x), a_max.y.min(b_max.y), a_max.z.min(b_max.z));
        let size = Vec3::new(hi.x - lo.x, hi.y - lo.y, hi.z - lo.z);
        let b = Box3d { corner: lo, size };
        b.is_valid().then_some(b)
    }
}

/// The result of unioning two or more [`Box3d`] solids: CADCraft's first (and so far only)
/// boolean modelling operation. Stored as the exact set of source boxes rather than a merged
/// BREP — correct for any axis-aligned input, since the volume and the bounding box of the
/// union are both exact, and rendering/export can draw each source box; a true merged boundary
/// (fewer, larger coplanar faces) is explicitly out of this slice's scope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoxUnion {
    pub boxes: Vec<Box3d>,
}

impl BoxUnion {
    /// The union's own axis-aligned bounding box (the smallest box containing every source box).
    pub fn bounds(&self) -> Option<Box3d> {
        let mut it = self.boxes.iter();
        let first = it.next()?;
        let mut lo = first.corner;
        let mut hi = first.max_corner();
        for b in it {
            let m = b.max_corner();
            lo = Vec3::new(lo.x.min(b.corner.x), lo.y.min(b.corner.y), lo.z.min(b.corner.z));
            hi = Vec3::new(hi.x.max(m.x), hi.y.max(m.y), hi.z.max(m.z));
        }
        Some(Box3d { corner: lo, size: Vec3::new(hi.x - lo.x, hi.y - lo.y, hi.z - lo.z) })
    }

    /// Exact volume by inclusion-exclusion over pairwise intersections. Correct for 2 boxes
    /// (this slice's only produced case); for 3+ it under/over-counts triple+ overlaps, which is
    /// a disclosed, bounded limitation (documented, not silently wrong by omission) rather than
    /// a general N-box exact-volume solver.
    pub fn volume(&self) -> f64 {
        let sum: f64 = self.boxes.iter().map(|b| b.size.x * b.size.y * b.size.z).sum();
        let mut overlap = 0.0;
        for i in 0..self.boxes.len() {
            for j in (i + 1)..self.boxes.len() {
                if let Some(ix) = self.boxes[i].intersection(&self.boxes[j]) {
                    overlap += ix.size.x * ix.size.y * ix.size.z;
                }
            }
        }
        (sum - overlap).max(0.0)
    }
}

/// A clean-room, axis-aligned, upright circular cylinder solid primitive — AutoCAD's simplest
/// CYLINDER prompt shape (base centre point, radius, height). Like [`Box3d`], this is
/// deliberately **not** a real `3DSOLID`/ACIS BREP (see `Box3d`'s own doc comment for why); it
/// is CADCraft's own simplified representation: no tapered/elliptical cylinder in this slice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cylinder3d {
    /// Centre of the base (bottom) circle.
    pub base_center: Vec3,
    /// Base and top radius (equal; always a right circular cylinder).
    pub radius: f64,
    /// Height along +Z from `base_center`.
    pub height: f64,
}

impl Cylinder3d {
    /// Finite centre, and a finite, strictly positive radius and height.
    pub fn is_valid(&self) -> bool {
        self.base_center.is_finite() && self.radius.is_finite() && self.radius > 1e-9 && self.height.is_finite() && self.height > 1e-9
    }
}

/// A clean-room sphere solid primitive: centre point and radius. See [`Box3d`]'s own doc
/// comment for why this isn't a real `3DSOLID`/ACIS BREP.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sphere3d {
    pub center: Vec3,
    pub radius: f64,
}

impl Sphere3d {
    /// Finite centre and a finite, strictly positive radius.
    pub fn is_valid(&self) -> bool {
        self.center.is_finite() && self.radius.is_finite() && self.radius > 1e-9
    }
}

/// A clean-room, axis-aligned solid wedge primitive — AutoCAD's simplest WEDGE prompt shape:
/// defined exactly like [`Box3d`] (minimum corner plus positive X/Y/Z extents), but the top
/// face's edge at `corner.x + size.x` (the "other corner" side) is collapsed to the bottom, so
/// the solid tapers from full height `size.z` at the low-X end down to zero at the high-X end —
/// real AutoCAD's own documented convention (its WEDGE command always slopes "in the positive
/// X-axis direction of the UCS", full height at the first corner, zero at the other corner).
/// Like `Box3d`, this is deliberately **not** a real `3DSOLID`/ACIS BREP (see `Box3d`'s own doc
/// comment for why); it is CADCraft's own simplified representation: no rotated/centred wedge
/// in this slice, same scope `Box3d` itself discloses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wedge3d {
    /// The minimum (lowest x/y/z) corner — the tall end of the slope.
    pub corner: Vec3,
    /// Positive extents along X, Y and Z from `corner`. The slope runs along X: full height
    /// (`size.z`) at `corner.x`, zero height at `corner.x + size.x`. Zero or negative on any
    /// axis is a degenerate wedge; callers (the `wedge` command) reject it before an entity is
    /// ever created.
    pub size: Vec3,
}

impl Wedge3d {
    /// The maximum (highest x/y/z) corner of the wedge's bounding box (the box it tapers from).
    pub fn max_corner(&self) -> Vec3 {
        Vec3::new(self.corner.x + self.size.x, self.corner.y + self.size.y, self.corner.z + self.size.z)
    }

    /// All finite and strictly positive on every axis (same invariant as [`Box3d::is_valid`]).
    pub fn is_valid(&self) -> bool {
        self.corner.is_finite() && self.size.is_finite() && self.size.x > 1e-9 && self.size.y > 1e-9 && self.size.z > 1e-9
    }
}

/// A clean-room, axis-aligned, upright circular cone/frustum solid primitive — AutoCAD's own
/// CONE prompt shape (base centre point, base radius, height along +Z, and an optional top
/// radius for a frustum). Like [`Cylinder3d`], this is deliberately **not** a real
/// `3DSOLID`/ACIS BREP (see [`Box3d`]'s own doc comment for why); it is CADCraft's own
/// simplified representation: no elliptical or tilted cone in this slice. `top_radius`
/// defaults to `0.0` for a true point-apex cone, but a nonzero value is equally valid — real
/// AutoCAD's own CONE command produces a frustum (truncated cone) from the same entity family
/// when a top radius is given, and a frustum whose `top_radius` is *greater* than
/// `base_radius` (widening going up) is a legitimate AutoCAD CONE too, not rejected here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cone3d {
    /// Centre of the base (bottom) circle.
    pub base_center: Vec3,
    /// Base radius.
    pub base_radius: f64,
    /// Height along +Z from `base_center`.
    pub height: f64,
    /// Top (apex) radius: `0.0` for a true cone, positive for a frustum. Serde-defaulted so
    /// older/foreign JSON omitting it still deserialises as a true cone.
    #[serde(default)]
    pub top_radius: f64,
}

impl Cone3d {
    /// Finite centre; finite, strictly positive base radius and height; finite, non-negative
    /// top radius (`0.0` = point apex). `top_radius` is allowed to exceed `base_radius` — a
    /// widening frustum is a valid real AutoCAD CONE, not a degenerate one.
    pub fn is_valid(&self) -> bool {
        self.base_center.is_finite()
            && self.base_radius.is_finite()
            && self.base_radius > 1e-9
            && self.height.is_finite()
            && self.height > 1e-9
            && self.top_radius.is_finite()
            && self.top_radius >= 0.0
    }

    /// `true` when this is a truncated cone (frustum) rather than a true point-apex cone.
    pub fn is_frustum(&self) -> bool {
        self.top_radius > 1e-9
    }

    /// The larger of the base/top radius — the cone/frustum's top-down plan-view footprint
    /// radius (the widest circle the solid projects to when viewed from above).
    pub fn footprint_radius(&self) -> f64 {
        self.base_radius.max(self.top_radius)
    }
}

/// A clean-room, axis-aligned, upright circular torus solid primitive — AutoCAD's own TORUS
/// prompt shape: a centre point, `radius1` (the distance from the centre to the centre of the
/// tube — i.e. the radius of the circular path the tube sweeps) and `radius2` (the tube's own
/// cross-section radius). Like [`Cylinder3d`]/[`Sphere3d`]/[`Cone3d`], this is deliberately
/// **not** a real `3DSOLID`/ACIS BREP (see [`Box3d`]'s own doc comment for why); it is
/// CADCraft's own simplified representation: always upright (its axis parallel to Z, the torus
/// itself bisected by and parallel to the centre's XY plane — real AutoCAD's own documented
/// TORUS convention), no 3P/2P/TTR construction, no tilted torus in this slice.
///
/// `radius2 > radius1` is a legitimate real AutoCAD torus — a *self-intersecting* torus (the
/// tube is fatter than the path it sweeps, so it has no centre hole) — confirmed from
/// Autodesk's own public TORUS documentation and from published AutoCAD reference material
/// (not guessed): "You can draw a torus with no centre, a self-intersecting torus, by
/// specifying that the radius of the tube is greater than the radius of the torus." It is
/// accepted here as valid, not rejected. A *negative* `radius1` (AutoCAD's separately
/// documented "football"-shaped torus, `radius1 < 0` and `|radius2| > |radius1|`) is explicitly
/// out of this slice's scope, same disclosed-limitation shape `Cone3d`'s own doc comment uses
/// for what it doesn't cover — `radius1` must be positive here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Torus3d {
    /// Centre of the torus.
    pub center: Vec3,
    /// Distance from the centre to the centre of the tube (the radius of the circular path the
    /// tube sweeps around the centre).
    pub radius1: f64,
    /// The tube's own cross-section radius. May exceed `radius1` (a self-intersecting torus
    /// with no centre hole) — a legitimate real AutoCAD TORUS, not rejected here.
    pub radius2: f64,
}

impl Torus3d {
    /// Finite centre; finite, strictly positive `radius1`; finite, strictly positive `radius2`.
    /// `radius2` is allowed to exceed `radius1` — a self-intersecting torus is a valid real
    /// AutoCAD TORUS, not a degenerate one.
    pub fn is_valid(&self) -> bool {
        self.center.is_finite() && self.radius1.is_finite() && self.radius1 > 1e-9 && self.radius2.is_finite() && self.radius2 > 1e-9
    }

    /// `true` when the tube radius exceeds the path radius: a self-intersecting torus with no
    /// centre hole (real AutoCAD's own documented case, not a degenerate one).
    pub fn is_self_intersecting(&self) -> bool {
        self.radius2 > self.radius1
    }

    /// The torus's top-down plan-view footprint radius: the outer edge of the tube as seen from
    /// above — the exact silhouette radius of the real solid, `radius1 + radius2`.
    pub fn footprint_radius(&self) -> f64 {
        self.radius1 + self.radius2
    }

    /// The inner-hole radius as seen from above, or `None` when the torus is self-intersecting
    /// (no centre hole to speak of).
    pub fn inner_radius(&self) -> Option<f64> {
        (!self.is_self_intersecting()).then_some(self.radius1 - self.radius2)
    }
}

/// A clean-room, axis-aligned, upright regular-polygon pyramid solid primitive — AutoCAD's own
/// PYRAMID prompt shape: a base-centre point, a number of `sides` (3-32, confirmed from
/// Autodesk's own public PYRAMID documentation, not guessed), a `base_radius`, a `height` along
/// +Z, and an optional `top_radius` producing a frustum — the exact same frustum convention
/// [`Cone3d`]'s own `top_radius` already uses (a true point-apex pyramid when `top_radius` is
/// `0.0`, a truncated pyramid otherwise).
///
/// `base_radius`/`top_radius` are interpreted per `circumscribed`: when `false` (the default)
/// the radius is *inscribed* — the distance from the centre to the midpoint of a base edge (the
/// apothem) — matching real AutoCAD's own default for PYRAMID's radius prompt (confirmed from
/// Autodesk's own published PYRAMID walkthroughs showing the prompt's un-toggled state is
/// Inscribed, the same default as AutoCAD's long-standing POLYGON command shares this radius
/// convention with); when `true` the radius is *circumscribed* — the distance from the centre to
/// a base vertex. Both conventions are kept exactly as given (not pre-converted) so a value
/// read back out is bit-identical to the one put in; [`Pyramid3d::vertex_radius`] does the
/// inscribed-to-circumscribed conversion on demand wherever the true outer vertex radius is
/// needed (footprint, grips, DXF base polygon).
///
/// Deliberately out of scope this slice, disclosed rather than silently assumed, the same shape
/// [`Cone3d`]'s own doc comment uses for what it doesn't cover: AutoCAD's real PYRAMID also
/// supports an **Edge** option (defining the base by one polygon edge's length/two endpoints
/// instead of a centre + radius) and an explicit **base rotation** (the first base vertex's
/// bearing) — neither is represented here; the base polygon's first vertex is always placed
/// along local `+X` from `base_center` (zero rotation), matching [`Wedge3d`]'s own "no tilt, no
/// extra orientation parameter in this slice" convention. Like [`Box3d`]/[`Cone3d`]/[`Torus3d`],
/// this is deliberately **not** a real `3DSOLID`/ACIS BREP (see [`Box3d`]'s own doc comment for
/// why); it is CADCraft's own simplified representation: always upright (axis parallel to Z),
/// no 3D tilt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pyramid3d {
    /// Centre of the base (bottom) polygon.
    pub base_center: Vec3,
    /// Number of sides of the base polygon. Real AutoCAD PYRAMID accepts 3-32; validated by
    /// [`Pyramid3d::is_valid`], but geometry generation ([`Pyramid3d::base_polygon`]) also
    /// clamps defensively so a corrupted/hostile value never drives an unbounded allocation.
    pub sides: u32,
    /// Base radius, interpreted per `circumscribed` (see the struct's own doc comment).
    pub base_radius: f64,
    /// `false` (the default, matching real AutoCAD's own default for this prompt): `base_radius`/
    /// `top_radius` are inscribed (apothem) radii. `true`: they are circumscribed (vertex) radii.
    #[serde(default)]
    pub circumscribed: bool,
    /// Height along +Z from `base_center`.
    pub height: f64,
    /// Top (apex) radius, same `circumscribed` convention as `base_radius`: `0.0` for a true
    /// point-apex pyramid, positive for a frustum. Serde-defaulted so older/foreign JSON omitting
    /// it still deserialises as a true pyramid.
    #[serde(default)]
    pub top_radius: f64,
}

/// Most sides a [`Pyramid3d`] geometry generator will ever build, defensively clamping even
/// already-validated-looking input before any per-vertex allocation — real AutoCAD's own
/// documented PYRAMID maximum (see [`Pyramid3d`]'s own doc comment), never exceeded even for a
/// hostile/corrupted `sides` value that slipped past [`Pyramid3d::is_valid`].
pub const MAX_PYRAMID_SIDES: u32 = 32;
/// Fewest sides a [`Pyramid3d`] geometry generator will ever build (a degenerate polygon below
/// this has no real AutoCAD PYRAMID equivalent).
pub const MIN_PYRAMID_SIDES: u32 = 3;

impl Pyramid3d {
    /// Finite centre; `sides` within AutoCAD's own documented 3-32 range; finite, strictly
    /// positive `base_radius` and `height`; finite, non-negative `top_radius` (`0.0` = point
    /// apex). `top_radius` is allowed to exceed `base_radius` — a widening frustum — same as
    /// [`Cone3d::is_valid`] already allows for cones.
    pub fn is_valid(&self) -> bool {
        self.base_center.is_finite()
            && (MIN_PYRAMID_SIDES..=MAX_PYRAMID_SIDES).contains(&self.sides)
            && self.base_radius.is_finite()
            && self.base_radius > 1e-9
            && self.height.is_finite()
            && self.height > 1e-9
            && self.top_radius.is_finite()
            && self.top_radius >= 0.0
    }

    /// `true` when this is a truncated pyramid (frustum) rather than a true point-apex pyramid.
    pub fn is_frustum(&self) -> bool {
        self.top_radius > 1e-9
    }

    /// Converts an inscribed (apothem) or circumscribed (vertex) radius, per this pyramid's own
    /// `circumscribed` flag, to the true vertex (circumscribed) radius — the distance from the
    /// centre to a base/top corner, which is what the polygon's actual plan-view extent needs.
    /// `sides` is clamped to the same `[MIN_PYRAMID_SIDES, MAX_PYRAMID_SIDES]` range
    /// [`Pyramid3d::base_polygon`] uses, so this never divides by a degenerate `cos` for a
    /// corrupted `sides` value.
    fn vertex_radius(&self, radius: f64) -> f64 {
        if self.circumscribed || !radius.is_finite() || radius <= 0.0 {
            return radius;
        }
        let n = self.sides.clamp(MIN_PYRAMID_SIDES, MAX_PYRAMID_SIDES);
        let half_angle = std::f64::consts::PI / f64::from(n);
        let c = half_angle.cos();
        if c > 1e-9 { radius / c } else { radius }
    }

    /// The base polygon's true vertex radius (see [`Pyramid3d::vertex_radius`]).
    pub fn base_vertex_radius(&self) -> f64 {
        self.vertex_radius(self.base_radius)
    }

    /// The top polygon's true vertex radius (see [`Pyramid3d::vertex_radius`]); `0.0` for a true
    /// point-apex pyramid.
    pub fn top_vertex_radius(&self) -> f64 {
        self.vertex_radius(self.top_radius)
    }

    /// The pyramid/frustum's top-down plan-view footprint radius — the larger of the base/top
    /// vertex radius, matching [`Cone3d::footprint_radius`]'s own "larger of base/top" rule so a
    /// widening frustum's true plan-view extent is captured, not just its base.
    pub fn footprint_radius(&self) -> f64 {
        self.base_vertex_radius().max(self.top_vertex_radius())
    }

    /// `sides` regular-polygon vertices of radius `r` in WCS-XY around `base_center`, first
    /// vertex along local `+X` (zero rotation — see the struct's own doc comment for why), going
    /// counter-clockwise. `sides` is clamped to `[MIN_PYRAMID_SIDES, MAX_PYRAMID_SIDES]` so a
    /// corrupted/hostile value never drives an unbounded allocation even outside `is_valid`.
    fn polygon_at(&self, r: f64) -> Vec<Vec2> {
        let n = self.sides.clamp(MIN_PYRAMID_SIDES, MAX_PYRAMID_SIDES);
        let c = self.base_center.xy();
        (0..n)
            .map(|i| {
                let theta = 2.0 * std::f64::consts::PI * f64::from(i) / f64::from(n);
                c + Vec2::new(r * theta.cos(), r * theta.sin())
            })
            .collect()
    }

    /// The *base* polygon's exact vertices — its own true base radius, not the footprint (which
    /// may be wider for a widening frustum). This is what DXF writes as the honest round-trip
    /// representation (see `dxf_pyramid3d`'s own doc comment).
    pub fn base_polygon(&self) -> Vec<Vec2> {
        self.polygon_at(self.base_vertex_radius())
    }

    /// The pyramid/frustum's true top-down plan-view footprint polygon — same vertex count and
    /// orientation as [`Pyramid3d::base_polygon`], but at [`Pyramid3d::footprint_radius`] so a
    /// widening frustum's true, wider top-down extent is captured (same "larger of base/top"
    /// rule `footprint_radius` itself already applies).
    pub fn footprint_polygon(&self) -> Vec<Vec2> {
        self.polygon_at(self.footprint_radius())
    }
}

/// Phase 3's first general-purpose 3D boundary representation: an indexed triangle mesh (see
/// `cadcraft_geom::TriMesh`'s own doc comment for the vertex/triangle shape and its
/// `is_valid`/`bounds`/`volume` helpers, reused here rather than duplicated). Unlike every other
/// Phase 3 solid above, a `Mesh3d` is **not** restricted to an axis-aligned/upright footprint —
/// it is the result kind the cylinder/box BSP-tree boolean (`docs/phase3-boolean-ops-research.md`)
/// produces, and could equally hold a hand-authored or imported mesh in future. Like every other
/// Phase 3 solid, this is deliberately **not** a real `3DSOLID`/ACIS BREP (see [`Box3d`]'s own
/// doc comment for why); DXF/DWG round-trip follows the same disclosed-simplification
/// convention via a bounded 3DFACE-per-triangle write (see `cadcraft_io::dxf_mesh3d`).
pub type Mesh3d = TriMesh;

/// Where a [`Polysolid3d`]'s `width` sits relative to its own path vertices — real AutoCAD's own
/// documented POLYSOLID `Justify` option (confirmed from Autodesk's own public POLYSOLID command
/// reference: "Specifies where the width of the polysolid to be placed: at the center, left, or
/// right of the polysolid profile"). `Left`/`Right` are from the perspective of someone walking
/// along the path in vertex order: `Left` places the path itself on the solid's own left edge (the
/// solid extends entirely to the right of the path), `Right` the mirror of that, `Center` (real
/// AutoCAD's own default) splits `width` evenly on both sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PolysolidJustify {
    Left,
    #[default]
    Center,
    Right,
}

/// Most vertices a [`Polysolid3d`] path will ever hold — same defensive-cap shape
/// [`MAX_MLINE_VERTICES`] already uses for another open/closed vertex-chain entity, chosen
/// generously high (no real AutoCAD POLYSOLID path is anywhere near this long) so a
/// hostile/corrupted vertex count read from a file never drives an unbounded allocation.
pub const MAX_POLYSOLID_VERTICES: usize = 100_000;
/// Fewest vertices a [`Polysolid3d`] path can have (one segment needs two endpoints).
pub const MIN_POLYSOLID_VERTICES: usize = 2;

/// A clean-room, upright 3D polysolid — AutoCAD's own 8th solid-primitive-panel command,
/// POLYSOLID (confirmed from Autodesk's own public POLYSOLID command reference and from the
/// "Primitives" panel of the Solid ribbon tab in Autodesk's own published AutoCAD 3D tutorials,
/// which list it alongside Box/Cylinder/Cone/Sphere/Pyramid/Wedge/Torus — not guessed): a 3D
/// solid in the shape of a wall or series of walls, drawn like a 2D polyline but with constant
/// `height` and `width`. Like [`Box3d`]/[`Cylinder3d`]/[`Sphere3d`]/[`Wedge3d`]/[`Cone3d`]/
/// [`Torus3d`]/[`Pyramid3d`], this is deliberately **not** a real `3DSOLID`/ACIS BREP (see
/// [`Box3d`]'s own doc comment for why); it is CADCraft's own simplified representation: always
/// upright (extruded along +Z from a single flat `elevation` plane, no 3D tilt), and — disclosed
/// rather than silently assumed — **straight segments only**. Real AutoCAD's POLYSOLID also
/// supports curved (`Arc`) segments and converting an existing line/2D-polyline/arc/circle into a
/// polysolid (its `Object` option); neither is represented here, the same "disclosed, deferred"
/// shape [`Pyramid3d`]'s own doc comment uses for PYRAMID's Edge/rotation options it doesn't
/// cover. A genuinely non-planar path (varying Z per vertex) is likewise out of scope — every
/// vertex shares the one `elevation`, matching how a real DXF `LWPOLYLINE` (which this is written
/// as, see `dxf_polysolid3d`'s own doc comment) is itself always planar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Polysolid3d {
    /// The path's own vertices, in WCS XY, at least [`MIN_POLYSOLID_VERTICES`] of them. Real
    /// AutoCAD POLYSOLID calls these simply the profile's "points".
    pub points: Vec<Vec2>,
    /// The single Z plane every vertex lives on (see the struct's own doc comment).
    #[serde(default)]
    pub elevation: f64,
    /// Height along +Z from `elevation`. Real AutoCAD's own `PSOLHEIGHT` system variable.
    pub height: f64,
    /// Width of the solid, split across the path per `justify`. Real AutoCAD's own `PSOLWIDTH`
    /// system variable.
    pub width: f64,
    /// Where `width` sits relative to the path (see [`PolysolidJustify`]).
    #[serde(default)]
    pub justify: PolysolidJustify,
    /// `true` when the last vertex closes back to the first (real AutoCAD's own POLYSOLID
    /// `Close` option).
    #[serde(default)]
    pub closed: bool,
}

impl Polysolid3d {
    /// At least [`MIN_POLYSOLID_VERTICES`] finite points, no more than
    /// [`MAX_POLYSOLID_VERTICES`]; finite `elevation`; finite, strictly positive `height` and
    /// `width`; no two consecutive vertices coincide (a zero-length segment has no direction to
    /// offset by width, so it is rejected rather than silently producing a degenerate ribbon) —
    /// including the closing segment back to the first vertex when `closed`.
    pub fn is_valid(&self) -> bool {
        let n = self.points.len();
        if !(MIN_POLYSOLID_VERTICES..=MAX_POLYSOLID_VERTICES).contains(&n) {
            return false;
        }
        if !self.points.iter().all(|p| p.is_finite()) {
            return false;
        }
        if !self.elevation.is_finite() || !self.height.is_finite() || self.height <= 1e-9 || !self.width.is_finite() || self.width <= 1e-9 {
            return false;
        }
        let mut consecutive = self.points.windows(2).all(|w| w[0].dist(w[1]) > 1e-9);
        if consecutive && self.closed {
            consecutive = self.points[n - 1].dist(self.points[0]) > 1e-9;
        }
        consecutive
    }

    /// Each segment's own unit direction vector, path-vertex-order: `points.len() - 1` of them
    /// for an open path, or `points.len()` (the closing segment included last) for a closed one.
    /// A zero-length segment (never valid input, but defensively handled here too so a corrupted
    /// value slipping past [`Polysolid3d::is_valid`] never divides by zero) normalizes to
    /// [`Vec2::ZERO`], which [`Polysolid3d::vertex_left_normal`] already falls back around.
    fn segment_dirs(&self) -> Vec<Vec2> {
        let n = self.points.len();
        if n < 2 {
            return Vec::new();
        }
        let mut dirs: Vec<Vec2> = self.points.windows(2).map(|w| (w[1] - w[0]).normalized()).collect();
        if self.closed {
            dirs.push((self.points[0] - self.points[n - 1]).normalized());
        }
        dirs
    }

    /// The left-hand (counter-clockwise-perpendicular) unit normal this vertex's own offset
    /// ribbon edge should use: the average of its incoming and outgoing segment normals (a
    /// simple per-vertex miter, not length-compensated for sharp angles — disclosed rather than
    /// silently assumed; a very sharp turn can make the offset ribbon self-overlap near that
    /// vertex, the same category of simplification [`Torus3d::is_self_intersecting`]'s own
    /// "valid but self-intersecting" case already accepts for another primitive). An open
    /// path's two endpoints have only one adjacent segment, so they use that segment's own
    /// normal directly with no averaging.
    fn vertex_left_normal(&self, seg_normals: &[Vec2], i: usize) -> Vec2 {
        let n = self.points.len();
        if seg_normals.is_empty() {
            return Vec2::ZERO;
        }
        let m = seg_normals.len();
        let (prev, next) = if self.closed {
            (seg_normals[(i + m - 1) % m], seg_normals[i % m])
        } else if i == 0 {
            return seg_normals[0];
        } else if i == n - 1 {
            return seg_normals[m - 1];
        } else {
            (seg_normals[i - 1], seg_normals[i])
        };
        let avg = (prev + next).normalized();
        if avg.len2() > 1e-18 { avg } else { next }
    }

    /// `(left_dist, right_dist)`: how far the ribbon's left/right edge sits from the path,
    /// per [`PolysolidJustify`] (see that type's own doc comment for the exact convention).
    fn edge_offsets(&self) -> (f64, f64) {
        match self.justify {
            PolysolidJustify::Center => (self.width / 2.0, self.width / 2.0),
            PolysolidJustify::Left => (0.0, self.width),
            PolysolidJustify::Right => (self.width, 0.0),
        }
    }

    /// Every vertex's own left-hand unit normal, in path order (see
    /// [`Polysolid3d::vertex_left_normal`]).
    fn vertex_normals(&self) -> Vec<Vec2> {
        let seg_normals: Vec<Vec2> = self.segment_dirs().iter().map(|d| d.perp()).collect();
        (0..self.points.len()).map(|i| self.vertex_left_normal(&seg_normals, i)).collect()
    }

    /// The ribbon's left edge: each path vertex offset by `left_dist` along its own left normal.
    pub fn left_edge(&self) -> Vec<Vec2> {
        let (left, _) = self.edge_offsets();
        let normals = self.vertex_normals();
        self.points.iter().zip(normals).map(|(p, n)| *p + n * left).collect()
    }

    /// The ribbon's right edge: each path vertex offset by `right_dist` along the *opposite* of
    /// its own left normal.
    pub fn right_edge(&self) -> Vec<Vec2> {
        let (_, right) = self.edge_offsets();
        let normals = self.vertex_normals();
        self.points.iter().zip(normals).map(|(p, n)| *p - n * right).collect()
    }

    /// The polysolid's top-down plan-view footprint: for an open path, the full ribbon outline
    /// (left edge out, right edge back) tracing the real swept width exactly, vertex-for-vertex,
    /// at every join (no arc tessellation needed — every segment here is already straight). For
    /// a **closed** path the true footprint is an annulus (an outer loop and a separate, disjoint
    /// inner loop) that a single polygon can't represent; disclosed rather than silently
    /// approximated, this returns only the outer loop (the wider of the left/right edges,
    /// compared by enclosed area) — the same "outer silhouette shown, inner hole omitted"
    /// simplification [`Torus3d`]'s own top-down `prims()` arm already discloses for its inner
    /// hole.
    pub fn footprint_polygon(&self) -> Vec<Vec2> {
        if !self.closed {
            let mut poly = self.left_edge();
            let mut right = self.right_edge();
            right.reverse();
            poly.extend(right);
            return poly;
        }
        let left = self.left_edge();
        let right = self.right_edge();
        if signed_area(&left).abs() >= signed_area(&right).abs() { left } else { right }
    }
}

/// Twice the signed area of a polygon (the shoelace formula, without the final ÷2 — only the
/// relative magnitude matters to callers like [`Polysolid3d::footprint_polygon`]), `0.0` for
/// fewer than 3 points.
fn signed_area(pts: &[Vec2]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EntityKind {
    Line(Line),
    Point(Point),
    Circle(Circle),
    Arc(Arc),
    Ellipse(Ellipse),
    LwPolyline(LwPolyline),
    Polyline3d(Polyline3d),
    Spline(GSpline),
    Helix(Helix),
    Ray(RayLine),
    XLine(RayLine),
    Text(Text),
    MText(MText),
    AttDef(Attrib),
    Insert(Insert),
    Dimension(Dimension),
    MLine(MLine),
    Leader(Leader),
    MLeader(MLeader),
    Hatch(Hatch),
    Solid(Solid),
    Trace(Solid),
    Face3d(Face3d),
    Region(Region),
    Viewport(Viewport),
    Image(Image),
    Wipeout(Wipeout),
    Table(Table),
    Tolerance(crate::Tolerance),
    /// Phase 3's first 3D solid primitive: a clean-room, axis-aligned box (see [`Box3d`]).
    Box3d(Box3d),
    /// The result of UNION-ing two or more [`Box3d`]s (see [`BoxUnion`]).
    BoxUnion(BoxUnion),
    /// Phase 3's second 3D solid primitive: an axis-aligned, upright cylinder (see [`Cylinder3d`]).
    Cylinder3d(Cylinder3d),
    /// Phase 3's third 3D solid primitive: a sphere (see [`Sphere3d`]).
    Sphere3d(Sphere3d),
    /// Phase 3's fourth solid primitive: an axis-aligned wedge (see [`Wedge3d`]).
    Wedge3d(Wedge3d),
    /// Phase 3's fifth solid primitive: an upright cone/frustum (see [`Cone3d`]).
    Cone3d(Cone3d),
    /// Phase 3's sixth solid primitive: an upright torus (see [`Torus3d`]).
    Torus3d(Torus3d),
    /// Phase 3's seventh solid primitive: an upright regular-polygon pyramid/frustum (see
    /// [`Pyramid3d`]).
    Pyramid3d(Pyramid3d),
    /// A general-purpose indexed triangle mesh — the boundary representation the cylinder/box
    /// BSP-tree boolean produces (see [`Mesh3d`]'s own doc comment), and the only Phase 3 solid
    /// kind not restricted to an axis-aligned/upright footprint.
    Mesh3d(Mesh3d),
    /// Phase 3's eighth solid primitive: an upright wall-like polysolid (see [`Polysolid3d`]).
    Polysolid3d(Polysolid3d),
    Unknown(Unknown),
}

/// A primitive the entity decomposes into, for snapping, selection, trimming and rendering.
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Seg(Segment),
    Circle(GCircle),
    Ellipse(GEllipse),
    Spline(GSpline),
    Point(Vec2),
    /// An infinite line (`ray == false`) or a ray from `base` along `dir`.
    Infinite {
        base: Vec2,
        dir: Vec2,
        ray: bool,
    },
    /// A filled polygon (solids, wide polylines, hatch fill) — the outline is also selectable.
    Fill(Vec<Vec2>),
}

impl EntityKind {
    /// AutoCAD's object type name as shown in the Properties palette.
    pub fn type_name(&self) -> &'static str {
        match self {
            EntityKind::Line(_) => "Line",
            EntityKind::Point(_) => "Point",
            EntityKind::Circle(_) => "Circle",
            EntityKind::Arc(_) => "Arc",
            EntityKind::Ellipse(_) => "Ellipse",
            EntityKind::LwPolyline(_) => "Polyline",
            EntityKind::Polyline3d(_) => "3D Polyline",
            EntityKind::Spline(_) => "Spline",
            EntityKind::Helix(_) => "Helix",
            EntityKind::Ray(_) => "Ray",
            EntityKind::XLine(_) => "Xline",
            EntityKind::Text(_) => "Text",
            EntityKind::MText(_) => "MText",
            EntityKind::AttDef(_) => "Attribute Definition",
            EntityKind::Insert(_) => "Block Reference",
            EntityKind::Dimension(_) => "Dimension",
            EntityKind::MLine(_) => "MLine",
            EntityKind::Leader(_) => "Leader",
            EntityKind::MLeader(_) => "Multileader",
            EntityKind::Hatch(_) => "Hatch",
            EntityKind::Solid(_) => "2D Solid",
            EntityKind::Trace(_) => "Trace",
            EntityKind::Face3d(_) => "3D Face",
            EntityKind::Region(_) => "Region",
            EntityKind::Viewport(_) => "Viewport",
            EntityKind::Image(_) => "Raster Image",
            EntityKind::Wipeout(_) => "Wipeout",
            EntityKind::Table(_) => "Table",
            EntityKind::Tolerance(_) => "Tolerance",
            EntityKind::Box3d(_) => "3D Box",
            EntityKind::BoxUnion(_) => "3D Box (Union)",
            EntityKind::Cylinder3d(_) => "3D Cylinder",
            EntityKind::Sphere3d(_) => "3D Sphere",
            EntityKind::Wedge3d(_) => "3D Wedge",
            EntityKind::Cone3d(c) => {
                if c.is_frustum() {
                    "3D Frustum"
                } else {
                    "3D Cone"
                }
            }
            EntityKind::Torus3d(_) => "3D Torus",
            EntityKind::Pyramid3d(p) => {
                if p.is_frustum() {
                    "3D Pyramid Frustum"
                } else {
                    "3D Pyramid"
                }
            }
            EntityKind::Mesh3d(_) => "3D Mesh",
            EntityKind::Polysolid3d(_) => "3D Polysolid",
            EntityKind::Unknown(_) => "Proxy",
        }
    }
    /// DXF entity type name.
    pub fn dxf_name(&self) -> &str {
        match self {
            EntityKind::Line(_) => "LINE",
            EntityKind::Point(_) => "POINT",
            EntityKind::Circle(_) => "CIRCLE",
            EntityKind::Arc(_) => "ARC",
            EntityKind::Ellipse(_) => "ELLIPSE",
            EntityKind::LwPolyline(_) => "LWPOLYLINE",
            EntityKind::Polyline3d(_) => "POLYLINE",
            EntityKind::Spline(_) => "SPLINE",
            EntityKind::Helix(_) => "HELIX",
            EntityKind::Ray(_) => "RAY",
            EntityKind::XLine(_) => "XLINE",
            EntityKind::Text(_) => "TEXT",
            EntityKind::MText(_) => "MTEXT",
            EntityKind::AttDef(_) => "ATTDEF",
            EntityKind::Insert(_) => "INSERT",
            EntityKind::Dimension(_) => "DIMENSION",
            EntityKind::MLine(_) => "MLINE",
            EntityKind::Leader(_) => "LEADER",
            EntityKind::MLeader(_) => "MULTILEADER",
            EntityKind::Hatch(_) => "HATCH",
            EntityKind::Solid(_) => "SOLID",
            EntityKind::Trace(_) => "TRACE",
            EntityKind::Face3d(_) => "3DFACE",
            EntityKind::Region(_) => "REGION",
            EntityKind::Viewport(_) => "VIEWPORT",
            EntityKind::Image(_) => "IMAGE",
            EntityKind::Wipeout(_) => "WIPEOUT",
            EntityKind::Table(_) => "ACAD_TABLE",
            EntityKind::Tolerance(_) => "TOLERANCE",
            // Not a real 3DSOLID (no ACIS): written/read via dxf_box3d as 3DFACE + CADCRAFT
            // xdata, same simplification REGION already uses for ACIS-only content.
            EntityKind::Box3d(_) | EntityKind::BoxUnion(_) => "3DSOLID",
            // Same simplification, one tier simpler still: written/read via dxf_cylinder3d/
            // dxf_sphere3d as a plain CIRCLE (the exact footprint) + CADCRAFT xdata.
            EntityKind::Cylinder3d(_) | EntityKind::Sphere3d(_) => "3DSOLID",
            // Same simplification as Box3d (identical rectangular footprint): written/read via
            // dxf_wedge3d as a 3DFACE + CADCRAFT xdata.
            EntityKind::Wedge3d(_) => "3DSOLID",
            // Same simplification, one tier simpler: written/read via dxf_cone3d as a plain
            // CIRCLE (the exact base footprint) + CADCRAFT xdata, same as Cylinder3d/Sphere3d.
            EntityKind::Cone3d(_) => "3DSOLID",
            // Same simplification, one tier simpler still: written/read via dxf_torus3d as a
            // plain CIRCLE (the exact outer-edge footprint) + CADCRAFT xdata.
            EntityKind::Torus3d(_) => "3DSOLID",
            // Unlike the circular primitives above, a pyramid's true plan-view footprint is its
            // own N-sided base polygon (not a circle), so written/read via dxf_pyramid3d as a
            // closed LWPOLYLINE tracing the exact base polygon + CADCRAFT xdata.
            EntityKind::Pyramid3d(_) => "3DSOLID",
            // Same simplification: bounded 3DFACE-per-triangle + CADCRAFT xdata carrying the
            // exact mesh (`cadcraft_io::dxf_mesh3d`), never fabricated ACIS data.
            EntityKind::Mesh3d(_) => "3DSOLID",
            // Same simplification as Pyramid3d: a polysolid's true plan-view footprint is its
            // own swept-width ribbon polygon (not a circle), so written/read via
            // dxf_polysolid3d as a closed LWPOLYLINE tracing the path's own centreline (with
            // PSOLWIDTH carried as the native LWPOLYLINE const-width field) + CADCRAFT xdata.
            EntityKind::Polysolid3d(_) => "3DSOLID",
            EntityKind::Unknown(u) => u.dxf_type.as_str(),
        }
    }

    /// Geometric primitives in WCS (2D projection). Text/blocks/dimensions return their
    /// insertion points only; their full geometry comes from the renderer's expansion.
    pub fn prims(&self) -> Vec<Prim> {
        match self {
            EntityKind::Line(l) => vec![Prim::Seg(Segment::Line(GLine::new(l.a.xy(), l.b.xy())))],
            EntityKind::Point(p) => vec![Prim::Point(p.p.xy())],
            EntityKind::Circle(c) => vec![Prim::Circle(GCircle::new(c.center.xy(), c.radius))],
            EntityKind::Arc(a) => vec![Prim::Seg(Segment::Arc { arc: GArc::new(a.center.xy(), a.radius, a.start, a.end), ccw: true })],
            EntityKind::Ellipse(e) => {
                vec![Prim::Ellipse(GEllipse { center: e.center.xy(), major: e.major.xy(), ratio: e.ratio, start: e.start, end: e.end })]
            }
            EntityKind::LwPolyline(p) => {
                let pl = Polyline { vertices: p.vertices.clone(), closed: p.closed };
                pl.segments().into_iter().map(Prim::Seg).collect()
            }
            EntityKind::Polyline3d(p) => {
                let mut v: Vec<Prim> =
                    p.points.windows(2).filter_map(|w| Some(Prim::Seg(Segment::Line(GLine::new(w.first()?.xy(), w.get(1)?.xy()))))).collect();
                if p.closed
                    && let (Some(a), Some(b)) = (p.points.last(), p.points.first())
                {
                    v.push(Prim::Seg(Segment::Line(GLine::new(a.xy(), b.xy()))));
                }
                v
            }
            EntityKind::Spline(s) => vec![Prim::Spline(s.clone())],
            EntityKind::Helix(h) => vec![Prim::Spline(h.spline())],
            EntityKind::Ray(r) => vec![Prim::Infinite { base: r.base.xy(), dir: r.dir.xy().normalized(), ray: true }],
            EntityKind::XLine(r) => vec![Prim::Infinite { base: r.base.xy(), dir: r.dir.xy().normalized(), ray: false }],
            EntityKind::Solid(s) | EntityKind::Trace(s) => {
                let c = &s.corners;
                vec![Prim::Fill(vec![c[0].xy(), c[1].xy(), c[3].xy(), c[2].xy()])]
            }
            EntityKind::Face3d(f) => {
                let c = &f.corners;
                let pts = [c[0].xy(), c[1].xy(), c[2].xy(), c[3].xy(), c[0].xy()];
                pts.windows(2).filter_map(|w| Some(Prim::Seg(Segment::Line(GLine::new(*w.first()?, *w.get(1)?))))).collect()
            }
            EntityKind::Region(r) => r.segments().into_iter().map(Prim::Seg).collect(),
            EntityKind::Hatch(h) => {
                h.loops.iter().flat_map(|l| Polyline { vertices: l.vertices.clone(), closed: true }.segments()).map(Prim::Seg).collect()
            }
            EntityKind::Wipeout(w) => {
                let mut pts = w.boundary.clone();
                if let Some(f) = pts.first().copied() {
                    pts.push(f);
                }
                pts.windows(2).filter_map(|w| Some(Prim::Seg(Segment::Line(GLine::new(*w.first()?, *w.get(1)?))))).collect()
            }
            EntityKind::Viewport(v) => {
                let c = v.center.xy();
                let h = Vec2::new(v.width / 2.0, v.height / 2.0);
                let b = Bounds2::new(c - h, c + h).corners();
                (0..4).map(|i| Prim::Seg(Segment::Line(GLine::new(b[i], b[(i + 1) % 4])))).collect()
            }
            EntityKind::Leader(l) => {
                l.vertices.windows(2).filter_map(|w| Some(Prim::Seg(Segment::Line(GLine::new(w.first()?.xy(), w.get(1)?.xy()))))).collect()
            }
            EntityKind::Text(t) => vec![Prim::Point(t.insert.xy())],
            EntityKind::MText(t) => vec![Prim::Point(t.insert.xy())],
            EntityKind::AttDef(a) => vec![Prim::Point(a.text.insert.xy())],
            EntityKind::Insert(i) => vec![Prim::Point(i.insert.xy())],
            EntityKind::Dimension(d) => vec![Prim::Point(d.defpt.xy())],
            EntityKind::MLine(m) => m.segments().into_iter().map(Prim::Seg).collect(),
            EntityKind::MLeader(m) => m
                .leaders
                .iter()
                .flat_map(|l| l.windows(2).filter_map(|w| Some(Prim::Seg(Segment::Line(GLine::new(w.first()?.xy(), w.get(1)?.xy()))))))
                .chain(m.block.iter().map(|b| Prim::Point(b.insert.xy())))
                .collect(),
            EntityKind::Image(i) => vec![Prim::Point(i.insert.xy())],
            EntityKind::Table(t) => vec![Prim::Point(t.insert.xy())],
            EntityKind::Tolerance(t) => vec![Prim::Point(t.insert.xy())],
            // Top-down projection only (no 3D viewport yet): the footprint rectangle, filled
            // like a 2D Solid so it's at least visible in plan view.
            EntityKind::Box3d(b) => {
                let c = b.corner.xy();
                let m = b.max_corner().xy();
                vec![Prim::Fill(vec![c, Vec2::new(m.x, c.y), m, Vec2::new(c.x, m.y)])]
            }
            EntityKind::BoxUnion(u) => u
                .boxes
                .iter()
                .flat_map(|b| {
                    let c = b.corner.xy();
                    let m = b.max_corner().xy();
                    let ring = [c, Vec2::new(m.x, c.y), m, Vec2::new(c.x, m.y), c];
                    ring.windows(2).filter_map(|w| Some(Prim::Seg(Segment::Line(GLine::new(*w.first()?, *w.get(1)?))))).collect::<Vec<_>>()
                })
                .collect(),
            // Top-down projection only (same disclosed scope as Box3d): the circular footprint,
            // reusing the same Prim::Circle a 2D Circle entity already uses.
            EntityKind::Cylinder3d(c) => vec![Prim::Circle(GCircle::new(c.base_center.xy(), c.radius))],
            EntityKind::Sphere3d(sph) => vec![Prim::Circle(GCircle::new(sph.center.xy(), sph.radius))],
            // Top-down projection only (same disclosed scope as Box3d): the wedge's plan-view
            // footprint IS its full rectangular base — the slope only changes height/Z, which
            // this 2D top-down view doesn't show yet, so it's the exact same filled rectangle
            // Box3d's own arm above produces.
            EntityKind::Wedge3d(wd) => {
                let c = wd.corner.xy();
                let m = wd.max_corner().xy();
                vec![Prim::Fill(vec![c, Vec2::new(m.x, c.y), m, Vec2::new(c.x, m.y)])]
            }
            // Top-down projection only (same disclosed scope as Box3d/Cylinder3d): the
            // circular footprint, using the larger of base/top radius so a widening frustum's
            // true plan-view extent is shown, not just its base.
            EntityKind::Cone3d(cn) => vec![Prim::Circle(GCircle::new(cn.base_center.xy(), cn.footprint_radius()))],
            // Top-down projection only (same disclosed scope as Box3d/Cylinder3d/Cone3d): the
            // outer-edge footprint circle (the torus's true plan-view silhouette, `radius1 +
            // radius2`); the inner hole (when not self-intersecting) isn't shown yet — same
            // 2D top-down limitation Box3d/Wedge3d already disclose for their own Z detail.
            EntityKind::Torus3d(tr) => vec![Prim::Circle(GCircle::new(tr.center.xy(), tr.footprint_radius()))],
            // The true top-down plan-view footprint (same disclosed 2D-only Z scope as
            // Box3d/Wedge3d/Cone3d/Torus3d above): the exact N-sided base polygon outline, using
            // the larger of base/top vertex radius so a widening frustum's true extent shows.
            EntityKind::Pyramid3d(py) => vec![Prim::Fill(py.footprint_polygon())],
            // Top-down wireframe outline (same disclosed 2D-only scope every other Phase 3
            // solid already uses): every triangle edge projected to WCS-XY, capped at
            // MAX_MESH_PRIM_TRIANGLES so a hostile/huge mesh never drives unbounded per-frame
            // rendering work. Edges are not deduplicated between adjacent triangles (a disclosed
            // "slightly denser wireframe than strictly necessary" tradeoff, not a correctness
            // issue — every real edge is still drawn).
            EntityKind::Mesh3d(m) => {
                const MAX_MESH_PRIM_TRIANGLES: usize = 20_000;
                m.triangles
                    .iter()
                    .take(MAX_MESH_PRIM_TRIANGLES)
                    .filter_map(|t| {
                        let (a, b, c) = (*m.vertices.get(t[0] as usize)?, *m.vertices.get(t[1] as usize)?, *m.vertices.get(t[2] as usize)?);
                        (a.is_finite() && b.is_finite() && c.is_finite()).then_some([a.xy(), b.xy(), c.xy()])
                    })
                    .flat_map(|[a, b, c]| {
                        [
                            Prim::Seg(Segment::Line(GLine::new(a, b))),
                            Prim::Seg(Segment::Line(GLine::new(b, c))),
                            Prim::Seg(Segment::Line(GLine::new(c, a))),
                        ]
                    })
                    .collect()
            }
            // The true top-down plan-view footprint (same disclosed scope as Pyramid3d above):
            // the real swept-width ribbon outline, straight segments only (no arc
            // tessellation needed in this slice — see `Polysolid3d`'s own doc comment).
            EntityKind::Polysolid3d(ps) => vec![Prim::Fill(ps.footprint_polygon())],
            EntityKind::Unknown(_) => Vec::new(),
        }
    }

    /// Apply a 2D affine transform (move/rotate/uniform scale/mirror). Non-uniform scale turns
    /// circles into ellipses only where the kind supports it; otherwise radii use the mean scale.
    pub fn transform(&mut self, m: &Mat3) {
        let t3 = |p: &mut Vec3| {
            let q = m.apply(p.xy());
            p.x = q.x;
            p.y = q.y;
        };
        let s = m.scale_factor();
        let rot = m.rotation();
        let mirror = m.is_mirroring();
        match self {
            EntityKind::Line(l) => {
                t3(&mut l.a);
                t3(&mut l.b);
            }
            EntityKind::Point(p) => t3(&mut p.p),
            EntityKind::Circle(c) => {
                t3(&mut c.center);
                c.radius *= s;
            }
            EntityKind::Arc(a) => {
                let sp = m.apply(Vec2::polar(a.center.xy(), a.radius, a.start));
                let ep = m.apply(Vec2::polar(a.center.xy(), a.radius, a.end));
                t3(&mut a.center);
                a.radius *= s;
                let c = a.center.xy();
                if mirror {
                    a.start = c.angle_to(ep);
                    a.end = c.angle_to(sp);
                } else {
                    a.start = c.angle_to(sp);
                    a.end = c.angle_to(ep);
                }
            }
            EntityKind::Ellipse(e) => {
                let sp = m.apply(e.center.xy() + e.major.xy() * e.start.cos() + e.major.xy().perp() * (e.ratio * e.start.sin()));
                let ep = m.apply(e.center.xy() + e.major.xy() * e.end.cos() + e.major.xy().perp() * (e.ratio * e.end.sin()));
                t3(&mut e.center);
                let mj = m.apply_vec(e.major.xy());
                e.major = mj.to3(0.0);
                let full = (cadcraft_geom::ccw_sweep(e.start, e.end) - cadcraft_geom::TAU).abs() < 1e-9;
                if !full {
                    let ge = GEllipse { center: e.center.xy(), major: mj, ratio: e.ratio, start: 0.0, end: cadcraft_geom::TAU };
                    let (ps, pe) = (ge.param_of(sp), ge.param_of(ep));
                    if mirror {
                        e.start = pe;
                        e.end = ps;
                    } else {
                        e.start = ps;
                        e.end = pe;
                    }
                }
            }
            EntityKind::LwPolyline(p) => {
                for v in &mut p.vertices {
                    v.p = m.apply(v.p);
                    v.start_width *= s;
                    v.end_width *= s;
                    if mirror {
                        v.bulge = -v.bulge;
                    }
                }
                p.const_width *= s;
            }
            EntityKind::Polyline3d(p) => p.points.iter_mut().for_each(t3),
            EntityKind::Spline(sp) => sp.transform(m),
            EntityKind::Helix(h) => {
                let sp = m.apply(h.start_point().xy());
                t3(&mut h.center);
                h.base_radius *= s;
                h.top_radius *= s;
                h.height *= s;
                h.start_angle = h.center.xy().angle_to(sp);
                // Mirrored, the twist turns the other way.
                h.ccw ^= mirror;
            }
            EntityKind::Ray(r) | EntityKind::XLine(r) => {
                t3(&mut r.base);
                r.dir = m.apply_vec(r.dir.xy()).normalized().to3(0.0);
            }
            EntityKind::Text(t) => transform_text(t, m, s, rot, mirror),
            EntityKind::AttDef(a) => {
                transform_text(&mut a.text, m, s, rot, mirror);
                a.transform_multiline(m);
            }
            EntityKind::MText(t) => {
                t3(&mut t.insert);
                t.height *= s;
                t.width *= s;
                if let Some(c) = &mut t.columns {
                    c.scale(s);
                }
                t.rotation = cadcraft_geom::norm_angle(t.rotation + rot);
            }
            EntityKind::Insert(i) => {
                t3(&mut i.insert);
                i.scale.x *= s;
                i.scale.y *= s;
                i.scale.z *= s;
                i.rotation = cadcraft_geom::norm_angle(i.rotation + rot);
                if mirror {
                    i.scale.y = -i.scale.y;
                    i.rotation = cadcraft_geom::norm_angle(rot - (i.rotation - rot));
                }
                for a in &mut i.attribs {
                    transform_text(&mut a.text, m, s, rot, false);
                    a.transform_multiline(m);
                }
                i.col_spacing *= s;
                i.row_spacing *= s;
            }
            EntityKind::Dimension(d) => {
                for p in [&mut d.defpt, &mut d.text_mid, &mut d.p13, &mut d.p14, &mut d.p15, &mut d.p16] {
                    t3(p);
                }
                if let DimKind::Linear { rotation } = &mut d.kind {
                    *rotation = cadcraft_geom::norm_angle(*rotation + rot);
                }
                d.marks.transform(&t3, rot, s, mirror);
                d.block = None;
            }
            EntityKind::MLine(ml) => {
                ml.vertices.iter_mut().for_each(|v| t3(&mut v.p));
                ml.vertices.iter_mut().flat_map(|v| v.cuts.iter_mut()).for_each(|c| (c.start, c.end) = (c.start * s, c.end * s));
                // Mirrored, the elements change sides.
                ml.scale *= if mirror { -s } else { s };
            }
            EntityKind::Leader(l) => l.vertices.iter_mut().for_each(t3),
            EntityKind::MLeader(ml) => {
                for l in &mut ml.leaders {
                    l.iter_mut().for_each(t3);
                }
                t3(&mut ml.landing);
                if let Some(t) = &mut ml.text {
                    t3(&mut t.insert);
                    t.height *= s;
                    t.width *= s;
                    if let Some(c) = &mut t.columns {
                        c.scale(s);
                    }
                }
                if let Some(b) = &mut ml.block {
                    // Transformed exactly like a block reference.
                    let mut k = EntityKind::Insert(b.clone());
                    k.transform(m);
                    if let EntityKind::Insert(nb) = k {
                        *b = nb;
                    }
                }
            }
            EntityKind::Hatch(h) => {
                for l in &mut h.loops {
                    for v in &mut l.vertices {
                        v.p = m.apply(v.p);
                        if mirror {
                            v.bulge = -v.bulge;
                        }
                    }
                }
                h.scale *= s;
                h.angle = cadcraft_geom::norm_angle(h.angle + rot);
                h.origin = m.apply(h.origin);
            }
            EntityKind::Solid(so) | EntityKind::Trace(so) => so.corners.iter_mut().for_each(t3),
            EntityKind::Face3d(f) => f.corners.iter_mut().for_each(t3),
            EntityKind::Region(r) => {
                for v in r.loops.iter_mut().flat_map(|l| l.vertices.iter_mut()) {
                    v.p = m.apply(v.p);
                    if mirror {
                        v.bulge = -v.bulge;
                    }
                }
            }
            EntityKind::Viewport(v) => {
                t3(&mut v.center);
                v.width *= s;
                v.height *= s;
            }
            EntityKind::Image(i) => {
                t3(&mut i.insert);
                i.u = m.apply_vec(i.u.xy()).to3(0.0);
                i.v = m.apply_vec(i.v.xy()).to3(0.0);
            }
            EntityKind::Wipeout(w) => w.boundary.iter_mut().for_each(|p| *p = m.apply(*p)),
            EntityKind::Table(t) => {
                if let Some(b) = &mut t.breaks {
                    b.height *= s;
                    b.spacing *= s;
                    b.heights.iter_mut().for_each(|h| *h *= s);
                    b.offsets.iter_mut().for_each(|o| *o = m.apply_vec(*o));
                }
                t3(&mut t.insert);
                t.col_widths.iter_mut().for_each(|w| *w *= s);
                t.row_heights.iter_mut().for_each(|h| *h *= s);
                t.text_height *= s;
            }
            EntityKind::Tolerance(t) => {
                t3(&mut t.insert);
                // Like text with MIRRTEXT = 0: a mirrored frame keeps reading left to right.
                let a = if mirror { t.rotation() } else { t.rotation() + rot };
                t.dir = Vec2::from_angle(cadcraft_geom::norm_angle(a)).to3(0.0);
            }
            // 2D-affine move/rotate/scale only (no Z component in `Mat3`): corners move in X/Y,
            // horizontal extents scale, height is left alone. A uniform-scale ROTATE/MIRROR that
            // isn't axis-aligned afterwards would break the "always axis-aligned" invariant, so
            // it re-fits to the AABB of the transformed footprint instead of silently tilting.
            EntityKind::Box3d(b) => {
                let c = m.apply(b.corner.xy());
                let mx = m.apply(b.max_corner().xy());
                let (lo, hi) = (Vec2::new(c.x.min(mx.x), c.y.min(mx.y)), Vec2::new(c.x.max(mx.x), c.y.max(mx.y)));
                b.corner = lo.to3(b.corner.z);
                b.size.x = hi.x - lo.x;
                b.size.y = hi.y - lo.y;
            }
            EntityKind::BoxUnion(u) => {
                for b in &mut u.boxes {
                    let mut k = EntityKind::Box3d(b.clone());
                    k.transform(m);
                    if let EntityKind::Box3d(nb) = k {
                        *b = nb;
                    }
                }
            }
            // Same convention as Box3d: 2D-affine move/rotate/scale only, radius scales with the
            // mean scale factor, height (cylinder) is left alone.
            EntityKind::Cylinder3d(c) => {
                let q = m.apply(c.base_center.xy());
                c.base_center.x = q.x;
                c.base_center.y = q.y;
                c.radius *= s;
            }
            EntityKind::Sphere3d(sph) => {
                let q = m.apply(sph.center.xy());
                sph.center.x = q.x;
                sph.center.y = q.y;
                sph.radius *= s;
            }
            // Same convention as Box3d: 2D-affine move/rotate/scale only, re-anchored to the
            // AABB of the transformed footprint; the slope (height along Z) is left alone.
            EntityKind::Wedge3d(wd) => {
                let c = m.apply(wd.corner.xy());
                let mx = m.apply(wd.max_corner().xy());
                let (lo, hi) = (Vec2::new(c.x.min(mx.x), c.y.min(mx.y)), Vec2::new(c.x.max(mx.x), c.y.max(mx.y)));
                wd.corner = lo.to3(wd.corner.z);
                wd.size.x = hi.x - lo.x;
                wd.size.y = hi.y - lo.y;
            }
            // Same convention as Cylinder3d: 2D-affine move/rotate/scale only, both radii scale
            // with the mean scale factor, height is left alone.
            EntityKind::Cone3d(cn) => {
                let q = m.apply(cn.base_center.xy());
                cn.base_center.x = q.x;
                cn.base_center.y = q.y;
                cn.base_radius *= s;
                cn.top_radius *= s;
            }
            // Same convention as Cylinder3d/Cone3d: 2D-affine move/rotate/scale only, both
            // radii scale with the mean scale factor.
            EntityKind::Torus3d(tr) => {
                let q = m.apply(tr.center.xy());
                tr.center.x = q.x;
                tr.center.y = q.y;
                tr.radius1 *= s;
                tr.radius2 *= s;
            }
            // Same convention as Cylinder3d/Cone3d/Torus3d: 2D-affine move/rotate/scale only,
            // both radii scale with the mean scale factor, height is left alone. `sides`/
            // `circumscribed` are untouched by a 2D-affine transform.
            EntityKind::Pyramid3d(py) => {
                let q = m.apply(py.base_center.xy());
                py.base_center.x = q.x;
                py.base_center.y = q.y;
                py.base_radius *= s;
                py.top_radius *= s;
            }
            // Arbitrary mesh, not axis-aligned to begin with: every vertex's XY is transformed
            // in place (Z untouched, matching Mat3's own 2D-affine-only scope every other arm
            // here uses) — no AABB re-fit needed since Mesh3d carries no axis-aligned invariant
            // to preserve.
            EntityKind::Mesh3d(mesh) => mesh.vertices.iter_mut().for_each(t3),
            // 2D-affine move/rotate/scale: every path vertex is transformed in full (same
            // convention LwPolyline's own vertices already use), `width` scales with the mean
            // scale factor (same convention Cylinder3d's radius already uses), `height`/
            // `elevation` are left alone (height has no 2D-plane orientation; elevation is this
            // single flat primitive's own Z, outside this 2D-affine transform's scope).
            EntityKind::Polysolid3d(ps) => {
                for p in &mut ps.points {
                    *p = m.apply(*p);
                }
                ps.width *= s;
            }
            EntityKind::Unknown(_) => {}
        }
    }

    /// Grip points (editable defining points), in display order.
    pub fn grips(&self) -> Vec<Vec2> {
        // A broken table has a grip for each part.
        if let EntityKind::Table(t) = self {
            return t.grip_points();
        }
        match self {
            EntityKind::Line(l) => vec![l.a.xy(), l.a.xy().mid(l.b.xy()), l.b.xy()],
            EntityKind::Point(p) => vec![p.p.xy()],
            EntityKind::Circle(c) => {
                let o = c.center.xy();
                vec![o, o + Vec2::X * c.radius, o + Vec2::Y * c.radius, o - Vec2::X * c.radius, o - Vec2::Y * c.radius]
            }
            EntityKind::Arc(a) => {
                let g = GArc::new(a.center.xy(), a.radius, a.start, a.end);
                vec![g.start_point(), g.mid_point(), g.end_point(), a.center.xy()]
            }
            EntityKind::Ellipse(e) => {
                let c = e.center.xy();
                let mj = e.major.xy();
                let mn = mj.perp() * e.ratio;
                vec![c, c + mj, c + mn, c - mj, c - mn]
            }
            EntityKind::LwPolyline(p) => {
                let mut g: Vec<Vec2> = Vec::new();
                let pl = Polyline { vertices: p.vertices.clone(), closed: p.closed };
                // Compute the segments once, not once per vertex: rebuilding the whole segment
                // vector inside the loop is quadratic in the vertex count (CWE-407).
                let segs = pl.segments();
                for (i, v) in p.vertices.iter().enumerate() {
                    g.push(v.p);
                    if let Some(s) = segs.get(i) {
                        g.push(s.mid());
                    }
                }
                g
            }
            EntityKind::Polyline3d(p) => p.points.iter().map(|q| q.xy()).collect(),
            EntityKind::Spline(s) => {
                if s.fit.is_empty() {
                    s.control.clone()
                } else {
                    s.fit.clone()
                }
            }
            EntityKind::Helix(h) => vec![h.center.xy(), h.start_point().xy(), h.end_point().xy()],
            EntityKind::Ray(r) | EntityKind::XLine(r) => vec![r.base.xy(), r.base.xy() + r.dir.xy()],
            EntityKind::Text(t) => vec![t.justify_point()],
            EntityKind::MText(t) => vec![t.insert.xy()],
            EntityKind::AttDef(a) => vec![a.text.justify_point()],
            EntityKind::Insert(i) => std::iter::once(i.insert.xy()).chain(i.attribs.iter().map(|a| a.text.justify_point())).collect(),
            EntityKind::Dimension(d) => vec![d.p13.xy(), d.p14.xy(), d.defpt.xy(), d.text_mid.xy()],
            EntityKind::MLine(m) => m.points(),
            EntityKind::Leader(l) => l.vertices.iter().map(|v| v.xy()).collect(),
            EntityKind::MLeader(m) => m.leaders.iter().flat_map(|l| l.iter().map(|v| v.xy())).chain(std::iter::once(m.landing.xy())).collect(),
            EntityKind::Hatch(h) => {
                let b = Bounds2::from_points(h.loops.iter().flat_map(|l| l.vertices.iter().map(|v| v.p)));
                vec![b.center()]
            }
            EntityKind::Solid(s) | EntityKind::Trace(s) => s.corners.iter().map(|c| c.xy()).collect(),
            EntityKind::Face3d(f) => f.corners.iter().map(|c| c.xy()).collect(),
            EntityKind::Region(r) => vec![r.bounds().center()],
            EntityKind::Viewport(v) => {
                let c = v.center.xy();
                let h = Vec2::new(v.width / 2.0, v.height / 2.0);
                Bounds2::new(c - h, c + h).corners().to_vec()
            }
            EntityKind::Image(i) => vec![i.insert.xy()],
            EntityKind::Wipeout(w) => w.boundary.clone(),
            EntityKind::Table(t) => vec![t.insert.xy()],
            EntityKind::Tolerance(t) => vec![t.insert.xy()],
            EntityKind::Box3d(b) => {
                let c = b.corner.xy();
                let m = b.max_corner().xy();
                vec![c, Vec2::new(m.x, c.y), m, Vec2::new(c.x, m.y)]
            }
            EntityKind::BoxUnion(u) => u
                .boxes
                .iter()
                .flat_map(|b| {
                    let c = b.corner.xy();
                    let m = b.max_corner().xy();
                    [c, Vec2::new(m.x, c.y), m, Vec2::new(c.x, m.y)]
                })
                .collect(),
            // Move-only (same disclosed scope as Box3d), using the same 4-quadrant-plus-centre
            // shape a 2D Circle's own grips already use.
            EntityKind::Cylinder3d(c) => {
                let o = c.base_center.xy();
                vec![o, o + Vec2::X * c.radius, o + Vec2::Y * c.radius, o - Vec2::X * c.radius, o - Vec2::Y * c.radius]
            }
            EntityKind::Sphere3d(sph) => {
                let o = sph.center.xy();
                vec![o, o + Vec2::X * sph.radius, o + Vec2::Y * sph.radius, o - Vec2::X * sph.radius, o - Vec2::Y * sph.radius]
            }
            // Move-only (same disclosed scope as Box3d): the 4 base-rectangle corners.
            EntityKind::Wedge3d(wd) => {
                let c = wd.corner.xy();
                let m = wd.max_corner().xy();
                vec![c, Vec2::new(m.x, c.y), m, Vec2::new(c.x, m.y)]
            }
            // Move-only (same disclosed scope as Cylinder3d), same 4-quadrant-plus-centre
            // shape, using the larger of base/top radius as the footprint radius.
            EntityKind::Cone3d(cn) => {
                let o = cn.base_center.xy();
                let r = cn.footprint_radius();
                vec![o, o + Vec2::X * r, o + Vec2::Y * r, o - Vec2::X * r, o - Vec2::Y * r]
            }
            // Move-only (same disclosed scope as Cylinder3d/Cone3d), same 4-quadrant-plus-centre
            // shape, using the outer-edge footprint radius (`radius1 + radius2`).
            EntityKind::Torus3d(tr) => {
                let o = tr.center.xy();
                let r = tr.footprint_radius();
                vec![o, o + Vec2::X * r, o + Vec2::Y * r, o - Vec2::X * r, o - Vec2::Y * r]
            }
            // Move-only (same disclosed scope as the other circular primitives), but the actual
            // base polygon's own `sides` vertices (at the footprint radius, same widening-
            // frustum handling as `prims()`), matching Wedge3d's own "actual corners, not a
            // synthetic cardinal-points shape" convention — a pyramid's natural grip points are
            // its real base corners.
            EntityKind::Pyramid3d(py) => py.footprint_polygon(),
            // Move-only (same disclosed scope as Box3d/Wedge3d): the mesh's own XY bounding-box
            // corners rather than every vertex, avoiding an unbounded grip count for a
            // hostile/huge mesh.
            EntityKind::Mesh3d(mesh) => match mesh.bounds() {
                Some((lo, hi)) => {
                    let (c, m) = (lo.xy(), hi.xy());
                    vec![c, Vec2::new(m.x, c.y), m, Vec2::new(c.x, m.y)]
                }
                None => Vec::new(),
            },
            // Move-only (same disclosed scope as the other circular/polygon primitives), the
            // path's own vertices, matching Polyline3d's own "actual vertices" grip convention.
            EntityKind::Polysolid3d(ps) => ps.points.clone(),
            EntityKind::Unknown(_) => Vec::new(),
        }
    }
}

fn transform_text(t: &mut Text, m: &Mat3, s: f64, rot: f64, mirror: bool) {
    let q = m.apply(t.insert.xy());
    t.insert.x = q.x;
    t.insert.y = q.y;
    if let Some(a) = &mut t.align_pt {
        let q = m.apply(a.xy());
        a.x = q.x;
        a.y = q.y;
    }
    t.height *= s;
    // MIRRTEXT = 0 (the default): mirrored text keeps reading left to right.
    t.rotation = cadcraft_geom::norm_angle(t.rotation + if mirror { 0.0 } else { rot });
}

#[cfg(test)]
mod grip_tests {
    use super::*;
    use cadcraft_geom::PolyVertex;

    #[test]
    fn handle_parse_hex_accepts_only_hex_digits() {
        assert_eq!(Handle::parse_hex("1a"), Some(Handle(0x1A)));
        assert_eq!(Handle::parse_hex(" 1A "), Some(Handle(0x1A)));
        for bad in ["+1A", "-1A", "", "+", "1 A"] {
            assert_eq!(Handle::parse_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn polyline_grips_are_vertices_and_midpoints() {
        // Grips are each vertex plus the midpoint of each segment; the segment vector is computed
        // once rather than rebuilt per vertex (CWE-407, row 35).
        let verts: Vec<PolyVertex> = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)].iter().map(|&(x, y)| PolyVertex::new(Vec2::new(x, y))).collect();
        let e = EntityKind::LwPolyline(LwPolyline { vertices: verts, closed: false, const_width: 0.0, elevation: 0.0, plinegen: false });
        let g = e.grips();
        // 3 vertices + 2 segment midpoints.
        assert_eq!(g.len(), 5, "{g:?}");
        assert!(g.contains(&Vec2::new(0.0, 0.0)) && g.contains(&Vec2::new(5.0, 0.0)));
    }
}
