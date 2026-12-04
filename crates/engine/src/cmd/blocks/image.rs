//! IMAGEATTACH: attach a raster image file (PNG/JPEG) as an IMAGE entity.
//!
//! Validate the selected file with the same bounded PNG/JPEG decoder policy as the renderer.
//! Explicit relative selections name files against cwd and are stored absolutely, independently
//! of whether the drawing is named. Local files are only available natively.

use std::path::Path;

use cadcraft_doc::Image;
use cadcraft_geom::{Vec2, Vec3};
use serde_json::{Value, json};

use crate::cmd::{CommandSpec, bad, point_param, str_param};
use crate::{Result, Session};

/// Largest image file IMAGEATTACH will read (native only).
#[cfg(not(target_arch = "wasm32"))]
const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;

pub(super) fn spec() -> CommandSpec {
    CommandSpec::new("imageattach", "Attach Image...", run_imageattach)
        .menu(&["Insert", "Attach Image..."])
        .alias(&["im"])
        .params(
            "{path: PNG/JPEG file, name? (default: the file name), at?: [x,y] (default 0,0), scale?: drawing units per pixel (default 1)} → {handle, name, width, height}",
        )
}

/// The pixel width and height of the image file at `path` (native: a real header read; wasm:
/// always refused, there is no local file system to read from).
fn dimensions(path: &str) -> std::result::Result<(u32, u32), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        Err("images are not available on the web".to_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use image::ImageDecoder;
        let bytes = crate::capped_read::read_capped(Path::new(path), MAX_IMAGE_BYTES).map_err(|e| format!("{path}: {e}"))?;
        let format = image::guess_format(&bytes).map_err(|e| format!("{path}: not a readable PNG/JPEG ({e})"))?;
        if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
            return Err(format!("{path}: only PNG and JPEG images are supported"));
        }
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(32 * 1024 * 1024);
        reader.limits(limits);
        let decoder = reader.into_decoder().map_err(|e| format!("{path}: PNG/JPEG decoder limit or invalid image ({e})"))?;
        let (w, h) = decoder.dimensions();
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 4 * 1024 * 1024 {
            return Err(format!("{path}: image must have 1–4194304 pixels and at most 4096 pixels per side"));
        }
        // Header success alone accepts truncated files that can never display.
        image::DynamicImage::from_decoder(decoder).map_err(|e| format!("{path}: not a readable PNG/JPEG ({e})"))?;
        Ok((w, h))
    }
}

/// The file's name without its extension, for the default image name.
fn stem(path: &str) -> String {
    Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

fn run_imageattach(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "imageattach";
    let path = str_param(p, "path").map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad(cmd, "`path` is required"))?.to_string();
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| stem(&path));
    if path.len() > 32_768 {
        return Err(bad(cmd, "`path` is too long"));
    }
    let path = std::path::absolute(&path).map_err(|e| bad(cmd, format!("{path}: {e}")))?.to_string_lossy().into_owned();
    let at = if p.get("at").is_none() { Vec2::ZERO } else { point_param(p, "at").ok_or_else(|| bad(cmd, "`at` must be a finite [x,y] point"))? };
    let scale = match p.get("scale") {
        None => 1.0,
        Some(v) => v.as_f64().ok_or_else(|| bad(cmd, "`scale` must be a positive finite number"))?,
    };
    if !(scale.is_finite() && scale > 0.0) {
        return Err(bad(cmd, "`scale` must be a positive number"));
    }
    let (w, h) = dimensions(&path).map_err(|e| bad(cmd, e))?;
    if w == 0 || h == 0 {
        return Err(bad(cmd, format!("{path}: the image has no pixels")));
    }
    let u = Vec2::new(f64::from(w) * scale, 0.0);
    let v = Vec2::new(0.0, f64::from(h) * scale);
    if [at, at + u, at + v, at + u + v].iter().any(|p| !p.is_finite()) || !(u.x * v.y).is_finite() || u.x * v.y < 1e-20 {
        return Err(bad(cmd, "image placement is too large or too small to represent"));
    }
    let img = Image {
        insert: Vec3::new(at.x, at.y, 0.0),
        u: Vec3::new(scale, 0.0, 0.0),
        v: Vec3::new(0.0, scale, 0.0),
        size: Vec2::new(w as f64, h as f64),
        path: path.clone(),
        name: name.clone(),
        clip: Vec::new(),
        clipping: false,
        display: 7,
        brightness: 50,
        contrast: 50,
        fade: 0,
        pixel_size: Vec2::new(1.0, 1.0),
        resolution_units: 0,
    };
    let handle = s.add_entity(cadcraft_doc::EntityKind::Image(img))?;
    Ok(json!({ "handle": handle.hex(), "name": name, "width": w, "height": h }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;

    /// A minimal valid 2x3 PNG (made with the `image` crate at test time, not checked in as a
    /// binary fixture — keeps the test self-contained and avoids committing image bytes).
    fn write_test_png(path: &std::path::Path) {
        let buf = image::RgbaImage::from_fn(2, 3, |_, _| image::Rgba([255, 0, 0, 255]));
        buf.save(path).expect("write test PNG");
    }

    #[test]
    fn imageattach_reads_the_real_pixel_size_and_creates_an_image_entity() {
        let dir = std::env::temp_dir().join(format!("cadcraft-imageattach-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("swatch.png");
        write_test_png(&path);
        let mut s = Session::new();
        let r = s.execute("imageattach", &json!({ "path": path.to_string_lossy(), "at": [3, 4], "scale": 2 })).expect("imageattach succeeds");
        assert_eq!(r["width"], 2);
        assert_eq!(r["height"], 3);
        let h = cadcraft_doc::Handle::parse_hex(r["handle"].as_str().expect("handle")).expect("valid handle");
        let d = s.doc().expect("doc");
        let cadcraft_doc::EntityKind::Image(img) = &d.entity(h).expect("entity exists").kind else {
            panic!("expected an Image entity");
        };
        assert_eq!((img.insert.x, img.insert.y), (3.0, 4.0));
        assert_eq!((img.size.x, img.size.y), (2.0, 3.0));
        assert_eq!(img.u, Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(img.path, path.to_string_lossy());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imageattach_refuses_a_missing_file_without_panicking() {
        let mut s = Session::new();
        assert!(s.execute("imageattach", &json!({ "path": "no/such/file.png" })).is_err());
    }

    #[test]
    fn relative_selection_is_anchored_to_cwd_for_untitled_and_saved_documents() {
        let cwd = std::env::current_dir().unwrap();
        let name = format!("cadcraft-attach-relative-{}.png", std::process::id());
        let path = cwd.join(&name);
        write_test_png(&path);
        for saved in [false, true] {
            let mut s = Session::new();
            if saved {
                let origin = std::env::temp_dir().join("elsewhere/host.dxf");
                s.open_drawing(cadcraft_doc::Drawing::default(), "host", Some(origin.to_string_lossy().into_owned()));
            }
            s.execute("imageattach", &json!({"path": name})).unwrap();
            let e = s.doc().unwrap().model.iter().next().unwrap();
            let cadcraft_doc::EntityKind::Image(i) = &e.kind else { panic!("not image") };
            assert_eq!(Path::new(&i.path), path);
            let list = cadcraft_render::build(s.doc().unwrap(), &cadcraft_doc::Space::Model, &cadcraft_render::Options::default());
            assert!(list.prims.iter().any(|p| matches!(p.kind, cadcraft_render::Kind::Image { .. })));
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn decoder_limits_and_hostile_geometry_are_rejected_without_mutation() {
        let dir = std::env::temp_dir().join(format!("cadcraft-image-limits-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, w, h) in [("wide.png", 4097, 1), ("pixels.png", 2049, 2049)] {
            let path = dir.join(name);
            image::RgbaImage::new(w, h).save(&path).unwrap();
            let mut s = Session::new();
            let before = s.state().unwrap().doc.clone();
            let e = s.execute("imageattach", &json!({"path": path})).unwrap_err();
            assert!(matches!(e, crate::EngineError::BadParams { .. }));
            assert!(std::sync::Arc::ptr_eq(&before, &s.state().unwrap().doc));
        }
        let good = dir.join("good.png");
        write_test_png(&good);
        for params in [
            json!({"path": good, "at": ["NaN", 0]}),
            json!({"path": good, "scale": "NaN"}),
            json!({"path": good, "scale": 1e308}),
            json!({"path": good, "at": [1e308, 1e308], "scale": 1e308}),
        ] {
            let mut s = Session::new();
            let e = s.execute("imageattach", &params).unwrap_err();
            assert!(matches!(e, crate::EngineError::BadParams { .. }));
            assert_eq!(s.doc().unwrap().entity_count(), 0);
        }
        let too_big = dir.join("too-big.png");
        std::fs::File::create(&too_big).unwrap().set_len(16 * 1024 * 1024 + 1).unwrap();
        assert!(dimensions(too_big.to_str().unwrap()).unwrap_err().contains("limit"));
        let broken = dir.join("truncated.png");
        let mut bytes = std::fs::read(&good).unwrap();
        bytes.truncate(29);
        std::fs::write(&broken, bytes).unwrap();
        assert!(dimensions(broken.to_str().unwrap()).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn imageattach_refuses_a_non_positive_scale() {
        let mut s = Session::new();
        assert!(s.execute("imageattach", &json!({ "path": "x.png", "scale": 0 })).is_err());
        assert!(s.execute("imageattach", &json!({ "path": "x.png", "scale": -1 })).is_err());
    }
}
