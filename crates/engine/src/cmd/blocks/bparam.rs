//! BPARAMETER and BACTIONTOOL: author one parameter and its paired action into the block being
//! edited (BEDIT). Linear, Rotation, XY, Polar, Alignment, Point, Flip, BasePoint, Lookup and
//! Visibility placement (and paired-action selection, where one exists) have interactive prompt
//! machines; JSON calls run immediately. Lookup's own click only places its `at` point — its
//! paired input parameter and lookup table still need the structured BACTIONTOOL (type "lookup")
//! JSON call; see that call site's own doc comment. Once that call has authored a pending Lookup
//! action, a follow-up call to the same id (omitting `input`) edits its `rows`/`unmatched`/`name`
//! in place instead of re-authoring the input parameter — the UI path the Block Authoring
//! Palette's row editor (`cadcraft_ui_egui::authoring_palette`) uses for add/remove/edit-row,
//! Save Table before BSAVE. Visibility's own click also places only its
//! `at` point, defaulting `controlled` to the current selection and authoring a minimal usable
//! pair of states ("Visible1" showing every controlled handle, "Visible2" showing none); editing
//! that pair further — renaming a state, adding or removing one, or changing which of
//! `controlled`'s own handles a state shows — is `bparameter.visibility.states`'s own job while
//! the parameter remains pending in BEDIT (BSAVE can be repeated to update that pair; BCLOSE
//! ends this edit). The Block Authoring Palette's states-list editor uses that command; it never
//! adds newly-controlled objects. Editing states on an older, non-pending saved graph remains
//! unavailable here — see `run_bparameter_visibility_states`'s scope. Saved-graph parameter and
//! action fields are edited in place without graph regeneration. Fresh pending authoring is written on
//! BSAVE/BSAVEAS (`cadcraft_doc::dynblock::author_*`). No draggable graph editor is provided.

use cadcraft_doc::dynblock::{
    AlignmentParam, ArrayAction, BasePointParam, FlipAction, FlipParam, LinearParam, LookupAction, LookupParam, MoveAction, PointParam, PolarParam,
    RotateAction, RotationParam, ScaleAction, StretchAction, ValueSet, VisibilityParam, VisibilityStateDef, XyParam,
};
use cadcraft_doc::{EntityKind, Handle};
use cadcraft_geom::Vec2;
use serde_json::{Value, json};

/// The graph id BPARAMETER's/BACTIONTOOL's own new parameter would get in the block currently
/// open in the Block Editor: continuing after whichever pairs are already saved there (see
/// `cadcraft_doc::dynblock::author`'s own fresh-vs-append rule, which this mirrors exactly), or
/// 1 when nothing is authored yet. The authoring itself doesn't happen until BSAVE (`compose`);
/// this is purely the id BPARAMETER's/BACTIONTOOL's own JSON response reports back, computed
/// the same way so it never drifts from what BSAVE will actually write.
fn next_graph_node(s: &Session) -> i32 {
    let Ok(st) = s.state() else { return 1 };
    let Some(be) = &st.block_edit else { return 1 };
    let record: &str = if be.current { "*Model_Space" } else { be.name.as_str() };
    let Ok(doc) = s.doc() else { return 1 };
    cadcraft_doc::dynblock::dynamic_block(doc, record)
        .map(|m| m.parameters.iter().map(|p| p.node).chain(m.actions.iter().map(|a| a.node)).max().unwrap_or(0) + 1)
        .unwrap_or(1)
}

use super::bedit::editing;
use crate::blockedit::{PendingAction, PendingParam};
use crate::cmd::curves::handle_value;
use crate::cmd::helpers::v3;
use crate::cmd::{CommandSpec, bad, bool_or, point_req, points_param, str_param, targets};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("bparameter", "Parameter", run_bparameter)
            .menu(&["Tools", "Block Editor", "Parameter", "Linear"])
            .alias(&["param"])
            .params(
                "{type: \"linear\" | \"point\" | \"visibility\" | \"rotation\" | \"flip\" | \"xy\" | \"polar\" | \"alignment\" | \"basepoint\" | \"lookup\" (default \"linear\"), base: [x,y], end: [x,y], label? (default \"Distance1\"), description?, fromMidpoint?: bool (default false), minimum?/maximum?: number (either bound alone is fine), increment?: number (> 0), list?: [number,…] (an allowed-values list; overrides minimum/maximum/increment when given)} for linear; {type: \"point\", at: [x,y], label? (default \"Position1\"), description?} for point; {type: \"visibility\", at: [x,y], label? (default \"Visibility1\"), description?, controlled?: [handle,…] (default the current selection), states: [{name, visible: [handle,…]}, …] (at least 2)} for visibility; {type: \"rotation\", base: [x,y], end: [x,y] (sets the starting angle and radius), label? (default \"Angle1\"), description?, minimum?/maximum?/increment?: number in degrees (either bound alone is fine), list?: [number,…] (degrees; overrides minimum/maximum/increment when given)} for rotation; {type: \"flip\", base: [x,y], end: [x,y] (the reflection line), label? (default \"Flip1\"), description?, baseStateLabel? (default \"Not flipped\"), flippedStateLabel? (default \"Flipped\")} for flip; {type: \"xy\", base: [x,y], end: [x,y], label? (default \"Position1\"), description?} for xy (shared label prefix for separate X/Y properties; native interoperability unverified); {type: \"polar\", base: [x,y], end: [x,y] (sets the starting distance and angle), label? (default \"Distance1\"), description?} for polar (shown on a reference as one combined distance+angle stretch grip; native interoperability unverified); {type: \"alignment\", base: [x,y], end: [x,y] (the alignment direction)} for alignment (pairs with no action; shows no Properties-palette entry, matching real AutoCAD; dragging its grip and the geometry-snap behaviour are not acted on yet); {type: \"basepoint\", at: [x,y]} for basepoint (moves the block's own base point; pairs with no action; shows no Properties-palette entry, matching real AutoCAD); {type: \"lookup\", at: [x,y], label? (default \"Lookup1\"), description?} for lookup (pairs with a Lookup action — BACTIONTOOL type \"lookup\" — whose paired input Linear parameter and row table travel inside that call); existing-graph metadata/geometry/value-set edit: {node: integer, label?: string, description?: string, base?: [x,y], end?: [x,y], at?: [x,y], minimum?/maximum?/increment?: number, list?: [number,…]} (Linear/Rotation/Point/Flip/Lookup only; base/end for two-point kinds, at for Point/Lookup, minimum/maximum/increment/list for Linear/Rotation only — degrees for Rotation, same convention as fresh authoring; value-set editing refuses if the stored data isn't exactly this build's own canonical layout; no other structural changes) → {node}",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(LinearParameterM::default()))),
        CommandSpec::new("bparameter.rotation", "Rotation", run_bparameter_rotation)
            .menu(&["Tools", "Block Editor", "Parameter", "Rotation"])
            .params(
                "{base: [x,y], end: [x,y] (sets the starting angle and radius), label? (default \\\"Angle1\\\"), description?, minimum?/maximum?/increment?: number in degrees (either bound alone is fine), list?: [number,…] (degrees; overrides minimum/maximum/increment when given)} — same shape as BPARAMETER's type:\\\"rotation\\\" (`type` defaults to \\\"rotation\\\" here); existing-node edits: see BPARAMETER",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(RotationParameterM::default()))),
        CommandSpec::new("bparameter.xy", "XY", run_bparameter_xy)
            .menu(&["Tools", "Block Editor", "Parameter", "XY"])
            .params(
                "{base: [x,y], end: [x,y], label? (default \\\"Position1\\\"), description?} — same shape as BPARAMETER's type:\\\"xy\\\" (`type` defaults to \\\"xy\\\" here); existing-node edits: see BPARAMETER",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(XyParameterM::default()))),
        CommandSpec::new("bparameter.polar", "Polar", run_bparameter_polar)
            .menu(&["Tools", "Block Editor", "Parameter", "Polar"])
            .params(
                "{base: [x,y], end: [x,y] (sets the starting distance and angle), label? (default \"Distance1\"), description?} — same shape as BPARAMETER's type:\"polar\" (`type` defaults to \"polar\" here); existing-node edits: see BPARAMETER",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(PolarParameterM::default()))),
        CommandSpec::new("bparameter.alignment", "Alignment", run_bparameter_alignment)
            .menu(&["Tools", "Block Editor", "Parameter", "Alignment"])
            .params(
                "{base: [x,y], end: [x,y] (the alignment direction)} — same shape as BPARAMETER's type:\"alignment\" (`type` defaults to \"alignment\" here); pairs with no action (BACTIONTOOL refuses it); shows no Properties-palette entry, matching real AutoCAD",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(AlignmentParameterM::default()))),
        CommandSpec::new("bparameter.point", "Point", run_bparameter_point)
            .menu(&["Tools", "Block Editor", "Parameter", "Point"])
            .params(
                "{at: [x,y], label? (default \"Position1\"), description?} — same shape as BPARAMETER's type:\"point\" (`type` defaults to \"point\" here); existing-node edits: see BPARAMETER",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(PointParameterM))),
        CommandSpec::new("bparameter.flip", "Flip", run_bparameter_flip)
            .menu(&["Tools", "Block Editor", "Parameter", "Flip"])
            .params(
                "{base: [x,y], end: [x,y] (the reflection line), label? (default \"Flip1\"), description?, baseStateLabel? (default \"Not flipped\"), flippedStateLabel? (default \"Flipped\")} — same shape as BPARAMETER's type:\"flip\" (`type` defaults to \"flip\" here); existing-node edits: see BPARAMETER",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(FlipParameterM::default()))),
        CommandSpec::new("bparameter.basepoint", "Base Point", run_bparameter_basepoint)
            .menu(&["Tools", "Block Editor", "Parameter", "Base Point"])
            .params(
                "{at: [x,y]} — same shape as BPARAMETER's type:\"basepoint\" (`type` defaults to \"basepoint\" here); moves the block's own base point; pairs with no action",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(BasePointParameterM))),
        CommandSpec::new("bparameter.lookup", "Lookup", run_bparameter_lookup)
            .menu(&["Tools", "Block Editor", "Parameter", "Lookup"])
            .params(
                "{at: [x,y], label? (default \"Lookup1\"), description?} — same shape as BPARAMETER's type:\"lookup\" (`type` defaults to \"lookup\" here); pairs with a Lookup action (BACTIONTOOL type \"lookup\"); the interactive BACTIONTOOL click-to-place version authors its paired input parameter from two points and a minimal 2-row default table automatically (full customization — more rows, renaming, a non-Linear input — still needs the JSON form); existing-node edits: see BPARAMETER",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(LookupParameterM))),
        CommandSpec::new("bparameter.visibility", "Visibility", run_bparameter_visibility)
            .menu(&["Tools", "Block Editor", "Parameter", "Visibility"])
            .params(
                "{at: [x,y], label? (default \"Visibility1\"), description?, controlled?: [handle,…] (default the current selection), states: [{name, visible: [handle,…]}, …] (2–64)} — same shape as BPARAMETER type:\"visibility\" (`type` defaults to \"visibility\" here; `states` required for this JSON form); the interactive click-to-place version starts with two states (\"Visible1\" showing all controlled handles, \"Visible2\" showing none). Edit their names, count and per-state visibility in the Block Authoring Palette or through bparameter.visibility.states while the parameter remains pending in BEDIT; existing-node edits: see BPARAMETER",
            )
            .enabled(editing)
            .interactive(|_| Ok(Box::new(VisibilityParameterM))),
        CommandSpec::new("bparameter.visibility.states", "Visibility States", run_bparameter_visibility_states)
            .params(
                "{states: [{name, visible: [handle,…]}, …]} (2–64 states) — replaces the current pending Visibility parameter's states within the open BEDIT session; after BSAVE, another edit followed by BSAVE updates the same pair. Each state's visible handles must already be in `controlled`. An older saved graph with no pending Visibility parameter cannot be edited here; this command does not add controlled objects.",
            )
            .enabled(has_pending_visibility),
        CommandSpec::new("bparameter.visibility.preview", "Visibility State Preview", run_bparameter_visibility_preview)
            .params(
                "{state: string | null} — AutoCAD's own Visibility States ribbon control: while a Visibility parameter is pending in this BEDIT session, hides every one of its controlled objects that isn't in the named state (any object NOT under visibility control always stays visible); `null` (or omitting `state`) clears the preview back to showing every controlled object. Scope matches `bparameter.visibility.states`: only the still-pending parameter, not an older saved graph. Implemented through `Drawing::hidden_objects` (the same mechanism as ISOLATEOBJECTS/HIDEOBJECTS), on the editor's own live document only — BSAVE/BCLOSE never carry it into the block or the host drawing.",
            )
            .enabled(has_pending_visibility),
        CommandSpec::new("bparameter.remove", "Remove Parameter", run_bparameter_remove)
            .params(
                "{node: integer, cascade?: bool (default false)} — removes an existing saved parameter node from the block currently open in BEDIT (general graph editing: the parameter/action pairing is no longer append-only). Refuses, changing nothing, when the node doesn't exist or is ambiguous, or when any action still connects to it (its own driving connection, a Rotate/Scale base-point connection, or a Lookup table column) and `cascade` isn't `true` — the error names every dependent action by node and name. `cascade: true` removes the parameter and every dependent action together in one step (never leaves a dangling reference). Unavailable while a BPARAMETER/BACTIONTOOL authoring is still pending in this BEDIT session (close and reopen first).",
            )
            .enabled(editing),
        CommandSpec::new("bactiontool.remove", "Remove Action", run_bactiontool_remove)
            .params(
                "{node: integer} — removes an existing saved action node from the block currently open in BEDIT. No other graph member can depend on an action, so this never cascades or reports a dependent. Refuses, changing nothing, when the node doesn't exist or is ambiguous. Unavailable while a BPARAMETER/BACTIONTOOL authoring is still pending in this BEDIT session (close and reopen first).",
            )
            .enabled(editing),
        CommandSpec::new("bactiontool.rewire", "Rewire Action", run_bactiontool_rewire)
            .params(
                "{node: integer, target: integer} — reconnects an existing saved action's own main data connection(s) from whichever single parameter node it currently follows to a different parameter node (`target`) in the same block: the general-graph-editing connection-rewiring operation. Available for Stretch, Move, Array, PolarStretch, Rotate, Scale and Flip actions (not Lookup — its table has its own separate input columns; remove and re-author it with `bactiontool` type \"lookup\" instead). Refuses, changing nothing, when the action node doesn't exist or is ambiguous, its connections don't already all name one single parameter (an unsupported, non-self-authored shape), `target` doesn't name an existing parameter node in this block, or `target`'s own kind cannot drive this action (e.g. rewiring a Rotate/Scale action to a one-point Point/BasePoint parameter, or a Flip action to anything but another Flip parameter). Rewiring to the parameter already connected is a harmless no-op. Unavailable while a BPARAMETER/BACTIONTOOL authoring is still pending in this BEDIT session (close and reopen first).",
            )
            .enabled(editing),
        CommandSpec::new("bactiontool", "Action Tool", run_bactiontool)
            .menu(&["Tools", "Block Editor", "Action Tool", "Stretch"])
            .alias(&["actiontool"])
            .params(
                "{type: \"stretch\" | \"move\" | \"rotate\" | \"flip\" | \"scale\" | \"array\" | \"lookup\" (default matches the pending parameter), handles? | handle? (default the current selection): the objects it moves/rotates/mirrors/scales/repeats, frame?: [[x,y],[x,y],…] (2 opposite corners, or a polygon; required for \"stretch\", unused for \"move\"/\"rotate\"/\"flip\"/\"scale\"/\"array\"/\"lookup\"), columnSpacing? (number > 0, default 1; \"array\" only: the repeat distance along the paired Point or Xy parameter's own X displacement), rowSpacing? (number >= 0, default 0 meaning no row axis; \"array\" only: the repeat distance along the Y displacement, independent of columnSpacing — a real 2D grid, tiled on both axes at once when both displacements move), name? (default \"Stretch1\"/\"Move1\"/\"Rotate1\"/\"Flip1\"/\"Scale1\"/\"Array1\"/\"Lookup1\"); \"lookup\" only: input: {base: [x,y], end: [x,y], label?, description?, fromMidpoint?} (the paired input Linear parameter, authored alongside the table), rows: [[inputValue, outputValue], …] (at least 1, at most 2000; each cell a string or number), unmatched? (default \"Custom\") — no selection/frame; a Lookup action sets another parameter's value rather than moving geometry; the interactive click-to-place version authors a minimal 2-row default table from two picked points, full customization needs this JSON form; once a Lookup action is already pending (this same BEDIT session, not yet closed), a follow-up \"lookup\" call may omit `input` to edit that pending action's `rows`/`unmatched`/`name` in place (reusing its already-authored input parameter) — any of those three fields left out then keeps its current value instead of resetting to the create-path default, which is how the Block Authoring Palette's row editor saves table edits before BSAVE}; saved-action edit: {node: integer, base?: [x,y,z?], frame?: [[x,y],…] (at least 2 points; Stretch only, replaces the frame wholesale through the stored `72,(1011,1021)*n` region), handles? | handle?} (base edits only CURRENT fixed pivot 1011/1021/1031 for Rotate/Scale, requiring unique existing finite coordinates in AcDbBlockActionWithBasePt; omitted Z means zero; base/frame-only preserves stored selection; selection-only defaults to current selection, 1-10000 distinct entities in the edited block, Stretch/Move/Rotate/Scale/Flip only, requiring this build's common action layout; edits compose without changing connections, 1012/1022/1032, 280, glyphs, vertex restrictions or (besides frame) the frame's own point count; native base-point modes are not modeled) → {node}; saved Lookup table edit: {node: integer, rows?: [[inputValue, outputValue],…], unmatched?: string, name?: string} (only canonical two-column tables, no input/column rewiring; 1..2000 nonempty rows) → {node}",
            )
            .enabled(has_parameter)
            .interactive(|s| {
                let be = s.state()?.block_edit.as_ref().ok_or_else(|| bad("bactiontool", "The Block Editor is not open."))?;
                match be.pending_param {
                    // Linear defaults to Stretch; its first-frame prompt also offers Scale.
                    Some(PendingParam::Linear(_)) => Ok(Box::new(StretchActionM::default()) as Box<dyn Interactive>),
                    Some(PendingParam::Point(_) | PendingParam::Xy(_) | PendingParam::Polar(_)) => Ok(Box::new(SelectOnlyActionM::new("move"))),
                    Some(PendingParam::Rotation(_)) => Ok(Box::new(SelectOnlyActionM::new("rotate"))),
                    Some(PendingParam::Flip(_)) => Ok(Box::new(SelectOnlyActionM::new("flip"))),
                    Some(PendingParam::Visibility(_)) => Err(bad("bactiontool", "A Visibility parameter pairs with no action.")),
                    Some(PendingParam::Alignment(_)) => Err(bad("bactiontool", "An Alignment parameter pairs with no action.")),
                    Some(PendingParam::BasePoint(_)) => Err(bad("bactiontool", "A BasePoint parameter pairs with no action.")),
                    Some(PendingParam::Lookup(_)) => Ok(Box::new(LookupActionM::default())),
                    None => Err(bad("bactiontool", "Add a parameter first (BPARAMETER).")),
                }
            }),
    ]
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
#[derive(Default)]
struct LinearParameterM {
    base: Option<Vec2>,
}

impl Interactive for LinearParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.base {
            None => Prompt::new("Specify start point of Linear parameter", Accept::POINT),
            Some(base) => Prompt::new("Specify endpoint of Linear parameter", Accept::POINT).base(base),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                match self.base {
                    None => {
                        self.base = Some(point);
                        Ok(Step::Continue)
                    }
                    Some(base) => {
                        // Use the JSON run's validation and defaults, including same-point
                        // rejection. An error keeps the endpoint prompt available for retry.
                        run_bparameter(s, &json!({"base": [base.x, base.y], "end": [point.x, point.y]}))?;
                        Ok(Step::Done)
                    }
                }
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.base {
            Some(base) if cursor.is_finite() => vec![crate::cmd::helpers::line(base, cursor)],
            _ => Vec::new(),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
/// Base and radius point define the parameter's starting angle and radius, mirroring
/// [`LinearParameterM`]'s own two-point shape exactly.
#[derive(Default)]
struct RotationParameterM {
    base: Option<Vec2>,
}

impl Interactive for RotationParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.base {
            None => Prompt::new("Specify base point of Rotation parameter", Accept::POINT),
            Some(base) => Prompt::new("Specify radius point of Rotation parameter", Accept::POINT).base(base),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                match self.base {
                    None => {
                        self.base = Some(point);
                        Ok(Step::Continue)
                    }
                    Some(base) => {
                        // Use the JSON run's validation and defaults, including same-point
                        // rejection. An error keeps the radius-point prompt available for retry.
                        run_bparameter(s, &json!({"type": "rotation", "base": [base.x, base.y], "end": [point.x, point.y]}))?;
                        Ok(Step::Done)
                    }
                }
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.base {
            Some(base) if cursor.is_finite() => vec![crate::cmd::helpers::line(base, cursor)],
            _ => Vec::new(),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
/// Base and position point define the parameter's horizontal/vertical distances, mirroring
/// [`LinearParameterM`]'s own two-point shape exactly (the native XY parameter reads two
/// points too, even though a reference shows only one combined position grip — see
/// `ParameterKind::Xy`'s own doc comment in `crates/doc/src/dynblock.rs`).
#[derive(Default)]
struct XyParameterM {
    base: Option<Vec2>,
}

impl Interactive for XyParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.base {
            None => Prompt::new("Specify base point of XY parameter", Accept::POINT),
            Some(base) => Prompt::new("Specify position point of XY parameter", Accept::POINT).base(base),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                match self.base {
                    None => {
                        self.base = Some(point);
                        Ok(Step::Continue)
                    }
                    Some(base) => {
                        // Use the JSON run's validation and defaults, including same-point
                        // rejection. An error keeps the position-point prompt available for retry.
                        run_bparameter(s, &json!({"type": "xy", "base": [base.x, base.y], "end": [point.x, point.y]}))?;
                        Ok(Step::Done)
                    }
                }
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.base {
            Some(base) if cursor.is_finite() => vec![crate::cmd::helpers::line(base, cursor)],
            _ => Vec::new(),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
/// Base and end point define the parameter's starting distance and angle, mirroring
/// [`RotationParameterM`]'s own two-point shape exactly (Polar is shown on a reference as one
/// combined distance+angle stretch grip — see `ParameterKind::Polar`'s own doc comment in
/// `crates/doc/src/dynblock.rs`).
#[derive(Default)]
struct PolarParameterM {
    base: Option<Vec2>,
}

impl Interactive for PolarParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.base {
            None => Prompt::new("Specify base point of Polar parameter", Accept::POINT),
            Some(base) => Prompt::new("Specify endpoint of Polar parameter", Accept::POINT).base(base),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                match self.base {
                    None => {
                        self.base = Some(point);
                        Ok(Step::Continue)
                    }
                    Some(base) => {
                        // Use the JSON run's validation and defaults, including same-point
                        // rejection. An error keeps the endpoint prompt available for retry.
                        run_bparameter(s, &json!({"type": "polar", "base": [base.x, base.y], "end": [point.x, point.y]}))?;
                        Ok(Step::Done)
                    }
                }
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.base {
            Some(base) if cursor.is_finite() => vec![crate::cmd::helpers::line(base, cursor)],
            _ => Vec::new(),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
/// Two points author the paired input Linear parameter (base/end), mirroring
/// [`LinearParameterM`]'s own shape exactly; a minimal 2-row default table is authored
/// automatically (distance 0 -> "State1", the picked distance -> "State2", unmatched "Custom")
/// — the same "interactive click-to-place authors a sensible minimal default; full
/// customization (more rows, renaming, a non-Linear input) still needs the JSON form" pattern
/// already established for Visibility (see `VisibilityParameterM`/`bparameter.visibility`'s own
/// doc comment).
#[derive(Default)]
struct LookupActionM {
    base: Option<Vec2>,
}

impl Interactive for LookupActionM {
    fn name(&self) -> &'static str {
        "BACTIONTOOL"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.base {
            None => Prompt::new("Specify start point of Lookup input parameter", Accept::POINT),
            Some(base) => Prompt::new("Specify endpoint of Lookup input parameter", Accept::POINT).base(base),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bactiontool", "Requires a finite point."));
                }
                match self.base {
                    None => {
                        self.base = Some(point);
                        Ok(Step::Continue)
                    }
                    Some(base) => {
                        // Use the JSON run's validation and defaults, including same-point
                        // rejection. An error keeps the endpoint prompt available for retry.
                        let distance = (point - base).len();
                        run_bactiontool(
                            s,
                            &json!({
                                "type": "lookup",
                                "input": {"base": [base.x, base.y], "end": [point.x, point.y]},
                                "rows": [["0", "State1"], [distance.to_string(), "State2"]],
                                "unmatched": "Custom",
                            }),
                        )?;
                        Ok(Step::Done)
                    }
                }
            }
            _ => Err(bad("bactiontool", "Requires a point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.base {
            Some(base) if cursor.is_finite() => vec![crate::cmd::helpers::line(base, cursor)],
            _ => Vec::new(),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
/// Base and end point define the alignment direction, mirroring [`PolarParameterM`]'s own
/// two-point shape exactly. An Alignment parameter pairs with no action (see
/// [`cadcraft_doc::dynblock::AlignmentParam`]'s own doc comment), so BACTIONTOOL refuses it.
#[derive(Default)]
struct AlignmentParameterM {
    base: Option<Vec2>,
}

impl Interactive for AlignmentParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.base {
            None => Prompt::new("Specify base point of Alignment parameter", Accept::POINT),
            Some(base) => Prompt::new("Specify alignment direction point", Accept::POINT).base(base),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                match self.base {
                    None => {
                        self.base = Some(point);
                        Ok(Step::Continue)
                    }
                    Some(base) => {
                        // Use the JSON run's validation and defaults, including same-point
                        // rejection. An error keeps the direction-point prompt available for retry.
                        run_bparameter(s, &json!({"type": "alignment", "base": [base.x, base.y], "end": [point.x, point.y]}))?;
                        Ok(Step::Done)
                    }
                }
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.base {
            Some(base) if cursor.is_finite() => vec![crate::cmd::helpers::line(base, cursor)],
            _ => Vec::new(),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
/// A single click places the point — unlike the two-point parameters above, Point has no
/// direction/extent of its own (see [`cadcraft_doc::dynblock::PointParam`]'s own doc comment).
#[derive(Default)]
struct PointParameterM;

impl Interactive for PointParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Specify parameter location", Accept::POINT)
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                run_bparameter(s, &json!({"type": "point", "at": [point.x, point.y]}))?;
                Ok(Step::Done)
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion.
/// Base and end point define the reflection line, mirroring [`AlignmentParameterM`]'s own
/// two-point shape exactly.
#[derive(Default)]
struct FlipParameterM {
    base: Option<Vec2>,
}

impl Interactive for FlipParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.base {
            None => Prompt::new("Specify base point of Flip parameter", Accept::POINT),
            Some(base) => Prompt::new("Specify endpoint of Flip parameter", Accept::POINT).base(base),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                match self.base {
                    None => {
                        self.base = Some(point);
                        Ok(Step::Continue)
                    }
                    Some(base) => {
                        // Use the JSON run's validation and defaults, including same-point
                        // rejection. An error keeps the endpoint prompt available for retry.
                        run_bparameter(s, &json!({"type": "flip", "base": [base.x, base.y], "end": [point.x, point.y]}))?;
                        Ok(Step::Done)
                    }
                }
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.base {
            Some(base) if cursor.is_finite() => vec![crate::cmd::helpers::line(base, cursor)],
            _ => Vec::new(),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion. A
/// single click places the block's own base point, mirroring [`PointParameterM`]'s single-click
/// shape (see [`cadcraft_doc::dynblock::BasePointParam`]'s own doc comment).
#[derive(Default)]
struct BasePointParameterM;

impl Interactive for BasePointParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Specify parameter location", Accept::POINT)
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                run_bparameter(s, &json!({"type": "basepoint", "at": [point.x, point.y]}))?;
                Ok(Step::Done)
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion. A
/// single click places the `at` point for a Lookup parameter — like [`PointParameterM`]/
/// [`BasePointParameterM`], no direction/extent of its own. Its paired input Linear parameter
/// and row table remain JSON-only (BACTIONTOOL type "lookup"): see the module doc comment.
#[derive(Default)]
struct LookupParameterM;

impl Interactive for LookupParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Specify parameter location", Accept::POINT)
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                run_bparameter(s, &json!({"type": "lookup", "at": [point.x, point.y]}))?;
                Ok(Step::Done)
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }
}

/// Pick state stays local: neither pending authoring nor drawing changes before completion. A
/// single click places the `at` point — like [`PointParameterM`]/[`LookupParameterM`], no
/// direction/extent of its own. `controlled` isn't asked for separately: it defaults to the
/// current selection, the same default `run_bparameter`'s own visibility branch already applies
/// through [`targets`] for a bare JSON call that omits `handles`/`handle`. `states` can't
/// reasonably be authored with one mouse click (each needs its own name and its own visible-set
/// of handles), so this click creates a minimal, immediately usable pair instead: "Visible1"
/// showing every controlled handle, "Visible2" showing none — a real, working Visibility
/// parameter exists the moment the click lands, rather than leaving the drawing in a half-typed
/// state. Renaming either state, adding more states, or changing which handles a state shows
/// beyond this starting pair goes through `bparameter.visibility.states` instead — the Block
/// Authoring Palette's states-list editor calls it directly while this parameter remains pending
/// in BEDIT; saving and editing again within the same session is supported (BSAVE replaces the
/// same pair). The editor only toggles already-controlled handles; an older non-pending graph's
/// states still require a separate editing feature.
#[derive(Default)]
struct VisibilityParameterM;

impl Interactive for VisibilityParameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Specify parameter location", Accept::POINT)
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(point) => {
                if !point.is_finite() {
                    return Err(bad("bparameter", "Requires a finite point."));
                }
                let visible: Vec<Value> = s.selection().iter().map(|h| Value::String(h.hex())).collect();
                run_bparameter(
                    s,
                    &json!({
                        "type": "visibility",
                        "at": [point.x, point.y],
                        "states": [
                            {"name": "Visible1", "visible": visible},
                            {"name": "Visible2", "visible": []},
                        ],
                    }),
                )?;
                Ok(Step::Done)
            }
            _ => Err(bad("bparameter", "Requires a point.")),
        }
    }
}

/// Selection uses Session's shared pick/window modes and SelectPhase's add/remove/undo.
/// Only a completed frame changes pending authoring; previews never clone selected geometry.
#[derive(Default)]
struct StretchActionM {
    sel: crate::cmd::machines::SelectPhase,
    first: Option<Vec2>,
}

impl StretchActionM {
    // Same supported coordinate range as the existing XCLIP frame machine. This keeps
    // preview/render arithmetic bounded even for finite-but-overflowing hostile inputs.
    fn valid_point(p: Vec2) -> bool {
        p.is_finite() && p.x.abs() <= 1e12 && p.y.abs() <= 1e12
    }
}

impl Interactive for StretchActionM {
    fn name(&self) -> &'static str {
        "BACTIONTOOL"
    }

    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = crate::cmd::machines::SelectPhase::begin(s);
        Ok(Step::Continue)
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        if !self.sel.done {
            return self.sel.prompt();
        }
        match self.first {
            None => Prompt::new("Specify first corner of Stretch frame", Accept::POINT).kw(&["Scale"]),
            Some(a) => Prompt::new("Specify opposite corner of Stretch frame", Accept::POINT).corner(a),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if !self.sel.done {
            return match self.sel.feed(s, &i)? {
                crate::cmd::machines::SelOutcome::More | crate::cmd::machines::SelOutcome::Done(_) => Ok(Step::Continue),
                crate::cmd::machines::SelOutcome::Empty => {
                    self.sel.done = false;
                    Err(bad("bactiontool", "Select at least one object for the Stretch action."))
                }
            };
        }
        match i {
            Input::Keyword(keyword) if self.first.is_none() && keyword.eq_ignore_ascii_case("Scale") => {
                run_bactiontool(s, &json!({"type":"scale", "handles":self.sel.picked.iter().map(|h| h.hex()).collect::<Vec<_>>()}))?;
                s.set_selection(Vec::new());
                Ok(Step::Done)
            }
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            Input::Point(b) if Self::valid_point(b) => match self.first {
                None => {
                    self.first = Some(b);
                    Ok(Step::Continue)
                }
                Some(a) => {
                    if (b.x - a.x).abs() <= 1e-9 || (b.y - a.y).abs() <= 1e-9 {
                        return Err(bad("bactiontool", "Stretch frame must have nonzero width and height."));
                    }
                    run_bactiontool(
                        s,
                        &json!({
                            "type": "stretch",
                            "handles": self.sel.picked.iter().map(|h| h.hex()).collect::<Vec<_>>(),
                            "frame": [[a.x, a.y], [b.x, b.y]],
                        }),
                    )?;
                    Ok(Step::Done)
                }
            },
            _ => Err(bad("bactiontool", "Requires a finite point.")),
        }
    }

    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.first {
            Some(a) if Self::valid_point(cursor) => vec![crate::cmd::helpers::lwpoly(crate::cmd::helpers::rect_vertices(a, cursor), true)],
            _ => Vec::new(),
        }
    }
}

/// Move/Rotate/Flip need only a selection (their base point/reflection line already comes from
/// the paired parameter): "Select objects", Enter runs BACTIONTOOL on the picked set at once,
/// mirroring `SelectRun`'s own shape (`cmd::machines`) but for a type this crate authors rather
/// than a registered command id.
struct SelectOnlyActionM {
    kind: &'static str,
    sel: crate::cmd::machines::SelectPhase,
}

impl SelectOnlyActionM {
    fn new(kind: &'static str) -> Self {
        SelectOnlyActionM { kind, sel: crate::cmd::machines::SelectPhase::default() }
    }

    fn finish(&self, s: &mut Session) -> Result<()> {
        run_bactiontool(s, &json!({ "type": self.kind, "handles": self.sel.picked.iter().map(|h| h.hex()).collect::<Vec<_>>() }))?;
        s.set_selection(Vec::new());
        Ok(())
    }
}

impl Interactive for SelectOnlyActionM {
    fn name(&self) -> &'static str {
        "BACTIONTOOL"
    }

    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = crate::cmd::machines::SelectPhase::begin(s);
        if self.sel.done {
            self.finish(s)?;
            return Ok(Step::Done);
        }
        Ok(Step::Continue)
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        self.sel.prompt()
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match self.sel.feed(s, &i)? {
            crate::cmd::machines::SelOutcome::More => Ok(Step::Continue),
            crate::cmd::machines::SelOutcome::Empty => {
                self.sel.done = false;
                Err(bad("bactiontool", "Select at least one object for the action."))
            }
            crate::cmd::machines::SelOutcome::Done(_) => {
                self.finish(s)?;
                Ok(Step::Done)
            }
        }
    }
}

/// BACTIONTOOL needs either pending parameter authoring or saved actions to edit. The
/// interactive factory still requires a pending parameter; saved-action edits use JSON nodes.
fn has_parameter(s: &Session) -> std::result::Result<(), String> {
    editing(s)?;
    match s.state() {
        Ok(st) => {
            let be = st.block_edit.as_ref().ok_or("The Block Editor is not open.")?;
            let block = if be.current { "*Model_Space" } else { &be.name };
            if be.pending_param.is_some() || cadcraft_doc::dynblock::dynamic_block(&st.doc, block).is_some_and(|g| !g.actions.is_empty()) {
                Ok(())
            } else {
                Err("Add a parameter first (BPARAMETER).".into())
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

/// `bparameter.visibility.states` needs a pending Visibility parameter in this BEDIT session.
/// It can be called before or after BSAVE (then BSAVE again to persist the update). It cannot
/// edit an older saved graph's non-pending states; the node-based path does not support them yet.
fn has_pending_visibility(s: &Session) -> std::result::Result<(), String> {
    editing(s)?;
    match s.state() {
        Ok(st) => {
            let be = st.block_edit.as_ref().ok_or("The Block Editor is not open.")?;
            if matches!(be.pending_param, Some(PendingParam::Visibility(_))) {
                Ok(())
            } else {
                Err("Place a Visibility parameter first (BPARAMETER type \"visibility\").".into())
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Sane cap on a Visibility parameter's own state count: generous for real authoring, small
/// enough to keep validation and storage bounded against a hostile request (input-derived
/// numbers are hostile — see AGENTS.md).
const MAX_VISIBILITY_STATES: usize = 64;

/// Parses a `states` JSON array into [`VisibilityStateDef`]s, shared by fresh authoring
/// (`run_bparameter` type "visibility") and [`run_bparameter_visibility_states`]'s own in-place
/// edit of a still-pending parameter. Rejects fewer than 2 states, more than
/// [`MAX_VISIBILITY_STATES`], an empty or duplicate state name, and a non-array-of-handles
/// `visible` — never panics on any of them. `controlled`, when given, further restricts every
/// state's `visible` entries to that already-known set: the in-place edit path's own scope (see
/// `bparameter.visibility.states`'s own doc comment). `None` for fresh authoring, where
/// `visible` instead seeds the forthcoming `controlled` set and has nothing yet to be checked
/// against.
fn parse_visibility_states(cmd: &str, states_val: &[Value], controlled: Option<&[Handle]>) -> Result<Vec<VisibilityStateDef>> {
    if states_val.len() < 2 {
        return Err(bad(cmd, "`states` needs at least 2 entries"));
    }
    if states_val.len() > MAX_VISIBILITY_STATES {
        return Err(bad(cmd, format!("`states` can have at most {MAX_VISIBILITY_STATES} entries")));
    }
    let mut states = Vec::with_capacity(states_val.len());
    let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    for st in states_val {
        let name = st.get("name").and_then(Value::as_str).ok_or_else(|| bad(cmd, "each state needs a `name`"))?.trim().to_string();
        if name.is_empty() {
            return Err(bad(cmd, "a state's `name` must not be empty"));
        }
        if !seen_names.insert(name.clone()) {
            return Err(bad(cmd, format!("duplicate state name `{name}`")));
        }
        let visible = match st.get("visible") {
            None => Vec::new(),
            Some(v) => v
                .as_array()
                .ok_or_else(|| bad(cmd, "a state's `visible` must be an array of object handles"))?
                .iter()
                .map(handle_value)
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad(cmd, "a state's `visible` must be an array of object handles"))?,
        };
        if let Some(controlled) = controlled
            && let Some(h) = visible.iter().find(|h| !controlled.contains(h))
        {
            return Err(bad(cmd, format!("state `{name}`'s `visible` handle {} is not in the parameter's controlled set", h.hex())));
        }
        states.push(VisibilityStateDef { name, visible });
    }
    Ok(states)
}

/// `bparameter.visibility.states`'s own run: see its `CommandSpec::params` doc comment for the
/// request shape and scope (already-controlled handles only, a pending parameter in this BEDIT session).
fn run_bparameter_visibility_states(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "bparameter.visibility.states";
    let object = p.as_object().ok_or_else(|| bad(cmd, "Requires an object."))?;
    if object.keys().any(|key| key != "states") {
        return Err(bad(cmd, "Only `states` can be edited here."));
    }
    let states_val = p.get("states").and_then(Value::as_array).ok_or_else(|| bad(cmd, "`states` (at least 2, each {name, visible}) is required"))?;
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    let controlled = match &be.pending_param {
        Some(PendingParam::Visibility(v)) => v.controlled.clone(),
        _ => return Err(bad(cmd, "Place a Visibility parameter first (BPARAMETER type \"visibility\").")),
    };
    let states = parse_visibility_states(cmd, states_val, Some(&controlled))?;
    let still_valid = {
        let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
        be.visibility_preview.as_ref().is_none_or(|name| states.iter().any(|def| &def.name == name))
    };
    let st = s.state_mut()?;
    let be = st.block_edit.as_mut().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    match &mut be.pending_param {
        Some(PendingParam::Visibility(v)) => v.states = states,
        _ => return Err(bad(cmd, "Place a Visibility parameter first (BPARAMETER type \"visibility\").")),
    }
    // A rename/removal of the previewed state (rather than a plain re-check of its content)
    // would otherwise leave `visibility_preview` pointing at a name that no longer exists, and
    // `hidden_objects` stuck showing whatever that state's old membership was — clear both back
    // to "show all" instead of silently keeping a stale preview.
    if !still_valid {
        be.visibility_preview = None;
        let controlled_set: std::collections::HashSet<Handle> = controlled.iter().copied().collect();
        s.doc_mut()?.hidden_objects.retain(|h| !controlled_set.contains(h));
    }
    s.echo("Visibility states updated; BSAVE keeps them.");
    Ok(json!({}))
}

/// `bparameter.visibility.preview`'s own run: see its `CommandSpec::params` doc comment.
/// `state: null`/omitted clears the preview; a name that doesn't match any current state (exact,
/// case-sensitive, matching how `visibility_states_editor` names them) is rejected rather than
/// silently previewing nothing or falling back to another state.
fn run_bparameter_visibility_preview(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "bparameter.visibility.preview";
    let object = p.as_object().ok_or_else(|| bad(cmd, "Requires an object."))?;
    if object.keys().any(|key| key != "state") {
        return Err(bad(cmd, "Only `state` can be given here."));
    }
    let requested = match p.get("state") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.clone()),
        Some(_) => return Err(bad(cmd, "`state` must be a string or null")),
    };
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    let (controlled, states) = match &be.pending_param {
        Some(PendingParam::Visibility(v)) => (v.controlled.clone(), v.states.clone()),
        _ => return Err(bad(cmd, "Place a Visibility parameter first (BPARAMETER type \"visibility\").")),
    };
    // Resolve which handles stay hidden before touching anything, so a rejected name leaves the
    // previous preview (and `hidden_objects`) untouched.
    let hidden: Vec<Handle> = match &requested {
        None => Vec::new(),
        Some(name) => {
            let def = states.iter().find(|s| &s.name == name).ok_or_else(|| bad(cmd, format!("No visibility state named \"{name}\".")))?;
            controlled.iter().filter(|h| !def.visible.contains(h)).copied().collect()
        }
    };
    let st = s.state_mut()?;
    let be = st.block_edit.as_mut().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    be.visibility_preview = requested.clone();
    // Only this parameter's own controlled objects are ever added or removed here: anything
    // else a prior HIDEOBJECTS/ISOLATEOBJECTS already hid inside this same BEDIT session (rare,
    // but not impossible) is left alone instead of silently un-hidden.
    let controlled_set: std::collections::HashSet<Handle> = controlled.iter().copied().collect();
    let d = s.doc_mut()?;
    d.hidden_objects.retain(|h| !controlled_set.contains(h));
    d.hidden_objects.extend(hidden);
    s.echo(match &requested {
        Some(name) => format!("Previewing visibility state \"{name}\"."),
        None => "Visibility state preview cleared.".to_string(),
    });
    Ok(json!({}))
}

/// A Linear parameter's optional value-set limits, overlaid onto `base` (the parameter's
/// current value set when editing, or `ValueSet::default()` for fresh authoring): `minimum`/
/// `maximum` (either alone enables that bound, flags 1/2), `increment` (> 0 enables flags 4),
/// `list` (a nonempty array of numbers enables flags 8 and overrides the others, matching
/// `ValueSet::is_list`'s own precedence in `dynblock/apply.rs::allowed`). A field this request
/// omits keeps `base`'s own value and flag — editing only `increment` must not silently drop
/// an already-set `minimum`/`maximum`.
fn value_set_param(p: &Value, base: ValueSet) -> Result<ValueSet> {
    let mut v = base;
    if let Some(list) = p.get("list").and_then(Value::as_array) {
        let nums: Vec<f64> = list
            .iter()
            .map(|x| x.as_f64().filter(|n| n.is_finite()))
            .collect::<Option<_>>()
            .ok_or_else(|| bad("bparameter", "`list` must be an array of finite numbers"))?;
        if !nums.is_empty() {
            v.flags |= 8;
            v.list = nums;
        }
    }
    if let Some(min) = p.get("minimum") {
        v.minimum = min.as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad("bparameter", "`minimum` must be a finite number"))?;
        v.flags |= 1;
    }
    if let Some(max) = p.get("maximum") {
        v.maximum = max.as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad("bparameter", "`maximum` must be a finite number"))?;
        v.flags |= 2;
    }
    if v.has_minimum() && v.has_maximum() && v.minimum > v.maximum {
        return Err(bad("bparameter", "`minimum` must not be greater than `maximum`"));
    }
    if let Some(increment) = p.get("increment") {
        let increment =
            increment.as_f64().filter(|n| n.is_finite() && *n > 0.0).ok_or_else(|| bad("bparameter", "`increment` must be a positive number"))?;
        v.increment = increment;
        v.flags |= 4;
    }
    Ok(v)
}

/// `v`'s minimum/maximum/increment/list converted from degrees to radians (for Rotation's own
/// value set — see its call site's doc comment).
fn degrees_to_radians(mut v: ValueSet) -> ValueSet {
    v.minimum = v.minimum.to_radians();
    v.maximum = v.maximum.to_radians();
    v.increment = v.increment.to_radians();
    v.list = v.list.iter().map(|x| x.to_radians()).collect();
    v
}

/// The inverse of [`degrees_to_radians`]: a Rotation parameter's stored (radians) value set,
/// converted to the degrees an edit request's `minimum`/`maximum`/`increment`/`list` are in.
fn radians_to_degrees(mut v: ValueSet) -> ValueSet {
    v.minimum = v.minimum.to_degrees();
    v.maximum = v.maximum.to_degrees();
    v.increment = v.increment.to_degrees();
    v.list = v.list.iter().map(|x| x.to_degrees()).collect();
    v
}

fn edit_existing_parameter(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "bparameter";
    let object = p.as_object().ok_or_else(|| bad(cmd, "Requires an object."))?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "node" | "label" | "description" | "base" | "end" | "at" | "minimum" | "maximum" | "increment" | "list"))
    {
        return Err(bad(
            cmd,
            "Existing-node edits support only node, label, description, base, end, at, minimum, maximum, increment and list; other structural edits are not available yet.",
        ));
    }
    let node = p.get("node").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`node` must be an i32 integer."))?;
    let text = |key| -> Result<Option<&str>> {
        match p.get(key) {
            None => Ok(None),
            Some(value) => value.as_str().map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be a string."))),
        }
    };
    let label = text("label")?.map(str::trim);
    let description = text("description")?;
    let point = |key| -> Result<Option<cadcraft_geom::Vec3>> {
        if p.get(key).is_none() {
            return Ok(None);
        }
        Ok(Some(v3(point_req(cmd, p, key)?)))
    };
    let base = point("base")?;
    let end = point("end")?;
    let at = point("at")?;
    if base.is_some_and(|b| end.is_some_and(|e| b.xy().near(e.xy(), 1e-9))) {
        return Err(bad(cmd, "`base` and `end` must not be the same point."));
    }
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    if be.pending_param.is_some() || be.pending_action.is_some() {
        return Err(bad(cmd, "Close and reopen the Block Editor before editing a saved graph with pending authoring."));
    }
    let block = if be.current { "*Model_Space" } else { &be.name };
    let has_value_fields = ["minimum", "maximum", "increment", "list"].iter().any(|k| p.get(*k).is_some());
    let values = if has_value_fields {
        let graph =
            cadcraft_doc::dynblock::dynamic_block(&st.doc, block).ok_or_else(|| bad(cmd, "No readable dynamic-block graph in this block."))?;
        let parameter = graph.parameters.iter().find(|parameter| parameter.node == node).ok_or_else(|| bad(cmd, "Parameter node not found."))?;
        Some(match &parameter.kind {
            cadcraft_doc::dynblock::ParameterKind::Rotation { values, .. } => {
                degrees_to_radians(value_set_param(p, radians_to_degrees(values.clone()))?)
            }
            cadcraft_doc::dynblock::ParameterKind::Linear { values, .. } => value_set_param(p, values.clone())?,
            _ => return Err(bad(cmd, "Value-set editing is available for Linear and Rotation parameters only.")),
        })
    } else {
        None
    };
    let mut edited: Option<cadcraft_doc::foreign::ForeignObject> = None;
    if label.is_some() || description.is_some() || base.is_some() || end.is_some() || at.is_some() || values.is_some() {
        edited = Some(
            cadcraft_doc::dynblock::edited_parameter_fields(&st.doc, block, node, label, description, base, end, at, values.as_ref())
                .map_err(|e| bad(cmd, e))?,
        );
    }
    let edited = edited.ok_or_else(|| bad(cmd, "Specify a field to edit."))?;
    let index = st.doc.foreign.objects.iter().position(|o| o.handle == edited.handle).ok_or_else(|| bad(cmd, "Parameter object not found."))?;
    if st.doc.foreign.objects.get(index) != Some(&edited) {
        let foreign = std::sync::Arc::make_mut(&mut s.doc_mut()?.foreign);
        let destination = foreign.objects.get_mut(index).ok_or_else(|| bad(cmd, "Parameter object not found."))?;
        *destination = edited;
    }
    Ok(json!({"node": node}))
}

/// Apply a [`cadcraft_doc::dynblock::RemovalPlan`] to the drawing currently open in BEDIT:
/// drop every removed object and install the already-stripped evaluation graph object, as one
/// atomic change (never the objects without the graph update, or vice versa — the two always
/// travel together, see `RemovalPlan`'s own doc comment).
fn apply_removal(s: &mut Session, cmd: &'static str, plan: cadcraft_doc::dynblock::RemovalPlan) -> Result<()> {
    let foreign = std::sync::Arc::make_mut(&mut s.doc_mut()?.foreign);
    let before = foreign.objects.len();
    foreign.objects.retain(|o| !plan.removed.contains(&o.handle));
    if foreign.objects.len() + plan.removed.len() != before {
        return Err(bad(cmd, "Could not locate every object to remove."));
    }
    let index = foreign.objects.iter().position(|o| o.handle == plan.graph.handle).ok_or_else(|| bad(cmd, "Evaluation graph object not found."))?;
    foreign.objects[index] = plan.graph;
    Ok(())
}

fn run_bparameter_remove(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "bparameter.remove";
    let node = p.get("node").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`node` must be an i32 integer."))?;
    let cascade = bool_or(p, "cascade", false);
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    if be.pending_param.is_some() || be.pending_action.is_some() {
        return Err(bad(cmd, "Close and reopen the Block Editor before editing a saved graph with pending authoring."));
    }
    let block = if be.current { "*Model_Space".to_string() } else { be.name.clone() };
    let plan = cadcraft_doc::dynblock::remove_parameter(&st.doc, &block, node, cascade).map_err(|e| bad(cmd, e))?;
    let detached: Vec<Value> = plan.detached.iter().map(|(n, name)| json!({"node": n, "name": name})).collect();
    let removed_count = plan.removed.len();
    apply_removal(s, cmd, plan)?;
    Ok(json!({"node": node, "removed": removed_count, "detachedActions": detached}))
}

fn run_bactiontool_remove(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "bactiontool.remove";
    let node = p.get("node").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`node` must be an i32 integer."))?;
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    if be.pending_param.is_some() || be.pending_action.is_some() {
        return Err(bad(cmd, "Close and reopen the Block Editor before editing a saved graph with pending authoring."));
    }
    let block = if be.current { "*Model_Space".to_string() } else { be.name.clone() };
    let plan = cadcraft_doc::dynblock::remove_action(&st.doc, &block, node).map_err(|e| bad(cmd, e))?;
    apply_removal(s, cmd, plan)?;
    Ok(json!({"node": node}))
}

fn run_bactiontool_rewire(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "bactiontool.rewire";
    let node = p.get("node").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`node` must be an i32 integer."))?;
    let target =
        p.get("target").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`target` must be an i32 integer."))?;
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    if be.pending_param.is_some() || be.pending_action.is_some() {
        return Err(bad(cmd, "Close and reopen the Block Editor before editing a saved graph with pending authoring."));
    }
    let block = if be.current { "*Model_Space".to_string() } else { be.name.clone() };
    let edited = cadcraft_doc::dynblock::rewired_action_connection(&st.doc, &block, node, target).map_err(|e| bad(cmd, e))?;
    let index = st.doc.foreign.objects.iter().position(|o| o.handle == edited.handle).ok_or_else(|| bad(cmd, "Action object not found."))?;
    if st.doc.foreign.objects.get(index) != Some(&edited) {
        let foreign = std::sync::Arc::make_mut(&mut s.doc_mut()?.foreign);
        let destination = foreign.objects.get_mut(index).ok_or_else(|| bad(cmd, "Action object not found."))?;
        *destination = edited;
    }
    Ok(json!({"node": node, "target": target}))
}

/// BPARAMETER's Rotation menu/toolbar entry: shares BPARAMETER's own JSON form and node-edit
/// path, defaulting `type` to "rotation" when a bare JSON call to this id omits it (the
/// dedicated interactive factory above always supplies it explicitly).
fn run_bparameter_rotation(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("rotation".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's XY menu/toolbar entry: shares BPARAMETER's own JSON form and node-edit path,
/// defaulting `type` to "xy" when a bare JSON call to this id omits it (the dedicated
/// interactive factory above always supplies it explicitly).
fn run_bparameter_xy(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("xy".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's Polar menu/toolbar entry: shares BPARAMETER's own JSON form and node-edit path,
/// defaulting `type` to "polar" when a bare JSON call to this id omits it (the dedicated
/// interactive factory above always supplies it explicitly).
fn run_bparameter_polar(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("polar".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's Alignment menu/toolbar entry: shares BPARAMETER's own JSON form, defaulting
/// `type` to "alignment" when a bare JSON call to this id omits it (the dedicated interactive
/// factory above always supplies it explicitly). Alignment has no `node`-edit path of its own
/// yet: `edit_existing_parameter` doesn't special-case it, so an edit request simply falls
/// through to BPARAMETER's own node handling and is rejected the same way any other
/// unsupported structural edit is.
fn run_bparameter_alignment(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("alignment".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's Point menu/toolbar entry: shares BPARAMETER's own JSON form and node-edit path,
/// defaulting `type` to "point" when a bare JSON call to this id omits it (the dedicated
/// interactive factory above always supplies it explicitly).
fn run_bparameter_point(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("point".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's Flip menu/toolbar entry: shares BPARAMETER's own JSON form and node-edit path,
/// defaulting `type` to "flip" when a bare JSON call to this id omits it (the dedicated
/// interactive factory above always supplies it explicitly).
fn run_bparameter_flip(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("flip".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's Base Point menu/toolbar entry: shares BPARAMETER's own JSON form, defaulting
/// `type` to "basepoint" when a bare JSON call to this id omits it (the dedicated interactive
/// factory above always supplies it explicitly). BasePoint has no `node`-edit path of its own
/// yet, matching Alignment's own node-edit note above.
fn run_bparameter_basepoint(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("basepoint".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's Lookup menu/toolbar entry: shares BPARAMETER's own JSON form and node-edit
/// path, defaulting `type` to "lookup" when a bare JSON call to this id omits it (the dedicated
/// interactive factory above always supplies it explicitly). A Lookup parameter's paired input
/// Linear parameter and row table are authored separately, through BACTIONTOOL (type "lookup"),
/// same as calling `bparameter` with `type: "lookup"` directly.
fn run_bparameter_lookup(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("lookup".to_string()));
    }
    run_bparameter(s, &merged)
}

/// BPARAMETER's Visibility menu/toolbar entry: shares BPARAMETER's own JSON form and node-edit
/// path, defaulting `type` to "visibility" when a bare JSON call to this id omits it (the
/// dedicated interactive factory above always supplies it explicitly, along with the `states`
/// it builds automatically — see [`VisibilityParameterM`]'s own doc comment). A JSON call to
/// this id that omits `type` still needs its own `states` array, exactly like calling
/// `bparameter` with `type: "visibility"` directly.
fn run_bparameter_visibility(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("type").is_some() || p.get("node").is_some() {
        return run_bparameter(s, p);
    }
    let mut merged = p.clone();
    if let Value::Object(map) = &mut merged {
        map.insert("type".to_string(), Value::String("visibility".to_string()));
    }
    run_bparameter(s, &merged)
}

fn run_bparameter(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("node").is_some() {
        return edit_existing_parameter(s, p);
    }
    let cmd = "bparameter";
    let kind = str_param(p, "type").unwrap_or("linear");
    let pending = if kind.eq_ignore_ascii_case("linear") {
        let base = point_req(cmd, p, "base")?;
        let end = point_req(cmd, p, "end")?;
        if base.near(end, 1e-9) {
            return Err(bad(cmd, "`base` and `end` must not be the same point"));
        }
        PendingParam::Linear(LinearParam {
            base: v3(base),
            end: v3(end),
            label: str_param(p, "label").unwrap_or("Distance1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
            from_midpoint: bool_or(p, "fromMidpoint", false),
            values: value_set_param(p, ValueSet::default())?,
        })
    } else if kind.eq_ignore_ascii_case("point") {
        let at = point_req(cmd, p, "at")?;
        PendingParam::Point(PointParam {
            at: v3(at),
            label: str_param(p, "label").unwrap_or("Position1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
        })
    } else if kind.eq_ignore_ascii_case("visibility") {
        let at = point_req(cmd, p, "at")?;
        let controlled = targets(s, p)?;
        let states_val =
            p.get("states").and_then(Value::as_array).ok_or_else(|| bad(cmd, "`states` (at least 2, each {name, visible}) is required"))?;
        let states = parse_visibility_states(cmd, states_val, None)?;
        PendingParam::Visibility(VisibilityParam {
            at: v3(at),
            label: str_param(p, "label").unwrap_or("Visibility1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
            controlled,
            states,
        })
    } else if kind.eq_ignore_ascii_case("rotation") {
        let base = point_req(cmd, p, "base")?;
        let end = point_req(cmd, p, "end")?;
        if base.near(end, 1e-9) {
            return Err(bad(cmd, "`base` and `end` must not be the same point"));
        }
        PendingParam::Rotation(RotationParam {
            base: v3(base),
            end: v3(end),
            label: str_param(p, "label").unwrap_or("Angle1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
            // `minimum`/`maximum`/`increment`/`list` are given in degrees (matching every other
            // angle this command line takes), converted here to radians: `allowed()`
            // (`dynblock/apply.rs`) clamps a typed Properties value against this set only after
            // its own `to_radians()` conversion, so the stored limits must already be radians.
            values: degrees_to_radians(value_set_param(p, ValueSet::default())?),
        })
    } else if kind.eq_ignore_ascii_case("flip") {
        let base = point_req(cmd, p, "base")?;
        let end = point_req(cmd, p, "end")?;
        if base.near(end, 1e-9) {
            return Err(bad(cmd, "`base` and `end` must not be the same point"));
        }
        PendingParam::Flip(FlipParam {
            base: v3(base),
            end: v3(end),
            label: str_param(p, "label").unwrap_or("Flip1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
            base_state_label: str_param(p, "baseStateLabel").unwrap_or("Not flipped").trim().to_string(),
            flipped_state_label: str_param(p, "flippedStateLabel").unwrap_or("Flipped").trim().to_string(),
        })
    } else if kind.eq_ignore_ascii_case("xy") {
        let base = point_req(cmd, p, "base")?;
        let end = point_req(cmd, p, "end")?;
        if base.near(end, 1e-9) {
            return Err(bad(cmd, "`base` and `end` must not be the same point"));
        }
        PendingParam::Xy(XyParam {
            base: v3(base),
            end: v3(end),
            label: str_param(p, "label").unwrap_or("Position1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
        })
    } else if kind.eq_ignore_ascii_case("polar") {
        let base = point_req(cmd, p, "base")?;
        let end = point_req(cmd, p, "end")?;
        if base.near(end, 1e-9) {
            return Err(bad(cmd, "`base` and `end` must not be the same point"));
        }
        PendingParam::Polar(PolarParam {
            base: v3(base),
            end: v3(end),
            label: str_param(p, "label").unwrap_or("Distance1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
        })
    } else if kind.eq_ignore_ascii_case("alignment") {
        let base = point_req(cmd, p, "base")?;
        let end = point_req(cmd, p, "end")?;
        if base.near(end, 1e-9) {
            return Err(bad(cmd, "`base` and `end` must not be the same point"));
        }
        PendingParam::Alignment(AlignmentParam { base: v3(base), end: v3(end) })
    } else if kind.eq_ignore_ascii_case("basepoint") {
        let at = point_req(cmd, p, "at")?;
        PendingParam::BasePoint(BasePointParam { at: v3(at) })
    } else if kind.eq_ignore_ascii_case("lookup") {
        let at = point_req(cmd, p, "at")?;
        PendingParam::Lookup(LookupParam {
            at: v3(at),
            label: str_param(p, "label").unwrap_or("Lookup1").trim().to_string(),
            description: str_param(p, "description").unwrap_or("").to_string(),
        })
    } else {
        return Err(bad(
            cmd,
            "`type` must be \"linear\", \"point\", \"visibility\", \"rotation\", \"flip\", \"xy\", \"polar\", \"alignment\", \"basepoint\" or \"lookup\" (the only types this build can author)",
        ));
    };
    let st = s.state_mut()?;
    let be = st.block_edit.as_mut().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    let is_lookup = matches!(pending, PendingParam::Lookup(_));
    be.pending_param = Some(pending);
    // A redefined parameter invalidates a previously authored action's connections (graph id 1
    // stays the same here, but the pairing is re-made explicitly by a fresh BACTIONTOOL call).
    be.pending_action = None;
    // This is a genuinely new pending pair: any earlier pair this replaces has already been
    // committed by its own prior BSAVE (or never existed), and must stay in the graph
    // permanently rather than being rolled back the next time something is saved (see
    // `BlockEdit::pending_committed`'s own doc comment).
    be.pending_committed = None;
    if is_lookup {
        s.echo("Lookup parameter added; BACTIONTOOL (type \"lookup\") supplies its input parameter(s) and table, BSAVE keeps them all.");
        // This preview node id assumes exactly one input parameter (the still-overwhelmingly
        // common case, and the only shape the Block Authoring Palette's own row editor shows):
        // the real id, honoring however many inputs the eventual BACTIONTOOL call actually
        // supplies, is BACTIONTOOL's own accurate response (see its own `+ n_inputs + 1`).
        return Ok(json!({ "node": next_graph_node(s) + 1 }));
    }
    s.echo("Parameter added; BACTIONTOOL pairs an action with it, BSAVE keeps both.");
    Ok(json!({ "node": next_graph_node(s) }))
}

fn edit_saved_lookup(s: &mut Session, p: &Value, node: i32) -> Result<Value> {
    let cmd = "bactiontool";
    let fields = p.as_object().ok_or_else(|| bad(cmd, "Requires an object."))?;
    if fields.keys().any(|key| !matches!(key.as_str(), "node" | "rows" | "unmatched" | "name")) {
        return Err(bad(cmd, "Saved Lookup edits accept only node, rows, unmatched and name; input/columns cannot be rewritten."));
    }
    let rows = p
        .get("rows")
        .map(|value| -> Result<Vec<(String, String)>> {
            let values = value
                .as_array()
                .filter(|a| !a.is_empty() && a.len() <= cadcraft_doc::dynblock::MAX_LOOKUP_ROWS)
                .ok_or_else(|| bad(cmd, "`rows` needs 1..2000 [input, output] pairs."))?;
            let mut rows = Vec::with_capacity(values.len());
            for value in values {
                let pair = value.as_array().filter(|a| a.len() == 2).ok_or_else(|| bad(cmd, "Each row needs an input and output."))?;
                let cell = |index| -> Result<String> {
                    let v = pair.get(index).ok_or_else(|| bad(cmd, "Missing Lookup cell."))?;
                    let text = match v {
                        Value::String(s) if s.len() <= 4096 => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::String(_) => return Err(bad(cmd, "Lookup cells must be at most 4096 bytes.")),
                        _ => return Err(bad(cmd, "Lookup cells must be strings or numbers.")),
                    };
                    if text.trim().is_empty() {
                        return Err(bad(cmd, "Lookup cells cannot be empty."));
                    }
                    Ok(text)
                };
                rows.push((cell(0)?, cell(1)?));
            }
            Ok(rows)
        })
        .transpose()?;
    let text =
        |key| -> Result<Option<&str>> { p.get(key).map(|v| v.as_str().ok_or_else(|| bad(cmd, format!("`{key}` must be a string.")))).transpose() };
    let unmatched = text("unmatched")?;
    let name = text("name")?;
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    if be.pending_param.is_some() || be.pending_action.is_some() {
        return Err(bad(cmd, "Close and reopen the Block Editor before editing a saved graph with pending authoring."));
    }
    let block = if be.current { "*Model_Space" } else { &be.name };
    let edited = cadcraft_doc::dynblock::edited_lookup_table(&st.doc, block, node, rows.as_deref(), unmatched, name).map_err(|e| bad(cmd, e))?;
    let index = st.doc.foreign.objects.iter().position(|o| o.handle == edited.handle).ok_or_else(|| bad(cmd, "Lookup action object not found."))?;
    if st.doc.foreign.objects.get(index) != Some(&edited) {
        let foreign = std::sync::Arc::make_mut(&mut s.doc_mut()?.foreign);
        let destination = foreign.objects.get_mut(index).ok_or_else(|| bad(cmd, "Lookup action object not found."))?;
        *destination = edited;
    }
    Ok(json!({"node":node}))
}

fn edit_existing_action(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("rows").is_some() || p.get("unmatched").is_some() || p.get("name").is_some() {
        let node = p
            .get("node")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| bad("bactiontool", "`node` must be an i32 integer."))?;
        return edit_saved_lookup(s, p, node);
    }
    let cmd = "bactiontool";
    let fields = p.as_object().ok_or_else(|| bad(cmd, "Requires an object."))?;
    if fields.keys().any(|key| !matches!(key.as_str(), "node" | "handles" | "handle" | "base" | "baseConnection" | "frame")) {
        return Err(bad(
            cmd,
            "Saved-action edits support only node, handles/handle, base, baseConnection and frame; other structural edits are not available yet.",
        ));
    }
    let node = p.get("node").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`node` must be an i32 integer."))?;
    let base = p
        .get("base")
        .map(|value| -> Result<cadcraft_geom::Vec3> {
            let invalid = || bad(cmd, "`base` must be [x,y] or [x,y,z] with finite coordinates.");
            let coordinates = value.as_array().filter(|a| matches!(a.len(), 2 | 3)).ok_or_else(invalid)?;
            let number = |i: usize| coordinates.get(i).and_then(Value::as_f64).filter(|v| v.is_finite()).ok_or_else(invalid);
            Ok(cadcraft_geom::Vec3::new(number(0)?, number(1)?, if coordinates.len() == 3 { number(2)? } else { 0.0 }))
        })
        .transpose()?;
    // `baseConnection`: absent leaves the stored connection untouched; `null` clears it
    // (independent/fixed base); an integer sets it to that parameter node (a "dependent"/
    // moving-pivot base — see `cadcraft_doc::dynblock::ActionKind::Scale`'s own doc comment).
    let base_connection: Option<Option<i32>> = match p.get("baseConnection") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => {
            let n = v.as_i64().and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad(cmd, "`baseConnection` must be an i32 node id or null."))?;
            Some(Some(n))
        }
    };
    let frame: Option<Vec<Vec2>> = p
        .get("frame")
        .map(|_| points_param(p, "frame").ok_or_else(|| bad(cmd, "`frame` must be an array of at least 2 [x,y] points.")))
        .transpose()?;
    if frame.as_ref().is_some_and(|f| f.len() < 2) {
        return Err(bad(cmd, "`frame` needs at least 2 points."));
    }
    // A base-only or frame-only request must never adopt the UI selection, including an empty
    // one; only an explicit `handles`/`handle`, or a request naming none of the structural
    // fields at all (the pre-existing bare-selection-edit shape), asks for the current one.
    let explicit_selection = p.get("handles").is_some() || p.get("handle").is_some();
    let touches_other_fields = base.is_some() || base_connection.is_some() || frame.is_some();
    let selection = if explicit_selection || !touches_other_fields {
        if p.get("handles").and_then(Value::as_array).is_some_and(|a| a.len() > 10_000) {
            return Err(bad(cmd, "Select between 1 and 10000 block entities."));
        }
        Some(targets(s, p)?)
    } else {
        None
    };
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    if be.pending_param.is_some() || be.pending_action.is_some() {
        return Err(bad(cmd, "Close and reopen the Block Editor before editing a saved graph with pending authoring."));
    }
    let block = if be.current { "*Model_Space" } else { &be.name };
    let edited = cadcraft_doc::dynblock::edited_action_fields(
        &st.doc,
        block,
        node,
        selection.as_deref(),
        base,
        base_connection,
        frame.as_deref(),
        &st.doc.model,
    )
    .map_err(|e| bad(cmd, e))?;
    let index = st.doc.foreign.objects.iter().position(|o| o.handle == edited.handle).ok_or_else(|| bad(cmd, "Action object not found."))?;
    if st.doc.foreign.objects.get(index) != Some(&edited) {
        let foreign = std::sync::Arc::make_mut(&mut s.doc_mut()?.foreign);
        let destination = foreign.objects.get_mut(index).ok_or_else(|| bad(cmd, "Action object not found."))?;
        *destination = edited;
    }
    Ok(json!({"node":node}))
}

fn run_bactiontool(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("node").is_some() {
        return edit_existing_action(s, p);
    }
    let cmd = "bactiontool";
    if !s.state()?.block_edit.as_ref().is_some_and(|be| be.pending_param.is_some()) {
        return Err(bad(cmd, "Add a parameter first (BPARAMETER); use node to edit a saved action."));
    }
    // Default the action type to match the pending parameter, as AutoCAD's Action Tool palette
    // only offers compatible actions for the parameter being edited.
    let default_kind = match s.state().ok().and_then(|st| st.block_edit.as_ref()).and_then(|b| b.pending_param.as_ref()) {
        Some(PendingParam::Point(_) | PendingParam::Xy(_) | PendingParam::Polar(_)) => "move",
        Some(PendingParam::Rotation(_)) => "rotate",
        Some(PendingParam::Flip(_)) => "flip",
        Some(PendingParam::Lookup(_)) => "lookup",
        _ => "stretch",
    };
    let kind = str_param(p, "type").unwrap_or(default_kind);
    // A Lookup action sets another parameter's value rather than moving a selection (see
    // `cadcraft_doc::dynblock::LookupAction`'s own doc comment), and it also carries the input
    // parameter authored alongside it — handled separately, before the generic selection
    // requirement every other action type shares below.
    if kind.eq_ignore_ascii_case("lookup") {
        if !matches!(s.state()?.block_edit.as_ref().and_then(|be| be.pending_param.as_ref()), Some(PendingParam::Lookup(_))) {
            return Err(bad(cmd, "A Lookup action pairs only with a pending Lookup parameter (BPARAMETER type \"lookup\")."));
        }
        // An already-pending Lookup action (this same BEDIT session, not yet closed) can be
        // re-authored in place: the Block Authoring Palette's row editor (`ui-egui`'s
        // `authoring_palette`) calls this same id with only `rows`/`unmatched`/`name` — no
        // `input`/`inputs` — to replace a Lookup table's contents before BSAVE, reusing the
        // already-authored input parameter(s) rather than asking the user to re-pick points.
        // `input` (one input parameter) or `inputs` (any number, at most
        // `cadcraft_doc::dynblock::MAX_LOOKUP_INPUTS`) is still required to author a *fresh*
        // Lookup action (no pending one yet); omitting `rows`/`unmatched`/`name` on an in-place
        // edit keeps that field's current value instead of resetting it to the create-path
        // defaults ("Custom"/"Lookup1"). `input` (singular) stays accepted as the one-input
        // shorthand so every pre-existing single-input call site keeps working unchanged.
        let existing = match s.state()?.block_edit.as_ref().and_then(|be| be.pending_action.as_ref()) {
            Some(PendingAction::Lookup(a)) => Some(a.clone()),
            _ => None,
        };
        let parse_linear_input = |cmd: &str, input_val: &Value| -> Result<LinearParam> {
            let base = point_req(cmd, input_val, "base")?;
            let end = point_req(cmd, input_val, "end")?;
            if base.near(end, 1e-9) {
                return Err(bad(cmd, "`input.base` and `input.end` must not be the same point"));
            }
            Ok(LinearParam {
                base: v3(base),
                end: v3(end),
                label: str_param(input_val, "label").unwrap_or("Distance1").trim().to_string(),
                description: str_param(input_val, "description").unwrap_or("").to_string(),
                from_midpoint: bool_or(input_val, "fromMidpoint", false),
                values: ValueSet::default(),
            })
        };
        let inputs: Vec<LinearParam> = match (p.get("inputs"), p.get("input")) {
            (Some(inputs_val), _) => {
                let arr = inputs_val.as_array().ok_or_else(|| bad(cmd, "`inputs` must be an array of input parameter definitions"))?;
                if arr.is_empty() {
                    return Err(bad(cmd, "`inputs` needs at least one input parameter definition"));
                }
                if arr.len() > cadcraft_doc::dynblock::MAX_LOOKUP_INPUTS {
                    return Err(bad(cmd, format!("`inputs` can have at most {} input parameters", cadcraft_doc::dynblock::MAX_LOOKUP_INPUTS)));
                }
                arr.iter().map(|v| parse_linear_input(cmd, v)).collect::<Result<Vec<_>>>()?
            }
            (None, Some(input_val)) => vec![parse_linear_input(cmd, input_val)?],
            (None, None) => existing.as_ref().map(|a| a.inputs.clone()).ok_or_else(|| {
                bad(
                    cmd,
                    "`input` ({base: [x,y], end: [x,y], label?, description?, fromMidpoint?}) or `inputs` (an array of those) is required for a Lookup action; omit both only to edit an already-pending one's rows/unmatched/name",
                )
            })?,
        };
        let width = inputs.len() + 1;
        let rows: Vec<Vec<String>> = match p.get("rows") {
            Some(rows_val) => {
                let rows_val = rows_val.as_array().ok_or_else(|| bad(cmd, "`rows` must be an array of row arrays"))?;
                if rows_val.len() > cadcraft_doc::dynblock::MAX_LOOKUP_ROWS {
                    return Err(bad(cmd, format!("`rows` can have at most {} rows", cadcraft_doc::dynblock::MAX_LOOKUP_ROWS)));
                }
                let cell = |v: &Value| -> Result<String> {
                    match v {
                        Value::String(s) => Ok(s.clone()),
                        Value::Number(n) => Ok(n.to_string()),
                        _ => Err(bad(cmd, "each table cell must be a string or a number")),
                    }
                };
                let mut rows = Vec::with_capacity(rows_val.len());
                for r in rows_val {
                    let cells = r.as_array().filter(|a| a.len() == width).ok_or_else(|| {
                        bad(
                            cmd,
                            format!("each row must be an array of exactly {width} values ({} input value(s) then one output value)", inputs.len()),
                        )
                    })?;
                    rows.push(cells.iter().map(&cell).collect::<Result<Vec<_>>>()?);
                }
                rows
            }
            None => existing.as_ref().map(|a| a.rows.clone()).ok_or_else(|| bad(cmd, "`rows` ([[inputValue, …, outputValue], …]) is required"))?,
        };
        if rows.is_empty() {
            return Err(bad(cmd, "`rows` needs at least one row"));
        }
        if rows.len() > cadcraft_doc::dynblock::MAX_LOOKUP_ROWS {
            return Err(bad(cmd, format!("`rows` can have at most {} rows", cadcraft_doc::dynblock::MAX_LOOKUP_ROWS)));
        }
        if rows.iter().any(|r| r.len() != width) {
            return Err(bad(cmd, format!("every row must have exactly {width} values ({} input value(s) then one output value)", inputs.len())));
        }
        if rows.iter().any(|r| r.iter().any(|v| v.trim().is_empty())) {
            return Err(bad(cmd, "every table row needs a non-empty value in every column"));
        }
        let unmatched = match p.get("unmatched") {
            Some(_) => str_param(p, "unmatched").unwrap_or("Custom").trim().to_string(),
            None => existing.as_ref().map(|a| a.unmatched.clone()).unwrap_or_else(|| "Custom".to_string()),
        };
        let name = match p.get("name") {
            Some(_) => str_param(p, "name").unwrap_or("Lookup1").trim().to_string(),
            None => existing.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Lookup1".to_string()),
        };
        let st = s.state_mut()?;
        let be = st.block_edit.as_mut().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
        let n_inputs = inputs.len();
        be.pending_action = Some(PendingAction::Lookup(LookupAction { inputs, rows, unmatched, name }));
        s.echo(if existing.is_some() {
            "Lookup table updated; BSAVE writes the input parameter(s), the Lookup parameter and the action into the block's dynamic-block data."
        } else {
            "Lookup action added; BSAVE writes the input parameter(s), the Lookup parameter and the action into the block's dynamic-block data."
        });
        // Safe: `n_inputs` is already bounded by `MAX_LOOKUP_INPUTS` above, well within i32.
        return Ok(json!({ "node": next_graph_node(s) + i32::try_from(n_inputs).unwrap_or(i32::MAX) + 1 }));
    }
    let selection = targets(s, p)?;
    if selection.is_empty() {
        return Err(bad(cmd, "`handles` (or a selection) is required"));
    }
    let pending = if kind.eq_ignore_ascii_case("stretch") {
        let frame = points_param(p, "frame").ok_or_else(|| bad(cmd, "`frame` ([[x, y], …], at least 2 points) is required"))?;
        if frame.len() < 2 {
            return Err(bad(cmd, "`frame` needs at least 2 points"));
        }
        let name = str_param(p, "name").unwrap_or("Stretch1").trim().to_string();
        PendingAction::Stretch(StretchAction { selection, frame, name })
    } else if kind.eq_ignore_ascii_case("move") {
        let name = str_param(p, "name").unwrap_or("Move1").trim().to_string();
        PendingAction::Move(MoveAction { selection, name })
    } else if kind.eq_ignore_ascii_case("rotate") {
        let name = str_param(p, "name").unwrap_or("Rotate1").trim().to_string();
        PendingAction::Rotate(RotateAction { selection, name })
    } else if kind.eq_ignore_ascii_case("flip") {
        let name = str_param(p, "name").unwrap_or("Flip1").trim().to_string();
        PendingAction::Flip(FlipAction { selection, name })
    } else if kind.eq_ignore_ascii_case("scale") {
        let name = str_param(p, "name").unwrap_or("Scale1").trim().to_string();
        PendingAction::Scale(ScaleAction { selection, name })
    } else if kind.eq_ignore_ascii_case("array") {
        let name = str_param(p, "name").unwrap_or("Array1").trim().to_string();
        let column_spacing = match p.get("columnSpacing") {
            None => 1.0,
            Some(v) => v.as_f64().filter(|v| v.is_finite()).ok_or_else(|| bad(cmd, "`columnSpacing` must be a positive, finite number"))?,
        };
        if column_spacing <= 0.0 {
            return Err(bad(cmd, "`columnSpacing` must be a positive, finite number"));
        }
        let row_spacing = match p.get("rowSpacing") {
            None => 0.0,
            Some(v) => v.as_f64().filter(|v| v.is_finite()).ok_or_else(|| bad(cmd, "`rowSpacing` must be a non-negative, finite number"))?,
        };
        if row_spacing < 0.0 {
            return Err(bad(cmd, "`rowSpacing` must be a non-negative, finite number"));
        }
        PendingAction::Array(ArrayAction { selection, column_spacing, row_spacing, name })
    } else {
        return Err(bad(
            cmd,
            "`type` must be \"stretch\", \"move\", \"rotate\", \"flip\", \"scale\" or \"array\" (the only types this build can author)",
        ));
    };
    let st = s.state_mut()?;
    let be = st.block_edit.as_mut().ok_or_else(|| bad(cmd, "The Block Editor is not open."))?;
    be.pending_action = Some(pending);
    s.echo("Action added; BSAVE writes both into the block's dynamic-block data.");
    Ok(json!({ "node": next_graph_node(s) + 1 }))
}
