//! UCS (User Coordinate System): Phase 3's first 3D-kernel command (`plan/execution-plan.md`'s
//! Phase 3 item 1). A named/current UCS held on each [`crate::DocState`] (`ucs` field), settable
//! with the `ucs` command.
//!
//! **Persistence (Sprint30's disclosed gap, closed here):** the named UCS table
//! ([`UcsState::named`]) round-trips through `cadcraft_doc::Drawing::ucss` and from there through
//! the real DXF `UCS` symbol table (`crates/io/src/dxf_write.rs`/`dxf_read.rs`, group codes 2/70/
//! 10,20,30/11,21,31/12,22,32/79/146 — Autodesk's own published DXF Reference, UCS group codes;
//! that table already existed and already round-tripped before this change, just unconnected to
//! this engine-side state). The *current* UCS has no table entry of its own in real AutoCAD —
//! it is kept in the HEADER section as `$UCSNAME`/`$UCSORG`/`$UCSXDIR`/`$UCSYDIR` (DXF Reference,
//! HEADER Section Group Codes), which is the convention [`from_drawing`]/[`sync_into_drawing`]
//! use. [`from_drawing`] is called once per opened/new drawing ([`crate::DocState::new`]);
//! [`sync_into_drawing`] is called on every save ([`crate::cmd::file::write_bytes`]) just before
//! handing the drawing to the DXF/DWG writer. DWG round-trips through the existing DXF↔DWG text
//! bridge (`crates/io/src/dxf_write.rs`'s `dwg_bridge`) since both the UCS table and the header
//! variables above are standard DXF, not a CADCraft invention — verified with a real DWG
//! save/reopen test, not assumed.
//!
//! Still deferred, disclosed: orthographic UCS views (DXF group 71/72/346, AutoCAD's
//! TOP/BOTTOM/FRONT/BACK/LEFT/RIGHT presets) and `$UCSBASE`/paper-space `$PUCS*` variables —
//! real AutoCAD features this slice doesn't touch; `BOX`'s own corner/size still stay in WCS
//! regardless of the current UCS (see `cmd::solid3d`'s own doc comment, unrelated to persistence).

use cadcraft_doc::{Drawing, HVal, Ucs as DocUcs};
use cadcraft_geom::{EPS, Vec3};
use serde::{Deserialize, Serialize};

/// One coordinate system: an origin plus orthonormal X/Y axes (Z is their cross product).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ucs {
    pub origin: Vec3,
    pub x_axis: Vec3,
    pub y_axis: Vec3,
}

impl Ucs {
    /// The World Coordinate System: origin at (0,0,0), X/Y/Z axes aligned to the WCS.
    pub const WORLD: Ucs = Ucs { origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };

    /// The Z axis, as the (already-normalized) cross product of X and Y.
    pub fn z_axis(&self) -> Vec3 {
        self.x_axis.cross(self.y_axis)
    }

    /// `x_axis`/`y_axis` are both finite, non-zero and perpendicular (within tolerance) — a
    /// valid right-handed frame. Checked before a UCS is ever stored; never trusted blindly.
    pub fn is_valid(&self) -> bool {
        self.origin.is_finite()
            && self.x_axis.is_finite()
            && self.y_axis.is_finite()
            && self.x_axis.len() > EPS
            && self.y_axis.len() > EPS
            && self.x_axis.normalized().dot(self.y_axis.normalized()).abs() < 1e-6
    }

    /// True when this UCS's X/Y/Z axes are each a signed unit vector along world X, Y or Z —
    /// i.e. the UCS is `Ucs::WORLD` itself or a 90°-rotation (and/or axis-flip) of it. For such
    /// a UCS, transforming a point from local UCS coordinates into WCS never introduces a tilt:
    /// an axis-aligned box in local coordinates maps to an axis-aligned box in WCS too, so
    /// `cmd::solid3d::run_box` can honour the UCS without needing a rotated entity kind. A
    /// general (non-axis-aligned) UCS fails this check and `run_box` refuses cleanly instead.
    pub fn is_axis_aligned(&self) -> bool {
        let is_unit_axis = |v: Vec3| -> bool {
            v.is_finite() && (v.len() - 1.0).abs() < 1e-6 && {
                let near_unit = |a: f64| (a.abs() - 1.0).abs() < 1e-6;
                let near_zero = |a: f64| a.abs() < 1e-6;
                (near_unit(v.x) && near_zero(v.y) && near_zero(v.z))
                    || (near_zero(v.x) && near_unit(v.y) && near_zero(v.z))
                    || (near_zero(v.x) && near_zero(v.y) && near_unit(v.z))
            }
        };
        self.is_valid() && is_unit_axis(self.x_axis) && is_unit_axis(self.y_axis) && is_unit_axis(self.z_axis())
    }

    /// A right-handed UCS from an origin and the desired X axis direction, keeping Z as close
    /// to world-up as the X axis allows (same convention AutoCAD's 3-point UCS option uses when
    /// only two independent directions are given). Returns `None` for a degenerate axis.
    pub fn from_origin_x(origin: Vec3, x_dir: Vec3) -> Option<Ucs> {
        let x = x_dir.normalized();
        if x.len() <= EPS {
            return None;
        }
        // Pick a reference "up" not parallel to x, then derive an orthonormal y.
        let up = if x.cross(Vec3::Z).len() > EPS { Vec3::Z } else { Vec3::new(0.0, 1.0, 0.0) };
        let z = x.cross(up).normalized();
        if z.len() <= EPS {
            return None;
        }
        let y = z.cross(x).normalized();
        let u = Ucs { origin, x_axis: x, y_axis: y };
        u.is_valid().then_some(u)
    }
}

impl Default for Ucs {
    fn default() -> Self {
        Ucs::WORLD
    }
}

/// A document's UCS state: the current frame plus any named, saved ones (UCSMAN-style).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UcsState {
    pub current: Ucs,
    pub named: std::collections::BTreeMap<String, Ucs>,
}

impl UcsState {
    /// Rebuild from a just-opened (or freshly created) [`Drawing`]: the current UCS from its
    /// `$UCSORG`/`$UCSXDIR`/`$UCSYDIR` header variables (real AutoCAD's own convention — DXF
    /// Reference, HEADER Section Group Codes), the named table from `Drawing::ucss` (the real
    /// `UCS` symbol table, DXF Reference's UCS group codes). Anything missing, malformed, NaN/
    /// Infinite, or not a valid right-handed frame falls back to World / is skipped — a corrupt
    /// or hand-edited file must never produce a degenerate UCS, only a safe default.
    pub fn from_drawing(d: &Drawing) -> UcsState {
        let current = match (d.header.point("UCSORG"), d.header.point("UCSXDIR"), d.header.point("UCSYDIR")) {
            (Some(origin), Some(x_axis), Some(y_axis)) => {
                let u = Ucs { origin, x_axis, y_axis };
                if u.is_valid() { u } else { Ucs::WORLD }
            }
            _ => Ucs::WORLD,
        };
        let mut named = std::collections::BTreeMap::new();
        for u in &d.ucss {
            let name = u.name.trim();
            if name.is_empty() {
                continue;
            }
            let v = Ucs { origin: u.origin, x_axis: u.x_axis, y_axis: u.y_axis };
            if v.is_valid() {
                named.insert(name.to_string(), v);
            }
        }
        UcsState { current, named }
    }

    /// Write this state into `d` the way [`from_drawing`](UcsState::from_drawing) reads it back:
    /// the current UCS as `$UCSNAME`/`$UCSORG`/`$UCSXDIR`/`$UCSYDIR` header variables, the named
    /// table as `Drawing::ucss` (the real DXF `UCS` symbol table). Called just before the drawing
    /// is handed to the DXF/DWG writer (`cmd::file::write_bytes`), never on the live document.
    pub fn sync_into_drawing(&self, d: &mut Drawing) {
        let name = self.named.iter().find(|(_, u)| **u == self.current).map(|(n, _)| n.clone()).unwrap_or_default();
        d.header.set("UCSNAME", HVal::Str(name));
        d.header.set("UCSORG", HVal::Point(self.current.origin));
        d.header.set("UCSXDIR", HVal::Point(self.current.x_axis));
        d.header.set("UCSYDIR", HVal::Point(self.current.y_axis));
        d.ucss = self.named.iter().map(|(name, u)| DocUcs { name: name.clone(), origin: u.origin, x_axis: u.x_axis, y_axis: u.y_axis }).collect();
    }
}

#[cfg(test)]
mod tests {
    use cadcraft_doc::Drawing;
    use cadcraft_geom::Vec3;

    use super::*;

    fn near(a: Vec3, b: Vec3, tol: f64) -> bool {
        (a.x - b.x).abs() <= tol && (a.y - b.y).abs() <= tol && (a.z - b.z).abs() <= tol
    }

    fn assert_ucs_near(a: &Ucs, b: &Ucs, tol: f64) {
        assert!(near(a.origin, b.origin, tol), "origin {:?} vs {:?}", a.origin, b.origin);
        assert!(near(a.x_axis, b.x_axis, tol), "x_axis {:?} vs {:?}", a.x_axis, b.x_axis);
        assert!(near(a.y_axis, b.y_axis, tol), "y_axis {:?} vs {:?}", a.y_axis, b.y_axis);
    }

    fn sample_state() -> UcsState {
        let current = Ucs::from_origin_x(Vec3::new(3.0, -4.0, 1.5), Vec3::new(0.0, 1.0, 0.0)).unwrap();
        let named = Ucs::from_origin_x(Vec3::new(10.0, 20.0, -5.0), Vec3::new(1.0, 1.0, 0.0)).unwrap();
        let mut state = UcsState { current: current.clone(), named: Default::default() };
        state.named.insert("Front".to_string(), named);
        // The current UCS is also one of the named ones: `$UCSNAME` should pick it up.
        state.named.insert("Current".to_string(), current);
        state
    }

    /// A real DXF save/reopen (`cadcraft_io::write_dxf`/`read_dxf`) keeps the current UCS and
    /// every named one exactly — not just "no error".
    #[test]
    fn dxf_roundtrip_keeps_current_and_named_ucs_exactly() {
        let state = sample_state();
        let mut d = Drawing::new_imperial();
        state.sync_into_drawing(&mut d);
        assert_eq!(d.header.str("UCSNAME", ""), "Current", "the current UCS matches a saved one by value");

        let text = cadcraft_io::write_dxf(&d);
        let back = cadcraft_io::read_dxf(text.as_bytes()).expect("read dxf");
        let restored = UcsState::from_drawing(&back);

        assert_eq!(restored.named.len(), state.named.len());
        for (name, u) in &state.named {
            let r = restored.named.get(name).unwrap_or_else(|| panic!("named UCS `{name}` did not survive"));
            assert_ucs_near(r, u, 1e-9);
        }
        assert_ucs_near(&restored.current, &state.current, 1e-9);
    }

    /// The same drawing through the real DWG bridge (`cadcraft_io::write`/`read` with a `.dwg`
    /// name): the UCS table and header variables are standard DXF, so they are expected to carry
    /// through unchanged — checked for real, not assumed.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn dwg_roundtrip_keeps_current_and_named_ucs() {
        let state = sample_state();
        let mut d = Drawing::new_imperial();
        state.sync_into_drawing(&mut d);

        let bytes = cadcraft_io::write(&d, "x.dwg").expect("write dwg");
        let back = cadcraft_io::read(&bytes, "x.dwg").expect("read dwg");
        let restored = UcsState::from_drawing(&back);

        assert_eq!(restored.named.len(), state.named.len(), "{:?}", restored.named.keys().collect::<Vec<_>>());
        for (name, u) in &state.named {
            let r = restored.named.get(name).unwrap_or_else(|| panic!("named UCS `{name}` did not survive the DWG bridge"));
            assert_ucs_near(r, u, 1e-6);
        }
        assert_ucs_near(&restored.current, &state.current, 1e-6);
    }

    /// A drawing nobody has ever set a UCS on (no `$UCSORG` etc, no `UCS` table entries) reads
    /// back as World with nothing named — today's pre-persistence default, unaffected.
    #[test]
    fn a_plain_drawing_reads_back_as_world_with_no_named_ucs() {
        let d = Drawing::new_imperial();
        let state = UcsState::from_drawing(&d);
        assert_eq!(state.current, Ucs::WORLD);
        assert!(state.named.is_empty());
    }

    /// Hostile header values (NaN/Infinity axes, a missing component) never panic and never
    /// produce a degenerate current UCS: `from_drawing` falls back to World.
    #[test]
    fn hostile_header_ucs_vars_never_panic_and_fall_back_to_world() {
        for (org, x, y) in [
            (Vec3::new(f64::NAN, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
            (Vec3::ZERO, Vec3::new(f64::INFINITY, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
            (Vec3::ZERO, Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0)),               // zero-length X axis
            (Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)), // X and Y parallel
            (Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(f64::NAN, f64::NAN, f64::NAN)),
        ] {
            let mut d = Drawing::new_imperial();
            d.header.set("UCSORG", HVal::Point(org));
            d.header.set("UCSXDIR", HVal::Point(x));
            d.header.set("UCSYDIR", HVal::Point(y));
            let state = UcsState::from_drawing(&d);
            assert_eq!(state.current, Ucs::WORLD, "hostile ({org:?}, {x:?}, {y:?}) must fall back to World");
        }
        // Only two of the three vars present (as a damaged or hand-edited file might have).
        let mut d = Drawing::new_imperial();
        d.header.set("UCSORG", HVal::Point(Vec3::new(1.0, 2.0, 3.0)));
        d.header.set("UCSXDIR", HVal::Point(Vec3::new(1.0, 0.0, 0.0)));
        assert_eq!(UcsState::from_drawing(&d).current, Ucs::WORLD);
    }

    /// A corrupt or hand-crafted `UCS` table entry (NaN/Infinity axes, a degenerate/parallel
    /// frame, an empty name) is skipped, never panics, never pollutes the named map.
    #[test]
    fn hostile_ucs_table_records_never_panic_and_are_skipped() {
        let mut d = Drawing::new_imperial();
        d.ucss = vec![
            DocUcs { name: "Good".into(), origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
            DocUcs { name: "NaN".into(), origin: Vec3::new(f64::NAN, 0.0, 0.0), x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
            DocUcs { name: "Infinite".into(), origin: Vec3::ZERO, x_axis: Vec3::new(f64::INFINITY, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
            DocUcs { name: "Degenerate".into(), origin: Vec3::ZERO, x_axis: Vec3::ZERO, y_axis: Vec3::new(0.0, 1.0, 0.0) },
            DocUcs { name: "Parallel".into(), origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(1.0, 0.0, 0.0) },
            DocUcs { name: String::new(), origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
            DocUcs { name: "   ".into(), origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) },
        ];
        let state = UcsState::from_drawing(&d);
        assert_eq!(state.named.keys().collect::<Vec<_>>(), vec!["Good"]);
    }

    /// `sync_into_drawing` with an empty/default state (brand-new drawing, UCS never touched)
    /// writes World's own header values, never panics, and leaves `ucss` empty.
    #[test]
    fn sync_into_drawing_with_default_state_never_panics() {
        let mut d = Drawing::new_imperial();
        UcsState::default().sync_into_drawing(&mut d);
        assert!(d.ucss.is_empty());
        assert_eq!(d.header.point("UCSORG"), Some(Vec3::ZERO));
    }
}
