//! UCS (User Coordinate System): Phase 3's first 3D-kernel command (`plan/execution-plan.md`'s
//! Phase 3 item 1). Scope deliberately bounded for this first slice: a named/current UCS held
//! in-session only on each [`crate::DocState`] (`ucs` field), settable with the `ucs` command.
//! **Not yet persisted** through DXF/DWG save/reopen — a real AutoCAD file keeps UCS definitions
//! in its UCS table (group codes documented in Autodesk's own published DXF Reference), but
//! wiring that table is left for a follow-up slice rather than guessed at here; this is
//! disclosed, not silently dropped. `BOX`'s own corner/size stay in WCS regardless of the
//! current UCS in this slice (see `cmd::solid3d`'s own doc comment).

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
