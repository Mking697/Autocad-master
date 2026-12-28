//! Building blocks for interactive commands: object selection and simple point sequences.

use cadcraft_doc::Handle;
use serde_json::{Value, json};

use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

/// A "Select objects:" phase. Uses the pickfirst selection when there is one.
#[derive(Clone, Debug, Default)]
pub struct SelectPhase {
    pub picked: Vec<Handle>,
    pub done: bool,
    pub single: bool,
    pub removing: bool,
    /// What each selection so far changed, for Undo: (handles, whether they were removed).
    pub history: Vec<(Vec<Handle>, bool)>,
    /// CLass: only objects of this DXF entity type (case-insensitive, e.g. "LINE", "CIRCLE",
    /// "LWPOLYLINE") are kept from a pick, until a new CLass changes the filter or clears it
    /// (an empty name). CADCraft has no ARX/.NET class hierarchy, so the DXF entity type name
    /// is the class name AutoCAD's CLass option asks for.
    pub class_filter: Option<String>,
    /// Whether the prompt is currently asking for the CLass filter's object class name.
    pub(crate) asking_class: bool,
}

/// Most selection steps Undo remembers.
const MAX_SELECT_HISTORY: usize = 1000;

pub enum SelOutcome {
    /// Keep prompting.
    More,
    /// Selection finished with these objects.
    Done(Vec<Handle>),
    /// Selection finished empty: the command should end.
    Empty,
}

impl SelectPhase {
    /// Start with the pickfirst selection, if any (then the phase is already done).
    pub fn begin(s: &mut Session) -> Self {
        let pre = s.selection();
        if !pre.is_empty() && s.settings.pickfirst {
            s.remember_selection(&pre);
            SelectPhase { picked: pre, done: true, ..Default::default() }
        } else {
            SelectPhase::default()
        }
    }
    pub fn single() -> Self {
        SelectPhase { single: true, ..Default::default() }
    }
    pub fn prompt(&self) -> Prompt {
        if self.asking_class {
            return Prompt::new("Enter object class name", Accept::TEXT);
        }
        let msg = if self.removing {
            "Remove objects"
        } else if self.single {
            "Select object"
        } else {
            "Select objects"
        };
        Prompt::new(msg, Accept::SELECT).kw(&["CLass"])
    }
    /// The objects of `hs` that pass the CLass filter, in order (all of them with no filter).
    fn class_pass<'a>(&self, s: &'a Session, hs: &'a [Handle]) -> Result<Vec<Handle>> {
        let Some(class) = self.class_filter.as_deref() else { return Ok(hs.to_vec()) };
        let d = s.doc()?;
        Ok(hs.iter().copied().filter(|h| d.entity(*h).is_some_and(|e| e.kind.dxf_name().eq_ignore_ascii_case(class))).collect())
    }
    pub fn feed(&mut self, s: &mut Session, i: &Input) -> Result<SelOutcome> {
        if self.asking_class {
            self.asking_class = false;
            return match i {
                Input::Text(t) | Input::Keyword(t) => {
                    let name = t.trim();
                    if name.is_empty() {
                        self.class_filter = None;
                        s.echo("CLass filter cleared.".to_string());
                    } else {
                        s.echo(format!("Only {name} objects will be added to the selection set."));
                        self.class_filter = Some(name.to_string());
                    }
                    Ok(SelOutcome::More)
                }
                Input::Enter => {
                    self.class_filter = None;
                    s.echo("CLass filter cleared.".to_string());
                    Ok(SelOutcome::More)
                }
                Input::Cancel => Ok(SelOutcome::Empty),
                _ => {
                    s.echo("Enter an object class name.".to_string());
                    self.asking_class = true;
                    Ok(SelOutcome::More)
                }
            };
        }
        match i {
            Input::Pick(hs) => {
                let hs = &self.class_pass(s, hs)?;
                // Shift held swaps Add/Remove for this one pick only, the same way TRIM/EXTEND's
                // Shift-select swaps trim <-> extend (`s.shift_down`): holding Shift and picking
                // already-selected objects removes them, whatever the typed R/A mode is set to,
                // without changing that remembered mode (AutoCAD's ordinary Shift+click-to-
                // deselect, available at every "Select objects:" prompt, not just after typing R).
                let removing = self.removing ^ s.shift_down;
                let changed: Vec<Handle> = if removing {
                    let gone: Vec<Handle> = self.picked.iter().copied().filter(|h| hs.contains(h)).collect();
                    self.picked.retain(|h| !hs.contains(h));
                    gone
                } else {
                    let mut added = Vec::new();
                    for h in hs {
                        if !self.picked.contains(h) {
                            self.picked.push(*h);
                            added.push(*h);
                        }
                    }
                    added
                };
                if !changed.is_empty() {
                    if self.history.len() >= MAX_SELECT_HISTORY {
                        self.history.remove(0);
                    }
                    self.history.push((changed, removing));
                }
                let n = hs.len();
                if n > 0 {
                    s.echo(format!("{n} found, {} total", self.picked.len()));
                } else {
                    s.echo("0 found");
                }
                s.set_selection(self.picked.clone());
                if self.single && !self.picked.is_empty() {
                    return Ok(self.finish(s));
                }
                Ok(SelOutcome::More)
            }
            Input::Text(t) | Input::Keyword(t) => {
                match t.trim().to_ascii_lowercase().as_str() {
                    "r" | "remove" => self.removing = true,
                    "a" | "add" => self.removing = false,
                    // CLass: asks for an object class name (the DXF entity type); after that,
                    // picks that aren't that class are silently dropped from the pick, until a
                    // new CLass changes it or an empty name clears it.
                    "cl" | "class" => self.asking_class = true,
                    // Undo: take back the last selection that changed the set.
                    "u" | "undo" => {
                        match self.history.pop() {
                            Some((hs, true)) => self.picked.extend(hs),
                            Some((hs, false)) => self.picked.retain(|h| !hs.contains(h)),
                            None => s.echo("Nothing to undo."),
                        }
                        s.echo(format!("{} total", self.picked.len()));
                        s.set_selection(self.picked.clone());
                    }
                    _ => s.echo("*Invalid selection*"),
                }
                Ok(SelOutcome::More)
            }
            Input::Enter => Ok(self.finish(s)),
            _ => Ok(SelOutcome::More),
        }
    }
    fn finish(&mut self, s: &mut Session) -> SelOutcome {
        self.done = true;
        if self.picked.is_empty() {
            SelOutcome::Empty
        } else {
            s.remember_selection(&self.picked);
            SelOutcome::Done(self.picked.clone())
        }
    }
}

/// "Select objects:", then run a JSON command on them as `{handles}`. With a pickfirst selection it
/// runs at once, exactly like the JSON form does on the current selection. A repeating run acts on
/// every pick and asks for the next object, the way AutoCAD's LAYOFF does.
pub struct SelectRun {
    id: &'static str,
    name: &'static str,
    /// Single-object prompt (e.g. LAYFRZ's "Select an object on the layer to be frozen").
    single: Option<&'static str>,
    /// Stay active after each pick, until Enter or Esc (LAYOFF).
    repeat: bool,
    sel: SelectPhase,
}

impl SelectRun {
    pub fn new(id: &'static str, name: &'static str) -> Self {
        SelectRun { id, name, single: None, repeat: false, sel: SelectPhase::default() }
    }
    /// Pick one object, with a command-specific prompt.
    pub fn single(id: &'static str, name: &'static str, msg: &'static str) -> Self {
        SelectRun { single: Some(msg), ..SelectRun::new(id, name) }
    }
    /// Get an object, act on it and ask again, until Enter or Esc: AutoCAD's Layer Off (LAYOFF)
    /// turns off the layer of every object picked, one after another, in one command.
    pub fn repeat(id: &'static str, name: &'static str, msg: &'static str) -> Self {
        SelectRun { single: Some(msg), repeat: true, ..SelectRun::new(id, name) }
    }
    fn run(&self, s: &mut Session, hs: &[Handle]) -> Result<()> {
        let spec = super::find_command(self.id).ok_or_else(|| EngineError::UnknownCommand(self.id.into()))?;
        // Call the command body directly: the running command records the single undo step.
        let r = (spec.run)(s, &json!({ "handles": hs.iter().map(|h| h.hex()).collect::<Vec<_>>() }))?;
        if let Some(m) = r.get("message").and_then(Value::as_str) {
            s.echo(m.to_string());
        }
        Ok(())
    }
    /// One pick of a repeating run: act on it at once and keep the prompt up.
    fn pick(&self, s: &mut Session, hs: &[Handle]) -> Result<Step> {
        if hs.is_empty() {
            s.echo("0 found");
            return Ok(Step::Continue);
        }
        self.run(s, hs)?;
        // Objects picked at the prompt don't stay selected afterwards.
        s.set_selection(Vec::new());
        Ok(Step::Continue)
    }
}

impl Interactive for SelectRun {
    fn name(&self) -> &'static str {
        self.name
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done {
            let hs = self.sel.picked.clone();
            self.run(s, &hs)?;
            return Ok(Step::Done);
        }
        // A repeating run acts on every pick, so no single pick may finish it.
        self.sel.single = self.single.is_some() && !self.repeat;
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.single {
            // A repeating run keeps asking for the next object, whatever selection keywords were typed.
            Some(msg) if self.repeat || !self.sel.removing => Prompt::new(msg, Accept::SELECT),
            _ => self.sel.prompt(),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        // A repeating run acts on each pick and prompts again; Enter (or Esc) ends it.
        if self.repeat {
            return match i {
                Input::Pick(hs) => self.pick(s, &hs),
                Input::Enter => Ok(Step::Done),
                other => self.sel.feed(s, &other).map(|_| Step::Continue),
            };
        }
        match self.sel.feed(s, &i)? {
            SelOutcome::More => Ok(Step::Continue),
            SelOutcome::Empty => Ok(Step::Done),
            SelOutcome::Done(hs) => {
                // Objects picked at the prompt don't stay selected afterwards.
                self.run(s, &hs)?;
                s.set_selection(Vec::new());
                Ok(Step::Done)
            }
        }
    }
}

/// Parse a number from text input.
pub fn number(t: &str) -> Option<f64> {
    crate::units::parse_distance(t)
}

#[cfg(test)]
mod tests {
    use cadcraft_doc::{EntityKind, Handle};
    use cadcraft_geom::Vec2;
    use serde_json::json;

    use crate::{Input, Session};

    /// Menu/typed invocation of selection commands prompts "Select objects" when nothing is selected
    /// (#126), and acts on the picked objects in one undo step.
    #[test]
    fn selection_commands_prompt_without_pickfirst() {
        let mut s = Session::new();
        s.execute("layer.new", &json!({ "name": "A", "current": true })).unwrap();
        s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
        s.execute("layer.current", &json!({ "name": "0" })).unwrap();
        s.execute("line", &json!({ "points": [[0, 5], [10, 5]] })).unwrap();
        let hs: Vec<Handle> = s.doc().unwrap().model.iter().map(|e| e.handle).collect();
        let undo_before = s.state().unwrap().undo.len();

        s.start("cutclip").unwrap();
        assert!(s.prompt_text().contains("Select objects"), "{}", s.prompt_text());
        s.input(Input::Pick(vec![hs[1]])).unwrap();
        s.input(Input::Enter).unwrap();
        assert!(s.running.is_none());
        assert_eq!(s.doc().unwrap().model.len(), 1);
        assert_eq!(s.clipboard.len(), 1);
        assert_eq!(s.state().unwrap().undo.len(), undo_before + 1, "one undo step");

        // COPYBASE asks for the base point first, then for objects.
        s.start("copybase").unwrap();
        assert!(s.prompt_text().contains("Specify base point"), "{}", s.prompt_text());
        s.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
        assert!(s.prompt_text().contains("Select objects"), "{}", s.prompt_text());
        s.input(Input::Pick(vec![hs[0]])).unwrap();
        s.input(Input::Enter).unwrap();
        assert!(s.running.is_none());
        assert_eq!(s.clipboard_base, Vec2::new(3.0, 4.0));

        // LAYFRZ picks one object and freezes its layer.
        s.start("layfrz").unwrap();
        assert!(s.prompt_text().contains("layer to be frozen"), "{}", s.prompt_text());
        s.input(Input::Pick(vec![hs[0]])).unwrap();
        assert!(s.running.is_none());
        assert!(s.doc().unwrap().layer("A").is_some_and(|l| l.frozen));
    }

    /// CLass at "Select objects:" asks for an object class name, then rejects picks that aren't
    /// that DXF entity type from the pick (an empty name, or Enter, clears the filter again).
    #[test]
    fn class_keyword_filters_picks_by_entity_type() {
        let mut s = Session::new();
        s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
        s.execute("circle", &json!({ "center": [0, 0], "radius": 5 })).unwrap();
        let ents: Vec<(Handle, &'static str)> = s.doc().unwrap().model.iter().map(|e| (e.handle, e.kind.type_name())).collect();
        let line_h = ents.iter().find(|(_, k)| *k == "Line").unwrap().0;
        let circle_h = ents.iter().find(|(_, k)| *k == "Circle").unwrap().0;

        s.start("cutclip").unwrap();
        assert!(s.prompt_text().contains("Select objects"), "{}", s.prompt_text());
        assert!(s.prompt_text().contains("CLass"), "CLass is offered: {}", s.prompt_text());
        s.input(Input::Keyword("CLass".into())).unwrap();
        assert!(s.prompt_text().contains("class name"), "{}", s.prompt_text());
        s.input(Input::Text("LINE".into())).unwrap();
        assert!(s.prompt_text().contains("Select objects"), "back to picking: {}", s.prompt_text());
        s.input(Input::Pick(vec![line_h, circle_h])).unwrap();
        assert_eq!(s.selection(), vec![line_h], "only the LINE passes the class filter");
        s.input(Input::Enter).unwrap();
        assert!(s.running.is_none());
        let remaining: Vec<Handle> = s.doc().unwrap().model.iter().map(|e| e.handle).collect();
        assert_eq!(remaining, vec![circle_h], "the filtered-out circle stays; only the line was cut");
        assert_eq!(s.clipboard.len(), 1);
    }

    /// An empty class name (or Enter at the class-name prompt) clears the filter again.
    #[test]
    fn class_keyword_cleared_by_an_empty_name() {
        let mut s = Session::new();
        s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
        s.execute("circle", &json!({ "center": [0, 0], "radius": 5 })).unwrap();
        let hs: Vec<Handle> = s.doc().unwrap().model.iter().map(|e| e.handle).collect();

        s.start("cutclip").unwrap();
        s.input(Input::Keyword("CLass".into())).unwrap();
        s.input(Input::Text("CIRCLE".into())).unwrap();
        s.input(Input::Pick(hs.clone())).unwrap();
        assert_eq!(s.selection().len(), 1, "only the circle, once");
        // Clearing the filter with an empty name lets the rest through.
        s.input(Input::Keyword("CLass".into())).unwrap();
        s.input(Input::Enter).unwrap();
        s.input(Input::Pick(hs.clone())).unwrap();
        assert_eq!(s.selection().len(), 2, "both objects now pick");
        s.input(Input::Enter).unwrap();
        assert_eq!(s.clipboard.len(), 2);
    }

    /// Shift held while picking at "Select objects:" removes an already-selected object, the
    /// ordinary AutoCAD Shift+click-to-deselect gesture, available at any selection-based
    /// command (not just typing the R keyword first) and whatever selection method finds the
    /// object: a plain pick here, a Window/Crossing/Fence/WP/CP pick is the identical code path
    /// (`SelectPhase::feed`'s `Input::Pick`) once the mode resolves its points.
    #[test]
    fn shift_click_removes_an_already_selected_object_at_any_select_prompt() {
        let mut s = Session::new();
        s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
        s.execute("circle", &json!({ "center": [0, 0], "radius": 5 })).unwrap();
        let hs: Vec<Handle> = s.doc().unwrap().model.iter().map(|e| e.handle).collect();
        let (line_h, circle_h) = (hs[0], hs[1]);

        s.start("cutclip").unwrap();
        s.input(Input::Pick(vec![line_h, circle_h])).unwrap();
        assert_eq!(s.selection().len(), 2, "both picked");

        // Shift-click on the circle (already picked) removes it, without needing typed R first.
        s.shift_down = true;
        s.input(Input::Pick(vec![circle_h])).unwrap();
        assert_eq!(s.selection(), vec![line_h], "shift removed only the circle");

        // Shift-click on an object that isn't selected is a no-op (nothing to remove), matching
        // AutoCAD: Shift doesn't add.
        s.input(Input::Pick(vec![circle_h])).unwrap();
        assert_eq!(s.selection(), vec![line_h], "shift-click on an unselected object adds nothing");

        // Releasing Shift goes back to the ordinary Add behaviour.
        s.shift_down = false;
        s.input(Input::Pick(vec![circle_h])).unwrap();
        assert_eq!(s.selection().len(), 2, "plain click adds it back");

        s.input(Input::Enter).unwrap();
        assert!(s.running.is_none());
        assert_eq!(s.clipboard.len(), 2, "both objects were cut, the final selection");
    }

    /// Shift XORs with a typed R (Remove) mode rather than replacing it: holding Shift while
    /// already in Remove mode picks as Add instead, and releasing it returns to removing, the
    /// same convention TRIM/EXTEND's `extending ^ s.shift_down` already uses.
    #[test]
    fn shift_xors_with_the_typed_remove_keyword() {
        let mut s = Session::new();
        s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
        s.execute("circle", &json!({ "center": [0, 0], "radius": 5 })).unwrap();
        let hs: Vec<Handle> = s.doc().unwrap().model.iter().map(|e| e.handle).collect();
        let (line_h, circle_h) = (hs[0], hs[1]);

        s.start("cutclip").unwrap();
        s.input(Input::Pick(vec![line_h, circle_h])).unwrap();
        s.input(Input::Keyword("R".into())).unwrap();
        assert!(s.prompt_text().contains("Remove objects"), "{}", s.prompt_text());

        // Remove mode + Shift held: XORs back to Add, so a never-picked object is harmless, and
        // the typed mode itself is untouched (checked by releasing Shift below).
        s.shift_down = true;
        s.input(Input::Pick(vec![line_h])).unwrap();
        assert_eq!(s.selection().len(), 2, "Shift cancelled Remove mode for this pick: no-op add");

        // Shift released: back to the typed Remove mode, unaffected by the earlier Shift pick.
        s.shift_down = false;
        s.input(Input::Pick(vec![line_h])).unwrap();
        assert_eq!(s.selection(), vec![circle_h], "plain pick still removes, R mode was preserved");

        s.input(Input::Enter).unwrap();
        assert!(s.running.is_none());
        assert_eq!(s.clipboard.len(), 1, "only the circle was cut");
    }

    /// With a pickfirst selection the commands run at once; JSON calls never prompt.
    #[test]
    fn selection_commands_pickfirst_and_json_unchanged() {
        let mut s = Session::new();
        s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
        let h = s.doc().unwrap().model.iter().next().unwrap().handle;
        s.set_selection(vec![h]);
        s.start("copyclip").unwrap();
        assert!(s.running.is_none(), "pickfirst: no prompt");
        assert_eq!(s.clipboard.len(), 1);

        s.set_selection(Vec::new());
        for id in ["cutclip", "copyclip", "zoom.object", "draworder.front", "laycur", "layoff"] {
            let _ = s.execute(id, &json!({}));
            assert!(s.running.is_none(), "{id}: JSON form must not prompt");
        }
        assert_eq!(s.doc().unwrap().model.len(), 1);
        assert!(s.doc().unwrap().layer("0").is_some_and(|l| l.on));
    }

    /// The cursor shows the pick box exactly where a click picks objects (#34): "Select objects",
    /// single-object prompts, and the idle crosshair when PICKFIRST is on.
    #[test]
    fn pick_box_at_object_selection_prompts() {
        let mut s = Session::new();
        s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap();
        assert!(s.picking_objects(), "idle with PICKFIRST on");
        s.settings.pickfirst = false;
        assert!(!s.picking_objects(), "idle with PICKFIRST off");
        s.settings.pickfirst = true;
        for (cmd, picks) in [("erase", true), ("fillet", true), ("offset", false), ("line", false), ("hatch", false)] {
            s.cmdline(cmd).unwrap();
            assert_eq!(s.picking_objects(), picks, "{cmd}: {}", s.prompt_text());
            s.cancel();
        }
        // OFFSET's object pick, FILLET's radius, HATCH's select mode.
        s.cmdline("offset 2").unwrap();
        assert!(s.picking_objects(), "{}", s.prompt_text());
        s.cancel();
        s.cmdline("fillet r").unwrap();
        assert!(!s.picking_objects(), "{}", s.prompt_text());
        s.cancel();
        s.cmdline("hatch s").unwrap();
        assert!(s.picking_objects(), "{}", s.prompt_text());
        s.cancel();
    }

    /// Commands offer the option and values used last time as the `<default>`, and Enter takes it
    /// (#34). JSON calls keep their documented defaults.
    #[test]
    fn prompts_remember_last_options() {
        let mut s = Session::new();
        s.execute("rectang", &json!({"p1": [0, 0], "p2": [10, 10]})).unwrap();
        let rect = s.doc().unwrap().model.iter().next().unwrap().handle;

        // HATCH: the "Select objects" mode sticks; `P` there is still Previous, not "picK".
        s.cmdline("hatch s").unwrap();
        assert!(s.prompt_text().contains("Select objects or [picK internal point"), "{}", s.prompt_text());
        s.input(Input::Pick(vec![rect])).unwrap();
        s.cmdline("").unwrap();
        assert!(s.running.is_none(), "Enter creates the hatch");
        let kinds: Vec<&str> = s.doc().unwrap().model.iter().map(|e| e.kind.type_name()).collect();
        assert_eq!(kinds, vec!["Hatch", "Polyline"]);
        s.cmdline("hatch").unwrap();
        assert!(s.prompt_text().contains("HATCH Select objects"), "{}", s.prompt_text());
        s.cmdline("p").unwrap();
        assert!(s.prompt_text().contains("HATCH Select objects"), "{}", s.prompt_text());
        // Pattern scale: the current value is the default, Enter keeps it.
        s.cmdline("c").unwrap();
        assert!(s.prompt_text().ends_with("<1.0000>:"), "{}", s.prompt_text());
        s.cmdline("2").unwrap();
        s.cmdline("c").unwrap();
        assert!(s.prompt_text().ends_with("<2.0000>:"), "{}", s.prompt_text());
        s.cmdline("").unwrap();
        s.cmdline("k").unwrap();
        s.cancel();
        s.cmdline("hatch").unwrap();
        assert!(s.prompt_text().contains("HATCH Pick internal point"), "{}", s.prompt_text());
        s.cancel();

        // POLYGON: sides and Inscribed/Circumscribed.
        s.cmdline("polygon 5 30,0 c 2").unwrap();
        s.cmdline("polygon").unwrap();
        assert!(s.prompt_text().ends_with("<5>:"), "{}", s.prompt_text());
        s.cmdline("").unwrap();
        s.cmdline("40,0").unwrap();
        assert!(s.prompt_text().ends_with("<C>:"), "{}", s.prompt_text());
        s.cancel();

        // FILLET radius and CHAMFER distances (the second defaults to the first).
        s.cmdline("fillet r 2").unwrap();
        s.cmdline("r").unwrap();
        assert!(s.prompt_text().ends_with("<2.0000>:"), "{}", s.prompt_text());
        s.cancel();
        s.cmdline("chamfer d 1.5").unwrap();
        assert!(s.prompt_text().contains("second chamfer distance <1.5000>:"), "{}", s.prompt_text());
        s.cmdline("").unwrap();
        assert_eq!(s.doc().unwrap().header.f64("CHAMFERB", 0.0), 1.5);
        s.cancel();

        // ROTATE angle and SCALE factor.
        s.set_selection(vec![rect]);
        s.cmdline("rotate 0,0 90").unwrap();
        s.set_selection(vec![rect]);
        s.cmdline("rotate 0,0").unwrap();
        assert!(s.prompt_text().ends_with("<90>:"), "{}", s.prompt_text());
        s.cmdline("").unwrap();
        assert!(s.running.is_none());
        s.set_selection(vec![rect]);
        s.cmdline("scale 0,0 2").unwrap();
        s.set_selection(vec![rect]);
        s.cmdline("scale 0,0").unwrap();
        assert!(s.prompt_text().ends_with("<2.0000>:"), "{}", s.prompt_text());
        s.cancel();

        // JSON calls are not affected by what was remembered.
        let r = s.execute("polygon", &json!({"center": [60, 0], "radius": 1, "sides": 4})).unwrap();
        let h = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
        match &s.doc().unwrap().entity(h).unwrap().kind {
            EntityKind::LwPolyline(p) => assert!((p.vertices[0].p.dist(Vec2::new(60.0, 0.0)) - 1.0).abs() < 1e-9, "inscribed"),
            other => panic!("{other:?}"),
        }
    }
}
