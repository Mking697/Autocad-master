//! Bounded, shared raster resources and affine placements. Only PNG and JPEG are accepted.
use crate::{Builder, Ctx, Ink, Kind};
use cadcraft_geom::Vec2;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, OnceLock};

pub const MAX_ENCODED_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_PIXELS: u64 = 4 * 1024 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const MAX_CACHE_BYTES: usize = 128 * 1024 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const MAX_RESOURCES: usize = 128;
const MAX_INSTANCES: usize = 65_536;

/// Straight-alpha sRGB, row-major, top row first. Constructed only by the bounded decoder.
#[derive(Debug)]
pub struct RasterImage {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    rgba: Vec<u8>,
}
impl RasterImage {
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    /// A portable lossless representation for document exporters.
    pub fn png(&self) -> Option<Vec<u8>> {
        use ::image::ImageEncoder;
        let mut out = Vec::new();
        ::image::codecs::png::PngEncoder::new(&mut out).write_image(&self.rgba, self.width, self.height, ::image::ExtendedColorType::Rgba8).ok()?;
        Some(out)
    }
}

/// UV (0,0) is the top-left; U/V span the whole image, not one pixel.
#[derive(Clone, Debug)]
pub struct ImageInstance {
    pub pixels: Arc<RasterImage>,
    pub origin: Vec2,
    pub u: Vec2,
    pub v: Vec2,
}
impl ImageInstance {
    pub fn uv(&self, point: Vec2) -> Option<Vec2> {
        let det = self.u.cross(self.v);
        if !det.is_finite() || det.abs() < 1e-20 {
            return None;
        }
        let p = point - self.origin;
        let uv = Vec2::new(p.cross(self.v) / det, self.u.cross(p) / det);
        uv.is_finite().then_some(uv)
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(PartialEq)]
struct Key {
    path: std::path::PathBuf,
    len: u64,
    modified: Option<std::time::SystemTime>,
    adjust: [u8; 4],
}
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Cache {
    entries: Vec<(Key, Arc<RasterImage>)>,
    next: u64,
}
#[cfg(not(target_arch = "wasm32"))]
static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
fn load(i: &cadcraft_doc::Image, d: &cadcraft_doc::Drawing) -> Option<Arc<RasterImage>> {
    use std::io::Read;
    if i.path.len() > 32_768 {
        return None;
    }
    let path = craft_docpath::resolve_absolute(i.path.trim(), d.source_path.as_deref()).ok()?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(&path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_ENCODED_BYTES {
        return None;
    }
    let key = Key {
        path,
        len: meta.len(),
        modified: meta.modified().ok(),
        adjust: [i.brightness.min(100), i.contrast.min(100), i.fade.min(100), u8::from(i.display & 8 != 0)],
    };
    // Serialize admission and decoding: parallel display-list chunks cannot exceed the shared
    // live-resource budget. Pinned resources are never evicted to make room for more resources.
    let mut cache = CACHE.get_or_init(|| Mutex::new(Cache::default())).lock().ok()?;
    if let Some((_, data)) = cache.entries.iter().find(|(k, _)| *k == key) {
        return Some(data.clone());
    }
    cache.entries.retain(|(_, data)| Arc::strong_count(data) > 1);
    let bytes: usize = cache.entries.iter().map(|(_, p)| p.rgba.len()).sum();
    if cache.entries.len() >= MAX_RESOURCES || bytes > MAX_CACHE_BYTES.saturating_sub((MAX_PIXELS * 4) as usize) {
        return None;
    }
    let mut encoded = Vec::new();
    file.take(MAX_ENCODED_BYTES + 1).read_to_end(&mut encoded).ok()?;
    if encoded.len() as u64 > MAX_ENCODED_BYTES {
        return None;
    }
    let format = ::image::guess_format(&encoded).ok()?;
    if !matches!(format, ::image::ImageFormat::Png | ::image::ImageFormat::Jpeg) {
        return None;
    }
    let mut reader = ::image::ImageReader::with_format(std::io::Cursor::new(encoded), format);
    let mut limits = ::image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    use ::image::ImageDecoder;
    let decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let mut rgba = ::image::DynamicImage::from_decoder(decoder).ok()?.into_rgba8().into_raw();
    let [brightness, contrast, fade, transparent] = key.adjust;
    for [r, g, b, a] in rgba.as_chunks_mut::<4>().0 {
        for channel in [r, g, b] {
            let value =
                ((f64::from(*channel) - 127.5) * (f64::from(contrast) / 50.0) + 127.5 + (f64::from(brightness) - 50.0) * 2.55).clamp(0.0, 255.0);
            *channel = (value + (255.0 - value) * f64::from(fade) / 100.0).round() as u8;
        }
        if transparent == 0 {
            *a = 255;
        }
    }
    cache.next = cache.next.wrapping_add(1);
    let data = Arc::new(RasterImage { id: cache.next, width, height, rgba });
    cache.entries.push((key, data.clone()));
    Some(data)
}

#[cfg(target_arch = "wasm32")]
fn load(_i: &cadcraft_doc::Image, _d: &cadcraft_doc::Drawing) -> Option<Arc<RasterImage>> {
    None
}

pub(super) fn draw(b: &mut Builder<'_>, ctx: &Ctx<'_>, i: &cadcraft_doc::Image, rgb: Ink, lw: f32) {
    if !i.size.is_finite() || i.size.x <= 0.0 || i.size.y <= 0.0 {
        return;
    }
    let o = i.insert.xy();
    let u = i.u.xy() * i.size.x;
    let v = i.v.xy() * i.size.y;
    let corners = [o, o + u, o + u + v, o + v, o];
    if corners.iter().any(|p| !p.is_finite() || !ctx.xf.apply(*p).is_finite()) {
        return;
    }
    let origin = ctx.xf.apply(o + v);
    let wu = ctx.xf.apply(o + v + u) - origin;
    let wv = ctx.xf.apply(o) - origin;
    if wu.cross(wv).abs() < 1e-20 || !wu.cross(wv).is_finite() {
        return;
    }
    let show = i.display & 1 != 0 && (i.display & 2 != 0 || (wu.y.abs() < 1e-10 && wv.x.abs() < 1e-10));
    let data = if show && b.image_budget.load(std::sync::atomic::Ordering::Relaxed) < MAX_INSTANCES { load(i, ctx.d) } else { None };
    let mut boundary = corners.to_vec();
    let mut triangles = vec![corners[0], corners[1], corners[2], corners[0], corners[2], corners[3]];
    if i.clipping && i.display & 4 != 0 && !i.clip.is_empty() {
        if i.clip.len() > 4096 {
            return;
        }
        let points = match i.clip.as_slice() {
            [a, z] => vec![*a, Vec2::new(z.x, a.y), *z, Vec2::new(a.x, z.y)],
            p => p.to_vec(),
        };
        boundary = points.iter().map(|p| o + u * (p.x / i.size.x) + v * (1.0 - p.y / i.size.y)).collect();
        let Some(poly) = crate::clip::PolyClip::new(&boundary) else {
            return;
        };
        triangles = poly.clip_triangles(&triangles);
        if let Some(first) = boundary.first().copied() {
            boundary.push(first);
        }
    }
    let data = data.filter(|_| !triangles.is_empty() && admit(&b.image_budget));
    let loaded = data.is_some();
    if let Some(pixels) = data {
        let instance = b.list.images.len() as u32;
        b.list.images.push(ImageInstance { pixels, origin, u: wu, v: wv });
        let at = b.list.prims.len();
        b.tris(ctx, rgb, &triangles);
        if let Some(p) = b.list.prims.get_mut(at) {
            p.kind = Kind::Image { instance };
        }
    }
    let frame = ctx.d.header.i64("IMAGEFRAME", 1);
    if frame != 0 && (!b.plotting || frame == 1) {
        b.polyline(ctx, rgb, lw, &boundary);
    }
    if show && !loaded && !triangles.is_empty() {
        // Missing/refused/corrupt images retain a visible, selectable diagnostic, even with frames off.
        b.polyline(ctx, rgb, lw, &corners);
        b.polyline(ctx, rgb, lw, &[corners[0], corners[2]]);
        b.polyline(ctx, rgb, lw, &[corners[1], corners[3]]);
    }
}

/// Atomically admit one placement across every temporary builder of a display-list build.
fn admit(budget: &std::sync::atomic::AtomicUsize) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let mut n = budget.load(Relaxed);
    while n < MAX_INSTANCES {
        match budget.compare_exchange_weak(n, n + 1, Relaxed, Relaxed) {
            Ok(_) => return true,
            Err(actual) => n = actual,
        }
    }
    false
}

/// Rebase an image primitive while merging independently built lists. Geometry already carries
/// the complete block/viewport transform; its affine placement must travel with it unchanged.
pub(crate) fn rebase(dst: &mut crate::DisplayList, src: &crate::DisplayList, p: &crate::DPrim) -> Option<Kind> {
    let Kind::Image { instance } = p.kind else { return Some(p.kind) };
    if dst.images.len() >= MAX_INSTANCES {
        return None;
    }
    let data = src.images.get(instance as usize)?.clone();
    let instance = u32::try_from(dst.images.len()).ok()?;
    dst.images.push(data);
    Some(Kind::Image { instance })
}

#[cfg(test)]
mod budget_tests {
    use super::*;

    #[test]
    fn parallel_builders_share_a_strict_image_placement_budget() {
        let budget = std::sync::atomic::AtomicUsize::new(MAX_INSTANCES - 1);
        let admitted = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    if admit(&budget) {
                        admitted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(admitted.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert_eq!(budget.load(std::sync::atomic::Ordering::Relaxed), MAX_INSTANCES);
        assert!(!admit(&budget));
    }
}
