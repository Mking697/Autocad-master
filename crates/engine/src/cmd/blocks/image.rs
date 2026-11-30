//! IMAGEATTACH: attach a raster image file (PNG/JPEG) as an IMAGE entity.
//!
//! Only the file's pixel dimensions are read here (a cheap header peek, not a full decode) so the
//! entity's `size` and its U/V pixel vectors come out at the image's real aspect ratio; the pixels
//! themselves are not loaded or displayed yet (see `docs/file-format-parity.md`'s "Raster images
//! attach" row — FF10's display/canvas half is a separate, larger slice). Reading the file from
//! disk only happens natively: the web build has no local file system, matching XATTACH's own
//! `cfg!(target_arch = "wasm32")` boundary in `xref/load.rs`.

use std::path::Path;

use cadcraft_doc::Image;
use cadcraft_geom::{Vec2, Vec3};
use serde_json::{Value, json};

use crate::cmd::{CommandSpec, bad, f64_or, point_param, str_param};
use crate::{Result, Session};

/// Largest image file IMAGEATTACH will read (native only).
#[cfg(not(target_arch = "wasm32"))]
const MAX_IMAGE_BYTES: u64 = 64 << 20;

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
        let meta = std::fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
        if meta.len() > MAX_IMAGE_BYTES {
            return Err(format!("{path}: file is too large ({} bytes)", meta.len()));
        }
        let reader = image::ImageReader::open(path).map_err(|e| format!("{path}: {e}"))?;
        let reader = reader.with_guessed_format().map_err(|e| format!("{path}: {e}"))?;
        reader.into_dimensions().map_err(|e| format!("{path}: not a readable image ({e})"))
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
    let at = point_param(p, "at").unwrap_or(Vec2::ZERO);
    let scale = f64_or(p, "scale", 1.0);
    if !(scale.is_finite() && scale > 0.0) {
        return Err(bad(cmd, "`scale` must be a positive number"));
    }
    let (w, h) = dimensions(&path).map_err(|e| bad(cmd, e))?;
    if w == 0 || h == 0 {
        return Err(bad(cmd, format!("{path}: the image has no pixels")));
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
    fn imageattach_refuses_a_non_positive_scale() {
        let mut s = Session::new();
        assert!(s.execute("imageattach", &json!({ "path": "x.png", "scale": 0 })).is_err());
        assert!(s.execute("imageattach", &json!({ "path": "x.png", "scale": -1 })).is_err());
    }
}
