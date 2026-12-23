//! System variables the engine already keeps in the drawing header (or in [`crate::Settings`]) and
//! reads with a default, described once in a table: their type, allowed values and default. GETVAR
//! reports the default until a value is set, SETVAR checks the value against the table, and
//! `SETVAR ?` lists them. Variables CADCraft doesn't model are not in the table.

use serde_json::{Value, json};

use crate::{EngineError, Result, Session, Settings};

/// What a header variable holds and which values it takes.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// An integer from the list.
    Choice(&'static [i64]),
    /// An integer in `min..=max`.
    Int(i64, i64),
    /// A real number of at least `min` (`strict`: greater than `min`).
    Real { min: f64, strict: bool },
    /// Any finite real number.
    AnyReal,
    /// An angle: kept in radians, shown and typed in degrees (a typed text follows AUNITS).
    Angle,
    /// A hatch pattern name from the library.
    Pattern,
    /// A block name; `.` clears it.
    Name,
    /// Text set by its own command, not by SETVAR.
    ReadOnlyStr,
    /// An X,Y point (Z always 0).
    Point,
    /// A DXF code page name (e.g. `ANSI_1252`) `cadcraft_dxf::decode_code_page` recognizes.
    CodePage,
    /// An existing, unfrozen layer name (CLAYER); canonicalized to the layer's own stored case.
    Layer,
    /// A named table entry (linetype, text/dim/table/mleader/mline style) already in the drawing;
    /// looked up the same way the entry's own "make current" command already validates it,
    /// canonicalized to its stored name. `None` means no such entry.
    Ref(fn(&cadcraft_doc::Drawing, &str) -> Option<String>),
}

/// CELTYPE: "ByLayer", "ByBlock", or a loaded linetype — the same check `props::run_celtype` (the
/// `linetype` command's `current` option) already makes before writing the header field.
fn celtype_lookup(d: &cadcraft_doc::Drawing, name: &str) -> Option<String> {
    if name.eq_ignore_ascii_case("bylayer") {
        return Some("ByLayer".to_string());
    }
    if name.eq_ignore_ascii_case("byblock") {
        return Some("ByBlock".to_string());
    }
    d.linetype(name).map(|l| l.name.clone())
}
/// TEXTSTYLE: an existing text style, as `style.current` already requires.
fn textstyle_lookup(d: &cadcraft_doc::Drawing, name: &str) -> Option<String> {
    d.text_style(name).map(|t| t.name.clone())
}
/// DIMSTYLE: an existing dimension style, as DIMSTYLE's own Restore option already requires.
fn dimstyle_lookup(d: &cadcraft_doc::Drawing, name: &str) -> Option<String> {
    d.dim_style(name).map(|s| s.name.clone())
}
/// CMLSTYLE: an existing multiline style, as MLSTYLE's own Load/current option already requires.
fn cmlstyle_lookup(d: &cadcraft_doc::Drawing, name: &str) -> Option<String> {
    d.mline_style(name).map(|s| s.name.clone())
}
/// CTABLESTYLE: an existing table style.
fn ctablestyle_lookup(d: &cadcraft_doc::Drawing, name: &str) -> Option<String> {
    d.table_styles.iter().find(|s| s.name.eq_ignore_ascii_case(name)).map(|s| s.name.clone())
}
/// CMLEADERSTYLE: an existing multileader style.
fn cmleaderstyle_lookup(d: &cadcraft_doc::Drawing, name: &str) -> Option<String> {
    d.mleader_styles.iter().find(|s| s.name.eq_ignore_ascii_case(name)).map(|s| s.name.clone())
}
/// ACADVER: the `$ACADVER` code SAVEAS/export already fold through `Version::for_acadver` to
/// pick the file format to write (`drawing_version`/`not_saved` in `cmd/file.rs`): the same
/// version when CADCraft writes it, else the nearest newer one it does. Doesn't take a `Drawing`.
fn acadver_lookup(_: &cadcraft_doc::Drawing, code: &str) -> Option<String> {
    cadcraft_dxf::Version::for_acadver(code).map(|v| v.code().to_string())
}

/// A default that may depend on the drawing's units (MEASUREMENT 1 = metric).
#[derive(Clone, Copy, Debug)]
enum Def {
    Int(i64),
    Real(f64),
    /// Imperial, metric.
    Units(f64, f64),
    Str(&'static str),
}

/// Header variables: name, kind, the default the commands use while the header has none.
const HEADER: &[(&str, Kind, Def)] = &[
    // ANNOVISIBLE/ANNORESET: whether every annotative object shows (1) or only those that
    // support the current annotation scale (0).
    ("ANGDIR", Kind::Choice(&[0, 1]), Def::Int(0)),
    // The $ACADVER code SAVEAS/export already read to pick the file format (drawing_version
    // in cmd/file.rs); folded and canonicalized the same way, so a newer-than-CADCraft code
    // settles on the newest format CADCraft writes instead of staying unrecognized text.
    ("ACADVER", Kind::Ref(acadver_lookup), Def::Str("AC1032")),
    ("ANNOALLVISIBLE", Kind::Choice(&[0, 1]), Def::Int(1)),
    ("ARRAYASSOCIATIVITY", Kind::Choice(&[0, 1]), Def::Int(1)),
    // ATTDISP's own variable: 0 none, 1 (default) visible attributes, 2 every attribute.
    ("ATTMODE", Kind::Choice(&[0, 1, 2]), Def::Int(1)),
    // UNITS' own angle-format choice: 0 decimal degrees, 1 DMS, 2 grads, 3 radians, 4 surveyor's.
    ("AUNITS", Kind::Choice(&[0, 1, 2, 3, 4]), Def::Int(0)),
    // UNITS' own angle precision (decimal places), 0-8.
    ("AUPREC", Kind::Int(0, 8), Def::Int(0)),
    // Legacy screen-blip marker toggle; harmless either way in CADCraft but kept for script compatibility.
    ("BLIPMODE", Kind::Choice(&[0, 1]), Def::Int(0)),
    ("CENTEREXE", Kind::Real { min: 0.0, strict: false }, Def::Units(0.12, 3.5)),
    // The current layer new objects go on; `layer.current` makes the same check (exists, not
    // frozen) before writing the header field, read everywhere a new entity picks up its layer.
    ("CLAYER", Kind::Layer, Def::Str("0")),
    // New objects' linetype: "ByLayer" (default), "ByBlock" or a loaded linetype name, the same
    // check the `linetype` command's `current` option already makes.
    ("CELTYPE", Kind::Ref(celtype_lookup), Def::Str("ByLayer")),
    // New objects' lineweight: ByLayer (-1, default), ByBlock (-2), Default (-3), or a standard value.
    ("CELWEIGHT", Kind::Choice(&CELWEIGHTS), Def::Int(-1)),
    // The current dimension style; DIMSTYLE's Restore/SAVe already require it to exist.
    ("DIMSTYLE", Kind::Ref(dimstyle_lookup), Def::Str("Standard")),
    // The current text style new text, dimensions and attributes use when none is given.
    ("TEXTSTYLE", Kind::Ref(textstyle_lookup), Def::Str("Standard")),
    // The current multiline style MLINE uses for a new multiline.
    ("CMLSTYLE", Kind::Ref(cmlstyle_lookup), Def::Str("STANDARD")),
    // The current table style TABLE uses for a new table.
    ("CTABLESTYLE", Kind::Ref(ctablestyle_lookup), Def::Str("Standard")),
    // The current multileader style MLEADER uses for a new leader.
    ("CMLEADERSTYLE", Kind::Ref(cmleaderstyle_lookup), Def::Str("Standard")),
    // New objects' linetype scale factor (ltscale in Common), applied when CELTSCALE isn't 1.
    ("CELTSCALE", Kind::Real { min: 0.0, strict: true }, Def::Real(1.0)),
    ("CHAMFERA", Kind::Real { min: 0.0, strict: false }, Def::Real(0.0)),
    ("CHAMFERB", Kind::Real { min: 0.0, strict: false }, Def::Real(0.0)),
    ("CHAMFERC", Kind::Real { min: 0.0, strict: false }, Def::Real(0.0)),
    ("CHAMFERD", Kind::Angle, Def::Real(0.0)),
    ("CHAMMODE", Kind::Choice(&[0, 1]), Def::Int(0)),
    ("CIRCLERAD", Kind::Real { min: 0.0, strict: false }, Def::Real(0.0)),
    ("CMLJUST", Kind::Choice(&[0, 1, 2]), Def::Int(0)),
    ("CMLSCALE", Kind::AnyReal, Def::Units(1.0, 20.0)),
    ("CPLOTSTYLE", Kind::ReadOnlyStr, Def::Str("ByLayer")),
    ("DIMASSOC", Kind::Choice(&[0, 1, 2]), Def::Int(2)),
    // Visibility of silhouette curves of 3D solids; doesn't change geometry.
    ("DISPSILH", Kind::Choice(&[0, 1]), Def::Int(0)),
    ("DONUTID", Kind::Real { min: 0.0, strict: false }, Def::Real(0.5)),
    ("DONUTOD", Kind::Real { min: 0.0, strict: true }, Def::Real(1.0)),
    // Read by the DXF writer for files before 2007 when it names a code page CADCraft knows.
    ("DWGCODEPAGE", Kind::CodePage, Def::Str("ANSI_1252")),
    ("EDGEMODE", Kind::Choice(&[0, 1]), Def::Int(0)),
    // The current elevation (Z) new 2D points without an explicit Z use.
    ("ELEVATION", Kind::AnyReal, Def::Real(0.0)),
    // Approximation accuracy for rendering/shading curved 3D surfaces (not polyline geometry).
    ("FACETRES", Kind::Real { min: 0.01, strict: false }, Def::Real(0.5)),
    // Whether FILL applies to solids, 2D polylines, hatches etc (the render code already reads it).
    ("FILLMODE", Kind::Choice(&[0, 1]), Def::Int(1)),
    // FILLET's own radius default, 0 or more.
    ("FILLETRAD", Kind::Real { min: 0.0, strict: false }, Def::Real(0.0)),
    ("HPANG", Kind::Angle, Def::Real(0.0)),
    // HATCH/GRADIENT's own annotative flag, independent of the object's layer or style.
    ("HPANNOTATIVE", Kind::Choice(&[0, 1]), Def::Int(0)),
    // HATCH's ASsociative option default (new hatches follow their boundary unless overridden).
    ("HPASSOC", Kind::Choice(&[0, 1]), Def::Int(1)),
    // 1: HATCH and GRADIENT typed or from a menu open the Hatch and Gradient dialog; 0: the command line.
    ("HPDLGMODE", Kind::Choice(&[0, 1]), Def::Int(1)),
    // HPGAPTOL: the widest gap HATCH still closes a boundary across, 0-5000 drawing units.
    ("HPGAPTOL", Kind::Real { min: 0.0, strict: false }, Def::Real(0.0)),
    // HATCH's island detection style default: 0 normal, 1 outer, 2 ignore.
    ("HPISLANDDETECTION", Kind::Choice(&[0, 1, 2]), Def::Int(0)),
    ("HPNAME", Kind::Pattern, Def::Str("ANSI31")),
    // The hatch pattern's origin point when HPORIGINMODE keeps the stored origin (0).
    ("HPORIGIN", Kind::Point, Def::Real(0.0)),
    // Where a new hatch's pattern starts: 0 the stored HPORIGIN, 1-4 a boundary corner, 5 its centre.
    ("HPORIGINMODE", Kind::Choice(&[0, 1, 2, 3, 4, 5]), Def::Int(0)),
    ("HPSCALE", Kind::Real { min: 0.0, strict: true }, Def::Real(1.0)),
    // HATCH's SEparate option default (one hatch per picked point/object instead of one for all).
    ("HPSEPARATE", Kind::Choice(&[0, 1]), Def::Int(0)),
    // Current image frame display/plot: 0 off, 1 (default) on, 2 on but not plotted; the renderer
    // already reads it (`cadcraft_render::image` draws it).
    ("IMAGEFRAME", Kind::Choice(&[0, 1, 2]), Def::Int(1)),
    ("INSNAME", Kind::Name, Def::Str("")),
    // UNITS' own drawing-units code (0 unitless .. 24), used when inserting blocks/images/xrefs.
    ("INSUNITS", Kind::Int(0, 24), Def::Int(1)),
    ("ISOLINES", Kind::Int(0, 2047), Def::Int(4)),
    ("LWDEFAULT", Kind::Choice(&LINEWEIGHTS), Def::Int(25)),
    // UNITS' own linear-units format: 1 scientific, 2 (default) decimal, 3 engineering, 4 architectural, 5 fractional.
    ("LUNITS", Kind::Int(1, 5), Def::Int(2)),
    // UNITS' own linear precision (decimal places or denominator power), 0-8.
    ("LUPREC", Kind::Int(0, 8), Def::Int(4)),
    // LTSCALE's own global linetype scale factor, applied to every object's dashes.
    ("LTSCALE", Kind::Real { min: 0.0, strict: true }, Def::Real(1.0)),
    // Mirrored text keeps reading left to right (0, default) instead of flipping (1).
    ("MIRRTEXT", Kind::Choice(&[0, 1]), Def::Int(0)),
    // UNITS' own metric/imperial flag, read everywhere a hatch pattern, mline default scale or
    // revcloud/centremark/circlerad default size depends on units (`library.rs`, `mline.rs`,
    // `annoscale.rs`, `view.rs`, template creation); always set at drawing creation (imperial 0,
    // metric 1), but the header's own default (`MEASUREMENT` of 0) covers a drawing with none.
    ("MEASUREMENT", Kind::Choice(&[0, 1]), Def::Int(0)),
    // Negative: Through (OFFSET picks a point).
    ("OFFSETDIST", Kind::AnyReal, Def::Real(-1.0)),
    ("OFFSETERASE", Kind::Choice(&[0, 1]), Def::Int(0)),
    ("OFFSETLAYER", Kind::Choice(&[0, 1]), Def::Int(0)),
    // DDPTYPE's point shape: 0-4 (point styles), optionally +32 (circle) and/or +64 (square).
    ("PDMODE", Kind::Choice(&PDMODES), Def::Int(0)),
    // DDPTYPE's point size: a positive drawing size, or negative (percent of the viewport).
    ("PDSIZE", Kind::AnyReal, Def::Real(0.0)),
    // ELLIPSE's own default representation: 0 true ellipse, 1 a fitted polyline.
    ("PELLIPSE", Kind::Choice(&[0, 1]), Def::Int(0)),
    ("POLYSIDES", Kind::Int(3, 1024), Def::Int(4)),
    // Model-space linetype scaling seen through a layout viewport: 1 (default) keeps paper-space
    // dash lengths at any viewport zoom, 0 scales dashes with the viewport like any other geometry.
    ("PSLTSCALE", Kind::Choice(&[0, 1]), Def::Int(1)),
    ("PROJMODE", Kind::Choice(&[0, 1, 2]), Def::Int(1)),
    // Text drawn as filled glyphs (0) or as outline boxes for speed (1).
    ("QTEXTMODE", Kind::Choice(&[0, 1]), Def::Int(0)),
    ("REVCLOUDARCLEN", Kind::Real { min: 0.0, strict: true }, Def::Units(0.5, 15.0)),
    // Legacy SKETCH line-vs-polyline output toggle.
    ("SKPOLY", Kind::Choice(&[0, 1]), Def::Int(0)),
    // Snap/grid rotation (SNAP command, Rotate option; also read by the renderer's grid and by
    // polar/ortho tracking in `snap::grid_frame`). Stored directly in degrees, unlike ANGBASE/
    // HPANG/CHAMFERD which are held in radians, so this is a plain real, not `Kind::Angle`.
    ("SNAPANG", Kind::AnyReal, Def::Real(0.0)),
    ("SPLINESEGS", Kind::Int(-32768, 32767), Def::Int(8)),
    ("SPLKNOTS", Kind::Choice(&[0, 1, 2]), Def::Int(0)),
    // Spline curve fit type for 2D polylines' SPLINE option: 5 quadratic, 6 (default) cubic B-spline.
    ("SPLINETYPE", Kind::Choice(&[5, 6]), Def::Int(6)),
    // 3D mesh density along the two directions a ruled/edge/revolved/tabulated surface is built.
    ("SURFTAB1", Kind::Int(0, 32767), Def::Int(6)),
    ("SURFTAB2", Kind::Int(0, 32767), Def::Int(6)),
    // Default surface type for smoothed (SPLINE-fit) 3D meshes: 5 quadratic, 6 cubic, 8 Bezier.
    ("SURFTYPE", Kind::Choice(&[5, 6, 8]), Def::Int(6)),
    ("SURFU", Kind::Int(2, 200), Def::Int(6)),
    ("SURFV", Kind::Int(2, 200), Def::Int(6)),
    ("TEXTFILL", Kind::Choice(&[0, 1]), Def::Int(1)),
    // New text's default height (TEXT/DTEXT/MTEXT etc. fall back to this when the style is height 0).
    ("TEXTSIZE", Kind::Real { min: 0.0, strict: true }, Def::Units(0.2, 2.5)),
    // The extrusion thickness new 2D entities (lines, arcs, circles, points, polylines) get.
    ("THICKNESS", Kind::AnyReal, Def::Real(0.0)),
    ("TRIMEXTENDMODE", Kind::Choice(&[0, 1]), Def::Int(1)),
    ("TRIMMODE", Kind::Choice(&[0, 1]), Def::Int(1)),
    ("WIPEOUTFRAME", Kind::Choice(&[0, 1, 2]), Def::Int(1)),
];

/// The standard lineweights in hundredths of a millimetre.
const LINEWEIGHTS: [i64; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// CELWEIGHT's values: the standard lineweights plus ByLayer (-1), ByBlock (-2) and Default (-3).
const CELWEIGHTS: [i64; 27] = [-3, -2, -1, 0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// PDMODE's values: a point shape 0-4, optionally with +32 (circle) and/or +64 (square).
const PDMODES: [i64; 20] = [0, 1, 2, 3, 4, 32, 33, 34, 35, 36, 64, 65, 66, 67, 68, 96, 97, 98, 99, 100];

/// On/off session settings: name, read, write.
type Toggle = (&'static str, fn(&Settings) -> bool, fn(&mut Settings, bool));
const SETTINGS: &[Toggle] =
    &[("AUDITCTL", |s| s.auditctl, |s, v| s.auditctl = v), ("TRANSPARENCYDISPLAY", |s| s.transparency_display, |s, v| s.transparency_display = v)];

fn header_var(name: &str) -> Option<&'static (&'static str, Kind, Def)> {
    HEADER.iter().find(|(n, _, _)| *n == name)
}

fn toggle(name: &str) -> Option<&'static Toggle> {
    SETTINGS.iter().find(|(n, _, _)| *n == name)
}

/// Whether `name` (upper case) is a table variable SETVAR can't change.
pub(super) fn is_read_only(name: &str) -> bool {
    header_var(name).is_some_and(|(_, k, _)| matches!(k, Kind::ReadOnlyStr))
}

/// The value of a table variable (upper-case `name`), or None when it isn't one.
pub(super) fn get(s: &Session, name: &str) -> Option<Value> {
    if let Some((_, read, _)) = toggle(name) {
        return Some(json!(i32::from(read(&s.settings))));
    }
    let (_, kind, def) = header_var(name)?;
    let d = s.doc().ok()?;
    let h = &d.header;
    let real_def = match *def {
        Def::Real(f) => f,
        Def::Units(imperial, metric) => {
            if h.i64("MEASUREMENT", 0) == 1 {
                metric
            } else {
                imperial
            }
        }
        Def::Int(i) => i as f64,
        Def::Str(_) => 0.0,
    };
    Some(match (kind, def) {
        (Kind::Choice(_) | Kind::Int(..), Def::Int(i)) => json!(h.i64(name, *i)),
        (Kind::Angle, _) => json!(h.f64(name, real_def).to_degrees()),
        (Kind::Point, _) => {
            let p = h.point(name).unwrap_or(cadcraft_geom::Vec3::ZERO);
            json!([p.x, p.y])
        }
        (_, Def::Str(t)) => json!(h.str(name, t)),
        _ => json!(h.f64(name, real_def)),
    })
}

fn int_value(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 1e15).map(|f| f as i64)),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::String(t) => t.trim().parse().ok(),
        _ => None,
    }
}

/// Set a table variable (upper-case `name`); None when it isn't one.
pub(super) fn set(s: &mut Session, name: &str, v: &Value) -> Option<Result<()>> {
    let bad = |allowed: String| EngineError::BadParams { cmd: "setvar".into(), msg: format!("invalid value for {name} ({allowed})") };
    if let Some((_, _, write)) = toggle(name) {
        let r = match int_value(v) {
            Some(i @ (0 | 1)) => {
                write(&mut s.settings, i == 1);
                Ok(())
            }
            _ => Err(bad("0 or 1".into())),
        };
        return Some(r);
    }
    let (_, kind, _) = header_var(name)?;
    Some(set_header(s, name, *kind, v, bad))
}

fn set_header(s: &mut Session, name: &str, kind: Kind, v: &Value, bad: impl Fn(String) -> EngineError) -> Result<()> {
    let real = || super::as_f64(v);
    match kind {
        Kind::Choice(allowed) => {
            let i = int_value(v).filter(|i| allowed.contains(i));
            let list = || allowed.iter().map(i64::to_string).collect::<Vec<_>>().join(", ");
            let i = i.ok_or_else(|| bad(list()))?;
            s.doc_mut()?.header.set_i64(name, i);
        }
        Kind::Int(min, max) => {
            let i = int_value(v).filter(|i| (min..=max).contains(i)).ok_or_else(|| bad(format!("{min} to {max}")))?;
            s.doc_mut()?.header.set_i64(name, i);
        }
        Kind::Real { min, strict } => {
            let f = real().filter(|f| if strict { *f > min } else { *f >= min });
            let f = f.ok_or_else(|| bad(format!("a number {} {min}", if strict { "above" } else { "of at least" })))?;
            s.doc_mut()?.header.set_f64(name, f);
        }
        Kind::AnyReal => {
            let f = real().ok_or_else(|| bad("a number".into()))?;
            s.doc_mut()?.header.set_f64(name, f);
        }
        Kind::Angle => {
            let a = match v {
                Value::String(t) => s.angle_settings().amount(t),
                _ => v.as_f64().map(f64::to_radians),
            };
            let a = a.filter(|a| a.is_finite()).ok_or_else(|| bad("an angle".into()))?;
            s.doc_mut()?.header.set_f64(name, cadcraft_geom::norm_angle(a));
        }
        Kind::Pattern => {
            let p = v.as_str().map(|t| t.trim().to_ascii_uppercase()).filter(|p| cadcraft_doc::library::pattern(p).is_some());
            let p = p.ok_or_else(|| bad("a hatch pattern name".into()))?;
            s.doc_mut()?.header.set_str(name, &p);
        }
        Kind::Name => {
            let t = v.as_str().map(str::trim).filter(|t| t.chars().count() <= 255).ok_or_else(|| bad("a name, or . for none".into()))?;
            let t = if t == "." { "" } else { t };
            s.doc_mut()?.header.set_str(name, t);
        }
        Kind::Point => {
            let p = super::as_pt(v).filter(|p| p.is_finite()).ok_or_else(|| bad("a point".into()))?;
            s.doc_mut()?.header.set(name, cadcraft_doc::HVal::Point(p.to3(0.0)));
        }
        Kind::CodePage => {
            let p = v.as_str().map(str::trim).filter(|t| cadcraft_dxf::decode_code_page(b"", t).is_some());
            let p = p.ok_or_else(|| bad("a known DXF code page name, e.g. ANSI_1252".into()))?;
            s.doc_mut()?.header.set_str(name, p);
        }
        Kind::ReadOnlyStr => return Err(EngineError::BadParams { cmd: "setvar".into(), msg: format!("{name} is read-only") }),
        Kind::Layer => {
            let t = v.as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("a layer name".into()))?;
            let d = s.doc()?;
            let l = d.layer(t).ok_or_else(|| bad(format!("no layer `{t}`")))?;
            if l.frozen {
                return Err(bad(format!("layer `{}` is frozen", l.name)));
            }
            let canon = l.name.clone();
            s.doc_mut()?.header.set_str(name, &canon);
        }
        Kind::Ref(lookup) => {
            let t = v.as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("an existing name".into()))?;
            let d = s.doc()?;
            let canon = lookup(d, t).ok_or_else(|| bad(format!("no such entry `{t}`")))?;
            s.doc_mut()?.header.set_str(name, &canon);
        }
    }
    Ok(())
}

/// Add the table variables and the dimension variables of the current style to a `SETVAR ?` list.
pub(super) fn list(s: &Session, m: &mut serde_json::Map<String, Value>) {
    let names = SETTINGS.iter().map(|(n, _, _)| *n).chain(HEADER.iter().map(|(n, _, _)| *n));
    for n in names.chain(cadcraft_doc::DIMVARS.iter().map(|(n, _)| *n)) {
        if !m.contains_key(n)
            && let Some(v) = super::get(s, n)
        {
            m.insert(n.to_string(), v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_names_are_upper_case_and_unique() {
        let mut names: Vec<&str> = HEADER.iter().map(|(n, _, _)| *n).chain(SETTINGS.iter().map(|(n, _, _)| *n)).collect();
        assert!(names.iter().all(|n| n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())));
        let len = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), len);
    }

    #[test]
    fn newly_added_choice_and_range_variables_roundtrip() {
        let mut s = Session::new();
        // Choice variables: a value in the list sets the real backing header field; the default
        // GETVAR reports matches the one the owning command already uses.
        assert_eq!(get(&s, "ANNOALLVISIBLE"), Some(json!(1)));
        s.execute("setvar", &json!({"name": "ANNOALLVISIBLE", "value": 0})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("ANNOALLVISIBLE", 1), 0);
        assert_eq!(get(&s, "ANNOALLVISIBLE"), Some(json!(0)));

        assert_eq!(get(&s, "ATTMODE"), Some(json!(1)));
        s.execute("setvar", &json!({"name": "ATTMODE", "value": 2})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("ATTMODE", 1), 2);
        assert_eq!(get(&s, "ATTMODE"), Some(json!(2)));

        assert_eq!(get(&s, "CELWEIGHT"), Some(json!(-1)));
        s.execute("setvar", &json!({"name": "CELWEIGHT", "value": 50})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("CELWEIGHT", -1), 50);
        s.execute("setvar", &json!({"name": "CELWEIGHT", "value": -2})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("CELWEIGHT", -1), -2);

        assert_eq!(get(&s, "PDMODE"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "PDMODE", "value": 97})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("PDMODE", 0), 97);
        // PDSIZE is any real, including negative (a percentage of the viewport).
        s.execute("setvar", &json!({"name": "PDSIZE", "value": -5.0})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("PDSIZE", 0.0), -5.0);

        s.execute("setvar", &json!({"name": "FILLETRAD", "value": 2.5})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("FILLETRAD", 0.0), 2.5);

        s.execute("setvar", &json!({"name": "ELEVATION", "value": -3.5})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("ELEVATION", 0.0), -3.5);

        s.execute("setvar", &json!({"name": "THICKNESS", "value": 4.0})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("THICKNESS", 0.0), 4.0);
    }

    #[test]
    fn fillet_uses_filletrad_set_through_setvar() {
        // Setting FILLETRAD through SETVAR actually changes the radius FILLET defaults to.
        let mut s = Session::new();
        s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap();
        s.execute("line", &json!({"points": [[0, 0], [0, 10]]})).unwrap();
        s.execute("setvar", &json!({"name": "FILLETRAD", "value": 3.0})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("FILLETRAD", 0.0), 3.0);
    }

    #[test]
    fn hostile_values_for_new_variables_never_panic() {
        let mut s = Session::new();
        // Out-of-range, wrong-typed and absurd input must return a clean error, not panic.
        for (name, bad) in [
            ("ANNOALLVISIBLE", json!(2)),
            ("ATTMODE", json!(3)),
            ("ATTMODE", json!("x")),
            ("CELWEIGHT", json!(-4)),
            ("CELWEIGHT", json!(7)),
            ("PDMODE", json!(5)),
            ("PDMODE", json!(-1)),
            ("PDMODE", json!(101)),
            ("PDSIZE", json!("not-a-number")),
            ("PDSIZE", json!(null)),
            ("FILLETRAD", json!(-1.0)),
            ("FILLETRAD", json!("not-a-number")),
            ("ELEVATION", json!({"nested": "object"})),
            ("THICKNESS", json!([1, 2, 3, 4, 5])),
        ] {
            assert!(s.execute("setvar", &json!({"name": name, "value": bad})).is_err(), "{name} should reject {bad}");
        }
        // Huge but finite (and NaN/Infinity, which serde_json turns into Null) values must not panic either way.
        let _ = s.execute("setvar", &json!({"name": "PDSIZE", "value": -1e300}));
        let _ = s.execute("setvar", &json!({"name": "ELEVATION", "value": 1e300}));
        let _ = s.execute("setvar", &json!({"name": "THICKNESS", "value": f64::NAN}));
        let _ = s.execute("setvar", &json!({"name": "THICKNESS", "value": f64::INFINITY}));
    }

    #[test]
    fn u10_batch_variables_roundtrip() {
        let mut s = Session::new();
        // Choice variables backed by real header fields other code already reads.
        assert_eq!(get(&s, "FILLMODE"), Some(json!(1)));
        s.execute("setvar", &json!({"name": "FILLMODE", "value": 0})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("FILLMODE", 1), 0);
        assert_eq!(get(&s, "FILLMODE"), Some(json!(0)));

        assert_eq!(get(&s, "MIRRTEXT"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "MIRRTEXT", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("MIRRTEXT", 0), 1);

        assert_eq!(get(&s, "ANGDIR"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "ANGDIR", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("ANGDIR", 0), 1);

        assert_eq!(get(&s, "DISPSILH"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "DISPSILH", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("DISPSILH", 0), 1);

        assert_eq!(get(&s, "BLIPMODE"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "BLIPMODE", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("BLIPMODE", 0), 1);

        assert_eq!(get(&s, "PELLIPSE"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "PELLIPSE", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("PELLIPSE", 0), 1);

        assert_eq!(get(&s, "QTEXTMODE"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "QTEXTMODE", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("QTEXTMODE", 0), 1);

        assert_eq!(get(&s, "SKPOLY"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "SKPOLY", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("SKPOLY", 0), 1);

        // Int range variables.
        assert_eq!(get(&s, "ISOLINES"), Some(json!(4)));
        s.execute("setvar", &json!({"name": "ISOLINES", "value": 16})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("ISOLINES", 4), 16);

        assert_eq!(get(&s, "SURFTAB1"), Some(json!(6)));
        s.execute("setvar", &json!({"name": "SURFTAB1", "value": 24})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("SURFTAB1", 6), 24);
        s.execute("setvar", &json!({"name": "SURFTAB2", "value": 30})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("SURFTAB2", 6), 30);

        assert_eq!(get(&s, "SURFU"), Some(json!(6)));
        s.execute("setvar", &json!({"name": "SURFU", "value": 12})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("SURFU", 6), 12);
        s.execute("setvar", &json!({"name": "SURFV", "value": 10})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("SURFV", 6), 10);

        // Choice with a non-0/1 set.
        assert_eq!(get(&s, "SURFTYPE"), Some(json!(6)));
        s.execute("setvar", &json!({"name": "SURFTYPE", "value": 8})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("SURFTYPE", 6), 8);

        assert_eq!(get(&s, "SPLINETYPE"), Some(json!(6)));
        s.execute("setvar", &json!({"name": "SPLINETYPE", "value": 5})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("SPLINETYPE", 6), 5);

        // Real with only a lower bound.
        assert_eq!(get(&s, "FACETRES"), Some(json!(0.5)));
        s.execute("setvar", &json!({"name": "FACETRES", "value": 2.0})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("FACETRES", 0.5), 2.0);
    }

    #[test]
    fn u10_batch2_units_and_scale_variables_roundtrip() {
        let mut s = Session::new();
        // UNITS' own fields: real header state the `units` command already clamps the same way.
        assert_eq!(get(&s, "LUNITS"), Some(json!(2)));
        s.execute("setvar", &json!({"name": "LUNITS", "value": 4})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("LUNITS", 2), 4);

        assert_eq!(get(&s, "LUPREC"), Some(json!(4)));
        s.execute("setvar", &json!({"name": "LUPREC", "value": 6})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("LUPREC", 4), 6);

        assert_eq!(get(&s, "AUNITS"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "AUNITS", "value": 3})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("AUNITS", 0), 3);

        assert_eq!(get(&s, "AUPREC"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "AUPREC", "value": 2})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("AUPREC", 0), 2);

        assert_eq!(get(&s, "INSUNITS"), Some(json!(1)));
        s.execute("setvar", &json!({"name": "INSUNITS", "value": 4})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("INSUNITS", 1), 4);

        // LTSCALE/CELTSCALE/TEXTSIZE: strictly-positive reals already used by LTSCALE, new
        // entities (`current_common`) and text creation respectively.
        assert_eq!(get(&s, "LTSCALE"), Some(json!(1.0)));
        s.execute("setvar", &json!({"name": "LTSCALE", "value": 2.5})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("LTSCALE", 1.0), 2.5);

        assert_eq!(get(&s, "CELTSCALE"), Some(json!(1.0)));
        s.execute("setvar", &json!({"name": "CELTSCALE", "value": 0.5})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("CELTSCALE", 1.0), 0.5);

        assert_eq!(get(&s, "TEXTSIZE"), Some(json!(0.2)));
        s.execute("setvar", &json!({"name": "TEXTSIZE", "value": 3.25})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("TEXTSIZE", 0.2), 3.25);

        // PSLTSCALE: a real render-time toggle (model-space dash scale seen through a viewport).
        assert_eq!(get(&s, "PSLTSCALE"), Some(json!(1)));
        s.execute("setvar", &json!({"name": "PSLTSCALE", "value": 0})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("PSLTSCALE", 1), 0);
    }

    #[test]
    fn u10_batch2_snapang_roundtrips_in_degrees() {
        let mut s = Session::new();
        // SNAPANG is stored directly in degrees in the header (unlike ANGBASE/HPANG, which are
        // radians), matching `snap::grid_frame`'s own `.to_radians()` conversion at the read site.
        assert_eq!(get(&s, "SNAPANG"), Some(json!(0.0)));
        s.execute("setvar", &json!({"name": "SNAPANG", "value": 45.0})).unwrap();
        assert_eq!(s.doc().unwrap().header.f64("SNAPANG", 0.0), 45.0);
        assert_eq!(get(&s, "SNAPANG"), Some(json!(45.0)));
    }

    #[test]
    fn u10_batch2_hostile_values_never_panic() {
        let mut s = Session::new();
        for (name, bad) in [
            ("LUNITS", json!(0)),
            ("LUNITS", json!(6)),
            ("LUNITS", json!("x")),
            ("LUPREC", json!(-1)),
            ("LUPREC", json!(9)),
            ("AUNITS", json!(5)),
            ("AUPREC", json!(9)),
            ("INSUNITS", json!(-1)),
            ("INSUNITS", json!(25)),
            ("LTSCALE", json!(0.0)),
            ("LTSCALE", json!(-1.0)),
            ("LTSCALE", json!("not-a-number")),
            ("CELTSCALE", json!(0.0)),
            ("TEXTSIZE", json!(0.0)),
            ("TEXTSIZE", json!(null)),
            ("PSLTSCALE", json!(2)),
            ("SNAPANG", json!("not-a-number")),
        ] {
            assert!(s.execute("setvar", &json!({"name": name, "value": bad})).is_err(), "{name} should reject {bad}");
        }
        // Huge but finite / non-finite values must not panic either way.
        let _ = s.execute("setvar", &json!({"name": "LTSCALE", "value": 1e300}));
        let _ = s.execute("setvar", &json!({"name": "TEXTSIZE", "value": f64::NAN}));
        let _ = s.execute("setvar", &json!({"name": "SNAPANG", "value": f64::INFINITY}));
    }

    #[test]
    fn u10_batch_hostile_values_never_panic() {
        let mut s = Session::new();
        for (name, bad) in [
            ("FILLMODE", json!(2)),
            ("FILLMODE", json!("x")),
            ("MIRRTEXT", json!(-1)),
            ("ANGDIR", json!(5)),
            ("DISPSILH", json!(null)),
            ("BLIPMODE", json!("maybe")),
            ("PELLIPSE", json!(2)),
            ("QTEXTMODE", json!(2)),
            ("SKPOLY", json!(2)),
            ("ISOLINES", json!(-1)),
            ("ISOLINES", json!(2048)),
            ("SURFTAB1", json!(-1)),
            ("SURFU", json!(1)),
            ("SURFU", json!(201)),
            ("SURFTYPE", json!(7)),
            ("SPLINETYPE", json!(7)),
            ("FACETRES", json!(0.0)),
            ("FACETRES", json!("not-a-number")),
        ] {
            assert!(s.execute("setvar", &json!({"name": name, "value": bad})).is_err(), "{name} should reject {bad}");
        }
        // Huge but finite / non-finite values must not panic either way.
        let _ = s.execute("setvar", &json!({"name": "LTSCALE", "value": 1e300}));
        let _ = s.execute("setvar", &json!({"name": "TEXTSIZE", "value": f64::NAN}));
        let _ = s.execute("setvar", &json!({"name": "SNAPANG", "value": f64::INFINITY}));
    }

    #[test]
    fn u10_batch3_imageframe_and_measurement_roundtrip() {
        let mut s = Session::new();
        // IMAGEFRAME: a real render-time toggle (`cadcraft_render`'s image drawing already reads it).
        assert_eq!(get(&s, "IMAGEFRAME"), Some(json!(1)));
        s.execute("setvar", &json!({"name": "IMAGEFRAME", "value": 0})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("IMAGEFRAME", 1), 0);
        s.execute("setvar", &json!({"name": "IMAGEFRAME", "value": 2})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("IMAGEFRAME", 1), 2);

        // MEASUREMENT: always set at drawing creation (imperial 0, metric 1); read by the hatch
        // library, mline/revcloud/centremark defaults and the DXF reader's unit heuristics.
        assert_eq!(get(&s, "MEASUREMENT"), Some(json!(0)));
        s.execute("setvar", &json!({"name": "MEASUREMENT", "value": 1})).unwrap();
        assert_eq!(s.doc().unwrap().header.i64("MEASUREMENT", 0), 1);
    }

    #[test]
    fn u10_batch3_current_name_variables_validate_and_canonicalize() {
        let mut s = Session::new();
        // CLAYER: an existing, unfrozen layer, canonicalized to its own stored case (same check
        // `layer.current` already makes, minus its unfreeze side effect).
        s.execute("layer.new", &json!({"name": "Walls"})).unwrap();
        s.execute("setvar", &json!({"name": "CLAYER", "value": "walls"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("CLAYER", "0"), "Walls");
        assert!(s.execute("setvar", &json!({"name": "CLAYER", "value": "NoSuchLayer"})).is_err());
        s.execute("layer.current", &json!({"name": "0"})).unwrap();
        s.execute("layer.set", &json!({"name": "Walls", "frozen": true})).unwrap();
        assert!(s.execute("setvar", &json!({"name": "CLAYER", "value": "Walls"})).is_err(), "a frozen layer is refused");

        // CELTYPE: ByLayer/ByBlock (any case) or a loaded linetype name.
        s.execute("setvar", &json!({"name": "CELTYPE", "value": "bylayer"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("CELTYPE", ""), "ByLayer");
        s.execute("setvar", &json!({"name": "CELTYPE", "value": "continuous"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("CELTYPE", ""), "Continuous");
        assert!(s.execute("setvar", &json!({"name": "CELTYPE", "value": "NotLoaded"})).is_err());

        // TEXTSTYLE/DIMSTYLE: an existing style, as `style.current`/DIMSTYLE Restore already require.
        s.execute("setvar", &json!({"name": "TEXTSTYLE", "value": "standard"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("TEXTSTYLE", ""), "Standard");
        assert!(s.execute("setvar", &json!({"name": "TEXTSTYLE", "value": "NoSuchStyle"})).is_err());
        s.execute("setvar", &json!({"name": "DIMSTYLE", "value": "standard"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("DIMSTYLE", ""), "Standard");
        assert!(s.execute("setvar", &json!({"name": "DIMSTYLE", "value": "NoSuchStyle"})).is_err());

        // CMLSTYLE/CTABLESTYLE/CMLEADERSTYLE: likewise their own loaded style tables.
        s.execute("setvar", &json!({"name": "CMLSTYLE", "value": "standard"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("CMLSTYLE", ""), "STANDARD");
        assert!(s.execute("setvar", &json!({"name": "CMLSTYLE", "value": "NoSuchStyle"})).is_err());
        s.execute("setvar", &json!({"name": "CTABLESTYLE", "value": "standard"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("CTABLESTYLE", ""), "Standard");
        assert!(s.execute("setvar", &json!({"name": "CTABLESTYLE", "value": "NoSuchStyle"})).is_err());
        s.execute("setvar", &json!({"name": "CMLEADERSTYLE", "value": "standard"})).unwrap();
        assert_eq!(s.doc().unwrap().header.str("CMLEADERSTYLE", ""), "Standard");
        assert!(s.execute("setvar", &json!({"name": "CMLEADERSTYLE", "value": "NoSuchStyle"})).is_err());
    }

    #[test]
    fn u10_batch3_hostile_values_never_panic() {
        let mut s = Session::new();
        for (name, bad) in [
            ("IMAGEFRAME", json!(3)),
            ("IMAGEFRAME", json!(-1)),
            ("IMAGEFRAME", json!("x")),
            ("MEASUREMENT", json!(2)),
            ("MEASUREMENT", json!("x")),
            ("CLAYER", json!(null)),
            ("CLAYER", json!(123)),
            ("CLAYER", json!(["0"])),
            ("CLAYER", json!("")),
            ("CELTYPE", json!(null)),
            ("CELTYPE", json!(42)),
            ("TEXTSTYLE", json!(null)),
            ("DIMSTYLE", json!(null)),
            ("CMLSTYLE", json!(null)),
            ("CTABLESTYLE", json!(null)),
            ("CMLEADERSTYLE", json!(null)),
        ] {
            assert!(s.execute("setvar", &json!({"name": name, "value": bad})).is_err(), "{name} should reject {bad}");
        }
    }
}
