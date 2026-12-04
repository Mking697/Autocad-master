//! Synthetic, original raster fixtures: no external image assets.
use cadcraft_doc::{Common, Drawing, EntityKind, Image, Space};
use cadcraft_geom::{Vec2, Vec3};
use cadcraft_render::{
    Kind, Options, build,
    raster::{self, RasterOptions, View},
};

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn fixture(extension: &str) -> (std::path::PathBuf, Drawing) {
    let dir = std::env::temp_dir().join(format!(
        "cadcraft-image-pixels-{}-{}-{extension}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("colors.{extension}"));
    let mut pixels = image::RgbaImage::new(8, 8);
    for (x, y, p) in pixels.enumerate_pixels_mut() {
        *p = image::Rgba(match (x < 4, y < 4) {
            (true, true) => [255, 0, 0, 255],
            (false, true) => [0, 255, 0, 255],
            (true, false) => [0, 0, 255, 255],
            (false, false) => [255, 255, 0, 255],
        });
    }
    if extension == "jpg" {
        image::DynamicImage::ImageRgba8(pixels).to_rgb8().save(&path).unwrap();
    } else {
        pixels.save(&path).unwrap();
    }
    let mut d = Drawing::new_imperial();
    d.source_path = Some(dir.join("drawing.dxf"));
    d.header.set_i64("IMAGEFRAME", 0);
    d.add(
        &Space::Model,
        Common::default(),
        EntityKind::Image(Image { path: format!("colors.{extension}"), size: Vec2::new(8.0, 8.0), ..Image::default() }),
    )
    .unwrap();
    (dir, d)
}

fn pixel(d: &Drawing, x: u32, y: u32) -> [u8; 4] {
    let list = build(d, &Space::Model, &Options::default());
    let view = View { center: Vec2::new(4.0, 4.0), scale: 8.0, width: 64, height: 64 };
    let pm = raster::render(&list, &view, &RasterOptions::default()).unwrap();
    pm.data().get(((y * 64 + x) * 4) as usize..((y * 64 + x) * 4 + 4) as usize).unwrap().try_into().unwrap()
}

#[test]
fn png_and_jpeg_render_pixels_with_top_left_orientation_and_relative_paths() {
    for ext in ["png", "jpg"] {
        let (dir, d) = fixture(ext);
        for (x, y, channel) in [(16, 16, 0), (48, 16, 1), (16, 48, 2)] {
            let p = pixel(&d, x, y);
            assert!(p[channel] > 200, "{ext}: {p:?}");
            assert!(p.iter().take(3).enumerate().all(|(i, c)| i == channel || *c < 60));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn corrupt_missing_and_oversized_images_have_no_texture() {
    let (dir, mut d) = fixture("png");
    let h = d.model.iter().next().unwrap().handle;
    for name in ["missing.png", "broken.png", "oversized.png", "wide.png", "truncated.png", "broken.jpg"] {
        if name == "truncated.png" {
            let mut bytes = std::fs::read(dir.join("colors.png")).unwrap();
            bytes.truncate(29);
            std::fs::write(dir.join(name), bytes).unwrap();
        }
        if name == "broken.jpg" {
            std::fs::write(dir.join(name), [255, 216, 255, 224, 0, 16]).unwrap();
        }
        if name == "wide.png" {
            image::RgbaImage::new(4097, 1).save(dir.join(name)).unwrap();
        }
        if name == "broken.png" {
            std::fs::write(dir.join(name), b"not a PNG").unwrap();
        }
        if name == "oversized.png" {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_len(17 * 1024 * 1024).unwrap();
        }
        d.modify_entity(h, |e| {
            if let EntityKind::Image(i) = &mut e.kind {
                i.path = name.into();
            }
        })
        .unwrap();
        let list = build(&d, &Space::Model, &Options::default());
        assert!(!list.prims.iter().any(|p| matches!(p.kind, Kind::Image { .. })));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn image_clip_rotation_and_shared_resource_preserve_pixels() {
    let (dir, mut d) = fixture("png");
    let h = d.model.iter().next().unwrap().handle;
    d.modify_entity(h, |e| {
        if let EntityKind::Image(i) = &mut e.kind {
            i.clip = vec![Vec2::ZERO, Vec2::new(4.0, 8.0)];
            i.clipping = true;
        }
    })
    .unwrap();
    assert!(pixel(&d, 16, 16)[0] > 200);
    assert_eq!(pixel(&d, 48, 16), [33, 40, 48, 255]);
    d.modify_entity(h, |e| {
        if let EntityKind::Image(i) = &mut e.kind {
            i.clip.clear();
            i.clipping = false;
            i.insert = Vec3::new(8.0, 0.0, 0.0);
            i.u = Vec3::new(0.0, 1.0, 0.0);
            i.v = Vec3::new(-1.0, 0.0, 0.0);
        }
    })
    .unwrap();
    assert!(pixel(&d, 16, 48)[0] > 200);
    let e = d.entity(h).unwrap().kind.clone();
    d.add(&Space::Model, Common::default(), e).unwrap();
    let list = build(&d, &Space::Model, &Options::default());
    assert_eq!(list.images.len(), 2);
    assert!(std::sync::Arc::ptr_eq(&list.images[0].pixels, &list.images[1].pixels));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn image_alpha_display_flags_and_draw_order_are_visible_in_pixels() {
    let (dir, mut d) = fixture("png");
    let alpha = image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 128]));
    alpha.save(dir.join("alpha.png")).unwrap();
    let h = d.model.iter().next().unwrap().handle;
    d.modify_entity(h, |e| {
        if let EntityKind::Image(i) = &mut e.kind {
            i.path = "alpha.png".into();
            i.display = 15;
        }
    })
    .unwrap();
    let p = pixel(&d, 16, 16);
    assert!((140..=146).contains(&p[0]) && (18..=22).contains(&p[1]), "{p:?}");
    d.modify_entity(h, |e| {
        if let EntityKind::Image(i) = &mut e.kind {
            i.display = 7;
        }
    })
    .unwrap();
    assert_eq!(pixel(&d, 16, 16), [255, 0, 0, 255]);
    d.modify_entity(h, |e| {
        if let EntityKind::Image(i) = &mut e.kind {
            i.display = 0;
        }
    })
    .unwrap();
    assert_eq!(pixel(&d, 16, 16), [33, 40, 48, 255]);
    d.modify_entity(h, |e| {
        if let EntityKind::Image(i) = &mut e.kind {
            i.display = 7;
        }
    })
    .unwrap();
    let corners = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(8.0, 0.0, 0.0), Vec3::new(0.0, 8.0, 0.0), Vec3::new(8.0, 8.0, 0.0)];
    let cover = d
        .add(
            &Space::Model,
            Common { color: cadcraft_color::Color::True(cadcraft_color::Rgb(0, 255, 0)), ..Default::default() },
            EntityKind::Solid(cadcraft_doc::Solid { corners }),
        )
        .unwrap();
    assert_eq!(pixel(&d, 16, 16), [0, 255, 0, 255]);
    // Append an IMAGE after the vector fill: it must not be moved behind that fill.
    let image = d.entity(h).unwrap().kind.clone();
    d.add(&Space::Model, Common::default(), image).unwrap();
    assert_eq!(pixel(&d, 16, 16), [255, 0, 0, 255]);
    d.remove_entity(cover);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn block_transform_xclip_and_viewport_clipping_keep_image_mapping() {
    use cadcraft_doc::{Block, Entity, Handle, Insert, InsertClip, LwPolyline, Viewport};
    use cadcraft_geom::PolyVertex;
    let (dir, mut d) = fixture("png");
    let h = d.model.iter().next().unwrap().handle;
    let image = d.remove_entity(h).unwrap();
    let mut block = Block::new("RASTER");
    block.entities.push(Entity::new(Handle(1), image.kind.clone()));
    d.blocks.insert("RASTER".into(), std::sync::Arc::new(block));
    let boundary = LwPolyline {
        vertices: [(0.0, 0.0), (4.0, 0.0), (4.0, 8.0), (0.0, 8.0)].into_iter().map(|(x, y)| PolyVertex::new(Vec2::new(x, y))).collect(),
        closed: true,
        const_width: 0.0,
        elevation: 0.0,
        plinegen: false,
    };
    d.add(
        &Space::Model,
        Common::default(),
        EntityKind::Insert(Insert {
            block: "RASTER".into(),
            insert: Vec3::new(8.0, 0.0, 0.0),
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: std::f64::consts::FRAC_PI_2,
            attribs: vec![],
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: Some(InsertClip { boundary, on: true, inverted: false, front: None, back: None }),
        }),
    )
    .unwrap();
    assert!(pixel(&d, 16, 48)[0] > 200);
    assert_eq!(pixel(&d, 16, 16), [33, 40, 48, 255]);
    let space = Space::Paper("Layout1".into());
    d.add(
        &space,
        Common::default(),
        EntityKind::Viewport(Viewport {
            center: Vec3::new(4.0, 4.0, 0.0),
            width: 4.0,
            height: 8.0,
            view_center: Vec2::new(4.0, 4.0),
            view_height: 8.0,
            id: 2,
            locked: false,
            frozen_layers: vec![],
            layer_colors: vec![],
            clip: None,
            on: true,
            ..Default::default()
        }),
    )
    .unwrap();
    let list = build(&d, &space, &Options::default());
    assert!(!list.images.is_empty());
    let pm = raster::render(&list, &View { center: Vec2::new(4.0, 4.0), scale: 8.0, width: 64, height: 64 }, &RasterOptions::default()).unwrap();
    let p = |x: usize, y: usize| &pm.data()[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4];
    assert!(p(24, 48)[0] > 200);
    assert_eq!(p(8, 48), &[33, 40, 48, 255]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parallel_list_merge_rebases_image_instances() {
    let (dir, mut d) = fixture("png");
    let kind = d.model.iter().next().unwrap().kind.clone();
    for _ in 0..520 {
        d.add(&Space::Model, Common::default(), kind.clone()).unwrap();
    }
    let list = build(&d, &Space::Model, &Options::default());
    let instances: Vec<_> = list.prims.iter().filter_map(|p| if let Kind::Image { instance } = p.kind { Some(instance) } else { None }).collect();
    assert_eq!(instances.len(), 521);
    for (index, instance) in instances.into_iter().enumerate() {
        assert_eq!(instance as usize, index);
    }
    assert!(pixel(&d, 16, 16)[0] > 200);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn imageframe_modes_keep_pixels_but_only_print_frame_one() {
    let (dir, mut d) = fixture("png");
    for mode in 0..=2 {
        d.header.set_i64("IMAGEFRAME", mode);
        let screen = build(&d, &Space::Model, &Options::default());
        let plot = cadcraft_render::build_plot(&d, &Space::Model, &Options::default());
        assert_eq!(screen.prims.iter().filter(|p| matches!(p.kind, Kind::Image { .. })).count(), 1);
        assert_eq!(plot.prims.iter().filter(|p| matches!(p.kind, Kind::Image { .. })).count(), 1);
        assert_eq!(screen.prims.iter().filter(|p| p.kind == Kind::Polyline).count(), usize::from(mode != 0));
        assert_eq!(plot.prims.iter().filter(|p| p.kind == Kind::Polyline).count(), usize::from(mode == 1));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hostile_image_placements_are_rejected_without_nonfinite_primitives() {
    let (dir, mut d) = fixture("png");
    let h = d.model.iter().next().unwrap().handle;
    for value in [f64::NAN, f64::INFINITY, f64::MAX, -1.0, 0.0] {
        d.modify_entity(h, |e| {
            if let EntityKind::Image(i) = &mut e.kind {
                i.size.x = value;
            }
        })
        .unwrap();
        let list = build(&d, &Space::Model, &Options::default());
        assert!(list.tris.iter().chain(&list.verts).all(|p| p.is_finite()));
        assert!(list.images.is_empty());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
