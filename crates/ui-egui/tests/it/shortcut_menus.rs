//! Right-click menus outside the drawing area (#512): the command line, drawing tabs, layout
//! tabs, and the Layers and Properties palettes.

use cadcraft_engine::Session;
use cadcraft_ui_egui::menus::Entry;
use cadcraft_ui_egui::{CadApp, Services, shortcut_menus as sm};
use serde_json::json;

/// (label, id, enabled) of the items, with submenu items prefixed by "Sub/".
fn flatten(groups: &[Vec<Entry>]) -> Vec<(String, String, bool)> {
    fn walk(prefix: &str, es: &[Entry], out: &mut Vec<(String, String, bool)>) {
        for e in es {
            match e {
                Entry::Item { label, id, enabled, .. } => out.push((format!("{prefix}{label}"), id.clone(), *enabled)),
                Entry::Sub { label, children } => walk(&format!("{prefix}{label}/"), children, out),
            }
        }
    }
    let mut out = Vec::new();
    for g in groups {
        walk("", g, &mut out);
    }
    out
}

/// The id of the item labelled `label`, and whether it is enabled.
fn find(groups: &[Vec<Entry>], label: &str) -> Option<(String, bool)> {
    flatten(groups).into_iter().find(|(l, _, _)| l == label).map(|(_, id, e)| (id, e))
}

fn choose(app: &mut CadApp, groups: &[Vec<Entry>], label: &str) {
    let (id, enabled) = find(groups, label).unwrap_or_else(|| panic!("{label} missing from {:?}", flatten(groups)));
    assert!(enabled, "{label} is disabled");
    sm::choose(app, &egui::Context::default(), &id);
}

fn app() -> CadApp {
    CadApp::new(Session::new(), Services::default())
}

fn layout_names(app: &CadApp) -> Vec<String> {
    app.session.doc().unwrap().layouts.iter().map(|l| l.name.clone()).collect()
}

#[test]
fn command_line_menu() {
    let mut app = app();
    app.cmdline("LINE 0,0 10,0");
    app.cmdline("");
    app.cmdline("CIRCLE 0,0 2");
    let g = sm::command_line_entries(&app);
    assert_eq!(find(&g, "Recent Commands/CIRCLE").map(|f| f.0).as_deref(), Some("circle"));
    assert!(find(&g, "Recent Commands/LINE").is_some());
    assert!(find(&g, "Dynamic Input").is_some() && find(&g, "Command History").is_some());
    assert!(find(&g, "Paste").is_some_and(|(_, e)| e), "Paste is always offered: the OS clipboard isn't known until requested");
    assert!(find(&g, "Copy History").is_some_and(|(_, e)| e));
    choose(&mut app, &g, "Lines of Command History/5");
    assert_eq!(app.ui.history_lines, 5);
    choose(&mut app, &g, "Recent Commands/LINE");
    assert_eq!(app.session.running.as_ref().map(|r| r.id.as_str()), Some("line"));
    app.session.cancel();
    choose(&mut app, &g, "Clear Command History");
    assert!(app.session.log.is_empty());
    assert!(find(&sm::command_line_entries(&app), "Copy History").is_some_and(|(_, e)| !e), "nothing to copy");
}

#[test]
fn drawing_tab_menu() {
    let mut app = app();
    app.run("new", json!({})).unwrap();
    app.run("new", json!({})).unwrap();
    assert_eq!(app.session.docs.len(), 3);
    let g = sm::drawing_tab_entries(&app, 1);
    for l in ["New Drawing...", "Open...", "Save", "Save As...", "Close", "Close All Other Drawings"] {
        assert!(find(&g, l).is_some_and(|(_, e)| e), "{l} missing or disabled in {:?}", flatten(&g));
    }
    assert!(find(&g, "Copy Full File Path").is_some_and(|(_, e)| !e), "an unsaved drawing has no path");
    let keep = app.session.docs[1].uid;
    choose(&mut app, &g, "Close All Other Drawings");
    assert_eq!(app.session.docs.iter().map(|d| d.uid).collect::<Vec<_>>(), [keep]);
    let g = sm::drawing_tab_entries(&app, 0);
    assert!(find(&g, "Close All Other Drawings").is_some_and(|(_, e)| !e), "no other drawing");
    choose(&mut app, &g, "Close");
    assert!(app.session.docs.is_empty());
}

#[test]
fn layout_tab_menu() {
    let mut app = app();
    let before = layout_names(&app);
    assert!(before.len() >= 2, "{before:?}");
    let model = sm::layout_tab_entries(&app, "Model");
    assert!(find(&model, "New Layout").is_some() && find(&model, "From Template...").is_some());
    assert!(find(&model, "Delete Layout").is_none() && find(&model, "Rename Layout").is_none(), "the model tab stays");
    assert!(find(&model, "Select All Layouts").is_none(), "Model has nothing to select");

    // Rename starts an in-place edit (the text field lives in chrome.rs's status bar; the menu
    // only arms it): it writes the rename-field state the status bar reads, not the command line.
    let first = before[0].clone();
    let g = sm::layout_tab_entries(&app, &first);
    let ctx = egui::Context::default();
    let (id, enabled) = find(&g, "Rename Layout").unwrap();
    assert!(enabled);
    sm::choose(&mut app, &ctx, &id);
    assert!(app.session.running.is_none(), "no command starts: the rename stays in the UI");
    let state = ctx.data_mut(|d| d.get_temp::<(String, String)>(sm::layout_rename_id()));
    assert_eq!(state, Some((first.clone(), first.clone())));

    let second = before[1].clone();
    let g = sm::layout_tab_entries(&app, &second);
    choose(&mut app, &g, "Delete Layout");
    assert!(!layout_names(&app).contains(&second));

    let n = layout_names(&app).len();
    choose(&mut app, &model, "New Layout");
    assert_eq!(layout_names(&app).len(), n + 1);
    assert!(matches!(app.session.state().unwrap().space, cadcraft_doc::Space::Paper(_)), "the new layout is current");

    // Select All Layouts selects every real layout (not Model), for Move or Copy to act on.
    let g = sm::layout_tab_entries(&app, &first);
    choose(&mut app, &g, "Select All Layouts");
    let mut selected = app.layout_selection.clone();
    selected.sort();
    let mut expect = layout_names(&app);
    expect.sort();
    assert_eq!(selected, expect);

    // Move or Copy opens the dialog, pre-loaded with the whole selection.
    assert!(find(&g, "Move or Copy...").is_some());
    choose(&mut app, &g, "Move or Copy...");
    assert_eq!(app.ui.dialog.as_deref(), Some("layoutmove"));
    let dlg = app.layout_move_dlg.clone().unwrap();
    let mut names = dlg.names.clone();
    names.sort();
    assert_eq!(names, expect, "the whole selection, not just the right-clicked tab");

    // Page Setup and Print still act on the right-clicked tab.
    let g = sm::layout_tab_entries(&app, &first);
    assert!(find(&g, "Page Setup Manager...").is_some() && find(&g, "Print...").is_some());
}

#[test]
fn layer_and_properties_palette_menus() {
    let mut app = app();
    app.run("layer.new", json!({ "name": "Walls" })).unwrap();
    let g = sm::layer_entries(&app, "Walls");
    choose(&mut app, &g, "Turn Off Layer");
    let walls = |app: &CadApp| app.session.doc().unwrap().layers.iter().find(|l| l.name == "Walls").cloned().unwrap();
    assert!(!walls(&app).on);
    let g = sm::layer_entries(&app, "Walls");
    assert!(find(&g, "Turn On Layer").is_some() && find(&g, "Freeze Layer").is_some() && find(&g, "Lock Layer").is_some());
    choose(&mut app, &g, "Set Current");
    assert_eq!(app.session.doc().unwrap().header.str("CLAYER", "0"), "Walls");
    assert!(sm::layer_entries(&app, "NoSuchLayer").is_empty());

    let g = sm::properties_entries(&app);
    for l in ["Quick Select...", "Select All", "Deselect All", "Hide Palette"] {
        assert!(find(&g, l).is_some(), "{l} missing from {:?}", flatten(&g));
    }
}

/// The External References palette's background menu (closes part of #U7): Attach DWG... always
/// offered, Reload All References only enabled once an xref is attached, and Hide Palette.
#[test]
fn xref_palette_background_menu() {
    let mut app = app();
    let g = sm::xref_entries(&app);
    assert!(find(&g, "Attach DWG...").is_some_and(|(_, e)| e), "attaching never needs an existing xref");
    assert!(find(&g, "Reload All References").is_some_and(|(_, e)| !e), "nothing to reload yet");
    assert!(find(&g, "Hide Palette").is_some_and(|(_, e)| e));

    cadcraft_engine::cmd::file::set_io(cadcraft_engine::cmd::file::IoHooks {
        read: |_, _| Ok(cadcraft_engine::doc::Drawing::new_metric()),
        write: |_, _| Err("no writer in this test".into()),
        plot: None,
    });
    let path = {
        let dir = std::env::temp_dir().join(format!("cadcraft-xref-entries-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("site.dxf");
        std::fs::write(&p, "site").unwrap();
        p.to_string_lossy().into_owned()
    };
    app.run("xattach", json!({ "path": path })).unwrap();
    app.run("-xref", json!({ "option": "unload", "names": "*" })).unwrap();
    assert_eq!(app.session.doc().unwrap().block("site").unwrap().xref_status, cadcraft_engine::doc::XrefStatus::Unloaded);
    let g = sm::xref_entries(&app);
    let (id, enabled) = find(&g, "Reload All References").unwrap();
    assert!(enabled, "an attached xref can be reloaded");
    sm::choose(&mut app, &egui::Context::default(), &id);
    assert_eq!(
        app.session.doc().unwrap().block("site").unwrap().xref_status,
        cadcraft_engine::doc::XrefStatus::Loaded,
        "the background menu's Reload All actually ran -XREF reload * and reloaded it"
    );

    // XR (null params, as typed) opens the palette, the same path a user's right-click takes.
    app.start("xref");
    assert!(app.ui.docking.layout.contains(&cadcraft_ui_egui::docking::Panel::ExternalRefs));
    let g = sm::xref_entries(&app);
    choose(&mut app, &g, "Hide Palette");
    assert!(!app.ui.docking.layout.contains(&cadcraft_ui_egui::docking::Panel::ExternalRefs), "Hide Palette actually closed the dock");
}

/// The Layers palette's background menu (closes part of #U7): Layer Properties Manager..., Show
/// All Layers, Thaw All Layers and Previous Layer always offered, Unisolate All Layers disabled
/// until LAYISO has something to restore, and Hide Palette. Choosing items runs the real commands.
#[test]
fn layer_palette_background_menu() {
    let mut app = app();
    app.run("layer.new", json!({ "name": "Walls" })).unwrap();
    let line = app.run("line", json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    app.run("select", json!({ "handles": [line["handles"][0].clone()] })).unwrap();

    let g = sm::layer_palette_entries(&app);
    for l in ["Layer Properties Manager...", "Show All Layers", "Thaw All Layers", "Previous Layer"] {
        assert!(find(&g, l).is_some_and(|(_, e)| e), "{l} missing or disabled in {:?}", flatten(&g));
    }
    assert!(find(&g, "Unisolate All Layers").is_some_and(|(_, e)| !e), "nothing isolated yet");
    assert!(find(&g, "Hide Palette").is_some_and(|(_, e)| e));

    app.run("layer.set", json!({ "name": "Walls", "on": false })).unwrap();
    choose(&mut app, &g, "Show All Layers");
    let walls_on = |app: &CadApp| app.session.doc().unwrap().layers.iter().find(|l| l.name == "Walls").unwrap().on;
    assert!(walls_on(&app), "the background menu's Show All Layers actually ran LAYON and turned Walls back on");

    app.run("layiso", json!({ "handles": [line["handles"][0].clone()] })).unwrap();
    let g = sm::layer_palette_entries(&app);
    let (id, enabled) = find(&g, "Unisolate All Layers").unwrap();
    assert!(enabled, "LAYISO left a snapshot to restore");
    sm::choose(&mut app, &egui::Context::default(), &id);
    assert!(walls_on(&app), "the background menu's Unisolate All Layers actually ran LAYUNISO and restored Walls");

    assert!(app.ui.docking.layout.contains(&cadcraft_ui_egui::docking::Panel::Layers), "the Layers palette is docked by default");
    let g = sm::layer_palette_entries(&app);
    choose(&mut app, &g, "Hide Palette");
    assert!(!app.ui.docking.layout.contains(&cadcraft_ui_egui::docking::Panel::Layers), "Hide Palette actually closed the dock");
}

#[test]
fn every_id_is_a_command() {
    let mut app = app();
    app.cmdline("LINE 0,0 10,0");
    app.cmdline("");
    let mut all = flatten(&sm::command_line_entries(&app));
    all.extend(flatten(&sm::drawing_tab_entries(&app, 0)));
    all.extend(flatten(&sm::layout_tab_entries(&app, "Model")));
    all.extend(flatten(&sm::layout_tab_entries(&app, "Layout1")));
    all.extend(flatten(&sm::layer_entries(&app, "0")));
    all.extend(flatten(&sm::properties_entries(&app)));
    all.extend(flatten(&sm::xref_entries(&app)));
    all.extend(flatten(&sm::layer_palette_entries(&app)));
    for (label, id, _) in &all {
        let command = id.strip_prefix("run:").and_then(|r| r.split_once(':')).map_or(id.as_str(), |(c, _)| c);
        let special = ["drawing:", "layout:", "cmdline:"].iter().any(|p| id.starts_with(p));
        assert!(
            special || cadcraft_engine::find_command(command).is_some() || cadcraft_ui_egui::menus::is_ui_command(command),
            "{label}: {id} isn't a command"
        );
    }
}
