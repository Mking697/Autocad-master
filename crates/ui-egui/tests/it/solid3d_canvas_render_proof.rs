//! Proof (per `plan/STATUS.md`'s Sprint31 "next candidates") that CADCraft's *existing* 2D
//! canvas pipeline already renders Phase 3's three solid primitives — [`cadcraft_doc::Box3d`],
//! [`cadcraft_doc::Cylinder3d`], [`cadcraft_doc::Sphere3d`] — and their [`cadcraft_doc::BoxUnion`]
//! boolean result as real, visible top-down footprints, with zero rendering-pipeline code
//! changes. `EntityKind::prims()` (`crates/doc/src/entity.rs`) already emits a `Prim::Fill`
//! rectangle for `Box3d`, `Prim::Seg` outlines for `BoxUnion`, and `Prim::Circle` for
//! `Cylinder3d`/`Sphere3d`; `cadcraft_render::lib.rs`'s per-entity dispatch has no explicit arm
//! for any of the four kinds, so they fall through to its generic `kind => for prim in
//! kind.prims()` path the same way every ordinary 2D entity does — no filter excludes them.
//! `crates/doc/src/extents.rs`'s `bounds_in` has the identical generic `prims()` fallback, so
//! ZOOM Extents/`zoom_extents()` already includes them in its bounds too.
//!
//! This test drives a *real* `CadApp` through `egui_kittest::Harness` (same
//! `app.run`/`app.logic`/`app.ui` pattern as `bedit_canvas_place_last_parameters.rs`), creates
//! one of each of the four entities through the existing `box`/`cylinder`/`sphere`/`union`
//! engine commands (never by touching `doc`/`render` internals directly), runs `zoom.extents`
//! through the real UI loop so the canvas's own `Xf` reflects their bounds, then independently
//! rasterises the exact same `Drawing`/`Space` with `cadcraft_render::raster` (the same
//! CPU-rasteriser PNG export path `crates/io/src/plotter.rs`'s own stamp tests already trust via
//! `image::load_from_memory`) and asserts real non-background pixels land where each footprint's
//! geometry says they must — not merely that `prims()` returned something, and not merely that
//! the app didn't crash.
use cadcraft_engine::Session;
use cadcraft_render::raster::{RasterOptions, View, render};
use cadcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use serde_json::json;

/// A running `CadApp` wrapped exactly like `bedit_canvas_place_last_parameters.rs`'s own
/// `harness()`: a real `egui_kittest::Harness` driving `app.logic`/`app.ui` every frame.
fn harness(app: CadApp) -> Harness<'static, CadApp> {
    let mut h = Harness::builder().with_size(vec2(1600.0, 1100.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

/// Background pixels (within `tol` of the raster's own default background on every channel) in a
/// pixmap, scoped to `[x0, x1) x [y0, y1)`. Any pixel outside that tolerance was actually painted
/// by the drawing's geometry, not left as the clear colour.
fn non_background_count(pm: &tiny_skia::Pixmap, bg: cadcraft_color::Rgb, tol: i32, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    let mut count = 0;
    for y in y0..y1.min(pm.height()) {
        for x in x0..x1.min(pm.width()) {
            let Some(px) = pm.pixel(x, y) else { continue };
            let (r, g, b) = (i32::from(px.red()), i32::from(px.green()), i32::from(px.blue()));
            let (br, bg_, bb) = (i32::from(bg.0), i32::from(bg.1), i32::from(bg.2));
            if (r - br).abs() > tol || (g - bg_).abs() > tol || (b - bb).abs() > tol {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn canvas_renders_box_cylinder_sphere_and_boxunion_footprints_as_real_pixels() {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.in_window_menu = false;
    app.integrated_titlebar = true;

    // Box3d: a 4x4 footprint at the world origin.
    let box_r = app.run("box", json!({"corner": [0.0, 0.0, 0.0], "size": [4.0, 4.0, 2.0]})).unwrap();
    let box_handle = box_r["handle"].as_str().unwrap().to_string();

    // Cylinder3d: an upright cylinder whose footprint is a circle centred at (20, 0), r = 3.
    let cyl_r = app.run("cylinder", json!({"base": [20.0, 0.0, 0.0], "radius": 3.0, "height": 5.0})).unwrap();
    let _cyl_handle = cyl_r["handle"].as_str().unwrap().to_string();

    // Sphere3d: footprint circle centred at (40, 0), r = 3.
    let sph_r = app.run("sphere", json!({"center": [40.0, 0.0, 0.0], "radius": 3.0})).unwrap();
    let _sph_handle = sph_r["handle"].as_str().unwrap().to_string();

    // BoxUnion: two overlapping boxes near (60, 0) unioned through the real `union` command
    // (the same engine path AutoCAD's UNION uses for solids, dispatched by `any_box`).
    let ub1 = app.run("box", json!({"corner": [60.0, -2.0, 0.0], "size": [3.0, 3.0, 1.0]})).unwrap();
    let ub1_handle = ub1["handle"].as_str().unwrap().to_string();
    let ub2 = app.run("box", json!({"corner": [61.0, -1.0, 0.0], "size": [3.0, 3.0, 1.0]})).unwrap();
    let ub2_handle = ub2["handle"].as_str().unwrap().to_string();
    let union_r = app.run("union", json!({"handles": [ub1_handle, ub2_handle]})).unwrap();
    let union_handle = union_r["handle"].as_str().unwrap().to_string();

    // Confirm the entity kinds really are what the test assumes before trusting any pixels.
    {
        let doc = app.session.doc().unwrap();
        let h = cadcraft_doc::Handle::parse_hex(&box_handle).unwrap();
        assert!(matches!(doc.entity(h).unwrap().kind, cadcraft_doc::EntityKind::Box3d(_)));
        let h = cadcraft_doc::Handle::parse_hex(&union_handle).unwrap();
        assert!(matches!(doc.entity(h).unwrap().kind, cadcraft_doc::EntityKind::BoxUnion(_)));
    }

    // Run ZOOM Extents through the *real* UI loop (a real `app.run` inside the real Harness,
    // after the dock layout has settled so `viewport_px` matches the canvas's real on-screen
    // area, same ordering `bedit_canvas_place_last_parameters.rs`'s own `harness()` uses for
    // `view.set`), to prove the canvas's own view-fitting path already includes all four new
    // entities' bounds -- not just that `prims()`/`entity_bounds()` theoretically could.
    let mut h = harness(app);
    h.state_mut().run("zoom.extents", json!({})).unwrap();
    h.run_steps(3);

    let xf = h.state().canvas.xf.expect("zoom.extents gives the canvas a real transform");
    // The whole drawing (box at x=0..4, boxunion at x~=60..64) must be visible: the extents fit,
    // not an empty/default view that happens not to have panicked.
    let box_screen = xf.to_screen(cadcraft_engine::geom::Vec2::new(2.0, 2.0));
    let union_screen = xf.to_screen(cadcraft_engine::geom::Vec2::new(62.0, 0.0));
    let rect = h.state().canvas.rect.unwrap_or(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1100.0)));
    assert!(rect.contains(box_screen), "Box3d's footprint centre must be inside the zoomed-to-extents viewport, got {box_screen:?} not in {rect:?}");
    assert!(
        rect.contains(union_screen),
        "BoxUnion's footprint centre must be inside the zoomed-to-extents viewport, got {union_screen:?} not in {rect:?}"
    );

    // Independently rasterise the same Drawing/Space the canvas is showing, through the same CPU
    // rasteriser `cadcraft-io`'s PNG export (and its own stamp tests) trust, fit to the real
    // drawing extents -- a fully separate path from the egui/wgpu canvas widget, so a pixel match
    // here proves the *data* the canvas paints from is correct, independent of GPU availability.
    let doc = h.state().session.doc().unwrap().clone();
    let space = h.state().session.space();
    let extents = doc.extents(&space);
    assert!(!extents.is_empty(), "the drawing's extents must include the new solids");

    let list = cadcraft_render::build(&doc, &space, &cadcraft_render::Options::default());
    let (w, h_px) = (1200u32, 900u32);
    let view = View::fit(&extents, w, h_px, 0.05);
    let opts = RasterOptions::default();
    let pm = render(&list, &view, &opts).expect("a non-degenerate view rasterises");

    // Box3d: filled rectangle, so its *centre* pixel (not just an outline) must be painted.
    let (cx, cy) = view.to_screen(cadcraft_engine::geom::Vec2::new(2.0, 2.0));
    let count =
        non_background_count(&pm, opts.background, 8, (cx as u32).saturating_sub(5), (cy as u32).saturating_sub(5), cx as u32 + 5, cy as u32 + 5);
    assert!(count > 0, "Box3d's filled footprint centre at screen ({cx}, {cy}) must have real painted pixels");

    // Cylinder3d: circle outline at (20, 0) r=3 -- scan a ring-sized box around it for any paint
    // (an outline, not a fill, so the exact centre is background; the bounding box around the
    // circle is not).
    let (ccx, ccy) = view.to_screen(cadcraft_engine::geom::Vec2::new(20.0, 0.0));
    let r_px = (3.0 * view.scale) as u32 + 4;
    let count = non_background_count(
        &pm,
        opts.background,
        8,
        (ccx as u32).saturating_sub(r_px),
        (ccy as u32).saturating_sub(r_px),
        ccx as u32 + r_px,
        ccy as u32 + r_px,
    );
    assert!(count > 0, "Cylinder3d's circular footprint around screen ({ccx}, {ccy}) must have real painted pixels");

    // Sphere3d: same circle-outline check at (40, 0) r=3.
    let (scx, scy) = view.to_screen(cadcraft_engine::geom::Vec2::new(40.0, 0.0));
    let count = non_background_count(
        &pm,
        opts.background,
        8,
        (scx as u32).saturating_sub(r_px),
        (scy as u32).saturating_sub(r_px),
        scx as u32 + r_px,
        scy as u32 + r_px,
    );
    assert!(count > 0, "Sphere3d's circular footprint around screen ({scx}, {scy}) must have real painted pixels");

    // BoxUnion: outline-only (`prims()` emits `Prim::Seg`, not `Prim::Fill`, for it), so scan its
    // whole bounding box for painted pixels rather than a single centre point.
    let (ux0, uy0) = view.to_screen(cadcraft_engine::geom::Vec2::new(60.0, 2.0));
    let (ux1, uy1) = view.to_screen(cadcraft_engine::geom::Vec2::new(64.0, -2.0));
    let (ux0, ux1) = (ux0.min(ux1) as u32, ux0.max(ux1) as u32);
    let (uy0, uy1) = (uy0.min(uy1) as u32, uy0.max(uy1) as u32);
    let count = non_background_count(&pm, opts.background, 8, ux0, uy0, ux1, uy1);
    assert!(count > 0, "BoxUnion's outline footprint in screen rect ({ux0},{uy0})-({ux1},{uy1}) must have real painted pixels");

    // Finally, confirm the four footprints are not all the *same* blob of pixels (a degenerate
    // view or a bug that always reuses one prim's bounds would still pass per-shape checks
    // above if they all happened to overlap): their screen positions must be meaningfully apart.
    assert!((cx - ccx).abs() > 10.0, "Box3d and Cylinder3d footprints must be at visibly different screen positions");
    assert!((ccx - scx).abs() > 10.0, "Cylinder3d and Sphere3d footprints must be at visibly different screen positions");
    assert!(
        (scx - ux0 as f32).abs() > 1.0 || (scx - ux1 as f32).abs() > 1.0,
        "Sphere3d and BoxUnion footprints must be at visibly different screen positions"
    );
}
