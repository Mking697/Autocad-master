//! Named OPTIONS profiles (F20): the current drafting/interface settings, saved under a name,
//! switched between, and — the part this module adds — exported to a portable JSON file and
//! imported back, on this or another machine.
//!
//! A profile bundles exactly what [`crate::options::CadApp::profile_json`] already keeps across
//! restarts: the engine's profile variables ([`cadcraft_engine::cmd::options::PROFILE_VARS`]) and
//! the interface's own drafting-adjacent preferences (system cursor, model/paper background,
//! selection colour, snap marker size, time-sensitive right-click, interface scale). Saving a
//! profile snapshots the *live* settings under a name; Set Current/Switch copies a saved
//! snapshot's values back onto the live settings. Export/Import move one named snapshot to and
//! from a file; neither one ever touches the live settings or which name is current — only an
//! explicit Switch does that.
//!
//! Everything here is reached through commands (`ui.profile.*`, routed in [`crate::menus`]), per
//! `AGENTS.md`'s "everything is a command": the Options dialog's Profiles tab only picks a file
//! (through [`crate::Services::pick_open`]/[`crate::Services::pick_save`], the same mechanism
//! `EXPORT`/`IMPORT`/`PUBLISH` already use) and calls them; it holds no file or validation logic
//! of its own.

use std::io::{self, Write};

use cadcraft_engine::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::CadApp;

const VERSION: u32 = 1;
const MAX_ENTRIES: usize = 16;
const MAX_NAME_CHARS: usize = 64;
const MAX_STRING_BYTES: usize = 256;
/// A profile is a few dozen scalars; this is generous headroom, matching
/// [`crate::options::MAX_PROFILE_BYTES`] in spirit (and [`crate::workspaces::MAX_PREFS_BYTES`]'s
/// defense-in-depth style) without letting a hostile file allocate without bound.
const MAX_SNAPSHOT_BYTES: usize = 64 * 1024;
const MAX_PREFS_BYTES: usize = 256 * 1024;
/// The largest exported/imported profile file this reads ([`cadcraft_engine::capped_read`]
/// refuses anything larger before it is ever fully buffered).
const MAX_FILE_BYTES: usize = 128 * 1024;

/// A registry owns snapshots, not an alternate copy of the app's live settings.
#[derive(Clone, Default)]
pub struct Registry {
    entries: Vec<Entry>,
    current: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    settings: Snapshot,
}

/// Everything a profile holds, as portable JSON. `sysvars` carries the engine's profile
/// variables (`cadcraft_engine::cmd::options::profile`'s own shape); the rest mirrors
/// [`crate::options::UiOptions`]'s drafting-adjacent fields.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    sysvars: Value,
    system_cursor: bool,
    model_background: Option<String>,
    paper_background: Option<String>,
    selection_color: Option<String>,
    snap_marker_size: f32,
    time_sensitive_right_click: bool,
    interface_scale: f32,
}

/// An exported profile file: one named snapshot plus a format version.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportFile {
    version: u32,
    name: String,
    settings: Snapshot,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Preferences {
    version: u32,
    entries: Vec<Entry>,
    current: Option<String>,
}

impl Snapshot {
    fn capture(app: &CadApp) -> Self {
        Snapshot {
            sysvars: cadcraft_engine::cmd::options::profile(&app.session),
            system_cursor: app.ui.system_cursor,
            model_background: app.options.model_background.map(crate::options::hex),
            paper_background: app.options.paper_background.map(crate::options::hex),
            selection_color: app.options.selection_color.map(crate::options::hex),
            snap_marker_size: app.options.snap_marker_size,
            time_sensitive_right_click: app.options.time_sensitive_right_click,
            interface_scale: app.options.interface_scale,
        }
    }

    /// Checked before anything in it is trusted: a saved or imported snapshot is untrusted input
    /// (hand-edited, truncated, from a future version) and must never panic or leave a partial
    /// change. All engine profile variables are checked together through the same all-or-nothing
    /// [`cadcraft_engine::cmd::options::apply`] a live OPTIONS call uses, against a scratch
    /// session so a bad value never touches the caller's own settings.
    fn validate(&self) -> Result<(), String> {
        check_size(self, MAX_SNAPSHOT_BYTES)?;
        let mut probe = Session::new();
        cadcraft_engine::cmd::options::apply(&mut probe, &self.sysvars).map_err(|e| e.to_string())?;
        for hex in [&self.model_background, &self.paper_background, &self.selection_color].into_iter().flatten() {
            crate::options::parse_hex(hex).ok_or("Profile colour must be \"#rrggbb\"")?;
        }
        if !self.snap_marker_size.is_finite() || !crate::options::SNAP_MARKER_SIZES.contains(&self.snap_marker_size) {
            return Err("Profile snapMarkerSize is out of range".into());
        }
        if !self.interface_scale.is_finite() || !crate::options::INTERFACE_SCALES.contains(&self.interface_scale) {
            return Err("Profile interfaceScale is out of range".into());
        }
        Ok(())
    }

    /// Copy this snapshot's values onto `app`'s live settings. Validated first so a bad snapshot
    /// (which [`Self::validate`] alone already guarantees cannot reach here from
    /// [`Registry::restore`] or [`import`]) never changes anything.
    fn apply(&self, app: &mut CadApp) -> Result<(), String> {
        self.validate()?;
        cadcraft_engine::cmd::options::apply(&mut app.session, &self.sysvars).map_err(|e| e.to_string())?;
        app.ui.system_cursor = self.system_cursor;
        app.options.model_background = self.model_background.as_deref().and_then(crate::options::parse_hex);
        app.options.paper_background = self.paper_background.as_deref().and_then(crate::options::parse_hex);
        app.options.selection_color = self.selection_color.as_deref().and_then(crate::options::parse_hex);
        app.options.snap_marker_size = self.snap_marker_size;
        app.options.time_sensitive_right_click = self.time_sensitive_right_click;
        app.options.interface_scale = self.interface_scale;
        Ok(())
    }
}

impl Registry {
    fn listing(&self) -> Value {
        json!({"names": self.entries.iter().map(|e| &e.name).collect::<Vec<_>>(), "current": self.current})
    }

    fn index(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name.eq_ignore_ascii_case(name))
    }

    fn payload(&self) -> Result<Value, String> {
        let payload = Preferences { version: VERSION, entries: self.entries.clone(), current: self.current.clone() };
        check_size(&payload, MAX_PREFS_BYTES)?;
        serde_json::to_value(payload).map_err(|e| e.to_string())
    }

    /// `None` when there is nothing to keep (no saved profiles, nothing current).
    pub fn prefs(&self) -> Result<Option<Value>, String> {
        if self.entries.is_empty() && self.current.is_none() {
            return Ok(None);
        }
        self.payload().map(Some)
    }

    /// Validate the entire payload before trusting even one entry (a saved registry is untrusted
    /// input: hand-edited preferences, a truncated write, an old or newer version).
    pub fn restore(value: &Value) -> Result<Self, String> {
        validate_value_depth(value, 0, &mut 0)?;
        check_size(value, MAX_PREFS_BYTES)?;
        if value.get("current").is_none() {
            return Err("Profile preferences require current (a name or null)".into());
        }
        let entries = value.get("entries").and_then(Value::as_array).ok_or("Profile preferences require entries")?;
        if entries.len() > MAX_ENTRIES {
            return Err("At most 16 named profiles are allowed".into());
        }
        for entry in entries {
            check_size(entry.get("settings").ok_or("Profile entry requires settings")?, MAX_SNAPSHOT_BYTES)?;
        }
        let mut prefs: Preferences = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        if prefs.version != VERSION {
            return Err("Unsupported profile preferences version".into());
        }
        if prefs.entries.len() > MAX_ENTRIES {
            return Err("At most 16 named profiles are allowed".into());
        }
        let mut names: Vec<String> = Vec::with_capacity(prefs.entries.len());
        for entry in &mut prefs.entries {
            let name = profile_name(&entry.name)?;
            if names.iter().any(|existing| existing.eq_ignore_ascii_case(&name)) {
                return Err("Duplicate profile name".into());
            }
            entry.name = name.clone();
            names.push(name);
            entry.settings.validate()?;
        }
        let current = match prefs.current {
            Some(name) => {
                let name = profile_name(&name)?;
                Some(names.iter().find(|existing| existing.eq_ignore_ascii_case(&name)).cloned().ok_or("Active profile does not exist")?)
            }
            None => None,
        };
        let registry = Self { entries: prefs.entries, current };
        // Trimming/normalization can change serialized lengths, so check the final payload too.
        registry.payload()?;
        Ok(registry)
    }
}

/// Route only profile commands; the caller owns registration and all interactive UI (including
/// asking the host's file dialogs for Export's/Import's path before calling these).
pub fn route(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    match id {
        "ui.profile.list" => Some(Ok(app.profiles.listing())),
        "ui.profile.save" => Some(save(app, params)),
        "ui.profile.switch" => Some(switch(app, params)),
        "ui.profile.delete" => Some(delete(app, params)),
        #[cfg(not(target_arch = "wasm32"))]
        "ui.profile.export" => Some(export(app, params)),
        #[cfg(not(target_arch = "wasm32"))]
        "ui.profile.import" => Some(import(app, params)),
        _ => None,
    }
}

fn parameter_name(params: &Value) -> Result<String, String> {
    profile_name(params.get("name").and_then(Value::as_str).ok_or("Profile name is required")?)
}

fn profile_name(name: &str) -> Result<String, String> {
    if name.chars().any(char::is_control) {
        return Err("Profile names cannot contain control characters".into());
    }
    let name = name.trim();
    if name.is_empty() || name.len() > MAX_STRING_BYTES || name.chars().count() > MAX_NAME_CHARS {
        return Err("Profile names require 1–64 characters and at most 256 bytes".into());
    }
    Ok(name.to_owned())
}

fn save(app: &mut CadApp, params: &Value) -> Result<Value, String> {
    let name = parameter_name(params)?;
    let replace = match params.get("replace") {
        Some(v) => v.as_bool().ok_or("replace must be a boolean")?,
        None => false,
    };
    let mut next = app.profiles.clone();
    let index = next.index(&name);
    if index.is_some() && !replace {
        return Err("A profile with that name already exists; set replace to true to overwrite it".into());
    }
    if index.is_none() && next.entries.len() >= MAX_ENTRIES {
        return Err("At most 16 named profiles are allowed".into());
    }
    let settings = Snapshot::capture(app);
    settings.validate()?;
    if let Some(entry) = index.and_then(|i| next.entries.get_mut(i)) {
        // Case-insensitive overwrite preserves the original display spelling and order.
        entry.settings = settings;
        next.current = Some(entry.name.clone());
    } else {
        next.entries.push(Entry { name: name.clone(), settings });
        next.current = Some(name);
    }
    next.payload()?;
    app.profiles = next;
    Ok(app.profiles.listing())
}

fn switch(app: &mut CadApp, params: &Value) -> Result<Value, String> {
    let name = parameter_name(params)?;
    let entry = app.profiles.index(&name).and_then(|i| app.profiles.entries.get(i)).ok_or("Profile does not exist")?.clone();
    entry.settings.apply(app)?;
    let mut next = app.profiles.clone();
    next.current = Some(entry.name);
    app.profiles = next;
    Ok(app.profiles.listing())
}

fn delete(app: &mut CadApp, params: &Value) -> Result<Value, String> {
    let name = parameter_name(params)?;
    if app.profiles.index(&name).is_none() {
        return Err("Profile does not exist".into());
    }
    app.profiles.entries.retain(|e| !e.name.eq_ignore_ascii_case(&name));
    if app.profiles.current.as_ref().is_some_and(|c| c.eq_ignore_ascii_case(&name)) {
        app.profiles.current = None;
    }
    // Deleting the active name leaves its live settings alone, now unnamed.
    Ok(app.profiles.listing())
}

/// Export a saved named profile's full settings to a portable JSON file at `path` (already
/// picked by the dialog through [`crate::Services::pick_save`]). The live settings and the
/// registry are never touched.
#[cfg(not(target_arch = "wasm32"))]
fn export(app: &CadApp, params: &Value) -> Result<Value, String> {
    let name = parameter_name(params)?;
    let path = params.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()).ok_or("Export path is required")?;
    let entry = app.profiles.index(&name).and_then(|i| app.profiles.entries.get(i)).ok_or("Profile does not exist")?;
    let file = ExportFile { version: VERSION, name: entry.name.clone(), settings: entry.settings.clone() };
    check_size(&file, MAX_FILE_BYTES)?;
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    cadcraft_engine::atomic_write::write_atomic(std::path::Path::new(path), text.as_bytes()).map_err(|e| format!("{path}: {e}"))?;
    Ok(json!({"path": path, "name": entry.name}))
}

/// Import a profile file at `path` (already picked through [`crate::Services::pick_open`]):
/// read, parse and validate it, then add it as a new named profile (`params.name`, or the file's
/// own name) or overwrite an existing one of that name if `params.overwrite` is `true`. A
/// malformed, truncated or wrong-version file is refused with a clear error and changes nothing;
/// a name collision without `overwrite` is refused the same way, leaving every existing profile —
/// and the live/active settings — untouched. Importing never switches the active profile.
#[cfg(not(target_arch = "wasm32"))]
fn import(app: &mut CadApp, params: &Value) -> Result<Value, String> {
    let path = params.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()).ok_or("Import path is required")?;
    let bytes = cadcraft_engine::capped_read::read_capped(std::path::Path::new(path), MAX_FILE_BYTES).map_err(|e| format!("{path}: {e}"))?;
    let text = String::from_utf8(bytes).map_err(|_| "Profile file is not valid UTF-8 text".to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("Profile file is not valid JSON: {e}"))?;
    validate_value_depth(&value, 0, &mut 0)?;
    check_size(&value, MAX_FILE_BYTES)?;
    let file: ExportFile = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if file.version != VERSION {
        return Err("Unsupported profile file version".into());
    }
    let file_name = profile_name(&file.name)?;
    file.settings.validate()?;
    let name = match params.get("name").and_then(Value::as_str) {
        Some(n) => profile_name(n)?,
        None => file_name,
    };
    let overwrite = match params.get("overwrite") {
        Some(v) => v.as_bool().ok_or("overwrite must be a boolean")?,
        None => false,
    };
    let mut next = app.profiles.clone();
    let index = next.index(&name);
    if index.is_some() && !overwrite {
        return Err(format!("A profile named \"{name}\" already exists; import again with overwrite set to true, or choose a different name"));
    }
    if index.is_none() && next.entries.len() >= MAX_ENTRIES {
        return Err("At most 16 named profiles are allowed".into());
    }
    if let Some(i) = index {
        next.entries[i].settings = file.settings.clone();
    } else {
        next.entries.push(Entry { name: name.clone(), settings: file.settings.clone() });
    }
    next.payload()?;
    // `current` is deliberately untouched: importing a profile never changes the active one.
    app.profiles = next;
    Ok(json!({"imported": name, "listing": app.profiles.listing()}))
}

/// A bounded writer checks encoded bytes without allocating an oversized JSON buffer.
struct SizeBudget(usize);

impl Write for SizeBudget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| io::Error::other("Profile JSON exceeds its size limit"))?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn check_size(value: &impl Serialize, limit: usize) -> Result<(), String> {
    serde_json::to_writer(SizeBudget(limit), value).map_err(|e| e.to_string())
}

// Values can also come from Rust callers, bypassing serde_json's parser recursion limit.
fn validate_value_depth(value: &Value, depth: usize, nodes: &mut usize) -> Result<(), String> {
    if depth > 128 || *nodes >= MAX_PREFS_BYTES {
        return Err("Profile data is too deeply nested or too large".into());
    }
    *nodes += 1;
    match value {
        Value::Array(values) => {
            for child in values {
                validate_value_depth(child, depth + 1, nodes)?;
            }
        }
        Value::Object(values) => {
            for child in values.values() {
                validate_value_depth(child, depth + 1, nodes)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> CadApp {
        CadApp::new(Session::new(), crate::Services::default())
    }

    #[test]
    fn names_trim_and_reject_controls_and_oversize() {
        assert_eq!(profile_name("  CAD Standard  "), Ok("CAD Standard".into()));
        assert!(profile_name("\nCAD Standard").is_err());
        assert!(profile_name(&"é".repeat(65)).is_err());
        assert!(profile_name("   ").is_err());
    }

    #[test]
    fn save_switch_and_delete_round_trip_through_commands() {
        let mut app = app();
        app.run("options", json!({"PICKBOX": 7, "GRIPSIZE": 9, "modelBackground": "#112233"})).unwrap();
        app.run("ui.profile.save", json!({"name": "CAD Standard"})).unwrap();
        app.run("options", json!({"reset": true})).unwrap();
        assert_ne!(app.session.settings.pickbox, 7.0);
        let listing = app.run("ui.profile.switch", json!({"name": "cad standard"})).unwrap();
        assert_eq!(listing["current"], json!("CAD Standard"));
        assert_eq!(app.session.settings.pickbox, 7.0);
        assert_eq!(app.session.settings.gripsize, 9.0);
        assert_eq!(app.options.model_background, crate::options::parse_hex("#112233"));
        app.run("ui.profile.delete", json!({"name": "CAD Standard"})).unwrap();
        assert_eq!(app.run("ui.profile.list", json!({})).unwrap()["names"], json!([]));
        // Deleting the active name leaves the live settings alone.
        assert_eq!(app.session.settings.pickbox, 7.0);
    }

    #[test]
    fn export_then_import_round_trips_every_field() {
        let dir = std::env::temp_dir().join(format!("cadcraft-profile-ie-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.json").to_string_lossy().to_string();

        let mut a = app();
        a.run("options", json!({"PICKBOX": 6, "APERTURE": 11, "paperBackground": "#abcdef", "snapMarkerSize": 20.0})).unwrap();
        a.run("ui.profile.save", json!({"name": "My Setup"})).unwrap();
        a.run("ui.profile.export", json!({"name": "My Setup", "path": path})).unwrap();

        let mut b = app();
        let r = b.run("ui.profile.import", json!({"path": path})).unwrap();
        assert_eq!(r["imported"], json!("My Setup"));
        b.run("ui.profile.switch", json!({"name": "My Setup"})).unwrap();
        assert_eq!(b.session.settings.pickbox, 6.0);
        assert_eq!(b.session.settings.aperture, 11.0);
        assert_eq!(b.options.paper_background, crate::options::parse_hex("#abcdef"));
        assert_eq!(b.options.snap_marker_size, 20.0);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn corrupt_or_wrong_version_imports_are_refused_and_leave_profiles_untouched() {
        let dir = std::env::temp_dir().join(format!("cadcraft-profile-ie-corrupt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = app();
        app.run("ui.profile.save", json!({"name": "Kept"})).unwrap();
        let before = app.run("ui.profile.list", json!({})).unwrap();

        for (name, contents) in [
            ("empty.json", ""),
            ("not_json.json", "not json at all"),
            ("array.json", "[]"),
            ("truncated.json", r#"{"version":1,"name":"Bad","settings":{"sysvars":{"#),
            (
                "bad_sysvar.json",
                r#"{"version":1,"name":"Bad","settings":{"sysvars":{"PICKBOX":"x"},"systemCursor":false,"modelBackground":null,"paperBackground":null,"selectionColor":null,"snapMarkerSize":9,"timeSensitiveRightClick":true,"interfaceScale":1.0}}"#,
            ),
            (
                "bad_color.json",
                r#"{"version":1,"name":"Bad","settings":{"sysvars":{},"systemCursor":false,"modelBackground":"not-a-color","paperBackground":null,"selectionColor":null,"snapMarkerSize":9,"timeSensitiveRightClick":true,"interfaceScale":1.0}}"#,
            ),
            (
                "bad_version.json",
                r#"{"version":99,"name":"Bad","settings":{"sysvars":{},"systemCursor":false,"modelBackground":null,"paperBackground":null,"selectionColor":null,"snapMarkerSize":9,"timeSensitiveRightClick":true,"interfaceScale":1.0}}"#,
            ),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, contents).unwrap();
            let path_str = path.to_string_lossy().to_string();
            assert!(app.run("ui.profile.import", json!({"path": path_str})).is_err(), "{name} should be refused");
            assert_eq!(app.run("ui.profile.list", json!({})).unwrap(), before, "{name} must leave profiles untouched");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn oversized_import_file_is_refused_without_buffering_it_all() {
        let dir = std::env::temp_dir().join(format!("cadcraft-profile-ie-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("too_big.json");
        std::fs::write(&path, vec![b' '; MAX_FILE_BYTES + 1]).unwrap();
        let mut app = app();
        let err = app.run("ui.profile.import", json!({"path": path.to_string_lossy()})).unwrap_err();
        assert!(err.to_lowercase().contains("larger") || err.to_lowercase().contains("limit"), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn import_adds_a_new_profile_without_disturbing_the_active_one() {
        let dir = std::env::temp_dir().join(format!("cadcraft-profile-ie-noswap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("other.json").to_string_lossy().to_string();

        let mut source = app();
        source.run("options", json!({"PICKBOX": 15})).unwrap();
        source.run("ui.profile.save", json!({"name": "Other"})).unwrap();
        source.run("ui.profile.export", json!({"name": "Other", "path": path.clone()})).unwrap();

        let mut app = app();
        app.run("options", json!({"PICKBOX": 3})).unwrap();
        app.run("ui.profile.save", json!({"name": "Active"})).unwrap();
        assert_eq!(app.run("ui.profile.list", json!({})).unwrap()["current"], json!("Active"));

        app.run("ui.profile.import", json!({"path": path})).unwrap();
        // Import only adds the entry; the active profile and live settings are unchanged.
        assert_eq!(app.run("ui.profile.list", json!({})).unwrap()["current"], json!("Active"));
        assert_eq!(app.session.settings.pickbox, 3.0);

        // Re-importing the same file without `overwrite` is refused and changes nothing.
        let before = app.run("ui.profile.list", json!({})).unwrap();
        assert!(app.run("ui.profile.import", json!({"path": path})).is_err());
        assert_eq!(app.run("ui.profile.list", json!({})).unwrap(), before);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn preferences_round_trip_through_restore() -> Result<(), String> {
        let mut app = app();
        app.run("options", json!({"PICKBOX": 9})).unwrap();
        app.run("ui.profile.save", json!({"name": "A"})).unwrap();
        let value = app.profiles.prefs()?.ok_or("expected preferences")?;
        let restored = Registry::restore(&value)?;
        assert_eq!(restored.listing(), app.profiles.listing());
        Ok(())
    }

    #[test]
    fn malformed_restored_preferences_are_refused() {
        let mut app = app();
        app.run("options", json!({"PICKBOX": 9})).unwrap();
        app.run("ui.profile.save", json!({"name": "A"})).unwrap();
        let mut value = app.profiles.prefs().unwrap().unwrap();
        value["entries"][0]["settings"]["snapMarkerSize"] = json!(-5);
        assert!(Registry::restore(&value).is_err());
        value = app.profiles.prefs().unwrap().unwrap();
        value["version"] = json!(999);
        assert!(Registry::restore(&value).is_err());
    }
}
