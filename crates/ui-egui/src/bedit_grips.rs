//! The Block Editor's own authored-parameter grip(s) on its own canvas (BEDIT): the first,
//! narrowly-scoped slice of a draggable authoring UI (`docs/gaps.md`'s F3 row). Reuses
//! `crate::dyngrips`'s own grip-shape outline/hit-test and drawing style — the visual language a
//! block reference's dynamic grips already use elsewhere — just fed from the block's own saved
//! parameter geometry (`cadcraft_doc::dynblock::authoring_grips`) instead of a reference's
//! evaluated one. Dragging one calls the existing "edit a saved parameter's own geometry" engine
//! command (BPARAMETER's `{node, base/end/at}` existing-node form, `cadcraft_doc::dynblock::
//! edited_parameter_fields` under it) on release — not a new backend, and not `dynblock::apply`'s
//! `drag_grip` (that one changes a *reference's* own override value, a different thing).
//!
//! Scope: a parameter authored this session but not yet BSAVEd (`BlockEdit::pending_param`) has
//! no graph node yet to edit, so it has no grip here — a safe no-op, never a crash. Nor does a
//! parameter freshly BSAVEd *within the same still-open BEDIT session*: BSAVE commits the graph
//! into the Block Editor's host drawing (`BlockEdit::host`), not into the editor's own live
//! document that this module (and BPARAMETER's own existing-node edit path) reads — the same
//! "edit a graph already saved before this session, or closed and reopened since" precondition
//! `crates/engine/src/cmd/blocks/bparam.rs`'s `edit_existing_parameter` already has (see its
//! `bparameter_existing.rs` test fixtures' own close+reopen). A grip shows, and drags, for any
//! parameter the editor's current `state().doc` can already read a saved graph node for. Linear,
//! Rotation, Point, Flip, Xy, Polar, Lookup, BasePoint and Visibility parameters get a grip (the
//! kinds `authoring_grips`/`edited_parameter_fields` support); only Alignment has none. A saved
//! Rotate/Scale action's own base/pivot point gets a grip too (`authoring_action_grips`,
//! committed through BACTIONTOOL's existing-node `{node, base}` form,
//! `edited_action_fields` underneath); other action fields (a Stretch frame, selection…) are
//! not drawn or editable through this slice either, only each kind's own one point/pivot grip.
//! A saved Stretch action's own frame corners get grips too (`GripPart::Frame`, committed
//! through BACTIONTOOL's existing-node `{node, frame}` form, `edited_action_fields` underneath,
//! replacing the whole frame array with one corner moved) — an action's own selection still has
//! no canvas grip of its own; see `crate::bedit_selection` for its own, separate affordance
//! (right-click one of these grips to start an add/remove-from-selection session).
//!
//! A saved Rotate/Scale action's own base point is "Fixed" (`base_connection: None`) or
//! "Dependent"/moving-pivot (`Some(node)`, tied to another parameter's own point) — previously
//! JSON- and combo-box-only (the Authoring Palette's own Actions tab, `authoring_palette.rs`).
//! This module now draws a real canvas distinction too: Fixed still gets the ordinary draggable
//! move-grip shape above; a moving pivot instead gets a distinct, non-draggable
//! `GripShape::Connection` marker at the connected parameter's own CURRENT point
//! (`cadcraft_doc::dynblock::grips::connection_point`), since a dependent pivot's position is
//! derived, not stored — there is nothing of its own to drag it to. Clicking it (a real
//! AutoCAD dependent base point has no on-canvas drag gesture to borrow, so this build
//! deliberately didn't invent one that could silently reassign the connection to whatever's
//! under the drop point) cycles `base_connection` to the block's next candidate, through
//! BACTIONTOOL's existing-node `{node, baseConnection}` form (`click`'s own doc comment) — the
//! same safe commit the combo box already makes, just reachable from the canvas too.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};
use serde_json::json;

use crate::CadApp;
use crate::canvas::Xf;
use crate::dyngrips::{hit, outline};
use crate::theme::Tokens;
use cadcraft_engine::blockedit::CURRENT_DRAWING;
use cadcraft_engine::doc::dynblock::{DynGrip, GripPart, GripShape, authoring_action_grips, authoring_grips, dynamic_block};
use cadcraft_engine::geom::Vec2;

/// A Block Editor grip being dragged: which parameter/action node+part, whether it's an action
/// (routes the commit through BACTIONTOOL instead of BPARAMETER), where it started
/// (editor-space, for the rubber band), and the shift (block-space minus editor-space) to add
/// back when writing the final point to the engine (the backend works in the block's own raw,
/// unshifted coordinates).
#[derive(Clone, Debug)]
pub(crate) struct Drag {
    node: i32,
    part: GripPart,
    is_action: bool,
    from: Vec2,
    shift: Vec2,
}

/// The dynamic-block graph's own block name (`*Model_Space` for the drawing itself) and the
/// editor's origin shift (the block's base point), when the Block Editor is open — `None`
/// otherwise, or if the session has no readable state.
pub(crate) fn block_and_shift(app: &CadApp) -> Option<(String, Vec2)> {
    let st = app.session.state().ok()?;
    let name = st.block_editor()?;
    if name.eq_ignore_ascii_case(CURRENT_DRAWING) {
        Some(("*Model_Space".to_string(), Vec2::ZERO))
    } else {
        let shift = st.doc.block(name).map(|b| b.base.xy()).unwrap_or_default();
        Some((name.to_string(), shift))
    }
}

/// The Block Editor's own authored-parameter and saved-action grips, in the editor's own
/// (re-based) coordinates — empty when the Block Editor is not open, or the block has no
/// readable dynamic-block graph.
pub(crate) fn of_editor(app: &CadApp) -> Vec<DynGrip> {
    let Some((block, shift)) = block_and_shift(app) else { return Vec::new() };
    let Ok(st) = app.session.state() else { return Vec::new() };
    let mut out = authoring_grips(&st.doc, &block, shift);
    out.extend(authoring_action_grips(&st.doc, &block, shift));
    out
}

/// Draw the Block Editor's own grips; the one under the cursor warm, the one being dragged hot
/// (shown following the cursor, with a rubber band from where it started).
pub(crate) fn draw(app: &mut CadApp, painter: &Painter, xf: &Xf, rect: Rect, hover: Option<Pos2>) {
    let t = Tokens::get();
    let gs = app.session.settings.gripsize as f32;
    let hot = app.canvas.bedit_grip_drag.clone();
    let cursor = app.canvas.cursor;
    for mut g in of_editor(app) {
        let is_hot = hot.as_ref().is_some_and(|d| d.node == g.node && d.part == g.part);
        if is_hot && let Some(c) = cursor {
            g.at = c;
        }
        if !rect.contains(xf.to_screen(g.at)) {
            continue;
        }
        if is_hot && let Some(d) = &hot {
            painter.line_segment([xf.to_screen(d.from), xf.to_screen(g.at)], Stroke::new(1.0, t.accent));
        }
        let pts = outline(xf, &g, gs);
        let warm = !is_hot && hover.is_some_and(|p| hit(xf, &g, gs, p));
        let fill = if is_hot {
            t.grip_hot
        } else if warm {
            Color32::from_rgb(0xff, 0x7f, 0x9f)
        } else {
            t.grip_dyn
        };
        painter.add(Shape::convex_polygon(pts, fill, Stroke::new(1.0, Color32::from_rgb(0x10, 0x30, 0x80))));
    }
}

/// The Block Editor's own grip under `hover`, if any.
pub(crate) fn at(app: &CadApp, xf: &Xf, hover: Option<Pos2>) -> Option<DynGrip> {
    let p = hover?;
    let gs = app.session.settings.gripsize as f32;
    of_editor(app).into_iter().find(|g| hit(xf, g, gs, p))
}

/// The Block Editor's own `GripShape::Connection` marker under `hover`, if any — checked
/// BEFORE the generic [`at`] above, and independently of it: a connected pivot sits exactly at
/// its connected parameter's own point by design (that IS the marker's whole meaning), so it
/// routinely overlaps that parameter's own ordinary grip at the same screen position. Filtering
/// to `Connection` shapes first, rather than taking whichever of the two `of_editor` happens to
/// list first, makes a click on the overlap always reach the pivot's own cycle behaviour
/// (`click`'s own doc comment) rather than silently landing on the parameter underneath it and
/// doing nothing.
pub(crate) fn connection_at(app: &CadApp, xf: &Xf, hover: Option<Pos2>) -> Option<DynGrip> {
    let p = hover?;
    let gs = app.session.settings.gripsize as f32;
    of_editor(app).into_iter().filter(|g| g.shape == GripShape::Connection).find(|g| hit(xf, g, gs, p))
}

/// Whether a Block Editor grip drag is in progress.
pub(crate) fn dragging(app: &CadApp) -> bool {
    app.canvas.bedit_grip_drag.is_some()
}

/// A press on grip `g`: start tracking the drag (no engine call yet; it commits on release).
/// Looks up whether `g.node` belongs to an action (vs. a parameter) in the current graph, so
/// `finish` knows which command to route the commit through. A `GripShape::Connection` marker
/// (a Rotate/Scale action's own moving pivot) is never dragged — see `click`'s own doc comment
/// for what it does instead — so a press on one is a safe no-op here, leaving no drag open.
pub(crate) fn start(app: &mut CadApp, g: DynGrip) {
    if g.shape == GripShape::Connection {
        return;
    }
    let Some((block, shift)) = block_and_shift(app) else { return };
    let is_action =
        app.session.state().ok().and_then(|st| dynamic_block(&st.doc, &block)).is_some_and(|m| m.actions.iter().any(|a| a.node == g.node));
    app.canvas.bedit_grip_drag = Some(Drag { node: g.node, part: g.part, is_action, from: g.at, shift });
}

/// Release: commit the drag by editing the saved parameter's own geometry through BPARAMETER's
/// existing-node form (`edited_parameter_fields` underneath), or a saved Rotate/Scale action's
/// own base point through BACTIONTOOL's existing-node form (`edited_action_fields` underneath)
/// when `drag.is_action`, converting the released editor-space point back to the block's own
/// raw coordinates first (`+ shift`). A no-op if no drag was in progress; any engine refusal (a
/// concurrent edit dropped the node, a pending authoring session blocking it, …) is reported,
/// never panicked on.
pub(crate) fn finish(app: &mut CadApp, to: Option<Vec2>) {
    let Some(drag) = app.canvas.bedit_grip_drag.take() else { return };
    let Some(to) = to else { return };
    let point = to + drag.shift;
    let command = if drag.is_action { "bactiontool" } else { "bparameter" };
    let mut params = serde_json::Map::new();
    params.insert("node".to_string(), json!(drag.node));
    if let GripPart::Frame(i) = drag.part {
        // A frame corner's own commit replaces the whole stored frame array (the only shape
        // `edited_action_fields`'s own `frame` field supports — see its doc comment), so the
        // other corners' own current positions are re-read here and only index `i` changes.
        let Some((block, _)) = block_and_shift(app) else { return };
        let frame = (|| -> Option<Vec<Vec2>> {
            let st = app.session.state().ok()?;
            let m = dynamic_block(&st.doc, &block)?;
            let a = m.actions.iter().find(|a| a.node == drag.node)?;
            let cadcraft_engine::doc::dynblock::ActionKind::Stretch { frame, .. } = &a.kind else { return None };
            let mut frame = frame.clone();
            *frame.get_mut(i)? = point;
            Some(frame)
        })();
        let Some(frame) = frame else { return };
        params.insert("frame".to_string(), json!(frame.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>()));
    } else {
        params.insert(drag.part.name().to_string(), json!([point.x, point.y, 0.0]));
    }
    if let Err(e) = app.run(command, serde_json::Value::Object(params)) {
        app.session.echo(e);
    }
}

/// Cancel a drag in progress without editing anything (Escape, or the Block Editor closing).
pub(crate) fn cancel(app: &mut CadApp) {
    app.canvas.bedit_grip_drag = None;
}

/// Click a `GripShape::Connection` marker: cycle a saved Rotate/Scale action's own base-point
/// connection to the block's NEXT parameter node, wrapping through Fixed (independent) once
/// every candidate has been tried — the same safe, real, non-destructive, already-shipped
/// Actions-tab combo box commit (`authoring_palette.rs`'s own `pivot_edit`,
/// `bactiontool {node, baseConnection}`), just reachable from the canvas grip too. This, rather
/// than a free drag, is the deliberate choice here: a real AutoCAD dependent/moving base point
/// has no position of its own to drag to — it is always wherever the connected parameter's own
/// point currently is (`cadcraft_doc::dynblock::grips::connection_point`), so dragging it would
/// either silently do nothing (honest but useless) or secretly reassign the connection to
/// whatever's under the drop point (a guess, not a drag — this build never guesses at a
/// structural edit the user didn't ask for by name). Cycling through the block's own named
/// parameters, shown in the Block Editor's own canvas where the pivot already is, lets a user
/// reassign the connection without opening the Authoring Palette at all; a no-op (one candidate
/// or none at all) just leaves the connection exactly as it was. A no-op when `g` doesn't name a
/// real Rotate/Scale action any more (a concurrent edit dropped it) — never a panic.
pub(crate) fn click(app: &mut CadApp, g: DynGrip) {
    let Some((block, _)) = block_and_shift(app) else { return };
    let Ok(st) = app.session.state() else { return };
    let Some(m) = dynamic_block(&st.doc, &block) else { return };
    let Some(a) = m.actions.iter().find(|a| a.node == g.node) else { return };
    let current = match &a.kind {
        cadcraft_engine::doc::dynblock::ActionKind::Rotate { base_connection, .. }
        | cadcraft_engine::doc::dynblock::ActionKind::Scale { base_connection, .. } => *base_connection,
        _ => return,
    };
    // Fixed (None), then every parameter node in the graph's own order — the same candidate
    // list the Authoring Palette's combo box offers (`graph_params` there).
    let mut candidates: Vec<Option<i32>> = vec![None];
    candidates.extend(m.parameters.iter().map(|p| Some(p.node)));
    if candidates.len() < 2 {
        return;
    }
    let at = candidates.iter().position(|c| *c == current).unwrap_or(0);
    let next = candidates[(at + 1) % candidates.len()];
    if next == current {
        return;
    }
    if let Err(e) = app.run("bactiontool", json!({"node": g.node, "baseConnection": next})) {
        app.session.echo(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_engine::Session;
    use serde_json::json as j;

    /// Open the Block Editor on a fresh block "B" and author+save one Linear parameter
    /// (base (0,0), end (5,0)) through the real BPARAMETER/BSAVE commands.
    fn harness_with_linear() -> CadApp {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("bedit", j!({"name": "B", "create": true})).unwrap();
        app.run("bparameter", j!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
        app.run("bsave", j!({})).unwrap();
        // `bsave` only commits the authored graph into the *host* drawing (`BlockEdit::host`);
        // the editor's own live document (what `state()`/`dynamic_block` read while BEDIT stays
        // open) isn't refreshed until a close+reopen — the same "edit an existing SAVED graph"
        // precondition `crates/engine/src/cmd/blocks/bparam.rs`'s own `edit_existing_parameter`
        // and its `bparameter_existing.rs` fixtures already rely on (see `editor_for()` there).
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        app
    }

    #[test]
    fn a_saved_linear_parameter_shows_base_and_end_grips_on_the_editor_canvas() {
        let app = harness_with_linear();
        let grips = of_editor(&app);
        assert_eq!(grips.len(), 2, "{grips:?}");
        assert!(grips.iter().any(|g| g.part == GripPart::Base && (g.at.x, g.at.y) == (0.0, 0.0)));
        assert!(grips.iter().any(|g| g.part == GripPart::End && (g.at.x, g.at.y) == (5.0, 0.0)));
    }

    #[test]
    fn a_pending_unsaved_parameter_has_no_grip_and_is_not_a_crash() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("bedit", j!({"name": "B", "create": true})).unwrap();
        app.run("bparameter", j!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
        // Not BSAVEd yet: no graph node exists, so no grip — and nothing panics computing it.
        assert!(of_editor(&app).is_empty());
    }

    #[test]
    fn finish_with_no_drag_in_progress_is_a_no_op() {
        let mut app = harness_with_linear();
        finish(&mut app, Some(Vec2::new(1.0, 1.0)));
        assert!(app.canvas.bedit_grip_drag.is_none());
    }

    #[test]
    fn start_then_finish_moves_the_saved_parameters_end_point() {
        let mut app = harness_with_linear();
        let end = of_editor(&app).into_iter().find(|g| g.part == GripPart::End).unwrap();
        start(&mut app, end);
        assert!(dragging(&app));
        finish(&mut app, Some(Vec2::new(8.0, 3.0)));
        assert!(!dragging(&app));
        let grips = of_editor(&app);
        let moved = grips.iter().find(|g| g.part == GripPart::End).unwrap();
        assert_eq!((moved.at.x, moved.at.y), (8.0, 3.0));
        // The base grip is untouched.
        let base = grips.iter().find(|g| g.part == GripPart::Base).unwrap();
        assert_eq!((base.at.x, base.at.y), (0.0, 0.0));
    }

    #[test]
    fn finish_with_no_target_point_is_a_no_op() {
        let mut app = harness_with_linear();
        let end = of_editor(&app).into_iter().find(|g| g.part == GripPart::End).unwrap();
        start(&mut app, end);
        finish(&mut app, None);
        assert!(!dragging(&app));
        let grips = of_editor(&app);
        let moved = grips.iter().find(|g| g.part == GripPart::End).unwrap();
        assert_eq!((moved.at.x, moved.at.y), (5.0, 0.0), "unchanged");
    }

    /// Open the Block Editor on a fresh block "B" and author+save one parameter of `kind`
    /// ("xy" or "polar") through the real BPARAMETER/BSAVE commands, mirroring
    /// `harness_with_linear` above.
    fn harness_with(kind: &str) -> CadApp {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("bedit", j!({"name": "B", "create": true})).unwrap();
        app.run("bparameter", j!({"type": kind, "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
        app.run("bsave", j!({})).unwrap();
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        app
    }

    /// Xy and Polar parameters each get exactly one draggable grip on the Block Editor canvas
    /// too, and dragging it edits the saved parameter's own `end` geometry — the same backend
    /// path Linear/Rotation/Point/Flip already exercised, newly extended to these two kinds.
    #[test]
    fn xy_and_polar_parameters_get_one_draggable_grip_each() {
        for kind in ["xy", "polar"] {
            let mut app = harness_with(kind);
            let grips = of_editor(&app);
            assert_eq!(grips.len(), 1, "{kind}: {grips:?}");
            let g = grips[0].clone();
            assert_eq!(g.part, GripPart::End, "{kind}");
            assert_eq!((g.at.x, g.at.y), (5.0, 0.0), "{kind}");
            start(&mut app, g);
            assert!(dragging(&app), "{kind}");
            finish(&mut app, Some(Vec2::new(8.0, 3.0)));
            assert!(!dragging(&app), "{kind}");
            let moved = of_editor(&app).into_iter().find(|g| g.part == GripPart::End).unwrap();
            assert_eq!((moved.at.x, moved.at.y), (8.0, 3.0), "{kind}");
        }
    }

    /// BasePoint parameters get one draggable grip too (`GripPart::At`, like Point), and
    /// dragging it edits the saved parameter's own `at` — same backend path, newly extended.
    #[test]
    fn basepoint_parameter_gets_one_draggable_grip() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("bedit", j!({"name": "B", "create": true})).unwrap();
        app.run("bparameter", j!({"type": "basepoint", "at": [5.0, 0.0]})).unwrap();
        app.run("bsave", j!({})).unwrap();
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        let grips = of_editor(&app);
        assert_eq!(grips.len(), 1, "{grips:?}");
        let g = grips[0].clone();
        assert_eq!(g.part, GripPart::At);
        assert_eq!((g.at.x, g.at.y), (5.0, 0.0));
        start(&mut app, g);
        finish(&mut app, Some(Vec2::new(2.0, 7.0)));
        let moved = of_editor(&app).into_iter().find(|g| g.part == GripPart::At).unwrap();
        assert_eq!((moved.at.x, moved.at.y), (2.0, 7.0));
    }

    /// Lookup parameters get one draggable grip too (`GripPart::At`, like Point), independent
    /// of its paired input Linear parameter and lookup table, both authored in the same call.
    #[test]
    fn lookup_parameter_gets_one_draggable_grip_independent_of_its_paired_action() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("bedit", j!({"name": "B", "create": true})).unwrap();
        app.run("bparameter", j!({"type": "lookup", "at": [5.0, 0.0], "label": "Size1"})).unwrap();
        app.run(
            "bactiontool",
            j!({"type": "lookup", "input": {"base": [0.0, 0.0], "end": [2.0, 0.0], "label": "Width"}, "rows": [["2", "Small"]], "unmatched": "X", "name": "Lookup1"}),
        )
        .unwrap();
        app.run("bsave", j!({})).unwrap();
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        // The paired Linear input parameter gets its own two grips too (unrelated to this test).
        let grips = of_editor(&app);
        let g = grips.iter().find(|g| g.property == "Size1").cloned().unwrap();
        assert_eq!(g.part, GripPart::At);
        assert_eq!((g.at.x, g.at.y), (5.0, 0.0));
        start(&mut app, g);
        finish(&mut app, Some(Vec2::new(1.0, 1.0)));
        let moved = of_editor(&app).into_iter().find(|g| g.property == "Size1").unwrap();
        assert_eq!((moved.at.x, moved.at.y), (1.0, 1.0));
    }

    /// Visibility parameters get one draggable grip too (`GripPart::At`, like Point/Lookup/
    /// BasePoint), independent of its controlled-objects list and named states.
    #[test]
    fn visibility_parameter_gets_one_draggable_grip_independent_of_its_states() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let line = app.run("line", j!({"points": [[0.0, 0.0], [2.0, 0.0]]})).unwrap();
        let h = line["handles"][0].as_str().unwrap().to_string();
        app.run("block", j!({"name": "B", "base": [0.0, 0.0], "handles": line["handles"], "keep": "retain"})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        app.run(
            "bparameter",
            j!({"type": "visibility", "at": [5.0, 0.0], "label": "State1", "handles": [h], "states": [{"name": "On", "visible": [h]}, {"name": "Off", "visible": []}]}),
        )
        .unwrap();
        app.run("bsave", j!({})).unwrap();
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        let grips = of_editor(&app);
        assert_eq!(grips.len(), 1, "{grips:?}");
        let g = grips[0].clone();
        assert_eq!(g.part, GripPart::At);
        assert_eq!((g.at.x, g.at.y), (5.0, 0.0));
        start(&mut app, g);
        finish(&mut app, Some(Vec2::new(3.0, 8.0)));
        let moved = of_editor(&app).into_iter().find(|g| g.part == GripPart::At).unwrap();
        assert_eq!((moved.at.x, moved.at.y), (3.0, 8.0));
    }

    /// A saved Scale action's own fixed base point gets a draggable grip too, committed through
    /// BACTIONTOOL (not BPARAMETER) — the paired Linear parameter gets its own two grips
    /// alongside it, unrelated to this test.
    #[test]
    fn scale_action_gets_one_draggable_base_grip_routed_through_bactiontool() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let line = app.run("line", j!({"points": [[0.0, 0.0], [2.0, 0.0]]})).unwrap();
        let h = line["handles"][0].as_str().unwrap().to_string();
        app.run("block", j!({"name": "B", "base": [0.0, 0.0], "handles": line["handles"], "keep": "retain"})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        app.run("bparameter", j!({"type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0]})).unwrap();
        app.run("bactiontool", j!({"type": "scale", "handles": [h]})).unwrap();
        app.run("bsave", j!({})).unwrap();
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        let grips = of_editor(&app);
        // The Linear parameter's own base+end grips (2) plus the Scale action's own base grip.
        assert_eq!(grips.len(), 3, "{grips:?}");
        let g = grips.iter().find(|g| g.part == GripPart::Base && g.property.is_empty()).cloned().unwrap();
        assert_eq!((g.at.x, g.at.y), (0.0, 0.0));
        start(&mut app, g);
        assert!(dragging(&app));
        finish(&mut app, Some(Vec2::new(4.0, 5.0)));
        assert!(!dragging(&app));
        let moved = of_editor(&app).into_iter().find(|g| g.part == GripPart::Base && g.property.is_empty()).unwrap();
        assert_eq!((moved.at.x, moved.at.y), (4.0, 5.0));
        // The paired Linear parameter's own base is untouched by the action's own edit.
        let param_base = of_editor(&app).into_iter().find(|g| g.part == GripPart::Base && !g.property.is_empty()).unwrap();
        assert_eq!((param_base.at.x, param_base.at.y), (0.0, 0.0));
    }

    /// Open the Block Editor on a fresh block "B" and author+save one Linear parameter paired
    /// with a Stretch action (frame two opposite corners (0,-1)-(3,4)), mirroring
    /// `harness_with_linear` above.
    fn harness_with_stretch() -> CadApp {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let line = app.run("line", j!({"points": [[0.0, 0.0], [2.0, 0.0]]})).unwrap();
        let h = line["handles"][0].as_str().unwrap().to_string();
        app.run("block", j!({"name": "B", "base": [0.0, 0.0], "handles": line["handles"], "keep": "retain"})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        app.run("bparameter", j!({"type": "linear", "base": [0.0, 0.0], "end": [2.0, 0.0]})).unwrap();
        app.run("bactiontool", j!({"type": "stretch", "handles": [h], "frame": [[0.0, -1.0], [3.0, 4.0]]})).unwrap();
        app.run("bsave", j!({})).unwrap();
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        app
    }

    /// A saved Stretch action's own frame corners each get a draggable grip too, committed
    /// through BACTIONTOOL (not BPARAMETER) with the whole frame array, one corner moved — the
    /// paired Linear parameter's own base+end grips are untouched by the edit.
    #[test]
    fn stretch_action_frame_corners_get_draggable_grips_routed_through_bactiontool() {
        let mut app = harness_with_stretch();
        let grips = of_editor(&app);
        // The Linear parameter's own base+end grips (2) plus the Stretch action's own two
        // frame-corner grips.
        assert_eq!(grips.len(), 4, "{grips:?}");
        let frame_grips: Vec<_> = grips.iter().filter(|g| matches!(g.part, GripPart::Frame(_))).collect();
        assert_eq!(frame_grips.len(), 2, "{grips:?}");
        let corner0 = grips.iter().find(|g| g.part == GripPart::Frame(0)).cloned().unwrap();
        assert_eq!((corner0.at.x, corner0.at.y), (0.0, -1.0));
        start(&mut app, corner0);
        assert!(dragging(&app));
        finish(&mut app, Some(Vec2::new(8.0, 9.0)));
        assert!(!dragging(&app));
        let moved0 = of_editor(&app).into_iter().find(|g| g.part == GripPart::Frame(0)).unwrap();
        assert_eq!((moved0.at.x, moved0.at.y), (8.0, 9.0));
        // The other corner stays where it was.
        let corner1 = of_editor(&app).into_iter().find(|g| g.part == GripPart::Frame(1)).unwrap();
        assert_eq!((corner1.at.x, corner1.at.y), (3.0, 4.0));
        // The paired Linear parameter's own base/end are untouched by the action's own edit.
        let param_base = of_editor(&app).into_iter().find(|g| g.part == GripPart::Base && !g.property.is_empty()).unwrap();
        assert_eq!((param_base.at.x, param_base.at.y), (0.0, 0.0));
    }

    /// A hostile or degenerate frame-corner commit (an off-screen/no-target release, or an
    /// engine refusal) never mutates the saved frame.
    #[test]
    fn stretch_frame_drag_with_no_target_point_is_a_no_op() {
        let mut app = harness_with_stretch();
        let corner0 = of_editor(&app).into_iter().find(|g| g.part == GripPart::Frame(0)).unwrap();
        start(&mut app, corner0);
        finish(&mut app, None);
        assert!(!dragging(&app));
        let unchanged = of_editor(&app).into_iter().find(|g| g.part == GripPart::Frame(0)).unwrap();
        assert_eq!((unchanged.at.x, unchanged.at.y), (0.0, -1.0), "unchanged");
    }
}
