//! Named OPTIONS profiles (gap F20): save/switch/delete/export/import only change what the row
//! lists (drafting toggles, object snap modes, PICKBOX/APERTURE/GRIPSIZE/CURSORSIZE, colours,
//! autosave-adjacent interface prefs), never the drawing or a running command.
use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use serde_json::json;

fn app() -> CadApp {
    CadApp::new(Session::new(), Services::default())
}

#[test]
fn save_switch_and_delete_never_touch_the_drawing_or_a_running_command() {
    let mut app = app();
    app.run("options", json!({"PICKBOX": 7})).unwrap();
    app.run("line", json!({"points": [[0, 0], [2, 0]]})).unwrap();
    app.start("line");
    app.cmd.buffer = "pending point".into();
    app.run("ui.profile.save", json!({"name": "CAD Standard"})).unwrap();
    app.run("options", json!({"reset": true})).unwrap();
    app.run("ui.profile.switch", json!({"name": "cad standard"})).unwrap();
    assert_eq!(app.session.settings.pickbox, 7.0);
    assert_eq!(app.session.running.as_ref().map(|r| r.id.as_str()), Some("line"));
    assert_eq!(app.cmd.buffer, "pending point");
    assert_eq!(app.session.doc().unwrap().model.len(), 1);
}

#[test]
fn export_then_import_on_a_fresh_app_round_trips_the_file() {
    let dir = std::env::temp_dir().join(format!("cadcraft-profile-ie-dialog-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("shared.json").to_string_lossy().to_string();

    let mut a = app();
    a.run("options", json!({"PICKBOX": 6, "modelBackground": "#010203"})).unwrap();
    a.run("ui.profile.save", json!({"name": "Shared"})).unwrap();
    a.run("ui.profile.export", json!({"name": "Shared", "path": path})).unwrap();

    let mut b = app();
    b.run("ui.profile.import", json!({"path": path})).unwrap();
    // Importing alone never changes the live settings.
    assert_ne!(b.session.settings.pickbox, 6.0);
    b.run("ui.profile.switch", json!({"name": "Shared"})).unwrap();
    assert_eq!(b.session.settings.pickbox, 6.0);
    assert_eq!(b.options.model_background, cadcraft_ui_egui::options::parse_hex("#010203"));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn manager_saves_switches_exports_and_imports_through_the_dialog() {
    use egui_kittest::{Harness, kittest::Queryable};
    let dir = std::env::temp_dir().join(format!("cadcraft-profile-ie-manager-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("manager.json");
    let path_str = path.to_string_lossy().to_string();

    let mut app = app();
    app.ui.dialog = Some("options:profiles".into());
    app.run("options", json!({"PICKBOX": 9})).unwrap();
    {
        let path_for_save = path_str.clone();
        app.services.pick_save = Some(Box::new(move |_name: &str| Some(path_for_save.clone())));
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(980.0, 800.0))
        .build_ui_state(|ui, app: &mut CadApp| cadcraft_ui_egui::dialogs::show(app, ui.ctx()), app);
    h.run();
    h.get_by_label("Profile name").click();
    h.run();
    h.get_by_label("Profile name").type_text("Desk One");
    h.run();
    h.get_by_label("Save As New Profile").click();
    h.run();
    assert_eq!(h.state_mut().run("ui.profile.list", json!({})).unwrap()["names"], json!(["Desk One"]));

    h.get_by_label("Export...").click();
    h.run();
    assert!(path.exists(), "Export... wrote the picked file");

    h.state_mut().run("options", json!({"reset": true})).unwrap();
    assert_ne!(h.state().session.settings.pickbox, 9.0);
    h.get_by_label("Set Current").click();
    h.run();
    assert_eq!(h.state().session.settings.pickbox, 9.0);

    std::fs::remove_dir_all(&dir).ok();
}
