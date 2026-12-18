//! Changing a dynamic block reference's custom properties.
//!
//! A changed reference shows an anonymous block (`*U12`) made from its current one with the
//! change applied, and says so the way AutoCAD's own references do, so AutoCAD still reads it as
//! a reference to the dynamic block: the anonymous block's BLOCK_RECORD carries
//! `AcDbBlockRepBTag` xdata naming the dynamic block's record, each copied object keeps the
//! `AcDbBlockRepETag` xdata that pairs it with its object in the dynamic block, and the reference's
//! `AcDbBlockRepresentation` data holds its values (created when it had none) and its history
//! says what was done to it (AutoCAD replays the history when the dynamic block is redefined).
//!
//! What can change so far: a visibility state, a lookup value, a distance and a position, with
//! the stretch and move actions they drive and the lookups that follow. The other parameters'
//! actions come later.

use std::collections::{BTreeMap, HashMap, HashSet};

use cadcraft_geom::{Mat3, Vec2, Vec3};

use super::{ActionKind, DynamicBlock, ParameterKind, Value, dynamic_block, reference};
use crate::foreign::{ForeignExtra, ForeignObject};
use crate::{Block, Drawing, Entity, EntityKind, Handle, RawTag};

/// Xdata application naming a copied object's object in the dynamic block (its element tag).
const ETAG: &str = "AcDbBlockRepETag";
/// Xdata application naming an anonymous block's dynamic block.
const BTAG: &str = "AcDbBlockRepBTag";
/// Most copies one Array action generates for one selected object: bounds the memory a
/// hostile/huge connected-parameter displacement (or an extreme column/row count) could
/// otherwise make this eagerly-materialized anonymous block allocate (CWE-400), unlike the much
/// larger [`cadcraft_doc::array::MAX_ARRAY_ITEMS`] an *associative* array's lazily-evaluated
/// items can afford. Applies to the total grid (columns × rows), not each axis independently.
const MAX_ARRAY_ACTION_COPIES: usize = 1000;

fn tag(code: i32, value: impl Into<String>) -> RawTag {
    RawTag { code, value: value.into() }
}

/// The element tag (`AcDbBlockRepETag` 1071) in `x`, if it has one.
fn etag_in(x: &[RawTag]) -> Option<i64> {
    let at = x.iter().position(|t| t.code == 1001 && t.value.eq_ignore_ascii_case(ETAG))?;
    x.iter().skip(at + 1).take_while(|t| t.code != 1001).find(|t| t.code == 1071).and_then(|t| t.value.trim().parse().ok())
}

/// The element tag of object `e`: its own xdata (where the importer keeps it), else any kept in the
/// foreign data.
fn etag(d: &Drawing, e: &Entity) -> Option<i64> {
    etag_in(&e.common.xdata).or_else(|| etag_in(&d.foreign.entities.get(&e.handle)?.xdata))
}

/// Each object of `b` keyed by its element tag, or by its position when it has none.
fn by_tag(d: &Drawing, b: &Block) -> Vec<(i64, Handle)> {
    b.entities.iter().enumerate().map(|(i, e)| (etag(d, e).unwrap_or(i as i64 + 1_000_000), e.handle)).collect()
}

/// The file handle of block `name`'s BLOCK_RECORD, as the kept data refers to it.
fn record_handle(d: &Drawing, name: &str) -> Option<Handle> {
    let key = name.to_ascii_uppercase();
    d.foreign.targets.iter().find(|(_, (k, n))| k == "BLOCK_RECORD" && *n == key).map(|(h, _)| *h)
}

/// The object entry `key` of dictionary `dict` refers to.
fn entry(d: &Drawing, dict: Handle, key: &str) -> Option<Handle> {
    let o = d.foreign.objects.iter().find(|o| o.handle == dict)?;
    let mut tags = o.tags.iter();
    while let Some(t) = tags.next() {
        if t.code == 3 && t.value.eq_ignore_ascii_case(key) {
            return tags.next().filter(|t| t.code == 350 || t.code == 360).and_then(|t| Handle::parse_hex(&t.value));
        }
    }
    None
}

/// Every entry of dictionary `dict`: (key, object).
fn entries(d: &Drawing, dict: Handle) -> Vec<(String, Handle)> {
    let Some(o) = d.foreign.objects.iter().find(|o| o.handle == dict) else { return Vec::new() };
    let mut out = Vec::new();
    let mut key: Option<&str> = None;
    for t in &o.tags {
        match t.code {
            3 => key = Some(&t.value),
            350 | 360 => {
                if let (Some(k), Some(h)) = (key.take(), Handle::parse_hex(&t.value)) {
                    out.push((k.to_string(), h));
                }
            }
            _ => {}
        }
    }
    out
}

/// A parameter's value as a change sets it (block coordinates).
#[derive(Clone, Debug, PartialEq)]
enum Val {
    /// A visibility state or lookup value.
    Text(String),
    /// A point parameter's position.
    Point(Vec3),
    /// A two-point parameter's base and end points.
    Points(Vec3, Vec3),
}

/// A parameter's current value on the reference: the value it was given, else the block's own.
fn current(m: &DynamicBlock, values: &BTreeMap<i32, Value>, node: i32) -> Option<Val> {
    let p = m.parameters.iter().find(|p| p.node == node)?;
    let given = values.get(&node);
    Some(match (&p.kind, given) {
        (_, Some(Value::Text { value })) => Val::Text(value.clone()),
        (_, Some(Value::Point { at })) => Val::Point(*at),
        (_, Some(Value::Points { base, end })) => Val::Points(*base, *end),
        (ParameterKind::Visibility { states, .. }, None) => Val::Text(states.first().map(|s| s.name.clone()).unwrap_or_default()),
        (ParameterKind::Point { at, .. } | ParameterKind::BasePoint { at }, None) => Val::Point(*at),
        (
            ParameterKind::Linear { base, end, .. }
            | ParameterKind::Polar { base, end, .. }
            | ParameterKind::Xy { base, end, .. }
            | ParameterKind::Rotation { base, end, .. }
            | ParameterKind::Alignment { base, end },
            None,
        ) => Val::Points(*base, *end),
        (ParameterKind::Flip { base_state_label, .. }, None) => Val::Text(base_state_label.clone()),
        _ => return None,
    })
}

/// A Rotate/Scale action's actual pivot/base point for this event: when `base_connection`
/// names a parameter node (the "dependent"/moving-pivot base AutoCAD's own Action Tool
/// Properties offer — see `ActionKind::Scale`'s own doc comment for the on-disk shape), that
/// node's own current point — the value this same event is setting it to, when the event also
/// touches it directly, else its pre-event current value — else the action's fixed `base`
/// unchanged. Any point-valued parameter works (`Val::Point`, or the base of a `Val::Points`
/// two-point parameter); any other shape, or a connection naming a node the graph doesn't have,
/// falls back to `base` rather than guessing — never a panic, and the independent case (the
/// overwhelming majority of saved actions, and every one of them before this field existed) is
/// untouched: `base_connection` is `None` and this returns `base` immediately, same as reading
/// `base.xy()` directly used to.
fn resolved_base(m: &DynamicBlock, values: &BTreeMap<i32, Value>, set: &BTreeMap<i32, Val>, base: Vec3, base_connection: Option<i32>) -> Vec3 {
    let Some(node) = base_connection else { return base };
    match set.get(&node).cloned().or_else(|| current(m, values, node)) {
        Some(Val::Point(p)) => p,
        Some(Val::Points(b, _)) => b,
        _ => base,
    }
}

/// `v` as a value set allows it: the nearest listed value, a multiple of the increment from the
/// minimum, within the minimum and maximum.
fn allowed(set: &super::ValueSet, v: f64) -> f64 {
    let mut v = v;
    if set.is_list() && !set.list.is_empty() {
        v = set.list.iter().copied().fold(f64::NAN, |best, x| if best.is_nan() || (x - v).abs() < (best - v).abs() { x } else { best });
    }
    if set.has_increment() && set.increment > 0.0 {
        let from = if set.has_minimum() { set.minimum } else { 0.0 };
        v = from + ((v - from) / set.increment).round() * set.increment;
    }
    if set.has_minimum() {
        v = v.max(set.minimum);
    }
    if set.has_maximum() && set.maximum > 0.0 {
        v = v.min(set.maximum);
    }
    v
}

/// A linear parameter's points for distance `dist`: the end point moves along the parameter, or
/// both points move apart from the midpoint.
fn linear_points(base: Vec3, end: Vec3, dist: f64, from_midpoint: bool) -> (Vec3, Vec3) {
    let dir = end - base;
    let len = dir.len();
    let u = if len > 1e-12 { dir * (1.0 / len) } else { Vec3::new(1.0, 0.0, 0.0) };
    if from_midpoint {
        let mid = (base + end) * 0.5;
        (mid - u * (dist / 2.0), mid + u * (dist / 2.0))
    } else {
        (base, base + u * dist)
    }
}

/// The changes one property change makes, before actions run: parameter values by graph id.
#[derive(Default)]
struct Plan {
    set: BTreeMap<i32, Val>,
}

impl Plan {
    /// Set the value a lookup table cell gives property `property` of parameter `node`.
    fn cell(&mut self, m: &DynamicBlock, values: &BTreeMap<i32, Value>, node: i32, property: &str, cell: &str) -> Result<(), String> {
        let p = m.parameters.iter().find(|p| p.node == node).ok_or("A lookup table refers to a missing parameter.")?;
        match (&p.kind, property.to_ascii_lowercase().as_str()) {
            (_, "lookupstring") | (ParameterKind::Visibility { .. }, "visibilitystate") => {
                self.set.insert(node, Val::Text(cell.to_string()));
            }
            (ParameterKind::Linear { from_midpoint, .. }, "updateddistance" | "distance") => {
                let dist = cell
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("A lookup table gives \"{cell}\" for a distance."))?;
                let Some(Val::Points(b, e)) = self.set.get(&node).cloned().or_else(|| current(m, values, node)) else { return Ok(()) };
                let (b2, e2) = linear_points(b, e, dist, *from_midpoint);
                self.set.insert(node, Val::Points(b2, e2));
            }
            (_, other) => return Err(format!("A lookup table sets {other}, which CADCraft can't change yet.")),
        }
        Ok(())
    }

    /// Lookup parameter `node` set to `value`: every lookup table that sets it gives its row's
    /// inputs. A table without that value is left alone; none having it is an error.
    fn lookup(&mut self, m: &DynamicBlock, values: &BTreeMap<i32, Value>, node: i32, value: &str, skip: Option<usize>) -> Result<bool, String> {
        let mut found = false;
        for (i, a) in m.actions.iter().enumerate() {
            let ActionKind::Lookup { columns, rows } = &a.kind else { continue };
            if Some(i) == skip {
                continue;
            }
            let Some(out) = columns.iter().position(|c| c.lookup && c.node == node) else { continue };
            let Some(row) = rows.iter().find(|r| r.get(out).is_some_and(|v| v.trim().eq_ignore_ascii_case(value.trim()))) else { continue };
            found = true;
            for (c, cell) in columns.iter().zip(row) {
                self.cell(m, values, c.node, &c.property, cell)?;
            }
        }
        Ok(found)
    }

    /// After input property `property` of parameter `node` changed: a lookup table with that input
    /// whose inputs (with the new value) match a row gives its lookup value, and the lookup's
    /// other tables then set their inputs for that value (as AutoCAD does).
    fn chain(&mut self, m: &DynamicBlock, values: &BTreeMap<i32, Value>, node: i32, property: &str) -> Result<(), String> {
        let read = |plan: &Plan, n: i32, prop: &str| -> Option<String> {
            let v = plan.set.get(&n).cloned().or_else(|| current(m, values, n))?;
            match (v, prop.to_ascii_lowercase().as_str()) {
                (Val::Text(t), "visibilitystate" | "lookupstring") => Some(t),
                (Val::Points(b, e), "updateddistance" | "distance") => Some(format!("{}", (e - b).len())),
                _ => None,
            }
        };
        for (i, a) in m.actions.iter().enumerate() {
            let ActionKind::Lookup { columns, rows } = &a.kind else { continue };
            if !columns.iter().any(|c| !c.lookup && c.node == node && c.property.eq_ignore_ascii_case(property)) {
                continue;
            }
            let Some(out) = columns.iter().position(|c| c.lookup) else { continue };
            let lookup_node = columns.get(out).map_or(0, |c| c.node);
            let hit = rows.iter().find(|r| {
                columns.iter().enumerate().filter(|(_, c)| !c.lookup).all(|(j, c)| match (r.get(j), read(self, c.node, &c.property)) {
                    (Some(cell), Some(v)) => same(cell, &v),
                    _ => false,
                })
            });
            if let Some(v) = hit.and_then(|r| r.get(out)).cloned() {
                self.set.insert(lookup_node, Val::Text(v.clone()));
                self.lookup(m, values, lookup_node, &v, Some(i))?;
            }
        }
        Ok(())
    }
}

/// Whether table cell `cell` reads as `value` (numbers compare as numbers).
fn same(cell: &str, value: &str) -> bool {
    match (cell.trim().parse::<f64>(), value.trim().parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0),
        _ => cell.trim().eq_ignore_ascii_case(value.trim()),
    }
}

/// A number typed for a property, in drawing units.
fn number(value: &str) -> Result<f64, String> {
    value.trim().parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("\"{value}\" is not a number."))
}

/// Which suffix a two-part property name was split on: "Position1 X"/"Position1 Y" (a point or
/// an Xy parameter's position) or "Distance1 Angle" (a Polar parameter's angle, alongside its
/// own bare "Distance1" for the distance).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Suffix {
    X,
    Y,
    Angle,
}

/// Set custom property `name` (as the Properties palette names it, any case) of dynamic block
/// reference `insert` to `value` (lengths and positions in drawing units, as Properties shows them).
pub fn set_property(d: &mut Drawing, insert: Handle, name: &str, value: &str) -> Result<(), String> {
    let r = reference(d, insert).ok_or("Not a dynamic block reference.")?;
    let m = dynamic_block(d, &r.definition).ok_or("Not a dynamic block reference.")?;
    let EntityKind::Insert(ins) = &d.entity(insert).ok_or("No such object.")?.kind else { return Err("Not a block reference.".into()) };
    let (sx, sy) = (ins.scale.x.abs().max(1e-12), ins.scale.y.abs().max(1e-12));
    let block_base = d.block(&r.definition).map(|b| b.base).unwrap_or_default();
    let want = name.trim();
    // A point or Xy parameter's position is two properties, "Position1 X"/"Position1 Y"; a
    // Polar parameter's angle is "Distance1 Angle" alongside its own bare "Distance1".
    let (label, suffix) = match want.rsplit_once(' ') {
        Some((l, a)) if a.eq_ignore_ascii_case("X") => (l, Some(Suffix::X)),
        Some((l, a)) if a.eq_ignore_ascii_case("Y") => (l, Some(Suffix::Y)),
        Some((l, a)) if a.eq_ignore_ascii_case("Angle") => (l, Some(Suffix::Angle)),
        _ => (want, None),
    };
    let p = m
        .parameters
        .iter()
        .find(|p| {
            p.show_properties && p.kind.label().is_some_and(|l| l.eq_ignore_ascii_case(want) || (suffix.is_some() && l.eq_ignore_ascii_case(label)))
        })
        .ok_or_else(|| format!("The reference has no property \"{name}\"."))?;
    let mut plan = Plan::default();
    match (&p.kind, suffix) {
        (ParameterKind::Visibility { states, label, .. }, _) => {
            let s = states.iter().find(|s| s.name.eq_ignore_ascii_case(value.trim())).ok_or_else(|| {
                format!("\"{value}\" is not a state of {label}: {}.", states.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "))
            })?;
            plan.set.insert(p.node, Val::Text(s.name.clone()));
            plan.chain(&m, &r.values, p.node, "VisibilityState")?;
        }
        (ParameterKind::Lookup { label, .. }, _) => {
            plan.set.insert(p.node, Val::Text(value.trim().to_string()));
            if !plan.lookup(&m, &r.values, p.node, value, None)? {
                return Err(format!("\"{value}\" is not a value of {label}."));
            }
        }
        (ParameterKind::Linear { values, from_midpoint, .. }, None) => {
            let typed = number(value)? / sx;
            if typed <= 0.0 {
                return Err(format!("{name} must be more than 0."));
            }
            let dist = allowed(values, typed);
            if dist <= 0.0 {
                return Err(format!("{name} must be more than 0."));
            }
            let Some(Val::Points(b, e)) = current(&m, &r.values, p.node) else { return Err(format!("{name} has no points.")) };
            let (b2, e2) = linear_points(b, e, dist, *from_midpoint);
            plan.set.insert(p.node, Val::Points(b2, e2));
            plan.chain(&m, &r.values, p.node, "UpdatedDistance")?;
        }
        (ParameterKind::Point { .. }, Some(Suffix::X | Suffix::Y)) => {
            let is_x = suffix == Some(Suffix::X);
            let Some(Val::Point(at)) = current(&m, &r.values, p.node) else { return Err(format!("{name} has no position.")) };
            let v = number(value)?;
            let at = if is_x { Vec3::new(block_base.x + v / sx, at.y, at.z) } else { Vec3::new(at.x, block_base.y + v / sy, at.z) };
            plan.set.insert(p.node, Val::Point(at));
        }
        (ParameterKind::Xy { .. }, Some(Suffix::X | Suffix::Y)) => {
            let is_x = suffix == Some(Suffix::X);
            let Some(Val::Points(b, e)) = current(&m, &r.values, p.node) else { return Err(format!("{name} has no points.")) };
            let v = number(value)?;
            let e2 = if is_x { Vec3::new(b.x + v / sx, e.y, e.z) } else { Vec3::new(e.x, b.y + v / sy, e.z) };
            plan.set.insert(p.node, Val::Points(b, e2));
        }
        (ParameterKind::Polar { .. }, None) => {
            let typed = number(value)? / sx;
            if typed <= 0.0 {
                return Err(format!("{name} must be more than 0."));
            }
            let Some(Val::Points(b, e)) = current(&m, &r.values, p.node) else { return Err(format!("{name} has no points.")) };
            let dir = (e - b).xy();
            if dir.len() < 1e-9 {
                return Err(format!("{name} has no direction."));
            }
            let u = dir * (1.0 / dir.len());
            let e2 = Vec3::new(b.x + u.x * typed, b.y + u.y * typed, e.z);
            plan.set.insert(p.node, Val::Points(b, e2));
        }
        (ParameterKind::Polar { .. }, Some(Suffix::Angle)) => {
            let Some(Val::Points(b, e)) = current(&m, &r.values, p.node) else { return Err(format!("{name} has no points.")) };
            let radius = (e - b).len();
            if radius < 1e-9 {
                return Err(format!("{name} has no direction."));
            }
            let angle = number(value)?.to_radians();
            let e2 = Vec3::new(b.x + radius * angle.cos(), b.y + radius * angle.sin(), e.z);
            plan.set.insert(p.node, Val::Points(b, e2));
        }
        (ParameterKind::Rotation { values, .. }, None) => {
            let Some(Val::Points(b, e)) = current(&m, &r.values, p.node) else { return Err(format!("{name} has no points.")) };
            let radius = (e - b).len();
            if radius < 1e-9 {
                return Err(format!("{name} has no direction."));
            }
            let angle = allowed(values, number(value)?.to_radians());
            let e2 = Vec3::new(b.x + radius * angle.cos(), b.y + radius * angle.sin(), e.z);
            plan.set.insert(p.node, Val::Points(b, e2));
            plan.chain(&m, &r.values, p.node, "AngleDelta")?;
        }
        (ParameterKind::Flip { base_state_label, flipped_state_label, .. }, None) => {
            let want = value.trim();
            let state = if want.eq_ignore_ascii_case(flipped_state_label) {
                flipped_state_label.clone()
            } else if want.eq_ignore_ascii_case(base_state_label) {
                base_state_label.clone()
            } else {
                return Err(format!("\"{value}\" is not a state of {name}: {base_state_label}, {flipped_state_label}."));
            };
            plan.set.insert(p.node, Val::Text(state));
        }
        _ => return Err(format!("CADCraft can't change {name} yet.")),
    }
    apply(d, insert, &r.definition, &r.values, &plan.set, p.node)
}

/// Bounded scan/snap scope for an Alignment grip's drag (see [`snapped_alignment_angle`]'s own
/// doc comment for the exact algorithm): how close the drop point must be to a candidate edge.
const ALIGNMENT_SNAP_DISTANCE: f64 = 0.5;
/// How close the raw dragged angle must already be to a candidate edge's own direction (radians,
/// ~10 degrees) for that edge to qualify at all.
const ALIGNMENT_SNAP_ANGLE: f64 = 0.174_532_925_199_432_95; // 10 degrees

/// The perpendicular distance from `p` to segment `a`-`b`, clamped to the segment's own extent
/// (not its infinite extension) — `p`'s distance to the nearer endpoint once the closest point on
/// the infinite line falls outside the segment. A zero-length segment (`a` == `b`, within
/// floating-point tolerance) is treated as the single point `a`, never a division by zero.
fn point_segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    if len2 <= 1e-18 {
        return p.dist(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.dist(a + ab * t)
}

/// The angle a straight edge near `drop` snaps an Alignment grip's drag to, instead of the raw
/// `raw_angle` the drag itself makes — `None` when no edge qualifies, the signal to fall back to
/// `raw_angle` untouched. See [`alignment_rotation`] for how this feeds into the reference's own
/// rotation.
///
/// Scope (deliberately bounded — see this crate's `AlignmentParam`/`ParameterKind::Alignment`
/// doc comments: no existing CADCraft code already does geometry-edge snapping for a dynamic
/// block grip, so a correctly-scoped partial match is the right target here, not a silent full
/// claim): only Model space's own top-level entities are scanned — no recursing into block
/// references' own contents, no Paper space layouts — and only straight edges are candidates: a
/// LINE entity, or one segment of an LWPOLYLINE (including its closing segment when the
/// polyline is closed). Arcs, splines, and every other curve type are not candidates. An edge
/// qualifies only when BOTH hold: `drop` is within [`ALIGNMENT_SNAP_DISTANCE`] of it
/// ([`point_segment_distance`], clamped to the segment's own extent), AND the edge's own
/// direction — compared modulo a half turn, since an edge read start-to-end or end-to-start must
/// snap the same way — is within [`ALIGNMENT_SNAP_ANGLE`] of `raw_angle`. Among every qualifying
/// edge, the nearest one (by distance) wins. Hostile input never panics: a non-finite `drop` or
/// `raw_angle`, non-finite segment endpoints, and zero-length segments are all skipped rather
/// than matched.
fn snapped_alignment_angle(d: &Drawing, drop: Vec2, raw_angle: f64) -> Option<f64> {
    use std::f64::consts::{FRAC_PI_2, PI};
    if !(drop.is_finite() && raw_angle.is_finite()) {
        return None;
    }
    let mut best: Option<(f64, f64)> = None; // (distance, the angle to return)
    let mut consider = |a: Vec2, b: Vec2| {
        if !(a.is_finite() && b.is_finite()) {
            return;
        }
        let seg = b - a;
        if seg.len() <= 1e-9 {
            return;
        }
        let dist = point_segment_distance(drop, a, b);
        if !(dist.is_finite() && dist <= ALIGNMENT_SNAP_DISTANCE) {
            return;
        }
        let edge_angle = seg.y.atan2(seg.x);
        // Compared modulo a half turn: an edge has no "forward" sense.
        let half_turn = {
            let mut diff = (edge_angle - raw_angle).rem_euclid(PI);
            if diff > FRAC_PI_2 {
                diff -= PI;
            }
            diff.abs()
        };
        if half_turn > ALIGNMENT_SNAP_ANGLE {
            return;
        }
        // Snap to whichever of the edge's two directed angles (edge_angle, edge_angle + a half
        // turn) sits on the same side as the raw drag, so snapping never flips the reference
        // 180 degrees from what was dragged.
        let full_turn_diff = {
            let mut diff = (edge_angle - raw_angle).rem_euclid(2.0 * PI);
            if diff > PI {
                diff -= 2.0 * PI;
            }
            diff
        };
        let snapped = if full_turn_diff.abs() <= FRAC_PI_2 { edge_angle } else { edge_angle + PI };
        if best.is_none_or(|(d, _)| dist < d) {
            best = Some((dist, snapped));
        }
    };
    for e in d.model.iter() {
        match &e.kind {
            EntityKind::Line(l) => consider(l.a.xy(), l.b.xy()),
            EntityKind::LwPolyline(pl) => {
                for w in pl.vertices.windows(2) {
                    if let [p0, p1] = w {
                        consider(p0.p, p1.p);
                    }
                }
                if pl.closed
                    && let (Some(first), Some(last)) = (pl.vertices.first(), pl.vertices.last())
                {
                    consider(last.p, first.p);
                }
            }
            _ => {}
        }
    }
    best.map(|(_, a)| a)
}

/// The reference's own new `rotation` (radians, [`crate::Insert::rotation`]) an Alignment grip's
/// drag to world point `to` sets — real AutoCAD's own align-to-geometry behaviour turns the
/// *whole reference*, not just the parameter's own stored direction, which is why this writes
/// `Insert::rotation` directly rather than going through [`Plan`]/`apply` like every other grip
/// here (there is nothing for an action to carry along: Alignment pairs with no action, same as
/// `author.rs`'s own `AlignmentParam` doc comment says). `b`/`end` are the parameter's own
/// current block-local base/end points, `xf` the reference's block-to-world transform, `sx`/`sy`
/// its scale.
///
/// Scope limitation: only a uniform, unmirrored scale (`sx == sy > 0`) is supported — turning a
/// block-local direction by "the reference's rotation" only holds exactly for that case; a
/// non-uniform scale shears a rotated direction, so computing a rotation from it would silently
/// give the wrong angle rather than a merely-unsnapped one. That case returns an error instead
/// (never a panic, and never a wrong answer).
///
/// The angle itself: the raw drag's own angle (from the parameter's own world-space base point
/// to `to`), snapped to a nearby qualifying edge's direction by [`snapped_alignment_angle`] when
/// one qualifies, else left as the raw dragged angle unchanged (the required fallback — no edge
/// found is not an error, nor a no-op).
fn alignment_rotation(d: &Drawing, xf: Mat3, b: Vec3, end: Vec3, sx: f64, sy: f64, to: Vec2) -> Result<f64, String> {
    let local_dir = (end - b).xy();
    if local_dir.len() < 1e-9 {
        return Err("The alignment parameter has no direction.".into());
    }
    let local_angle = local_dir.y.atan2(local_dir.x);
    let uniform = sx.is_finite() && sy.is_finite() && sx > 0.0 && (sx - sy).abs() <= 1e-9 * sx.abs().max(1.0);
    if !uniform {
        return Err("CADCraft can't align a non-uniformly scaled or mirrored reference yet.".into());
    }
    let world_base = xf.apply(b.xy());
    let raw_dir = to - world_base;
    if raw_dir.len() < 1e-9 {
        return Err("Alignment must be dragged away from its base point.".into());
    }
    let raw_angle = raw_dir.y.atan2(raw_dir.x);
    let final_angle = snapped_alignment_angle(d, to, raw_angle).unwrap_or(raw_angle);
    let new_rotation = final_angle - local_angle;
    if !new_rotation.is_finite() {
        return Err("Invalid point.".into());
    }
    Ok(new_rotation)
}

/// Drag grip `part` of parameter `node` of dynamic block reference `insert` to `to` (drawing
/// coordinates), as AutoCAD's dynamic grips do: a distance's end grip (or base grip) changes the
/// distance by the drag along the parameter, snapped to its value set (both ends move when the
/// distance is measured from its midpoint); a position grip moves the position. An Alignment
/// parameter's own grip instead turns the whole reference (see [`alignment_rotation`]'s own doc
/// comment) — a special case, not a `Plan`/`apply` change like the rest of this function. The
/// actions and lookups of every other kind follow as for [`set_property`].
pub fn drag_grip(d: &mut Drawing, insert: Handle, node: i32, part: super::GripPart, to: Vec2) -> Result<(), String> {
    use super::GripPart;
    if !to.is_finite() {
        return Err("Invalid point.".into());
    }
    let r = reference(d, insert).ok_or("Not a dynamic block reference.")?;
    let m = dynamic_block(d, &r.definition).ok_or("Not a dynamic block reference.")?;
    let EntityKind::Insert(ins) = &d.entity(insert).ok_or("No such object.")?.kind else { return Err("Not a block reference.".into()) };
    let base = d.block(&r.definition).map(|b| b.base.xy()).unwrap_or_default();
    let xf = ins.transform(base);
    let q = xf.inverse().ok_or("The reference has a zero scale.")?.apply(to);
    let p = m.parameters.iter().find(|p| p.node == node).ok_or("The reference has no such parameter.")?;
    if let (ParameterKind::Alignment { .. }, GripPart::End) = (&p.kind, part) {
        let Some(Val::Points(b, e)) = current(&m, &r.values, node) else { return Err("The alignment parameter has no points.".into()) };
        let (sx, sy) = (ins.scale.x, ins.scale.y);
        let new_rotation = alignment_rotation(d, xf, b, e, sx, sy, to)?;
        d.modify_entity(insert, |ent| {
            if let EntityKind::Insert(i) = &mut ent.kind {
                i.rotation = new_rotation;
            }
        })
        .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let mut plan = Plan::default();
    match (&p.kind, part) {
        (ParameterKind::Linear { values, from_midpoint, label, .. }, GripPart::Base | GripPart::End) => {
            let Some(Val::Points(b, e)) = current(&m, &r.values, node) else { return Err(format!("{label} has no points.")) };
            let len = (e - b).len();
            if len < 1e-12 {
                return Err(format!("{label} has no direction."));
            }
            let u = (e - b) * (1.0 / len);
            let q = Vec3::new(q.x, q.y, b.z);
            let raw = if *from_midpoint {
                2.0 * (q - (b + e) * 0.5).dot(u).abs()
            } else if part == GripPart::End {
                (q - b).dot(u)
            } else {
                (e - q).dot(u)
            };
            let dist = allowed(values, raw);
            if !(raw > 0.0 && dist > 0.0 && dist.is_finite()) {
                return Err(format!("{label} must be more than 0."));
            }
            let (b2, e2) = match (from_midpoint, part) {
                (true, _) => linear_points(b, e, dist, true),
                (false, GripPart::Base) => (e - u * dist, e),
                (false, _) => (b, b + u * dist),
            };
            plan.set.insert(node, Val::Points(b2, e2));
            plan.chain(&m, &r.values, node, "UpdatedDistance")?;
        }
        (ParameterKind::Point { label, .. }, GripPart::At) => {
            let Some(Val::Point(at)) = current(&m, &r.values, node) else { return Err(format!("{label} has no position.")) };
            plan.set.insert(node, Val::Point(Vec3::new(q.x, q.y, at.z)));
        }
        (ParameterKind::BasePoint { .. }, GripPart::At) => {
            let Some(Val::Point(at)) = current(&m, &r.values, node) else { return Err("The base point has no position.".into()) };
            plan.set.insert(node, Val::Point(Vec3::new(q.x, q.y, at.z)));
        }
        (ParameterKind::Polar { label, .. }, GripPart::End) => {
            let Some(Val::Points(b, e)) = current(&m, &r.values, node) else { return Err(format!("{label} has no points.")) };
            let dir = Vec2::new(q.x - b.x, q.y - b.y);
            if dir.len() < 1e-9 {
                return Err(format!("{label} must be dragged away from its base point."));
            }
            // The single stretch arrow drags both the distance and the angle together.
            plan.set.insert(node, Val::Points(b, Vec3::new(q.x, q.y, e.z)));
        }
        (ParameterKind::Xy { label, .. }, GripPart::End) => {
            let Some(Val::Points(b, e)) = current(&m, &r.values, node) else { return Err(format!("{label} has no points.")) };
            // One combined position grip, like Point's own (see `grips::grips`'s own comment).
            plan.set.insert(node, Val::Points(b, Vec3::new(q.x, q.y, e.z)));
        }
        (ParameterKind::Rotation { values, label, .. }, GripPart::End) => {
            let Some(Val::Points(b, e)) = current(&m, &r.values, node) else { return Err(format!("{label} has no points.")) };
            let radius = (e - b).len();
            if radius < 1e-9 {
                return Err(format!("{label} has no direction."));
            }
            let dir = Vec2::new(q.x - b.x, q.y - b.y);
            if dir.len() < 1e-12 {
                return Err(format!("{label} must be dragged away from its base point."));
            }
            let angle = allowed(values, dir.y.atan2(dir.x));
            let e2 = Vec3::new(b.x + radius * angle.cos(), b.y + radius * angle.sin(), e.z);
            plan.set.insert(node, Val::Points(b, e2));
            plan.chain(&m, &r.values, node, "AngleDelta")?;
        }
        (ParameterKind::Flip { base_state_label, flipped_state_label, .. }, GripPart::At) => {
            // A Flip grip is a click-to-toggle arrow, not a drag to a position: wherever `to`
            // is, dragging it just flips the state.
            let Some(Val::Text(cur)) = current(&m, &r.values, node) else { return Err("The Flip parameter has no state.".into()) };
            let next = if cur.eq_ignore_ascii_case(flipped_state_label) { base_state_label.clone() } else { flipped_state_label.clone() };
            plan.set.insert(node, Val::Text(next));
        }
        _ => return Err("That grip can't be dragged.".into()),
    }
    apply(d, insert, &r.definition, &r.values, &plan.set, node)
}

/// The change of each parameter value an action can follow, by parameter graph id and the
/// connection's name ("EndXDelta", "XDelta"…), from `old` and `new` values.
fn delta(old: &Val, new: &Val, connection: &str) -> f64 {
    let c = connection.to_ascii_lowercase();
    let pick = |v: Vec3| if c.contains('x') { v.x } else { v.y };
    match (old, new) {
        (Val::Point(a), Val::Point(b)) => pick(*b - *a),
        (Val::Points(ab, ae), Val::Points(bb, be)) => {
            if c.starts_with("base") || c.starts_with("updatedbase") {
                pick(*bb - *ab)
            } else {
                pick(*be - *ae)
            }
        }
        _ => 0.0,
    }
}

/// The signed angle (radians, CCW) a Rotation parameter's own base->end direction turned by, from
/// `old` to `new` ("AngleDelta"): `None` when either has no direction, or they aren't two-point
/// values at all.
fn rotation_delta(old: &Val, new: &Val) -> Option<f64> {
    let (Val::Points(ob, oe), Val::Points(_, ne)) = (old, new) else { return None };
    let a0 = (*oe - *ob).xy();
    let a1 = (*ne - *ob).xy();
    if a0.len() < 1e-9 || a1.len() < 1e-9 {
        return None;
    }
    let cross = a0.x * a1.y - a0.y * a1.x;
    let dot = a0.x * a1.x + a0.y * a1.y;
    Some(cross.atan2(dot))
}

/// The ratio a Scale action's connected property changed by, from `old` to `new`: `property`
/// containing "x" (not "y") reads the x-axis distance's own ratio, "y" (not "x") the y-axis's,
/// anything else (the uniform "Scale" connection) the overall base->end length's ratio. `None`
/// when either value isn't two points, or the distance/axis being compared starts at
/// (effectively) zero, or the ratio isn't finite.
fn scale_ratio(old: &Val, new: &Val, property: &str) -> Option<f64> {
    let (Val::Points(ob, oe), Val::Points(nb, ne)) = (old, new) else { return None };
    let p = property.to_ascii_lowercase();
    let (o, n) = if p.contains('x') && !p.contains('y') {
        (oe.x - ob.x, ne.x - nb.x)
    } else if p.contains('y') && !p.contains('x') {
        (oe.y - ob.y, ne.y - nb.y)
    } else {
        ((*oe - *ob).len(), (*ne - *nb).len())
    };
    if o.abs() < 1e-9 {
        return None;
    }
    let r = n / o;
    r.is_finite().then_some(r)
}

/// Move entity `e` by `v`: the listed vertices of a line or polyline, else the whole object.
fn move_entity(e: &mut Entity, vertices: Option<&[i32]>, v: Vec2) {
    match (&mut e.kind, vertices) {
        (EntityKind::LwPolyline(pl), Some(idx)) => {
            for i in idx {
                if let Some(p) = usize::try_from(*i).ok().and_then(|i| pl.vertices.get_mut(i)) {
                    p.p += v;
                }
            }
        }
        (EntityKind::Line(l), Some(idx)) => {
            for i in idx {
                match i {
                    0 => l.a = l.a + v.to3(0.0),
                    1 => l.b = l.b + v.to3(0.0),
                    _ => {}
                }
            }
        }
        _ => e.kind.transform(&Mat3::translate(v)),
    }
}

/// Whether point `p` lies inside a stretch frame (two corners, or a polygon).
fn in_frame(frame: &[Vec2], p: Vec2) -> bool {
    match frame {
        [a, b] => p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y),
        f if f.len() >= 3 => {
            let mut inside = false;
            let mut j = f.len() - 1;
            for i in 0..f.len() {
                let (Some(pi), Some(pj)) = (f.get(i), f.get(j)) else { break };
                if (pi.y > p.y) != (pj.y > p.y) && p.x < (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x {
                    inside = !inside;
                }
                j = i;
            }
            inside
        }
        _ => true,
    }
}

/// Give `insert` a new anonymous block with the plan's values applied (visibility states, and
/// the stretch and move actions of the changed parameters, with the parameters in their selections
/// carried along), and record the new values on it.
fn apply(
    d: &mut Drawing,
    insert: Handle,
    definition: &str,
    values: &BTreeMap<i32, Value>,
    set: &BTreeMap<i32, Val>,
    direct: i32,
) -> Result<(), String> {
    let m = dynamic_block(d, definition).ok_or("Not a dynamic block reference.")?;
    let EntityKind::Insert(ins) = &d.entity(insert).ok_or("No such object.")?.kind else { return Err("Not a block reference.".into()) };
    let ins = ins.clone();
    let def = d.block(definition).cloned().ok_or("The dynamic block is missing.")?;
    let src = d.block(&ins.block).cloned().ok_or("The reference's block is missing.")?;
    // The dynamic block's objects and the reference's copies of them, by element tag.
    let def_tags: HashMap<Handle, i64> = by_tag(d, &def).into_iter().map(|(t, h)| (h, t)).collect();
    let src_by_tag: HashMap<i64, Handle> = by_tag(d, &src).into_iter().collect();
    let copy_of = |dh: &Handle| def_tags.get(dh).and_then(|t| src_by_tag.get(t)).copied();
    // New values, starting from the change; actions add the parameters they carry along.
    let mut new: BTreeMap<i32, Val> = set.clone();
    let mut moves: HashMap<Handle, Vec<(Option<Vec<i32>>, Vec2)>> = HashMap::new();
    let mut rotations: HashMap<Handle, Vec<(Vec2, f64)>> = HashMap::new();
    let mut flips: HashMap<Handle, Vec<(Vec2, Vec2)>> = HashMap::new();
    let mut scales: HashMap<Handle, Vec<(Vec2, f64, f64)>> = HashMap::new();
    // Array action: (column step vector, column count, row step vector, row count) of the 2D
    // grid to make for each selected object's own already-moved/rotated/scaled copy, once
    // `b.entities` is built below.
    let mut array_copies: HashMap<Handle, (Vec2, usize, Vec2, usize)> = HashMap::new();
    // The same selected object's own definition handle (as a stable numeric id), for stamping a
    // real element tag onto its canonical copy below when it doesn't already carry one (see
    // the stamping site in the main assembly loop for why: `copy_of`'s own definition<->
    // reference correspondence otherwise falls back to pure entity-list *position*, which an
    // Array action's own extra copies permanently desynchronize across separate evaluations).
    let mut array_stable_id: HashMap<Handle, i64> = HashMap::new();
    let param_of: HashMap<Handle, i32> = m.parameters.iter().map(|p| (p.handle, p.node)).collect();
    for a in &m.actions {
        let changed: Vec<&(i32, String)> = a.connections.iter().filter(|(n, _)| set.contains_key(n)).collect();
        if changed.is_empty() {
            continue;
        }
        if let ActionKind::Rotate { base, base_connection } = &a.kind {
            // A Rotate action's whole selection turns by its connected Rotation parameter's own
            // angle change, about `base` (or, when `base_connection` names one, the connected
            // parameter's own current point — a moving pivot, see `ActionKind::Scale`'s own doc
            // comment and `resolved_base`'s own algorithm).
            let Some((node, _)) = a.connections.first() else { continue };
            let (Some(new_v), Some(old_v)) = (set.get(node), current(&m, values, *node)) else { continue };
            let Some(ang) = rotation_delta(&old_v, new_v) else { continue };
            if !ang.is_finite() || ang == 0.0 {
                continue;
            }
            let pivot = resolved_base(&m, values, set, *base, *base_connection).xy();
            let mut handled: HashSet<Handle> = HashSet::new();
            for h in &a.selection {
                if !handled.insert(*h) || param_of.contains_key(h) {
                    continue;
                }
                if let Some(c) = copy_of(h) {
                    rotations.entry(c).or_default().push((pivot, ang));
                }
            }
            continue;
        }
        if let ActionKind::Flip = &a.kind {
            // A Flip action's whole selection mirrors about its connected Flip parameter's own
            // base->end reflection line, but only when the parameter's boolean state actually
            // toggles (some other change to the same reference must not re-mirror it); the
            // other three connections a real file carries (UpdatedFlip/UpdatedBase/UpdatedEnd)
            // feed the parameter's own grip location, not followed here (see `ActionKind::Flip`).
            let Some((node, _)) = a.connections.first() else { continue };
            let Some(ParameterKind::Flip { base, end, flipped_state_label, .. }) = m.parameters.iter().find(|p| p.node == *node).map(|p| &p.kind)
            else {
                continue;
            };
            let (Some(new_v), Some(old_v)) = (set.get(node), current(&m, values, *node)) else { continue };
            let (Val::Text(new_t), Val::Text(old_t)) = (new_v, &old_v) else { continue };
            if new_t.eq_ignore_ascii_case(flipped_state_label) == old_t.eq_ignore_ascii_case(flipped_state_label) {
                continue;
            }
            let (pb, pe) = (base.xy(), end.xy());
            let mut handled: HashSet<Handle> = HashSet::new();
            for h in &a.selection {
                if !handled.insert(*h) || param_of.contains_key(h) {
                    continue;
                }
                if let Some(c) = copy_of(h) {
                    flips.entry(c).or_default().push((pb, pe));
                }
            }
            continue;
        }
        if let ActionKind::PolarStretch { base, vertices, multiplier, angle_offset, .. } = &a.kind {
            // Like the generic Stretch arm below, but the whole selection additionally turns
            // about `base` by the angle the connected Polar parameter's own base->end direction
            // turned (see `ActionKind::PolarStretch`'s own doc comment). The move component
            // reuses the same x/y connection-delta math Stretch's own arm uses; the rotation
            // component reads the angle from the first connection's own parameter, the same way
            // `ActionKind::Rotate`'s arm above reads its own angle connection.
            let comp = |i: usize| {
                a.connections.get(i).map_or(0.0, |(n, conn)| match (set.get(n), current(&m, values, *n)) {
                    (Some(nv), Some(ov)) => delta(&ov, nv, conn),
                    _ => 0.0,
                })
            };
            let mult = if *multiplier == 0.0 { 1.0 } else { *multiplier };
            let v = Vec2::new(comp(0), comp(1)).rotate(*angle_offset) * mult;
            let moving = v.x.is_finite() && v.y.is_finite() && (v.x != 0.0 || v.y != 0.0);
            let ang = a
                .connections
                .first()
                .and_then(|(n, _)| {
                    let new_v = set.get(n)?;
                    let old_v = current(&m, values, *n)?;
                    rotation_delta(&old_v, new_v)
                })
                .unwrap_or(0.0);
            let turning = ang.is_finite() && ang != 0.0;
            if !moving && !turning {
                continue;
            }
            let vtx_by_handle: HashMap<Handle, &Vec<i32>> = vertices.iter().rev().map(|(vh, i)| (*vh, i)).collect();
            let pivot = base.xy();
            let mut handled: HashSet<Handle> = HashSet::new();
            for h in &a.selection {
                if !handled.insert(*h) || param_of.contains_key(h) {
                    // A parameter carried along (like the generic Stretch arm's own selection
                    // members) is a future slice: not yet followed here.
                    continue;
                }
                let Some(c) = copy_of(h) else { continue };
                if moving {
                    let idx = vtx_by_handle.get(h).map(|i| (*i).clone());
                    moves.entry(c).or_default().push((idx, v));
                }
                if turning {
                    rotations.entry(c).or_default().push((pivot, ang));
                }
            }
            continue;
        }
        if let ActionKind::Scale { base, base_connection } = &a.kind {
            // A Scale action's whole selection scales about `base` (or, when `base_connection`
            // names one, the connected parameter's own current point — a moving pivot, see
            // this own field's doc comment and `resolved_base`'s own algorithm), following its
            // connected parameter's own "XScale"/"YScale" (when present, an XY-paired Scale
            // action) override each axis independently, in the order a real file writes them
            // (see `ActionKind::Scale`'s own doc comment).
            let (mut sx, mut sy) = (1.0, 1.0);
            let mut changed = false;
            for (node, property) in &a.connections {
                let (Some(new_v), Some(old_v)) = (set.get(node), current(&m, values, *node)) else { continue };
                let Some(r) = scale_ratio(&old_v, new_v, property) else { continue };
                if !(r.is_finite() && r > 0.0) {
                    continue;
                }
                let p = property.to_ascii_lowercase();
                if p.contains('x') && !p.contains('y') {
                    sx = r;
                } else if p.contains('y') && !p.contains('x') {
                    sy = r;
                } else {
                    sx = r;
                    sy = r;
                }
                changed = true;
            }
            if !changed || ((sx - 1.0).abs() < 1e-12 && (sy - 1.0).abs() < 1e-12) {
                continue;
            }
            let pivot = resolved_base(&m, values, set, *base, *base_connection).xy();
            let mut handled: HashSet<Handle> = HashSet::new();
            for h in &a.selection {
                if !handled.insert(*h) || param_of.contains_key(h) {
                    continue;
                }
                if let Some(c) = copy_of(h) {
                    scales.entry(c).or_default().push((pivot, sx, sy));
                }
            }
            continue;
        }
        if let ActionKind::Array { column_spacing, row_offset } = &a.kind {
            // Real 2D grid: the two connections give the connected parameter's own X/Y
            // position change independently (DisplacementX/DisplacementY — the same `comp`
            // reading the generic Stretch/Move arm below uses for its own two connections),
            // each driving its own whole-count tile along the block's own fixed X/Y axes (see
            // `ActionKind::Array`'s own doc comment). `row_offset == 0.0` keeps the grid one
            // row tall regardless of Y displacement — the shape every array authored before
            // `row_offset` became authorable still has.
            // Unlike Move/Stretch/Rotate/Scale/Flip above (which apply each call's own
            // increment on top of an already-displaced copy, so comparing against the last
            // *persisted* value is correct and cumulative), Array doesn't incrementally
            // transform anything -- it regenerates a whole grid sized from a displacement, and
            // that displacement must be the TOTAL distance from the connected parameter's own
            // home (authored default) position, not just this one call's own increment. Reading
            // against the last persisted value here would make two separate single-axis edits
            // (e.g. the Properties panel's X field, then its Y field, each its own
            // `set_property` call) compute each call's grid from only that call's own tiny
            // step -- losing the other axis's already-committed displacement and corrupting the
            // grid (previously wrong; proved by
            // `array_action_2d_grid_is_already_closed_not_a_stale_gaps_md_row`'s two-call,
            // two-axis scenario; a single-call diagonal drag was never affected since old and
            // home coincide the first time any change happens).
            let comp = |i: usize| {
                a.connections.get(i).map_or(0.0, |(n, conn)| match (set.get(n), current(&m, &BTreeMap::new(), *n)) {
                    (Some(nv), Some(hv)) => delta(&hv, nv, conn),
                    _ => 0.0,
                })
            };
            let dx = comp(0);
            let dy = comp(1);
            // The same round-to-nearest-whole-count formula `array/grip.rs`'s own
            // `rounded_count` uses for a finished array's count grips, re-derived here (see
            // `ActionKind::Array`'s own doc comment for why it can't be called directly) and
            // capped against hostile/huge displacements or near-zero spacing (CWE-400).
            let tile_count = |dist: f64, spacing: f64| -> usize {
                if !dist.is_finite() || dist.abs() < 1e-9 {
                    return 1;
                }
                let spacing = if spacing.abs() < 1e-9 { 1.0 } else { spacing.abs() };
                let raw = (dist.abs() / spacing).round() + 1.0;
                if raw.is_finite() { (raw.clamp(1.0, MAX_ARRAY_ACTION_COPIES as f64)) as usize } else { MAX_ARRAY_ACTION_COPIES }
            };
            eprintln!("DEBUG array dx={dx} dy={dy} col_spacing={column_spacing} row_offset={row_offset}");
            let cols = tile_count(dx, *column_spacing);
            // No row axis at all when `row_offset` is zero (the pre-2D-grid shape), even if
            // the connected parameter's own Y displacement moved — a real array action with no
            // authored row spacing has nowhere to put a second row.
            let rows = if row_offset.abs() < 1e-9 { 1 } else { tile_count(dy, *row_offset) };
            if cols <= 1 && rows <= 1 {
                continue;
            }
            let col_spacing = if column_spacing.abs() < 1e-9 { 1.0 } else { column_spacing.abs() };
            let row_spacing = if row_offset.abs() < 1e-9 { 1.0 } else { row_offset.abs() };
            let col_step = Vec2::new(col_spacing * dx.signum(), 0.0);
            let row_step = Vec2::new(0.0, row_spacing * dy.signum());
            let mut handled: HashSet<Handle> = HashSet::new();
            for h in &a.selection {
                if !handled.insert(*h) || param_of.contains_key(h) {
                    continue;
                }
                if let Some(c) = copy_of(h) {
                    array_copies.insert(c, (col_step, cols, row_step, rows));
                    // `def_tags[h]` -- the SAME tag `copy_of` just used to find this very
                    // canonical copy -- stamped onto it as a REAL element tag below (if it
                    // doesn't already carry one) so every later, separate evaluation keeps
                    // finding this exact entity via `etag()` regardless of where it (or any
                    // stale duplicate sharing its tag) ends up sitting in `src.entities`'s own
                    // order -- see the stamping site's own comment for why pure positional
                    // correspondence, this crate's only other identity signal, breaks the
                    // moment an Array action changes the entity count.
                    if let Some(t) = def_tags.get(h) {
                        array_stable_id.insert(c, *t);
                    }
                }
            }
            continue;
        }
        let (mult, angle, frame, vertices): (f64, f64, &[Vec2], &[(Handle, Vec<i32>)]) = match &a.kind {
            ActionKind::Stretch { frame, vertices, multiplier, angle_offset } => (*multiplier, *angle_offset, frame, vertices),
            ActionKind::Move { multiplier, angle_offset } => (*multiplier, *angle_offset, &[], &[]),
            _ => continue,
        };
        // The two connections give the change in x and y.
        let comp = |i: usize| {
            a.connections.get(i).map_or(0.0, |(n, conn)| match (set.get(n), current(&m, values, *n)) {
                (Some(nv), Some(ov)) => delta(&ov, nv, conn),
                _ => 0.0,
            })
        };
        let mult = if mult == 0.0 { 1.0 } else { mult };
        let v = Vec2::new(comp(0), comp(1)).rotate(angle) * mult;
        if !(v.x.is_finite() && v.y.is_finite()) || (v.x == 0.0 && v.y == 0.0) {
            continue;
        }
        // Index this action's vertex lists by handle once, and skip handles already handled in
        // this action's selection, so a selection that repeats a handle does not re-scan the
        // vertex list and re-clone its index vector per occurrence (CWE-400).
        let vtx_by_handle: HashMap<Handle, &Vec<i32>> = vertices.iter().rev().map(|(vh, i)| (*vh, i)).collect();
        let mut handled: HashSet<Handle> = HashSet::new();
        for h in &a.selection {
            if !handled.insert(*h) {
                continue;
            }
            if let Some(node) = param_of.get(h) {
                // A parameter in the selection is carried along: its points in the frame. Which
                // points are in it is decided where the dynamic block has them (AutoCAD evaluates
                // the actions from the block itself, so a point another action has moved out of
                // the frame still follows).
                if set.contains_key(node) {
                    continue;
                }
                let Some(cur) = new.get(node).cloned().or_else(|| current(&m, values, *node)) else { continue };
                let home = current(&m, &BTreeMap::new(), *node);
                let shift = |p: Vec3, at: Option<Vec3>| {
                    if frame.is_empty() || in_frame(frame, at.unwrap_or(p).xy()) { p + v.to3(0.0) } else { p }
                };
                let moved = match (cur, home) {
                    (Val::Point(p), Some(Val::Point(h))) => Val::Point(shift(p, Some(h))),
                    (Val::Point(p), _) => Val::Point(shift(p, None)),
                    (Val::Points(b, e), Some(Val::Points(hb, he))) => Val::Points(shift(b, Some(hb)), shift(e, Some(he))),
                    (Val::Points(b, e), _) => Val::Points(shift(b, None), shift(e, None)),
                    (t, _) => t,
                };
                new.insert(*node, moved);
                continue;
            }
            let Some(c) = copy_of(h) else { continue };
            let idx = vtx_by_handle.get(h).map(|i| (*i).clone());
            moves.entry(c).or_default().push((idx, v));
        }
    }
    // Visibility states.
    let mut shown: HashMap<Handle, bool> = HashMap::new();
    for (node, v) in &new {
        let (Some(ParameterKind::Visibility { controlled, states, .. }), Val::Text(state)) =
            (m.parameters.iter().find(|p| p.node == *node).map(|p| &p.kind), v)
        else {
            continue;
        };
        let visible: HashSet<Handle> =
            states.iter().find(|s| s.name.eq_ignore_ascii_case(state)).map(|s| s.visible.iter().copied().collect()).unwrap_or_default();
        for h in controlled {
            shown.insert(*h, visible.contains(h));
        }
    }
    let shown_copy: HashMap<Handle, bool> = shown.iter().filter_map(|(dh, v)| copy_of(dh).map(|c| (c, *v))).collect();
    // The new anonymous block.
    let name = d.anonymous_block_name("*U");
    // AutoCAD's anonymous copies have no units of their own.
    let mut b =
        Block { name: name.clone(), anonymous: true, xref_path: None, array: None, units: 0, entities: crate::EntityStore::new(), ..(*src).clone() };
    let mut copies: HashMap<Handle, Handle> = HashMap::new();
    for e in src.entities.iter() {
        copies.insert(e.handle, d.new_handle());
    }
    // How far each attribute definition moves (block coordinates): the reference's attribute of
    // that tag moves with it, as AutoCAD moves it.
    let attrib_moves: HashMap<String, Vec2> = src
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::AttDef(ad) => {
                let v = moves.get(&e.handle).into_iter().flatten().fold(Vec2::ZERO, |acc, (_, v)| acc + *v);
                (v != Vec2::ZERO).then(|| (ad.tag.to_ascii_uppercase(), v))
            }
            _ => None,
        })
        .collect();
    // `src` may already hold several copies sharing the same element tag -- an earlier Array
    // evaluation's own grid, from a previous, separate apply call. When that same Array action
    // fires again this call (`array_copies` holds its canonical selected copy's own handle),
    // the grid is regenerated from scratch below from that one canonical copy, so every OTHER
    // same-tagged entity already in `src` is now-stale leftover from the earlier grid and must
    // be dropped here, or it would double up with the freshly regenerated copies (and, since
    // the recomputed column/row counts are the TOTAL from the parameter's own home position,
    // not an increment, simply keeping the old copies around would also be the wrong count).
    // When the Array action does NOT fire this call (its own connections untouched), no tag
    // lands in `array_tags` and every existing copy -- including any earlier grid -- passes
    // through this loop untouched below, same as before this fix.
    let src_tag_of: HashMap<Handle, i64> = src.entities.iter().filter_map(|e| etag(d, e).map(|t| (e.handle, t))).collect();
    let array_tags: HashSet<i64> = array_copies.keys().filter_map(|h| src_tag_of.get(h).copied()).collect();
    for e in src.entities.iter() {
        let Some(nh) = copies.get(&e.handle).copied() else { continue };
        if !array_copies.contains_key(&e.handle) && src_tag_of.get(&e.handle).is_some_and(|t| array_tags.contains(t)) {
            continue;
        }
        let mut c: Entity = (**e).clone();
        c.handle = nh;
        // The copy's own xdata names the copy, not its original (as the kept data below does).
        for t in &mut c.common.xdata {
            if t.code == 1005 && Handle::parse_hex(&t.value) == Some(e.handle) {
                t.value = nh.hex();
            }
        }
        if let Some(v) = shown_copy.get(&e.handle) {
            c.common.visible = *v;
        }
        for (idx, v) in moves.get(&e.handle).into_iter().flatten() {
            move_entity(&mut c, idx.as_deref(), *v);
        }
        for (pivot, ang) in rotations.get(&e.handle).into_iter().flatten() {
            c.kind.transform(&Mat3::rotate_about(*pivot, *ang));
        }
        for (pb, pe) in flips.get(&e.handle).into_iter().flatten() {
            c.kind.transform(&Mat3::mirror(*pb, *pe));
        }
        for (pivot, sx, sy) in scales.get(&e.handle).into_iter().flatten() {
            c.kind.transform(&Mat3::scale_about_xy(*pivot, *sx, *sy));
        }
        if let EntityKind::Hatch(h) = &mut c.kind {
            for l in &mut h.loops {
                l.sources = l.sources.iter().map(|s| copies.get(s).copied().unwrap_or(*s)).collect();
            }
        }
        // Give this object's own canonical copy a real, stable element tag (matching the exact
        // tag `copy_of` already used to find it via `def_tags`) the first time it's ever an
        // Array action's own selected copy, if it doesn't already carry a real one. Every extra
        // copy the array generates just below clones `c` (inheriting this same tag), and `c`
        // itself is always pushed to `b.entities` LAST among them (after its own extras), so a
        // future, separate evaluation's own `by_tag`/`src_by_tag` (last tag in iteration order
        // wins on a collision) keeps resolving back to this exact canonical copy regardless of
        // where any stale duplicate of it ends up sitting in `src.entities`'s own order by
        // then (see `array_stable_id`'s own doc comment for why pure position, this crate's
        // only other identity signal between the dynamic block's definition and a changed
        // reference's current block, breaks down the moment an Array action's own copies make
        // the two entity lists diverge in count).
        if array_copies.contains_key(&e.handle)
            && !src_tag_of.contains_key(&e.handle)
            && let Some(t) = array_stable_id.get(&e.handle)
        {
            c.common.xdata.push(tag(1001, ETAG));
            c.common.xdata.push(tag(1071, t.to_string()));
        }
        // Array action: `cols` × `rows` copies of this object in a real 2D grid (instead of
        // just `c` itself), `col_step`/`row_step` apart — made from `c` after every other
        // action's own move/rotate/flip/scale above, so an Array action composes with them
        // (see `ActionKind::Array`'s own doc comment, and `MAX_ARRAY_ACTION_COPIES` for the
        // hostile-input cap on the TOTAL grid regardless of how large `cols`/`rows` each are
        // individually — CWE-400). Keyed by `e.handle` (the source entity's own handle), the
        // same key `moves`/`rotations`/`flips`/`scales` already use.
        if let Some((col_step, cols, row_step, rows)) = array_copies.get(&e.handle) {
            let mut made = 0usize;
            'grid: for j in 0..*rows {
                for i in 0..*cols {
                    if i == 0 && j == 0 {
                        continue;
                    }
                    if made >= MAX_ARRAY_ACTION_COPIES.saturating_sub(1) {
                        break 'grid;
                    }
                    let mut extra = c.clone();
                    extra.handle = d.new_handle();
                    extra.kind.transform(&Mat3::translate(*col_step * i as f64 + *row_step * j as f64));
                    b.entities.push(extra);
                    made += 1;
                }
            }
        }
        b.entities.push(c);
    }
    refill_hatches(&mut b);
    let def_record = Some(record_handle(d, definition).unwrap_or_else(|| {
        let h = d.new_handle();
        let f = std::sync::Arc::make_mut(&mut d.foreign);
        f.targets.insert(h, ("BLOCK_RECORD".to_string(), definition.to_ascii_uppercase()));
        h
    }));
    let old = ins.block.clone();
    d.blocks.insert(name.clone(), std::sync::Arc::new(b));
    let f = std::sync::Arc::make_mut(&mut d.foreign);
    for (old_h, new_h) in &copies {
        if let Some(mut x) = f.entities.get(old_h).cloned() {
            for t in &mut x.xdata {
                if t.code == 1005 && Handle::parse_hex(&t.value) == Some(*old_h) {
                    t.value = new_h.hex();
                }
            }
            x.xdict = None;
            // Reactors within the block (an associative hatch's outline) follow to the copies;
            // ones outside it are not ours.
            x.reactors = x.reactors.iter().filter_map(|r| copies.get(r).copied()).collect();
            f.entities.insert(*new_h, x);
        }
    }
    if let Some(rec) = def_record {
        let xdata = vec![tag(1001, BTAG), tag(1070, "1"), tag(1005, rec.hex())];
        f.records.insert(("BLOCK_RECORD".into(), name.to_ascii_uppercase()), ForeignExtra { xdata, ..Default::default() });
    }
    // The block-to-drawing transform's linear part turns a block-coordinate move into the move of
    // the reference's attribute.
    let to_world = ins.transform(src.base.xy());
    let origin = to_world.apply(Vec2::ZERO);
    d.modify_entity(insert, |e| {
        if let EntityKind::Insert(i) = &mut e.kind {
            i.block = name.clone();
            for a in &mut i.attribs {
                if let Some(v) = attrib_moves.get(&a.tag.to_ascii_uppercase()) {
                    let w = to_world.apply(*v) - origin;
                    let mut k = EntityKind::Text(a.text.clone());
                    k.transform(&Mat3::translate(w));
                    if let EntityKind::Text(t) = k {
                        a.text = t;
                    }
                }
            }
        }
    })
    .map_err(|e| e.to_string())?;
    let was = current(&m, values, direct);
    record_values(d, insert, def_record, &m, &new, (direct, was.as_ref()));
    drop_if_unused(d, &old);
    Ok(())
}

/// Associative hatches of block `b` whose loop is one closed polyline of the block take its
/// outline again (it may have been stretched).
fn refill_hatches(b: &mut Block) {
    let outlines: HashMap<Handle, Vec<cadcraft_geom::PolyVertex>> = b
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::LwPolyline(pl) if pl.closed => Some((e.handle, pl.vertices.clone())),
            _ => None,
        })
        .collect();
    let hatches: Vec<Handle> = b.entities.iter().filter(|e| matches!(&e.kind, EntityKind::Hatch(h) if h.associative)).map(|e| e.handle).collect();
    for h in hatches {
        b.entities.modify(h, |e| {
            if let EntityKind::Hatch(hh) = &mut e.kind {
                for l in &mut hh.loops {
                    if let [s] = l.sources.as_slice()
                        && let Some(vs) = outlines.get(s)
                    {
                        l.vertices.clone_from(vs);
                    }
                }
            }
        });
    }
}

/// The value records of the references to the dynamic block whose record is `def_record` (from
/// any one of them, by graph id): AutoCAD's layout of each record, class ids included.
fn templates(d: &Drawing, def_record: Handle) -> HashMap<String, Vec<RawTag>> {
    let objects: HashMap<Handle, &ForeignObject> = d.foreign.objects.iter().map(|o| (o.handle, o)).collect();
    let mut out: HashMap<String, Vec<RawTag>> = HashMap::new();
    for rep in d.foreign.objects.iter().filter(|o| o.kind.eq_ignore_ascii_case("DICTIONARY")) {
        // A representation dictionary whose data names this dynamic block.
        let Some(rd) = entry(d, rep.handle, "AcDbRepData").and_then(|h| objects.get(&h)) else { continue };
        if !rd.tags.iter().any(|t| t.code == 340 && Handle::parse_hex(&t.value) == Some(def_record)) {
            continue;
        }
        let Some(values) = entry(d, rep.handle, "AppDataCache").and_then(|c| entry(d, c, "ACAD_ENHANCEDBLOCKDATA")) else { continue };
        for (k, h) in entries(d, values) {
            if let Some(x) = objects.get(&h).filter(|x| x.kind.eq_ignore_ascii_case("XRECORD")) {
                out.entry(k).or_insert_with(|| x.tags.clone());
            }
        }
    }
    out
}

/// A dictionary object `h` owned by `owner` with `entries`.
fn dictionary(h: Handle, owner: Handle, entries: &[(&str, Handle)]) -> ForeignObject {
    let mut tags = vec![tag(5, h.hex()), tag(330, owner.hex()), tag(100, "AcDbDictionary"), tag(280, "1"), tag(281, "1")];
    for (k, v) in entries {
        tags.push(tag(3, *k));
        tags.push(tag(360, v.hex()));
    }
    ForeignObject { handle: h, kind: "DICTIONARY".into(), tags, native_dwg: None }
}

/// `tags` (a template's groups) as new record `h` owned by `owner`: the template's handle, owner
/// and reactors are not ours (inside reactor brackets, 102, everything goes).
fn own(mut tags: Vec<RawTag>, h: Handle, owner: Handle) -> Vec<RawTag> {
    let mut inside = false;
    tags.retain(|t| {
        if t.code == 102 {
            inside = t.value.starts_with('{');
            return false;
        }
        !(inside || t.code == 5 || t.code == 330)
    });
    let at = tags.iter().position(|t| t.code == 100).unwrap_or(0);
    tags.insert(at, tag(330, owner.hex()));
    tags.insert(0, tag(5, h.hex()));
    tags
}

/// Record values `set` (by parameter graph id) in `insert`'s representation data, and the direct
/// change (of parameter `direct`, from value `old`) in its history, creating them when the reference has none. A
/// new reference's data gets a record for everything other references of the dynamic block have
/// (AutoCAD keeps one for each parameter and stretch action), with its own values; with no other
/// reference to copy, a changed value gets a minimal record.
fn record_values(
    d: &mut Drawing,
    insert: Handle,
    def_record: Option<Handle>,
    m: &DynamicBlock,
    set: &BTreeMap<i32, Val>,
    (direct, old): (i32, Option<&Val>),
) {
    let xdict = d.foreign.entities.get(&insert).and_then(|x| x.xdict);
    let rep = xdict.and_then(|x| entry(d, x, "AcDbBlockRepresentation"));
    let cache = rep.and_then(|r| entry(d, r, "AppDataCache"));
    let data = cache.and_then(|c| entry(d, c, "ACAD_ENHANCEDBLOCKDATA"));
    let templates = def_record.map(|r| templates(d, r)).unwrap_or_default();
    let param = |node: i32| m.parameters.iter().find(|p| p.node == node).map(|p| &p.kind);
    let at = |node: i32| match param(node) {
        Some(
            ParameterKind::Visibility { at, .. }
            | ParameterKind::Lookup { at, .. }
            | ParameterKind::Point { at, .. }
            | ParameterKind::BasePoint { at },
        ) => *at,
        _ => Vec3::ZERO,
    };
    let mut objects: Vec<ForeignObject> = Vec::new();
    let mut fresh: Vec<(String, Vec<RawTag>)> = Vec::new();
    let (cache, data) = match (cache, data) {
        (Some(c), Some(h)) => (c, h),
        _ => {
            // Create the representation: reference xdict ▸ AcDbBlockRepresentation ▸ AcDbRepData
            // (the dynamic block's record) and AppDataCache ▸ ACAD_ENHANCEDBLOCKDATA.
            let Some(rec) = def_record else { return };
            let xd = xdict.unwrap_or_else(|| d.new_handle());
            let (rep, rd, cache, data) = (d.new_handle(), d.new_handle(), d.new_handle(), d.new_handle());
            objects.push(dictionary(rep, xd, &[("AcDbRepData", rd), ("AppDataCache", cache)]));
            objects.push(ForeignObject {
                handle: rd,
                kind: "ACDB_BLOCKREPRESENTATION_DATA".into(),
                tags: vec![tag(5, rd.hex()), tag(330, rep.hex()), tag(100, "AcDbBlockRepresentationData"), tag(70, "1"), tag(340, rec.hex())],
                native_dwg: None,
            });
            objects.push(dictionary(cache, rep, &[("ACAD_ENHANCEDBLOCKDATA", data)]));
            objects.push(dictionary(data, cache, &[]));
            // Every record the other references have, with this reference's values: its
            // parameters' positions and defaults (lookups as Properties shows them); action
            // records as they are.
            let lookups: HashMap<String, String> = super::custom_properties(d, insert)
                .map(|(_, ps)| ps.into_iter().map(|p| (p.name.to_ascii_uppercase(), p.value)).collect())
                .unwrap_or_default();
            let mut keys: Vec<&String> = templates.keys().collect();
            keys.sort();
            for k in keys {
                let (Ok(node), Some(t)) = (k.parse::<i32>(), templates.get(k)) else { continue };
                let mut tags = t.clone();
                match param(node) {
                    Some(ParameterKind::Visibility { .. } | ParameterKind::Point { .. } | ParameterKind::BasePoint { .. }) => {
                        write_value(&mut tags, &Val::Point(at(node)));
                    }
                    Some(ParameterKind::Lookup { label, .. }) => {
                        write_value(&mut tags, &Val::Point(at(node)));
                        if let Some(v) = lookups.get(&label.to_ascii_uppercase()) {
                            write_value(&mut tags, &Val::Text(v.clone()));
                        }
                    }
                    _ => {}
                }
                if let Some(v) = current(m, &BTreeMap::new(), node) {
                    write_value(&mut tags, &v);
                }
                fresh.push((k.clone(), tags));
            }
            let f = std::sync::Arc::make_mut(&mut d.foreign);
            match f.objects.iter_mut().find(|o| Some(o.handle) == xdict) {
                Some(x) => {
                    x.tags.push(tag(3, "AcDbBlockRepresentation"));
                    x.tags.push(tag(360, rep.hex()));
                }
                None => {
                    objects.push(dictionary(xd, insert, &[("AcDbBlockRepresentation", rep)]));
                    f.entities.entry(insert).or_default().xdict = Some(xd);
                }
            }
            (cache, data)
        }
    };
    let existing: HashMap<String, Handle> = match objects.iter().find(|o| o.handle == data) {
        Some(_) => HashMap::new(),
        None => entries(d, data).into_iter().collect(),
    };
    let mut add: Vec<(String, Handle)> = Vec::new();
    for (key, mut tags) in fresh {
        if let Some(v) = key.parse::<i32>().ok().and_then(|n| set.get(&n)) {
            write_value(&mut tags, v);
        }
        let h = d.new_handle();
        objects.push(ForeignObject { handle: h, kind: "XRECORD".into(), tags: own(tags, h, data), native_dwg: None });
        add.push((key, h));
    }
    for (node, v) in set {
        let key = node.to_string();
        if add.iter().any(|(k, _)| *k == key) {
            continue;
        }
        match existing.get(&key) {
            Some(h) => {
                let f = std::sync::Arc::make_mut(&mut d.foreign);
                if let Some(x) = f.objects.iter_mut().find(|o| o.handle == *h) {
                    write_value(&mut x.tags, v);
                }
            }
            None => {
                let h = d.new_handle();
                let mut tags = templates.get(&key).cloned().unwrap_or_else(|| {
                    let p = at(*node);
                    vec![tag(100, "AcDbXrecord"), tag(280, "1"), tag(10, p.x.to_string()), tag(20, p.y.to_string()), tag(30, p.z.to_string())]
                });
                write_value(&mut tags, v);
                objects.push(ForeignObject { handle: h, kind: "XRECORD".into(), tags: own(tags, h, data), native_dwg: None });
                add.push((key, h));
            }
        }
    }
    // The history: AutoCAD replays it over the dynamic block (when the block is redefined), so
    // it must say what was done to this reference.
    let history = entry(d, cache, "ACAD_ENHANCEDBLOCKHISTORY").filter(|h| d.foreign.objects.iter().any(|o| o.handle == *h));
    let mut new_history = None;
    if let (Some(v), Some(p)) = (set.get(&direct), m.parameters.iter().find(|p| p.node == direct)) {
        match history {
            Some(h) => {
                let f = std::sync::Arc::make_mut(&mut d.foreign);
                if let Some(x) = f.objects.iter_mut().find(|o| o.handle == h) {
                    write_history(&mut x.tags, p, old, v);
                }
            }
            None => {
                let h = d.new_handle();
                let mut tags = vec![tag(5, h.hex()), tag(330, cache.hex()), tag(100, "AcDbXrecord"), tag(280, "1"), tag(1070, "3")];
                write_history(&mut tags, p, old, v);
                objects.push(ForeignObject { handle: h, kind: "XRECORD".into(), tags, native_dwg: None });
                new_history = Some(h);
            }
        }
    }
    let f = std::sync::Arc::make_mut(&mut d.foreign);
    f.objects.extend(objects);
    if let Some(x) = f.objects.iter_mut().find(|o| o.handle == data) {
        for (k, h) in add {
            x.tags.push(tag(3, k));
            x.tags.push(tag(360, h.hex()));
        }
    }
    if let (Some(h), Some(x)) = (new_history, f.objects.iter_mut().find(|o| o.handle == cache)) {
        x.tags.push(tag(3, "ACAD_ENHANCEDBLOCKHISTORY"));
        x.tags.push(tag(360, h.hex()));
    }
}

/// Record the direct change of parameter `p` to `v` in a reference's history (groups `tags`):
/// after its header (`280 1`, `1070 3`), an entry per change: `1071` the id, `300` what, then
/// the value. A visibility state or lookup value goes by the property's name (`1` the text), as
/// does a distance (`40`, in block units: typed in Properties, it replaces its grips' drags); a
/// position as the drag of its grip, `GRIPLOC` with how far it is from where the dynamic block
/// has it (`11/21/31`), when the change moves it (from `old`). An entry for the same id is
/// replaced; a grip back in its place has none.
fn write_history(tags: &mut Vec<RawTag>, p: &super::Parameter, old: Option<&Val>, v: &Val) {
    let grip = |id: i32, moved: Vec3| {
        let home = moved.x.abs() < 1e-9 && moved.y.abs() < 1e-9 && moved.z.abs() < 1e-9;
        let e = vec![
            tag(1071, id.to_string()),
            tag(300, "GRIPLOC"),
            tag(11, moved.x.to_string()),
            tag(21, moved.y.to_string()),
            tag(31, moved.z.to_string()),
        ];
        (id, if home { Vec::new() } else { e })
    };
    // Each grip with where it was, where it is and where the dynamic block has it.
    let grips = |places: &[(Vec3, Vec3, Vec3)]| -> Vec<(i32, Vec<RawTag>)> {
        p.grips
            .iter()
            .zip(places)
            .filter(|(g, (was, is, _))| **g != 0 && (*was - *is).len() > 1e-9)
            .map(|(g, (_, is, home))| grip(*g, *is - *home))
            .collect()
    };
    let was = match old {
        Some(Val::Point(q)) => Some(*q),
        _ => None,
    };
    let changes: Vec<(i32, Vec<RawTag>)> = match (&p.kind, v) {
        (ParameterKind::Visibility { label, .. } | ParameterKind::Lookup { label, .. } | ParameterKind::Flip { label, .. }, Val::Text(t)) => {
            vec![(p.node, vec![tag(1071, p.node.to_string()), tag(300, label.clone()), tag(1, t.clone())])]
        }
        (ParameterKind::Linear { label, .. }, Val::Points(b, e)) => {
            let mut c: Vec<(i32, Vec<RawTag>)> = p.grips.iter().filter(|g| **g != 0).map(|g| (*g, Vec::new())).collect();
            c.push((p.node, vec![tag(1071, p.node.to_string()), tag(300, label.clone()), tag(40, (*e - *b).len().to_string())]));
            c
        }
        (ParameterKind::Point { at, .. }, Val::Point(q)) => grips(&[(was.unwrap_or(*at), *q, *at)]),
        (ParameterKind::Rotation { label, .. }, Val::Points(b, e)) => {
            let mut c: Vec<(i32, Vec<RawTag>)> = p.grips.iter().filter(|g| **g != 0).map(|g| (*g, Vec::new())).collect();
            let angle = (*e - *b).xy();
            let angle = angle.y.atan2(angle.x);
            c.push((p.node, vec![tag(1071, p.node.to_string()), tag(300, label.clone()), tag(40, angle.to_string())]));
            c
        }
        _ => return,
    };
    // The header, then the entries (each from its 1071).
    let start = tags.iter().position(|t| t.code == 1071).unwrap_or(tags.len());
    let mut entries: Vec<Vec<RawTag>> = Vec::new();
    for t in tags.drain(start..) {
        if t.code == 1071 || entries.is_empty() {
            entries.push(Vec::new());
        }
        if let Some(e) = entries.last_mut() {
            e.push(t);
        }
    }
    let id = |e: &[RawTag]| e.first().filter(|t| t.code == 1071).and_then(|t| t.value.trim().parse::<i32>().ok());
    entries.retain(|e| !changes.iter().any(|(c, _)| id(e) == Some(*c)));
    entries.extend(changes.into_iter().map(|(_, e)| e).filter(|e| !e.is_empty()));
    tags.extend(entries.into_iter().flatten());
}

/// Write value `v` into a value record's groups: its text (group 1), or its points in order over
/// the record's points (10/20/30), adding them when it has fewer.
fn write_value(tags: &mut Vec<RawTag>, v: &Val) {
    let points: Vec<Vec3> = match v {
        Val::Text(t) => {
            match tags.iter_mut().find(|x| x.code == 1) {
                Some(x) => x.value.clone_from(t),
                None => tags.push(tag(1, t.clone())),
            }
            return;
        }
        Val::Point(p) => vec![*p],
        Val::Points(b, e) => vec![*b, *e],
    };
    for (i, p) in points.iter().enumerate() {
        // The i-th point's groups, else new ones before any text.
        let find = |tags: &[RawTag], code: i32, n: usize| tags.iter().enumerate().filter(|(_, t)| t.code == code).nth(n).map(|(j, _)| j);
        match (find(tags, 10, i), find(tags, 20, i)) {
            (Some(jx), Some(jy)) => {
                if let Some(t) = tags.get_mut(jx) {
                    t.value = p.x.to_string();
                }
                if let Some(t) = tags.get_mut(jy) {
                    t.value = p.y.to_string();
                }
                if let Some(t) = find(tags, 30, i).and_then(|jz| tags.get_mut(jz)) {
                    t.value = p.z.to_string();
                }
            }
            _ => {
                let at = tags.iter().position(|t| t.code == 1).unwrap_or(tags.len());
                tags.splice(at..at, [tag(10, p.x.to_string()), tag(20, p.y.to_string()), tag(30, p.z.to_string())]);
            }
        }
    }
}

/// Remove anonymous block `name` when nothing refers to it any more (the block a changed
/// reference used to show), with the data kept for its record.
fn drop_if_unused(d: &mut Drawing, name: &str) {
    if !name.starts_with('*') {
        return;
    }
    let refers = |e: &Entity| matches!(&e.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case(name));
    let used = d.model.iter().any(|e| refers(e))
        || d.layouts.iter().any(|l| l.entities.iter().any(|e| refers(e)))
        || d.blocks.values().any(|b| b.entities.iter().any(|e| refers(e)));
    if used {
        return;
    }
    if let Some(b) = d.blocks.remove(name) {
        let f = std::sync::Arc::make_mut(&mut d.foreign);
        f.records.remove(&("BLOCK_RECORD".to_string(), name.to_ascii_uppercase()));
        f.records.remove(&("BLOCK".to_string(), name.to_ascii_uppercase()));
        for e in b.entities.iter() {
            f.entities.remove(&e.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Insert;

    fn tagged(h: u64, tag_value: Option<&str>) -> Entity {
        let mut e = Entity::new(Handle(h), EntityKind::Line(crate::Line { a: Vec3::ZERO, b: Vec3::ZERO }));
        if let Some(v) = tag_value {
            e.common.xdata = vec![tag(1001, ETAG), tag(1071, v)];
        }
        e
    }

    #[test]
    fn element_tags_are_read_from_the_entitys_own_xdata() {
        let d = Drawing::new_imperial();
        let mut def = Block::new("DEF");
        def.entities.push(tagged(1, Some("10")));
        def.entities.push(tagged(2, Some("20")));
        let mut anon = Block::new("*U1");
        // Reordered, and the first object left out.
        anon.entities.push(tagged(5, Some("20")));
        anon.entities.push(tagged(6, None));
        assert_eq!(by_tag(&d, &def), vec![(10, Handle(1)), (20, Handle(2))]);
        assert_eq!(by_tag(&d, &anon), vec![(20, Handle(5)), (1_000_001, Handle(6))]);
    }

    // Polar and Xy fixtures: author.rs doesn't write these kinds yet (only the reader does, F3),
    // so the graph is built by hand here exactly as `dynblock.rs`'s own `grip_ids`/`parameter`
    // readers expect it (the same shape `author.rs`'s private `parameter_object` writes for
    // Linear, just with the Polar/Xy section and group codes `dynblock.rs`'s `parameter()` reads).

    fn pt(code: i32, p: Vec3) -> Vec<RawTag> {
        vec![tag(code, p.x.to_string()), tag(code + 10, p.y.to_string()), tag(code + 20, p.z.to_string())]
    }

    /// A Polar or Xy parameter member (graph id 1), base/end grip ids 0 then 11 (mirroring
    /// Rotation's own "no base grip, only the one draggable point" layout).
    fn two_point_param(handle: Handle, owner: Handle, element: &str, kind: &str, section: &str, base: Vec3, end: Vec3, label: &str) -> ForeignObject {
        let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
        tags.push(tag(100, "AcDbEvalExpr"));
        tags.push(tag(90, "1"));
        tags.push(tag(100, "AcDbBlockElement"));
        tags.push(tag(300, element));
        tags.push(tag(100, "AcDbBlockParameter"));
        tags.push(tag(280, "1")); // shown in the Properties palette
        tags.push(tag(100, "AcDbBlock2PtParameter"));
        tags.extend(pt(1010, base));
        tags.extend(pt(1011, end));
        tags.push(tag(170, "2"));
        tags.push(tag(91, "0")); // no base grip
        tags.push(tag(91, "11")); // the one draggable point's grip id
        tags.push(tag(100, section));
        tags.push(tag(305, label));
        tags.push(tag(306, ""));
        ForeignObject { handle, kind: kind.into(), tags, native_dwg: None }
    }

    /// A drawing with block "B" (no entities of its own) carrying one hand-authored Polar or Xy
    /// parameter, and a reference to it.
    fn fixture_with_param(element: &str, kind: &str, section: &str, base: Vec3, end: Vec3, label: &str) -> (Drawing, Handle) {
        let mut d = Drawing::new_imperial();
        d.blocks.insert("B".into(), std::sync::Arc::new(Block::new("B")));
        let ins = Insert {
            block: "B".into(),
            insert: Vec3::ZERO,
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: Vec::new(),
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        };
        let r = d.add(&crate::Space::Model, crate::Common::default(), EntityKind::Insert(ins)).expect("insert added");
        let key: crate::foreign::ForeignKey = ("BLOCK_RECORD".to_string(), "B".to_string());
        let record_handle = d.new_handle();
        let graph = d.new_handle();
        let xdict = d.new_handle();
        let param_h = d.new_handle();
        let param_obj = two_point_param(param_h, graph, element, kind, section, base, end, label);
        let graph_obj = ForeignObject {
            handle: graph,
            kind: "ACAD_EVALUATION_GRAPH".into(),
            tags: vec![tag(5, graph.hex()), tag(330, xdict.hex()), tag(100, "AcDbEvalGraph"), tag(360, param_h.hex())],
            native_dwg: None,
        };
        let dict_obj = ForeignObject {
            handle: xdict,
            kind: "DICTIONARY".into(),
            tags: vec![
                tag(5, xdict.hex()),
                tag(330, record_handle.hex()),
                tag(100, "AcDbDictionary"),
                tag(280, "1"),
                tag(281, "1"),
                tag(3, "ACAD_ENHANCEDBLOCK"),
                tag(360, graph.hex()),
            ],
            native_dwg: None,
        };
        let f = std::sync::Arc::make_mut(&mut d.foreign);
        f.targets.insert(record_handle, key.clone());
        f.objects.extend([param_obj, graph_obj, dict_obj]);
        f.records.entry(key).or_default().xdict = Some(xdict);
        (d, r)
    }

    /// A BasePoint parameter member (graph id 1), one point, grip id 93.
    fn one_point_param(handle: Handle, owner: Handle, at: Vec3) -> ForeignObject {
        let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
        tags.push(tag(100, "AcDbEvalExpr"));
        tags.push(tag(90, "1"));
        tags.push(tag(100, "AcDbBlockElement"));
        tags.push(tag(300, "BasePoint1"));
        tags.push(tag(100, "AcDbBlockParameter"));
        tags.push(tag(280, "0")); // no Properties entry, confirmed real behaviour
        tags.push(tag(100, "AcDbBlock1PtParameter"));
        tags.extend(pt(1010, at));
        tags.push(tag(93, "11")); // the grip's id
        ForeignObject { handle, kind: "BLOCKBASEPOINTPARAMETER".into(), tags, native_dwg: None }
    }

    /// A drawing with block "B" (no entities of its own) carrying one hand-authored BasePoint
    /// parameter, and a reference to it (same fixture shape as `fixture_with_param`, just for a
    /// one-point parameter: `author.rs` doesn't write BasePoint yet, only the reader does).
    fn basepoint_fixture() -> (Drawing, Handle) {
        let mut d = Drawing::new_imperial();
        d.blocks.insert("B".into(), std::sync::Arc::new(Block::new("B")));
        let ins = Insert {
            block: "B".into(),
            insert: Vec3::ZERO,
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: Vec::new(),
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        };
        let r = d.add(&crate::Space::Model, crate::Common::default(), EntityKind::Insert(ins)).expect("insert added");
        let key: crate::foreign::ForeignKey = ("BLOCK_RECORD".to_string(), "B".to_string());
        let record_handle = d.new_handle();
        let graph = d.new_handle();
        let xdict = d.new_handle();
        let param_h = d.new_handle();
        let param_obj = one_point_param(param_h, graph, Vec3::new(2.0, 3.0, 0.0));
        let graph_obj = ForeignObject {
            handle: graph,
            kind: "ACAD_EVALUATION_GRAPH".into(),
            tags: vec![tag(5, graph.hex()), tag(330, xdict.hex()), tag(100, "AcDbEvalGraph"), tag(360, param_h.hex())],
            native_dwg: None,
        };
        let dict_obj = ForeignObject {
            handle: xdict,
            kind: "DICTIONARY".into(),
            tags: vec![
                tag(5, xdict.hex()),
                tag(330, record_handle.hex()),
                tag(100, "AcDbDictionary"),
                tag(280, "1"),
                tag(281, "1"),
                tag(3, "ACAD_ENHANCEDBLOCK"),
                tag(360, graph.hex()),
            ],
            native_dwg: None,
        };
        let f = std::sync::Arc::make_mut(&mut d.foreign);
        f.targets.insert(record_handle, key.clone());
        f.objects.extend([param_obj, graph_obj, dict_obj]);
        f.records.entry(key).or_default().xdict = Some(xdict);
        (d, r)
    }

    #[test]
    fn basepoint_parameter_has_no_label_but_shows_a_point_grip() {
        let (d, r) = basepoint_fixture();
        // Confirmed real-AutoCAD behaviour (see `ParameterKind::BasePoint`'s own doc comment):
        // no Properties-palette entry at all, unlike every other parameter with a grip.
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        assert!(props.is_empty(), "BasePoint shows no custom property");
        let g = super::super::grips(&d, r);
        let grip = g.iter().find(|g| g.node == 1).expect("the base point grip is shown");
        assert_eq!(grip.part, super::super::GripPart::At);
        assert_eq!(grip.shape, super::super::GripShape::Point);
        assert_eq!((grip.at.x, grip.at.y), (2.0, 3.0));
        assert!(grip.property.is_empty());
    }

    #[test]
    fn dragging_a_basepoint_grip_moves_the_base_point() {
        let (mut d, r) = basepoint_fixture();
        let g = super::super::grips(&d, r);
        let node = g.iter().find(|g| g.node == 1).expect("the base point grip is shown").node;
        drag_grip(&mut d, r, node, super::super::GripPart::At, Vec2::new(5.0, 7.0)).expect("the grip can be dragged");
        let r2 = reference(&d, r).expect("still a reference");
        let Some(Value::Point { at }) = r2.values.get(&node) else { panic!("expected a recorded point value") };
        assert_eq!((at.x, at.y), (5.0, 7.0));
    }

    fn polar_fixture() -> (Drawing, Handle) {
        fixture_with_param(
            "Polar1",
            "BLOCKPOLARPARAMETER",
            "AcDbBlockPolarParameter",
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(4.0, 1.0, 0.0),
            "Distance1",
        )
    }

    fn xy_fixture() -> (Drawing, Handle) {
        fixture_with_param("XY1", "BLOCKXYPARAMETER", "AcDbBlockXYParameter", Vec3::new(1.0, 1.0, 0.0), Vec3::new(4.0, 5.0, 0.0), "Position1")
    }

    #[test]
    fn polar_parameter_has_an_end_grip_and_distance_angle_properties() {
        let (d, r) = polar_fixture();
        let g = super::super::grips(&d, r);
        let end = g.iter().find(|g| g.node == 1 && g.part == super::super::GripPart::End).expect("the polar grip is shown");
        assert_eq!((end.at.x, end.at.y), (4.0, 1.0));
        assert_eq!(end.shape, super::super::GripShape::Linear);

        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        let dist = props.iter().find(|p| p.name == "Distance1").expect("Distance1 property");
        assert_eq!(dist.value, "3.0000");
        let angle = props.iter().find(|p| p.name == "Distance1 Angle").expect("Distance1 Angle property");
        assert_eq!(angle.value, "0.0000");
    }

    #[test]
    fn dragging_a_polar_grip_changes_its_distance_and_angle_together() {
        let (mut d, r) = polar_fixture();
        drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(1.0, 5.0)).expect("the grip can be dragged");
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        let dist = props.iter().find(|p| p.name == "Distance1").expect("Distance1 property");
        assert_eq!(dist.value, "4.0000");
        let angle = props.iter().find(|p| p.name == "Distance1 Angle").expect("Distance1 Angle property");
        assert_eq!(angle.value, "90.0000");
    }

    #[test]
    fn set_property_changes_a_polar_distance_and_angle_independently() {
        let (mut d, r) = polar_fixture();
        set_property(&mut d, r, "Distance1", "6").expect("the distance can be set");
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        assert_eq!(props.iter().find(|p| p.name == "Distance1").unwrap().value, "6.0000");
        assert_eq!(props.iter().find(|p| p.name == "Distance1 Angle").unwrap().value, "0.0000");

        set_property(&mut d, r, "Distance1 Angle", "90").expect("the angle can be set");
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        let dist = props.iter().find(|p| p.name == "Distance1").unwrap().value.parse::<f64>().unwrap();
        assert!((dist - 6.0).abs() < 1e-6, "{dist}");
        assert_eq!(props.iter().find(|p| p.name == "Distance1 Angle").unwrap().value, "90.0000");
    }

    #[test]
    fn xy_parameter_has_one_position_grip_and_x_y_properties() {
        let (d, r) = xy_fixture();
        let g = super::super::grips(&d, r);
        assert_eq!(g.iter().filter(|g| g.node == 1).count(), 1, "one combined grip, not two");
        let at = g.iter().find(|g| g.node == 1).expect("the xy grip is shown");
        assert_eq!(at.part, super::super::GripPart::End);
        assert_eq!(at.shape, super::super::GripShape::Point);
        assert_eq!((at.at.x, at.at.y), (4.0, 5.0));

        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        assert_eq!(props.iter().find(|p| p.name == "Position1 X").unwrap().value, "3.0000");
        assert_eq!(props.iter().find(|p| p.name == "Position1 Y").unwrap().value, "4.0000");
    }

    #[test]
    fn dragging_an_xy_grip_moves_both_coordinates_at_once() {
        let (mut d, r) = xy_fixture();
        drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(2.0, 2.0)).expect("the grip can be dragged");
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        assert_eq!(props.iter().find(|p| p.name == "Position1 X").unwrap().value, "1.0000");
        assert_eq!(props.iter().find(|p| p.name == "Position1 Y").unwrap().value, "1.0000");
    }

    #[test]
    fn set_property_changes_an_xy_position_independently() {
        let (mut d, r) = xy_fixture();
        set_property(&mut d, r, "Position1 X", "10").expect("the x position can be set");
        let (_, props) = super::super::custom_properties(&d, r).expect("a dynamic block reference");
        assert_eq!(props.iter().find(|p| p.name == "Position1 X").unwrap().value, "10.0000");
        assert_eq!(props.iter().find(|p| p.name == "Position1 Y").unwrap().value, "4.0000");
    }

    /// A polar stretch action object (graph id `node`), hand-authored exactly as `dynblock.rs`'s
    /// own `polar_stretch()` reader expects (no real `BLOCKPOLARSTRETCHACTION` sample was
    /// available on this machine, see `ActionKind::PolarStretch`'s own doc comment): `AcDbBlockAction`'s
    /// selection and "at" point, `AcDbBlockActionWithBasePt`'s own base point, then two
    /// `EndXDelta`/`EndYDelta` connections (the same convention a real `BLOCKSTRETCHACTION`
    /// uses, see `author.rs`'s own `author_linear_stretch`) to the connected Polar parameter's
    /// own graph id.
    fn polar_stretch_action_obj(
        handle: Handle,
        owner: Handle,
        node: i32,
        selection: &[Handle],
        base: Vec3,
        conn_node: i32,
        multiplier: f64,
        angle_offset: f64,
    ) -> ForeignObject {
        let mut tags = vec![tag(5, handle.hex()), tag(330, owner.hex())];
        tags.push(tag(100, "AcDbEvalExpr"));
        tags.push(tag(90, node.to_string()));
        tags.push(tag(100, "AcDbBlockElement"));
        tags.push(tag(300, "PolarStretch1"));
        tags.push(tag(100, "AcDbBlockAction"));
        tags.push(tag(70, "1"));
        tags.push(tag(71, selection.len().to_string()));
        for h in selection {
            tags.push(tag(330, h.hex()));
        }
        tags.extend(pt(1010, Vec3::ZERO));
        tags.push(tag(100, "AcDbBlockActionWithBasePt"));
        tags.extend(pt(1011, base));
        tags.push(tag(100, "AcDbBlockPolarStretchAction"));
        tags.push(tag(92, conn_node.to_string()));
        tags.push(tag(301, "EndXDelta"));
        tags.push(tag(93, conn_node.to_string()));
        tags.push(tag(302, "EndYDelta"));
        tags.push(tag(72, "0")); // no frame: this fixture moves the whole selected entity
        tags.push(tag(73, "0")); // no listed vertices either
        tags.push(tag(140, multiplier.to_string()));
        tags.push(tag(141, angle_offset.to_string()));
        ForeignObject { handle, kind: "BLOCKPOLARSTRETCHACTION".into(), tags, native_dwg: None }
    }

    /// A drawing with block "B" holding one `Line` entity, a Polar parameter (graph id 1) and a
    /// PolarStretch action (graph id 2) connected to it and selecting the line, plus a reference.
    /// `pivot` is the action's own base point (independent of the Polar parameter's own base),
    /// proving the pivot used for rotation is the action's, not the parameter's.
    fn polar_stretch_fixture(
        pivot: Vec3,
        polar_base: Vec3,
        polar_end: Vec3,
        line: crate::Line,
        multiplier: f64,
        angle_offset: f64,
    ) -> (Drawing, Handle) {
        let mut d = Drawing::new_imperial();
        let line_handle = d.new_handle();
        let mut b = Block::new("B");
        b.entities.push(Entity::new(line_handle, EntityKind::Line(line)));
        d.blocks.insert("B".into(), std::sync::Arc::new(b));
        let ins = Insert {
            block: "B".into(),
            insert: Vec3::ZERO,
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: Vec::new(),
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        };
        let r = d.add(&crate::Space::Model, crate::Common::default(), EntityKind::Insert(ins)).expect("insert added");
        let key: crate::foreign::ForeignKey = ("BLOCK_RECORD".to_string(), "B".to_string());
        let record_handle = d.new_handle();
        let graph = d.new_handle();
        let xdict = d.new_handle();
        let param_h = d.new_handle();
        let action_h = d.new_handle();
        let param_obj =
            two_point_param(param_h, graph, "Polar1", "BLOCKPOLARPARAMETER", "AcDbBlockPolarParameter", polar_base, polar_end, "Distance1");
        let action_obj = polar_stretch_action_obj(action_h, graph, 2, &[line_handle], pivot, 1, multiplier, angle_offset);
        let graph_obj = ForeignObject {
            handle: graph,
            kind: "ACAD_EVALUATION_GRAPH".into(),
            tags: vec![tag(5, graph.hex()), tag(330, xdict.hex()), tag(100, "AcDbEvalGraph"), tag(360, param_h.hex()), tag(360, action_h.hex())],
            native_dwg: None,
        };
        let dict_obj = ForeignObject {
            handle: xdict,
            kind: "DICTIONARY".into(),
            tags: vec![
                tag(5, xdict.hex()),
                tag(330, record_handle.hex()),
                tag(100, "AcDbDictionary"),
                tag(280, "1"),
                tag(281, "1"),
                tag(3, "ACAD_ENHANCEDBLOCK"),
                tag(360, graph.hex()),
            ],
            native_dwg: None,
        };
        let f = std::sync::Arc::make_mut(&mut d.foreign);
        f.targets.insert(record_handle, key.clone());
        f.objects.extend([param_obj, action_obj, graph_obj, dict_obj]);
        f.records.entry(key).or_default().xdict = Some(xdict);
        (d, r)
    }

    /// The reference's current line (its new anonymous block's only entity), after a change.
    fn current_line(d: &Drawing, r: Handle) -> crate::Line {
        let EntityKind::Insert(ins) = &d.entity(r).expect("the reference still exists").kind else { panic!("not an insert") };
        let blk = d.block(&ins.block).expect("the reference's current block exists");
        let EntityKind::Line(l) = &blk.entities.iter().next().expect("one entity").kind else { panic!("not a line") };
        l.clone()
    }

    /// Dragging a Polar parameter's end grip through a PolarStretch action both moves and turns
    /// the selected object: this is the real transform-on-value-change behaviour that used to be
    /// a dead `_ => continue` match arm (see `docs/gaps.md`'s F3 row).
    #[test]
    fn polar_stretch_action_moves_and_rotates_its_selection() {
        let pivot = Vec3::new(5.0, 5.0, 0.0);
        let polar_base = Vec3::new(1.0, 1.0, 0.0);
        let polar_end = Vec3::new(4.0, 1.0, 0.0); // distance 3, angle 0
        let line = crate::Line { a: Vec3::new(2.0, 2.0, 0.0), b: Vec3::new(3.0, 2.0, 0.0) };
        let (mut d, r) = polar_stretch_fixture(pivot, polar_base, polar_end, line, 1.0, 0.0);
        // Same distance (3), turned 90 degrees: the end grip moves from (4,1) to (1,4).
        drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(1.0, 4.0)).expect("the polar grip can be dragged");
        let l = current_line(&d, r);
        // The move component (EndXDelta/EndYDelta = -3, 3) translates first, then the whole
        // selection turns 90 degrees about the action's own pivot (5,5): (2,2)->(-1,5)->(5,-1);
        // (3,2)->(0,5)->(5,0).
        assert!((l.a.x - 5.0).abs() < 1e-6 && (l.a.y - -1.0).abs() < 1e-6, "{:?}", l.a);
        assert!((l.b.x - 5.0).abs() < 1e-6 && (l.b.y - 0.0).abs() < 1e-6, "{:?}", l.b);
    }

    /// With no angle change (the grip dragged straight out along the same direction, only the
    /// distance changing), the selection moves but does not turn.
    #[test]
    fn polar_stretch_action_with_no_angle_change_only_moves() {
        let pivot = Vec3::new(5.0, 5.0, 0.0);
        let polar_base = Vec3::new(1.0, 1.0, 0.0);
        let polar_end = Vec3::new(4.0, 1.0, 0.0); // distance 3, angle 0
        let line = crate::Line { a: Vec3::new(2.0, 2.0, 0.0), b: Vec3::new(3.0, 2.0, 0.0) };
        let (mut d, r) = polar_stretch_fixture(pivot, polar_base, polar_end, line, 1.0, 0.0);
        // Dragged straight out to distance 6, same angle (0): EndXDelta=3, EndYDelta=0.
        drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(7.0, 1.0)).expect("the polar grip can be dragged");
        let l = current_line(&d, r);
        assert!((l.a.x - 5.0).abs() < 1e-6 && (l.a.y - 2.0).abs() < 1e-6, "{:?}", l.a);
        assert!((l.b.x - 6.0).abs() < 1e-6 && (l.b.y - 2.0).abs() < 1e-6, "{:?}", l.b);
    }

    /// With no change at all (an unrelated parameter's drag, or a value set back to its own
    /// place), the action does nothing — no spurious anonymous block, no history entry.
    #[test]
    fn polar_stretch_action_with_no_change_does_nothing() {
        let pivot = Vec3::new(5.0, 5.0, 0.0);
        let polar_base = Vec3::new(1.0, 1.0, 0.0);
        let polar_end = Vec3::new(4.0, 1.0, 0.0);
        let line = crate::Line { a: Vec3::new(2.0, 2.0, 0.0), b: Vec3::new(3.0, 2.0, 0.0) };
        let (mut d, r) = polar_stretch_fixture(pivot, polar_base, polar_end, line, 1.0, 0.0);
        let before = d.blocks.len();
        // Dragged back onto its own current place: no distance and no angle change.
        drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(4.0, 1.0)).expect("the polar grip can be dragged");
        assert_eq!(d.blocks.len(), before + 1, "a changed reference still gets a fresh anonymous block");
        let l = current_line(&d, r);
        assert!((l.a.x - 2.0).abs() < 1e-6 && (l.a.y - 2.0).abs() < 1e-6, "{:?}", l.a);
        assert!((l.b.x - 3.0).abs() < 1e-6 && (l.b.y - 2.0).abs() < 1e-6, "{:?}", l.b);
    }

    /// A drawing with block "B" (no entities of its own) carrying one hand-authored Alignment
    /// parameter (graph id 1, grip id 11, same `two_point_param` shape Polar/Xy's own fixtures
    /// use), and a reference to it with no rotation/scale of its own yet.
    fn alignment_fixture(base: Vec3, end: Vec3) -> (Drawing, Handle) {
        fixture_with_param("Alignment1", "BLOCKALIGNMENTPARAMETER", "AcDbBlockAlignmentParameter", base, end, "")
    }

    /// A straight LINE entity added directly to Model space — the bounded scan scope
    /// [`snapped_alignment_angle`]'s own doc comment documents (no block-reference contents, no
    /// Paper space).
    fn add_model_line(d: &mut Drawing, a: Vec3, b: Vec3) {
        d.add(&crate::Space::Model, crate::Common::default(), EntityKind::Line(crate::Line { a, b })).expect("a model-space line can be added");
    }

    #[test]
    fn alignment_parameter_has_an_end_grip_with_no_label() {
        let (d, r) = alignment_fixture(Vec3::new(5.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0));
        let g = super::super::grips(&d, r);
        let end = g.iter().find(|g| g.node == 1 && g.part == super::super::GripPart::End).expect("the alignment grip is shown");
        assert_eq!(end.shape, super::super::GripShape::Rotation);
        assert_eq!((end.at.x, end.at.y), (6.0, 0.0));
        assert!(end.property.is_empty(), "Alignment shows no Properties-palette entry");
    }

    /// Dragging the Alignment grip close to a qualifying edge (within both the distance and
    /// angle tolerance) snaps the whole reference's own rotation to that edge's exact angle —
    /// not just the parameter's own stored direction (see `alignment_rotation`'s own doc
    /// comment for why it writes `Insert::rotation` directly).
    #[test]
    fn dragging_an_alignment_grip_near_a_matching_edge_snaps_the_references_rotation() {
        let (mut d, r) = alignment_fixture(Vec3::new(5.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0));
        // A vertical edge near the drop point: angle = exactly 90 degrees.
        add_model_line(&mut d, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 10.0, 0.0));
        // A zero-length "edge" at the very same spot: hostile input that must be skipped, not
        // mistaken for a (degenerate, directionless) match.
        add_model_line(&mut d, Vec3::new(5.0, 5.0, 0.0), Vec3::new(5.0, 5.0, 0.0));
        // Dropped within ALIGNMENT_SNAP_DISTANCE of the edge, and the raw drag itself already
        // within ALIGNMENT_SNAP_ANGLE of the edge's own 90-degree direction (~89.4 degrees here).
        drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(5.05, 5.0)).expect("the alignment grip can be dragged");
        let EntityKind::Insert(ins) = &d.entity(r).expect("still a reference").kind else { panic!("not an insert") };
        assert!((ins.rotation - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{}", ins.rotation);
    }

    /// Dragging far from any edge (and from one that doesn't qualify) falls back to the raw
    /// dragged angle — not an error, not a no-op.
    #[test]
    fn dragging_an_alignment_grip_far_from_any_edge_uses_the_raw_dragged_angle() {
        let (mut d, r) = alignment_fixture(Vec3::new(5.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0));
        add_model_line(&mut d, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 10.0, 0.0));
        // Far from the line (which sits at x=5) and at an angle nothing like its 90 degrees.
        let to = Vec2::new(0.3, -1.7);
        drag_grip(&mut d, r, 1, super::super::GripPart::End, to).expect("the alignment grip can be dragged");
        let EntityKind::Insert(ins) = &d.entity(r).expect("still a reference").kind else { panic!("not an insert") };
        // The parameter's own base is at (5,0) in world coordinates (no rotation/scale yet), and
        // its own local direction is along +x (angle 0), so the new rotation is simply the raw
        // drag's own angle from that base point.
        let expected = (to.y - 0.0).atan2(to.x - 5.0);
        assert!((ins.rotation - expected).abs() < 1e-9, "{} vs {}", ins.rotation, expected);
    }

    /// Hostile drag points (NaN, huge finite values) and hostile candidate geometry (zero-length
    /// and non-finite segments) never panic, whether or not anything ends up qualifying to snap.
    #[test]
    fn dragging_an_alignment_grip_with_hostile_input_never_panics() {
        let (mut d, r) = alignment_fixture(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        add_model_line(&mut d, Vec3::new(2.0, 2.0, 0.0), Vec3::new(2.0, 2.0, 0.0)); // zero-length
        add_model_line(&mut d, Vec3::new(f64::NAN, 0.0, 0.0), Vec3::new(1.0, 1.0, 0.0)); // non-finite
        add_model_line(&mut d, Vec3::new(f64::INFINITY, 0.0, 0.0), Vec3::new(1.0, 1.0, 0.0)); // non-finite
        let _ = drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(1e300, -1e300));
        let _ = drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(f64::NAN, 0.0));
        let _ = drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(f64::INFINITY, 0.0));
        let _ = drag_grip(&mut d, r, 1, super::super::GripPart::End, Vec2::new(0.0, 0.0));
    }
}
