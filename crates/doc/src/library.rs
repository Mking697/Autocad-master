//! CADCraft's own standard libraries: linetypes and hatch patterns.
//!
//! These definitions were written for CADCraft (CC0 / public domain as part of this codebase).
//! The names follow the industry-common names users expect (DASHED, CENTER, ANSI31…); the
//! dash and spacing values are our own.

use crate::{DashElement, Drawing, Linetype};

pub mod files;

/// The standard linetype library, defined in inches. Load it into a drawing with
/// [`standard_linetypes_for`], which scales it for metric drawings.
pub fn standard_linetypes() -> Vec<Linetype> {
    let s = |name: &str, desc: &str, d: &[f64]| Linetype::simple(name, desc, d);
    vec![
        s("BORDER", "Border __ __ . __ __ . __ __ .", &[0.5, -0.25, 0.5, -0.25, 0.0, -0.25]),
        s("CENTER", "Center ____ _ ____ _ ____", &[1.25, -0.25, 0.25, -0.25]),
        s("CENTER2", "Center (.5x) ___ _ ___ _", &[0.75, -0.125, 0.125, -0.125]),
        s("CENTERX2", "Center (2x) ________  __  ________", &[2.5, -0.5, 0.5, -0.5]),
        s("DASHDOT", "Dash dot __ . __ . __ .", &[0.5, -0.25, 0.0, -0.25]),
        s("DASHDOT2", "Dash dot (.5x) _._._._.", &[0.25, -0.125, 0.0, -0.125]),
        s("DASHED", "Dashed __ __ __ __", &[0.5, -0.25]),
        s("DASHED2", "Dashed (.5x) _ _ _ _ _", &[0.25, -0.125]),
        s("DASHEDX2", "Dashed (2x) ____  ____  ____", &[1.0, -0.5]),
        s("DIVIDE", "Divide ____ . . ____ . .", &[0.5, -0.25, 0.0, -0.25, 0.0, -0.25]),
        s("DOT", "Dot . . . . . . . .", &[0.0, -0.25]),
        s("DOT2", "Dot (.5x) ........", &[0.0, -0.125]),
        s("HIDDEN", "Hidden __ __ __ __", &[0.25, -0.125]),
        s("HIDDEN2", "Hidden (.5x) _ _ _ _ _", &[0.125, -0.0625]),
        s("HIDDENX2", "Hidden (2x) ____ ____ ____", &[0.5, -0.25]),
        s("PHANTOM", "Phantom ______  __  __  ______", &[1.25, -0.25, 0.25, -0.25, 0.25, -0.25]),
        s("PHANTOM2", "Phantom (.5x) ___ _ _ ___", &[0.625, -0.125, 0.125, -0.125, 0.125, -0.125]),
        Linetype {
            name: "FENCELINE1".into(),
            description: "Fenceline circle ----0-----0----".into(),
            pattern: vec![
                DashElement::dash(0.25),
                // The text goes where its element ends: centred between the two gaps.
                DashElement {
                    text: Some("o".into()),
                    style: Some("Standard".into()),
                    scale: 0.1,
                    offset: cadcraft_geom::Vec2::new(-0.035, -0.035),
                    ..DashElement::dash(-0.1)
                },
                DashElement::dash(-0.1),
                DashElement::dash(0.5),
            ],
        },
        s("ZIGZAG", "Zig zag /\\/\\/\\/\\/", &[0.0001, -0.2, 0.0001, -0.2]),
    ]
}

/// The standard linetypes as loaded into `d`. In a metric drawing (`MEASUREMENT` 1) every length
/// (dashes, gaps, text and shape size, offsets) is multiplied by 25.4, so the patterns measure
/// in millimetres what they measure in inches in an imperial drawing (DASHED: 12.7 on, 6.35
/// off) and LTSCALE 1 suits both, as CAD programs load ISO-scaled definitions for metric
/// drawings. Definitions already in a drawing are not changed.
pub fn standard_linetypes_for(d: &Drawing) -> Vec<Linetype> {
    let lib = standard_linetypes();
    if d.header.i64("MEASUREMENT", 0) != 1 {
        return lib;
    }
    lib.into_iter().map(|lt| scaled(lt, 25.4)).collect()
}

/// `lt` with every length multiplied by `k`.
fn scaled(mut lt: Linetype, k: f64) -> Linetype {
    for e in &mut lt.pattern {
        e.length *= k;
        e.offset = e.offset * k;
        if e.text.is_some() || e.shape.is_some() {
            e.scale *= k;
        }
    }
    lt
}

/// A hatch pattern line family: angle (degrees), origin, offset (shift along, spacing), dashes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PatternLine {
    pub angle: f64,
    pub origin: (f64, f64),
    pub delta: (f64, f64),
    pub dashes: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HatchPattern {
    pub name: &'static str,
    pub description: &'static str,
    pub lines: Vec<PatternLine>,
}

fn pl(angle: f64, origin: (f64, f64), delta: (f64, f64), dashes: &[f64]) -> PatternLine {
    PatternLine { angle, origin, delta, dashes: dashes.to_vec() }
}

/// The standard hatch pattern library.
pub fn standard_patterns() -> Vec<HatchPattern> {
    vec![
        HatchPattern { name: "SOLID", description: "Solid fill", lines: vec![] },
        HatchPattern { name: "ANSI31", description: "Iron, brick, stone masonry", lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.125), &[])] },
        HatchPattern {
            name: "ANSI32",
            description: "Steel",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.375), &[]), pl(45.0, (0.176777, 0.0), (0.0, 0.375), &[])],
        },
        HatchPattern {
            name: "ANSI33",
            description: "Bronze, brass, copper",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.25), &[]), pl(45.0, (0.176777, 0.0), (0.0, 0.25), &[0.125, -0.0625])],
        },
        HatchPattern {
            name: "ANSI34",
            description: "Plastic, rubber",
            lines: (0..4).map(|i| pl(45.0, (0.176777 * f64::from(i) / 2.0, 0.0), (0.0, 0.75), &[])).collect(),
        },
        HatchPattern {
            name: "ANSI35",
            description: "Fire brick, refractory",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.25), &[]), pl(45.0, (0.176777, 0.0), (0.0, 0.25), &[0.3125, -0.0625, 0.0, -0.0625])],
        },
        HatchPattern {
            name: "ANSI36",
            description: "Marble, slate, glass",
            lines: vec![pl(45.0, (0.0, 0.0), (0.21875, 0.125), &[0.3125, -0.0625, 0.0, -0.0625])],
        },
        HatchPattern {
            name: "ANSI37",
            description: "Lead, zinc, magnesium",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.125), &[]), pl(135.0, (0.0, 0.0), (0.0, 0.125), &[])],
        },
        HatchPattern {
            name: "ANSI38",
            description: "Aluminum",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.125), &[]), pl(135.0, (0.0, 0.0), (0.25, 0.125), &[0.3125, -0.1875])],
        },
        HatchPattern { name: "LINE", description: "Parallel horizontal lines", lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.125), &[])] },
        HatchPattern {
            name: "NET",
            description: "Horizontal / vertical grid",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.125), &[]), pl(90.0, (0.0, 0.0), (0.0, 0.125), &[])],
        },
        HatchPattern {
            name: "NET3",
            description: "Network pattern 0-60-120",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.125), &[]), pl(60.0, (0.0, 0.0), (0.0, 0.125), &[]), pl(120.0, (0.0, 0.0), (0.0, 0.125), &[])],
        },
        HatchPattern { name: "DOTS", description: "A series of dots", lines: vec![pl(0.0, (0.0, 0.0), (0.03125, 0.0625), &[0.0, -0.0625])] },
        HatchPattern { name: "DASH", description: "Dashed lines", lines: vec![pl(0.0, (0.0, 0.0), (0.125, 0.125), &[0.125, -0.125])] },
        HatchPattern {
            name: "BRICK",
            description: "Brick or masonry-type surface",
            lines: vec![
                // Running bond: courses 0.25 high, bricks 0.5 long. Each vertical family draws the
                // joints of every other course, 0.5 apart; the second is offset half a brick.
                pl(0.0, (0.0, 0.0), (0.0, 0.25), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.5), &[0.25, -0.25]),
                pl(90.0, (0.25, 0.0), (0.0, 0.5), &[-0.25, 0.25]),
            ],
        },
        HatchPattern {
            name: "SQUARE",
            description: "Small aligned squares",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.125), &[0.125, -0.125]), pl(90.0, (0.0, 0.0), (0.0, 0.125), &[0.125, -0.125])],
        },
        HatchPattern {
            name: "CROSS",
            description: "A series of crosses",
            lines: vec![pl(0.0, (0.0, 0.0), (0.25, 0.25), &[0.125, -0.375]), pl(90.0, (0.0625, -0.0625), (0.25, 0.25), &[0.125, -0.375])],
        },
        HatchPattern {
            name: "EARTH",
            description: "Earth or ground (subterranean)",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.25, 0.25), &[0.25, -0.25]),
                pl(0.0, (0.0, 0.09375), (0.25, 0.25), &[0.25, -0.25]),
                pl(0.0, (0.0, 0.1875), (0.25, 0.25), &[0.25, -0.25]),
                pl(90.0, (0.03125, 0.21875), (0.25, 0.25), &[0.25, -0.25]),
                pl(90.0, (0.125, 0.21875), (0.25, 0.25), &[0.25, -0.25]),
                pl(90.0, (0.21875, 0.21875), (0.25, 0.25), &[0.25, -0.25]),
            ],
        },
        HatchPattern {
            name: "GRASS",
            description: "Grass area",
            lines: vec![
                pl(90.0, (0.0, 0.0), (std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2), &[0.1875, -1.226]),
                pl(45.0, (0.0, 0.0), (0.0, 1.0), &[0.1875, -0.8125]),
                pl(135.0, (0.0, 0.0), (0.0, 1.0), &[0.1875, -0.8125]),
            ],
        },
        HatchPattern {
            name: "HONEY",
            description: "Honeycomb pattern",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.1875, 0.108253), &[0.125, -0.25]),
                pl(120.0, (0.0, 0.0), (0.1875, 0.108253), &[0.125, -0.25]),
                pl(60.0, (0.125, 0.0), (0.1875, 0.108253), &[0.125, -0.25]),
            ],
        },
        HatchPattern {
            name: "ZIGZAG",
            description: "Staircase effect",
            lines: vec![pl(0.0, (0.0, 0.0), (0.125, 0.125), &[0.125, -0.125]), pl(90.0, (0.125, 0.0), (0.125, 0.125), &[0.125, -0.125])],
        },
        // Drawn at the scale of the pattern CAD programs ship under this name (about 16x
        // coarser than first drawn here: AR-CONC hatches came out hundreds of times too dense).
        scaled_pattern(
            HatchPattern {
                name: "AR-CONC",
                description: "Random dot and stone pattern",
                lines: vec![
                    pl(50.0, (0.0, 0.0), (0.4, 0.25), &[0.15, -0.6]),
                    pl(355.0, (0.0, 0.0), (0.27, 0.3), &[0.12, -0.5]),
                    pl(100.0, (0.12, 0.05), (0.35, 0.33), &[0.1, -0.55]),
                    pl(0.0, (0.07, 0.02), (0.21, 0.17), &[0.0, -0.4]),
                ],
            },
            16.0,
        ),
        // Drawn at the scale of the pattern CAD programs ship under this name (about 16x
        // coarser than first drawn here: AR-CONC hatches came out hundreds of times too dense).
        scaled_pattern(
            HatchPattern {
                name: "AR-SAND",
                description: "Random dot pattern",
                lines: vec![
                    pl(37.5, (0.0, 0.0), (0.112, 0.0912), &[0.0, -0.22, 0.0, -0.14]),
                    pl(7.5, (0.0, 0.0), (0.157, 0.0724), &[0.0, -0.19, 0.0, -0.31]),
                    pl(-32.5, (0.0, 0.0), (0.091, 0.1312), &[0.0, -0.27, 0.0, -0.11]),
                ],
            },
            16.0,
        ),
        HatchPattern {
            name: "TRIANGLE",
            description: "Triangular tiling: three line families 60 degrees apart",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.2), &[]), pl(60.0, (0.0, 0.0), (0.0, 0.2), &[]), pl(120.0, (0.0, 0.0), (0.0, 0.2), &[])],
        },
        HatchPattern {
            name: "DIAMOND",
            description: "Diamond lattice: dashed lines at plus/minus 45 degrees",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.1875), &[0.1875, -0.09375]), pl(135.0, (0.0, 0.0), (0.0, 0.1875), &[0.1875, -0.09375])],
        },
        HatchPattern {
            name: "CHECKER",
            description: "Checkerboard grid: dashed horizontal and vertical lines, offset half a cell",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.25), &[0.25, -0.25]), pl(90.0, (0.125, 0.0), (0.0, 0.25), &[0.25, -0.25])],
        },
        HatchPattern {
            name: "SHINGLE",
            description: "Shingle courses: horizontal coursing with staggered vertical joints",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.6), &[0.3, -0.3]),
                pl(90.0, (0.3, 0.0), (0.0, 0.6), &[-0.3, 0.3]),
            ],
        },
        HatchPattern {
            name: "MASONRY",
            description: "Concrete masonry unit coursing: tall block courses with staggered joints",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.4), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.8), &[0.4, -0.4]),
                pl(90.0, (0.4, 0.0), (0.0, 0.8), &[-0.4, 0.4]),
            ],
        },
        HatchPattern {
            name: "MESH",
            description: "Fine wire mesh: tight horizontal/vertical grid with a diagonal accent",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.0625), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.0625), &[]),
                pl(45.0, (0.0, 0.0), (0.0, 0.25), &[0.0625, -0.1875]),
            ],
        },
        HatchPattern {
            name: "WAVE",
            description: "Water ripples: horizontal lines with alternating long and short dashes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.1875), &[0.3, -0.0625, 0.1, -0.0625])],
        },
        HatchPattern {
            name: "INSULATION",
            description: "Batt insulation: wide zigzag from two diagonal dashed families",
            lines: vec![pl(45.0, (0.0, 0.0), (0.25, 0.25), &[0.3, -0.05]), pl(135.0, (0.25, 0.0), (0.25, 0.25), &[0.3, -0.05])],
        },
        HatchPattern {
            name: "TERRAZZO",
            description: "Terrazzo flooring: scattered dot-and-dash speckles at three angles",
            lines: vec![
                pl(20.0, (0.0, 0.0), (0.09, 0.07), &[0.0, -0.18, 0.0, -0.09]),
                pl(80.0, (0.0, 0.0), (0.11, 0.08), &[0.0, -0.2, 0.0, -0.1]),
                pl(140.0, (0.0, 0.0), (0.085, 0.095), &[0.0, -0.15, 0.0, -0.08]),
            ],
        },
        HatchPattern {
            name: "GRAVEL",
            description: "Loose gravel or aggregate: coarse angled dash-dot speckles",
            lines: vec![pl(25.0, (0.0, 0.0), (0.3, 0.22), &[0.05, -0.35, 0.0, -0.18]), pl(110.0, (0.0, 0.0), (0.26, 0.2), &[0.05, -0.3, 0.0, -0.2])],
        },
        HatchPattern {
            name: "PLANK",
            description: "Wood plank flooring: long board lines with staggered end-seam ticks",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.5), &[]),
                pl(90.0, (0.0, 0.0), (2.0, 1.0), &[0.05, -1.95]),
                pl(90.0, (1.0, 0.5), (2.0, 1.0), &[0.05, -1.95]),
            ],
        },
        HatchPattern {
            name: "CORK",
            description: "Cork texture: fine short dashes at three angles",
            lines: vec![
                pl(10.0, (0.0, 0.0), (0.05, 0.045), &[0.015, -0.05]),
                pl(95.0, (0.0, 0.0), (0.055, 0.05), &[0.015, -0.055]),
                pl(170.0, (0.0, 0.0), (0.045, 0.04), &[0.015, -0.045]),
            ],
        },
        HatchPattern {
            name: "BASKETWEAVE",
            description: "Basket-weave tiling: alternating horizontal and vertical dashed strips",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.5), &[0.5, -0.5]), pl(90.0, (0.25, 0.25), (0.0, 0.5), &[0.5, -0.5])],
        },
        HatchPattern {
            name: "SCALES",
            description: "Fish-scale shingles: shallow alternating dashed rows",
            lines: vec![pl(15.0, (0.0, 0.0), (0.0, 0.2), &[0.25, -0.05]), pl(-15.0, (0.0, 0.1), (0.0, 0.2), &[0.25, -0.05])],
        },
        HatchPattern {
            name: "STARS",
            description: "Scattered small stars: four short-dash families 45 degrees apart",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.3, 0.3), &[0.06, -0.24]),
                pl(45.0, (0.0, 0.0), (0.3, 0.3), &[0.06, -0.24]),
                pl(90.0, (0.0, 0.0), (0.3, 0.3), &[0.06, -0.24]),
                pl(135.0, (0.0, 0.0), (0.3, 0.3), &[0.06, -0.24]),
            ],
        },
        HatchPattern {
            name: "CLAYTILE",
            description: "Clay roof tile: vertical ribs with coarse horizontal coursing",
            lines: vec![pl(90.0, (0.0, 0.0), (0.0, 0.1875), &[]), pl(0.0, (0.0, 0.0), (0.0, 0.75), &[0.5, -0.25])],
        },
        HatchPattern {
            name: "FLAGSTONE",
            description: "Flagstone paving: irregular joints from three angled dashed families",
            lines: vec![
                pl(5.0, (0.0, 0.0), (0.0, 0.6), &[0.4, -0.2, 0.15, -0.15]),
                pl(100.0, (0.0, 0.0), (0.0, 0.55), &[0.35, -0.25, 0.2, -0.1]),
                pl(205.0, (0.0, 0.0), (0.0, 0.5), &[0.3, -0.2]),
            ],
        },
        HatchPattern {
            name: "TWEED",
            description: "Woven fabric texture: fine short dashes crossing at a shallow angle",
            lines: vec![pl(10.0, (0.0, 0.0), (0.04, 0.05), &[0.08, -0.04]), pl(100.0, (0.0, 0.0), (0.04, 0.05), &[0.08, -0.04])],
        },
        HatchPattern {
            name: "HERRINGBONE",
            description: "Herringbone weave: staggered 45/135 degree dashed courses forming V chevrons",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.35), &[0.5, -0.2]), pl(135.0, (0.175, 0.0), (0.0, 0.35), &[0.5, -0.2])],
        },
        HatchPattern {
            name: "PICKET",
            description: "Picket fence: evenly spaced continuous vertical boards",
            lines: vec![pl(90.0, (0.0, 0.0), (0.0, 0.2), &[])],
        },
        HatchPattern {
            name: "SHAKE",
            description: "Wood shake roofing: ragged staggered coursing with irregular joint lengths",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.35), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.7), &[0.2, -0.15, 0.35, -0.35]),
                pl(90.0, (0.35, 0.35), (0.0, 0.7), &[0.35, -0.35, 0.2, -0.15]),
            ],
        },
        HatchPattern {
            name: "SOIL",
            description: "Ground / soil: dense short horizontal dashes staggered row to row",
            lines: vec![pl(0.0, (0.0, 0.0), (0.15, 0.1), &[0.1, -0.08]), pl(0.0, (0.075, 0.05), (0.15, 0.1), &[0.08, -0.1])],
        },
        HatchPattern {
            name: "ROCK",
            description: "Rockfill / riprap: coarse irregular dash-dot speckles at three angles",
            lines: vec![
                pl(15.0, (0.0, 0.0), (0.4, 0.3), &[0.12, -0.45, 0.0, -0.2]),
                pl(95.0, (0.0, 0.0), (0.35, 0.28), &[0.1, -0.4, 0.0, -0.22]),
                pl(160.0, (0.0, 0.0), (0.38, 0.32), &[0.11, -0.42, 0.0, -0.18]),
            ],
        },
        HatchPattern {
            name: "SAND",
            description: "Fine stipple: a dense grid of tiny dots",
            lines: vec![pl(0.0, (0.0, 0.0), (0.02, 0.025), &[0.0, -0.025])],
        },
        HatchPattern {
            name: "WATER",
            description: "Still water: widely spaced horizontal lines with long-short surface dashes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[0.6, -0.3, 0.2, -0.2])],
        },
        HatchPattern {
            name: "CONCRETE",
            description: "Poured concrete: fine two-angle dot-dash speckle, lighter than a gravel fill",
            lines: vec![pl(30.0, (0.0, 0.0), (0.12, 0.09), &[0.0, -0.1, 0.0, -0.06]), pl(120.0, (0.0, 0.0), (0.1, 0.11), &[0.0, -0.09, 0.0, -0.07])],
        },
        HatchPattern {
            name: "ICE",
            description: "Fractured ice: three steep crossing dashed line families forming angular facets",
            lines: vec![
                pl(20.0, (0.0, 0.0), (0.0, 0.3), &[0.4, -0.15, 0.1, -0.1]),
                pl(70.0, (0.0, 0.0), (0.0, 0.28), &[0.35, -0.12, 0.08, -0.12]),
                pl(160.0, (0.0, 0.0), (0.0, 0.32), &[0.3, -0.18]),
            ],
        },
        HatchPattern {
            name: "FOAM",
            description: "Foam bubbles: small short dashes crossing at right angles, offset half a cell",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.12, 0.1), &[0.04, -0.08, 0.0, -0.06]),
                pl(90.0, (0.06, 0.05), (0.12, 0.1), &[0.04, -0.08, 0.0, -0.06]),
            ],
        },
        HatchPattern {
            name: "ACOUSTIC",
            description: "Acoustic tile perforation: a regular grid of fine round dots",
            lines: vec![pl(0.0, (0.0, 0.0), (0.1, 0.1), &[0.0, -0.1])],
        },
        HatchPattern {
            name: "RUBBER",
            description: "Ribbed rubber matting: crossing 45/135 degree dashed diagonal ribs",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.2), &[0.15, -0.05]), pl(135.0, (0.0, 0.0), (0.0, 0.2), &[0.15, -0.05])],
        },
        HatchPattern {
            name: "GLASSBLOCK",
            description: "Glass block wall: a coarse square grid with a diagonal glint accent per block",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.8), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.8), &[]),
                pl(45.0, (0.0, 0.0), (0.0, 1.131), &[0.1, -1.031]),
            ],
        },
        HatchPattern {
            name: "STEELPLATE",
            description: "Diamond-plate texture: a tight grid of small offset diagonal dashed bumps",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.15), &[0.08, -0.07]), pl(135.0, (0.075, 0.0), (0.0, 0.15), &[0.08, -0.07])],
        },
        HatchPattern {
            name: "ROOFING",
            description: "Asphalt shingle roofing: coarse horizontal coursing with a granular texture overlay",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.4), &[]), pl(10.0, (0.0, 0.0), (0.1, 0.08), &[0.02, -0.1])],
        },
        HatchPattern {
            name: "COBBLE",
            description: "Cobblestone paving: a coarse stone-joint grid with a diagonal rounded-stone accent",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.35), &[0.2, -0.15]),
                pl(90.0, (0.0, 0.0), (0.0, 0.35), &[0.2, -0.15]),
                pl(45.0, (0.175, 0.175), (0.0, 0.495), &[0.1, -0.4]),
            ],
        },
        HatchPattern {
            name: "THATCH",
            description: "Thatched roofing: dense layered near-horizontal dashes, staggered row to row",
            lines: vec![pl(10.0, (0.0, 0.0), (0.0, 0.08), &[0.5, -0.05]), pl(10.0, (0.0, 0.04), (0.0, 0.08), &[0.35, -0.05])],
        },
        HatchPattern {
            name: "CARPET",
            description: "Carpet pile texture: a fine, dense crosshatch of short dashes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.05, 0.045), &[0.02, -0.03]), pl(90.0, (0.0, 0.0), (0.05, 0.045), &[0.02, -0.03])],
        },
        HatchPattern {
            name: "WICKER",
            description: "Woven wicker / rattan: diagonal over-under weave of dashed line families",
            lines: vec![pl(30.0, (0.0, 0.0), (0.0, 0.2), &[0.3, -0.1]), pl(150.0, (0.0, 0.0), (0.0, 0.2), &[0.3, -0.1])],
        },
        HatchPattern {
            name: "BAMBOO",
            description: "Bamboo slats: continuous vertical slats with periodic staggered node bands",
            lines: vec![
                pl(90.0, (0.0, 0.0), (0.0, 0.25), &[]),
                pl(0.0, (0.0, 0.0), (0.0, 0.6), &[0.05, -0.2]),
                pl(0.0, (0.0, 0.3), (0.0, 0.6), &[0.05, -0.2]),
            ],
        },
        HatchPattern {
            name: "ANGLE",
            description: "Angle steel section: horizontal flanges with periodic vertical web ticks",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]), pl(90.0, (0.0, 0.0), (0.45, 0.3), &[0.3, -0.15])],
        },
        HatchPattern {
            name: "BOX",
            description: "Box steel tube section: tight square grid with a diagonal corner accent",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.2), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.2), &[]),
                pl(45.0, (0.0, 0.0), (0.0, 0.4), &[0.08, -0.32]),
            ],
        },
        HatchPattern {
            name: "BRASS",
            description: "Brass material: a continuous diagonal line paired with a dashed one",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.3), &[]), pl(45.0, (0.15, 0.0), (0.0, 0.3), &[0.2, -0.1])],
        },
        HatchPattern {
            name: "STEEL",
            description: "Structural steel: tight double diagonal hatching",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.18), &[]), pl(45.0, (0.0, 0.09), (0.0, 0.18), &[])],
        },
        HatchPattern {
            name: "PLAST",
            description: "Plastic material: three fine, evenly stepped horizontal lines per band",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.22), &[]), pl(0.0, (0.0, 0.055), (0.0, 0.22), &[]), pl(0.0, (0.0, 0.11), (0.0, 0.22), &[])],
        },
        HatchPattern {
            name: "HEX",
            description: "Hexagon tiling: three dashed line families 60 degrees apart forming hex outlines",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.3), &[0.2, -0.1]),
                pl(60.0, (0.0, 0.0), (0.0, 0.3), &[0.2, -0.1]),
                pl(120.0, (0.0, 0.0), (0.0, 0.3), &[0.2, -0.1]),
            ],
        },
        HatchPattern {
            name: "HOUND",
            description: "Houndstooth check: a dashed horizontal/vertical grid with a diagonal broken accent",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.25), &[0.15, -0.1]),
                pl(90.0, (0.0, 0.0), (0.0, 0.25), &[0.15, -0.1]),
                pl(45.0, (0.125, 0.125), (0.0, 0.3536), &[0.1, -0.25]),
            ],
        },
        HatchPattern {
            name: "SWAMP",
            description: "Swamp / marsh ground: scattered reed-tuft ticks over widely spaced ground lines",
            lines: vec![pl(0.0, (0.0, 0.0), (0.6, 0.5), &[0.08, -0.52]), pl(90.0, (0.0, 0.0), (0.6, 0.5), &[0.15, -0.45])],
        },
        HatchPattern {
            name: "GRATE",
            description: "Floor grating: tight horizontal bars crossed by widely spaced vertical members",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.05), &[]), pl(90.0, (0.0, 0.0), (0.0, 0.4), &[])],
        },
        HatchPattern {
            name: "ESCHER",
            description: "Escher-style interlocking weave: three dashed line families at 60-degree steps",
            lines: vec![
                pl(60.0, (0.0, 0.0), (0.0, 0.35), &[0.3, -0.1]),
                pl(180.0, (0.0, 0.0), (0.0, 0.35), &[0.3, -0.1]),
                pl(300.0, (0.0, 0.0), (0.0, 0.35), &[0.3, -0.1]),
            ],
        },
        HatchPattern {
            name: "DOLMIT",
            description: "Dolomite / rock layering: horizontal bedding lines with angled jog ticks",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]), pl(30.0, (0.0, 0.0), (0.0, 0.6), &[0.15, -0.45])],
        },
        HatchPattern {
            name: "MUDST",
            description: "Mud and sand: a long dash followed by a trailing pair of dots",
            lines: vec![pl(0.0, (0.0, 0.0), (0.5, 0.3), &[0.3, -0.2, 0.0, -0.2, 0.0, -0.2])],
        },
        HatchPattern {
            name: "TRANS",
            description: "Heat transfer material: alternating solid and dashed horizontal courses",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]), pl(0.0, (0.0, 0.15), (0.0, 0.3), &[0.15, -0.15])],
        },
        HatchPattern {
            name: "FLEX",
            description: "Flexible material: dashed horizontal courses with a diagonal zigzag accent",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[0.3, -0.3]), pl(45.0, (0.3, 0.0), (0.2, 0.2), &[0.08, -0.28, 0.08, -0.42])],
        },
        HatchPattern {
            name: "BRSTONE",
            description: "Brick and stone combined: running-bond brick coursing with a diagonal stone accent",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.6), &[0.3, -0.3]),
                pl(90.0, (0.3, 0.0), (0.0, 0.6), &[-0.3, 0.3]),
                pl(45.0, (0.0, 0.0), (0.0, 0.85), &[0.1, -0.75]),
            ],
        },
        HatchPattern {
            name: "NEWBRICK",
            description: "Alternate brick bond: finer coursing with a Flemish-style double stagger",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.2), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.4), &[0.2, -0.2]),
                pl(90.0, (0.4, 0.2), (0.0, 0.4), &[0.2, -0.2]),
                pl(90.0, (0.2, 0.0), (0.0, 0.4), &[-0.2, 0.2]),
            ],
        },
        HatchPattern {
            name: "AR-HBONE",
            description: "Herringbone brick paving at 45 degrees: coarse brick-scale chevrons",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.4), &[0.6, -0.1]), pl(135.0, (0.2, 0.0), (0.0, 0.4), &[0.6, -0.1])],
        },
        HatchPattern {
            name: "AR-PARQ1",
            description: "Parquet flooring: a square block grid with a diagonal grain accent per block",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.5), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.5), &[]),
                pl(45.0, (0.0, 0.0), (0.0, 0.3536), &[0.1, -0.25]),
            ],
        },
        // --- 2026-12-19 growth session (79 -> 92): 13 more originally-authored line families,
        // each a fresh angle/origin/delta/dash tuple inspired only by a generic material or
        // building-product category by name (never transcribed from any Autodesk .pat file or
        // GPL/LGPL project).
        HatchPattern {
            name: "LATTICE",
            description: "Lattice / trellis screen: dashed 45/135 degree crosshatch forming an open diamond weave",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.4), &[0.5, -0.1]), pl(135.0, (0.0, 0.0), (0.0, 0.4), &[0.5, -0.1])],
        },
        HatchPattern {
            name: "CHAINLINK",
            description: "Chain-link fencing: two continuous diagonal wire families forming a tight diamond mesh",
            lines: vec![pl(60.0, (0.0, 0.0), (0.0, 0.15), &[]), pl(120.0, (0.0, 0.0), (0.0, 0.15), &[])],
        },
        HatchPattern {
            name: "PAVERS",
            description: "Interlocking concrete paving blocks: a coarse joint grid staggered half a block course to course",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.5), &[0.4, -0.1]),
                pl(90.0, (0.0, 0.0), (0.0, 0.5), &[0.4, -0.1]),
                pl(90.0, (0.25, 0.0), (0.0, 0.5), &[-0.4, 0.1]),
            ],
        },
        HatchPattern {
            name: "SANDSTONE",
            description: "Sandstone: fine horizontal bedding lines with a sparse angled grain speckle",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.18), &[]), pl(15.0, (0.0, 0.0), (0.09, 0.14), &[0.0, -0.12])],
        },
        HatchPattern {
            name: "GNEISS",
            description: "Banded metamorphic rock: two shallow-angled dashed courses offset to suggest wavy mineral banding",
            lines: vec![pl(5.0, (0.0, 0.0), (0.0, 0.3), &[0.5, -0.2]), pl(175.0, (0.0, 0.15), (0.0, 0.3), &[0.35, -0.25])],
        },
        HatchPattern {
            name: "LIMESTONE",
            description: "Limestone: fine continuous horizontal coursing crossed by widely spaced fossil-like ticks",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.22), &[]), pl(90.0, (0.0, 0.0), (0.6, 0.22), &[0.05, -0.55])],
        },
        HatchPattern {
            name: "TRAVERTINE",
            description: "Travertine: horizontal bands broken by a run of small irregular pore dashes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.28), &[0.35, -0.1, 0.0, -0.08, 0.0, -0.07])],
        },
        HatchPattern {
            name: "COPPER",
            description: "Patinated copper sheeting: a continuous diagonal seam line paired with a dotted texture line",
            lines: vec![pl(30.0, (0.0, 0.0), (0.0, 0.5), &[]), pl(30.0, (0.25, 0.0), (0.08, 0.5), &[0.0, -0.1])],
        },
        HatchPattern {
            name: "OAKGRAIN",
            description: "Oak wood grain: two offset horizontal courses of long, irregular-length grain dashes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.15), &[0.8, -0.05, 0.3, -0.05]), pl(0.0, (0.0, 0.075), (0.0, 0.15), &[0.5, -0.05, 0.6, -0.05])],
        },
        HatchPattern {
            name: "BURLAP",
            description: "Woven burlap fabric: a coarse dashed over-under weave crossing at right angles",
            lines: vec![pl(0.0, (0.0, 0.0), (0.2, 0.18), &[0.1, -0.1]), pl(90.0, (0.1, 0.09), (0.2, 0.18), &[0.1, -0.1])],
        },
        HatchPattern {
            name: "CORRUGATED",
            description: "Corrugated metal sheeting: a continuous ridge line paired with a shorter-dashed valley line",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.1), &[]), pl(0.0, (0.0, 0.05), (0.0, 0.1), &[0.06, -0.04])],
        },
        HatchPattern {
            name: "PEGBOARD",
            description: "Perforated pegboard: a plain, non-staggered square grid of round holes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.35), &[0.0, -0.35])],
        },
        HatchPattern {
            name: "GABION",
            description: "Gabion wire-mesh stone basket: a diagonal wire grid with scattered coarse stone-fill dots",
            lines: vec![
                pl(45.0, (0.0, 0.0), (0.0, 0.25), &[]),
                pl(135.0, (0.0, 0.0), (0.0, 0.25), &[]),
                pl(0.0, (0.0, 0.0), (0.5, 0.5), &[0.0, -0.45]),
            ],
        },
        // --- 2026-12-21 growth session (92 -> 107): 15 more originally-authored line families,
        // each a fresh angle/origin/delta/dash tuple inspired only by a generic material or
        // building-product category by name (never transcribed from any Autodesk .pat file or
        // GPL/LGPL project).
        HatchPattern {
            name: "RIVET",
            description: "Riveted plate: a coarse rectangular grid with a round rivet dot at every intersection",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.5), &[]), pl(90.0, (0.0, 0.0), (0.0, 0.5), &[]), pl(0.0, (0.0, 0.0), (0.5, 0.5), &[0.0, -0.5])],
        },
        HatchPattern {
            name: "TILE3",
            description: "Three-way tile grout: a square tile grid with a shallow diagonal glaze-sheen accent",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.6), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.6), &[]),
                pl(20.0, (0.0, 0.0), (0.0, 0.6), &[0.15, -0.45]),
            ],
        },
        HatchPattern {
            name: "ASPHALT",
            description: "Rolled asphalt paving: dense fine speckle at two shallow crossing angles",
            lines: vec![
                pl(12.0, (0.0, 0.0), (0.08, 0.06), &[0.0, -0.07, 0.0, -0.05]),
                pl(100.0, (0.0, 0.0), (0.07, 0.065), &[0.0, -0.06, 0.0, -0.06]),
            ],
        },
        HatchPattern {
            name: "FENCE",
            description: "Rail fence: evenly spaced horizontal rails crossed by widely spaced vertical posts",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.15), &[0.5, -0.5]), pl(90.0, (0.0, 0.0), (0.0, 1.0), &[])],
        },
        HatchPattern {
            name: "QUILT",
            description: "Quilted padding: a diamond grid of dashed stitch lines with a centred tuft dot per cell",
            lines: vec![
                pl(45.0, (0.0, 0.0), (0.0, 0.3), &[0.2, -0.05]),
                pl(135.0, (0.0, 0.0), (0.0, 0.3), &[0.2, -0.05]),
                pl(0.0, (0.0, 0.15), (0.4243, 0.4243), &[0.0, -0.4243]),
            ],
        },
        HatchPattern {
            name: "NETTING",
            description: "Knotted netting: two diagonal cord families crossing at a wide angle with a knot tick",
            lines: vec![
                pl(70.0, (0.0, 0.0), (0.0, 0.25), &[]),
                pl(110.0, (0.0, 0.0), (0.0, 0.25), &[]),
                pl(0.0, (0.0, 0.0), (0.25, 0.25), &[0.03, -0.22]),
            ],
        },
        HatchPattern {
            name: "SHEETMETAL",
            description: "Brushed sheet metal: dense fine parallel brushing lines with a sparse cross-grain fleck",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.03), &[]), pl(90.0, (0.0, 0.0), (0.6, 0.5), &[0.02, -0.58])],
        },
        HatchPattern {
            name: "PARQUET2",
            description: "Herringbone parquet block: short staggered 45/135 degree planks forming repeating chevrons",
            lines: vec![
                pl(45.0, (0.0, 0.0), (0.0, 0.25), &[0.4, -0.1]),
                pl(135.0, (0.2, 0.0), (0.0, 0.25), &[0.4, -0.1]),
                pl(135.0, (-0.2, 0.0), (0.0, 0.25), &[0.4, -0.1]),
            ],
        },
        HatchPattern {
            name: "MARBLEVEIN",
            description: "Veined marble: long wandering diagonal veins of varying dash length over a plain field",
            lines: vec![pl(25.0, (0.0, 0.0), (0.0, 0.5), &[0.9, -0.3, 0.3, -0.5]), pl(155.0, (0.0, 0.0), (0.0, 0.8), &[0.6, -0.4])],
        },
        HatchPattern {
            name: "STUCCO",
            description: "Textured stucco: a scattered coarse speckle at three irregular angles",
            lines: vec![
                pl(5.0, (0.0, 0.0), (0.18, 0.15), &[0.0, -0.16, 0.0, -0.1]),
                pl(85.0, (0.0, 0.0), (0.16, 0.17), &[0.0, -0.15, 0.0, -0.11]),
                pl(150.0, (0.0, 0.0), (0.2, 0.14), &[0.0, -0.17, 0.0, -0.09]),
            ],
        },
        HatchPattern {
            name: "RATTAN",
            description: "Woven rattan cane: tight diagonal over-under weave at a steep crossing angle",
            lines: vec![pl(20.0, (0.0, 0.0), (0.0, 0.1), &[0.15, -0.03]), pl(160.0, (0.0, 0.0), (0.0, 0.1), &[0.15, -0.03])],
        },
        HatchPattern {
            name: "FELT",
            description: "Pressed felt fabric: very fine, randomly staggered short dashes at two near-vertical angles",
            lines: vec![pl(80.0, (0.0, 0.0), (0.04, 0.035), &[0.03, -0.02]), pl(100.0, (0.02, 0.0), (0.045, 0.03), &[0.025, -0.025])],
        },
        HatchPattern {
            name: "CERAMIC",
            description: "Glazed ceramic tile: a plain square grid with a bright diagonal glaze streak per tile",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.45), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.45), &[]),
                pl(135.0, (0.0, 0.0), (0.0, 0.6364), &[0.15, -0.4864]),
            ],
        },
        HatchPattern {
            name: "WAINSCOT",
            description: "Wainscot panelling: tall vertical panel divisions with a recessed horizontal rail band",
            lines: vec![pl(90.0, (0.0, 0.0), (0.0, 0.4), &[]), pl(0.0, (0.0, 0.0), (0.0, 1.2), &[0.4, -0.4, 0.1, -0.3])],
        },
        HatchPattern {
            name: "TRACKS",
            description: "Rail tracks: two parallel continuous rails joined by evenly spaced dashed sleepers",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]), pl(0.0, (0.0, 0.3), (0.0, 0.3), &[]), pl(90.0, (0.0, 0.0), (0.4, 0.3), &[0.3, -0.1])],
        },
        HatchPattern {
            name: "GINGHAM",
            description: "Gingham check weave: evenly spaced dashed horizontal and vertical cords crossing at right angles",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[0.2, -0.1]), pl(90.0, (0.0, 0.0), (0.0, 0.3), &[0.2, -0.1])],
        },
        HatchPattern {
            name: "DENIM",
            description: "Twill denim weave: a tight shallow diagonal ridge line paired with an offset shorter counter-ridge",
            lines: vec![pl(63.0, (0.0, 0.0), (0.0, 0.08), &[0.12, -0.04]), pl(63.0, (0.04, 0.0), (0.0, 0.08), &[0.06, -0.1])],
        },
        HatchPattern {
            name: "TARTAN",
            description: "Tartan plaid: paired thin and thick horizontal and vertical bands forming overlapping blocks",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.6), &[]),
                pl(0.0, (0.0, 0.2), (0.0, 0.6), &[0.03, -0.57]),
                pl(90.0, (0.0, 0.0), (0.0, 0.6), &[]),
                pl(90.0, (0.2, 0.0), (0.0, 0.6), &[0.03, -0.57]),
            ],
        },
        HatchPattern {
            name: "VELVET",
            description: "Velvet pile: dense short near-vertical pile dashes at two slightly splayed angles",
            lines: vec![pl(88.0, (0.0, 0.0), (0.03, 0.025), &[0.015, -0.01]), pl(92.0, (0.015, 0.0), (0.03, 0.025), &[0.015, -0.012])],
        },
        HatchPattern {
            name: "CANVAS",
            description: "Canvas weave: coarse evenly dashed horizontal and vertical cords crossing at right angles",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.2), &[0.35, -0.05]), pl(90.0, (0.0, 0.0), (0.0, 0.2), &[0.35, -0.05])],
        },
        HatchPattern {
            name: "GRANITE",
            description: "Speckled granite: a scattered fine dashed speckle at three shallow crossing angles",
            lines: vec![
                pl(8.0, (0.0, 0.0), (0.12, 0.1), &[0.0, -0.11, 0.0, -0.07]),
                pl(97.0, (0.0, 0.0), (0.11, 0.12), &[0.0, -0.1, 0.0, -0.08]),
                pl(145.0, (0.0, 0.0), (0.13, 0.09), &[0.0, -0.12, 0.0, -0.06]),
            ],
        },
        HatchPattern {
            name: "BASALT",
            description: "Columnar basalt: steep near-vertical joint pairs crossed by a widely spaced dashed bed line",
            lines: vec![
                pl(80.0, (0.0, 0.0), (0.0, 0.35), &[]),
                pl(100.0, (0.0, 0.0), (0.0, 0.35), &[]),
                pl(0.0, (0.0, 0.0), (0.5, 0.7), &[0.1, -0.4]),
            ],
        },
        HatchPattern {
            name: "SLATE",
            description: "Coursed slate roofing: long horizontal course joints with staggered offset vertical tab ticks",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.45), &[]),
                pl(90.0, (0.0, 0.0), (0.6, 0.45), &[0.0, -0.45]),
                pl(90.0, (0.3, 0.225), (0.6, 0.45), &[0.0, -0.45]),
            ],
        },
        HatchPattern {
            name: "SETTS",
            description: "Granite paving setts: a small staggered rectangular grid of stretcher-bonded blocks",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.18), &[]), pl(90.0, (0.0, 0.0), (0.3, 0.18), &[]), pl(90.0, (0.15, 0.09), (0.3, 0.18), &[])],
        },
        HatchPattern {
            name: "RIPRAP",
            description: "Rock armor riprap: coarse irregular dashed speckle at three wide crossing angles",
            lines: vec![
                pl(15.0, (0.0, 0.0), (0.3, 0.25), &[0.0, -0.28, 0.0, -0.15]),
                pl(95.0, (0.0, 0.0), (0.28, 0.3), &[0.0, -0.26, 0.0, -0.17]),
                pl(160.0, (0.0, 0.0), (0.32, 0.22), &[0.0, -0.29, 0.0, -0.14]),
            ],
        },
        HatchPattern {
            name: "MULCH",
            description: "Ground cover mulch: a fine scattered dashed speckle at two shallow crossing angles",
            lines: vec![
                pl(32.0, (0.0, 0.0), (0.06, 0.05), &[0.0, -0.055, 0.0, -0.035]),
                pl(118.0, (0.0, 0.0), (0.055, 0.06), &[0.0, -0.05, 0.0, -0.04]),
            ],
        },
        HatchPattern {
            name: "RIVERROCK",
            description: "Rounded river rock: a sparse pebble speckle at two shallow crossing angles with longer gaps",
            lines: vec![pl(5.0, (0.0, 0.0), (0.22, 0.18), &[0.0, -0.2, 0.0, -0.12]), pl(95.0, (0.0, 0.0), (0.2, 0.2), &[0.0, -0.18, 0.0, -0.14])],
        },
        HatchPattern {
            name: "PLYWOOD",
            description: "Plywood laminate: fine continuous ply lines crossed by a subtle angled surface grain streak",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.1), &[]), pl(3.0, (0.0, 0.0), (0.0, 0.1), &[0.6, -0.2])],
        },
        HatchPattern {
            name: "TEAKGRAIN",
            description: "Teak wood grain: long wandering near-horizontal grain lines of varying dash length",
            lines: vec![pl(2.0, (0.0, 0.0), (0.0, 0.22), &[0.7, -0.2, 0.25, -0.15]), pl(178.0, (0.0, 0.0), (0.0, 0.3), &[0.5, -0.3])],
        },
        HatchPattern {
            name: "DIAMONDPLATE",
            description: "Diamond tread plate: a coarse square grid with a raised diagonal stud tick per cell",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.4), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.4), &[]),
                pl(45.0, (0.0, 0.0), (0.2828, 0.2828), &[0.1, -0.4]),
            ],
        },
        HatchPattern {
            name: "CHAINMAIL",
            description: "Woven chainmail: two steep diagonal ring families crossed by a dashed horizontal link tick",
            lines: vec![
                pl(60.0, (0.0, 0.0), (0.0, 0.15), &[0.2, -0.05]),
                pl(120.0, (0.0, 0.0), (0.0, 0.15), &[0.2, -0.05]),
                pl(0.0, (0.0, 0.075), (0.26, 0.15), &[0.05, -0.21]),
            ],
        },
        HatchPattern {
            name: "SEERSUCKER",
            description: "Seersucker puckered weave: narrow dashed vertical stripes alternating a tight and a loose rhythm",
            lines: vec![pl(90.0, (0.0, 0.0), (0.0, 0.08), &[0.06, -0.02]), pl(90.0, (0.04, 0.0), (0.0, 0.08), &[0.03, -0.05])],
        },
        HatchPattern {
            name: "JACQUARD",
            description: "Jacquard brocade weave: two dashed diagonal families crossing to form a diamond figure",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.2), &[0.15, -0.05]), pl(135.0, (0.0, 0.0), (0.0, 0.2), &[0.15, -0.05])],
        },
        HatchPattern {
            name: "MOHAIR",
            description: "Mohair pile fabric: dense short dashes at two slightly splayed near-vertical angles",
            lines: vec![pl(80.0, (0.0, 0.0), (0.025, 0.02), &[0.012, -0.009]), pl(100.0, (0.012, 0.0), (0.025, 0.02), &[0.012, -0.011])],
        },
        HatchPattern {
            name: "QUARTZITE",
            description: "Fractured quartzite: a fine scattered dashed speckle at three shallow crossing angles",
            lines: vec![
                pl(20.0, (0.0, 0.0), (0.09, 0.08), &[0.0, -0.085, 0.0, -0.05]),
                pl(100.0, (0.0, 0.0), (0.085, 0.09), &[0.0, -0.08, 0.0, -0.055]),
                pl(160.0, (0.0, 0.0), (0.1, 0.07), &[0.0, -0.09, 0.0, -0.045]),
            ],
        },
        HatchPattern {
            name: "SCHIST",
            description: "Foliated schist: long irregular-length foliation dashes crossed by a widely spaced fracture line",
            lines: vec![pl(10.0, (0.0, 0.0), (0.0, 0.12), &[0.6, -0.1, 0.2, -0.08]), pl(100.0, (0.0, 0.0), (0.5, 0.4), &[0.08, -0.3])],
        },
        HatchPattern {
            name: "GABBRO",
            description: "Speckled gabbro: a coarse scattered dashed speckle at three wide crossing angles",
            lines: vec![
                pl(25.0, (0.0, 0.0), (0.16, 0.14), &[0.0, -0.15, 0.0, -0.1]),
                pl(95.0, (0.0, 0.0), (0.15, 0.16), &[0.0, -0.14, 0.0, -0.11]),
                pl(150.0, (0.0, 0.0), (0.17, 0.13), &[0.0, -0.16, 0.0, -0.09]),
            ],
        },
        HatchPattern {
            name: "DOLOSTONE",
            description: "Coursed dolostone: continuous horizontal bed lines with staggered dashed vertical joints",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]),
                pl(90.0, (0.0, 0.0), (0.5, 0.3), &[0.2, -0.1]),
                pl(90.0, (0.25, 0.15), (0.5, 0.3), &[0.2, -0.1]),
            ],
        },
        HatchPattern {
            name: "PAVEBRICK",
            description: "Herringbone brick paving: two dashed diagonal families crossing to outline interlocking pavers",
            lines: vec![pl(45.0, (0.0, 0.0), (0.0, 0.25), &[0.5, -0.08]), pl(135.0, (0.0, 0.0), (0.0, 0.25), &[0.5, -0.08])],
        },
        HatchPattern {
            name: "COBBLEWALK",
            description: "Rounded walkway cobbles: a staggered square grid of continuous lines outlining rounded units",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.22), &[]), pl(90.0, (0.0, 0.0), (0.22, 0.22), &[]), pl(90.0, (0.11, 0.11), (0.22, 0.22), &[])],
        },
        HatchPattern {
            name: "DECKBOARD",
            description: "Timber deck boards: continuous board-edge lines crossed by dashed end-joint ticks staggered per row",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.5), &[]),
                pl(90.0, (0.0, 0.0), (1.2, 0.5), &[0.02, -1.18]),
                pl(90.0, (0.6, 0.5), (1.2, 0.5), &[0.02, -1.18]),
            ],
        },
        HatchPattern {
            name: "ASHGRAIN",
            description: "Ash wood grain: tight continuous grain lines paired with an offset course of long grain dashes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.09), &[]), pl(0.0, (0.0, 0.045), (0.0, 0.18), &[0.9, -0.3])],
        },
        HatchPattern {
            name: "BIRCHGRAIN",
            description: "Birch wood grain: a fine straight continuous grain line paired with a longer dashed counter-grain",
            lines: vec![pl(1.0, (0.0, 0.0), (0.0, 0.06), &[]), pl(179.0, (0.03, 0.0), (0.0, 0.12), &[0.5, -0.2])],
        },
        HatchPattern {
            name: "PARQUET3",
            description: "Parquet block flooring: dashed board-length strokes alternating between two perpendicular block courses",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[0.6, -0.05]), pl(90.0, (0.3, 0.0), (0.3, 0.3), &[0.6, -0.05])],
        },
        HatchPattern {
            name: "GALVANIZED",
            description: "Galvanized zinc sheeting: two short-dashed diagonal families alternating to trace a zigzag corrugation",
            lines: vec![pl(60.0, (0.0, 0.0), (0.0, 0.12), &[0.1, -0.02]), pl(120.0, (0.05, 0.0), (0.0, 0.12), &[0.1, -0.02])],
        },
        HatchPattern {
            name: "EXPANDEDMESH",
            description: "Expanded metal mesh: two dashed diagonal families crossing to form elongated diamond slits",
            lines: vec![pl(30.0, (0.0, 0.0), (0.0, 0.25), &[0.3, -0.1]), pl(150.0, (0.0, 0.0), (0.0, 0.25), &[0.3, -0.1])],
        },
        HatchPattern {
            name: "LOUVER",
            description: "Louvered slats: tilted long dashed slat lines crossed by a widely spaced dashed bracket line",
            lines: vec![pl(5.0, (0.0, 0.0), (0.0, 0.18), &[0.85, -0.15]), pl(95.0, (0.0, 0.0), (1.0, 0.9), &[0.05, -0.95])],
        },
        HatchPattern {
            name: "WROUGHTIRON",
            description: "Wrought-iron scrollwork lattice: two dashed diagonal families crossed by a widely spaced dashed rail",
            lines: vec![
                pl(45.0, (0.0, 0.0), (0.0, 0.3), &[0.25, -0.05]),
                pl(135.0, (0.0, 0.0), (0.0, 0.3), &[0.25, -0.05]),
                pl(0.0, (0.0, 0.0), (0.0, 0.6), &[0.03, -0.57]),
            ],
        },
        HatchPattern {
            name: "PUMICE",
            description: "Vesicular pumice: a scattered dashed speckle of voids at three shallow crossing angles",
            lines: vec![
                pl(15.0, (0.0, 0.0), (0.1, 0.09), &[0.0, -0.09, 0.0, -0.06]),
                pl(95.0, (0.0, 0.0), (0.09, 0.1), &[0.0, -0.08, 0.0, -0.055]),
                pl(145.0, (0.0, 0.0), (0.11, 0.08), &[0.0, -0.1, 0.0, -0.05]),
            ],
        },
        HatchPattern {
            name: "SHALE",
            description: "Fissile shale: closely spaced continuous bedding laminations crossed by a widely spaced dashed joint",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.06), &[]), pl(90.0, (0.0, 0.0), (0.4, 0.3), &[0.15, -0.25])],
        },
        HatchPattern {
            name: "OBSIDIAN",
            description: "Conchoidal obsidian fracture: two dashed families of varying-length chips crossing at a shallow angle",
            lines: vec![pl(30.0, (0.0, 0.0), (0.0, 0.2), &[0.3, -0.1, 0.1, -0.05]), pl(100.0, (0.0, 0.0), (0.0, 0.22), &[0.25, -0.12])],
        },
        HatchPattern {
            name: "ANDESITE",
            description: "Porphyritic andesite: a fine continuous crosshatch matrix with sparse larger dashed crystal flecks",
            lines: vec![
                pl(45.0, (0.0, 0.0), (0.0, 0.1), &[]),
                pl(135.0, (0.0, 0.0), (0.0, 0.1), &[]),
                pl(0.0, (0.0, 0.0), (0.5, 0.4), &[0.04, -0.46]),
            ],
        },
        HatchPattern {
            name: "MAPLEGRAIN",
            description: "Maple wood grain: a tight continuous grain line paired with an offset course of long grain dashes",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.07), &[]), pl(0.0, (0.0, 0.035), (0.0, 0.14), &[0.8, -0.25])],
        },
        HatchPattern {
            name: "CEDARGRAIN",
            description: "Cedar wood grain: a widely spaced continuous grain line crossed by a knotty two-length dashed counter-grain",
            lines: vec![pl(3.0, (0.0, 0.0), (0.0, 0.1), &[]), pl(177.0, (0.05, 0.0), (0.0, 0.2), &[0.4, -0.15, 0.15, -0.1])],
        },
        HatchPattern {
            name: "WALNUTGRAIN",
            description: "Walnut wood grain: a dense dashed dark grain line crossed by a lighter continuous counter-grain",
            lines: vec![pl(4.0, (0.0, 0.0), (0.0, 0.05), &[0.3, -0.05]), pl(176.0, (0.02, 0.0), (0.0, 0.1), &[])],
        },
        HatchPattern {
            name: "TRUSSWORK",
            description: "Steel trusswork: continuous horizontal chord lines braced by continuous diagonal zigzag members",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.5), &[]), pl(60.0, (0.0, 0.0), (0.3, 0.5), &[]), pl(120.0, (0.0, 0.0), (0.3, 0.5), &[])],
        },
        HatchPattern {
            name: "PERFORATEDMETAL",
            description: "Perforated metal sheet: a staggered square grid of dashed ticks marking round punch-outs",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.15), &[0.05, -0.1]),
                pl(90.0, (0.0, 0.0), (0.15, 0.15), &[0.05, -0.1]),
                pl(90.0, (0.075, 0.075), (0.15, 0.15), &[0.05, -0.1]),
            ],
        },
        HatchPattern {
            name: "RIBBEDMETAL",
            description: "Ribbed metal sheet: closely spaced continuous ribs crossed by a widely spaced dashed seam line",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.12), &[]), pl(90.0, (0.0, 0.0), (1.0, 0.8), &[0.05, -0.95])],
        },
        HatchPattern {
            name: "OXFORDWEAVE",
            description: "Oxford-weave fabric: alternating horizontal and vertical dashed strips offset by a quarter period",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.3), &[0.3, -0.3]), pl(90.0, (0.15, 0.0), (0.0, 0.3), &[0.3, -0.3])],
        },
        HatchPattern {
            name: "CHEVRONWEAVE",
            description: "Chevron weave: two short-dashed diagonal families offset to trace a zigzag herringbone weave",
            lines: vec![pl(45.0, (0.0, 0.0), (0.1, 0.1), &[0.14, -0.02]), pl(135.0, (0.1, 0.0), (0.1, 0.1), &[0.14, -0.02])],
        },
        HatchPattern {
            name: "BOUCLE",
            description: "Boucle looped fabric: a dense scatter of short two-length dashes at two near-perpendicular angles",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.05, 0.045), &[0.02, -0.03, 0.01, -0.02]),
                pl(90.0, (0.0, 0.0), (0.045, 0.05), &[0.02, -0.025, 0.01, -0.022]),
            ],
        },
        HatchPattern {
            name: "CHENILLE",
            description: "Chenille pile fabric: dense short dashes at two slightly splayed near-vertical angles",
            lines: vec![pl(85.0, (0.0, 0.0), (0.02, 0.018), &[0.01, -0.006]), pl(95.0, (0.01, 0.0), (0.02, 0.018), &[0.01, -0.007])],
        },
        HatchPattern {
            name: "CRAZYPAVING",
            description: "Crazy paving: a coarse continuous square grid broken by a diagonal dashed line marking irregular joints",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.35), &[]),
                pl(90.0, (0.0, 0.0), (0.35, 0.35), &[]),
                pl(45.0, (0.0, 0.0), (0.495, 0.495), &[0.1, -0.4]),
            ],
        },
        HatchPattern {
            name: "CLINKERBRICK",
            description: "Clinker brick coursing: continuous bed lines with staggered dashed vertical joints, closer-coursed than ordinary brick",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.2), &[]),
                pl(90.0, (0.0, 0.0), (0.4, 0.2), &[0.15, -0.25]),
                pl(90.0, (0.2, 0.1), (0.4, 0.2), &[0.15, -0.25]),
            ],
        },
        HatchPattern {
            name: "SISALWEAVE",
            description: "Sisal fiber matting: two coarse dashed diagonal families crossing at a wide angle",
            lines: vec![pl(20.0, (0.0, 0.0), (0.0, 0.3), &[0.4, -0.15]), pl(160.0, (0.0, 0.0), (0.0, 0.3), &[0.4, -0.15])],
        },
        HatchPattern {
            name: "CORAL",
            description: "Porous coral reef: a scatter of short dashed arcs at three crossing angles",
            lines: vec![
                pl(10.0, (0.0, 0.0), (0.08, 0.07), &[0.02, -0.03, 0.01, -0.02]),
                pl(70.0, (0.04, 0.0), (0.07, 0.08), &[0.02, -0.025, 0.01, -0.02]),
                pl(130.0, (0.0, 0.04), (0.08, 0.07), &[0.015, -0.03]),
            ],
        },
        HatchPattern {
            name: "LICHEN",
            description: "Lichen patches on stone: sparse small dashed speckles at two near-perpendicular angles",
            lines: vec![pl(25.0, (0.0, 0.0), (0.15, 0.13), &[0.0, -0.1, 0.0, -0.08]), pl(85.0, (0.07, 0.0), (0.13, 0.15), &[0.0, -0.09, 0.0, -0.07])],
        },
        HatchPattern {
            name: "BARKGRAIN",
            description: "Tree bark: closely spaced continuous vertical furrows crossed by a widely spaced dashed fissure",
            lines: vec![pl(90.0, (0.0, 0.0), (0.0, 0.08), &[0.5, -0.06, 0.1, -0.04]), pl(0.0, (0.0, 0.5), (0.4, 0.6), &[0.08, -0.52])],
        },
        HatchPattern {
            name: "PINEGRAIN",
            description: "Pine wood grain: a tight continuous grain line paired with a widely spaced dashed resin streak",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.06), &[]), pl(0.0, (0.0, 0.03), (0.0, 0.3), &[0.6, -0.2])],
        },
        HatchPattern {
            name: "MAHOGANYGRAIN",
            description: "Mahogany wood grain: a dense dashed dark grain line crossed by a lighter continuous counter-grain",
            lines: vec![pl(2.0, (0.0, 0.0), (0.0, 0.045), &[0.35, -0.04]), pl(178.0, (0.015, 0.0), (0.0, 0.09), &[])],
        },
        HatchPattern {
            name: "ONYX",
            description: "Onyx veining: two long dashed diagonal bands crossing to suggest banded mineral veins",
            lines: vec![pl(20.0, (0.0, 0.0), (0.3, 0.15), &[0.4, -0.1, 0.1, -0.05]), pl(160.0, (0.0, 0.0), (0.3, 0.15), &[0.35, -0.12])],
        },
        HatchPattern {
            name: "JASPER",
            description: "Jasper banding: continuous parallel bands crossed by a widely spaced dashed inclusion line",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.1), &[]), pl(90.0, (0.0, 0.0), (0.5, 0.45), &[0.05, -0.4])],
        },
        HatchPattern {
            name: "SERPENTINE",
            description: "Serpentine mottling: two closely angled dashed diagonal families with irregular two-length dashes",
            lines: vec![
                pl(35.0, (0.0, 0.0), (0.0, 0.12), &[0.15, -0.05, 0.05, -0.03]),
                pl(55.0, (0.06, 0.0), (0.0, 0.14), &[0.12, -0.06, 0.04, -0.04]),
            ],
        },
        HatchPattern {
            name: "TUFF",
            description: "Volcanic tuff: a coarse scatter of short dashed fragments at three crossing angles",
            lines: vec![
                pl(5.0, (0.0, 0.0), (0.18, 0.16), &[0.04, -0.12, 0.02, -0.1]),
                pl(65.0, (0.09, 0.0), (0.16, 0.18), &[0.04, -0.11, 0.02, -0.09]),
                pl(125.0, (0.0, 0.09), (0.18, 0.16), &[0.03, -0.13]),
            ],
        },
        HatchPattern {
            name: "PAISLEY",
            description: "Paisley motif: two crossing dashed diagonal families with an irregular three-length dash rhythm",
            lines: vec![
                pl(40.0, (0.0, 0.0), (0.2, 0.18), &[0.12, -0.04, 0.03, -0.02, 0.06, -0.03]),
                pl(130.0, (0.1, 0.0), (0.18, 0.2), &[0.1, -0.05, 0.04, -0.03]),
            ],
        },
        HatchPattern {
            name: "BROCADE",
            description: "Brocade weave: a fine continuous warp line crossed by a thick dashed weft motif",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.05), &[]), pl(90.0, (0.0, 0.0), (0.3, 0.25), &[0.18, -0.07, 0.05, -0.05])],
        },
        HatchPattern {
            name: "LACEWEAVE",
            description: "Lace fabric: a delicate sparse dashed crosshatch suggesting fine openwork",
            lines: vec![pl(45.0, (0.0, 0.0), (0.12, 0.1), &[0.015, -0.085]), pl(135.0, (0.0, 0.0), (0.1, 0.12), &[0.015, -0.09])],
        },
        HatchPattern {
            name: "FLANNELWEAVE",
            description: "Flannel fabric: a soft widely spaced dashed horizontal / vertical crossing weave",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.22), &[0.5, -0.22]), pl(90.0, (0.0, 0.0), (0.22, 0.22), &[0.5, -0.22])],
        },
        HatchPattern {
            name: "KNURLEDMETAL",
            description: "Knurled metal: two tightly spaced continuous diagonal line families crossing to form a diamond knurl",
            lines: vec![pl(30.0, (0.0, 0.0), (0.0, 0.05), &[]), pl(150.0, (0.0, 0.0), (0.0, 0.05), &[])],
        },
        HatchPattern {
            name: "HAMMEREDMETAL",
            description: "Hammered metal: a scatter of short dashed dimples at two offset crossing angles",
            lines: vec![
                pl(15.0, (0.0, 0.0), (0.1, 0.09), &[0.03, -0.06, 0.015, -0.045]),
                pl(105.0, (0.05, 0.0), (0.09, 0.1), &[0.03, -0.055, 0.015, -0.05]),
            ],
        },
        HatchPattern {
            name: "WIREMESH",
            description: "Fine wire mesh screen: a tight continuous grid crossed by a widely spaced dashed diagonal seam",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.04), &[]),
                pl(90.0, (0.0, 0.0), (0.04, 0.04), &[]),
                pl(45.0, (0.02, 0.02), (0.5, 0.45), &[0.02, -0.48]),
            ],
        },
        HatchPattern {
            name: "SLUMPBLOCK",
            description: "Slump block masonry: continuous bed lines with coarse staggered dashed vertical joints",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]),
                pl(90.0, (0.0, 0.0), (0.6, 0.3), &[0.2, -0.4]),
                pl(90.0, (0.3, 0.15), (0.6, 0.3), &[0.2, -0.4]),
            ],
        },
        // --- growth session (174 -> 191): 17 more originally-authored line families, each a
        // fresh angle/origin/delta/dash tuple inspired only by a generic material or motif
        // category by name (never transcribed from any Autodesk .pat file or GPL/LGPL project).
        HatchPattern {
            name: "AGATE",
            description: "Banded agate stone: an irregular dashed banding line crossed by a widely spaced dashed vein",
            lines: vec![pl(10.0, (0.0, 0.0), (0.0, 0.09), &[0.5, -0.08, 0.15, -0.06]), pl(100.0, (0.0, 0.0), (0.4, 0.35), &[0.08, -0.42])],
        },
        HatchPattern {
            name: "TERRACOTTA",
            description: "Terracotta clay surface: continuous horizontal coursing with a sparse dashed diagonal fleck",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.2), &[]), pl(25.0, (0.0, 0.0), (0.15, 0.13), &[0.03, -0.17])],
        },
        HatchPattern {
            name: "FIELDSTONE",
            description: "Dry-stacked fieldstone wall: coarse irregular dashed speckle at three wide crossing angles",
            lines: vec![
                pl(8.0, (0.0, 0.0), (0.28, 0.24), &[0.1, -0.3, 0.0, -0.16]),
                pl(100.0, (0.0, 0.0), (0.25, 0.27), &[0.09, -0.28, 0.0, -0.18]),
                pl(165.0, (0.0, 0.0), (0.3, 0.22), &[0.1, -0.31]),
            ],
        },
        HatchPattern {
            name: "ASHLAR",
            description: "Coursed ashlar stone: continuous horizontal bed joints with staggered dashed vertical joints",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.5), &[]),
                pl(90.0, (0.0, 0.0), (0.7, 0.5), &[0.0, -0.5]),
                pl(90.0, (0.35, 0.25), (0.7, 0.5), &[0.0, -0.5]),
            ],
        },
        HatchPattern {
            name: "CINDERBLOCK",
            description: "Cinder block masonry coursing: tall block courses with staggered dashed joints",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.45), &[]),
                pl(90.0, (0.0, 0.0), (0.0, 0.9), &[0.45, -0.45]),
                pl(90.0, (0.45, 0.0), (0.0, 0.9), &[-0.45, 0.45]),
            ],
        },
        HatchPattern {
            name: "KEYSTONE",
            description: "Arch voussoir masonry: a horizontal spring-line joint with dashed radiating joints either side",
            lines: vec![
                pl(0.0, (0.0, 0.0), (0.0, 0.3), &[]),
                pl(30.0, (0.0, 0.0), (0.5, 0.4), &[0.08, -0.42]),
                pl(150.0, (0.0, 0.0), (0.5, 0.4), &[0.08, -0.42]),
            ],
        },
        HatchPattern {
            name: "CLAPBOARD",
            description: "Horizontal clapboard siding: continuous board lines with a thin dashed shadow line beneath each",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.35), &[]), pl(0.0, (0.0, 0.04), (0.0, 0.35), &[0.9, -0.1])],
        },
        HatchPattern {
            name: "SHIPLAP",
            description: "Shiplap board siding: continuous board lines with a dashed overlap groove line",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.4), &[]), pl(0.0, (0.0, 0.08), (0.0, 0.4), &[0.05, -0.35])],
        },
        HatchPattern {
            name: "BOARDBATTEN",
            description: "Board-and-batten siding: wide continuous boards separated by narrower dashed battens",
            lines: vec![pl(90.0, (0.0, 0.0), (0.0, 0.6), &[]), pl(90.0, (0.3, 0.0), (0.0, 0.6), &[0.1, -0.5])],
        },
        HatchPattern {
            name: "CORDUROY",
            description: "Corduroy ribbed fabric: tight continuous vertical ribs with a widely spaced dashed cross tick",
            lines: vec![pl(90.0, (0.0, 0.0), (0.0, 0.06), &[]), pl(0.0, (0.0, 0.0), (0.3, 0.3), &[0.015, -0.285])],
        },
        HatchPattern {
            name: "HOPSACK",
            description: "Hopsack basket weave: thick alternating horizontal and vertical dashed strips offset half a cell",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.45), &[0.35, -0.1]), pl(90.0, (0.225, 0.225), (0.0, 0.45), &[0.35, -0.1])],
        },
        HatchPattern {
            name: "GABARDINE",
            description: "Gabardine twill weave: a tight steep diagonal ridge line paired with an offset shorter counter-ridge",
            lines: vec![pl(70.0, (0.0, 0.0), (0.0, 0.05), &[0.08, -0.02]), pl(70.0, (0.025, 0.0), (0.0, 0.05), &[0.04, -0.06])],
        },
        HatchPattern {
            name: "DAMASKWEAVE",
            description: "Damask figured weave: two crossing dashed diagonal families with an irregular three-length rhythm",
            lines: vec![
                pl(50.0, (0.0, 0.0), (0.25, 0.22), &[0.1, -0.03, 0.04, -0.02, 0.07, -0.04]),
                pl(140.0, (0.12, 0.0), (0.22, 0.25), &[0.09, -0.04, 0.03, -0.03]),
            ],
        },
        HatchPattern {
            name: "CHROMEPLATE",
            description: "Polished chrome plating: sparse long continuous diagonal reflective streaks",
            lines: vec![pl(15.0, (0.0, 0.0), (0.0, 0.6), &[]), pl(15.0, (0.3, 0.0), (0.0, 0.6), &[0.4, -0.2])],
        },
        HatchPattern {
            name: "BRUSHEDALUMINUM",
            description: "Brushed aluminum: dense fine parallel brushing lines with an occasional longer scratch streak",
            lines: vec![pl(0.0, (0.0, 0.0), (0.0, 0.02), &[]), pl(0.0, (0.0, 0.01), (0.0, 0.08), &[0.9, -0.1])],
        },
        HatchPattern {
            name: "VERMICULITE",
            description: "Expanded vermiculite insulation: a fine scattered irregular speckle at two crossing angles",
            lines: vec![
                pl(18.0, (0.0, 0.0), (0.07, 0.06), &[0.0, -0.065, 0.0, -0.04]),
                pl(108.0, (0.0, 0.0), (0.065, 0.07), &[0.0, -0.06, 0.0, -0.045]),
            ],
        },
        HatchPattern {
            name: "PERLITE",
            description: "Expanded perlite aggregate: a fine scattered speckle at three shallow crossing angles",
            lines: vec![
                pl(22.0, (0.0, 0.0), (0.05, 0.045), &[0.0, -0.05, 0.0, -0.03]),
                pl(95.0, (0.0, 0.0), (0.045, 0.05), &[0.0, -0.045, 0.0, -0.035]),
                pl(150.0, (0.0, 0.0), (0.055, 0.04), &[0.0, -0.048]),
            ],
        },
    ]
}

pub fn pattern(name: &str) -> Option<HatchPattern> {
    standard_patterns().into_iter().find(|p| p.name.eq_ignore_ascii_case(name))
}

/// The library pattern `name` as drawn in `d`. In a metric drawing (`MEASUREMENT` 1) every
/// length is multiplied by 25.4, as CAD programs use ISO-scaled pattern definitions there (as
/// for linetypes, see [`standard_linetypes_for`]): a hatch at scale 1 measures in millimetres
/// what it measures in inches in an imperial drawing.
pub fn pattern_for(d: &Drawing, name: &str) -> Option<HatchPattern> {
    let p = pattern(name)?;
    Some(if d.header.i64("MEASUREMENT", 0) == 1 { scaled_pattern(p, 25.4) } else { p })
}

/// `p` with every length (origins, offsets, dashes) multiplied by `k`.
fn scaled_pattern(mut p: HatchPattern, k: f64) -> HatchPattern {
    for l in &mut p.lines {
        l.origin = (l.origin.0 * k, l.origin.1 * k);
        l.delta = (l.delta.0 * k, l.delta.1 * k);
        for d in &mut l.dashes {
            *d *= k;
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_drawings_draw_iso_scaled_patterns() {
        let imp = pattern_for(&Drawing::new_imperial(), "ANSI31").map(|p| p.lines[0].delta.1);
        let met = pattern_for(&Drawing::new_metric(), "ansi31").map(|p| p.lines[0].delta.1);
        assert_eq!(imp, Some(0.125));
        assert!(met.is_some_and(|m| (m - 0.125 * 25.4).abs() < 1e-12), "{met:?}");
        assert!(pattern_for(&Drawing::new_metric(), "NOPE").is_none());
    }

    /// The 13 new patterns from the 2026-12-19 growth session (gaps F13, 79 -> 92), the 15 from
    /// the next session (92 -> 107), the 16 from the session after that (107 -> 123), the 17
    /// from the session after that (123 -> 140), the 17 from the session after that (140 -> 157),
    /// the 17 from the session after that (157 -> 174), and the 17 from this session
    /// (174 -> 191): each is present exactly once, has at least one line family, every dash
    /// value is finite, and scaling for a metric drawing ([`pattern_for`]) never panics and
    /// keeps the family count unchanged — the never-crash + no-duplicate-name guarantee this
    /// task asked new entries to carry.
    #[test]
    fn new_patterns_are_well_formed_and_scale_without_panicking() {
        const NEW: [&str; 112] = [
            "LATTICE",
            "CHAINLINK",
            "PAVERS",
            "SANDSTONE",
            "GNEISS",
            "LIMESTONE",
            "TRAVERTINE",
            "COPPER",
            "OAKGRAIN",
            "BURLAP",
            "CORRUGATED",
            "PEGBOARD",
            "GABION",
            "RIVET",
            "TILE3",
            "ASPHALT",
            "FENCE",
            "QUILT",
            "NETTING",
            "SHEETMETAL",
            "PARQUET2",
            "MARBLEVEIN",
            "STUCCO",
            "RATTAN",
            "FELT",
            "CERAMIC",
            "WAINSCOT",
            "TRACKS",
            "GINGHAM",
            "DENIM",
            "TARTAN",
            "VELVET",
            "CANVAS",
            "GRANITE",
            "BASALT",
            "SLATE",
            "SETTS",
            "RIPRAP",
            "MULCH",
            "RIVERROCK",
            "PLYWOOD",
            "TEAKGRAIN",
            "DIAMONDPLATE",
            "CHAINMAIL",
            "SEERSUCKER",
            "JACQUARD",
            "MOHAIR",
            "QUARTZITE",
            "SCHIST",
            "GABBRO",
            "DOLOSTONE",
            "PAVEBRICK",
            "COBBLEWALK",
            "DECKBOARD",
            "ASHGRAIN",
            "BIRCHGRAIN",
            "PARQUET3",
            "GALVANIZED",
            "EXPANDEDMESH",
            "LOUVER",
            "WROUGHTIRON",
            "PUMICE",
            "SHALE",
            "OBSIDIAN",
            "ANDESITE",
            "MAPLEGRAIN",
            "CEDARGRAIN",
            "WALNUTGRAIN",
            "TRUSSWORK",
            "PERFORATEDMETAL",
            "RIBBEDMETAL",
            "OXFORDWEAVE",
            "CHEVRONWEAVE",
            "BOUCLE",
            "CHENILLE",
            "CRAZYPAVING",
            "CLINKERBRICK",
            "SISALWEAVE",
            "CORAL",
            "LICHEN",
            "BARKGRAIN",
            "PINEGRAIN",
            "MAHOGANYGRAIN",
            "ONYX",
            "JASPER",
            "SERPENTINE",
            "TUFF",
            "PAISLEY",
            "BROCADE",
            "LACEWEAVE",
            "FLANNELWEAVE",
            "KNURLEDMETAL",
            "HAMMEREDMETAL",
            "WIREMESH",
            "SLUMPBLOCK",
            "AGATE",
            "TERRACOTTA",
            "FIELDSTONE",
            "ASHLAR",
            "CINDERBLOCK",
            "KEYSTONE",
            "CLAPBOARD",
            "SHIPLAP",
            "BOARDBATTEN",
            "CORDUROY",
            "HOPSACK",
            "GABARDINE",
            "DAMASKWEAVE",
            "CHROMEPLATE",
            "BRUSHEDALUMINUM",
            "VERMICULITE",
            "PERLITE",
        ];
        let all = standard_patterns();
        for name in NEW {
            let matches = all.iter().filter(|p| p.name == name).count();
            assert_eq!(matches, 1, "{name}: must appear exactly once in the library");
            let p = pattern(name).unwrap_or_else(|| panic!("{name} missing from the library"));
            assert!(!p.lines.is_empty(), "{name}: at least one line family");
            for l in &p.lines {
                assert!(l.angle.is_finite() && l.origin.0.is_finite() && l.origin.1.is_finite());
                assert!(l.delta.0.is_finite() && l.delta.1.is_finite());
                assert!(l.dashes.iter().all(|d| d.is_finite()), "{name}: non-finite dash value");
            }
            let imp = pattern_for(&Drawing::new_imperial(), name).expect("imperial lookup");
            let met = pattern_for(&Drawing::new_metric(), name).expect("metric lookup");
            assert_eq!(imp.lines.len(), p.lines.len());
            assert_eq!(met.lines.len(), p.lines.len());
            // Every length scales by exactly 25.4 for a metric drawing, same contract as the
            // long-standing patterns (see metric_drawings_draw_iso_scaled_patterns above).
            for (i, l) in met.lines.iter().enumerate() {
                let src = &p.lines[i];
                assert!((l.delta.1 - src.delta.1 * 25.4).abs() < 1e-9, "{name} line {i}: delta.1 not scaled");
            }
        }
        // Not accidentally colliding with any name already in the library before this session.
        let mut names: Vec<&str> = all.iter().map(|p| p.name).collect();
        names.sort_unstable();
        let mut unique = names.clone();
        unique.dedup();
        assert_eq!(names.len(), unique.len(), "duplicate pattern name in the library");
    }
}
