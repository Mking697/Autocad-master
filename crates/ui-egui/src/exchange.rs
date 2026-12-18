//! EXPORT, IMPORT, PUBLISH and PREVIEW from a menu, the tool bar or the command line: the first
//! three ask for a file, PREVIEW shows the plot in a window. Calls with parameters (scripts, the
//! control channel, MCP) never get here and never open a dialog: they run the engine commands.

use std::sync::atomic::{AtomicU32, Ordering};

use egui::TextureHandle;
use serde_json::{Value, json};

use crate::CadApp;

/// Bumped each time PREVIEW is started, so the window renders the drawing as it is now.
static PREVIEW_GEN: AtomicU32 = AtomicU32::new(0);

/// Handle a typed or menu-invoked file exchange command (`id` may be an alias).
pub fn route(app: &mut CadApp, id: &str) -> Result<Value, String> {
    let title = app.session.state().map(|s| s.title.clone()).unwrap_or_default();
    let stem = std::path::Path::new(&title).file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty());
    let stem = stem.unwrap_or_else(|| "Drawing".into());
    match id {
        "preview" | "pre" => {
            PREVIEW_GEN.fetch_add(1, Ordering::Relaxed);
            app.ui.dialog = Some("preview".into());
            Ok(Value::Null)
        }
        "import" | "imp" => {
            let Some(pick) = app.services.pick_open.as_ref() else { return no_picker(app, "IMPORT", r#"import {"path": "parts.dxf"}"#) };
            match pick() {
                Some(path) => app.run("import", json!({ "path": path })),
                None => Ok(Value::Null),
            }
        }
        "publish" => {
            let Some(pick) = app.services.pick_save.as_ref() else { return no_picker(app, "PUBLISH", "publish {}") };
            match pick(&format!("{stem}.pdf")) {
                Some(path) => app.run("publish", json!({ "path": path })),
                None => Ok(Value::Null),
            }
        }
        _ => {
            let Some(pick) = app.services.pick_save.as_ref() else { return no_picker(app, "EXPORT", r#"export {"format": "svg"}"#) };
            match pick(&format!("{stem}.svg")) {
                Some(path) => app.run("export", json!({ "path": path })),
                None => Ok(Value::Null),
            }
        }
    }
}

fn no_picker(app: &mut CadApp, name: &str, example: &str) -> Result<Value, String> {
    let msg = format!("{name}: there is no file dialog here; run it with parameters, e.g. {example}");
    app.session.echo(msg.clone());
    Err(msg)
}

#[derive(Clone)]
struct Preview {
    generation: u32,
    shown: Result<(TextureHandle, String), String>,
    view: Option<PreviewView>,
}

/// A preview the Plot dialog asked for: its PLOT parameters (PNG output) and a caption.
#[derive(Clone)]
struct FromPlot {
    params: Value,
    info: String,
}

const FROM_PLOT: &str = "cc_plot_preview_from_plot";
const VIEWPORT: egui::Vec2 = egui::vec2(760.0, 540.0);

/// Screen-space navigation only: never changes a plot parameter or re-renders the page.
#[derive(Clone, Copy, Debug)]
struct PreviewView {
    zoom: f32,
    pan: egui::Vec2,
}

impl PreviewView {
    fn dimensions(page: egui::Vec2) -> egui::Vec2 {
        if page.x.is_finite() && page.y.is_finite() && page.x > 0.0 && page.y > 0.0 && page.x <= 8192.0 && page.y <= 8192.0 {
            page
        } else {
            egui::Vec2::splat(1.0)
        }
    }

    fn fit(page: egui::Vec2, canvas: egui::Rect) -> Self {
        let page = Self::dimensions(page);
        let canvas_size = canvas.size();
        let zoom = if canvas_size.x.is_finite() && canvas_size.y.is_finite() && canvas_size.x > 0.0 && canvas_size.y > 0.0 {
            (canvas_size.x / page.x).min(canvas_size.y / page.y).min(1.0)
        } else {
            1.0
        };
        Self { zoom, pan: egui::Vec2::ZERO }
    }

    fn reset(&mut self, page: egui::Vec2, canvas: egui::Rect) {
        *self = Self::fit(page, canvas);
    }

    fn page_rect(self, page: egui::Vec2, canvas: egui::Rect) -> egui::Rect {
        let size = Self::dimensions(page) * self.zoom;
        egui::Rect::from_center_size(canvas.center() + self.pan, size)
    }

    fn clamp_pan(&mut self, page: egui::Vec2, canvas: egui::Rect) {
        let size = Self::dimensions(page) * self.zoom;
        let extent = (canvas.size() + size) * 0.5 - egui::Vec2::splat(32.0);
        self.pan.x = self.pan.x.clamp(-extent.x.max(0.0), extent.x.max(0.0));
        self.pan.y = self.pan.y.clamp(-extent.y.max(0.0), extent.y.max(0.0));
    }

    fn zoom_at(&mut self, factor: f32, anchor: egui::Pos2, page: egui::Vec2, canvas: egui::Rect) {
        if !factor.is_finite() || factor <= 0.0 || !anchor.is_finite() {
            return;
        }
        let max_zoom = (16384.0 / Self::dimensions(page).max_elem()).min(16.0);
        let next = (self.zoom * factor).clamp(0.01, max_zoom);
        let ratio = next / self.zoom;
        self.pan += (anchor - canvas.center() - self.pan) * (1.0 - ratio);
        self.zoom = next;
        self.clamp_pan(page, canvas);
    }

    fn pan_by(&mut self, delta: egui::Vec2, page: egui::Vec2, canvas: egui::Rect) {
        if delta.is_finite() {
            self.pan += delta;
            self.clamp_pan(page, canvas);
        }
    }
}

/// Show the Plot dialog's settings as they plot (PLOT with `params`, a PNG); Print... and Close
/// return to the dialog.
pub(crate) fn preview_plot(app: &mut CadApp, ctx: &egui::Context, params: Value, info: String) {
    PREVIEW_GEN.fetch_add(1, Ordering::Relaxed);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(FROM_PLOT), FromPlot { params, info }));
    app.ui.dialog = Some("preview".into());
}

/// Decode a bounded PNG before handing its RGBA buffer to egui/GPU allocation.
fn preview_texture(ctx: &egui::Context, png: &[u8]) -> Result<TextureHandle, String> {
    if png.len() > 64 * 1024 * 1024 {
        return Err("the preview image is too large".into());
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let (w, h) = reader.into_dimensions().map_err(|e| e.to_string())?;
    let pixels = u64::from(w) * u64::from(h);
    if w == 0 || h == 0 || pixels > 16_000_000 {
        return Err("the preview image dimensions are invalid or too large".into());
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Ok(ctx.load_texture("plot-preview", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR))
}

/// Render the plot preview of the current layout (or model), or of the Plot dialog's settings,
/// as a texture.
fn render(app: &mut CadApp, ctx: &egui::Context) -> Result<(TextureHandle, String), String> {
    if let Some(f) = ctx.data(|d| d.get_temp::<FromPlot>(egui::Id::unique(FROM_PLOT))) {
        let r = app.session.execute("plot", &f.params).map_err(|e| e.to_string())?;
        let png = r["data"].as_str().and_then(cadcraft_engine::cmd::file::base64_decode).ok_or("the preview has no image")?;
        let tex = preview_texture(ctx, &png)?;
        return Ok((tex, f.info));
    }
    let r = app.session.execute("preview", &json!({ "width": 1600 })).map_err(|e| e.to_string())?;
    let png = r["data"].as_str().and_then(cadcraft_engine::cmd::file::base64_decode).ok_or("the preview has no image")?;
    let tex = preview_texture(ctx, &png)?;
    let mut info = format!("{} · {}", r["layout"].as_str().unwrap_or(""), r["paper"].as_str().unwrap_or(""));
    if r["landscape"].as_bool() == Some(true) {
        info.push_str(" · landscape");
    }
    Ok((tex, info))
}

/// The Plot Preview window: the sheet as it plots, with Print and Close.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let id = egui::Id::unique("cc_plot_preview");
    let generation = PREVIEW_GEN.load(Ordering::Relaxed);
    let cached = ctx.data(|d| d.get_temp::<Preview>(id)).filter(|p| p.generation == generation);
    let mut preview = match cached {
        Some(p) => p,
        None => Preview { generation, shown: render(app, ctx), view: None },
    };
    let (mut close, mut print) = (false, false);
    egui::Window::new("Plot Preview").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        match &preview.shown {
            Ok((tex, info)) => {
                ui.label(info);
                let page = tex.size_vec2();
                let (canvas, response) = ui.allocate_exact_size(VIEWPORT, egui::Sense::drag());
                let view = preview.view.get_or_insert_with(|| PreviewView::fit(page, canvas));
                // A clipped page, not a rescaled raster: zooming preserves the plot's detail.
                if response.dragged() {
                    view.pan_by(response.drag_delta(), page, canvas);
                }
                let hover = response.hover_pos();
                if let Some(anchor) = hover {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll.is_finite() && scroll != 0.0 {
                        view.zoom_at((scroll / 240.0).exp(), anchor, page, canvas);
                    }
                }
                ui.painter().rect_filled(canvas, 0.0, ui.visuals().extreme_bg_color);
                ui.painter().with_clip_rect(canvas).image(
                    tex.id(),
                    view.page_rect(page, canvas),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                ui.horizontal(|ui| {
                    let center = canvas.center();
                    if ui.button("Zoom in").clicked() {
                        view.zoom_at(1.25, center, page, canvas);
                    }
                    if ui.button("Zoom out").clicked() {
                        view.zoom_at(0.8, center, page, canvas);
                    }
                    if ui.button("Fit page").clicked() {
                        view.reset(page, canvas);
                    }
                    ui.label("Drag to pan · Scroll to zoom");
                });
                if ctx.input(|i| i.key_pressed(egui::Key::Num0)) {
                    view.reset(page, canvas);
                }
            }
            Err(e) => {
                ui.label(e);
            }
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            print = ui.button("Print...").clicked();
            close = ui.button("Close").clicked();
        });
    });
    if *open {
        ctx.data_mut(|d| d.insert_temp(id, preview));
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close || print {
        *open = false;
    }
    let from_plot = ctx.data(|d| d.get_temp::<FromPlot>(egui::Id::unique(FROM_PLOT))).is_some();
    if !*open {
        ctx.data_mut(|d| {
            d.remove::<Preview>(id);
            d.remove::<FromPlot>(egui::Id::unique(FROM_PLOT));
        });
    }
    if from_plot && !*open {
        // Back to the Plot dialog with its settings; Print... plots them.
        crate::managers::set_flag(ctx, crate::managers::PLOT_NOW, print);
        app.ui.dialog = Some("plot".into());
    } else if print {
        app.start("plot");
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    static PREVIEW_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

    use cadcraft_engine::Session;
    use serde_json::json;

    use crate::{CadApp, Services};

    /// An app whose file dialogs record what they were asked and cancel.
    fn app() -> (CadApp, Rc<RefCell<Vec<String>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let (a, b) = (asked.clone(), asked.clone());
        let services = Services {
            pick_open: Some(Box::new(move || {
                a.borrow_mut().push("open".into());
                None
            })),
            pick_save: Some(Box::new(move |name: &str| {
                b.borrow_mut().push(name.to_string());
                None
            })),
            ..Services::default()
        };
        (CadApp::new(Session::new(), services), asked)
    }

    #[test]
    fn preview_view_fit_zoom_anchor_pan_and_reset() {
        let page = egui::vec2(1600.0, 800.0);
        let canvas = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(760.0, 540.0));
        let mut view = super::PreviewView::fit(page, canvas);
        let fit = view.page_rect(page, canvas);
        assert!((fit.width() - 760.0).abs() < 0.01);
        assert!(canvas.contains(fit.center()));
        let anchor = egui::pos2(220.0, 180.0);
        let before = (anchor - fit.min) / fit.width();
        view.zoom_at(2.0, anchor, page, canvas);
        let after = view.page_rect(page, canvas);
        assert!(((anchor - after.min) / after.width() - before).length() < 0.001);
        view.pan_by(egui::vec2(45.0, -30.0), page, canvas);
        assert!((view.page_rect(page, canvas).min - after.min - egui::vec2(45.0, -30.0)).length() < 0.01);
        view.reset(page, canvas);
        assert_eq!(view.page_rect(page, canvas), fit);
    }

    #[test]
    fn preview_view_rejects_hostile_dimensions_and_bounds_zoom_and_pan() {
        let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 540.0));
        for page in [egui::vec2(0.0, 1.0), egui::vec2(f32::NAN, 4.0), egui::vec2(f32::MAX, f32::MAX)] {
            assert!(super::PreviewView::fit(page, canvas).page_rect(page, canvas).is_finite());
        }
        let page = egui::vec2(1600.0, 1000.0);
        let mut view = super::PreviewView::fit(page, canvas);
        view.zoom_at(f32::INFINITY, egui::pos2(200.0, 200.0), page, canvas);
        view.zoom_at(1e30, egui::pos2(200.0, 200.0), page, canvas);
        assert!(view.page_rect(page, canvas).width() <= 16384.0);
        view.pan_by(egui::vec2(1e30, -1e30), page, canvas);
        let r = view.page_rect(page, canvas);
        assert!(r.is_finite());
        assert!(r.left() <= canvas.right() - 32.0 && r.right() >= canvas.left() + 32.0);
        assert!(r.top() <= canvas.bottom() - 32.0 && r.bottom() >= canvas.top() + 32.0);
    }

    #[test]
    fn preview_texture_rejects_malformed_png_and_accepts_bounded_page() {
        let ctx = egui::Context::default();
        assert!(super::preview_texture(&ctx, b"not a PNG").is_err());
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(2, 3).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let tex = super::preview_texture(&ctx, png.get_ref()).unwrap();
        assert_eq!(tex.size(), [2, 3]);
    }

    #[test]
    fn preview_controls_change_only_view_and_close_restores_plot_dialog() {
        let _preview_guard = PREVIEW_TEST_MUTEX.lock().unwrap();
        use egui_kittest::kittest::Queryable;
        let (mut app, asked) = app();
        app.ui.dialog = Some("preview".into());
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(980.0, 800.0)).build_ui_state(
            |ui, state: &mut (CadApp, bool)| {
                if !state.1 {
                    return;
                }
                let ctx = ui.ctx();
                let id = egui::Id::unique("cc_plot_preview");
                if ctx.data(|d| d.get_temp::<super::Preview>(id)).is_none() {
                    let tex = ctx.load_texture(
                        "f14-test",
                        egui::ColorImage::new([100, 80], vec![egui::Color32::WHITE; 8000]),
                        egui::TextureOptions::LINEAR,
                    );
                    ctx.data_mut(|d| {
                        d.insert_temp(
                            id,
                            super::Preview {
                                generation: super::PREVIEW_GEN.load(std::sync::atomic::Ordering::Relaxed),
                                shown: Ok((tex, "Selected sheet".into())),
                                view: None,
                            },
                        );
                        d.insert_temp(
                            egui::Id::unique(super::FROM_PLOT),
                            super::FromPlot { params: json!({"output":"png", "scale": 2.0}), info: "Selected sheet".into() },
                        );
                    });
                }
                let mut open = true;
                super::dialog(&mut state.0, ctx, &mut open);
                state.1 = open;
            },
            (app, true),
        );
        h.run_steps(4);
        let id = egui::Id::unique("cc_plot_preview");
        let fit = h.ctx.data(|d| d.get_temp::<super::Preview>(id)).unwrap().view.unwrap().zoom;
        h.get_by_label("Zoom in").click();
        h.run_steps(2);
        assert!(h.ctx.data(|d| d.get_temp::<super::Preview>(id)).unwrap().view.unwrap().zoom > fit);
        assert_eq!(h.ctx.data(|d| d.get_temp::<super::FromPlot>(egui::Id::unique(super::FROM_PLOT))).unwrap().params["scale"], json!(2.0));
        h.get_by_label("Fit page").click();
        h.run_steps(2);
        assert_eq!(h.ctx.data(|d| d.get_temp::<super::Preview>(id)).unwrap().view.unwrap().zoom, fit);
        h.get_by_label("Close").click();
        h.run_steps(2);
        assert!(!h.state().1);
        assert_eq!(h.state().0.ui.dialog.as_deref(), Some("plot"));
        assert!(h.ctx.data(|d| d.get_temp::<super::Preview>(id)).is_none());

        // Reopen with the same selected settings; Print asks the Plot dialog to use them.
        h.state_mut().0.ui.dialog = Some("preview".into());
        h.state_mut().1 = true;
        h.run_steps(4);
        h.get_by_label("Print...").click();
        h.run_steps(2);
        assert_eq!(h.state().0.ui.dialog.as_deref(), Some("plot"));
        let ctx = h.ctx.clone();
        let mut open = true;
        crate::managers::dialog(&mut h.state_mut().0, &ctx, "plot", &mut open);
        assert_eq!(asked.borrow().len(), 1, "Print... should request the selected plot output exactly once");
    }

    #[test]
    fn typed_and_menu_commands_ask_json_calls_never_do() {
        let _preview_guard = PREVIEW_TEST_MUTEX.lock().unwrap();
        let (mut app, asked) = app();
        app.start("export");
        app.start("imp");
        assert_eq!(*asked.borrow(), ["Drawing1.svg", "open"]);
        assert!(app.ui.dialog.is_none());
        app.cmdline("pre");
        assert_eq!(app.ui.dialog.as_deref(), Some("preview"));
        app.ui.dialog = None;
        app.start("preview");
        assert_eq!(app.ui.dialog.as_deref(), Some("preview"));
        app.ui.dialog = None;
        // Typed or chosen from a menu: PUBLISH opens the Publish dialog (sheet list), which asks
        // for a file only on its own OK (see `managers::publish_dialog_tests`).
        app.cmdline("PUBLISH");
        assert_eq!(app.ui.dialog.as_deref(), Some("publish"));
        app.ui.dialog = None;

        let _ = app.run("export", json!({ "format": "svg" }));
        let _ = app.run("import", json!({}));
        let _ = app.run("publish", json!({ "layouts": [] }));
        let r = app.run("preview", json!({ "width": 64 })).unwrap();
        assert!(r["data"].is_string());
        assert_eq!(asked.borrow().len(), 2, "JSON calls never open a file dialog");
        assert!(app.ui.dialog.is_none(), "nor the preview window");

        let e = app.run("share", json!({})).unwrap_err();
        assert!(e.contains("not available yet"), "{e}");
    }
}
