//! The grips of a dynamic block reference, as AutoCAD shows them on a selected reference: an
//! arrow at each end of a distance (linear parameter), a square at a position (point parameter)
//! and a down-pointing triangle for a list (visibility states, lookup values). Dragging an arrow
//! or square is [`super::drag_grip`]; a list grip offers its property's choices.
//!
//! With a visibility parameter, a state lists the grips shown in it; the others are hidden.

use std::collections::{HashMap, HashSet};

use cadcraft_geom::{Vec2, Vec3};
use serde::Serialize;

use super::{DynamicBlock, ParameterKind, Value, custom_properties, dynamic_block, reference};
use crate::{Drawing, EntityKind, Handle};

/// Most grips listed for one reference.
const MAX_GRIPS: usize = 200;

/// Which of a parameter's points a grip is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GripPart {
    /// A distance's base point.
    Base,
    /// A distance's end point.
    End,
    /// A one-point parameter's point (a position, a visibility or lookup grip).
    At,
    /// A saved Stretch action's own frame corner, by its index into `ActionKind::Stretch`'s
    /// own `frame` list (authoring-canvas only, see `authoring_action_grips`'s own doc
    /// comment — no real reference-side grip to mirror either, same as `GripPart::Base` there).
    Frame(usize),
}

impl GripPart {
    pub fn name(self) -> &'static str {
        match self {
            GripPart::Base => "base",
            GripPart::End => "end",
            GripPart::At => "at",
            GripPart::Frame(_) => "frame",
        }
    }
    pub fn from_name(s: &str) -> Option<GripPart> {
        match s.trim().to_ascii_lowercase().as_str() {
            "base" => Some(GripPart::Base),
            "end" => Some(GripPart::End),
            "at" => Some(GripPart::At),
            _ => None,
        }
    }
}

/// How a grip looks and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GripShape {
    /// An arrow pointing away from the distance: drag it to change the distance.
    Linear,
    /// A square: drag it to move the position.
    Point,
    /// A down-pointing triangle: click it for the property's choices.
    List,
    /// A circular arrow: drag it around its base point to turn the angle.
    Rotation,
    /// A double-headed arrow: click (or drag, anywhere) to toggle the flip state.
    Flip,
    /// A hexagon at a Rotate/Scale action's own moving pivot (its `base_connection` names
    /// another parameter's point, AutoCAD's own Action Tool Properties "Base Location:
    /// Dependent" — see [`super::ActionKind::Scale`]'s own doc comment): not a free move grip,
    /// since the pivot's position is derived from the connected parameter, not stored
    /// independently. Clicking it cycles the connection to the block's next parameter (then
    /// back to Fixed/independent, then the first parameter again) — see
    /// `crate::bedit_grips::click`'s own doc comment on the UI side for why this, rather than a
    /// free drag, is the honest behaviour here.
    Connection,
}

/// One grip of a dynamic block reference.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynGrip {
    /// The parameter's graph id.
    pub node: i32,
    pub part: GripPart,
    pub shape: GripShape,
    /// Where it is, in drawing coordinates.
    #[serde(serialize_with = "point")]
    pub at: Vec2,
    /// The way an arrow points (a unit vector in drawing coordinates; zero for the others).
    #[serde(serialize_with = "point")]
    pub dir: Vec2,
    /// The property it changes, as Properties names it.
    pub property: String,
    /// A list grip's choices.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

/// Which ends of two-point parameter `node` the block's actions follow, as (base, end): a
/// connection to one point's change (BaseXDelta, EndYDelta, UpdatedEnd…) follows that end, one to
/// the value itself (a distance, an angle) follows both. None when no action is attached to the
/// parameter: its grips are all kept, as the block has them.
fn ends_used(m: &DynamicBlock, node: i32) -> Option<(bool, bool)> {
    let mut used: Option<(bool, bool)> = None;
    for (n, name) in m.actions.iter().flat_map(|a| a.connections.iter()) {
        if *n != node {
            continue;
        }
        let c = name.to_ascii_lowercase();
        let (base, end) = used.unwrap_or((false, false));
        used = Some(if c.starts_with("base") || c.starts_with("updatedbase") {
            (true, end)
        } else if c.starts_with("end") || c.starts_with("updatedend") {
            (base, true)
        } else {
            (true, true)
        });
    }
    used
}

fn point<S: serde::Serializer>(p: &Vec2, s: S) -> Result<S::Ok, S::Error> {
    [p.x, p.y].serialize(s)
}

/// Parameter `node`'s own stored default point: a one-point parameter's `at`, or a two-point
/// parameter's `base` — the same arms [`super::apply`]'s own (private) `current` function reads
/// for a reference with no override, just restricted to the block's own authored geometry
/// (there is no reference, and so no override, on the Block Editor's own canvas). `None` for a
/// missing node or a parameter kind with no point of its own (Visibility/Lookup/BasePoint all
/// DO have one, so only `Other` and a missing node fall through) — the caller falls back to the
/// action's own stored `base` rather than guessing.
fn connection_point(m: &DynamicBlock, node: i32) -> Option<Vec2> {
    let p = m.parameters.iter().find(|p| p.node == node)?;
    match &p.kind {
        ParameterKind::Point { at, .. }
        | ParameterKind::Lookup { at, .. }
        | ParameterKind::Visibility { at, .. }
        | ParameterKind::BasePoint { at } => Some(at.xy()),
        ParameterKind::Linear { base, .. }
        | ParameterKind::Polar { base, .. }
        | ParameterKind::Xy { base, .. }
        | ParameterKind::Rotation { base, .. }
        | ParameterKind::Alignment { base, .. }
        | ParameterKind::Flip { base, .. } => Some(base.xy()),
        ParameterKind::Other { .. } => None,
    }
}

/// The grips of block `block`'s own saved parameter(s), shown directly on the Block Editor's own
/// canvas while it is open: no reference, no instance transform, no reference override values —
/// just the parameter's own stored definition geometry (`shift` subtracted, so they land where
/// the Block Editor's own re-based model draws: see `BlockEdit::block_objects`'s `-base`
/// translation). Only the parameter kinds [`super::edited_parameter_fields`]'s own geometry path
/// can write back (Linear, Rotation, Point, Flip) get a grip here; Visibility, Lookup, Xy, Polar,
/// Alignment and BasePoint have none yet (this is the first, narrowly-scoped authoring-canvas
/// slice — see `docs/gaps.md`'s F3 row). A block with no readable graph, or none of these kinds,
/// returns an empty list rather than an error: the canvas just shows nothing to drag.
pub fn authoring_grips(d: &Drawing, block: &str, shift: Vec2) -> Vec<DynGrip> {
    let Some(m) = dynamic_block(d, block) else { return Vec::new() };
    let mut out = Vec::new();
    for p in &m.parameters {
        match &p.kind {
            ParameterKind::Linear { base, end, label, .. } => {
                let (b, e) = (*base, *end);
                let u = e - b;
                let u = if u.len() > 1e-12 { u * (1.0 / u.len()) } else { Vec3::new(1.0, 0.0, 0.0) };
                for (part, at, way) in [(GripPart::Base, b, u * -1.0), (GripPart::End, e, u)] {
                    out.push(DynGrip {
                        node: p.node,
                        part,
                        shape: GripShape::Linear,
                        at: at.xy() - shift,
                        dir: way.xy(),
                        property: label.clone(),
                        choices: Vec::new(),
                    });
                }
            }
            ParameterKind::Point { at, label, .. } => {
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::At,
                    shape: GripShape::Point,
                    at: at.xy() - shift,
                    dir: Vec2::ZERO,
                    property: label.clone(),
                    choices: Vec::new(),
                });
            }
            ParameterKind::Rotation { base, end, label, .. } => {
                let (b, e) = (*base, *end);
                let u = e - b;
                let u = if u.len() > 1e-12 { u * (1.0 / u.len()) } else { Vec3::new(1.0, 0.0, 0.0) };
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::End,
                    shape: GripShape::Rotation,
                    at: e.xy() - shift,
                    dir: u.xy(),
                    property: label.clone(),
                    choices: Vec::new(),
                });
            }
            ParameterKind::Flip { base, end, label, .. } => {
                let mid = (*base + *end) * 0.5;
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::At,
                    shape: GripShape::Flip,
                    at: mid.xy() - shift,
                    dir: Vec2::ZERO,
                    property: label.clone(),
                    choices: Vec::new(),
                });
            }
            ParameterKind::Xy { end, label, .. } => {
                // Same single-square grip shape `grips()` draws for a reference's own Xy grip
                // (one square at the current x/y position, not two separate distance grips).
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::End,
                    shape: GripShape::Point,
                    at: end.xy() - shift,
                    dir: Vec2::ZERO,
                    property: label.clone(),
                    choices: Vec::new(),
                });
            }
            ParameterKind::Polar { base, end, label, .. } => {
                // Same single-arrow grip shape `grips()` draws for a reference's own Polar
                // grip: dragging it changes distance and angle together.
                let (b, e) = (*base, *end);
                let u = e - b;
                let u = if u.len() > 1e-12 { u * (1.0 / u.len()) } else { Vec3::new(1.0, 0.0, 0.0) };
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::End,
                    shape: GripShape::Linear,
                    at: e.xy() - shift,
                    dir: u.xy(),
                    property: label.clone(),
                    choices: Vec::new(),
                });
            }
            ParameterKind::Lookup { at, label, .. } => {
                // The saved parameter's own placement, not the reference-side choice list
                // `grips()` shows for a live reference's Lookup grip (a different, already
                // separately editable thing: `blocks.reference.set` picks a row) — same
                // single-square Point shape Point's own authoring grip above uses.
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::At,
                    shape: GripShape::Point,
                    at: at.xy() - shift,
                    dir: Vec2::ZERO,
                    property: label.clone(),
                    choices: Vec::new(),
                });
            }
            ParameterKind::BasePoint { at } => {
                // Same shape and empty `property` `grips()` draws for a reference's own
                // BasePoint grip (it has no label; see `ParameterKind::BasePoint`'s own doc
                // comment).
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::At,
                    shape: GripShape::Point,
                    at: at.xy() - shift,
                    dir: Vec2::ZERO,
                    property: String::new(),
                    choices: Vec::new(),
                });
            }
            ParameterKind::Visibility { at, label, .. } => {
                // The saved parameter's own placement, not the reference-side state-choice
                // list `grips()` shows for a live reference's Visibility grip (a different,
                // already separately editable thing: `blocks.reference.set` picks a state) —
                // same single-square Point shape Lookup's own authoring grip above uses.
                out.push(DynGrip {
                    node: p.node,
                    part: GripPart::At,
                    shape: GripShape::Point,
                    at: at.xy() - shift,
                    dir: Vec2::ZERO,
                    property: label.clone(),
                    choices: Vec::new(),
                });
            }
            // Alignment pairs with no action and shows no grip of its own on the Block Editor's
            // own authoring canvas (this function): the authoring-canvas grip set is a
            // narrower, separately-scoped slice (see this function's own doc comment, F3's
            // gap). Its live-reference grip (shown on an actual block reference, not here) is
            // [`grips`]'s own Alignment arm; [`super::apply::drag_grip`]'s own doc comment
            // covers what dragging it now does.
            _ => {}
        }
        if out.len() >= MAX_GRIPS {
            break;
        }
    }
    out.retain(|g| g.at.is_finite());
    out
}

/// A saved Rotate/Scale action's own fixed base/pivot point, and a saved Stretch action's own
/// frame corners, as draggable grips on the Block Editor canvas — the same existing-node edits
/// `edited_action_fields` already supports via BACTIONTOOL's `{node, base}`/`{node, frame}`
/// forms (Properties-palette "Base point" editing, and a frame corner's own grip, in a real
/// Block Editor), just not yet reachable from the canvas before this. No real AutoCAD
/// reference-side grip exists for either an action's own base point or its own frame corner to
/// mirror (actions aren't shown as a reference's own grips at all — only parameters are; see
/// `grips()`'s own module doc comment) — this shape is original UI, not a DXF/DWG-derived one,
/// so no clean-room citation applies here. PolarStretch also carries a `base` and a `frame` but
/// `edited_action_fields` deliberately excludes both from it (its own doc comment: base edits
/// "admit only Rotate and Scale", frame edits only Stretch), so this mirrors that scope exactly
/// rather than drawing a grip the backend would then refuse to move.
pub fn authoring_action_grips(d: &Drawing, block: &str, shift: Vec2) -> Vec<DynGrip> {
    let Some(m) = dynamic_block(d, block) else { return Vec::new() };
    let mut out = Vec::new();
    'actions: for a in &m.actions {
        match &a.kind {
            super::ActionKind::Rotate { base, base_connection } | super::ActionKind::Scale { base, base_connection } => {
                // `base_connection` is `None` (the independent/fixed case, every action
                // authored by this build before the connection field existed) for the
                // overwhelming majority of actions: that gets the ordinary draggable
                // move-grip shape committed through BACTIONTOOL's `{node, base}` form, exactly
                // as before this function knew about connections at all. `Some(node)` draws the
                // distinct, non-draggable `Connection` marker instead, at the connected
                // parameter's own CURRENT point (`connection_point`) rather than the action's
                // own stored (and now stale/unused) `base` field — falling back to `base` only
                // if the named node turns out to be missing or pointless (never a panic, never
                // a grip drawn at a wrong, stale position).
                let (shape, at) = match base_connection {
                    Some(node) => (GripShape::Connection, connection_point(&m, *node).unwrap_or_else(|| base.xy())),
                    None => (GripShape::Point, base.xy()),
                };
                out.push(DynGrip {
                    node: a.node,
                    part: GripPart::Base,
                    shape,
                    at: at - shift,
                    dir: Vec2::ZERO,
                    property: String::new(),
                    choices: Vec::new(),
                });
            }
            super::ActionKind::Stretch { frame, .. } => {
                for (i, p) in frame.iter().enumerate() {
                    out.push(DynGrip {
                        node: a.node,
                        part: GripPart::Frame(i),
                        shape: GripShape::Point,
                        at: *p - shift,
                        dir: Vec2::ZERO,
                        property: String::new(),
                        choices: Vec::new(),
                    });
                    if out.len() >= MAX_GRIPS {
                        break 'actions;
                    }
                }
            }
            _ => continue,
        }
        if out.len() >= MAX_GRIPS {
            break;
        }
    }
    out.retain(|g| g.at.is_finite());
    out
}

/// The grips of dynamic block reference `insert` (none when it is not one).
pub fn grips(d: &Drawing, insert: Handle) -> Vec<DynGrip> {
    let Some(r) = reference(d, insert) else { return Vec::new() };
    let Some(m) = dynamic_block(d, &r.definition) else { return Vec::new() };
    let Some(EntityKind::Insert(ins)) = d.entity(insert).map(|e| &e.kind) else { return Vec::new() };
    let base = d.block(&r.definition).map(|b| b.base.xy()).unwrap_or_default();
    let xf = ins.transform(base);
    let world = |p: Vec3| xf.apply(p.xy());
    let toward = |p: Vec3, u: Vec3| {
        let v = xf.apply(p.xy() + u.xy()) - xf.apply(p.xy());
        if v.len() > 1e-12 { v * (1.0 / v.len()) } else { Vec2::ZERO }
    };
    // The grips the current visibility state shows (all of them without visibility states).
    let objects: HashMap<i32, Handle> = m.grip_objects.iter().copied().collect();
    let mut shown_in_state: Option<HashSet<Handle>> = None;
    let mut visibility_node = None;
    for p in &m.parameters {
        if let ParameterKind::Visibility { states, .. } = &p.kind {
            let current = match r.values.get(&p.node) {
                Some(Value::Text { value }) => states.iter().find(|s| s.name.eq_ignore_ascii_case(value)),
                _ => states.first(),
            };
            if let Some(s) = current {
                shown_in_state = Some(s.active.iter().copied().collect());
            }
            visibility_node = Some(p.node);
            break;
        }
    }
    // A grip shows in the current visibility state when the state lists it, or lists its
    // parameter (AutoCAD shows a listed parameter's grips though the grips aren't listed).
    let param_handle: HashMap<i32, Handle> = m.parameters.iter().map(|p| (p.node, p.handle)).collect();
    let shown = |node: i32, id: i32| {
        id != 0
            && (Some(node) == visibility_node
                || shown_in_state
                    .as_ref()
                    .is_none_or(|a| objects.get(&id).is_some_and(|h| a.contains(h)) || param_handle.get(&node).is_some_and(|h| a.contains(h))))
    };
    let choices: HashMap<String, Vec<String>> =
        custom_properties(d, insert).map(|(_, ps)| ps.into_iter().map(|p| (p.name.to_ascii_uppercase(), p.choices)).collect()).unwrap_or_default();
    let mut out = Vec::new();
    for p in &m.parameters {
        let grip = |i: usize| p.grips.get(i).copied().unwrap_or(0);
        match &p.kind {
            ParameterKind::Linear { base, end, label, from_midpoint, .. } => {
                let (b, e) = match r.values.get(&p.node) {
                    Some(Value::Points { base, end }) => (*base, *end),
                    _ => (*base, *end),
                };
                let u = e - b;
                let u = if u.len() > 1e-12 { u * (1.0 / u.len()) } else { Vec3::new(1.0, 0.0, 0.0) };
                // An end no action follows has no grip (dragging it would change nothing); a
                // distance from its midpoint moves both ends.
                let used = match ends_used(&m, p.node) {
                    Some((base, end)) if !*from_midpoint => [base, end],
                    _ => [true, true],
                };
                for (i, part, at, way) in [(0, GripPart::Base, b, u * -1.0), (1, GripPart::End, e, u)] {
                    if used[i] && shown(p.node, grip(i)) {
                        let (at, dir) = (world(at), toward(at, way));
                        out.push(DynGrip { node: p.node, part, shape: GripShape::Linear, at, dir, property: label.clone(), choices: Vec::new() });
                    }
                }
            }
            ParameterKind::Point { at, label, .. } => {
                let at = match r.values.get(&p.node) {
                    Some(Value::Point { at }) => *at,
                    _ => *at,
                };
                if shown(p.node, grip(0)) {
                    let at = world(at);
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::At,
                        shape: GripShape::Point,
                        at,
                        dir: Vec2::ZERO,
                        property: label.clone(),
                        choices: Vec::new(),
                    });
                }
            }
            ParameterKind::Visibility { at, label, .. } | ParameterKind::Lookup { at, label, .. } => {
                let Some(list) = choices.get(&label.to_ascii_uppercase()).filter(|c| !c.is_empty()) else { continue };
                if shown(p.node, grip(0)) {
                    let at = world(*at);
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::At,
                        shape: GripShape::List,
                        at,
                        dir: Vec2::ZERO,
                        property: label.clone(),
                        choices: list.clone(),
                    });
                }
            }
            ParameterKind::Rotation { base, end, label, .. } => {
                let (b, e) = match r.values.get(&p.node) {
                    Some(Value::Points { base, end }) => (*base, *end),
                    _ => (*base, *end),
                };
                // The real grip id is at index 1 (index 0 is always 0: a rotation parameter has
                // no base grip, only the one that turns the angle, see `author.rs`'s own writer).
                if shown(p.node, grip(1)) {
                    let u = e - b;
                    let u = if u.len() > 1e-12 { u * (1.0 / u.len()) } else { Vec3::new(1.0, 0.0, 0.0) };
                    let at = world(e);
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::End,
                        shape: GripShape::Rotation,
                        at,
                        dir: toward(e, u),
                        property: label.clone(),
                        choices: Vec::new(),
                    });
                }
            }
            ParameterKind::Polar { base, end, label, .. } => {
                let (b, e) = match r.values.get(&p.node) {
                    Some(Value::Points { base, end }) => (*base, *end),
                    _ => (*base, *end),
                };
                // Like Rotation, the real grip id for the one draggable point is at index 1 (the
                // base point has no grip of its own): dragging it changes the distance and the
                // angle together, the single stretch arrow AutoCAD shows for a polar parameter.
                if shown(p.node, grip(1)) {
                    let u = e - b;
                    let u = if u.len() > 1e-12 { u * (1.0 / u.len()) } else { Vec3::new(1.0, 0.0, 0.0) };
                    let at = world(e);
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::End,
                        shape: GripShape::Linear,
                        at,
                        dir: toward(e, u),
                        property: label.clone(),
                        choices: Vec::new(),
                    });
                }
            }
            ParameterKind::Xy { end, label, .. } => {
                let e = match r.values.get(&p.node) {
                    Some(Value::Points { end, .. }) => *end,
                    _ => *end,
                };
                // A real XY parameter's reference grip is one square at its current x/y
                // position, like Point's own grip — not two separate grips for the x and y
                // distances.
                if shown(p.node, grip(1)) {
                    let at = world(e);
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::End,
                        shape: GripShape::Point,
                        at,
                        dir: Vec2::ZERO,
                        property: label.clone(),
                        choices: Vec::new(),
                    });
                }
            }
            ParameterKind::Flip { base, end, label, .. } => {
                // A real flip grip's own position is at the parameter's base point (confirmed
                // against a real BLOCKFLIPGRIP object); this build writes no separate grip
                // object of its own (like Rotation, which also has none), so the midpoint of
                // the reflection line is used instead — a reasonable, undistinguished spot for
                // a toggle that isn't itself load-bearing for any test.
                let mid = (*base + *end) * 0.5;
                if shown(p.node, grip(0)) {
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::At,
                        shape: GripShape::Flip,
                        at: world(mid),
                        dir: Vec2::ZERO,
                        property: label.clone(),
                        choices: Vec::new(),
                    });
                }
            }
            ParameterKind::BasePoint { at } => {
                // A real BLOCKBASEPOINTPARAMETER's own grip looks and behaves like a Point
                // parameter's (a draggable square moving the block's base point), but it has no
                // label/property of its own (confirmed: see `ParameterKind::BasePoint`'s own doc
                // comment) — the Properties palette shows nothing for it, so `property` is empty.
                let at = match r.values.get(&p.node) {
                    Some(Value::Point { at }) => *at,
                    _ => *at,
                };
                if shown(p.node, grip(0)) {
                    let at = world(at);
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::At,
                        shape: GripShape::Point,
                        at,
                        dir: Vec2::ZERO,
                        property: String::new(),
                        choices: Vec::new(),
                    });
                }
            }
            ParameterKind::Alignment { base, end } => {
                // Not confirmed against a real BLOCKALIGNMENTPARAMETER grip sample (none was
                // available on this machine): no label/property either way (see
                // `ParameterKind::Alignment`'s own doc comment), so this reuses Rotation's own
                // established shape and placement just above (a single arrow at `end`, pointing
                // along base->end, no base grip) rather than inventing a new icon — AutoCAD's own
                // alignment grip is likewise an arrow that swings to the aligned direction. The
                // real grip id is at index 1 (index 0 is always 0, same convention Rotation and
                // Polar use: see `author.rs`'s own writer). What dragging it does is
                // [`super::apply::drag_grip`]'s own Alignment arm (its doc comment gives the
                // exact, deliberately bounded align-to-geometry scope and tolerances).
                let (b, e) = match r.values.get(&p.node) {
                    Some(Value::Points { base, end }) => (*base, *end),
                    _ => (*base, *end),
                };
                if shown(p.node, grip(1)) {
                    let u = e - b;
                    let u = if u.len() > 1e-12 { u * (1.0 / u.len()) } else { Vec3::new(1.0, 0.0, 0.0) };
                    let at = world(e);
                    out.push(DynGrip {
                        node: p.node,
                        part: GripPart::End,
                        shape: GripShape::Rotation,
                        at,
                        dir: toward(e, u),
                        property: String::new(),
                        choices: Vec::new(),
                    });
                }
            }
            _ => {}
        }
        if out.len() >= MAX_GRIPS {
            break;
        }
    }
    out.retain(|g| g.at.is_finite());
    out
}
