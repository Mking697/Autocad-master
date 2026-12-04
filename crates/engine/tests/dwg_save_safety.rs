//! Real I/O hooks in an isolated binary: failed DWG saves must not overwrite user files.
#![cfg(not(target_arch = "wasm32"))]

use cadcraft_doc::Drawing;
use cadcraft_engine::{
    EngineError, Session,
    cmd::file::{IoHooks, SaveAs, set_io, set_write_as},
};
use serde_json::json;
use std::sync::Arc;

fn fixture(object: bool) -> Drawing {
    let class = if object { "ACME_OBJECT" } else { "ACME_WIDGET" };
    let mut source = format!(
        "0 SECTION\n2 HEADER\n9 $ACADVER\n1 AC1018\n0 ENDSEC\n\
         0 SECTION\n2 CLASSES\n0 CLASS\n1 {class}\n2 AcmeCustom\n3 AcmeApp\n90 0\n280 0\n281 {}\n0 ENDSEC\n\
         0 SECTION\n2 ENTITIES\n0 LINE\n5 20\n100 AcDbEntity\n8 0\n100 AcDbLine\n10 0\n20 0\n11 10\n21 0\n",
        i32::from(!object)
    );
    if !object {
        source.push_str("0 ACME_WIDGET\n5 21\n100 AcDbEntity\n8 0\n100 AcmeCustom\n1 preserved-custom-entity\n");
    }
    source.push_str("0 ENDSEC\n0 SECTION\n2 OBJECTS\n0 DICTIONARY\n5 C\n330 0\n100 AcDbDictionary\n281 1\n");
    if object {
        source.push_str("3 CUSTOM\n350 D\n0 ACME_OBJECT\n5 D\n330 C\n100 AcmeCustom\n1 preserved-custom-object\n");
    }
    source.push_str("0 ENDSEC\n0 EOF\n");
    let mut text = String::new();
    for line in source.lines() {
        let (code, value) = line.split_once(' ').unwrap_or((line, ""));
        text.push_str(&format!("{code}\n{value}\n"));
    }
    let d = cadcraft_io::read_dxf(text.as_bytes()).expect("valid synthetic custom-class DXF");
    let written = cadcraft_io::write_dxf(&d);
    assert!(written.contains(class), "fixture must retain its owned custom record");
    if object {
        assert!(d.foreign.objects.iter().any(|o| o.kind == class));
    } else {
        assert!(d.model.iter().any(|e| e.kind.dxf_name() == class));
    }
    d
}

fn assert_custom_payload(d: &Drawing, object: bool) {
    if object {
        let o = d.foreign.objects.iter().find(|o| o.kind == "ACME_OBJECT").expect("actual custom object, not just its CLASS");
        assert!(o.tags.iter().any(|t| t.code == 1 && t.value == "preserved-custom-object"));
        assert!(
            d.foreign.dictionary.iter().any(|(key, handle)| key == "CUSTOM" && *handle == o.handle),
            "root dictionary retains the object reference"
        );
        let owner = o.tags.iter().find(|t| t.code == 330).and_then(|t| cadcraft_doc::Handle::parse_hex(&t.value)).expect("object owner");
        assert!(
            d.foreign.targets.get(&owner).is_some_and(|(kind, name)| kind == "NOD" && name.is_empty()),
            "object remains owned by the root dictionary"
        );
    } else {
        let records: Vec<_> = d
            .model
            .iter()
            .filter_map(|e| match &e.kind {
                cadcraft_doc::EntityKind::Unknown(u) if u.dxf_type == "ACME_WIDGET" => Some(u),
                _ => None,
            })
            .collect();
        assert_eq!(records.len(), 1, "actual custom entity, not just its CLASS");
        assert!(records.first().expect("custom entity").tags.iter().any(|t| t.code == 1 && t.value == "preserved-custom-entity"));
    }
}

fn install_hooks() {
    set_io(IoHooks {
        read: |b, name| cadcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| cadcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: None,
    });
    set_write_as(|d, name, opts: &SaveAs| {
        cadcraft_io::write_with(d, name, &cadcraft_io::SaveOptions { version: opts.version, binary: opts.binary }).map_err(|e| e.to_string())
    });
}

#[test]
fn unsupported_dwg_saves_preserve_destination_dirty_state_and_dxf_fallback() {
    install_hooks();
    let root = std::env::temp_dir().join(format!("cadcraft-dwg-save-safety-{}", std::process::id()));
    std::fs::create_dir(&root).expect("unique scratch directory");
    for object in [false, true] {
        for (command, extension, version) in [
            ("saveas", "dwg", None),
            ("saveas", "dwg", Some(2018)),
            ("saveas", "dwt", None),
            ("qsave", "dwg", None),
            ("qsave-current", "dwg", None),
            ("document.bytes", "dwg", None),
            ("export", "dwg", None),
            ("export-bytes", "dwg", None),
        ] {
            let destination = root.join(format!("existing-{object}-{command}-{extension}-{version:?}.{extension}"));
            let original = b"existing drawing bytes must not change";
            std::fs::write(&destination, original).unwrap();
            let mut s = Session::new();
            let associated = if command == "qsave-current" { destination.clone() } else { root.join("original.dxf") };
            s.open_drawing(fixture(object), "original", Some(associated.to_string_lossy().into_owned()));
            s.cmdline("circle 20,20 2").unwrap();
            assert!(s.state().unwrap().is_dirty());
            let state = s.state().unwrap();
            let doc = state.doc.clone();
            let saved = state.saved.clone();
            let path = state.path.clone();
            let title = state.title.clone();
            let before = cadcraft_io::write_dxf(s.doc().unwrap());
            let mut params = match command {
                "qsave-current" => json!({}),
                "document.bytes" | "export-bytes" => json!({"format": "dwg"}),
                _ => json!({"path": destination}),
            };
            if let Some(version) = version {
                params["version"] = json!(version);
            }
            let actual_command = match command {
                "qsave-current" => "qsave",
                "export-bytes" => "export",
                _ => command,
            };
            let error = s.execute(actual_command, &params).expect_err("unsafe DWG serialization must fail before storage");
            assert!(!matches!(error, EngineError::Internal(..)), "must report validation, not a caught panic: {error}");
            let class = if object { "ACME_OBJECT" } else { "ACME_WIDGET" };
            let kind = if object { "object" } else { "entity" };
            assert!(error.to_string().contains(&format!("Cannot encode custom {kind} {class}")), "{command}: {error}");
            assert!(error.to_string().contains("compatible raw DWG data is required"), "{command}: {error}");
            assert_eq!(std::fs::read(&destination).unwrap(), original);
            let state = s.state().unwrap();
            assert_eq!(state.path, path);
            assert_eq!(state.title, title);
            assert!(Arc::ptr_eq(&state.doc, &doc));
            assert!(Arc::ptr_eq(&state.saved, &saved));
            assert!(state.is_dirty());
            assert_eq!(cadcraft_io::write_dxf(s.doc().unwrap()), before);
            let fallback = root.join(format!("fallback-{object}-{command}-{extension}-{version:?}.dxf"));
            s.execute("saveas", &json!({"path": fallback})).unwrap();
            let reopened = cadcraft_io::read(&std::fs::read(&fallback).unwrap(), fallback.to_str().unwrap()).unwrap();
            assert_custom_payload(&reopened, object);
            assert!(!s.state().unwrap().is_dirty());
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}
