//! Plot style tables in plots and exports (issue #410): the PDF content stream carries the
//! table's colours and pen widths, layout SVG exports follow "Display plot styles", and the
//! page setup's table and flag survive a DXF round trip.

use cadcraft_color::Color;
use cadcraft_doc::{Common, Drawing, EntityKind, Line, Space};
use cadcraft_geom::Vec3;
use cadcraft_io::{plotter, read_dxf, svg, write_dxf};
use serde_json::json;

fn layout_with_red_line() -> Drawing {
    let mut d = Drawing::new_metric();
    let line = EntityKind::Line(Line { a: Vec3::new(10.0, 10.0, 0.0), b: Vec3::new(100.0, 10.0, 0.0) });
    d.add(&Space::Paper("Layout1".into()), Common { color: Color::Index(1), ..Default::default() }, line).unwrap();
    d
}

/// The page content of Layout1's PDF with extra plot options.
fn pdf_text(d: &Drawing, extra: serde_json::Value) -> String {
    let mut opts = json!({"compress": false});
    if let (Some(o), Some(e)) = (opts.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    let bytes = cadcraft_io::plot(d, &Space::Paper("Layout1".into()), &opts).unwrap();
    crate::pdf_read::read(&bytes).content().to_string()
}

#[test]
fn pdf_uses_the_page_setup_table() {
    let mut d = layout_with_red_line();
    assert!(pdf_text(&d, json!({})).contains("1 0 0 RG"), "no table: red");
    d.layouts[0].page.plot_style_table = "monochrome.ctb".into();
    let mono = pdf_text(&d, json!({}));
    assert!(mono.contains("0 0 0 RG") && !mono.contains("1 0 0 RG"), "{mono}");
    // The plot's own option replaces the page setup's; "None" plots object colours.
    assert!(pdf_text(&d, json!({"plotStyleTable": "None"})).contains("1 0 0 RG"));
    let gray = pdf_text(&d, json!({"plotStyleTable": "grayscale.ctb"}));
    assert!(!gray.contains("1 0 0 RG") && !gray.contains("0 0 0 RG"), "red prints mid grey: {gray}");
}

#[test]
fn layout_svg_follows_display_plot_styles() {
    let mut d = layout_with_red_line();
    d.layouts[0].page.plot_style_table = "monochrome.ctb".into();
    let space = Space::Paper("Layout1".into());
    assert!(svg::export(&d, &space).contains("#ff0000"));
    d.layouts[0].page.show_plot_styles = true;
    let s = svg::export(&d, &space);
    assert!(!s.contains("#ff0000") && s.contains("#000000"), "{s}");
}

#[test]
fn page_setup_table_and_display_flag_round_trip() {
    let mut d = layout_with_red_line();
    d.layouts[0].page.plot_style_table = "grayscale.ctb".into();
    d.layouts[0].page.show_plot_styles = true;
    let back = read_dxf(write_dxf(&d).as_bytes()).unwrap();
    let page = &back.layout("Layout1").unwrap().page;
    assert_eq!(page.plot_style_table, "grayscale.ctb");
    assert!(page.show_plot_styles);
    assert!(!read_dxf(write_dxf(&layout_with_red_line()).as_bytes()).unwrap().layout("Layout1").unwrap().page.show_plot_styles);
}

#[test]
fn named_plot_styles_round_trip_through_the_plot_style_dictionary() {
    use cadcraft_doc::{Layer, PlotStyle, PlotStyleTable};
    let mut d = layout_with_red_line();
    d.layers.push(Layer { plot_style: "Black".into(), ..Layer::new("Walls") });
    let line = |y: f64| EntityKind::Line(Line { a: Vec3::new(0.0, y, 0.0), b: Vec3::new(1.0, y, 0.0) });
    let named = d.add(&Space::Model, Common { plot_style: "Thick".into(), ..Default::default() }, line(0.0)).unwrap();
    let by_layer = d.add(&Space::Model, Common::default(), line(1.0)).unwrap();
    let mut pens = PlotStyleTable::named("pens.stb", "ours", vec![PlotStyle { name: "Thick".into(), lineweight: Some(70), ..PlotStyle::default() }]);
    pens.description = "office pens".into();
    d.plot_style_tables.push(pens.clone());
    let text = write_dxf(&d);
    assert!(text.contains("ACAD_PLOTSTYLENAME") && text.contains("ACDBPLACEHOLDER") && text.contains("ACDBDICTIONARYWDFLT"));
    assert!(text.contains("CADCRAFT_PLOTSTYLES"));
    let back = read_dxf(text.as_bytes()).unwrap();
    assert_eq!(back.layer("Walls").unwrap().plot_style, "Black");
    assert_eq!(back.layer("0").unwrap().plot_style, "Normal");
    assert_eq!(back.entity(named).unwrap().common.plot_style, "Thick");
    assert_eq!(back.entity(by_layer).unwrap().common.plot_style, "ByLayer");
    assert_eq!(back.plot_style_tables, vec![pens]);
    // A drawing without named styles still writes the dictionary with Normal, and no tables.
    let plain = write_dxf(&Drawing::new_metric());
    assert!(plain.contains("ACAD_PLOTSTYLENAME") && !plain.contains("CADCRAFT_PLOTSTYLES"));
}

#[test]
fn pdf_applies_a_named_table_from_the_drawing() {
    use cadcraft_doc::{PlotStyle, PlotStyleTable};
    let mut d = layout_with_red_line();
    let blue = PlotStyleTable::named(
        "blue.stb",
        "",
        vec![PlotStyle { name: "Blue".into(), color: Some(cadcraft_color::Rgb(0, 0, 255)), ..PlotStyle::default() }],
    );
    d.plot_style_tables.push(blue);
    let space = Space::Paper("Layout1".into());
    let h = d.space(&space).unwrap().iter().next().unwrap().handle;
    d.modify_entity(h, |e| e.common.plot_style = "Blue".into()).unwrap();
    d.layouts[0].page.plot_style_table = "blue.stb".into();
    let text = pdf_text(&d, json!({}));
    assert!(text.contains("0 0 1 RG") && !text.contains("1 0 0 RG"), "{text}");
}

/// A real `plot`/`exportpdf{output:"svg"}` of a layout (not the screen-export `svg::export`
/// family) must apply the page setup's plot style table and lineweights exactly as its PDF and
/// PNG siblings do through the same hook — never gated on "Display plot styles" (that flag only
/// controls on-screen display/export, not an actual plot). Before this fix, `plotter::svg`'s
/// layout branch built with a table-less, lineweight-less `Options` via `build` (screen
/// semantics) instead of `build_plot` with the resolved table, so a layout plotted to SVG kept
/// its object colours and dropped lineweights whenever "Display plot styles" was off, while the
/// identical layout plotted to PDF/PNG through the very same `plot` call already got it right.
#[test]
fn layout_svg_plot_applies_the_page_setup_table_like_pdf_and_png_do() {
    let mut d = layout_with_red_line();
    d.layouts[0].page.plot_style_table = "monochrome.ctb".into();
    // "Display plot styles" is deliberately left off: a real plot ignores that flag.
    assert!(!d.layouts[0].page.show_plot_styles);
    let space = Space::Paper("Layout1".into());
    let opts = json!({"output": "svg"});
    let svg_bytes = plotter::plot(&d, &space, &opts).unwrap();
    let s = String::from_utf8(svg_bytes).unwrap();
    assert!(!s.contains("#ff0000") && s.contains("#000000"), "monochrome table must still print black, not red: {s}");
    // The PDF plotted through the identical options already got this right; SVG must match it.
    let pdf = pdf_text(&d, json!({}));
    assert!(pdf.contains("0 0 0 RG") && !pdf.contains("1 0 0 RG"), "{pdf}");
}

/// Same plot, but the page setup's own `lineweights` flag (not the JSON option) must still
/// widen a plot-style lineweight override into a real stroke width, again without relying on
/// "Display plot styles".
#[test]
fn layout_svg_plot_applies_lineweights_from_the_page_setup() {
    use cadcraft_doc::{EndStyle, PlotStyle, PlotStyleTable};
    let mut d = Drawing::new_metric();
    let line = EntityKind::Line(Line { a: Vec3::new(10.0, 10.0, 0.0), b: Vec3::new(100.0, 10.0, 0.0) });
    d.add(&Space::Paper("Layout1".into()), Common { color: Color::Index(1), ..Default::default() }, line).unwrap();
    // A pen wide enough (> 0.25 mm) to become a filled outline when lineweights are drawn.
    let wide = PlotStyleTable::color_dependent("wide.ctb", "", |i| {
        (i == 1).then(|| PlotStyle { lineweight: Some(100), end: EndStyle::Square, ..PlotStyle::default() })
    });
    d.plot_style_tables.push(wide);
    d.layouts[0].page.plot_style_table = "wide.ctb".into();
    d.layouts[0].page.lineweights = true;
    let space = Space::Paper("Layout1".into());
    let s = String::from_utf8(plotter::plot(&d, &space, &json!({"output": "svg"})).unwrap()).unwrap();
    assert!(s.contains("<path") && !s.contains("<polyline"), "a wide square-ended pen is a filled outline: {s}");
    // With the page setup's lineweights off, the same table draws a thin plain stroke again.
    d.layouts[0].page.lineweights = false;
    let thin = String::from_utf8(plotter::plot(&d, &space, &json!({"output": "svg"})).unwrap()).unwrap();
    assert!(thin.contains("<polyline") && !thin.contains("<path"), "{thin}");
}

/// Model space has its own page setup now (`Drawing::model_page`, PAGESETUP `layout: "Model"`):
/// a plot style table assigned there must reach a real plot of model space, not just a layout's
/// — the same gap class as the layout-SVG fix above, but for model space's own page setup
/// instead of an output format. Before this fix `Drawing` had no `model_page` field at all: the
/// DXF reader actively discarded the `Model` LAYOUT object's `AcDbPlotSettings` (a real plot
/// style table assigned on that tab by any writer, including a round trip through CADCraft's own
/// PAGESETUP once it existed, would silently vanish), and `pdf::page_for` built model space's
/// page from a bare `PageSetup::default()` that could never carry one.
#[test]
fn model_space_plot_applies_its_own_page_setup_table() {
    let mut d = Drawing::new_metric();
    let line = EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(100.0, 0.0, 0.0) });
    d.add(&Space::Model, Common { color: Color::Index(1), ..Default::default() }, line).unwrap();
    let space = Space::Model;
    let pdf_red = pdf_text_of(&d, &space, json!({}));
    assert!(pdf_red.contains("1 0 0 RG"), "no model page setup table yet: red");

    d.model_page.plot_style_table = "monochrome.ctb".into();
    let pdf_mono = pdf_text_of(&d, &space, json!({}));
    assert!(pdf_mono.contains("0 0 0 RG") && !pdf_mono.contains("1 0 0 RG"), "{pdf_mono}");

    // PNG and SVG must agree with PDF (the same `Styler` resolution, three writers).
    let png = plotter::plot(&d, &space, &json!({"output": "png", "resolution": 150})).unwrap();
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert!(img.pixels().all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2]), "monochrome PNG must have no red pixels");
    let svg_bytes = plotter::plot(&d, &space, &json!({"output": "svg"})).unwrap();
    let s = String::from_utf8(svg_bytes).unwrap();
    assert!(!s.contains("#ff0000") && s.contains("#000000"), "{s}");

    // An explicit `plotStyleTable` option still overrides the page setup's, same as a layout.
    assert!(pdf_text_of(&d, &space, json!({"plotStyleTable": "None"})).contains("1 0 0 RG"));
}

/// The content stream helper above is layout-specific; this is the same idea for any space.
fn pdf_text_of(d: &Drawing, space: &Space, extra: serde_json::Value) -> String {
    let mut opts = json!({"compress": false});
    if let (Some(o), Some(e)) = (opts.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    let bytes = cadcraft_io::plot(d, space, &opts).unwrap();
    crate::pdf_read::read(&bytes).content().to_string()
}

/// `Drawing::model_page` round-trips through DXF as the `Model` LAYOUT object's own
/// `AcDbPlotSettings` fields, the way a paper layout's page setup always has — it must not be
/// discarded on read the way it used to be.
#[test]
fn model_page_setup_round_trips_through_dxf() {
    let mut d = Drawing::new_metric();
    d.model_page.plot_style_table = "grayscale.ctb".into();
    d.model_page.device = "CADCraft PDF".into();
    let back = read_dxf(write_dxf(&d).as_bytes()).unwrap();
    assert_eq!(back.model_page.plot_style_table, "grayscale.ctb");
    assert_eq!(back.model_page.device, "CADCraft PDF");
    // A drawing that never touched its model page setup still round-trips to the same
    // plot-style-table-less, device-less default (no spurious value appears from nowhere).
    let plain = read_dxf(write_dxf(&Drawing::new_metric()).as_bytes()).unwrap();
    assert_eq!(plain.model_page.plot_style_table, "");
    assert_eq!(plain.model_page.device, "None");
}

/// "Do not plot" layers (DXF's layer flag) are left out of a real plot, same as PDF/PNG.
#[test]
fn layout_svg_plot_skips_do_not_plot_layers() {
    use cadcraft_doc::Layer;
    let mut d = Drawing::new_metric();
    d.layers.push(Layer { plot: false, ..Layer::new("NoPlot") });
    d.add(
        &Space::Paper("Layout1".into()),
        Common { layer: "NoPlot".into(), ..Default::default() },
        EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(10.0, 0.0, 0.0) }),
    )
    .unwrap();
    d.add(&Space::Paper("Layout1".into()), Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, 20.0, 0.0), b: Vec3::new(10.0, 20.0, 0.0) }))
        .unwrap();
    let space = Space::Paper("Layout1".into());
    let s = String::from_utf8(plotter::plot(&d, &space, &json!({"output": "svg"})).unwrap()).unwrap();
    // Two lines were added but only the plottable one's layer should reach a real plot.
    let polylines = s.matches("<polyline").count();
    assert_eq!(polylines, 1, "the NoPlot layer's line must not be plotted: {s}");
}
