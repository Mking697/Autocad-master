//! F2 (gaps.md): a block reference's XCLIP-clipped content gets the same plot-style pen
//! (CTB/STB end/join/fill) treatment PDF already gives unclipped content, instead of always
//! drawing clipped content as plain geometry.

use std::sync::Arc;

use cadcraft_color::Color;
use cadcraft_doc::{
    Block, Common, Drawing, EndStyle, Entity, EntityKind, Handle, Insert, InsertClip, JoinStyle, Line, LwPolyline, PlotStyle, PlotStyleTable, Space,
};
use cadcraft_geom::{PolyVertex, Vec2, Vec3};
use serde_json::json;

fn v(x: f64, y: f64) -> PolyVertex {
    PolyVertex::new(Vec2::new(x, y))
}

/// A closed rectangle boundary from `(x0, y0)` to `(x1, y1)`.
fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> LwPolyline {
    LwPolyline { vertices: vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)], closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }
}

/// A drawing with one block reference of a red line (whole inside a 2..8 XCLIP rectangle),
/// clipped (or not, when `clipped` is false) to that rectangle.
fn drawing(clipped: bool) -> Drawing {
    let mut d = Drawing::new_metric();
    let mut blk = Block::new("B");
    let mut line = Entity::new(Handle(1), EntityKind::Line(Line { a: Vec3::new(3.0, 3.0, 0.0), b: Vec3::new(5.0, 5.0, 0.0) }));
    line.common.color = Color::Index(1);
    blk.entities.push(line);
    d.blocks.insert("B".into(), Arc::new(blk));
    let clip = clipped.then(|| InsertClip { boundary: rect(2.0, 2.0, 8.0, 8.0), on: true, inverted: false, front: None, back: None });
    let ins = Insert {
        block: "B".into(),
        insert: Vec3::ZERO,
        scale: Vec3::new(1.0, 1.0, 1.0),
        rotation: 0.0,
        attribs: vec![],
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip,
    };
    d.add(&Space::Model, Common::default(), EntityKind::Insert(ins)).unwrap();
    // A colour-dependent table: index colour 1 (red) prints wide with square ends, which a
    // lineweight thick enough to see on paper turns into filled outline geometry rather than a
    // plain stroked line (`cadcraft_render::pen`).
    let pens = PlotStyleTable::color_dependent("pens.ctb", "wide red pens", |i| {
        (i == 1).then(|| PlotStyle { lineweight: Some(100), end: EndStyle::Square, join: JoinStyle::Miter, ..PlotStyle::default() })
    });
    d.plot_style_tables.push(pens);
    d
}

/// The model-space PDF content stream with the "pens.ctb" table applied.
fn pdf_text(d: &Drawing) -> String {
    let opts = json!({"compress": false, "plotStyleTable": "pens.ctb", "lineweights": true});
    let bytes = cadcraft_io::plot(d, &Space::Model, &opts).unwrap();
    crate::pdf_read::read(&bytes).content().to_string()
}

#[test]
fn clipped_block_content_keeps_its_plot_style_pen() {
    // Unclipped: the red line is wide enough (1 mm, square ends) that the plot style's pen
    // turns it into filled outline geometry (`rg`, fill) instead of a plain stroked line
    // (`RG`, stroke) — proving the pen is applied at all with this table.
    let whole = pdf_text(&drawing(false));
    assert!(whole.contains("1 0 0 rg") && !whole.contains("1 0 0 RG"), "unclipped pen baked to fill geometry: {whole}");
    // Clipped to a rectangle the line is already wholly inside (same geometry survives):
    // the same pen must still apply, not fall back to a plain stroked line.
    let clipped = pdf_text(&drawing(true));
    assert!(clipped.contains("1 0 0 rg") && !clipped.contains("1 0 0 RG"), "clipped content lost its plot style pen: {clipped}");
}

#[test]
fn a_clipped_and_cut_piece_still_keeps_the_pen() {
    // A clip rectangle that only keeps the lower half of the line (a real cut, not a
    // whole-primitive pass-through): the kept piece must still print with the wide square pen.
    let mut d = drawing(false);
    let ins = d.space(&Space::Model).unwrap().iter().find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap().handle;
    d.modify_entity(ins, |e| {
        if let EntityKind::Insert(ins) = &mut e.kind {
            ins.clip = Some(InsertClip { boundary: rect(2.0, 2.0, 4.5, 8.0), on: true, inverted: false, front: None, back: None });
        }
    })
    .unwrap();
    let text = pdf_text(&d);
    assert!(text.contains("1 0 0 rg") && !text.contains("1 0 0 RG"), "{text}");
}
