//! The Block Editor's state (BEDIT). While it is open, the drawing's tab shows the block's objects
//! as its model space, moved so that the block's base point is at the origin, and every command
//! edits them as it would any drawing. The drawing itself waits, untouched, with its undo history,
//! selection and views: BSAVE writes the objects back into the block definition (so every
//! reference shows them), BCLOSE puts the drawing back. The commands are in
//! `cmd::blocks::bedit`.
//!
//! Layer, style and block table changes made in the editor belong to the drawing too, as in
//! AutoCAD: saving keeps the editor's tables and only puts back what is the drawing's own (its
//! model and paper space objects, groups, constraints, tiled viewports and hidden objects).
//!
//! The editor can also open on the drawing itself ([`CURRENT_DRAWING`], AutoCAD's
//! `<Current Drawing>`): a dynamic block's own drawing, whose model space holds the block's
//! objects and authoring elements. Its objects are edited where they are; BSAVE keeps the
//! changes as the drawing's, BCLOSE without saving puts the drawing back as it was.

use std::sync::Arc;

use cadcraft_doc::{Drawing, EntityKind, EntityStore};
use cadcraft_geom::{Mat3, Vec2};

use crate::{DocState, EngineError, Result, Snapshot};

/// The undo step a save into the block records in the drawing.
const UNDO_LABEL: &str = "Block Editor";

/// The name the Block Editor gives the drawing itself (BEDIT `<Current Drawing>`).
pub const CURRENT_DRAWING: &str = "<Current Drawing>";

/// Whether block `name` (or `*Model_Space`, a drawing's own) carries dynamic block data from
/// another program: parameters and actions in the `ACAD_ENHANCEDBLOCK` dictionary of its
/// BLOCK_RECORD table entry.
pub fn has_dynamic_data(d: &Drawing, name: &str) -> bool {
    let key = ("BLOCK_RECORD".to_string(), name.to_ascii_uppercase());
    let Some(xdict) = d.foreign.records.get(&key).and_then(|x| x.xdict) else { return false };
    d.foreign.objects.iter().any(|o| o.handle == xdict && o.tags.iter().any(|t| t.code == 3 && t.value.eq_ignore_ascii_case("ACAD_ENHANCEDBLOCK")))
}

/// Whether drawing `d` has authoring elements: it is a dynamic block's own drawing, its model
/// space carrying the block's parameters and actions (AutoCAD offers to open it in the Block
/// Editor).
pub fn has_authoring_elements(d: &Drawing) -> bool {
    has_dynamic_data(d, "*Model_Space")
}

/// A parameter authored in this session (BPARAMETER), not yet part of any file: every BSAVE
/// regenerates the block's dynamic-block data from this and [`PendingAction`], since nothing
/// else keeps them (see `cmd::blocks::bparam`). This build authors exactly one parameter+action
/// pair per block; a redefined parameter (a fresh BPARAMETER call) clears any pending action,
/// since graph-id pairing is re-made by a fresh BACTIONTOOL call, not inferred.
#[derive(Clone, Debug, PartialEq)]
pub enum PendingParam {
    Linear(cadcraft_doc::dynblock::LinearParam),
    Point(cadcraft_doc::dynblock::PointParam),
    /// Pairs with no action (see [`cadcraft_doc::dynblock::author_visibility`]).
    Visibility(cadcraft_doc::dynblock::VisibilityParam),
    Rotation(cadcraft_doc::dynblock::RotationParam),
    Flip(cadcraft_doc::dynblock::FlipParam),
    Xy(cadcraft_doc::dynblock::XyParam),
    Polar(cadcraft_doc::dynblock::PolarParam),
    /// Pairs with no action (see [`cadcraft_doc::dynblock::author_alignment`]).
    Alignment(cadcraft_doc::dynblock::AlignmentParam),
    /// Pairs with no action (see [`cadcraft_doc::dynblock::author_base_point`]).
    BasePoint(cadcraft_doc::dynblock::BasePointParam),
    /// Pairs with exactly one action, [`PendingAction::Lookup`] — which also carries the
    /// separate input parameter a real Lookup table needs (see
    /// [`cadcraft_doc::dynblock::LookupParam`]'s own doc comment for why that lives on the
    /// action rather than needing this enum to hold two parameters at once).
    Lookup(cadcraft_doc::dynblock::LookupParam),
}

/// An action authored in this session (BACTIONTOOL), paired with [`PendingParam`]: a Stretch or
/// Scale action pairs with a Linear parameter, a Move action with a Point parameter, a Rotate
/// action with a Rotation parameter, a Flip action with a Flip parameter.
#[derive(Clone, Debug, PartialEq)]
pub enum PendingAction {
    Stretch(cadcraft_doc::dynblock::StretchAction),
    Move(cadcraft_doc::dynblock::MoveAction),
    Rotate(cadcraft_doc::dynblock::RotateAction),
    Flip(cadcraft_doc::dynblock::FlipAction),
    Scale(cadcraft_doc::dynblock::ScaleAction),
    /// Pairs with an Xy parameter (see [`cadcraft_doc::dynblock::author_xy_array`]).
    Array(cadcraft_doc::dynblock::ArrayAction),
    /// Pairs with the Lookup parameter: also carries the separate input Linear parameter a real
    /// Lookup table needs (see [`PendingParam::Lookup`] and
    /// [`cadcraft_doc::dynblock::LookupParam`]'s own doc comment).
    Lookup(cadcraft_doc::dynblock::LookupAction),
}

/// The Block Editor open in a drawing.
#[derive(Clone, Debug)]
pub struct BlockEdit {
    /// The block being edited, as the drawing names it.
    pub name: String,
    /// The drawing outside the editor: its drawing, undo history, selection and views, put back
    /// by BCLOSE. Its own `block_edit` is always `None`.
    pub host: Box<DocState>,
    /// The editor's drawing as last saved into the block; later changes are unsaved.
    pub saved: Arc<Drawing>,
    /// The block's objects as the drawing has them (block coordinates): objects left unchanged in
    /// the editor are saved back exactly as they were.
    original: EntityStore,
    /// The block's base point, at the origin in the editor.
    base: Vec2,
    /// The editor is open on the drawing itself ([`CURRENT_DRAWING`]).
    pub current: bool,
    pub pending_param: Option<PendingParam>,
    pub pending_action: Option<PendingAction>,
    /// While a Visibility parameter is pending with at least one state: the state name the
    /// canvas currently previews (AutoCAD's own Visibility States ribbon dropdown). `None`
    /// shows every controlled object, same as before this preview existed. Never persisted —
    /// it only ever drives [`Drawing::hidden_objects`] on the editor's own live document, which
    /// [`BlockEdit::compose_objects`] always takes from `host` instead, and BCLOSE/a fresh
    /// BEDIT always starts it back at `None`.
    pub visibility_preview: Option<String>,
    /// Authoring at the last successful BSAVE; pending options survive graph regeneration.
    saved_param: Option<PendingParam>,
    saved_action: Option<PendingAction>,
    /// The editor's own live document's foreign data and handle counter, from just before the
    /// CURRENT pending parameter/action pair was first committed to the graph (BSAVE, BSAVEAS,
    /// or a recovery/autosave snapshot) in this still-open session; `None` when the pending
    /// pair has never been committed yet. [`BlockEdit::compose_base`] rolls the editor's doc
    /// back to this before composing, so re-authoring the SAME still-pending pair (its content
    /// possibly having changed, e.g. a Linear parameter later paired with a Stretch action)
    /// replaces its own prior graph entries in place rather than appending a duplicate of
    /// itself every time it's resaved unchanged. A fresh BPARAMETER call clears it (`bparam.rs`
    /// resets it whenever it starts a genuinely new pending pair), so the pair it replaces — now
    /// finalized — stays in the graph permanently instead of being rolled back too.
    pub(crate) pending_committed: Option<(Arc<cadcraft_doc::foreign::Foreign>, u64)>,
}

/// Why a block can't be opened in the Block Editor, if it can't.
pub fn refusal(d: &Drawing, name: &str) -> Option<String> {
    let Some(b) = d.block(name) else { return Some(format!("Block \"{name}\" not found.")) };
    if b.xref_path.is_some() {
        return Some(format!("\"{}\" is an external reference; open its drawing (XOPEN) to edit it.", b.name));
    }
    if b.anonymous || b.name.starts_with('*') {
        return Some(format!("\"{}\" is an anonymous block made by another object; it can't be edited in the Block Editor.", b.name));
    }
    None
}

/// `store` moved by `m`, objects in the same order with the same handles.
fn moved(store: &EntityStore, m: &Mat3) -> EntityStore {
    let mut out = EntityStore::new();
    for e in store.iter() {
        let mut e = (**e).clone();
        e.kind.transform(m);
        out.push(e);
    }
    out
}

/// Whether any object of `store` refers to block `name`, directly or through nested blocks of `d`.
fn refers_to(d: &Drawing, store: &EntityStore, name: &str) -> bool {
    let mut todo: Vec<String> = store.iter().filter_map(|e| if let EntityKind::Insert(i) = &e.kind { Some(i.block.clone()) } else { None }).collect();
    let mut seen = std::collections::HashSet::new();
    while let Some(b) = todo.pop() {
        if b.eq_ignore_ascii_case(name) {
            return true;
        }
        if seen.insert(b.to_ascii_uppercase())
            && let Some(blk) = d.block(&b)
        {
            todo.extend(blk.entities.iter().filter_map(|e| if let EntityKind::Insert(i) = &e.kind { Some(i.block.clone()) } else { None }));
        }
    }
    false
}

impl BlockEdit {
    /// The editor's objects in block coordinates, ready to be the block's: unchanged objects are
    /// the block's own, the others are moved back from the editor's origin to the base point.
    fn block_objects(&self, editor: &Drawing) -> EntityStore {
        if self.base == Vec2::ZERO {
            return editor.model.clone();
        }
        let (to_editor, back) = (Mat3::translate(-self.base), Mat3::translate(self.base));
        let mut out = EntityStore::new();
        for e in editor.model.iter() {
            let unchanged = self.original.get(e.handle).filter(|o| {
                let mut shown = (***o).clone();
                shown.kind.transform(&to_editor);
                shown == **e
            });
            match unchanged {
                Some(o) => out.push((**o).clone()),
                None => {
                    let mut e = (**e).clone();
                    e.kind.transform(&back);
                    out.push(e);
                }
            }
        }
        out
    }

    /// `live` (the editor's own current document) with its foreign data and handle counter
    /// rolled back to before the CURRENT pending pair's own last commit, when it has had one
    /// (see `pending_committed`'s own doc comment) — so `compose` re-authors the pending pair
    /// in place instead of appending a duplicate of its own prior version. Only `foreign`/
    /// `handseed` are rolled back: everything else (the model, any ordinary geometry edits made
    /// since) stays `live`'s own current state.
    fn compose_base(&self, live: &Arc<Drawing>) -> Arc<Drawing> {
        match &self.pending_committed {
            Some((foreign, handseed)) => {
                let mut d = (**live).clone();
                d.foreign = foreign.clone();
                d.handseed = *handseed;
                Arc::new(d)
            }
            None => live.clone(),
        }
    }

    /// The drawing with the editor's objects saved into block `name` (the edited block, or a new
    /// name for BSAVEAS), from `editor`, the editor's drawing.
    pub fn compose(&self, editor: &Drawing, name: &str) -> Result<Drawing> {
        let mut d = self.compose_objects(editor, name)?;
        // An authored parameter (BPARAMETER) and its paired action (BACTIONTOOL) aren't kept
        // anywhere else: every save regenerates the block's dynamic-block data from them, under
        // the saved block's own name (or `*Model_Space` when editing the drawing itself, as the
        // reader keys a dynamic block's own drawing).
        if let Some(param) = &self.pending_param {
            let record =
                if self.current { "*Model_Space".to_string() } else { d.block(name).map(|b| b.name.clone()).unwrap_or_else(|| name.to_string()) };
            let outcome = match (param, self.pending_action.as_ref()) {
                (PendingParam::Linear(p), None) => cadcraft_doc::dynblock::author_linear_stretch(&mut d, &record, p, None),
                (PendingParam::Linear(p), Some(PendingAction::Stretch(a))) => {
                    cadcraft_doc::dynblock::author_linear_stretch(&mut d, &record, p, Some(a))
                }
                (PendingParam::Linear(p), Some(PendingAction::Scale(a))) => cadcraft_doc::dynblock::author_linear_scale(&mut d, &record, p, Some(a)),
                (PendingParam::Point(p), None) => cadcraft_doc::dynblock::author_point_move(&mut d, &record, p, None),
                (PendingParam::Point(p), Some(PendingAction::Move(a))) => cadcraft_doc::dynblock::author_point_move(&mut d, &record, p, Some(a)),
                (PendingParam::Point(p), Some(PendingAction::Array(a))) => cadcraft_doc::dynblock::author_point_array(&mut d, &record, p, Some(a)),
                (PendingParam::Visibility(p), None) => cadcraft_doc::dynblock::author_visibility(&mut d, &record, p),
                (PendingParam::Rotation(p), None) => cadcraft_doc::dynblock::author_rotation_rotate(&mut d, &record, p, None),
                (PendingParam::Rotation(p), Some(PendingAction::Rotate(a))) => {
                    cadcraft_doc::dynblock::author_rotation_rotate(&mut d, &record, p, Some(a))
                }
                (PendingParam::Flip(p), None) => cadcraft_doc::dynblock::author_flip_flip(&mut d, &record, p, None),
                (PendingParam::Flip(p), Some(PendingAction::Flip(a))) => cadcraft_doc::dynblock::author_flip_flip(&mut d, &record, p, Some(a)),
                (PendingParam::Xy(p), None) => cadcraft_doc::dynblock::author_xy_move(&mut d, &record, p, None),
                (PendingParam::Xy(p), Some(PendingAction::Move(a))) => cadcraft_doc::dynblock::author_xy_move(&mut d, &record, p, Some(a)),
                (PendingParam::Xy(p), Some(PendingAction::Array(a))) => cadcraft_doc::dynblock::author_xy_array(&mut d, &record, p, Some(a)),
                (PendingParam::Polar(p), None) => cadcraft_doc::dynblock::author_polar_move(&mut d, &record, p, None),
                (PendingParam::Polar(p), Some(PendingAction::Move(a))) => cadcraft_doc::dynblock::author_polar_move(&mut d, &record, p, Some(a)),
                (PendingParam::Alignment(p), None) => cadcraft_doc::dynblock::author_alignment(&mut d, &record, p),
                (PendingParam::BasePoint(p), None) => cadcraft_doc::dynblock::author_base_point(&mut d, &record, p),
                (PendingParam::Lookup(p), Some(PendingAction::Lookup(a))) => cadcraft_doc::dynblock::author_lookup(&mut d, &record, &a.input, p, a),
                (PendingParam::Lookup(_), None) => {
                    Err("A Lookup parameter needs its paired Lookup action (BACTIONTOOL), which also carries the input parameter.".into())
                }
                (PendingParam::Linear(_), Some(PendingAction::Move(_)))
                | (PendingParam::Linear(_), Some(PendingAction::Rotate(_)))
                | (PendingParam::Linear(_), Some(PendingAction::Flip(_)))
                | (PendingParam::Linear(_), Some(PendingAction::Array(_)))
                | (PendingParam::Point(_), Some(PendingAction::Stretch(_)))
                | (PendingParam::Point(_), Some(PendingAction::Rotate(_)))
                | (PendingParam::Point(_), Some(PendingAction::Flip(_)))
                | (PendingParam::Point(_), Some(PendingAction::Scale(_)))
                | (PendingParam::Visibility(_), Some(_))
                | (PendingParam::Rotation(_), Some(PendingAction::Stretch(_)))
                | (PendingParam::Rotation(_), Some(PendingAction::Move(_)))
                | (PendingParam::Rotation(_), Some(PendingAction::Flip(_)))
                | (PendingParam::Rotation(_), Some(PendingAction::Scale(_)))
                | (PendingParam::Rotation(_), Some(PendingAction::Array(_)))
                | (PendingParam::Flip(_), Some(PendingAction::Stretch(_)))
                | (PendingParam::Flip(_), Some(PendingAction::Move(_)))
                | (PendingParam::Flip(_), Some(PendingAction::Rotate(_)))
                | (PendingParam::Flip(_), Some(PendingAction::Scale(_)))
                | (PendingParam::Flip(_), Some(PendingAction::Array(_)))
                | (PendingParam::Xy(_), Some(PendingAction::Stretch(_)))
                | (PendingParam::Xy(_), Some(PendingAction::Rotate(_)))
                | (PendingParam::Xy(_), Some(PendingAction::Flip(_)))
                | (PendingParam::Xy(_), Some(PendingAction::Scale(_)))
                | (PendingParam::Polar(_), Some(PendingAction::Stretch(_)))
                | (PendingParam::Polar(_), Some(PendingAction::Rotate(_)))
                | (PendingParam::Polar(_), Some(PendingAction::Flip(_)))
                | (PendingParam::Polar(_), Some(PendingAction::Scale(_)))
                | (PendingParam::Polar(_), Some(PendingAction::Array(_)))
                | (PendingParam::Alignment(_), Some(_))
                | (PendingParam::BasePoint(_), Some(_))
                | (PendingParam::Lookup(_), Some(PendingAction::Stretch(_)))
                | (PendingParam::Lookup(_), Some(PendingAction::Move(_)))
                | (PendingParam::Lookup(_), Some(PendingAction::Rotate(_)))
                | (PendingParam::Lookup(_), Some(PendingAction::Flip(_)))
                | (PendingParam::Lookup(_), Some(PendingAction::Scale(_)))
                | (PendingParam::Lookup(_), Some(PendingAction::Array(_)))
                | (PendingParam::Linear(_), Some(PendingAction::Lookup(_)))
                | (PendingParam::Point(_), Some(PendingAction::Lookup(_)))
                | (PendingParam::Rotation(_), Some(PendingAction::Lookup(_)))
                | (PendingParam::Flip(_), Some(PendingAction::Lookup(_)))
                | (PendingParam::Xy(_), Some(PendingAction::Lookup(_)))
                | (PendingParam::Polar(_), Some(PendingAction::Lookup(_))) => {
                    Err("That action type doesn't pair with the authored parameter type.".into())
                }
            };
            outcome.map_err(EngineError::Other)?;
        }
        Ok(d)
    }

    /// Compose geometry and tables before regenerating pending authoring on the owned clone.
    fn compose_objects(&self, editor: &Drawing, name: &str) -> Result<Drawing> {
        // The drawing itself: the editor's drawing is the drawing.
        if self.current {
            if !name.eq_ignore_ascii_case(CURRENT_DRAWING) {
                return Err(EngineError::Other("The current drawing can't be saved as a block from the Block Editor; use WBLOCK or BLOCK.".into()));
            }
            return Ok(editor.clone());
        }
        if refers_to(editor, &editor.model, name) {
            return Err(EngineError::Other(format!("Block \"{name}\" can't contain a reference to itself.")));
        }
        let host = &self.host.doc;
        let mut d = editor.clone();
        d.model = host.model.clone();
        d.layouts = host.layouts.clone();
        d.groups = host.groups.clone();
        d.constraints = host.constraints.clone();
        d.vports = host.vports.clone();
        d.hidden_objects = host.hidden_objects.clone();
        let entities = self.block_objects(editor);
        // The edited block's properties (the editor's definition, else the drawing's): the objects
        // are placed for its base point, also when saved under another name (BSAVEAS).
        let template = editor.block(&self.name).or_else(|| host.block(&self.name));
        let mut b = match template {
            Some(b) => (**b).clone(),
            None => cadcraft_doc::Block::new(name),
        };
        // Block names are case-insensitive: an existing block keeps its name's spelling.
        let key = d.blocks.keys().find(|k| k.eq_ignore_ascii_case(name)).cloned().unwrap_or_else(|| name.to_string());
        if !b.name.eq_ignore_ascii_case(name) {
            b.name = key.clone();
        }
        b.base.x = self.base.x;
        b.base.y = self.base.y;
        b.entities = entities;
        d.blocks.insert(key, Arc::new(b));
        Ok(d)
    }
}

impl DocState {
    /// The drawing as a file saves it: outside the Block Editor's changes while it is open.
    pub fn drawing(&self) -> &Arc<Drawing> {
        match &self.block_edit {
            Some(be) => &be.host.doc,
            None => &self.doc,
        }
    }
    /// [`DocState::drawing`], to change it (a save's file version).
    pub fn drawing_arc_mut(&mut self) -> &mut Arc<Drawing> {
        match &mut self.block_edit {
            Some(be) => &mut be.host.doc,
            None => &mut self.doc,
        }
    }
    /// The block the Block Editor is editing, when it is open.
    pub fn block_editor(&self) -> Option<&str> {
        self.block_edit.as_ref().map(|b| b.name.as_str())
    }
    /// The Block Editor has changes not yet saved into the block.
    pub fn block_unsaved(&self) -> bool {
        self.block_edit
            .as_ref()
            .is_some_and(|b| !Arc::ptr_eq(&b.saved, &self.doc) || b.pending_param != b.saved_param || b.pending_action != b.saved_action)
    }
    /// The drawing to keep for recovery (autosave): with the Block Editor's unsaved changes in the
    /// block, so a crash doesn't lose them. An error when the editor's changes can't be put in the
    /// block (it would contain itself): the host drawing alone would lose them.
    pub fn recovery_drawing(&self) -> Result<Arc<Drawing>> {
        match &self.block_edit {
            Some(be) if self.block_unsaved() => be.compose(&be.compose_base(&self.doc), &be.name).map(Arc::new),
            Some(be) => Ok(be.host.doc.clone()),
            None => Ok(self.doc.clone()),
        }
    }

    /// Open the Block Editor on block `name` (BEDIT).
    /// With `create`, a name no block has yet starts a new, empty block, which BSAVE creates.
    pub fn open_block_editor(&mut self, name: &str, create: bool) -> Result<()> {
        if let Some(open) = self.block_editor() {
            return Err(EngineError::Other(format!("The Block Editor is already open on \"{open}\"; close it first (BCLOSE).")));
        }
        if name.trim().eq_ignore_ascii_case(CURRENT_DRAWING) {
            let host = Box::new(self.clone());
            let editor = self.doc.clone();
            self.enter_block_editor(BlockEdit {
                name: CURRENT_DRAWING.into(),
                host,
                saved: editor,
                original: EntityStore::new(),
                base: Vec2::ZERO,
                current: true,
                pending_param: None,
                pending_action: None,
                visibility_preview: None,
                saved_param: None,
                saved_action: None,
                pending_committed: None,
            });
            return Ok(());
        }
        let block = match self.doc.block(name) {
            None if create => Arc::new(cadcraft_doc::Block::new(name)),
            _ => {
                if let Some(why) = refusal(&self.doc, name) {
                    return Err(EngineError::Other(why));
                }
                self.doc.block(name).cloned().ok_or_else(|| EngineError::Other(format!("Block \"{name}\" not found.")))?
            }
        };
        let base = block.base.xy();
        let mut d = (*self.doc).clone();
        d.model = if base == Vec2::ZERO { block.entities.clone() } else { moved(&block.entities, &Mat3::translate(-base)) };
        // The drawing's own groups, constraints and hidden objects stay with it.
        d.groups.clear();
        d.constraints.clear();
        d.hidden_objects.clear();
        let host = Box::new(self.clone());
        let editor = Arc::new(d);
        self.doc = editor.clone();
        self.enter_block_editor(BlockEdit {
            name: block.name.clone(),
            host,
            saved: editor,
            original: block.entities.clone(),
            base,
            current: false,
            pending_param: None,
            pending_action: None,
            visibility_preview: None,
            saved_param: None,
            saved_action: None,
            pending_committed: None,
        });
        Ok(())
    }

    /// Start editing in the Block Editor `be` (the drawing is already the editor's): a fresh
    /// undo history, nothing selected, model space.
    fn enter_block_editor(&mut self, be: BlockEdit) {
        self.undo.clear();
        self.redo.clear();
        self.undo_ctl = Default::default();
        self.selection.clear();
        self.previous_selection.clear();
        self.space = cadcraft_doc::Space::Model;
        self.mspace = None;
        self.tiles = Default::default();
        self.views.clear();
        self.view_history.clear();
        self.block_edit = Some(be);
        self.revision += 1;
    }

    /// Save the Block Editor's objects into the block (BSAVE), or into a new block `as_name`
    /// (BSAVEAS), which the editor then edits. One undo step in the drawing.
    pub fn save_block_editor(&mut self, as_name: Option<&str>) -> Result<()> {
        let Some(be) = &self.block_edit else { return Err(EngineError::Other("The Block Editor is not open.".into())) };
        let name = as_name.unwrap_or(&be.name).to_string();
        // Roll back to before the pending pair's own last commit (if it has had one) before
        // composing: see `pending_committed`'s and `compose_base`'s own doc comments for why —
        // in short, so resaving the SAME still-pending pair replaces its prior graph entries
        // rather than appending a duplicate of itself every time.
        let base = be.compose_base(&self.doc);
        let pre_commit = (base.foreign.clone(), base.handseed);
        let d = be.compose(&base, &name)?;
        let original = d.block(&name).map(|b| b.entities.clone()).unwrap_or_default();
        let name = d.block(&name).map(|b| b.name.clone()).unwrap_or(name);
        // Carry the composed block's foreign data (the xdict/evaluation-graph tags `author_*`
        // just wrote or appended to) back into the editor's own live document, not only into
        // the host's: otherwise the editor keeps reading the pre-save foreign data for the rest
        // of this still-open BEDIT session, so the NEXT `bparameter`/`bactiontool` pair sees no
        // graph at all (`dynblock::author_target` takes its `Target::Fresh` path again) and
        // BSAVE silently overwrites the first pair instead of appending the second one to it.
        // Closing and reopening the Block Editor happened to dodge this because reopening
        // re-clones the drawing from the host, which *did* get the composed foreign data.
        let mut editor = (*self.doc).clone();
        editor.foreign = d.foreign.clone();
        // `author_*` mints fresh handles from `d`'s own counter (`Drawing::new_handle`, a plain
        // field, not part of `foreign`); carrying only `foreign` forward left the editor's own
        // counter stale, so the NEXT pair's fresh handles collided with this pair's already-
        // written objects (overwriting one of them, which is what actually broke appending: the
        // foreign-data fix alone wasn't sufficient — confirmed by instrumenting `compose` and
        // seeing the second pair's own composed `d` already unreadable before this was added).
        editor.bump_handseed(cadcraft_doc::Handle(d.handseed));
        let editor = Arc::new(editor);
        self.doc = editor.clone();
        let Some(be) = &mut self.block_edit else { return Ok(()) };
        let before = be.host.doc.clone();
        let selection = be.host.selection.clone();
        be.host.push_undo(Snapshot { label: UNDO_LABEL.into(), doc: before, selection });
        be.host.doc = Arc::new(d);
        be.host.revision += 1;
        be.original = original;
        be.saved = editor;
        be.saved_param = be.pending_param.clone();
        be.saved_action = be.pending_action.clone();
        if be.pending_committed.is_none() {
            be.pending_committed = Some(pre_commit);
        }
        be.name = name;
        self.revision += 1;
        Ok(())
    }

    /// Close the Block Editor (BCLOSE), saving its changes into the block first when `save`.
    pub fn close_block_editor(&mut self, save: bool) -> Result<()> {
        if self.block_edit.is_none() {
            return Err(EngineError::Other("The Block Editor is not open.".into()));
        }
        if save && self.block_unsaved() {
            self.save_block_editor(None)?;
        }
        let Some(be) = self.block_edit.take() else { return Ok(()) };
        let host = *be.host;
        self.doc = host.doc;
        self.undo = host.undo;
        self.redo = host.redo;
        self.undo_ctl = host.undo_ctl;
        // The drawing comes back with nothing selected; Previous is what was selected before.
        self.selection.clear();
        self.previous_selection = if host.selection.is_empty() { host.previous_selection } else { host.selection };
        self.space = host.space;
        self.mspace = host.mspace;
        self.tiles = host.tiles;
        self.views = host.views;
        self.view_history = host.view_history;
        self.revision += 1;
        Ok(())
    }
}
