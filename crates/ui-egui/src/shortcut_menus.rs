//! Right-click menus outside the drawing area, after AutoCAD's shortcut menus: the command line,
//! the drawing (file) tabs, the layout tabs, and the Layers and Properties palettes. (The
//! drawing area's menus are [`crate::context_menu`].)
//!
//! Every item goes through a command: an item id is a command id, started like a menu item, or
//! one of the forms [`choose`] reads: `run:<command>:<JSON params>`, `layout:<op>:<name>`,
//! `drawing:<op>:<index>` and `cmdline:<op>`. Items for commands that aren't registered are
//! left out.

use cadcraft_engine::{Input, find_command};
use serde_json::{Value, json};

use crate::CadApp;
use crate::menus::{Entry, activate};

/// How many recent commands the command line menu lists.
const RECENT: usize = 8;
/// The command line history heights offered (lines).
const LINES: &[usize] = &[0, 1, 3, 5, 8, 12];

fn item(app: &CadApp, id: &str, label: Option<&str>) -> Option<Entry> {
    let spec = find_command(id).map(|s| (s.label, s.shortcut, (s.enabled)(&app.session).is_ok()));
    let ui = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == id).map(|c| (c.1, c.3, true));
    let (default, shortcut, enabled) = spec.or(ui)?;
    Some(Entry::Item { label: label.unwrap_or(default).to_string(), id: id.to_string(), shortcut: shortcut.map(str::to_string), enabled })
}

/// An item that is not a command of its own (it runs one with parameters, or acts on a tab).
fn action(label: &str, id: String, enabled: bool) -> Entry {
    Entry::Item { label: label.into(), id, shortcut: None, enabled }
}

/// An item running `command` with `params`, when the command exists.
fn run(label: &str, command: &str, params: Value) -> Option<Entry> {
    let known = find_command(command).is_some() || crate::menus::is_ui_command(command);
    known.then(|| action(label, format!("run:{command}:{params}"), true))
}

fn push(groups: &mut Vec<Vec<Entry>>, group: Vec<Entry>) {
    if !group.is_empty() {
        groups.push(group);
    }
}

/// Where the layout tab being renamed in place is kept: (old name, text typed so far). Set by
/// the layout tab menu's Rename item ([`layout_action`]); read by `chrome::status_bar`, which
/// draws the editable field on the tab itself and clears it on commit.
pub fn layout_rename_id() -> egui::Id {
    egui::Id::unique("cc_layout_tab_rename")
}

/// The command line's menu: Recent Commands, Dynamic Input, the history window and its height,
/// Copy History and Clear.
pub fn command_line_entries(app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    let recent: Vec<Entry> = app
        .session
        .recent_commands(RECENT)
        .iter()
        .filter_map(|id| find_command(id))
        .map(|c| Entry::Item { label: c.id.to_ascii_uppercase(), id: c.id.to_string(), shortcut: None, enabled: (c.enabled)(&app.session).is_ok() })
        .collect();
    if !recent.is_empty() {
        groups.push(vec![Entry::Sub { label: "Recent Commands".into(), children: recent }]);
    }
    push(&mut groups, ["dynmode", "ui.toggle.history"].iter().filter_map(|id| item(app, id, None)).collect());
    let lines: Vec<Entry> = LINES.iter().filter_map(|n| run(&n.to_string(), "ui.cmdline.lines", json!({ "lines": n }))).collect();
    if !lines.is_empty() {
        groups.push(vec![Entry::Sub { label: "Lines of Command History".into(), children: lines }]);
    }
    groups.push(vec![action("Paste", "cmdline:paste".into(), true)]);
    let mut edit = vec![action("Copy History", "cmdline:copy".into(), !app.session.log.is_empty())];
    edit.extend(item(app, "ui.cmdline.clear", None));
    groups.push(edit);
    groups
}

/// A drawing tab's menu (`index` into the open drawings): New, Open, Save, Save As, Save All,
/// Close, Close All Other Drawings and Copy Full File Path. Save and Save As act on that drawing.
pub fn drawing_tab_entries(app: &CadApp, index: usize) -> Vec<Vec<Entry>> {
    let path = app.session.docs.get(index).and_then(|d| d.path.clone());
    let others = app.session.docs.len() > 1;
    let mut groups = Vec::new();
    push(&mut groups, ["new", "ui.open"].iter().filter_map(|id| item(app, id, None)).collect());
    let save: Vec<Entry> = [("qsave", "Save"), ("ui.saveas", "Save As...")]
        .iter()
        .filter_map(|(id, label)| item(app, id, Some(label)).map(|_| action(label, format!("drawing:{id}:{index}"), true)))
        .chain(item(app, "saveall", None))
        .collect();
    push(&mut groups, save);
    let close = vec![
        action("Close", format!("drawing:close:{index}"), true),
        action("Close All Other Drawings", format!("drawing:closeothers:{index}"), others),
    ];
    push(&mut groups, close);
    groups.push(vec![action("Copy Full File Path", format!("drawing:copypath:{index}"), path.is_some())]);
    groups
}

/// A layout tab's menu (`name` is the layout, "Model" the model tab): New Layout, From Template,
/// Delete, Rename (in place) and Move or Copy... (layouts only), Select All Layouts, Page Setup
/// Manager and Print. Delete goes through LAYOUT's prompts (it asks for confirmation on the
/// command line); Rename starts an editable text field on the tab itself and Move or Copy opens
/// [`crate::layout_move_dialog`].
pub fn layout_tab_entries(app: &CadApp, name: &str) -> Vec<Vec<Entry>> {
    let model = name == "Model";
    let layout = |op: &str, label: &str| action(label, format!("layout:{op}:{name}"), true);
    let mut groups = Vec::new();
    let mut new: Vec<Entry> = item(app, "layout.new", None).map(|_| layout("new", "New Layout")).into_iter().collect();
    if find_command("layout").is_some() {
        new.push(layout("template", "From Template..."));
        if !model {
            new.push(layout("delete", "Delete Layout"));
            if find_command("layout.rename").is_some() {
                new.push(layout("renameinline", "Rename Layout"));
            }
            if find_command("layout.move").is_some() {
                new.push(layout("movecopy", "Move or Copy..."));
            }
        }
    }
    push(&mut groups, new);
    if !model && find_command("layout.list").is_some() {
        push(&mut groups, vec![action("Select All Layouts", format!("layout:selectall:{name}"), true)]);
    }
    let out: Vec<Entry> = [("pagesetup", "Page Setup Manager..."), ("plot", "Print...")]
        .iter()
        .filter(|(id, _)| find_command(id).is_some())
        .map(|(id, label)| layout(id, label))
        .collect();
    push(&mut groups, out);
    groups
}

/// A layer's menu in the Layers palette: Set Current, On/Off, Freeze/Thaw, Lock/Unlock, Delete and
/// the Layer Properties Manager.
pub fn layer_entries(app: &CadApp, name: &str) -> Vec<Vec<Entry>> {
    let Ok(d) = app.session.doc() else { return Vec::new() };
    let Some(l) = d.layers.iter().find(|l| l.name.eq_ignore_ascii_case(name)) else { return Vec::new() };
    let set = |label: &str, key: &str, value: bool| run(label, "layer.set", json!({ "name": name, key: value }));
    let mut groups = Vec::new();
    push(&mut groups, run("Set Current", "layer.current", json!({ "name": name })).into_iter().collect());
    push(
        &mut groups,
        [
            if l.on { set("Turn Off Layer", "on", false) } else { set("Turn On Layer", "on", true) },
            if l.frozen { set("Thaw Layer", "frozen", false) } else { set("Freeze Layer", "frozen", true) },
            if l.locked { set("Unlock Layer", "locked", false) } else { set("Lock Layer", "locked", true) },
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    push(&mut groups, run("Delete Layer", "layer.delete", json!({ "name": name })).into_iter().collect());
    push(&mut groups, item(app, "ui.dialog.layers", None).into_iter().collect());
    groups
}

/// The Layers palette's background menu: the Layer Properties Manager (its own New Layer tool,
/// filters and layer states, none of which need a layer already selected), Show All Layers
/// (LAYON + LAYTHW, undoing a stray Off/Freeze) and Previous Layer, Unisolate All Layers (enabled
/// only once LAYISO left something to restore), and hiding the palette. Closes part of #U7: the
/// palette's rows already had their own menu ([`layer_entries`], reached through
/// [`crate::palettes::layers_section`]'s own `context_menu`); the empty area below them, or a
/// drawing with nothing but layer 0, had none.
pub fn layer_palette_entries(app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    push(&mut groups, item(app, "ui.dialog.layers", Some("Layer Properties Manager...")).into_iter().collect());
    push(
        &mut groups,
        [item(app, "layon", Some("Show All Layers")), item(app, "laythw", Some("Thaw All Layers")), item(app, "layerp", None)]
            .into_iter()
            .flatten()
            .collect(),
    );
    let isolated = app.session.doc().is_ok_and(|d| !d.header.str("CADCRAFT_LAYISO", "").is_empty());
    let uniso = item(app, "layuniso", Some("Unisolate All Layers"))
        .map(|e| if let Entry::Item { label, id, shortcut, .. } = e { Entry::Item { label, id, shortcut, enabled: isolated } } else { e });
    push(&mut groups, uniso.into_iter().collect());
    push(&mut groups, run("Hide Palette", "ui.dock", json!({ "operation": "close", "panel": "layers" })).into_iter().collect());
    groups
}

/// The Tool Sets palette's background menu: Tool Sets (the Window menu's own show/hide toggle,
/// `ui.toggle.toolsets`/Cmd+3, run here through the same `ui.dock` close that every other
/// palette's background menu uses so the dock state stays consistent). There is no block
/// customization UI (CUI-equivalent) yet to offer honestly, and the group/tab buttons are
/// already reachable on the strip itself, so Hide Palette is the only item. Closes part of #U7:
/// the palette previously had no background menu of its own at all.
pub fn toolsets_entries(_app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    push(&mut groups, run("Hide Palette", "ui.dock", json!({ "operation": "close", "panel": "toolSets" })).into_iter().collect());
    groups
}

/// The QuickCalc palette's background menu: Clear (the same as its own Clear button — resets
/// the expression and any error), Clear History (the same as the History section's own small
/// button, enabled only once there is history to clear) and hiding the palette. Closes part of
/// #U7: the palette previously had no background menu of its own at all.
pub fn quickcalc_entries(app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    push(&mut groups, vec![action("Clear", "quickcalc:clear".into(), true)]);
    push(&mut groups, vec![action("Clear History", "quickcalc:clearhistory".into(), !app.quickcalc.history.is_empty())]);
    push(&mut groups, run("Hide Palette", "ui.dock", json!({ "operation": "close", "panel": "quickCalc" })).into_iter().collect());
    groups
}

/// The Block Authoring palette's background menu: Place Parameter (a submenu of the same
/// BPARAMETER* commands its own Parameters tab's buttons start —
/// [`crate::authoring_palette::PARAMETERS`] — each enabled only by its own command's `enabled`
/// closure, i.e. only while BEDIT is open, same as the buttons), Action Tool (BACTIONTOOL, same
/// rule as the Actions tab's own button) and hiding the palette. Closes part of #U7: the palette
/// previously had no background menu of its own at all.
pub fn authoring_entries(app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    let params: Vec<Entry> = crate::authoring_palette::PARAMETERS.iter().filter_map(|(_, id, label)| item(app, id, Some(label))).collect();
    if !params.is_empty() {
        groups.push(vec![Entry::Sub { label: "Place Parameter".into(), children: params }]);
    }
    push(&mut groups, item(app, "bactiontool", Some("Action Tool")).into_iter().collect());
    push(&mut groups, run("Hide Palette", "ui.dock", json!({ "operation": "close", "panel": "blockAuthoring" })).into_iter().collect());
    groups
}

/// The Properties palette's menu: Quick Select, Select All, Deselect All, and hiding the palette.
pub fn properties_entries(app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    push(&mut groups, ["qselect", "selectall", "ai_deselect"].iter().filter_map(|id| item(app, id, None)).collect());
    push(&mut groups, run("Hide Palette", "ui.dock", json!({ "operation": "close", "panel": "properties" })).into_iter().collect());
    groups
}

/// The External References palette's background menu: Attach DWG... (the same XATTACH the
/// palette's own toolbar button starts), Reload All References (enabled only with xrefs to
/// reload, same as the toolbar's "Reload All" button; `-xref`'s `reload` option with `names: "*"`),
/// and hiding the palette. Closes part of #U7: the palette previously had no background menu of
/// its own (only its rows did, via [`crate::xrefs::section`]'s own buttons).
pub fn xref_entries(app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    push(&mut groups, item(app, "xattach", Some("Attach DWG...")).into_iter().collect());
    let has_xrefs = app.session.doc().is_ok_and(|d| d.blocks.values().any(|b| b.xref_path.is_some() && !b.name.contains('|')));
    let reload = run("Reload All References", "-xref", json!({ "option": "reload", "names": "*" }))
        .map(|e| if let Entry::Item { label, id, shortcut, .. } = e { Entry::Item { label, id, shortcut, enabled: has_xrefs } } else { e });
    push(&mut groups, reload.into_iter().collect());
    push(&mut groups, run("Hide Palette", "ui.dock", json!({ "operation": "close", "panel": "externalReferences" })).into_iter().collect());
    groups
}

/// Run a chosen item. `ctx` is for the items that copy text to the system clipboard.
pub fn choose(app: &mut CadApp, ctx: &egui::Context, id: &str) {
    if let Some(rest) = id.strip_prefix("run:") {
        let Some((command, params)) = rest.split_once(':') else { return };
        let params = serde_json::from_str(params).unwrap_or(Value::Null);
        if let Err(e) = app.run(command, params) {
            app.session.echo(e);
        }
    } else if id == "quickcalc:clear" {
        app.quickcalc.clear();
    } else if id == "quickcalc:clearhistory" {
        app.quickcalc.clear_history();
    } else if id == "cmdline:copy" {
        ctx.copy_text(app.session.log.join("\n"));
    } else if id == "cmdline:paste" {
        app.cmd.pending_paste = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    } else if let Some(rest) = id.strip_prefix("drawing:") {
        let Some((op, index)) = rest.split_once(':') else { return };
        let Ok(index) = index.parse::<usize>() else { return };
        drawing_action(app, ctx, op, index);
    } else if let Some(rest) = id.strip_prefix("layout:") {
        let Some((op, name)) = rest.split_once(':') else { return };
        layout_action(app, ctx, op, name);
    } else {
        activate(app, id);
    }
}

fn drawing_action(app: &mut CadApp, ctx: &egui::Context, op: &str, index: usize) {
    match op {
        "close" => app.request_close(Some(index)),
        "closeothers" => app.request_close_others(index),
        "copypath" => {
            if let Some(p) = app.session.docs.get(index).and_then(|d| d.path.clone()) {
                ctx.copy_text(p);
            }
        }
        // Save, Save As: on that drawing.
        command => {
            if index != app.session.active {
                let _ = app.run("document.switch", json!({ "index": index }));
            }
            app.ui.start_tab = false;
            activate(app, command);
        }
    }
}

/// Give the running command a keyword, then type `text` (a name; the prompt takes it whole).
fn keyword_then(app: &mut CadApp, keyword: &str, text: Option<&str>) {
    if let Err(e) = app.session.input(Input::Keyword(keyword.into())) {
        app.session.echo(e.to_string());
        return;
    }
    if let Some(t) = text {
        app.cmdline(t);
    }
}

fn layout_action(app: &mut CadApp, ctx: &egui::Context, op: &str, name: &str) {
    match op {
        "new" => {
            if let Ok(v) = app.run("layout.new", json!({}))
                && let Some(n) = v.get("name").and_then(Value::as_str)
            {
                let _ = app.run("layout.set", json!({ "name": n }));
            }
        }
        "pagesetup" | "plot" => {
            let _ = app.run("layout.set", json!({ "name": name }));
            activate(app, op);
        }
        // LAYOUT's options, as typed: Template asks for the file, Delete confirms on the command line.
        "template" | "delete" => {
            activate(app, "layout");
            if app.session.running.as_ref().is_some_and(|r| r.id == "layout") {
                let keyword = if op == "template" { "Template" } else { "Delete" };
                keyword_then(app, keyword, (op != "template").then_some(name));
            }
        }
        // Starts an editable text field on the tab itself (chrome.rs's status bar reads this).
        "renameinline" => {
            ctx.data_mut(|d| d.insert_temp(layout_rename_id(), (name.to_string(), name.to_string())));
        }
        "movecopy" => crate::layout_move_dialog::open(app, name),
        "selectall" => {
            app.layout_selection = app.session.doc().map(|d| d.layouts.iter().map(|l| l.name.clone()).collect()).unwrap_or_default();
        }
        _ => {}
    }
}

/// Show `groups` as the context menu of `resp` and run the chosen item.
pub fn attach(app: &mut CadApp, resp: &egui::Response, groups: impl FnOnce(&CadApp) -> Vec<Vec<Entry>>) {
    let mut clicked = None;
    resp.context_menu(|ui| crate::context_menu::groups_ui(ui, &groups(app), &mut clicked));
    if let Some(id) = clicked {
        choose(app, &resp.ctx, &id);
    }
}

/// A palette's content with a right-click menu on its background (rows with menus of their own
/// keep theirs). The scope fills the whole available area (not just its content's bounding box)
/// so the menu opens anywhere in the empty space below or around the content, not only on the
/// content itself.
pub fn palette(app: &mut CadApp, ui: &mut egui::Ui, content: fn(&mut CadApp, &mut egui::Ui), groups: fn(&CadApp) -> Vec<Vec<Entry>>) {
    let rect = ui.available_rect_before_wrap();
    let r = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).sense(egui::Sense::click()), |ui| {
        content(app, ui);
        let _ = ui.allocate_space(ui.available_size());
    });
    attach(app, &r.response, groups);
}
