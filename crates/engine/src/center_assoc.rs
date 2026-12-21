//! Associative center marks and center lines: a `Line` arm created by CENTERMARK/CENTERLINE
//! keeps a [`CenterAssoc`] record in `Drawing::center_assoc` (keyed by its own handle) naming
//! the circle/arc or pair of lines it was derived from. [`update`] runs after every command
//! that changed the drawing, next to the associative dimension and hatch passes
//! (`crate::assoc::after_command`), and recomputes the arm's endpoints from the CURRENT source
//! geometry — exactly mirroring how an associative dimension recomputes its definition points.
//!
//! - A moved/resized source circle or arc: both arms of its center mark follow it.
//! - A moved source line of a center line: the center line is traced again from both lines'
//!   current endpoints.
//! - An erased source, or one that stops being a circle/arc/line: the arm keeps its last-known
//!   geometry as a plain line and detaches (no panic, no further tracking).
//! - A degenerate source (zero-radius arc, coincident parallel lines): the arm keeps its
//!   last-known geometry unchanged (no panic); it stays associative in case the source becomes
//!   non-degenerate again.

use std::sync::Arc;

use cadcraft_doc::{CenterAssoc, CenterAssocKind, CenterAxis, Drawing, EntityKind, Handle};
use cadcraft_geom::Vec2;

fn src_changed(before: &Drawing, after: &Drawing, h: Handle) -> bool {
    match (before.entity(h), after.entity(h)) {
        (Some(x), Some(y)) => !Arc::ptr_eq(x, y) && x.kind != y.kind,
        (Some(_), None) => true,
        _ => false,
    }
}

/// A circle or arc's (center, radius) by handle.
fn circle_or_arc(d: &Drawing, h: Handle) -> Option<(Vec2, f64)> {
    match &d.entity(h)?.kind {
        EntityKind::Circle(c) => Some((c.center.xy(), c.radius)),
        EntityKind::Arc(a) => Some((a.center.xy(), a.radius)),
        _ => None,
    }
}

/// A line's (start, end) by handle.
fn line_of(d: &Drawing, h: Handle) -> Option<(Vec2, Vec2)> {
    match &d.entity(h)?.kind {
        EntityKind::Line(l) => Some((l.a.xy(), l.b.xy())),
        _ => None,
    }
}

fn axis_vec(axis: CenterAxis) -> Vec2 {
    match axis {
        CenterAxis::X => Vec2::X,
        CenterAxis::Y => Vec2::Y,
    }
}

/// What happens to one arm's geometry (`None`: leave it exactly as it is, e.g. a degenerate
/// source that still may recover later).
enum Recomputed {
    /// New endpoints; the arm stays associative.
    Moved(Vec2, Vec2),
    /// A source no longer exists or no longer has the right kind: keep the geometry, forget
    /// the association.
    Detach,
}

fn recompute_mark(d: &Drawing, ca: &CenterAssoc) -> Option<Recomputed> {
    let h = *ca.sources.first()?;
    let axis = ca.axis?;
    let Some((c, r)) = circle_or_arc(d, h) else { return Some(Recomputed::Detach) };
    let ext = r + ca.ext;
    if !ext.is_finite() || ext.abs() < 1e-9 || !c.is_finite() {
        return None;
    }
    let dir = axis_vec(axis);
    let (a, b) = (c - dir * ext, c + dir * ext);
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    Some(Recomputed::Moved(a, b))
}

fn recompute_line(d: &Drawing, ca: &CenterAssoc) -> Option<Recomputed> {
    let [h1, h2] = ca.sources.as_slice() else { return Some(Recomputed::Detach) };
    let (h1, h2) = (*h1, *h2);
    let Some((a1, b1)) = line_of(d, h1) else { return Some(Recomputed::Detach) };
    let Some((mut a2, mut b2)) = line_of(d, h2) else { return Some(Recomputed::Detach) };
    if (b1 - a1).dot(b2 - a2) < 0.0 {
        std::mem::swap(&mut a2, &mut b2);
    }
    let (st, en) = (a1.mid(a2), b1.mid(b2));
    let dir = (en - st).normalized();
    if dir == Vec2::ZERO || !st.is_finite() || !en.is_finite() {
        // Degenerate (coincident or anti-parallel lines): keep the last-known geometry.
        return None;
    }
    let ext = ca.ext;
    let (a, b) = (st - dir * ext, en + dir * ext);
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    Some(Recomputed::Moved(a, b))
}

fn recompute(d: &Drawing, ca: &CenterAssoc) -> Option<Recomputed> {
    match ca.kind {
        CenterAssocKind::Mark => recompute_mark(d, ca),
        CenterAssocKind::Line => recompute_line(d, ca),
    }
}

/// After a change: recompute every associative center mark/line arm whose source(s) changed.
/// Returns the number of arms updated.
pub fn update(after: &mut Arc<Drawing>, before: &Drawing) -> usize {
    let mut changes: Vec<(Handle, Option<(Vec2, Vec2)>, bool)> = Vec::new();
    {
        let d: &Drawing = after;
        for (&handle, ca) in &d.center_assoc {
            if !d.entity(handle).is_some_and(|e| matches!(&e.kind, EntityKind::Line(_))) {
                continue;
            }
            let touched = ca.sources.iter().any(|h| src_changed(before, d, *h));
            if !touched {
                continue;
            }
            match recompute(d, ca) {
                Some(Recomputed::Moved(a, b)) => changes.push((handle, Some((a, b)), false)),
                Some(Recomputed::Detach) => changes.push((handle, None, true)),
                None => {}
            }
        }
    }
    if changes.is_empty() {
        return 0;
    }
    let n = changes.len();
    let d = Arc::make_mut(after);
    for (h, geom, detach) in changes {
        if let Some((a, b)) = geom {
            let _ = d.modify_entity(h, |e| {
                if let EntityKind::Line(l) = &mut e.kind {
                    l.a = a.to3(l.a.z);
                    l.b = b.to3(l.b.z);
                }
            });
        }
        if detach {
            d.center_assoc.remove(&h);
        }
    }
    n
}

/// Drop associativity whose `Line` was erased (keeps the side table from growing unbounded
/// across many erase/undo cycles). Safe to call liberally; it is a plain cleanup, not required
/// for correctness (an orphaned entry simply never matches an existing handle again).
pub fn gc(d: &mut Drawing) {
    d.center_assoc.retain(|h, _| matches!(d.model.get(*h).or_else(|| d.layouts.iter().find_map(|l| l.entities.get(*h))), Some(e) if matches!(e.kind, EntityKind::Line(_))));
}

/// A center mark's second helper (used by `cmd::draw2`): the fixed record stored for one arm.
pub fn mark_record(source: Handle, axis: CenterAxis, ext: f64) -> CenterAssoc {
    CenterAssoc { kind: CenterAssocKind::Mark, sources: vec![source], axis: Some(axis), ext }
}

/// A center line's record (used by `cmd::draw2`).
pub fn line_record(h1: Handle, h2: Handle, ext: f64) -> CenterAssoc {
    CenterAssoc { kind: CenterAssocKind::Line, sources: vec![h1, h2], axis: None, ext }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_doc::{Circle, Entity, Line};

    fn circle_drawing(c: Vec2, r: f64) -> (Drawing, Handle) {
        let mut d = Drawing::new_imperial();
        let h = d
            .add(&cadcraft_doc::Space::Model, cadcraft_doc::Common::default(), EntityKind::Circle(Circle { center: c.to3(0.0), radius: r }))
            .unwrap();
        (d, h)
    }

    #[test]
    fn mark_recomputes_after_circle_moves() {
        let (mut d, ch) = circle_drawing(Vec2::ZERO, 2.0);
        let ca = mark_record(ch, CenterAxis::X, 0.12);
        let lh = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(-2.12, 0.0).to3(0.0), b: Vec2::new(2.12, 0.0).to3(0.0) }),
            )
            .unwrap();
        d.center_assoc.insert(lh, ca);
        let before = std::sync::Arc::new(d.clone());
        d.modify_entity(ch, |e| {
            if let EntityKind::Circle(c) = &mut e.kind {
                c.center = Vec2::new(10.0, 5.0).to3(0.0);
            }
        })
        .unwrap();
        let mut after = std::sync::Arc::new(d);
        let n = update(&mut after, &before);
        assert_eq!(n, 1);
        let EntityKind::Line(l) = &after.entity(lh).unwrap().kind else { panic!("expected a Line") };
        assert!((l.a.x - 7.88).abs() < 1e-9 && (l.a.y - 5.0).abs() < 1e-9);
        assert!((l.b.x - 12.12).abs() < 1e-9 && (l.b.y - 5.0).abs() < 1e-9);
    }

    #[test]
    fn mark_detaches_when_source_erased() {
        let (mut d, ch) = circle_drawing(Vec2::ZERO, 2.0);
        let ca = mark_record(ch, CenterAxis::X, 0.12);
        let lh = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(-2.12, 0.0).to3(0.0), b: Vec2::new(2.12, 0.0).to3(0.0) }),
            )
            .unwrap();
        d.center_assoc.insert(lh, ca);
        let before = std::sync::Arc::new(d.clone());
        d.remove_entity(ch);
        let mut after = std::sync::Arc::new(d);
        let n = update(&mut after, &before);
        assert_eq!(n, 1);
        assert!(!after.center_assoc.contains_key(&lh));
        // Geometry kept as it was (static line now).
        let EntityKind::Line(l) = &after.entity(lh).unwrap().kind else { panic!("expected a Line") };
        assert!((l.a.x + 2.12).abs() < 1e-9);
    }

    #[test]
    fn mark_zero_radius_does_not_panic() {
        let (mut d, ch) = circle_drawing(Vec2::ZERO, 0.0);
        let ca = mark_record(ch, CenterAxis::X, 0.0);
        let lh = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::ZERO.to3(0.0), b: Vec2::ZERO.to3(0.0) }),
            )
            .unwrap();
        d.center_assoc.insert(lh, ca);
        let before = std::sync::Arc::new(d.clone());
        d.modify_entity(ch, |e| {
            if let EntityKind::Circle(c) = &mut e.kind {
                c.center = Vec2::new(1.0, 1.0).to3(0.0);
            }
        })
        .unwrap();
        let mut after = std::sync::Arc::new(d);
        let _ = update(&mut after, &before);
        assert!(after.entity(lh).is_some());
    }

    #[test]
    fn centerline_recomputes_after_line_moves() {
        let mut d = Drawing::new_imperial();
        let h1 = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(0.0, 0.0).to3(0.0), b: Vec2::new(10.0, 0.0).to3(0.0) }),
            )
            .unwrap();
        let h2 = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(10.0, 4.0).to3(0.0), b: Vec2::new(0.0, 4.0).to3(0.0) }),
            )
            .unwrap();
        let cl = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(-0.12, 2.0).to3(0.0), b: Vec2::new(10.12, 2.0).to3(0.0) }),
            )
            .unwrap();
        d.center_assoc.insert(cl, line_record(h1, h2, 0.12));
        let before = std::sync::Arc::new(d.clone());
        d.modify_entity(h1, |e| {
            if let EntityKind::Line(l) = &mut e.kind {
                l.a = Vec2::new(0.0, 6.0).to3(0.0);
                l.b = Vec2::new(10.0, 6.0).to3(0.0);
            }
        })
        .unwrap();
        let mut after = std::sync::Arc::new(d);
        let n = update(&mut after, &before);
        assert_eq!(n, 1);
        let EntityKind::Line(l) = &after.entity(cl).unwrap().kind else { panic!("expected a Line") };
        assert!((l.a.y - 5.0).abs() < 1e-9 && (l.b.y - 5.0).abs() < 1e-9);
    }

    #[test]
    fn centerline_degenerate_sources_do_not_panic() {
        let mut d = Drawing::new_imperial();
        let h1 = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(0.0, 0.0).to3(0.0), b: Vec2::new(10.0, 0.0).to3(0.0) }),
            )
            .unwrap();
        let h2 = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(10.0, 4.0).to3(0.0), b: Vec2::new(0.0, 4.0).to3(0.0) }),
            )
            .unwrap();
        let cl = d
            .add(
                &cadcraft_doc::Space::Model,
                cadcraft_doc::Common::default(),
                EntityKind::Line(Line { a: Vec2::new(-0.12, 2.0).to3(0.0), b: Vec2::new(10.12, 2.0).to3(0.0) }),
            )
            .unwrap();
        d.center_assoc.insert(cl, line_record(h1, h2, 0.12));
        let before = std::sync::Arc::new(d.clone());
        // Make the two lines coincident: no well-defined direction.
        d.modify_entity(h2, |e| {
            if let EntityKind::Line(l) = &mut e.kind {
                l.a = Vec2::new(0.0, 0.0).to3(0.0);
                l.b = Vec2::new(10.0, 0.0).to3(0.0);
            }
        })
        .unwrap();
        let mut after = std::sync::Arc::new(d);
        let _ = update(&mut after, &before);
        assert!(after.entity(cl).is_some());
    }

    #[test]
    fn gc_drops_orphaned_entries() {
        let (mut d, ch) = circle_drawing(Vec2::ZERO, 2.0);
        let ca = mark_record(ch, CenterAxis::X, 0.12);
        let fake = Handle(999999);
        d.center_assoc.insert(fake, ca);
        gc(&mut d);
        assert!(!d.center_assoc.contains_key(&fake));
    }

    // Keep `Entity`/import alive for future direct-construction tests without an unused warning.
    #[allow(dead_code)]
    fn _unused(e: Entity) -> Entity {
        e
    }
}
