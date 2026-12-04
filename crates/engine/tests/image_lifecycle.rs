//! Source-origin, serialization and undo regressions. No process-wide cwd changes.
use cadcraft_doc::{Block, Drawing, Entity, EntityKind, Image};
use cadcraft_engine::{
    Session,
    cmd::file::{IoHooks, set_io},
};
use cadcraft_geom::{Vec2, Vec3};
use serde_json::json;
use std::sync::Arc;

fn image(path: &str) -> Image {
    Image {
        insert: Vec3::ZERO,
        u: Vec3::new(1.0, 0.0, 0.0),
        v: Vec3::new(0.0, 1.0, 0.0),
        size: Vec2::new(2.0, 3.0),
        path: path.into(),
        name: "swatch".into(),
        clip: vec![],
        clipping: false,
        display: 7,
        brightness: 50,
        contrast: 50,
        fade: 0,
        pixel_size: Vec2::new(1.0, 1.0),
        resolution_units: 0,
    }
}

fn paths(d: &Drawing) -> Vec<String> {
    d.model
        .iter()
        .chain(d.blocks.values().flat_map(|b| b.entities.iter()))
        .filter_map(|e| if let EntityKind::Image(i) = &e.kind { Some(i.path.clone()) } else { None })
        .collect()
}

fn fixture() -> (Session, std::path::PathBuf) {
    set_io(IoHooks {
        read: |b, name| cadcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| cadcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: None,
    });
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let root = std::env::temp_dir().join(format!(
        "cadcraft-image-origin-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let origin = root.join("A/host.dxf");
    std::fs::create_dir_all(root.join("A")).unwrap();
    std::fs::create_dir_all(root.join("B")).unwrap();
    image::RgbaImage::from_pixel(2, 3, image::Rgba([255, 0, 0, 255])).save(root.join("A/photo.png")).unwrap();
    image::RgbaImage::from_pixel(2, 3, image::Rgba([0, 255, 0, 255])).save(root.join("B/photo.png")).unwrap();
    let mut d = Drawing::default();
    let h = d.new_handle();
    d.model.push(Entity::new(h, EntityKind::Image(image("photo.png"))));
    let mut b = Block::new("nested");
    let h = d.new_handle();
    b.entities.push(Entity::new(h, EntityKind::Image(image("detail.png"))));
    d.blocks.insert(b.name.clone(), Arc::new(b));
    let mut s = Session::new();
    s.open_drawing(d, "host.dxf", Some(origin.to_string_lossy().into_owned()));
    (s, origin)
}

fn assert_red_pixels(s: &Session) {
    let list = cadcraft_render::build(s.doc().unwrap(), &cadcraft_doc::Space::Model, &cadcraft_render::Options::default());
    let pixels = &list.images.first().expect("image decoded").pixels;
    assert_eq!(pixels.rgba().get(..4), Some([255, 0, 0, 255].as_slice()));
}

#[test]
fn saveas_undo_redo_keeps_image_targets_and_saved_arc_identity() {
    let (mut s, origin) = fixture();
    s.cmdline("circle 4,4 1").unwrap();
    let destination = origin.parent().unwrap().parent().unwrap().join("B/host.dxf");
    s.execute("saveas", &json!({"path": destination})).unwrap();
    let saved = s.state().unwrap().saved.clone();
    assert!(!s.state().unwrap().is_dirty());
    let expected = vec![
        origin.parent().unwrap().join("photo.png").to_string_lossy().into_owned(),
        origin.parent().unwrap().join("detail.png").to_string_lossy().into_owned(),
    ];
    assert_eq!(paths(s.doc().unwrap()), expected);
    assert_red_pixels(&s);
    s.undo().unwrap();
    assert!(s.state().unwrap().is_dirty());
    assert_eq!(paths(s.doc().unwrap()), expected);
    assert_red_pixels(&s);
    assert_eq!(s.state().unwrap().path.as_deref(), Some(destination.to_str().unwrap()));
    s.redo().unwrap();
    assert_eq!(paths(s.doc().unwrap()), expected);
    assert_red_pixels(&s);
    assert!(Arc::ptr_eq(&s.state().unwrap().doc, &saved));
    assert!(!s.state().unwrap().is_dirty());
    std::fs::remove_dir_all(origin.parent().unwrap().parent().unwrap()).unwrap();
}

#[test]
fn saveas_serialization_preserves_targets_and_failure_preserves_source() {
    set_io(IoHooks {
        read: |b, _| cadcraft_io::read_dxf(b).map_err(|e| e.to_string()),
        write: |d, _| Ok(cadcraft_io::write_dxf(d).into_bytes()),
        plot: None,
    });
    let (mut s, origin) = fixture();
    let destination = origin.parent().unwrap().parent().unwrap().join("B/host.dxf");
    s.execute("saveas", &json!({"path": destination})).unwrap();
    let before = s.state().unwrap().doc.clone();
    let bytes = std::fs::read(&destination).unwrap();
    let reopened = cadcraft_io::read_dxf(&bytes).unwrap();
    assert_eq!(paths(&reopened), paths(s.doc().unwrap()));
    assert!(paths(&reopened).iter().all(|p| std::path::Path::new(p).is_absolute()));
    let refused = destination.with_file_name("directory.dxf");
    std::fs::create_dir(&refused).unwrap();
    assert!(s.execute("saveas", &json!({"path": refused})).is_err());
    assert!(Arc::ptr_eq(&s.state().unwrap().doc, &before));
    assert_eq!(s.doc().unwrap().source_path.as_ref(), Some(&origin));
    assert!(!s.state().unwrap().is_dirty());
    std::fs::remove_dir_all(origin.parent().unwrap().parent().unwrap()).unwrap();
}

#[test]
fn saving_an_originless_relative_image_does_not_assign_a_new_target() {
    set_io(IoHooks {
        read: |b, _| cadcraft_io::read_dxf(b).map_err(|e| e.to_string()),
        write: |d, _| Ok(cadcraft_io::write_dxf(d).into_bytes()),
        plot: None,
    });
    let mut s = Session::new();
    s.add_entity(EntityKind::Image(image("unknown-origin.png"))).unwrap();
    let before = s.state().unwrap().doc.clone();
    let error = s.execute("saveas", &json!({"path": "B/host.dxf"})).unwrap_err();
    assert!(error.to_string().contains("relative path"));
    assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
}

#[test]
fn nested_xrefs_keep_each_images_own_origin() {
    set_io(IoHooks {
        read: |b, _| cadcraft_io::read_dxf(b).map_err(|e| e.to_string()),
        write: |d, _| Ok(cadcraft_io::write_dxf(d).into_bytes()),
        plot: None,
    });
    let (mut s, origin) = fixture();
    let root = origin.parent().unwrap().parent().unwrap();
    let external = root.join("external");
    let nested_dir = external.join("nested");
    std::fs::create_dir_all(&nested_dir).unwrap();
    let mut child = Drawing::default();
    let h = child.new_handle();
    child.model.push(Entity::new(h, EntityKind::Image(image("child.png"))));
    std::fs::write(nested_dir.join("child.dxf"), cadcraft_io::write_dxf(&child)).unwrap();
    let mut x = Drawing::default();
    let h = x.new_handle();
    x.model.push(Entity::new(h, EntityKind::Image(image("own.png"))));
    let mut b = Block::new("detail");
    let h = x.new_handle();
    b.entities.push(Entity::new(h, EntityKind::Image(image("detail.png"))));
    x.blocks.insert(b.name.clone(), Arc::new(b));
    let mut child_ref = Block::new("child");
    child_ref.xref_path = Some("nested/child.dxf".into());
    x.blocks.insert(child_ref.name.clone(), Arc::new(child_ref));
    std::fs::write(external.join("xref.dxf"), cadcraft_io::write_dxf(&x)).unwrap();
    s.execute("xattach", &json!({"path": external.join("xref.dxf"), "name": "site"})).unwrap();
    for (block, target) in
        [("site", external.join("own.png")), ("site|detail", external.join("detail.png")), ("site|child", nested_dir.join("child.png"))]
    {
        let b = s.doc().unwrap().block(block).unwrap();
        let e = b.entities.iter().find(|e| matches!(e.kind, EntityKind::Image(_))).unwrap();
        let EntityKind::Image(i) = &e.kind else { panic!("not image") };
        assert_eq!(std::path::Path::new(&i.path), target);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_origin_is_not_drawing_content() {
    let a = Drawing::default();
    let mut b = a.clone();
    b.source_path = Some(std::env::temp_dir().join("other.dxf"));
    assert_eq!(a, b);
    b.header.set_str("PROJECTNAME", "different content");
    assert_ne!(a, b);
}
