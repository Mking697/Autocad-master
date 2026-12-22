//! Text and shape glyphs embedded in complex linetypes (a gas line's `---- GAS ---- GAS ----`,
//! a fence line's repeated `[BOX]` symbol).
//!
//! A dash element may carry a text (DXF `74` bit 2, `9` string) or a shape (`74` bit 4, `75`
//! shape number). As in a `.lin` definition, where the bracketed text/shape follows the dash or
//! gap that carries it, it is placed where that element ends, at every repeat of the pattern
//! (laid out from the start of the run like [`crate::linetype::apply`]):
//! - height/scale: the element's scale (`46`) times the linetype scale — for text, also times
//!   the text style's fixed height when it has one;
//! - origin: the anchor shifted by the X/Y offsets (`44`/`45`, times the linetype scale) along
//!   and across the line;
//! - rotation (`50`): relative to the line direction, or absolute (`74` bit 1);
//! - for text: font, width factor, oblique angle and mirroring from the text style (`340`);
//! - for a shape: the SHX/SHP font file named by the text style's font field (`340`), resolved
//!   through [`cadcraft_fonts::shx::find`] (same `CADCRAFT_SHX_DIRS` lookup a text style's SHX
//!   font already uses), and the shape's glyph outline ([`cadcraft_fonts::shx::ShxFont::glyph_outline`])
//!   drawn at its own design size times the element's scale — a shape has no cap-height
//!   convention to normalise against, unlike text (AutoCAD's SHAPE command height is a plain
//!   multiplier of the shape's design size).
//!
//! A shape element whose style/font can't be resolved (no style, a non-SHX font, a file
//! `CADCRAFT_SHX_DIRS` doesn't have or can't parse) or whose shape number the file doesn't
//! define draws nothing for that instance and leaves its gap empty — the same graceful,
//! never-panicking fallback already used for a missing/invalid SHX text font.

use cadcraft_doc::{DashElement, Drawing, Linetype};
use cadcraft_fonts::{Shaped, TextFont, TextParams};
use cadcraft_geom::Vec2;

/// Upper bound on the texts/shapes drawn along one run (hostile scales; `apply` caps the dashes).
const MAX_TEXTS: usize = 10_000;

/// One text element of the pattern, shaped once at the origin.
struct Element {
    /// Distance from the start of a pattern repeat to the anchor (where the element ends).
    at: f64,
    local: Shaped,
    rotation: f64,
    absolute: bool,
    offset: Vec2,
}

/// The texts/shapes of `lt` along the polyline `pts`, in the coordinates of `pts`. Empty when
/// the linetype has no text or shape elements, or its scaled pattern is drawn continuous
/// (shorter than `min_pattern`, or repeating too often).
pub fn texts(d: &Drawing, pts: &[Vec2], lt: &Linetype, scale: f64, min_pattern: f64) -> Vec<Shaped> {
    let mut out = Vec::new();
    let has_element = |e: &DashElement| e.text.as_deref().is_some_and(|t| !t.trim().is_empty()) || e.shape.is_some();
    if pts.len() < 2 || !lt.pattern.iter().any(has_element) {
        return out;
    }
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let total = lt.pattern_length() * scale;
    let len: f64 = pts.windows(2).map(|w| w.first().zip(w.get(1)).map(|(a, b)| a.dist(*b)).unwrap_or(0.0)).sum();
    if !(total.is_finite() && total > 1e-12 && len.is_finite()) || total < min_pattern || len / total > 50_000.0 {
        return out;
    }
    let elements = elements(d, lt, scale);
    if elements.is_empty() {
        return out;
    }
    let mut walk = Walk { pts, i: 0, start: 0.0 };
    let mut base = 0.0;
    'repeats: while base <= len {
        for el in &elements {
            let s = base + el.at;
            if s > len + 1e-9 || out.len() >= MAX_TEXTS {
                break 'repeats;
            }
            let Some((p, dir)) = walk.at(s) else { break 'repeats };
            let origin = p + dir * el.offset.x + dir.perp() * el.offset.y;
            let rot = if el.absolute { el.rotation } else { dir.angle() + el.rotation };
            let mut sh = el.local.clone();
            sh.map(|q| origin + q.rotate(rot));
            out.push(sh);
        }
        base += total;
    }
    out
}

/// The text/shape elements of `lt`, scaled by `scale`, in pattern order.
fn elements(d: &Drawing, lt: &Linetype, scale: f64) -> Vec<Element> {
    let mut out = Vec::new();
    let mut at = 0.0;
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    for el in &lt.pattern {
        at += el.length.abs() * scale;
        let local = if let Some(text) = el.text.as_deref().filter(|t| !t.trim().is_empty()) {
            let Some(sh) = text_glyph(d, el, text, scale) else { continue };
            sh
        } else if let Some(number) = el.shape {
            let Some(sh) = shape_glyph(d, el, number, scale) else { continue };
            sh
        } else {
            continue;
        };
        out.push(Element {
            at,
            local,
            rotation: finite(el.rotation),
            absolute: el.absolute,
            offset: Vec2::new(finite(el.offset.x), finite(el.offset.y)) * scale,
        });
    }
    out
}

/// Shapes one text element: `None` when its scaled height isn't a usable positive number.
fn text_glyph(d: &Drawing, el: &DashElement, text: &str, scale: f64) -> Option<Shaped> {
    let ts = d.text_style(el.style.as_deref().unwrap_or("Standard")).cloned().unwrap_or_default();
    let k = if el.scale.is_finite() && el.scale > 0.0 { el.scale } else { 1.0 };
    let fixed = if ts.height.is_finite() && ts.height > 0.0 { ts.height } else { 1.0 };
    let height = k * fixed * scale;
    if !(height.is_finite() && height > 0.0) {
        return None;
    }
    let font = TextFont::resolve_with_big_font(&ts.font, &ts.big_font);
    let params = TextParams {
        width_factor: if ts.width_factor.is_finite() && ts.width_factor > 0.0 { ts.width_factor } else { 1.0 },
        oblique: if ts.oblique.is_finite() { ts.oblique } else { 0.0 },
        backwards: ts.backwards,
        upside_down: ts.upside_down,
        ..TextParams::new(Vec2::ZERO, height)
    };
    let (local, _) = cadcraft_fonts::place(&font, text, &params);
    Some(local)
}

/// Shapes one SHAPE element from its referenced SHX/SHP font: `None` when the element's style
/// doesn't resolve to a parseable SHX font (no style, a non-SHX font, a file
/// `CADCRAFT_SHX_DIRS` doesn't have or can't parse), the font doesn't define that shape number,
/// or its byte-code program is malformed — the same hostile-input fallback already used for a
/// missing/invalid SHX text font: the instance is simply skipped, never drawn and never a panic.
fn shape_glyph(d: &Drawing, el: &DashElement, number: u16, scale: f64) -> Option<Shaped> {
    let ts = d.text_style(el.style.as_deref().unwrap_or("Standard"))?;
    let font = cadcraft_fonts::shx::find(&ts.font)?;
    let glyph = font.glyph_outline(u32::from(number))?;
    let k = if el.scale.is_finite() && el.scale > 0.0 { el.scale } else { 1.0 };
    let s = k * scale;
    if !(s.is_finite() && s > 0.0) {
        return None;
    }
    let mut sh = Shaped::default();
    for stroke in &glyph.strokes {
        let pts: Vec<Vec2> = stroke.iter().map(|&(x, y)| Vec2::new(x * s, y * s)).filter(|p| p.x.is_finite() && p.y.is_finite()).collect();
        if pts.len() > 1 {
            sh.strokes.push(pts);
        }
    }
    if sh.strokes.is_empty() { None } else { Some(sh) }
}

/// Points along a polyline at increasing distances.
struct Walk<'a> {
    pts: &'a [Vec2],
    /// Current segment `pts[i]..pts[i + 1]`.
    i: usize,
    /// Distance from the start of the polyline to `pts[i]`.
    start: f64,
}

impl Walk<'_> {
    /// The point at distance `s` (not less than the previous call's) and the unit direction of
    /// its segment; the last segment is extended for `s` slightly past the end.
    fn at(&mut self, s: f64) -> Option<(Vec2, Vec2)> {
        loop {
            let (a, b) = (*self.pts.get(self.i)?, *self.pts.get(self.i + 1)?);
            let seg = a.dist(b);
            let last = self.i + 2 >= self.pts.len();
            if seg > 1e-15 && (s <= self.start + seg || last) {
                let dir = (b - a) / seg;
                return Some((a + dir * (s - self.start), dir));
            }
            if last {
                return None;
            }
            self.start += seg;
            self.i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_doc::DashElement;

    fn gas() -> Linetype {
        Linetype {
            name: "GAS".into(),
            description: String::new(),
            pattern: vec![
                DashElement::dash(0.5),
                DashElement { text: Some("G".into()), scale: 0.1, ..DashElement::dash(-0.2) },
                DashElement::dash(-0.25),
            ],
        }
    }

    /// The leftmost x of each text.
    fn starts(sh: &[Shaped]) -> Vec<f64> {
        sh.iter().map(|s| s.strokes.iter().flatten().map(|p| p.x).fold(f64::INFINITY, f64::min)).collect()
    }

    #[test]
    fn one_text_per_repeat_at_the_end_of_its_element() {
        let d = Drawing::new_imperial();
        let t = texts(&d, &[Vec2::ZERO, Vec2::new(2.0, 0.0)], &gas(), 1.0, 0.0);
        // Pattern 0.95 long: anchors at 0.7 and 1.65.
        assert_eq!(t.len(), 2);
        let x = starts(&t);
        assert!(x[0] >= 0.69 && x[0] < 0.75, "{x:?}");
        assert!(x[1] >= 1.64 && x[1] < 1.70, "{x:?}");
    }

    #[test]
    fn no_text_when_drawn_continuous() {
        let d = Drawing::new_imperial();
        assert!(texts(&d, &[Vec2::ZERO, Vec2::new(2.0, 0.0)], &gas(), 1.0, 5.0).is_empty());
        let plain = Linetype::simple("DASHED", "", &[0.5, -0.25]);
        assert!(texts(&d, &[Vec2::ZERO, Vec2::new(2.0, 0.0)], &plain, 1.0, 0.0).is_empty());
    }

    #[test]
    fn hostile_values_never_panic() {
        let d = Drawing::new_imperial();
        let mut lt = gas();
        for el in &mut lt.pattern {
            el.scale = f64::NAN;
            el.offset = Vec2::new(f64::INFINITY, f64::NAN);
            el.rotation = f64::NEG_INFINITY;
        }
        let pts = [Vec2::ZERO, Vec2::ZERO, Vec2::new(1e6, 0.0), Vec2::new(1e6, 0.0)];
        for scale in [f64::NAN, 0.0, -1.0, 1e-9, 1e300] {
            let t = texts(&d, &pts, &lt, scale, 0.0);
            assert!(t.len() <= MAX_TEXTS);
        }
    }

    /// A minimal, synthetic "AutoCAD-86 shapes 1.0" file (never a real Autodesk one, same
    /// layout as `cadcraft_fonts::shx`'s own tests) defining shape 0 (font header) and one
    /// glyph, `number`, whose program is `codes`.
    fn synth_shx(number: u16, codes: &[u8]) -> Vec<u8> {
        let mut rec0 = b"0\0".to_vec();
        rec0.extend_from_slice(&[6, 2, 0, 0]); // above, below, mode, terminator.
        let mut rec1 = b"S\0".to_vec();
        rec1.extend_from_slice(codes);

        let mut out = b"AutoCAD-86 shapes 1.0
"
        .to_vec();
        out.resize(0x17, 0);
        out.push(0x1A);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&number.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(rec0.len() as u16).to_le_bytes());
        out.extend_from_slice(&number.to_le_bytes());
        out.extend_from_slice(&(rec1.len() as u16).to_le_bytes());
        out.extend_from_slice(&rec0);
        out.extend_from_slice(&rec1);
        out.extend_from_slice(b"EOF");
        out
    }

    /// A drawing with a "ZIGSHAPE" text style naming a registered SHX font (the style a `340`
    /// handle on a SHAPE element would point at).
    fn drawing_with_shx_style(font_name: &str) -> Drawing {
        let mut d = Drawing::new_imperial();
        d.text_styles.push(cadcraft_doc::TextStyle { name: "ZIGSHAPE".into(), font: font_name.into(), height: 0.0, ..Default::default() });
        d
    }

    fn fence_with_shape(number: u16) -> Linetype {
        Linetype {
            name: "FENCESHAPE".into(),
            description: String::new(),
            pattern: vec![
                DashElement::dash(0.5),
                DashElement { shape: Some(number), style: Some("ZIGSHAPE".into()), scale: 2.0, ..DashElement::dash(-0.2) },
                DashElement::dash(-0.25),
            ],
        }
    }

    #[test]
    fn shape_element_draws_the_real_glyph_at_position_scale_and_rotation() {
        cadcraft_fonts::shx::register("cadcraft-test-fence-shape.shx", &synth_shx(7, &[8, 10, 0, 0])).expect("registers");
        let d = drawing_with_shx_style("cadcraft-test-fence-shape.shx");
        let mut lt = fence_with_shape(7);
        lt.pattern[1].rotation = std::f64::consts::FRAC_PI_2;
        lt.pattern[1].absolute = true;
        let t = texts(&d, &[Vec2::ZERO, Vec2::new(2.0, 0.0)], &lt, 1.0, 0.0);
        // Pattern 0.95 long: anchors at 0.7 and 1.65; the shape glyph (a 10-unit vector scaled
        // by the element's scale=2.0) draws as a single stroke, rotated 90 degrees absolute so
        // its 20-unit run lies along Y, not X.
        assert_eq!(t.len(), 2, "{t:?}");
        for (sh, anchor_x) in t.iter().zip([0.7, 1.65]) {
            assert_eq!(sh.strokes.len(), 1, "{sh:?}");
            let pts = &sh.strokes[0];
            assert_eq!(pts.len(), 2);
            assert!((pts[0].x - anchor_x).abs() < 1e-6 && pts[0].y.abs() < 1e-6, "{pts:?}");
            assert!((pts[1].x - anchor_x).abs() < 1e-6, "{pts:?}");
            assert!((pts[1].y.abs() - 20.0).abs() < 1e-6, "{pts:?}");
        }
    }

    #[test]
    fn shape_scale_follows_the_linetype_scale() {
        cadcraft_fonts::shx::register("cadcraft-test-fence-scale.shx", &synth_shx(9, &[8, 10, 0, 0])).expect("registers");
        let d = drawing_with_shx_style("cadcraft-test-fence-scale.shx");
        let lt = fence_with_shape(9);
        let len = |ltscale: f64| {
            let t = texts(&d, &[Vec2::ZERO, Vec2::new(2.0, 0.0)], &lt, ltscale, 0.0);
            t.first().and_then(|s| s.strokes.first()).map(|pts| pts[0].dist(pts[1])).unwrap_or(0.0)
        };
        let (l1, l2) = (len(1.0), len(2.0));
        assert!(l1 > 0.0, "{l1}");
        assert!((l2 / l1 - 2.0).abs() < 1e-6, "{l1} {l2}");
    }

    #[test]
    fn hostile_shape_elements_never_panic_and_draw_nothing() {
        let pts = [Vec2::ZERO, Vec2::new(2.0, 0.0)];

        // No style named on the element: falls back to "Standard" (not an SHX font) -> skipped.
        let d = Drawing::new_imperial();
        let unstyled = fence_with_shape(5);
        assert!(texts(&d, &pts, &unstyled, 1.0, 0.0).is_empty());

        // Style names a font that was never registered/found on disk.
        let d = drawing_with_shx_style("cadcraft-test-shape-missing-file.shx");
        let missing_file = fence_with_shape(5);
        assert!(texts(&d, &pts, &missing_file, 1.0, 0.0).is_empty());

        // Style's font resolves, but the shape number isn't defined in it.
        cadcraft_fonts::shx::register("cadcraft-test-shape-badnum.shx", &synth_shx(3, &[8, 10, 0, 0])).expect("registers");
        let d = drawing_with_shx_style("cadcraft-test-shape-badnum.shx");
        let bad_number = fence_with_shape(65535);
        assert!(texts(&d, &pts, &bad_number, 1.0, 0.0).is_empty());

        // Registered bytes that don't parse as a valid SHX container at all.
        assert!(cadcraft_fonts::shx::register("cadcraft-test-shape-corrupt.shx", b"not an shx file").is_err());
        let d = drawing_with_shx_style("cadcraft-test-shape-corrupt.shx");
        let corrupt = fence_with_shape(5);
        assert!(texts(&d, &pts, &corrupt, 1.0, 0.0).is_empty());

        // Hostile scale/offset/rotation values on a valid shape element: bounded, no panic.
        let d = drawing_with_shx_style("cadcraft-test-fence-shape.shx");
        let mut hostile = fence_with_shape(7);
        for el in &mut hostile.pattern {
            el.scale = f64::NAN;
            el.offset = Vec2::new(f64::INFINITY, f64::NAN);
            el.rotation = f64::NEG_INFINITY;
        }
        let pts = [Vec2::ZERO, Vec2::ZERO, Vec2::new(1e6, 0.0), Vec2::new(1e6, 0.0)];
        for scale in [f64::NAN, 0.0, -1.0, 1e-9, 1e300] {
            let t = texts(&d, &pts, &hostile, scale, 0.0);
            assert!(t.len() <= MAX_TEXTS);
        }
    }
}
