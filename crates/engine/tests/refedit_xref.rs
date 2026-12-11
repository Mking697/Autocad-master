//! REFEDIT/REFCLOSE on an external reference: editing an xref in place writes the change back
//! into the xref's own source file on disk (Save), and leaves that file byte-for-byte untouched
//! on Discard.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cadcraft_engine::Session;
use cadcraft_engine::cmd::file::{IoHooks, set_io};
use cadcraft_engine::doc::geom::Vec3;
use cadcraft_engine::doc::{Block, Circle, Drawing, Entity, EntityKind, Handle, Insert, Layer, Line};
use serde_json::json;

fn hooks() {
    set_io(IoHooks {
        read: |b, name| cadcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| cadcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: None,
    });
}

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cadcraft-refedit-xref-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn save(d: &Drawing, path: &Path) {
    std::fs::write(path, cadcraft_io::write(d, &path.to_string_lossy()).unwrap()).unwrap();
}

fn line(d: &mut Drawing, layer: &str, a: (f64, f64), b: (f64, f64)) -> Handle {
    let h = d.new_handle();
    let mut e = Entity::new(h, EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) }));
    e.common.layer = layer.into();
    d.model.push(e);
    h
}

fn insert(block: &str, x: f64) -> EntityKind {
    EntityKind::Insert(Insert {
        block: block.into(),
        insert: Vec3::new(x, 0.0, 0.0),
        scale: Vec3::new(1.0, 1.0, 1.0),
        rotation: 0.0,
        attribs: Vec::new(),
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip: None,
    })
}

/// A site plan: a line on layer Walls (0,0)-(10,0) and a reference to block Tree (a circle).
fn site() -> Drawing {
    let mut d = Drawing::new_metric();
    d.layers.push(Layer { name: "Walls".into(), ..Layer::default() });
    line(&mut d, "Walls", (0.0, 0.0), (10.0, 0.0));
    let mut tree = Block::new("Tree");
    tree.entities.push(Entity::new(Handle(0x50), EntityKind::Circle(Circle { center: Vec3::ZERO, radius: 1.0 })));
    d.blocks.insert("Tree".into(), Arc::new(tree));
    let h = d.new_handle();
    d.model.push(Entity::new(h, insert("Tree", 5.0)));
    d
}

/// A host drawing with the xref "site" attached (from `path`) at 100,0.
fn host_with_site(path: &str) -> Drawing {
    let mut d = Drawing::new_metric();
    let mut b = Block::new("site");
    b.xref_path = Some(path.to_string());
    d.blocks.insert("site".into(), Arc::new(b));
    let h = d.new_handle();
    d.model.push(Entity::new(h, insert("site", 100.0)));
    d
}

fn open(s: &mut Session, path: &Path) {
    s.execute("open", &json!({ "path": path.to_string_lossy() })).unwrap();
}

fn site_walls_lines(d: &Drawing) -> Vec<(Vec3, Vec3)> {
    d.model.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some((l.a, l.b)) } else { None }).collect()
}

#[test]
fn refclose_save_writes_the_edit_back_into_the_xrefs_own_source_file() {
    hooks();
    let dir = folder("save");
    let site_path = dir.join("site.dxf");
    save(&site(), &site_path);
    let host_path = dir.join("host.dxf");
    save(&host_with_site("site.dxf"), &host_path);

    let mut s = Session::new();
    open(&mut s, &host_path);
    let a = s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case("site"))).unwrap().handle;
    let r = s.execute("refedit", &json!({ "handle": a.hex() })).unwrap();
    let work: Vec<String> = r["working"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(work.len(), 2, "the xref's line and its Tree reference");
    let line_h =
        work.iter().find(|h| matches!(&s.doc().unwrap().entity(Handle::parse_hex(h).unwrap()).unwrap().kind, EntityKind::Line(_))).unwrap().clone();
    // Move the xref's own line up by 7 — an edit the xref's source file doesn't have yet.
    s.execute("move", &json!({ "handles": [line_h], "delta": [0, 7] })).unwrap();
    let out = s.execute("refclose", &json!({})).unwrap();
    assert_eq!(out["saved"], true);
    assert_eq!(out["xrefFile"].as_str().map(PathBuf::from), Some(site_path.clone()), "{out}");

    // The xref's SOURCE file itself changed, read back completely independently of the host.
    let reread = cadcraft_io::read(&std::fs::read(&site_path).unwrap(), "site.dxf").unwrap();
    let lines = site_walls_lines(&reread);
    assert_eq!(lines.len(), 1);
    assert!((lines[0].0.y - 7.0).abs() < 1e-9 && (lines[0].1.y - 7.0).abs() < 1e-9, "{lines:?}");
    // The block is still on its own layer, named without the "site|" prefix import gave it.
    let moved = reread.model.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).unwrap();
    assert_eq!(moved.common.layer, "Walls");
    assert!(reread.blocks.keys().all(|k| !k.contains('|')), "block names are the file's own, not host-prefixed");

    // The host's own cached copy of the xref updated too, so every reference shows the change.
    let d = s.doc().unwrap();
    assert!(d.refedit.is_none());
    let hostlines = d.block("site").unwrap().entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None });
    assert!(hostlines.into_iter().any(|l| (l.a.y - 7.0).abs() < 1e-9));

    // Reopening the host picks the saved file up again too.
    let mut t = Session::new();
    open(&mut t, &host_path);
    let tlines = t
        .doc()
        .unwrap()
        .block("site")
        .unwrap()
        .entities
        .iter()
        .filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None });
    assert!(tlines.into_iter().any(|l| (l.a.y - 7.0).abs() < 1e-9));
}

#[test]
fn refclose_discard_leaves_the_xrefs_source_file_byte_for_byte_untouched() {
    hooks();
    let dir = folder("discard");
    let site_path = dir.join("site.dxf");
    save(&site(), &site_path);
    let before_bytes = std::fs::read(&site_path).unwrap();
    let host_path = dir.join("host.dxf");
    save(&host_with_site("site.dxf"), &host_path);

    let mut s = Session::new();
    open(&mut s, &host_path);
    let a = s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case("site"))).unwrap().handle;
    let r = s.execute("refedit", &json!({ "handle": a.hex() })).unwrap();
    let work: Vec<String> = r["working"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    let line_h =
        work.iter().find(|h| matches!(&s.doc().unwrap().entity(Handle::parse_hex(h).unwrap()).unwrap().kind, EntityKind::Line(_))).unwrap().clone();
    s.execute("move", &json!({ "handles": [line_h], "delta": [0, 7] })).unwrap();
    let out = s.execute("refclose", &json!({ "option": "discard" })).unwrap();
    assert_eq!(out["saved"], false);
    assert!(out.get("xrefFile").is_none(), "{out}");

    let after_bytes = std::fs::read(&site_path).unwrap();
    assert_eq!(before_bytes, after_bytes, "the xref's source file was never touched");
    let d = s.doc().unwrap();
    assert!(d.refedit.is_none());
    let hostlines = d.block("site").unwrap().entities.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.clone()) } else { None });
    assert!(hostlines.into_iter().all(|l| (l.a.y - 0.0).abs() < 1e-9), "the host's cache is unchanged too");
}

#[test]
fn a_missing_xref_source_file_refuses_refedit_with_a_clear_error() {
    hooks();
    let dir = folder("missing");
    let host_path = dir.join("host.dxf");
    save(&host_with_site("nowhere.dxf"), &host_path);
    let mut s = Session::new();
    open(&mut s, &host_path);
    let a = s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case("site"))).unwrap().handle;
    let e = s.execute("refedit", &json!({ "handle": a.hex() })).unwrap_err();
    assert!(e.to_string().contains("source file"), "{e}");
    assert!(e.to_string().contains("not found"), "{e}");
}

#[test]
fn hostile_xref_refedit_never_panics() {
    hooks();
    let dir = folder("hostile");
    let host_path = dir.join("host.dxf");
    // A permission-proof set of pathological xref paths: empty, a directory, null bytes.
    let mut d = Drawing::new_metric();
    for (name, path) in [("empty", ""), ("dir", dir.to_str().unwrap()), ("nul", "\u{0}")] {
        let mut b = Block::new(name);
        b.xref_path = Some(path.to_string());
        d.blocks.insert(name.to_string(), Arc::new(b));
        let h = d.new_handle();
        d.model.push(Entity::new(h, insert(name, 0.0)));
    }
    save(&d, &host_path);
    let mut s = Session::new();
    open(&mut s, &host_path);
    for name in ["empty", "dir", "nul"] {
        let handle = s
            .doc()
            .unwrap()
            .model
            .iter()
            .find(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case(name)))
            .map(|e| e.handle.hex());
        if let Some(handle) = handle {
            let _ = s.execute("refedit", &json!({ "handle": handle }));
            let _ = s.execute("refclose", &json!({ "option": "discard" }));
        }
    }
}
