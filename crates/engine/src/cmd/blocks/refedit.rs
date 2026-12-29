//! REFEDIT, REFSET and REFCLOSE: edit a block reference in place.
//!
//! REFEDIT hides the picked reference and puts the block's objects (all, or the ones named) into
//! the drawing where the reference shows them: the *working set*, ordinary objects that every
//! command edits. The rest of the block stands there as faded copies, and everything else in the
//! drawing is locked ([`crate::cmd::curves::is_locked`], enforced by [`after_command`]). Objects
//! drawn while editing join the working set. REFSET adds objects to or removes them from it.
//! REFCLOSE writes the working set back into the block definition, so every reference to the
//! block shows the change, or discards the edit.
//!
//! The state is [`Drawing::refedit`]: it travels with undo, is never written to a file (files
//! are written from [`Drawing::committed`]) and ends with the drawing it belongs to.
//!
//! An xref reference can be edited too: its block's objects came from the xref's own source
//! file, with their layer/linetype/style/block names renamed `xref|name` on import
//! ([`super::xref::load::import`]). REFCLOSE Save reverses that renaming and writes the edited
//! objects back into that same source file on disk (never anywhere else, and never on Discard),
//! through the atomic-write helper every other on-disk write in this engine uses; the host's own
//! cached copy of the xref's block updates the same way an ordinary block's does, so every other
//! reference shows the change at once (XREF Reload picks up the saved file in any other drawing
//! that references it). Not yet: annotative scale contexts. Picking a reference nested inside
//! another one is handled: the interactive command lists every nesting level under the pick
//! point (outermost first, as AutoCAD's Reference Edit dialog's Reference Name box does) and
//! lets the user choose one; the JSON form takes a world `point` and an optional 1-based
//! `level` (default 1, the outermost — unchanged from before nested picking existed). Nesting
//! never descends into an xref: only a direct pick of the xref reference itself can be edited.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cadcraft_doc::{Block, Drawing, Entity, EntityKind, EntityStore, Handle, MAX_BLOCK_DEPTH, RefEdit, Space, Transparency, WorkItem};
use cadcraft_geom::{Mat3, Vec2};
use serde_json::{Value, json};

use super::super::curves::{handle_value, pick_aperture};
use super::super::machines::{SelOutcome, SelectPhase};
use super::attribs::{attdefs, sync_except};
use super::xref::load;
use super::{referenced_block, references_block};
use crate::cmd::{CommandSpec, bad, bool_or, has_doc, str_param, targets};
use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

// Transparency of the faded copies of the block's other objects: XFADECTL, 0-90, default 70
// (AutoCAD's own default is 50; CADCraft's established default is kept, just made settable).

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("refedit", "Edit Reference In-Place", run_refedit)
            .menu(&["Tools", "Xref and Block In-place Editing", "Edit Reference In-Place"])
            .params(
                "{handle? | handles? | name? (a block reference, default the selection) | point?: [x, y] (world point to pick at), level?: int (1-based, outermost first; default 1), objects?: [block object handles] (default all)} → {block, insert, working: [handles], faded, level?, levels?}",
            )
            .enabled(has_doc)
            .interactive(|_| Ok(Box::new(RefeditM::default()))),
        CommandSpec::new("refset", "Working Set", run_refset)
            .menu(&["Tools", "Xref and Block In-place Editing", "Add to Working Set"])
            .params("{add?: [handles], remove?: [handles]} (or {handles, mode?: \"add\"|\"remove\"}); with neither: lists the working set → {working: [handles], added, removed}")
            .enabled(editing)
            .interactive(|_| Ok(Box::new(RefsetM::default()))),
        CommandSpec::new("refclose", "Save Reference Edits", run_refclose)
            .menu(&["Tools", "Xref and Block In-place Editing", "Save Reference Edits"])
            .params("{option?: \"save\"|\"discard\" | save?: bool (default true)} → {block, saved, objects}")
            .enabled(editing)
            .interactive(|_| Ok(Box::new(RefcloseM))),
    ]
}

fn editing(s: &Session) -> std::result::Result<(), String> {
    has_doc(s)?;
    if s.doc().is_ok_and(|d| d.refedit.is_some()) { Ok(()) } else { Err("no block reference is being edited (REFEDIT)".into()) }
}

fn active(s: &Session, cmd: &str) -> Result<RefEdit> {
    s.doc()?.refedit.clone().ok_or_else(|| bad(cmd, "no block reference is being edited (REFEDIT)"))
}

/// A block object as the drawing shows it through the edited reference.
fn to_host(to_world: &Mat3, e: &Entity, h: Handle, ghost: bool, fade: u8) -> Entity {
    let mut c = e.clone();
    c.handle = h;
    if ghost {
        // A faded background stand-in only: never promoted back into the working set (or into
        // the block at REFCLOSE) using ITS OWN stored data -- promotion always re-derives the
        // object fresh from `r.released`/the block's own entities (see REFSET `add`/`remove`
        // above). So there is no legitimate restore path that needs this copy's native DWG
        // payload, and carrying it forward onto `h` (a brand-new handle, while the untouched
        // original -- still naming the SAME handle-coded back references in its own copy of the
        // very same bytes -- keeps living in the block definition for the whole REFEDIT session)
        // is exactly the "same bytes, different identity" silent-corruption shape
        // `detach_duplicated_native_dwg` closes elsewhere (#528/FF1): if the host drawing is
        // saved while REFEDIT is active, both copies would reattach the identical embedded
        // extension-dictionary/reactor handle to two different DWG records. A non-ghost working
        // copy is NOT stripped here: it is always eventually restored verbatim (same kind,
        // including any native payload) to either its tracked original handle or a correctly
        // re-handled new one (REFCLOSE's own `to_block` call sites already handle that re-
        // handling case explicitly).
        c.detach_duplicated_native_dwg();
        c.common.transparency = Transparency::Percent(fade);
    }
    c.kind.transform(to_world);
    c
}

/// A drawing object as it belongs in the block, with the block object's handle `h`.
fn to_block(inv: &Mat3, e: &Entity, h: Handle) -> Entity {
    let mut c = e.clone();
    c.handle = h;
    c.kind.transform(inv);
    c
}

fn put(d: &mut Drawing, r: &RefEdit, e: Entity) -> Result<()> {
    d.ensure_layer(&e.common.layer);
    d.space_mut(&r.space).ok_or_else(|| bad("refedit", "the space of the reference is gone"))?.push(e);
    Ok(())
}

fn hexes(hs: impl IntoIterator<Item = Handle>) -> Vec<String> {
    hs.into_iter().map(|h| h.hex()).collect()
}

// ---------------- REFEDIT ----------------

/// One level of a nested-reference pick: `block`'s own objects, transformed to the drawing by
/// `to_world`; `next` is the handle (within `block.entities`) of the Insert that continues the
/// chain deeper, when the pick point also lands on something nested inside it.
struct ChainLevel {
    block: Arc<Block>,
    to_world: Mat3,
    next: Option<Handle>,
}

/// The reference(s) under `pt`: always at least the outermost one (`outer_blk`/`outer_to_world`),
/// followed by one entry per nested level the pick point also falls on, bounded by
/// [`MAX_BLOCK_DEPTH`] and by never revisiting a block already on the path (a self-referencing or
/// cyclic chain). A hostile drawing stops the walk at once; it never panics or loops forever.
/// Matches how AutoCAD's REFEDIT lists the hierarchy in its Reference Name box, outermost first.
fn nested_levels(d: &Drawing, outer_blk: Arc<Block>, outer_to_world: Mat3, pt: Vec2, aperture: f64) -> Vec<ChainLevel> {
    let mut seen = HashSet::new();
    seen.insert(outer_blk.name.to_ascii_uppercase());
    let mut levels = vec![ChainLevel { block: outer_blk, to_world: outer_to_world, next: None }];
    while levels.len() <= MAX_BLOCK_DEPTH {
        let Some(last) = levels.last() else { break };
        let Some(inv) = last.to_world.inverse() else { break };
        let local = inv.apply(pt);
        let scale = (last.to_world.a * last.to_world.a + last.to_world.b * last.to_world.b).sqrt();
        if !scale.is_finite() || scale < 1e-12 {
            break;
        }
        let local_ap = aperture / scale;
        let mut best: Option<(f64, Handle, Arc<Block>, Mat3)> = None;
        let ents: Vec<_> = last.block.entities.iter().collect();
        for e in ents.into_iter().rev() {
            let cadcraft_doc::EntityKind::Insert(ins) = &e.kind else { continue };
            if !e.common.visible {
                continue;
            }
            let Some(blk) = d.block(&ins.block) else { continue };
            if seen.contains(&blk.name.to_ascii_uppercase()) {
                continue;
            }
            let dist = crate::select::entity_distance(d, e, local, (local_ap / 4.0).max(1e-12));
            if dist <= local_ap && best.as_ref().is_none_or(|(bd, ..)| dist < *bd - 1e-12) {
                let to_world = last.to_world.then_before(ins.transform(blk.base.xy()));
                best = Some((dist, e.handle, blk.clone(), to_world));
                if dist == 0.0 {
                    break;
                }
            }
        }
        let Some((_, path, blk, to_world)) = best else { break };
        // A nested xref, generated geometry or self-reference can't be edited in place either,
        // so the chain ends at the deepest level that could be: offering it would just fail.
        if blk.xref_path.is_some() || blk.name.starts_with('*') || blk.array.is_some() {
            break;
        }
        let Some(last) = levels.last_mut() else { break };
        last.next = Some(path);
        seen.insert(blk.name.to_ascii_uppercase());
        levels.push(ChainLevel { block: blk, to_world, next: None });
    }
    levels
}

/// Finite, invertible and scaled equally in X and Y (not flat): required of the transform taking
/// the edited block's local coordinates to the drawing, whether it is one reference's own
/// transform or several nested ones composed together.
fn uniform_scale_ok(m: &Mat3) -> bool {
    let finite = [m.a, m.b, m.c, m.d, m.e, m.f].iter().all(|v| v.is_finite());
    if !finite {
        return false;
    }
    let sx = (m.a * m.a + m.b * m.b).sqrt();
    let sy = (m.c * m.c + m.d * m.d).sqrt();
    m.det().abs() >= 1e-12 && (sx - sy).abs() <= 1e-9 * sx.max(sy)
}

/// The `objects` parameter: the block objects to start the working set with (`None` for all).
fn parse_objects(p: &Value, blk: &Block) -> Result<Option<HashSet<Handle>>> {
    match p.get("objects") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(a)) if a.eq_ignore_ascii_case("all") => Ok(None),
        Some(Value::Array(a)) => {
            let mut set = HashSet::new();
            for v in a {
                let h = handle_value(v).ok_or_else(|| bad("refedit", format!("`objects`: {v} is not an object handle")))?;
                if blk.entities.get(h).is_none() {
                    return Err(bad("refedit", format!("object {} is not in block \"{}\"", h.hex(), blk.name)));
                }
                set.insert(h);
            }
            if set.is_empty() {
                return Err(bad("refedit", "`objects` is empty"));
            }
            Ok(Some(set))
        }
        Some(v) => Err(bad("refedit", format!("`objects` must be \"all\" or an array of handles, got {v}"))),
    }
}

/// A world point to pick at, from `{"point": [x, y]}`.
fn point_param(p: &Value) -> Option<Vec2> {
    let a = p.get("point")?.as_array()?;
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    (x.is_finite() && y.is_finite()).then(|| Vec2::new(x, y))
}

/// The `level` parameter (1-based, outermost first): which nesting level to edit when a pick
/// found more than one. Defaults to 1 (the outermost, today's and the JSON form's behaviour).
fn level_param(p: &Value) -> Option<usize> {
    p.get("level").and_then(Value::as_u64).map(|v| v as usize)
}

/// Finish starting the edit once the reference (`ih`, hidden while editing) and the chain of
/// nesting levels under it are known: validates the chosen level (`level`, 1-based), builds its
/// working set and the faded copies (its own and, for a nested choice, every level above it),
/// hides `ih` and activates the edit. A single-level chain behaves exactly as REFEDIT always has.
fn finish_edit(s: &mut Session, ih: Handle, space: Space, levels: Vec<ChainLevel>, level: usize, p: &Value) -> Result<Value> {
    if s.doc()?.refedit.is_some() {
        return Err(bad("refedit", "a reference is already being edited; finish with REFCLOSE"));
    }
    let n = levels.len();
    let idx = level.clamp(1, n.max(1)) - 1;
    let chosen = levels.get(idx).ok_or_else(|| bad("refedit", "select a block reference"))?;
    let blk = chosen.block.clone();
    let to_world = chosen.to_world;
    if blk.name.starts_with('*') || blk.array.is_some() {
        return Err(bad("refedit", format!("\"{}\" is generated geometry and can't be edited in place", blk.name)));
    }
    if let Some(xref_path) = blk.xref_path.clone() {
        // Checked here too (not just at REFCLOSE Save) so a dead or unreachable xref is caught
        // before the user invests any editing effort into something that can't be saved back.
        let host = s.state()?.path.clone();
        load::find(&xref_path, host.as_deref().map(Path::new), false).map_err(|m| match m {
            load::Missing::NotFound => bad("refedit", format!("\"{}\": its source file \"{xref_path}\" was not found", blk.name)),
            load::Missing::Refused(r) => bad("refedit", format!("\"{}\": its source file \"{xref_path}\" is not opened, {r}", blk.name)),
        })?;
    }
    if !uniform_scale_ok(&to_world) {
        return Err(bad("refedit", "the reference must be scaled equally in X and Y (and not flat) to be edited in place"));
    }
    let chosen_objects = parse_objects(p, &blk)?;
    let was_visible = s.doc()?.entity(ih).is_some_and(|e| e.common.visible);
    let mut r = RefEdit {
        block: blk.name.clone(),
        insert: ih,
        insert_was_visible: was_visible,
        space,
        to_world,
        items: Vec::new(),
        ghosts: Vec::new(),
        released: Vec::new(),
        chain_ghosts: Vec::new(),
    };
    let fade = s.settings.xfadectl;
    let doc = s.doc_mut()?;
    // Every level between the hidden top reference and the chosen one: its other objects stand
    // as permanent background (never promotable, never written back); the path onward is drawn
    // by the next level down instead, so it is skipped here.
    for lv in &levels[..idx] {
        for e in lv.block.entities.iter() {
            if Some(e.handle) == lv.next {
                continue;
            }
            let h = doc.new_handle();
            put(doc, &r, to_host(&lv.to_world, e, h, true, fade))?;
            r.chain_ghosts.push(h);
        }
    }
    for e in blk.entities.iter() {
        let working = chosen_objects.as_ref().is_none_or(|c| c.contains(&e.handle));
        let h = doc.new_handle();
        put(doc, &r, to_host(&to_world, e, h, !working, fade))?;
        if working {
            r.items.push(WorkItem { copy: h, source: Some(e.handle) });
        } else {
            r.ghosts.push((h, e.handle));
        }
    }
    doc.modify_entity(ih, |e| e.common.visible = false).map_err(|e| bad("refedit", e.to_string()))?;
    let mut out = json!({ "block": r.block, "insert": ih.hex(), "working": hexes(r.items.iter().map(|i| i.copy)), "faded": r.ghosts.len() });
    if n > 1
        && let Some(o) = out.as_object_mut()
    {
        o.insert("level".into(), json!(idx + 1));
        o.insert("levels".into(), json!(n));
    }
    let sel: Vec<Handle> = r.items.iter().map(|i| i.copy).collect();
    doc.refedit = Some(r);
    s.set_selection(sel);
    Ok(out)
}

/// REFEDIT by a world point (`{"point": [x, y]}`, the interactive command's own use): picks the
/// topmost reference there, walks any nesting under it and edits `level` (default 1, the
/// outermost — unchanged from before nested picking existed).
fn refedit_at_point(s: &mut Session, pt: Vec2, p: &Value) -> Result<Value> {
    let d = s.doc()?;
    let space = s.space();
    let ap = pick_aperture(s);
    let ih = crate::select::pick(d, &space, pt, ap).ok_or_else(|| bad("refedit", "no reference found at that point"))?;
    let ins = match d.entity(ih).map(|e| &e.kind) {
        Some(cadcraft_doc::EntityKind::Insert(i)) => i.clone(),
        _ => return Err(bad("refedit", "select a block reference")),
    };
    let space_of = d.space_of(ih).ok_or_else(|| bad("refedit", "the reference is in no space"))?;
    let blk = d.block(&ins.block).cloned().ok_or_else(|| bad("refedit", format!("block \"{}\" not found", ins.block)))?;
    let to_world = ins.transform(blk.base.xy());
    let levels = nested_levels(d, blk, to_world, pt, ap);
    let level = level_param(p).unwrap_or(1);
    finish_edit(s, ih, space_of, levels, level, p)
}

fn run_refedit(s: &mut Session, p: &Value) -> Result<Value> {
    if s.doc()?.refedit.is_some() {
        return Err(bad("refedit", "a reference is already being edited; finish with REFCLOSE"));
    }
    if let Some(pt) = point_param(p) {
        return refedit_at_point(s, pt, p);
    }
    let d = s.doc()?;
    let picked = match str_param(p, "name") {
        Some(n) => d
            .model
            .iter()
            .chain(d.layouts.iter().flat_map(|l| l.entities.iter()))
            .find(|e| matches!(&e.kind, cadcraft_doc::EntityKind::Insert(i) if i.block.eq_ignore_ascii_case(n)))
            .map(|e| e.handle),
        None => targets(s, p)?.into_iter().find(|h| d.entity(*h).is_some_and(|e| matches!(e.kind, cadcraft_doc::EntityKind::Insert(_)))),
    };
    let ih = picked.ok_or_else(|| bad("refedit", "select a block reference"))?;
    let (ins, space) = match d.entity(ih).map(|e| &e.kind) {
        Some(cadcraft_doc::EntityKind::Insert(i)) => (i.clone(), d.space_of(ih).ok_or_else(|| bad("refedit", "the reference is in no space"))?),
        _ => return Err(bad("refedit", "select a block reference")),
    };
    let blk = d.block(&ins.block).cloned().ok_or_else(|| bad("refedit", format!("block \"{}\" not found", ins.block)))?;
    let to_world = ins.transform(blk.base.xy());
    let levels = vec![ChainLevel { block: blk, to_world, next: None }];
    finish_edit(s, ih, space, levels, 1, p)
}

// ---------------- REFSET ----------------

fn handle_list(p: &Value, key: &str) -> Result<Vec<Handle>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => {
            a.iter().map(|v| handle_value(v).ok_or_else(|| bad("refset", format!("`{key}`: {v} is not an object handle")))).collect()
        }
        Some(v) => Err(bad("refset", format!("`{key}` must be an array of object handles, got {v}"))),
    }
}

fn run_refset(s: &mut Session, p: &Value) -> Result<Value> {
    let (mut add, mut remove) = (handle_list(p, "add")?, handle_list(p, "remove")?);
    let hs = handle_list(p, "handles")?;
    if str_param(p, "mode").is_some_and(|m| m.to_ascii_lowercase().starts_with('r')) {
        remove.extend(hs)
    } else {
        add.extend(hs)
    }
    apply_refset(s, &add, &remove)
}

fn apply_refset(s: &mut Session, add: &[Handle], remove: &[Handle]) -> Result<Value> {
    let mut r = active(s, "refset")?;
    let inv = r.to_world.inverse().ok_or_else(|| bad("refset", "the reference can't be inverted"))?;
    let d = s.doc()?;
    for h in add.iter().chain(remove) {
        if d.entity(*h).is_none() {
            return Err(bad("refset", format!("no object {}", h.hex())));
        }
    }
    if let Some(h) = remove.iter().find(|h| !r.is_working(**h)) {
        return Err(bad("refset", format!("object {} is not in the working set", h.hex())));
    }
    let blk = d.block(&r.block).cloned().ok_or_else(|| bad("refset", format!("block \"{}\" is gone; REFCLOSE Discard", r.block)))?;
    let (mut added, mut removed) = (0usize, 0usize);
    let fade = s.settings.xfadectl;
    let doc = s.doc_mut()?;
    for h in add {
        if *h == r.insert || r.is_working(*h) {
            continue;
        }
        if let Some(pos) = r.ghosts.iter().position(|(g, _)| g == h) {
            // A faded block object joins the working set (with the edits it had before).
            let (g, src) = r.ghosts.remove(pos);
            doc.remove_entity(g);
            let cur = match r.released.iter().position(|e| e.handle == src) {
                Some(i) => Some(r.released.remove(i)),
                None => blk.entities.get(src).map(|e| (**e).clone()),
            };
            if let Some(cur) = cur {
                let c = doc.new_handle();
                put(doc, &r, to_host(&r.to_world, &cur, c, false, fade))?;
                r.items.push(WorkItem { copy: c, source: Some(src) });
                added += 1;
            }
        } else {
            r.items.push(WorkItem { copy: *h, source: None });
            added += 1;
        }
    }
    for h in remove {
        let Some(pos) = r.items.iter().position(|i| i.copy == *h) else { continue };
        let item = r.items.remove(pos);
        if let Some(src) = item.source
            && let Some(e) = doc.entity(*h).map(|e| (**e).clone())
        {
            // Back to the block, edits kept, shown faded.
            let kept = to_block(&inv, &e, src);
            doc.remove_entity(*h);
            let g = doc.new_handle();
            put(doc, &r, to_host(&r.to_world, &kept, g, true, fade))?;
            r.ghosts.push((g, src));
            r.released.push(kept);
        }
        removed += 1;
    }
    let working = hexes(r.items.iter().map(|i| i.copy));
    doc.refedit = Some(r);
    Ok(json!({ "working": working, "added": added, "removed": removed }))
}

// ---------------- REFCLOSE ----------------

fn run_refclose(s: &mut Session, p: &Value) -> Result<Value> {
    let save = match str_param(p, "option") {
        Some(o) if o.to_ascii_lowercase().starts_with('d') => false,
        Some(o) if o.to_ascii_lowercase().starts_with('s') => true,
        Some(o) => return Err(bad("refclose", format!("unknown option \"{o}\" (save or discard)"))),
        None => bool_or(p, "save", true),
    };
    close(s, save)
}

fn close(s: &mut Session, save: bool) -> Result<Value> {
    let r = active(s, "refclose")?;
    // Work on a copy: the drawing changes only when everything went through.
    let mut nd: Drawing = s.doc()?.clone();
    let mut objects = 0;
    let mut attrs_changed = false;
    let mut xref_file: Option<PathBuf> = None;
    if save {
        let (n, changed) = commit_block(&mut nd, &r)?;
        objects = n;
        attrs_changed = changed;
        // An xref: write the new objects back into its own source file on disk before anything
        // here touches the live document, so a failure (missing file, permission denied, a
        // malformed or concurrently changed source) leaves both the file and the drawing exactly
        // as they were — the user still has REFCLOSE Discard.
        if let Some(blk) = nd.block(&r.block).cloned() {
            xref_file = writeback_xref(&*s, &blk)?;
        }
    }
    nd.end_refedit_discard(&r);
    *s.doc_mut()? = nd;
    s.set_selection(Vec::new());
    let mut synced = None;
    // AutoCAD's REFCLOSE Save brings every OTHER reference of the block in line with its
    // attribute definitions whenever the edit added or removed any (the same effect as running
    // ATTSYNC afterward), as one step with the save itself. Geometry-only edits never touch
    // other references: the attribute set is unchanged, so this does nothing extra.
    if attrs_changed {
        let (_, n) = sync_except(s, &r.block, r.insert)?;
        synced = Some(n);
    }
    let mut out = json!({ "block": r.block, "saved": save, "objects": objects });
    if let Some(n) = synced
        && let Some(o) = out.as_object_mut()
    {
        o.insert("synced".into(), json!(n));
    }
    if let Some(f) = &xref_file
        && let Some(o) = out.as_object_mut()
    {
        o.insert("xrefFile".into(), json!(f.to_string_lossy()));
    }
    Ok(out)
}

/// Undo the `"key|name"` renaming [`super::xref::load::import`] gave `e`'s layer, linetype,
/// style, dimstyle, mleader style, table style and block references on import, putting them back
/// in the xref source file's own namespace (names that import left alone — layer "0", the
/// built-in linetypes — are left alone here too).
fn unprefix_xref_refs(key: &str, e: &mut Entity) {
    let prefix = format!("{key}|");
    load::rename_refs(e, &|_, n| load::has_prefix(n, &prefix).then(|| n[prefix.len()..].to_string()));
}

/// If `blk` is an xref, write its new entities back into the very file they were read from
/// (never anywhere else), reversing the `"key|name"` symbol renaming import gave them, and
/// leaving that file completely untouched when anything here fails — REFCLOSE Discard is still
/// available, and the host drawing keeps its unsaved edit too (the caller hasn't committed `nd`
/// yet). Returns the file written to, or `None` when `blk` is an ordinary block.
fn writeback_xref(s: &Session, blk: &Block) -> Result<Option<PathBuf>> {
    let Some(xref_path) = blk.xref_path.clone() else { return Ok(None) };
    let host = s.state()?.path.clone();
    let file = load::find(&xref_path, host.as_deref().map(Path::new), false).map_err(|m| match m {
        load::Missing::NotFound => bad("refclose", format!("\"{}\": its source file \"{xref_path}\" was not found; use REFCLOSE Discard", blk.name)),
        load::Missing::Refused(r) => {
            bad("refclose", format!("\"{}\": its source file \"{xref_path}\" is not opened, {r}; use REFCLOSE Discard", blk.name))
        }
    })?;
    #[cfg(target_arch = "wasm32")]
    {
        let _ = file;
        Err(bad("refclose", "external references can't be saved on the web; use REFCLOSE Discard"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut xd = load::read_source(&file).map_err(|e| bad("refclose", format!("{}: {e}; use REFCLOSE Discard", file.to_string_lossy())))?;
        let mut store = EntityStore::new();
        for e in blk.entities.iter() {
            let mut c = (**e).clone();
            unprefix_xref_refs(&blk.name, &mut c);
            if let Some(refd) = referenced_block(&c)
                && xd.block(&refd).is_none()
            {
                return Err(bad(
                    "refclose",
                    format!(
                        "\"{refd}\" is not defined in {}: this edit references something the xref's own file doesn't have, and can't be saved to it. Use REFCLOSE Discard.",
                        file.to_string_lossy()
                    ),
                ));
            }
            xd.ensure_layer(&c.common.layer);
            store.push(c);
        }
        xd.model = store;
        let bytes = load::write_bytes(&xd, &file).map_err(|e| bad("refclose", format!("{}: {e}", file.to_string_lossy())))?;
        crate::atomic_write::write_atomic(&file, &bytes).map_err(|e| bad("refclose", format!("{}: {e}", file.to_string_lossy())))?;
        Ok(Some(file))
    }
}

/// Replace the block's objects by the working set (and move the drawing objects added to it
/// into the block). Returns the number of objects the block has now, and whether the set of
/// attribute definitions (by tag, any case) changed — added and/or removed — so the caller
/// knows whether every OTHER reference of the block needs reconciling (ATTSYNC's effect).
fn commit_block(nd: &mut Drawing, r: &RefEdit) -> Result<(usize, bool)> {
    let blk = nd.block(&r.block).cloned().ok_or_else(|| bad("refclose", format!("block \"{}\" is gone; use REFCLOSE Discard", r.block)))?;
    let inv = r.to_world.inverse().ok_or_else(|| bad("refclose", "the reference can't be inverted; use REFCLOSE Discard"))?;
    let before_tags: HashSet<String> = attdefs(&blk).iter().map(|a| a.tag.to_ascii_uppercase()).collect();
    let mut ents: Vec<Entity> = Vec::new();
    for e in blk.entities.iter() {
        match r.items.iter().find(|i| i.source == Some(e.handle)) {
            // A working object the user erased leaves the block.
            Some(i) => {
                if let Some(c) = nd.entity(i.copy) {
                    ents.push(to_block(&inv, c, e.handle));
                }
            }
            None => match r.released.iter().find(|x| x.handle == e.handle) {
                Some(x) => ents.push(x.clone()),
                None => ents.push((**e).clone()),
            },
        }
    }
    let mut moved = Vec::new();
    for i in r.items.iter().filter(|i| i.source.is_none()) {
        if let Some(c) = nd.entity(i.copy).map(|c| (**c).clone()) {
            let h = nd.new_handle();
            let mut e = to_block(&inv, &c, h);
            // `c` is an ordinary drawing object REFSET swept into the working set (never one of
            // the block's own objects: those keep their original handle via the `source: Some`
            // branch above). It is about to join the block under a brand-new handle, exactly the
            // re-handling `Entity::detach_duplicated_native_dwg` exists for (#528/FF1 round 4):
            // without this, an `Unknown` entity's raw merged DWG bitstream -- still naming `c`'s
            // OLD handle in its own embedded back references -- would ride along onto the new
            // block object's DIFFERENT handle, so the next DWG save would silently reattach that
            // payload to the wrong identity instead of either carrying it correctly or being
            // rejected loudly.
            e.detach_duplicated_native_dwg();
            ents.push(e);
            moved.push(i.copy);
        }
    }
    if references_block(nd, &ents, &r.block) {
        return Err(bad("refclose", format!("Block \"{}\" would reference itself; remove that reference or use REFCLOSE Discard.", r.block)));
    }
    let after_tags: HashSet<String> = ents
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::AttDef(a) if !a.constant => Some(a.tag.to_ascii_uppercase()),
            _ => None,
        })
        .collect();
    let changed = before_tags != after_tags;
    let n = ents.len();
    let mut store = EntityStore::new();
    for e in ents {
        store.push(e);
    }
    let key = nd.blocks.keys().find(|k| k.eq_ignore_ascii_case(&r.block)).cloned().unwrap_or_else(|| r.block.clone());
    let mut nb = (*blk).clone();
    nb.entities = store;
    nd.blocks.insert(key, Arc::new(nb));
    for h in moved {
        nd.remove_entity(h);
    }
    Ok((n, changed))
}

// ---------------- while editing ----------------

/// After a command ran: objects it created join the working set, and a command that changed
/// anything outside the working set is undone (returns the reason).
pub(crate) fn after_command(s: &mut Session, before: &Arc<Drawing>, id: &str) -> Option<String> {
    if matches!(id, "refedit" | "refset" | "refclose") || !crate::cmd::find_command(id).is_some_and(|c| c.undoable) {
        return None;
    }
    let rb = before.refedit.as_ref()?;
    let st = s.state_mut().ok()?;
    if Arc::ptr_eq(before, &st.doc) {
        return None;
    }
    let ra = st.doc.refedit.as_ref().filter(|ra| ra.insert == rb.insert)?;
    let owned: HashSet<Handle> = rb.items.iter().map(|i| i.copy).chain(rb.ghosts.iter().map(|g| g.0)).chain([rb.insert]).collect();
    let stores = |d: &Drawing| std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).cloned().collect::<Vec<_>>();
    let touched = stores(before)
        .iter()
        .any(|store| store.iter().any(|e| !owned.contains(&e.handle) && !st.doc.entity(e.handle).is_some_and(|a| Arc::ptr_eq(a, e))));
    if touched {
        st.doc = before.clone();
        return Some("Only the working set can be edited during REFEDIT (REFSET adds objects, REFCLOSE ends the edit).".into());
    }
    let seed = before.handseed;
    let mut new: Vec<Handle> = Vec::new();
    for store in stores(&st.doc) {
        new.extend(store.iter().map(|e| e.handle).filter(|h| h.0 >= seed && !ra.owns(*h)));
    }
    if !new.is_empty()
        && let Some(r) = Arc::make_mut(&mut st.doc).refedit.as_mut()
    {
        r.items.extend(new.into_iter().map(|copy| WorkItem { copy, source: None }));
    }
    None
}

/// Whether `h` may not be edited because a reference is being edited and it is not in the working set.
pub(crate) fn locked(d: &Drawing, h: Handle) -> bool {
    d.refedit.as_ref().is_some_and(|r| !r.is_working(h))
}

// ---------------- interactive ----------------

/// REFEDIT's prompt: pick a reference, then (only when the pick point lands on more than one
/// nesting level) choose which level to edit.
#[derive(Default)]
enum PickStage {
    #[default]
    Pick,
    /// The pick found this chain of nesting levels (outermost first; `labels` is `"1".."N"`
    /// for the keyword prompt); `outer` is the top-level reference to hide, `space` its space.
    Choose { outer: Handle, space: Space, levels: Vec<ChainLevel>, labels: Vec<String> },
}

#[derive(Default)]
struct RefeditM {
    sel: SelectPhase,
    stage: PickStage,
}

impl RefeditM {
    /// Run REFEDIT on an already-resolved handle (a pickfirst selection, a scripted
    /// `Input::Pick`, or a point that hit no nesting): exactly today's single-level path,
    /// including its error messages.
    fn run_picked(&mut self, s: &mut Session, hs: &[Handle]) -> Result<Step> {
        if hs.is_empty() {
            s.echo("0 found");
            return Ok(Step::Continue);
        }
        let spec = super::super::find_command("refedit").ok_or_else(|| EngineError::UnknownCommand("refedit".into()))?;
        (spec.run)(s, &json!({ "handles": hexes(hs.iter().copied()) }))?;
        s.set_selection(Vec::new());
        Ok(Step::Done)
    }
    /// A pick landed on more than one nesting level: tell the user what was found and wait for
    /// a level choice.
    fn offer_levels(&mut self, s: &mut Session, outer: Handle, space: Space, levels: Vec<ChainLevel>) -> Step {
        let labels: Vec<String> = (1..=levels.len()).map(|i| i.to_string()).collect();
        let desc = levels.iter().enumerate().map(|(i, lv)| format!("{}: {}", i + 1, lv.block.name)).collect::<Vec<_>>().join(", ");
        s.echo(format!("Nested references under the pick point (outermost first): {desc}"));
        self.stage = PickStage::Choose { outer, space, levels, labels };
        Step::Continue
    }
    fn choose(&mut self, s: &mut Session, outer: Handle, space: Space, levels: Vec<ChainLevel>, n: usize) -> Result<Step> {
        let out = finish_edit(s, outer, space, levels, n, &Value::Null)?;
        s.echo(format!("{} object(s) in the working set.", out.get("working").and_then(Value::as_array).map_or(0, Vec::len)));
        Ok(Step::Done)
    }
}

impl Interactive for RefeditM {
    fn name(&self) -> &'static str {
        "REFEDIT"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done {
            let hs = self.sel.picked.clone();
            return self.run_picked(s, &hs);
        }
        self.sel.single = true;
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.stage {
            PickStage::Pick => {
                let mut p = Prompt::new("Select reference", Accept::POINT);
                p.picks_one = true;
                p
            }
            PickStage::Choose { labels, .. } => {
                let mut p = Prompt::new(format!("Enter nesting level to edit [{}] <1>", labels.join("/")), Accept::TEXT);
                p.keywords = labels.clone();
                p.default = Some("1".into());
                p
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match std::mem::take(&mut self.stage) {
            PickStage::Pick => match i {
                Input::Cancel => Ok(Step::Cancel),
                // A pickfirst selection, a group pick or a scripted `Input::Pick` already named
                // a specific handle: no point to walk a nested chain from, so this is exactly
                // today's single-level path.
                Input::Pick(hs) => self.run_picked(s, &hs),
                Input::Point(pt) => {
                    let d = s.doc()?;
                    let space = s.space();
                    let ap = pick_aperture(s);
                    let Some(ih) = crate::select::pick(d, &space, pt, ap) else {
                        s.echo("0 found");
                        return Ok(Step::Continue);
                    };
                    let nested = d.entity(ih).and_then(|e| match &e.kind {
                        cadcraft_doc::EntityKind::Insert(ins) => d.block(&ins.block).cloned().map(|blk| (ins.clone(), blk)),
                        _ => None,
                    });
                    let Some((ins, blk)) = nested else {
                        return self.run_picked(s, &[ih]);
                    };
                    let to_world = ins.transform(blk.base.xy());
                    let levels = nested_levels(d, blk, to_world, pt, ap);
                    if levels.len() <= 1 {
                        return self.run_picked(s, &[ih]);
                    }
                    Ok(self.offer_levels(s, ih, space, levels))
                }
                Input::Enter => {
                    s.echo("0 found");
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            },
            PickStage::Choose { outer, space, levels, labels } => match i {
                Input::Cancel => Ok(Step::Cancel),
                Input::Enter => self.choose(s, outer, space, levels, 1),
                Input::Text(t) | Input::Keyword(t) => match t.trim().parse::<usize>() {
                    Ok(n) if n >= 1 && n <= levels.len() => self.choose(s, outer, space, levels, n),
                    _ => {
                        s.echo("Enter the number of the nesting level to edit.");
                        self.stage = PickStage::Choose { outer, space, levels, labels };
                        Ok(Step::Continue)
                    }
                },
                _ => {
                    self.stage = PickStage::Choose { outer, space, levels, labels };
                    Ok(Step::Continue)
                }
            },
        }
    }
}

#[derive(Default)]
enum RStage {
    #[default]
    Mode,
    Pick(bool),
}

#[derive(Default)]
struct RefsetM {
    stage: RStage,
    sel: SelectPhase,
}

impl Interactive for RefsetM {
    fn name(&self) -> &'static str {
        "REFSET"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        active(s, "refset").map(|_| Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.stage {
            RStage::Mode => {
                let mut p = Prompt::new("Enter an option [Add/Remove] <Add>", Accept::TEXT);
                p.keywords = vec!["Add".into(), "Remove".into()];
                p.default = Some("Add".into());
                p
            }
            RStage::Pick(remove) => {
                let mut p = self.sel.prompt();
                p.message = format!("Select objects to {}", if remove { "remove" } else { "add" });
                p
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match self.stage {
            RStage::Mode => {
                let remove = match i {
                    Input::Keyword(k) | Input::Text(k) => k.to_ascii_lowercase().starts_with('r'),
                    Input::Enter => false,
                    _ => return Ok(Step::Cancel),
                };
                self.sel = SelectPhase::begin(s);
                self.stage = RStage::Pick(remove);
                if self.sel.done {
                    let hs = self.sel.picked.clone();
                    return self.finish(s, remove, &hs);
                }
                Ok(Step::Continue)
            }
            RStage::Pick(remove) => match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => self.finish(s, remove, &hs),
            },
        }
    }
}

impl RefsetM {
    fn finish(&mut self, s: &mut Session, remove: bool, hs: &[Handle]) -> Result<Step> {
        let r = if remove { apply_refset(s, &[], hs) } else { apply_refset(s, hs, &[]) }?;
        s.echo(format!("{} object(s) in the working set.", r.get("working").and_then(Value::as_array).map_or(0, Vec::len)));
        s.set_selection(Vec::new());
        Ok(Step::Done)
    }
}

struct RefcloseM;

impl Interactive for RefcloseM {
    fn name(&self) -> &'static str {
        "REFCLOSE"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let mut p = Prompt::new("Enter option [Save/Discard reference changes] <Save>", Accept::TEXT);
        p.keywords = vec!["Save".into(), "Discard".into()];
        p.default = Some("Save".into());
        p
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let save = match i {
            Input::Keyword(k) | Input::Text(k) => !k.to_ascii_lowercase().starts_with('d'),
            Input::Enter => true,
            _ => return Ok(Step::Cancel),
        };
        let r = close(s, save)?;
        s.echo(if save { "Reference changes saved." } else { "Reference changes discarded." });
        let _ = r;
        Ok(Step::Done)
    }
}
