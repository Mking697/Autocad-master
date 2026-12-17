//! Add/remove entities from a saved dynamic-block action's own selection, from the Block
//! Editor canvas (`docs/gaps.md`'s F3 row). Engine-side, `edited_action_fields`'s own
//! `handles` field already replaces an action's whole stored selection — this module adds no
//! new engine semantics, only a bounded UI affordance on top of it: right-clicking one of the
//! action's own grips (`crate::bedit_grips::authoring_action_grips`'s base/pivot or frame-
//! corner grips) starts a session seeded with the action's current selection, reusing the
//! editor's completely ordinary click-to-select/Shift-click-to-remove mechanism as the picking
//! UI (nothing new there either), until Enter commits the final selection through BACTIONTOOL's
//! existing-node `{node, handles}` form or Escape cancels, discarding whatever was (de)selected.
//!
//! Scope: only the action kinds `edited_action_fields`'s own selection-editing path admits
//! (Stretch, Move, Rotate, Scale, Flip) are offered; starting a session for any other kind, or
//! for a node with no readable saved action at all, is a safe no-op.

use cadcraft_engine::doc::dynblock::{ActionKind, dynamic_block};

use crate::CadApp;
use crate::bedit_grips::block_and_shift;

/// Whether action `node` (in the Block Editor currently open in `app`) supports selection
/// editing — the same kinds `edited_action_fields`'s own `apply_action_selection` admits: a
/// right-click on any other action's own grip is a plain no-op rather than starting a session
/// BACTIONTOOL would then refuse to commit.
pub(crate) fn editable(app: &CadApp, node: i32) -> bool {
    let Some((block, _)) = block_and_shift(app) else { return false };
    let Ok(st) = app.session.state() else { return false };
    let Some(m) = dynamic_block(&st.doc, &block) else { return false };
    m.actions.iter().any(|a| {
        a.node == node
            && matches!(
                a.kind,
                ActionKind::Stretch { .. } | ActionKind::Move { .. } | ActionKind::Rotate { .. } | ActionKind::Scale { .. } | ActionKind::Flip
            )
    })
}

/// True while an "edit this action's selection" session is open.
pub(crate) fn active(app: &CadApp) -> bool {
    app.canvas.bedit_select_edit.is_some()
}

/// Start a session for action `node`: seed the editor's own ordinary selection with the
/// action's current one (so what's already picked is visibly highlighted), and remember which
/// action the eventual commit targets. A no-op (no session starts) when `node` isn't an
/// editable action, or the Block Editor state can't be read.
pub(crate) fn start(app: &mut CadApp, node: i32) {
    if !editable(app, node) {
        return;
    }
    let Some((block, _)) = block_and_shift(app) else { return };
    let seed = (|| {
        let st = app.session.state().ok()?;
        let m = dynamic_block(&st.doc, &block)?;
        m.actions.iter().find(|a| a.node == node).map(|a| a.selection.clone())
    })();
    let Some(seed) = seed else { return };
    if let Ok(st) = app.session.state_mut() {
        st.selection = seed;
    }
    app.canvas.bedit_select_edit = Some(node);
}

/// Commit the session's final selection (the editor's current ordinary selection, however the
/// user added to or removed from the seeded one) through BACTIONTOOL's existing-node
/// `{node, handles}` form — the same whole-selection-replace shape `edited_action_fields`
/// already supports, no new engine semantics. Any engine refusal (an empty selection, a
/// concurrent edit dropping the node…) is reported, never panicked on. A no-op if no session is
/// open.
pub(crate) fn finish(app: &mut CadApp) {
    let Some(node) = app.canvas.bedit_select_edit.take() else { return };
    let handles: Vec<String> = app.session.state().map(|st| st.selection.iter().map(|h| h.hex()).collect()).unwrap_or_default();
    if let Err(e) = app.run("bactiontool", serde_json::json!({"node": node, "handles": handles})) {
        app.session.echo(e);
    }
}

/// Cancel a session without committing anything (Escape, or the Block Editor closing): whatever
/// is (de)selected on the canvas is simply left as the editor's own ordinary selection.
pub(crate) fn cancel(app: &mut CadApp) {
    app.canvas.bedit_select_edit = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_engine::Session;
    use serde_json::json as j;

    /// Open the Block Editor on a fresh block "B", draw two lines, and author+save a Stretch
    /// action selecting only the first line (paired with a Linear parameter), through the real
    /// BPARAMETER/BACTIONTOOL/BSAVE commands — then close and reopen so the saved graph is
    /// readable the same way `edit_existing_action`'s own precondition requires elsewhere.
    fn harness() -> (CadApp, String, String) {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let a = app.run("line", j!({"points": [[0.0, 0.0], [2.0, 0.0]]})).unwrap();
        let b = app.run("line", j!({"points": [[0.0, 3.0], [2.0, 3.0]]})).unwrap();
        let out_a = a["handles"][0].as_str().unwrap().to_string();
        let out_b = b["handles"][0].as_str().unwrap().to_string();
        app.run("block", j!({"name": "B", "base": [0.0, 0.0], "handles": [out_a, out_b], "keep": "retain"})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        // The block's own entities may not keep the handles their outside originals had (see
        // `crates/engine/tests/bactiontool_existing.rs`'s own `editor_for` harness, which reads
        // them back from the editor's own model the same way, for the same reason); every
        // selection edit below must name handles that really exist in the block being edited.
        let mut inside: Vec<String> = app.session.state().unwrap().doc.model.iter().map(|e| e.handle.hex()).collect();
        inside.sort();
        let (ha, hb) = (inside[0].clone(), inside[1].clone());
        app.run("bparameter", j!({"type": "linear", "base": [0.0, 0.0], "end": [5.0, 0.0]})).unwrap();
        app.run("bactiontool", j!({"type": "stretch", "handles": [ha.clone()], "frame": [[0.0, -1.0], [3.0, 4.0]]})).unwrap();
        app.run("bsave", j!({})).unwrap();
        app.run("bclose", j!({"save": true})).unwrap();
        app.run("bedit", j!({"name": "B"})).unwrap();
        (app, ha, hb)
    }

    fn stretch_node(app: &CadApp) -> i32 {
        let st = app.session.state().unwrap();
        let m = dynamic_block(&st.doc, "B").unwrap();
        m.actions.iter().find(|a| matches!(a.kind, ActionKind::Stretch { .. })).unwrap().node
    }

    #[test]
    fn a_stretch_action_is_editable_and_a_lookup_node_is_not() {
        let (app, ..) = harness();
        let node = stretch_node(&app);
        assert!(editable(&app, node));
        assert!(!editable(&app, node + 100), "no such node");
    }

    #[test]
    fn start_seeds_the_ordinary_selection_with_the_actions_current_one() {
        let (mut app, ha, _hb) = harness();
        let node = stretch_node(&app);
        start(&mut app, node);
        assert!(active(&app));
        assert_eq!(app.canvas.bedit_select_edit, Some(node));
        let sel = app.session.state().unwrap().selection.clone();
        assert_eq!(sel.len(), 1);
        assert_eq!(sel[0].hex(), ha);
    }

    #[test]
    fn adding_a_second_entity_then_finishing_replaces_the_saved_selection() {
        let (mut app, ha, hb) = harness();
        let node = stretch_node(&app);
        start(&mut app, node);
        // Simulate the ordinary canvas selection gaining the second line (a plain Shift-click
        // add, already supported elsewhere — this test exercises only the session's own seed
        // and commit, not the click router).
        app.session.state_mut().unwrap().selection.push(cadcraft_doc::Handle::parse_hex(&hb).unwrap());
        finish(&mut app);
        assert!(!active(&app));
        let st = app.session.state().unwrap();
        let m = dynamic_block(&st.doc, "B").unwrap();
        let a = m.actions.iter().find(|a| a.node == node).unwrap();
        let mut got: Vec<String> = a.selection.iter().map(|h| h.hex()).collect();
        got.sort();
        let mut want = vec![ha, hb];
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn removing_the_only_entity_then_finishing_is_refused_without_mutation() {
        let (mut app, ha, _hb) = harness();
        let node = stretch_node(&app);
        start(&mut app, node);
        app.session.state_mut().unwrap().selection.clear();
        finish(&mut app);
        assert!(!active(&app));
        // BACTIONTOOL refuses an empty selection (`apply_action_selection`'s own check); the
        // saved action keeps its original single-entity selection, not an empty one.
        let st = app.session.state().unwrap();
        let m = dynamic_block(&st.doc, "B").unwrap();
        let a = m.actions.iter().find(|a| a.node == node).unwrap();
        assert_eq!(a.selection.iter().map(|h| h.hex()).collect::<Vec<_>>(), vec![ha]);
    }

    #[test]
    fn cancel_discards_the_session_without_committing_anything() {
        let (mut app, ha, hb) = harness();
        let node = stretch_node(&app);
        start(&mut app, node);
        app.session.state_mut().unwrap().selection.push(cadcraft_doc::Handle::parse_hex(&hb).unwrap());
        cancel(&mut app);
        assert!(!active(&app));
        let st = app.session.state().unwrap();
        let m = dynamic_block(&st.doc, "B").unwrap();
        let a = m.actions.iter().find(|a| a.node == node).unwrap();
        assert_eq!(a.selection.iter().map(|h| h.hex()).collect::<Vec<_>>(), vec![ha]);
    }

    #[test]
    fn starting_a_session_for_a_non_editable_node_is_a_no_op_not_a_crash() {
        let (mut app, ..) = harness();
        start(&mut app, 999_999);
        assert!(!active(&app));
    }
}
