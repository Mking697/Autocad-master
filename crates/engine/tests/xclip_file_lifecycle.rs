//! Exercise XCLIP through the actual engine commands and checked native I/O hooks.
#![cfg(not(target_arch = "wasm32"))]

use cadcraft_doc::{EntityKind, Handle, InsertClip};
use cadcraft_engine::{
    EngineError, Session,
    cmd::file::{IoHooks, SaveAs, set_io, set_write_as},
};
use serde_json::json;
use std::sync::Arc;

fn stored(s: &Session, h: Handle) -> InsertClip {
    let EntityKind::Insert(i) = &s.doc().unwrap().entity(h).unwrap().kind else { panic!("not an INSERT") };
    i.clip.clone().unwrap()
}

#[test]
fn normal_save_reopen_and_inverted_refusal_preserve_files_and_session() {
    set_io(IoHooks {
        read: |b, name| cadcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| cadcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: None,
    });
    set_write_as(|d, name, opts: &SaveAs| {
        cadcraft_io::write_with(d, name, &cadcraft_io::SaveOptions { version: opts.version, binary: opts.binary }).map_err(|e| e.to_string())
    });
    let root = std::env::temp_dir().join(format!("cadcraft-xclip-lifecycle-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    for extension in ["dxf", "dwg", "dwt"] {
        let path = root.join(format!("normal.{extension}"));
        let mut s = Session::new();
        s.cmdline("line 0,0 10,0").unwrap();
        s.cmdline("").unwrap();
        let handles: Vec<_> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
        s.execute("block", &json!({"name":"CLIP_LIFECYCLE","base":[0,0],"handles":handles,"keep":"convert"})).unwrap();
        let h = s.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
        s.execute("xclip", &json!({"handle":h.hex(),"p1":[2,-1],"p2":[8,1]})).unwrap();
        s.execute("saveas", &json!({"path":path})).unwrap();
        assert!(!s.state().unwrap().is_dirty());
        let bytes = std::fs::read(&path).unwrap();
        let reopened = cadcraft_io::read(&bytes, path.to_str().unwrap()).unwrap();
        let EntityKind::Insert(i) = &reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().kind else { unreachable!() };
        assert_eq!(i.clip.as_ref(), Some(&stored(&s, h)));
        s.execute("xclip", &json!({"handle":h.hex(),"option":"invert"})).unwrap();
        assert!(stored(&s, h).inverted);
        assert!(s.state().unwrap().is_dirty());
        for command in ["qsave", "saveas", "saveas-version", "document.bytes", "export", "export-bytes"] {
            // EXPORT does not offer drawing templates; DWT is covered by the native save APIs.
            if extension == "dwt" && matches!(command, "export" | "export-bytes") {
                continue;
            }
            let state = s.state().unwrap();
            let doc = state.doc.clone();
            let saved = state.saved.clone();
            let old_path = state.path.clone();
            let title = state.title.clone();
            let before = stored(&s, h);
            let params = match command {
                "qsave" => json!({}),
                "saveas-version" => json!({"path":path,"version":2018}),
                "document.bytes" | "export-bytes" => json!({"format":extension}),
                _ => json!({"path":path}),
            };
            let actual_command = match command {
                "saveas-version" => "saveas",
                "export-bytes" => "export",
                _ => command,
            };
            let error = s.execute(actual_command, &params).expect_err("inverted saves must refuse before writing");
            assert!(!matches!(error, EngineError::Internal(..)), "validation, not a caught panic: {error}");
            assert!(error.to_string().contains("inverted XCLIP"), "{extension} {command}: {error}");
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{extension} {command}");
            let state = s.state().unwrap();
            assert!(Arc::ptr_eq(&state.doc, &doc));
            assert!(Arc::ptr_eq(&state.saved, &saved));
            assert_eq!(state.path, old_path);
            assert_eq!(state.title, title);
            assert!(state.is_dirty());
            assert_eq!(stored(&s, h), before);
        }
        s.execute("undo", &json!({})).unwrap();
        assert!(!stored(&s, h).inverted);
        s.execute("qsave", &json!({})).unwrap();
        assert!(!s.state().unwrap().is_dirty());
        let reopened = cadcraft_io::read(&std::fs::read(&path).unwrap(), path.to_str().unwrap()).unwrap();
        let EntityKind::Insert(i) = &reopened.model.iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().kind else { unreachable!() };
        assert_eq!(i.clip.as_ref(), Some(&stored(&s, h)));
    }
    std::fs::remove_dir_all(root).unwrap();
}
