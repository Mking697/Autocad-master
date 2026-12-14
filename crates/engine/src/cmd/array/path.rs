//! ARRAYPATH: items placed along a curve. Associative by default (ARRAYASSOCIATIVITY, like
//! ARRAYRECT/ARRAYPOLAR): the items are cached as [`cadcraft_doc::PathPoint`]s on the array's
//! [`cadcraft_doc::PathArray`], and [`after_command`] resamples them from the path curve's live
//! geometry whenever it changes — edited, moved, stretched or reshaped — the same reactor-style
//! scheme `cmd::hatch::assoc` uses to keep a hatch linked to its boundary.

use std::sync::Arc;

use cadcraft_doc::{ArrayKind, ArrayParams, Drawing, Handle, PathArray, PathPoint};
use cadcraft_geom::Vec2;
use serde_json::Value;

use super::super::curves::{self, Chain};
use super::super::machines::{SelOutcome, SelectPhase, number};
use super::super::{CommandSpec, bad, bool_or, targets};
use super::{assoc_default, check_size, create, params};

use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

/// Keyword-only prompts: each typed token is matched on its own (no free text).
const KEYWORDS: Accept = Accept { point: false, number: false, text: false, select: false, enter: true };

fn other(m: impl Into<String>) -> EngineError {
    EngineError::Other(m.into())
}

fn yes(b: bool) -> &'static str {
    if b { "Yes" } else { "No" }
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("arraypath", "Path Array", run_arraypath)
            .menu(&["Modify", "Array", "Path Array"])
            .params(
                "{handles?, path (handle), count? (default 6) | spacing?, align?: bool (default true), associative?: bool (default ARRAYASSOCIATIVITY, on)} → {handle (the array, when associative), created (copies)}",
            )
            .interactive(|_| Ok(Box::new(PathArrayM::default()))),
    ]
}

/// Items along the path: `step` spacing from count/spacing, and `n` of them — a fixed count
/// divides a closed path evenly, an open path's last item sits at its far end; a spacing walks
/// the path's whole length.
pub(super) fn path_plan(c: &Chain, count: Option<usize>, spacing: Option<f64>) -> (usize, f64) {
    let l = c.len();
    match (count, spacing) {
        (_, Some(sp)) if sp.is_finite() && sp > 0.0 => (((l / sp).floor() as usize).saturating_add(1), sp),
        (Some(n), _) => {
            let n = n.max(1);
            (n, if c.closed { l / n as f64 } else { l / (n.max(2) - 1) as f64 })
        }
        _ => (6, if c.closed { l / 6.0 } else { l / 5.0 }),
    }
}

/// Where each item sits along `c`, relative to its own point at length 0 (also returned, in
/// world coordinates), with the path's tangent direction there (relative to the tangent at the
/// first item, so the first item's own rotation is always zero) when `align`. `None` when the
/// path cannot be measured at every item (never panics; the caller reports a plain error).
pub(super) fn path_positions(c: &Chain, n: usize, step: f64, align: bool) -> Option<(Vec2, Vec<PathPoint>)> {
    let n = n.min(curves::MAX_GEN);
    let (p0, t0) = c.at_length(0.0)?;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p, t) = c.at_length(step * i as f64)?;
        let tangent = if align { t.angle() - t0.angle() } else { 0.0 };
        out.push(PathPoint { point: p - p0, tangent });
    }
    Some((p0, out))
}

/// The path curve `path` as a [`Chain`] in `d`; a plain error (never a panic) for a missing
/// object, an object that isn't a curve, or a curve with no length.
pub(super) fn chain_of(d: &Drawing, path: Handle) -> Result<Chain> {
    let k = d.entity(path).ok_or_else(|| other("The path object was not found."))?.kind.clone();
    let c = Chain::of(&k).ok_or_else(|| other("Select a line, arc, circle, polyline, ellipse or spline as the path."))?;
    if c.len() <= 1e-12 {
        return Err(other("The path has no length."));
    }
    Ok(c)
}

fn run_arraypath(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let path = curves::handle_param(p, "path").ok_or_else(|| bad("arraypath", "`path` (handle) is required"))?;
    let objs: Vec<Handle> = hs.into_iter().filter(|h| *h != path).collect();
    if objs.is_empty() {
        return Err(other("Select objects to array."));
    }
    let count = p.get("count").and_then(Value::as_u64).map(|n| usize::try_from(n).unwrap_or(usize::MAX));
    let spacing = p.get("spacing").and_then(Value::as_f64);
    let align = bool_or(p, "align", true);
    let c = chain_of(s.doc()?, path)?;
    let (n, step) = path_plan(&c, count, spacing);
    check_size(s, n as u64, objs.len())?;
    let (base, positions) = path_positions(&c, n, step, align).ok_or_else(|| other("Could not place items along the path."))?;
    let kind = ArrayKind::Path(PathArray { path, align, positions });
    let p2 = params(kind, 1, 0.0);
    let associative = bool_or(p, "associative", assoc_default(s));
    create(s, &objs, base, p2, associative)
}

// ---------------- ARRAYPATH interactive ----------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Count,
    Assoc,
    Align,
}

/// ARRAYPATH: select objects, pick the path curve, then (at the count prompt) optionally flip
/// ASsociative or Align items; a count or Enter creates the array.
pub(crate) struct PathArrayM {
    sel: SelectPhase,
    objs: Vec<Handle>,
    path: Option<Handle>,
    stage: Stage,
    assoc: bool,
    align: bool,
    count: u64,
}

impl Default for PathArrayM {
    fn default() -> Self {
        PathArrayM { sel: SelectPhase::default(), objs: Vec::new(), path: None, stage: Stage::default(), assoc: true, align: true, count: 6 }
    }
}

impl PathArrayM {
    /// Start at the path prompt with the objects already selected (ARRAY > PAth).
    pub(crate) fn with_objects(objs: Vec<Handle>) -> Self {
        PathArrayM { sel: SelectPhase { picked: objs.clone(), done: true, ..SelectPhase::default() }, objs, ..PathArrayM::default() }
    }

    fn finish(&mut self, s: &mut Session) -> Result<Step> {
        let path = self.path.ok_or_else(|| other("No path selected."))?;
        let c = chain_of(s.doc()?, path)?;
        let (n, step) = path_plan(&c, Some(self.count as usize), None);
        check_size(s, n as u64, self.objs.len())?;
        let (base, positions) = path_positions(&c, n, step, self.align).ok_or_else(|| other("Could not place items along the path."))?;
        let kind = ArrayKind::Path(PathArray { path, align: self.align, positions });
        let p = params(kind, 1, 0.0);
        create(s, &self.objs.clone(), base, p, self.assoc)?;
        s.set_selection(Vec::new());
        s.echo(format!("Type = Path  Associative = {} ({} items)", yes(self.assoc), self.count.max(1)));
        Ok(Step::Done)
    }
}

impl Interactive for PathArrayM {
    fn name(&self) -> &'static str {
        "ARRAYPATH"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done {
            self.objs = self.sel.picked.clone();
        }
        self.assoc = assoc_default(s);
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if !self.sel.done {
            return self.sel.prompt();
        }
        if self.path.is_none() {
            return Prompt::new("Select path curve", Accept::POINT);
        }
        match self.stage {
            Stage::Count => {
                Prompt::new("Enter number of items along path", Accept::NUMBER).default(self.count.to_string()).kw(&["ASsociative", "Align items"])
            }
            Stage::Assoc => Prompt::new("Create associative array", KEYWORDS).kw(&["Yes", "No"]).default(yes(self.assoc)),
            Stage::Align => Prompt::new("Align items to path?", KEYWORDS).kw(&["Yes", "No"]).default(yes(self.align)),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if !self.sel.done {
            return match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Cancel),
                SelOutcome::Done(hs) => {
                    self.objs = hs;
                    Ok(Step::Continue)
                }
            };
        }
        if self.path.is_none() {
            return match i {
                Input::Point(p) => {
                    let h = curves::pick_at(s, p).ok_or_else(|| other("*Invalid selection*"))?;
                    let k = s.doc()?.entity(h).map(|e| e.kind.clone()).ok_or_else(|| other("*Invalid selection*"))?;
                    Chain::of(&k).ok_or_else(|| other("Select a curve as the path."))?;
                    self.path = Some(h);
                    Ok(Step::Continue)
                }
                Input::Enter => Ok(Step::Cancel),
                _ => Err(other("Requires a point.")),
            };
        }
        match (self.stage, i) {
            (Stage::Count, Input::Enter) => self.finish(s),
            (Stage::Count, Input::Keyword(k)) => {
                self.stage = match k.as_str() {
                    "ASsociative" => Stage::Assoc,
                    "Align items" => Stage::Align,
                    _ => return Err(other("Invalid option keyword.")),
                };
                Ok(Step::Continue)
            }
            (Stage::Count, Input::Text(t)) => match number(&t).filter(|n| *n >= 1.0) {
                Some(n) => {
                    self.count = n as u64;
                    self.finish(s)
                }
                None => Err(other("Requires a count of 1 or more.")),
            },
            (Stage::Assoc, Input::Enter) => {
                self.stage = Stage::Count;
                Ok(Step::Continue)
            }
            (Stage::Assoc, Input::Keyword(k)) => {
                self.assoc = match k.to_ascii_lowercase().chars().next() {
                    Some('y') => true,
                    Some('n') => false,
                    _ => return Err(other("Requires Yes or No.")),
                };
                self.stage = Stage::Count;
                Ok(Step::Continue)
            }
            (Stage::Align, Input::Enter) => {
                self.stage = Stage::Count;
                Ok(Step::Continue)
            }
            (Stage::Align, Input::Keyword(k)) => {
                self.align = match k.to_ascii_lowercase().chars().next() {
                    Some('y') => true,
                    Some('n') => false,
                    _ => return Err(other("Requires Yes or No.")),
                };
                self.stage = Stage::Count;
                Ok(Step::Continue)
            }
            _ => Err(other("Invalid input.")),
        }
    }
}

// ---------------- associativity: follow the path's own live geometry ----------------

fn changed(before: &Drawing, after: &Drawing, h: Handle) -> bool {
    match (before.entity(h), after.entity(h)) {
        (Some(x), Some(y)) => !Arc::ptr_eq(x, y) && x.kind != y.kind,
        (Some(_), None) => true,
        _ => false,
    }
}

/// A path array's parameters resampled from the path's current geometry, in the array's own
/// local frame (so the rest of the array's base point and rotation are untouched): `None` when
/// the path was erased or is no longer a curve, in which case the array should detach.
fn resample(d: &Drawing, pa: &PathArray, count: usize) -> Option<PathArray> {
    let c = chain_of(d, pa.path).ok()?;
    let (_, step) = path_plan(&c, Some(count.max(1)), None);
    let (_, positions) = path_positions(&c, count.max(1), step, pa.align)?;
    Some(PathArray { path: pa.path, align: pa.align, positions })
}

/// After a command: resample every associative path array whose path curve changed, and detach
/// (fall back to a plain block reference) one whose path was erased or stopped being a curve.
/// Mirrors `cmd::hatch::assoc::update`'s reactor scheme for hatch boundaries, but works on the
/// array *block* (there is normally exactly one reference to it, but a path array's parameters
/// live on the block, not on any one reference).
pub(crate) fn after_command(s: &mut Session, before: &Arc<Drawing>) {
    let Ok(d) = s.doc() else { return };
    let mut rebuilds: Vec<(String, ArrayParams)> = Vec::new();
    for (name, blk) in &d.blocks {
        let Some(ap) = blk.array.as_ref() else { continue };
        let ArrayKind::Path(pa) = &ap.kind else { continue };
        if !changed(before, d, pa.path) {
            continue;
        }
        let count = pa.positions.len().max(1);
        let mut np = ap.clone();
        match resample(d, pa, count) {
            // The path still exists and is a curve: follow its new geometry (unchanged if the
            // resample happens to land on the same positions, e.g. a colour-only edit).
            Some(new_pa) if new_pa.positions != pa.positions => np.kind = ArrayKind::Path(new_pa),
            Some(_) => continue,
            // The path was erased or stopped being a curve: nothing to resample from. The items
            // keep their last placement (same as a hatch losing its boundary keeps its shape);
            // only an edit through ARRAYEDIT or another ARRAYPATH can relink it.
            None => continue,
        }
        rebuilds.push((name.clone(), np));
    }
    if rebuilds.is_empty() {
        return;
    }
    let Ok(d) = s.doc_mut() else { return };
    for (name, np) in rebuilds {
        let Some(items) = np.item_entities(d) else { continue };
        let Some(blk) = d.blocks.get(&name).cloned() else { continue };
        let mut nb = (*blk).clone();
        nb.array = Some(np);
        let mut store = cadcraft_doc::EntityStore::new();
        for e in items {
            store.push(e);
        }
        nb.entities = store;
        d.blocks.insert(name, Arc::new(nb));
    }
}
