//! CADCraft file formats: DXF/DWG read, SVG and SVGZ import, SVG/PNG/PDF export (plotting).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

/// What a DXF file holds that CADCraft doesn't model, kept and written back (#528).
mod dxf_raw;

/// Carries DWG entities'/objects' raw source bytes across the DWG↔DXF text bridge, so an
/// unchanged one writes back to DWG verbatim instead of the bridge losing it (#528/FF1).
mod dwg_native;

mod dxf_ext;
mod dxf_field;
mod dxf_image;
mod dxf_mleader;
mod dxf_mleader_style;
mod dxf_read;
mod dxf_table;
mod dxf_write;
mod dxf_write_r12;
mod dxf_xclip;
mod dxf_xref;
pub mod pdf;
pub mod plotter;
pub mod recovery;
pub mod svg;
mod svg_read;

/// Multilines and their styles (MLINE, MLINESTYLE).
mod dxf_mline;

use cadcraft_doc::{Drawing, Space};
use cadcraft_geom::Bounds2;

pub use cadcraft_dxf::Version;
pub use dxf_read::entity_from_groups;
pub use dxf_write::entity_groups;
pub use pdf::{PdfOptions, pdf, plot};

/// How a drawing is saved as DXF or DWG.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveOptions {
    /// The file version; `None` saves in the drawing's own version ([`save_version`]).
    pub version: Option<Version>,
    /// Binary instead of ASCII DXF (DXF only; DWG is always binary).
    pub binary: bool,
}

/// The version a drawing is saved in when none is asked for: the version of the file it was
/// read from (`$ACADVER`, the nearest one CADCraft writes), and 2018 for a new drawing.
pub fn save_version(d: &Drawing) -> Version {
    d.header.get("ACADVER").and_then(cadcraft_doc::HVal::as_str).and_then(Version::for_acadver).unwrap_or_default()
}

#[derive(Debug, thiserror::Error)]
pub enum IoError {
    #[error("{0}")]
    Format(String),
    #[error("unsupported file type `{0}`")]
    Unsupported(String),
}

pub type Result<T> = std::result::Result<T, IoError>;

fn ext(name: &str) -> String {
    std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Read a drawing; the format comes from the content (DXF ASCII/binary, DWG) or the name
/// (SVG and gzip-compressed SVGZ).
pub fn read(bytes: &[u8], name: &str) -> Result<Drawing> {
    let mut drawing = read_content(bytes, name)?;
    // A bare display name supplied with uploaded bytes is not a filesystem base directory.
    let path = std::path::Path::new(name);
    if path.is_absolute() || path.parent().is_some_and(|p| !p.as_os_str().is_empty()) {
        drawing.source_path = std::path::absolute(path).ok();
    }
    Ok(drawing)
}

fn read_content(bytes: &[u8], name: &str) -> Result<Drawing> {
    if cadcraft_dwg::is_dwg(bytes) {
        let (dxf, notes, native) = cadcraft_dwg::dwg_to_dxf_noted_native(bytes, cadcraft_dwg::Limits::DEFAULT).map_err(IoError::Format)?;
        let mut d = dxf_read::read(&dxf).map_err(|e| IoError::Format(format!("{e} (in the DXF converted from this DWG)")))?;
        d.read_notes = notes;
        dwg_native::read(&mut d, &native);
        return Ok(d);
    }
    match ext(name).as_str() {
        "svg" | "svgz" => svg_read::read(bytes),
        "dxf" | "" => dxf_read::read(bytes),
        e if bytes.len() > 4 => dxf_read::read(bytes).map_err(|_| IoError::Unsupported(e.to_string())),
        e => Err(IoError::Unsupported(e.to_string())),
    }
}

/// Write a drawing in the format chosen by the name's extension. Images (PNG, SVG, PDF) show
/// model space fitted to its extents. DXF and DWG are written in the drawing's version
/// ([`save_version`]), DXF as ASCII.
pub fn write(d: &Drawing, name: &str) -> Result<Vec<u8>> {
    write_framed(d, name, None)
}

/// Like [`write`], with the DXF/DWG version and binary DXF chosen by `opts`. Binary applies to
/// DXF only; asking for it with another format is an error.
pub fn write_with(d: &Drawing, name: &str, opts: &SaveOptions) -> Result<Vec<u8>> {
    let version = opts.version.unwrap_or_else(|| save_version(d));
    if matches!(ext(name).as_str(), "dxf" | "dwg" | "dwt" | "") {
        crate::dxf_xclip::check(d, version)?;
    }
    if ext(name) == "dwt" {
        return write_with(d, &format!("{name}.dwg"), opts);
    }
    match ext(name).as_str() {
        // R12 predates the AC1013 structure break (subclass markers, mandatory handles, the
        // OBJECTS/CLASSES sections) every other version shares, so it has its own writer rather
        // than a version gate inside `dxf_write` (see its module doc comment). Binary DXF is an
        // orthogonal concern (the group-code/value byte encoding, not the section/entity
        // structure), so the same `write_binary` encoder every other version uses wraps this
        // writer's logical R12 output when binary is asked for.
        "dxf" | "" if version == Version::R12 => {
            Ok(if opts.binary { dxf_write_r12::write_r12_binary(d) } else { dxf_write_r12::write_r12(d).into_bytes() })
        }
        "dxf" | "" => {
            let tags = dxf_write::tags(d, version);
            Ok(if opts.binary {
                cadcraft_dxf::write_binary(&tags, version.utf8())
            } else {
                cadcraft_dxf::write_ascii_as(&tags, version.utf8()).into_bytes()
            })
        }
        // The DWG bridge reads our R2000 DXF and writes the DWG at the version asked for. Without
        // one, at least 2004: R2000 DWG has no true colours, transparency, table styles or
        // gradients, so a drawing from an R2000 DXF doesn't lose them by default. R12 (AC1009)
        // DWG isn't implemented yet (CADCraft's R12 support is DXF-only so far): asking for it
        // is reported rather than silently written as some other version.
        "dwg" if !opts.binary && version == Version::R12 => {
            Err(IoError::Format("R12 (AC1009) DWG isn't implemented yet; save as R14 or later DWG, or as R12 DXF".into()))
        }
        "dwg" if !opts.binary => {
            let version = opts.version.unwrap_or_else(|| version.max(Version::R2004));
            let native = dwg_native::collect(d);
            cadcraft_dwg::dxf_to_dwg_as_native(dxf_write::dwg_bridge(d, version).as_bytes(), version.code(), &native).map_err(IoError::Format)
        }
        e if opts.binary => Err(IoError::Format(format!("binary output is for DXF files, not `{e}`"))),
        _ => write_framed(d, name, None),
    }
}

/// Like [`write`], but image formats (PNG, SVG, PDF) show `window` (a model-space rectangle in
/// drawing units, centred and scaled to fit the image without distortion) instead of the
/// extents. Formats that are not images (DXF, DWG) ignore the window. The window is checked with
/// [`check_window`].
pub fn write_framed(d: &Drawing, name: &str, window: Option<Bounds2>) -> Result<Vec<u8>> {
    // A drawing template (.dwt) is DWG content.
    if ext(name) == "dwt" {
        return write_framed(d, &format!("{name}.dwg"), None);
    }
    if let Some(w) = &window
        && is_image(name)
    {
        check_window(w)?;
    }
    match ext(name).as_str() {
        "dxf" | "" | "dwg" => write_with(d, name, &SaveOptions::default()),
        "svg" => Ok(svg::export_window(d, &Space::Model, window).into_bytes()),
        "png" => png_framed(d, &Space::Model, 2400, 1600, window),
        "pdf" => pdf::pdf(d, &Space::Model, &PdfOptions { compress: true, window, ..PdfOptions::default() }),
        e => Err(IoError::Unsupported(e.to_string())),
    }
}

/// Whether `name` is written as an image (PNG, SVG, PDF), i.e. whether framing applies to it.
pub fn is_image(name: &str) -> bool {
    matches!(ext(name).as_str(), "png" | "svg" | "pdf")
}

/// Largest coordinate magnitude accepted in an export window.
pub const MAX_WINDOW_COORD: f64 = 1.0e12;

/// Validate an export window: finite corners within ±[`MAX_WINDOW_COORD`], and a width and height
/// that are positive and not vanishingly small next to the coordinates (at least 1e-9 of the
/// largest coordinate magnitude, and at least 1e-9 drawing units).
pub fn check_window(w: &Bounds2) -> Result<()> {
    let coords = [w.min.x, w.min.y, w.max.x, w.max.y];
    if coords.iter().any(|c| !c.is_finite()) {
        return Err(IoError::Format("export window: coordinates must be finite numbers".into()));
    }
    let mag = coords.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if mag > MAX_WINDOW_COORD {
        return Err(IoError::Format(format!("export window: coordinates must lie within ±{MAX_WINDOW_COORD:e}")));
    }
    let min_side = mag.max(1.0) * 1e-9;
    let (width, height) = (w.max.x - w.min.x, w.max.y - w.min.y);
    if !(width >= min_side && height >= min_side) {
        return Err(IoError::Format(format!("export window: width and height must be positive (got {width} x {height})")));
    }
    Ok(())
}

/// Render a space to PNG, fitted to its extents.
pub fn png(d: &Drawing, space: &Space, width: u32, height: u32) -> Result<Vec<u8>> {
    png_framed(d, space, width, height, None)
}

/// Render a space to PNG showing `window` (centred, fitted without margin), or fitted to its
/// extents (5% margin) when `window` is `None`. Objects are drawn with their transparency, as on
/// screen.
pub fn png_framed(d: &Drawing, space: &Space, width: u32, height: u32, window: Option<Bounds2>) -> Result<Vec<u8>> {
    let list = cadcraft_render::build(d, space, &cadcraft_render::Options { transparency: true, ..cadcraft_render::Options::default() });
    let view = png_view(&list.bounds, width, height, window);
    cadcraft_render::raster::render_png(&list, &view, &cadcraft_render::raster::RasterOptions::default())
        .ok_or_else(|| IoError::Format("render failed".into()))
}

/// The raster view a PNG export uses.
pub fn png_view(extents: &Bounds2, width: u32, height: u32, window: Option<Bounds2>) -> cadcraft_render::raster::View {
    match window {
        Some(w) => cadcraft_render::raster::View::fit(&w, width, height, 0.0),
        None => cadcraft_render::raster::View::fit(extents, width, height, 0.05),
    }
}

pub fn read_dxf(bytes: &[u8]) -> Result<Drawing> {
    dxf_read::read(bytes)
}
/// The drawing as R2000 ASCII DXF, whatever its own version ([`write_with`] chooses one).
///
/// This legacy low-level serializer is infallible and **does not validate save
/// admission**. It cannot reject unsupported/invalid XCLIP through its `String`
/// return type: inversion is omitted and other invalid clipping has no persistence
/// guarantee. Use [`write_with`]
/// (R2000 options for the same encoding) or [`write`] for checked user-facing saves.
/// Those APIs reject unsupported clipping before producing output.
pub fn write_dxf(d: &Drawing) -> String {
    dxf_write::write(d)
}

/// Regions, written as closed polylines.
mod dxf_region;

/// Box3d/BoxUnion solids, written as 3DFACEs + CADCRAFT xdata.
mod dxf_box3d;
/// Cone3d solids, written as a base-circle CIRCLE + CADCRAFT xdata (same shape as Cylinder3d).
mod dxf_cone3d;
/// Cylinder3d solids, written as a base-circle CIRCLE + CADCRAFT xdata.
mod dxf_cylinder3d;
/// Mesh3d solids (the CSG boolean's own result kind), written as 3DFACE-per-triangle +
/// chunked-JSON CADCRAFT xdata carrying the exact mesh.
mod dxf_mesh3d;
/// Polysolid3d solids, written as a path-centreline LWPOLYLINE (PSOLWIDTH carried natively via
/// the LWPOLYLINE const-width field) + CADCRAFT xdata.
mod dxf_polysolid3d;
/// Pyramid3d solids, written as a closed base-polygon LWPOLYLINE + CADCRAFT xdata (the real N-
/// sided footprint, unlike the circular primitives above).
mod dxf_pyramid3d;
/// Sphere3d solids, written as an equator-circle CIRCLE + CADCRAFT xdata.
mod dxf_sphere3d;
/// Torus3d solids, written as an outer-edge-circle CIRCLE + CADCRAFT xdata (same shape as Cone3d).
mod dxf_torus3d;
/// Wedge3d solids, written as a base-rectangle 3DFACE + CADCRAFT xdata (same footprint as Box3d).
mod dxf_wedge3d;

#[cfg(test)]
mod tests;
