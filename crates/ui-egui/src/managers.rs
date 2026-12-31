//! Style and settings dialogs opened from the menus: Linetype Manager, Point Style, Text Style,
//! Table Style, Multileader Style, Page Setup Manager, Plot and Constraint Settings.
//!
//! Typed or chosen from a menu (no parameters) these commands open their dialog; JSON calls run
//! the command. The dialogs read the drawing and change it only through the same commands
//! (`app.run`), so drawing changes are undoable and scriptable. MATCHPROP Settings remembers
//! session preferences through a command too, without adding drawing undo steps.

use std::sync::atomic::{AtomicU32, Ordering};

use egui::{RichText, Sense, Stroke, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::parametric::expr_field;
use crate::theme::Tokens;

/// The Block Attribute Manager (BATTMAN).
mod battman;
/// BOQ Check & Export — the live `boq` table preview + CSV/XLSX export button.
mod boq;
/// BOQPUF Check & Export — classifies the current selection into room geometry, then the same
/// live preview + CSV/XLSX export pattern as `boq`.
mod boqpuf;
mod matchprop;
/// Quick Room BOQ — a pure numeric-form calculator that builds a synthetic rectangular room
/// `RoomSpec` from typed dimensions (no drawing entities needed) and runs it through `boqpuf`,
/// same live preview + CSV/XLSX export pattern as `boq`/`boqpuf`.
mod quick_room_boq;
mod txt2mtxt;

/// Open the dialog for a typed or menu-invoked command. `None` if `id` has no dialog here or the
/// call carries parameters.
pub fn route(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if !params.is_null() {
        return None;
    }
    let dialog = match id {
        "battman" => "battman",
        "linetype" | "lt" | "ltype" => "linetype",
        "ddptype" | "ptype" => "ptype",
        "style" | "st" => "textstyle",
        "tablestyle" | "ts" => "tablestyle",
        "mleaderstyle" | "mls" => "mleaderstyle",
        "dimstyle" | "d" | "dst" | "ddim" => "dimstyle",
        "pagesetup" => "pagesetup",
        "constraintsettings" | "csettings" => "csettings",
        // BOQ/BOQPUF (and their menu entries "Tools ▸ Bill of Quantities"/"PUF Panel BOQ...")
        // open a live preview+export dialog instead of just running the bare report. BOQPUF's
        // dialog needs the room's boundary+meta (+door) entities selected on canvas first (see
        // `boqpuf::classify`) — it can't run with zero input the way `boq` does.
        "boq" => "boq",
        "boqpuf" => "boqpuf",
        // Quick Room BOQ is a pure calculator dialog (Tools ▸ Quick Room BOQ...): it never
        // reads the drawing, so unlike `boqpuf` it opens with zero selection or even no drawing.
        "ui.quickroomboq" => "quickroomboq",
        "plot" | "print" => {
            PLOT_GEN.fetch_add(1, Ordering::Relaxed);
            "plot"
        }
        // PUBLISH typed or chosen from a menu: the Publish dialog lists every sheet with a
        // checkbox (AutoCAD's Publish dialog's sheet list), unless there is no file dialog here
        // to ask the output name on OK — then fall through to `exchange::route`'s plain error.
        "publish" if app.services.pick_save.is_some() => {
            PUBLISH_GEN.fetch_add(1, Ordering::Relaxed);
            "publish"
        }
        _ => return None,
    };
    app.ui.dialog = Some(dialog.into());
    Some(Ok(Value::Null))
}

/// Show the dialog named `name`; closes it (`open = false`) if it isn't one of these.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, name: &str, open: &mut bool) {
    let action = match name {
        "battman" => battman::dialog(app, ctx, open),
        "linetype" => linetype(app, ctx, open),
        "ptype" => point_style(app, ctx, open),
        "textstyle" => text_style(app, ctx, open),
        "tablestyle" => table_style(app, ctx, open),
        "mleaderstyle" => mleader_style(app, ctx, open),
        "dimstyle" => dimstyle(app, ctx, open),
        "pagesetup" => page_setup(app, ctx, open),
        "csettings" => constraint_settings(app, ctx, open),
        "matchprop" => matchprop::dialog(app, ctx, open),
        "txt2mtxt" => txt2mtxt::dialog(app, ctx, open),
        "boq" => boq::dialog(app, ctx, open),
        "boqpuf" => boqpuf::dialog(app, ctx, open),
        "quickroomboq" => quick_room_boq::dialog(app, ctx, open),
        "plot" => plot(app, ctx, open),
        "publish" => publish_dialog(app, ctx, open),
        _ => {
            *open = false;
            None
        }
    };
    if let Some((cmd, p)) = action {
        // Errors are echoed on the command line by `run`.
        let _ = app.run(cmd, p);
    }
}

/// A command to run after the dialog is drawn.
type Action = Option<(&'static str, Value)>;

fn fmt_num(v: f64) -> String {
    let s = format!("{v:.4}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// A number field that commits on Enter or focus loss.
///
/// `label` is the visible label's widget id (see [`expr_field`]).
fn num_field(ui: &mut egui::Ui, id: impl egui::AsIdSalt, v: f64, label: Option<egui::Id>) -> Option<f64> {
    expr_field(ui, ui.make_persistent_id(id), &fmt_num(v), label).and_then(|t| t.parse::<f64>().ok()).filter(|v| v.is_finite())
}

fn temp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: &str) -> Option<T> {
    ctx.data_mut(|d| d.get_temp::<T>(egui::Id::unique(id)))
}

fn set_temp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: &str, v: T) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(id), v));
}

fn no_drawing(ctx: &egui::Context, title: &str, open: &mut bool) {
    egui::Window::new(title).open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label("Open a drawing first.");
    });
}

/// The shared BOQPUF results table: one `egui_extras::TableBuilder` per block (Desc/Panel W/
/// Panel L/Blank W/Blank L/Qty/PPGI/PLY/Thk/Area/Chem Wt/Skin), used by both the BOQPUF Check &
/// Export dialog (selection-driven) and the Quick Room BOQ dialog (form-driven) so the results
/// render identically regardless of how the `room`/`job` JSON was built. `salt` must be unique
/// per caller so egui doesn't collide the two dialogs' table ids if both are ever shown in the
/// same frame.
pub(super) fn render_boq_blocks(ui: &mut egui::Ui, salt: &'static str, blocks: &[Value]) {
    use egui_extras::{Column, TableBuilder};
    for block in blocks {
        let title = block.get("title").and_then(Value::as_str).unwrap_or("");
        let spec = block.get("spec").and_then(Value::as_str).unwrap_or("");
        ui.strong(title);
        ui.label(spec);
        TableBuilder::new(ui)
            .id_salt((salt, title))
            .striped(true)
            .resizable(true)
            .column(Column::auto().at_least(140.0).at_most(260.0).clip(true).resizable(true)) // Desc
            .column(Column::auto().at_least(55.0)) // Panel W
            .column(Column::auto().at_least(55.0)) // Panel L
            .column(Column::auto().at_least(55.0)) // Blank W
            .column(Column::auto().at_least(55.0)) // Blank L
            .column(Column::auto().at_least(35.0)) // Qty
            .column(Column::auto().at_least(40.0)) // PPGI
            .column(Column::auto().at_least(35.0)) // PLY
            .column(Column::auto().at_least(40.0)) // Thk
            .column(Column::auto().at_least(70.0)) // Act. Production
            .column(Column::auto().at_least(55.0)) // Area
            .column(Column::auto().at_least(60.0)) // Chem Wt
            .column(Column::remainder().at_least(70.0)) // Skin
            .header(20.0, |mut header| {
                for h in
                    ["Desc", "Panel W", "Panel L", "Blank W", "Blank L", "Qty", "PPGI", "PLY", "Thk", "Act. Production", "Area", "Chem Wt", "Skin"]
                {
                    header.col(|ui| {
                        ui.strong(h);
                    });
                }
            })
            .body(|mut body| {
                let num = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).map(|n| format!("{n:.1}")).unwrap_or_default();
                let int = |v: &Value, key: &str| v.get(key).and_then(Value::as_u64).map(|n| n.to_string()).unwrap_or_default();
                if let Some(rows) = block.get("rows").and_then(Value::as_array) {
                    for row in rows {
                        body.row(18.0, |mut r| {
                            r.col(|ui| {
                                ui.add(egui::Label::new(row.get("desc").and_then(Value::as_str).unwrap_or("")).truncate());
                            });
                            r.col(|ui| {
                                ui.label(num(row, "panelW"));
                            });
                            r.col(|ui| {
                                ui.label(num(row, "panelL"));
                            });
                            r.col(|ui| {
                                ui.label(num(row, "blankW"));
                            });
                            r.col(|ui| {
                                ui.label(num(row, "blankL"));
                            });
                            r.col(|ui| {
                                ui.label(int(row, "panelQty"));
                            });
                            r.col(|ui| {
                                ui.label(int(row, "ppgiQty"));
                            });
                            r.col(|ui| {
                                ui.label(int(row, "plyQty"));
                            });
                            r.col(|ui| {
                                ui.label(num(row, "thk"));
                            });
                            r.col(|ui| {
                                ui.label(row.get("actProduction").and_then(Value::as_str).unwrap_or(""));
                            });
                            r.col(|ui| {
                                ui.label(num(row, "areaSqmt"));
                            });
                            r.col(|ui| {
                                ui.label(num(row, "chemWeight"));
                            });
                            r.col(|ui| {
                                ui.label(row.get("skin").and_then(Value::as_str).unwrap_or(""));
                            });
                        });
                    }
                }
            });
        ui.add_space(6.0);
    }
}

// ---------- Linetype Manager ----------

/// Linetype Manager: current linetype and global scale, loaded linetypes, and load/current actions; returns the command to run after drawing.
fn linetype(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Linetype Manager", open);
        return None;
    };
    let current = d.header.str("CELTYPE", "ByLayer");
    let ltscale = d.header.f64("LTSCALE", 1.0);
    let mut rows: Vec<(String, String, Vec<f64>)> =
        vec![("ByLayer".into(), String::new(), Vec::new()), ("ByBlock".into(), String::new(), Vec::new())];
    rows.extend(
        d.linetypes
            .iter()
            .filter(|l| !l.name.eq_ignore_ascii_case("ByLayer") && !l.name.eq_ignore_ascii_case("ByBlock"))
            .map(|l| (l.name.clone(), l.description.clone(), l.pattern.iter().map(|e| e.length).collect())),
    );
    let library: Vec<String> = cadcraft_doc::library::standard_linetypes().into_iter().map(|l| l.name).filter(|n| d.linetype(n).is_none()).collect();
    let mut sel = temp::<String>(ctx, "ltmgr_sel").filter(|s| rows.iter().any(|r| r.0.eq_ignore_ascii_case(s))).unwrap_or_else(|| current.clone());
    let mut action = None;
    egui::Window::new("Linetype Manager").open(open).default_size(vec2(520.0, 360.0)).resizable(true).show(ctx, |ui| {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("ltmgr_load").selected_text("Load...").width(110.0).show_ui(ui, |ui| {
                if library.is_empty() {
                    ui.label("Every library linetype is loaded.");
                } else if ui.selectable_label(false, "All").clicked() {
                    action = Some(("linetype", json!({ "load": "*" })));
                }
                for n in &library {
                    if ui.selectable_label(false, n).clicked() {
                        action = Some(("linetype", json!({ "load": n })));
                    }
                }
                // The user's own .lin file (where the host has a file picker).
                if let Some(pick) = app.services.pick_open.as_ref() {
                    ui.separator();
                    if ui.selectable_label(false, "From File...").clicked()
                        && let Some(path) = pick()
                    {
                        action = Some(("linetype", json!({ "load": "*", "file": path })));
                    }
                }
            });
            let is_current = sel.eq_ignore_ascii_case(&current);
            if ui.add_enabled(!is_current, egui::Button::new("Current")).on_hover_text("Draw new objects with the selected linetype").clicked() {
                action = Some(("linetype", json!({ "current": sel })));
            }
        });
        ui.label(RichText::new(format!("Current linetype: {current}")).color(t.text_dim));
        ui.separator();
        egui::ScrollArea::vertical().max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("ltmgr_grid").striped(true).num_columns(3).spacing(vec2(16.0, 4.0)).show(ui, |ui| {
                for h in ["Linetype", "Appearance", "Description"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (name, desc, pattern) in &rows {
                    let mut label = RichText::new(name);
                    if name.eq_ignore_ascii_case(&current) {
                        label = label.strong();
                    }
                    let r = ui.selectable_label(sel.eq_ignore_ascii_case(name), label);
                    if r.clicked() {
                        sel = name.clone();
                    }
                    if r.double_clicked() {
                        action = Some(("linetype", json!({ "current": name })));
                    }
                    let (rect, _) = ui.allocate_exact_size(vec2(120.0, 14.0), Sense::hover());
                    if !matches!(name.as_str(), "ByLayer" | "ByBlock") {
                        draw_pattern(ui.painter(), rect, pattern, Stroke::new(1.5, t.text));
                    }
                    ui.label(RichText::new(desc).color(t.text_dim));
                    ui.end_row();
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            let label = ui.label("Global scale factor");
            if let Some(v) = num_field(ui, "ltmgr_scale", ltscale, Some(label.id)).filter(|v| *v > 0.0) {
                action = Some(("ltscale", json!({ "scale": v })));
            }
        });
    });
    set_temp(ctx, "ltmgr_sel", sel);
    action
}

/// A linetype sample: dashes (positive lengths), gaps (negative) and dots (zero), two repeats.
fn draw_pattern(p: &egui::Painter, rect: egui::Rect, pattern: &[f64], stroke: Stroke) {
    let y = rect.center().y;
    let total: f64 = pattern.iter().map(|l| l.abs()).sum();
    if pattern.is_empty() || !total.is_finite() || total <= 0.0 {
        p.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], stroke);
        return;
    }
    let k = f64::from(rect.width()) / (total * 2.0);
    let mut x = f64::from(rect.left());
    for l in pattern.iter().cycle().take(400) {
        if x >= f64::from(rect.right()) {
            break;
        }
        let len = l.abs() * k;
        if *l > 0.0 {
            let end = (x + len).min(f64::from(rect.right()));
            p.line_segment([egui::pos2(x as f32, y), egui::pos2(end as f32, y)], stroke);
        } else if *l == 0.0 {
            p.circle_filled(egui::pos2(x as f32, y), stroke.width, stroke.color);
        }
        x += len.max(1.0);
    }
}

// ---------- Point Style ----------

/// PDMODE values in dialog order: four rows of five.
const PDMODES: [i64; 20] = [0, 1, 2, 3, 4, 32, 33, 34, 35, 36, 64, 65, 66, 67, 68, 96, 97, 98, 99, 100];

/// The point glyph for a PDMODE, as drawn by the point style tiles.
fn draw_point(p: &egui::Painter, c: egui::Pos2, r: f32, mode: i64, stroke: Stroke) {
    let line = |a: egui::Vec2, b: egui::Vec2| p.line_segment([c + a, c + b], stroke);
    match mode & 7 {
        0 => {
            p.circle_filled(c, stroke.width, stroke.color);
        }
        2 => {
            line(vec2(-r, 0.0), vec2(r, 0.0));
            line(vec2(0.0, -r), vec2(0.0, r));
        }
        3 => {
            line(vec2(-r, -r), vec2(r, r));
            line(vec2(-r, r), vec2(r, -r));
        }
        4 => {
            line(vec2(0.0, 0.0), vec2(0.0, -r));
        }
        _ => {}
    }
    if mode & 32 != 0 {
        p.circle_stroke(c, r * 0.7, stroke);
    }
    if mode & 64 != 0 {
        p.rect_stroke(egui::Rect::from_center_size(c, vec2(r * 1.4, r * 1.4)), 0.0, stroke, egui::StrokeKind::Middle);
    }
}

/// Point Style dialog for the PDMODE/PDSIZE presets; returns the `ddptype` action.
fn point_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Point Style", open);
        return None;
    };
    let (mode, pdsize) = (d.header.i64("PDMODE", 0), d.header.f64("PDSIZE", 0.0));
    // PDSIZE 0 is 5% of the screen, negative a percentage of the screen, positive drawing units.
    let rel = pdsize <= 0.0;
    let size = if pdsize == 0.0 { 5.0 } else { pdsize.abs() };
    let set = |m: i64, size: f64, rel: bool| Some(("ddptype", json!({ "pdmode": m, "pdsize": if rel { -size } else { size } })));
    let mut action = None;
    egui::Window::new("Point Style").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        egui::Grid::new("ptype_grid").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
            for (i, v) in PDMODES.iter().enumerate() {
                let (rect, r) = ui.allocate_exact_size(vec2(44.0, 36.0), Sense::click());
                let fill = if *v == mode {
                    t.accent
                } else if r.hovered() {
                    t.control_hover
                } else {
                    t.control
                };
                ui.painter().rect_filled(rect, 3.0, fill);
                draw_point(ui.painter(), rect.center(), 9.0, *v, Stroke::new(1.5, t.text));
                if r.on_hover_text(format!("PDMODE {v}")).clicked() && *v != mode {
                    action = set(*v, size, rel);
                }
                if i % 5 == 4 {
                    ui.end_row();
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let label = ui.label("Point Size");
            if let Some(v) = num_field(ui, "ptype_size", size, Some(label.id)).filter(|v| *v > 0.0) {
                action = set(mode, v, rel);
            }
            ui.label(if rel { "%" } else { "units" });
        });
        if ui.radio(rel, "Set Size Relative to Screen").clicked() && !rel {
            action = set(mode, size, true);
        }
        if ui.radio(!rel, "Set Size in Absolute Units").clicked() && rel {
            action = set(mode, size, false);
        }
    });
    action
}

// ---------- Text Style, Table Style and Multileader Style ----------

/// One editable style property.
enum Field {
    Num(&'static str, &'static str, f64),
    Bool(&'static str, &'static str, bool),
    Choice(&'static str, &'static str, String, Vec<String>),
    /// Readable enum labels with integer command values; unknown stored codes stay untouched.
    NumericChoice(&'static str, &'static str, u8, &'static [(u8, &'static str)]),
    /// DIMSTYLE uses DXF hundredths of a millimetre, not layer-command millimetres.
    DxfLineweight(&'static str, &'static str, i16),
    Color(&'static str, &'static str, cadcraft_color::Color),
    /// A name whose empty-string default has field-specific semantics (not MText/null).
    NameChoice(&'static str, &'static str, String, Vec<String>, &'static str),
    /// A block-or-none choice (MLEADERSTYLE's default content block): `None` shows as
    /// `"(MText)"` and is sent as JSON `null`; `Some(name)` is sent as that block name.
    BlockChoice(&'static str, &'static str, Option<String>, Vec<String>),
    /// A dynamic key/value table (MLEADERSTYLE's `blockAttribs`): default values for the
    /// default content block's nonconstant attributes, keyed by tag. Add/edit/remove in the
    /// dialog send the whole map through the style command on every change.
    KeyValueTable(&'static str, &'static str, std::collections::BTreeMap<String, String>),
}

struct Style {
    name: String,
    fields: Vec<Field>,
}

impl Field {
    /// The command-param key every variant carries as its first element.
    fn key(&self) -> &'static str {
        match self {
            Field::Num(k, ..)
            | Field::Bool(k, ..)
            | Field::Choice(k, ..)
            | Field::NumericChoice(k, ..)
            | Field::DxfLineweight(k, ..)
            | Field::Color(k, ..)
            | Field::NameChoice(k, ..)
            | Field::BlockChoice(k, ..)
            | Field::KeyValueTable(k, ..) => k,
        }
    }
}

/// AutoCAD's real Dimension Style dialog tabs, in the order the tab bar shows them.
const DIMSTYLE_TABS: &[&str] = &["Lines", "Symbols and Arrows", "Text", "Fit", "Primary Units", "Alternate Units", "Tolerances"];

/// Which [`DIMSTYLE_TABS`] index a DimStyle field key belongs on, matching AutoCAD's grouping.
/// Exhaustive over every key `dimstyle()` constructs; `_` catches the Tolerances-tab keys
/// (`tolerance`, `tolPlus`, `tolMinus`, `tolDecimals`, `tolScale`, `tolZeroSuppression`,
/// `tolJust`, `limits`) so a future field defaults onto the tab it is most likely to belong to.
fn dimstyle_tab(key: &str) -> usize {
    match key {
        "dimLineweight" | "extLineweight" | "dimLineColor" | "extLineColor" | "dimLinetype" | "extLinetype1" | "extLinetype2" | "extOffset"
        | "extExtend" | "baselineSpacing" | "dimLineExtend" | "suppressExt1" | "suppressExt2" | "suppressDim1" | "suppressDim2" | "fixedExt"
        | "fixedExtLength" => 0, // Lines
        "arrowBlock" | "arrowBlock1" | "arrowBlock2" | "leaderArrowBlock" | "arrowSize" | "tickSize" | "centerMark" | "arcSymbol" | "jogAngle" => 1, // Symbols and Arrows
        "textColor"
        | "textFillColor"
        | "textFill"
        | "textHeight"
        | "textGap"
        | "textAbove"
        | "textVerticalPos"
        | "textStyle"
        | "textJust"
        | "textInsideHorizontal"
        | "textOutsideHorizontal"
        | "textInside" => 2, // Text
        "fit" | "scale" | "annotative" | "suppressOutsideArrows" | "forceLineInside" | "userPositionedText" => 3, // Fit
        "linearUnit"
        | "decimals"
        | "angularDecimals"
        | "linearFactor"
        | "zeroSuppression"
        | "round"
        | "fractionFormat"
        | "angularUnit"
        | "angularZeroSuppression" => 4, // Primary Units
        "alt" | "altUnit" | "altDecimals" | "altRound" | "altFactor" | "altZeroSuppression" | "altTolDecimals" | "altTolZeroSuppression" => 5, // Alternate Units
        _ => 6, // Tolerances
    }
}

fn text_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Text Style", open);
        return None;
    };
    let mut styles: Vec<Style> = d
        .text_styles
        .iter()
        .map(|s| Style {
            name: s.name.clone(),
            fields: vec![
                Field::Num("height", "Height (0 = ask)", s.height),
                Field::Num("widthFactor", "Width factor", s.width_factor),
                Field::Bool("backwards", "Backwards", s.backwards),
                Field::Bool("upsideDown", "Upside down", s.upside_down),
            ],
        })
        .collect();
    if styles.is_empty() {
        let s = cadcraft_doc::TextStyle::default();
        styles.push(Style { name: s.name, fields: Vec::new() });
    }
    let current = d.header.str("TEXTSTYLE", "Standard");
    style_manager(ctx, open, "Text Style", "style", &current, &styles, None)
}

fn table_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Table Style", open);
        return None;
    };
    let mut styles: Vec<Style> = d
        .table_styles
        .iter()
        .map(|s| Style {
            name: s.name.clone(),
            fields: vec![
                Field::Num("textHeight", "Text height", s.text_height),
                Field::Num("margin", "Cell margin", s.margin),
                Field::Bool("title", "Title row", s.title),
                Field::Bool("header", "Header row", s.header),
            ],
        })
        .collect();
    if styles.is_empty() {
        let s = cadcraft_doc::TableStyle::default();
        styles.push(Style { name: s.name, fields: Vec::new() });
    }
    let current = d.header.str("CTABLESTYLE", "Standard");
    style_manager(ctx, open, "Table Style", "tablestyle", &current, &styles, None)
}

fn mleader_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Multileader Style", open);
        return None;
    };
    let text_styles: Vec<String> = d.text_styles.iter().map(|s| s.name.clone()).collect();
    let block_names: Vec<String> = d.blocks.values().filter(|b| !b.name.starts_with('*')).map(|b| b.name.clone()).collect();
    let mut styles: Vec<Style> = d
        .mleader_styles
        .iter()
        .map(|s| Style {
            name: s.name.clone(),
            fields: vec![
                Field::Num("arrowSize", "Arrowhead size", s.arrow_size),
                Field::Num("textHeight", "Text height", s.text_height),
                Field::Num("landingGap", "Landing gap", s.landing_gap),
                Field::Num("dogleg", "Landing length", s.dogleg),
                Field::Choice("textStyle", "Text style", s.text_style.clone(), text_styles.clone()),
                Field::Bool("annotative", "Annotative", s.annotative),
                Field::BlockChoice("block", "Default content", s.block.clone(), block_names.clone()),
                Field::Num("blockScale", "Block content scale", s.block_scale),
                Field::Bool("blockCenter", "Attach block centre (not insertion point)", s.block_center),
                Field::Choice(
                    "leaderType",
                    "Leader type",
                    match s.leader_type {
                        cadcraft_doc::LeaderType::Straight => "straight",
                        cadcraft_doc::LeaderType::Spline => "spline",
                        cadcraft_doc::LeaderType::None => "none",
                    }
                    .to_string(),
                    vec!["straight".to_string(), "spline".to_string(), "none".to_string()],
                ),
                Field::KeyValueTable("blockAttribs", "Default attribute values", s.block_attribs.clone()),
            ],
        })
        .collect();
    if styles.is_empty() {
        let s = cadcraft_doc::MLeaderStyle::default();
        styles.push(Style { name: s.name, fields: Vec::new() });
    }
    let current = d.header.str("CMLEADERSTYLE", "Standard");
    style_manager(ctx, open, "Multileader Style", "mleaderstyle", &current, &styles, None)
}

/// Numeric (incl. 0/255 small-integer) field, label, DimStyle field accessor.
type DimField = (&'static str, &'static str, fn(&cadcraft_doc::DimStyle) -> f64);
/// Fields shown as plain numbers, alongside the colour, arrow/block, linetype and lineweight
/// pickers below. This remains a flat field list, not the seven-tab dimension-style layout.
const DIM_NUM_FIELDS: &[DimField] = &[
    ("scale", "Overall scale (DIMSCALE)", |s| s.scale),
    ("arrowSize", "Arrowhead size", |s| s.arrow_size),
    ("extOffset", "Extension line offset from origin", |s| s.ext_offset),
    ("extExtend", "Extension line extend beyond dim line", |s| s.ext_extend),
    ("textHeight", "Text height", |s| s.text_height),
    ("textGap", "Text gap", |s| s.text_gap),
    ("decimals", "Decimal places", |s| f64::from(s.decimals)),
    ("angularDecimals", "Angular decimal places (-1 = match linear)", |s| f64::from(s.angular_decimals)),
    ("linearFactor", "Linear scale factor (DIMLFAC)", |s| s.linear_factor),
    ("textAbove", "Text position (0 centred, 1 above)", |s| f64::from(s.text_above)),
    ("tickSize", "Tick size (0 = arrowheads)", |s| s.tick_size),
    ("centerMark", "Centre mark size (negative = lines)", |s| s.center_mark),
    ("zeroSuppression", "Zero suppression bits (DIMZIN)", |s| f64::from(s.zero_suppression)),
    ("tolPlus", "Tolerance plus", |s| s.tol_plus),
    ("tolMinus", "Tolerance minus", |s| s.tol_minus),
    ("baselineSpacing", "Baseline spacing", |s| s.baseline_spacing),
    ("dimLineExtend", "Dimension line extension", |s| s.dim_line_extend),
    ("round", "Rounding increment (0 = none)", |s| s.round),
    ("fractionFormat", "Fraction format (0 horiz, 1 diag, 2 none)", |s| f64::from(s.fraction_format)),
    ("tolDecimals", "Tolerance decimal places", |s| f64::from(s.tol_decimals)),
    ("tolScale", "Tolerance text height factor", |s| s.tol_scale),
    ("tolZeroSuppression", "Tolerance zero suppression", |s| f64::from(s.tol_zero_suppression)),
    ("altTolDecimals", "Alternate tolerance decimal places", |s| f64::from(s.alt_tol_decimals)),
    ("altTolZeroSuppression", "Alternate tolerance zero suppression", |s| f64::from(s.alt_tol_zero_suppression)),
    ("altFactor", "Alternate units factor", |s| s.alt_factor),
    ("altDecimals", "Alternate units decimal places", |s| f64::from(s.alt_decimals)),
    ("altRound", "Alternate units rounding (0 = none)", |s| s.alt_round),
    ("altUnit", "Alternate unit format", |s| f64::from(s.alt_unit)),
    ("altZeroSuppression", "Alternate units zero suppression", |s| f64::from(s.alt_zero_suppression)),
    ("angularUnit", "Angular unit format (0 dec…3 radians)", |s| f64::from(s.angular_unit)),
    ("textVerticalPos", "Text vertical position (text heights)", |s| s.text_vertical_pos),
    ("tolJust", "Tolerance vertical place (0 bottom…2 top)", |s| f64::from(s.tol_just)),
    ("angularZeroSuppression", "Angular zero suppression bits", |s| f64::from(s.angular_zero_suppression)),
    ("arcSymbol", "Arc length symbol (0 before, 1 above, 2 none)", |s| f64::from(s.arc_symbol)),
    ("fixedExtLength", "Fixed extension line length", |s| s.fixed_ext_length),
    ("jogAngle", "Jog angle (degrees, radius jog dimensions)", |s| s.jog_angle),
];
/// Boolean fields shown as checkboxes.
const DIM_BOOL_FIELDS: &[(&str, &str, fn(&cadcraft_doc::DimStyle) -> bool)] = &[
    ("textInsideHorizontal", "Text inside extension lines horizontal", |s| s.text_inside_horizontal),
    ("textOutsideHorizontal", "Text outside extension lines horizontal", |s| s.text_outside_horizontal),
    ("tolerance", "Show tolerances", |s| s.tolerance),
    ("limits", "Show limits instead of the measurement", |s| s.limits),
    ("annotative", "Annotative", |s| s.annotative),
    ("suppressExt1", "Suppress extension line 1", |s| s.suppress_ext1),
    ("suppressExt2", "Suppress extension line 2", |s| s.suppress_ext2),
    ("suppressDim1", "Suppress dimension line 1 and its arrow", |s| s.suppress_dim1),
    ("suppressDim2", "Suppress dimension line 2 and its arrow", |s| s.suppress_dim2),
    ("textInside", "Text always between extension lines", |s| s.text_inside),
    ("suppressOutsideArrows", "Suppress arrowheads that don't fit inside", |s| s.suppress_outside_arrows),
    ("forceLineInside", "Dimension line forced between extension lines", |s| s.force_line_inside),
    ("userPositionedText", "Cursor positions text during creation", |s| s.user_positioned_text),
    ("fixedExt", "Fixed-length extension lines", |s| s.fixed_ext),
    ("alt", "Show alternate units", |s| s.alt),
];

fn dimstyle(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Dimension Style Manager", open);
        return None;
    };
    let text_styles: Vec<String> = d.text_styles.iter().map(|s| s.name.clone()).collect();
    // Offer only arrowheads the current renderer implements. Existing custom names remain
    // untouched in the drawing, but their block geometry cannot yet be rendered as an arrow.
    let arrows: Vec<String> = [
        "_ClosedFilled",
        "_ClosedBlank",
        "_Closed",
        "_Dot",
        "_DotSmall",
        "_DotBlank",
        "_Oblique",
        "_ArchTick",
        "_Open",
        "_Open90",
        "_Open30",
        "_Origin",
        "_Origin2",
        "_Small",
        "_BoxFilled",
        "_BoxBlank",
        "_DatumFilled",
        "_DatumBlank",
        "_Integral",
        "_None",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    let linetypes: Vec<String> = ["ByLayer", "ByBlock"]
        .into_iter()
        .map(str::to_string)
        .chain(d.linetypes.iter().filter(|l| !["bylayer", "byblock"].contains(&l.name.to_ascii_lowercase().as_str())).map(|l| l.name.clone()))
        .collect();
    let mut styles: Vec<Style> = d
        .dim_styles
        .iter()
        .map(|s| {
            let mut fields = vec![
                Field::DxfLineweight("dimLineweight", "Dimension lineweight", s.dim_lineweight),
                Field::DxfLineweight("extLineweight", "Extension lineweight", s.ext_lineweight),
                Field::Color("dimLineColor", "Dimension line color", s.dim_line_color),
                Field::Color("extLineColor", "Extension line color", s.ext_line_color),
                Field::Color("textColor", "Dimension text color", s.text_color),
                Field::Color("textFillColor", "Text fill color", s.text_fill_color),
                Field::Num("textFill", "Text background (0 none, 1 drawing, 2 fill color)", f64::from(s.text_fill)),
                Field::NameChoice("arrowBlock", "Main arrow (DIMBLK)", s.arrow_block.clone(), arrows.clone(), "Closed filled (default)"),
                Field::NameChoice("arrowBlock1", "First arrow (DIMBLK1)", s.arrow_block1.clone(), arrows.clone(), "Use main arrow (DIMBLK)"),
                Field::NameChoice("arrowBlock2", "Second arrow (DIMBLK2)", s.arrow_block2.clone(), arrows.clone(), "Use main arrow (DIMBLK)"),
                Field::NameChoice(
                    "leaderArrowBlock",
                    "Leader arrow (DIMLDRBLK)",
                    s.leader_arrow_block.clone(),
                    arrows.clone(),
                    "Closed filled (default)",
                ),
                Field::NameChoice("dimLinetype", "Dimension linetype", s.dim_linetype.clone(), linetypes.clone(), "ByBlock (default)"),
                Field::NameChoice("extLinetype1", "First extension linetype", s.ext_linetype1.clone(), linetypes.clone(), "ByBlock (default)"),
                Field::NameChoice("extLinetype2", "Second extension linetype", s.ext_linetype2.clone(), linetypes.clone(), "ByBlock (default)"),
            ];
            fields.extend([
                Field::NumericChoice(
                    "linearUnit",
                    "Linear unit format (DIMLUNIT)",
                    s.linear_unit,
                    &[
                        (1, "Scientific"),
                        (2, "Decimal"),
                        (3, "Engineering"),
                        (4, "Architectural"),
                        (5, "Fractional"),
                        (6, "Windows desktop (decimal fallback)"),
                    ],
                ),
                Field::NumericChoice(
                    "textJust",
                    "Text justification (DIMJUST)",
                    s.text_just,
                    &[
                        (0, "Centered between extension lines"),
                        (1, "Next to extension line 1"),
                        (2, "Next to extension line 2"),
                        (3, "Above and aligned with extension line 1"),
                        (4, "Above and aligned with extension line 2"),
                    ],
                ),
                Field::NumericChoice(
                    "fit",
                    "Fit priority (DIMATFIT)",
                    s.fit,
                    &[
                        (0, "Both text and arrows outside"),
                        (1, "Arrows first, then text"),
                        (2, "Text first, then arrows"),
                        (3, "Whichever fits best"),
                    ],
                ),
            ]);
            fields.extend(DIM_NUM_FIELDS.iter().map(|(key, label, get)| Field::Num(key, label, get(s))));
            fields.push(Field::Choice("textStyle", "Text style", s.text_style.clone(), text_styles.clone()));
            fields.extend(DIM_BOOL_FIELDS.iter().map(|(key, label, get)| Field::Bool(key, label, get(s))));
            Style { name: s.name.clone(), fields }
        })
        .collect();
    if styles.is_empty() {
        let s = cadcraft_doc::DimStyle::default();
        styles.push(Style { name: s.name, fields: Vec::new() });
    }
    let current = d.header.str("DIMSTYLE", "Standard");
    style_manager(ctx, open, "Dimension Style Manager", "dimstyle", &current, &styles, Some((DIMSTYLE_TABS, dimstyle_tab)))
}

/// A style list (set current, new) beside the selected style's properties. `cmd` takes
/// `{name, <field>: value, current?}`. `tabs`, when given, is AutoCAD's named tab bar (e.g.
/// DimStyle's Lines / Symbols and Arrows / Text / Fit / Primary Units / Alternate Units /
/// Tolerances) plus the function mapping a field key to its tab index; the other style managers
/// pass `None` and keep the flat single-page grid.
fn style_manager(
    ctx: &egui::Context,
    open: &mut bool,
    title: &str,
    cmd: &'static str,
    current: &str,
    styles: &[Style],
    tabs: Option<(&'static [&'static str], fn(&str) -> usize)>,
) -> Action {
    let t = Tokens::get();
    let sel_key = format!("{cmd}_sel");
    let new_key = format!("{cmd}_new");
    let mut sel = temp::<String>(ctx, &sel_key).filter(|s| styles.iter().any(|x| x.name == *s)).unwrap_or_else(|| current.to_string());
    let mut new_name = temp::<String>(ctx, &new_key).unwrap_or_default();
    let mut action = None;
    egui::Window::new(title).open(open).default_size(vec2(520.0, 280.0)).resizable(true).show(ctx, |ui| {
        ui.label(RichText::new(format!("Current style: {current}")).color(t.text_dim));
        if cmd == "dimstyle" {
            ui.label("Custom arrow blocks are preserved, but currently render as closed filled.");
        }
        ui.separator();
        ui.columns(2, |cols| {
            let [left, right] = cols else { return };
            left.label(RichText::new("Styles").strong());
            egui::ScrollArea::vertical().id_salt((cmd, "list")).max_height(160.0).auto_shrink([false, true]).show(left, |ui| {
                for s in styles {
                    let mut label = RichText::new(&s.name);
                    if s.name.eq_ignore_ascii_case(current) {
                        label = label.strong();
                    }
                    if ui.selectable_label(s.name == sel, label).clicked() {
                        sel = s.name.clone();
                    }
                }
            });
            if left.add_enabled(!sel.eq_ignore_ascii_case(current), egui::Button::new("Set Current")).clicked() {
                action = Some((cmd, json!({ "name": sel })));
            }
            left.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut new_name).hint_text("New style name").desired_width(120.0)).on_hover_text("New style name");
                let name = new_name.trim().to_string();
                let ok = !name.is_empty() && !styles.iter().any(|s| s.name.eq_ignore_ascii_case(&name));
                if ui.add_enabled(ok, egui::Button::new("New")).clicked() {
                    action = Some((cmd, json!({ "name": name, "current": false })));
                    sel = name;
                    new_name.clear();
                }
            });
            right.label(RichText::new(format!("Properties of {sel}")).strong());
            let Some(style) = styles.iter().find(|s| s.name == sel) else { return };
            let tab_key = format!("{cmd}_tab");
            let selected_tab = tabs.map(|(names, _)| {
                let saved = temp::<usize>(right.ctx(), &tab_key).unwrap_or(0);
                let mut sel_tab = saved.min(names.len().saturating_sub(1));
                right.horizontal_wrapped(|ui| {
                    for (i, name) in names.iter().enumerate() {
                        if ui.selectable_label(i == sel_tab, *name).clicked() {
                            sel_tab = i;
                        }
                    }
                });
                right.separator();
                set_temp(right.ctx(), &tab_key, sel_tab);
                sel_tab
            });
            egui::ScrollArea::vertical().id_salt((cmd, "props_scroll")).max_height(400.0).auto_shrink([false, true]).show(right, |ui| {
                egui::Grid::new((cmd, "props")).num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                    for f in &style.fields {
                        if let (Some((_, tab_of)), Some(wanted)) = (tabs, selected_tab)
                            && tab_of(f.key()) != wanted
                        {
                            continue;
                        }
                        let change = match f {
                            Field::Num(key, label, v) => {
                                // Not clamped to >= 0 here: some fields are meaningfully negative
                                // (DimStyle's centre mark size, angular decimals' -1 sentinel, text
                                // vertical position) and the engine's own command validates range
                                // per field anyway (reported on the command line if rejected).
                                let field_label = ui.label(*label);
                                num_field(ui, (cmd, &style.name, *key), *v, Some(field_label.id)).map(|v| (*key, json!(v)))
                            }
                            Field::Bool(key, label, v) => {
                                ui.label("");
                                let mut b = *v;
                                ui.checkbox(&mut b, *label).changed().then(|| (*key, json!(b)))
                            }
                            Field::Choice(key, label, v, choices) => {
                                let field_label = ui.label(*label);
                                let mut picked = None;
                                egui::ComboBox::from_id_salt((cmd, *key))
                                    .selected_text(v.as_str())
                                    .show_ui(ui, |ui| {
                                        for c in choices {
                                            if ui.selectable_label(c == v, c).clicked() && c != v {
                                                picked = Some(c.clone());
                                            }
                                        }
                                    })
                                    .response
                                    .labelled_by(field_label.id);
                                picked.map(|c| (*key, json!(c)))
                            }
                            Field::NumericChoice(key, label, value, choices) => {
                                let field_label = ui.label(*label);
                                let shown = choices
                                    .iter()
                                    .find(|(code, _)| code == value)
                                    .map_or_else(|| format!("Unsupported ({value})"), |(_, label)| (*label).to_string());
                                let mut picked = None;
                                egui::ComboBox::from_id_salt((cmd, &style.name, *key))
                                    .selected_text(shown)
                                    .show_ui(ui, |ui| {
                                        for (code, label) in *choices {
                                            if ui.selectable_label(code == value, *label).clicked() && code != value {
                                                picked = Some(*code);
                                            }
                                        }
                                    })
                                    .response
                                    .labelled_by(field_label.id);
                                picked.map(|code| (*key, json!(code)))
                            }
                            Field::Color(key, label, value) => {
                                let field_label = ui.label(*label);
                                let id = egui::Id::unique((cmd, &style.name, *key));
                                let mut picked = None;
                                egui::ComboBox::from_id_salt(id)
                                    .selected_text(value.name())
                                    .height(420.0)
                                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                                    .show_ui(ui, |ui| {
                                        picked = crate::layers::color_palette(ui, id, *value, true);
                                        if picked.is_some() {
                                            ui.close();
                                        }
                                    })
                                    .response
                                    .labelled_by(field_label.id);
                                picked.map(|color| (*key, json!(color)))
                            }
                            Field::NameChoice(key, label, value, choices, default) => {
                                let field_label = ui.label(*label);
                                let mut picked = None;
                                egui::ComboBox::from_id_salt((cmd, &style.name, *key))
                                    .selected_text(if value.is_empty() { *default } else { value.as_str() })
                                    .show_ui(ui, |ui| {
                                        if ui.selectable_label(value.is_empty(), *default).clicked() && !value.is_empty() {
                                            picked = Some(String::new());
                                        }
                                        for name in choices {
                                            if ui.selectable_label(name == value, name).clicked() && name != value {
                                                picked = Some(name.clone());
                                            }
                                        }
                                    })
                                    .response
                                    .labelled_by(field_label.id);
                                picked.map(|name| (*key, json!(name)))
                            }
                            Field::DxfLineweight(key, label, value) => {
                                use cadcraft_doc::Lineweight;
                                let field_label = ui.label(*label);
                                let mut picked = None;
                                egui::ComboBox::from_id_salt((cmd, &style.name, *key))
                                    .selected_text(Lineweight::from_dxf(*value).name())
                                    .show_ui(ui, |ui| {
                                        let options = [Lineweight::ByLayer, Lineweight::ByBlock, Lineweight::Default]
                                            .into_iter()
                                            .chain(Lineweight::STANDARD.into_iter().map(Lineweight::Mm100));
                                        for weight in options {
                                            let code = weight.to_dxf();
                                            if ui.selectable_label(code == *value, weight.name()).clicked() && code != *value {
                                                picked = Some(code);
                                            }
                                        }
                                    })
                                    .response
                                    .labelled_by(field_label.id);
                                picked.map(|code| (*key, json!(code)))
                            }
                            Field::BlockChoice(key, label, v, choices) => {
                                const NONE_LABEL: &str = "(MText)";
                                ui.label(*label);
                                let shown = v.as_deref().unwrap_or(NONE_LABEL);
                                let mut picked = None;
                                egui::ComboBox::from_id_salt((cmd, *key)).selected_text(shown).show_ui(ui, |ui| {
                                    if ui.selectable_label(v.is_none(), NONE_LABEL).clicked() && v.is_some() {
                                        picked = Some(None);
                                    }
                                    for c in choices {
                                        if ui.selectable_label(v.as_deref() == Some(c.as_str()), c).clicked() && v.as_deref() != Some(c.as_str()) {
                                            picked = Some(Some(c.clone()));
                                        }
                                    }
                                });
                                picked.map(|c| (*key, c.map_or(Value::Null, |c| json!(c))))
                            }
                            Field::KeyValueTable(key, label, values) => {
                                ui.label(*label);
                                let mut changed = None;
                                ui.vertical(|ui| {
                                    let draft_id = format!("{cmd}_{}_{key}_kv", style.name);
                                    let mut rows: Vec<(String, String)> = temp::<Vec<(String, String)>>(ui.ctx(), &draft_id)
                                        .unwrap_or_else(|| values.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
                                    let mut remove_at = None;
                                    let mut edited = false;
                                    for (i, (rk, rv)) in rows.iter_mut().enumerate() {
                                        ui.horizontal(|ui| {
                                            if ui.add(egui::TextEdit::singleline(rk).desired_width(90.0).hint_text(crate::tl!("Tag"))).changed() {
                                                edited = true;
                                            }
                                            if ui.add(egui::TextEdit::singleline(rv).desired_width(140.0).hint_text(crate::tl!("Value"))).changed() {
                                                edited = true;
                                            }
                                            if ui.small_button("✕").on_hover_text(crate::tl!("Remove")).clicked() {
                                                remove_at = Some(i);
                                            }
                                        });
                                    }
                                    if let Some(i) = remove_at {
                                        rows.remove(i);
                                        edited = true;
                                    }
                                    let at_limit = rows.len() >= cadcraft_doc::MLeaderStyle::MAX_BLOCK_ATTRIBS;
                                    if ui.add_enabled(!at_limit, egui::Button::new(crate::tl!("+ Add attribute"))).clicked() {
                                        rows.push((String::new(), String::new()));
                                        edited = true;
                                    }
                                    if edited {
                                        let map: std::collections::BTreeMap<String, String> = rows
                                            .iter()
                                            .filter(|(k, _)| !k.trim().is_empty())
                                            .map(|(k, v)| (k.trim().to_string(), v.clone()))
                                            .collect();
                                        changed = Some(json!(map));
                                    }
                                    set_temp(ui.ctx(), &draft_id, rows);
                                });
                                changed.map(|m| (*key, m))
                            }
                        };
                        if let Some((key, v)) = change {
                            action = Some((cmd, json!({ "name": style.name, key: v, "current": false })));
                        }
                        ui.end_row();
                    }
                });
            });
        });
    });
    set_temp(ctx, &sel_key, sel);
    set_temp(ctx, &new_key, new_name);
    action
}

// ---------- Page Setup Manager ----------

/// Page Setup Manager over layouts sorted by tab order; returns the selected setup command.
fn page_setup(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Page Setup Manager", open);
        return None;
    };
    let mut layouts: Vec<(u32, String, cadcraft_doc::PageSetup)> = d.layouts.iter().map(|l| (l.tab_order, l.name.clone(), l.page.clone())).collect();
    layouts.sort_by_key(|l| l.0);
    let shown = app.session.layout_space().layout().map(str::to_string);
    let mut sel = temp::<String>(ctx, "pagesetup_sel")
        .filter(|s| layouts.iter().any(|l| l.1 == *s))
        .or(shown)
        .or_else(|| layouts.first().map(|l| l.1.clone()))
        .unwrap_or_default();
    let mut action = None;
    let choices = PageChoices::new(ctx, d);
    egui::Window::new("Page Setup Manager").open(open).default_size(vec2(560.0, 300.0)).resizable(true).show(ctx, |ui| {
        if layouts.is_empty() {
            ui.label("This drawing has no layouts.");
            return;
        }
        ui.columns(2, |cols| {
            let [left, right] = cols else { return };
            left.label(RichText::new("Layouts").strong());
            egui::ScrollArea::vertical().id_salt("pagesetup_list").max_height(200.0).auto_shrink([false, true]).show(left, |ui| {
                for (_, name, _) in &layouts {
                    if ui.selectable_label(*name == sel, name).clicked() {
                        sel = name.clone();
                    }
                }
            });
            let Some((_, name, page)) = layouts.iter().find(|l| l.1 == sel) else { return };
            right.label(RichText::new(format!("Page setup of {name}")).strong());
            // Layout plotting always prints the whole sheet, so only that area is offered.
            let rows = PageRows { areas: &["layout"], scale: true, center: true };
            egui::Grid::new("pagesetup_grid").num_columns(2).spacing(vec2(10.0, 6.0)).show(right, |ui| {
                if let Some((k, v)) = page_rows(ui, egui::Id::unique(("pagesetup", name)), page, &rows, &choices, None) {
                    let mut params = json!({ "layout": name });
                    if let Some(obj) = params.as_object_mut() {
                        for (pk, pv) in page_change_entries(k, &v) {
                            obj.insert(pk.to_string(), pv);
                        }
                    }
                    action = Some(("pagesetup", params));
                }
            });
            let (w, h) = if page.landscape { (page.height_mm, page.width_mm) } else { (page.width_mm, page.height_mm) };
            right.label(RichText::new(format!("{w:.1} × {h:.1} mm")).color(t.text_dim));
        });
    });
    set_temp(ctx, "pagesetup_sel", sel);
    action
}

/// Which page-setup rows a dialog shows.
struct PageRows {
    /// Plot area choices (`plotArea` values).
    areas: &'static [&'static str],
    scale: bool,
    center: bool,
}

/// The devices and plot style tables the page-setup rows offer.
struct PageChoices {
    devices: std::sync::Arc<Vec<cadcraft_doc::PlotterConfig>>,
    styles: Vec<String>,
}

impl PageChoices {
    fn new(ctx: &egui::Context, d: &cadcraft_doc::Drawing) -> Self {
        let mut devices = (*device_choices(ctx)).clone();
        devices.extend((*system_printer_devices(ctx)).iter().cloned());
        PageChoices { devices: std::sync::Arc::new(devices), styles: cadcraft_doc::plot_style_table_names(d) }
    }
}

/// The plotter devices (built-in, then the user's files), read again at most every 2 s: the
/// dialogs ask every frame and user devices are files.
fn device_choices(ctx: &egui::Context) -> std::sync::Arc<Vec<cadcraft_doc::PlotterConfig>> {
    type Cached = (f64, std::sync::Arc<Vec<cadcraft_doc::PlotterConfig>>);
    let now = crate::now_ms();
    if let Some((at, list)) = temp::<Cached>(ctx, "plot_devices")
        && now - at < 2000.0
    {
        return list;
    }
    let list = std::sync::Arc::new(cadcraft_engine::cmd::plotters::devices());
    set_temp::<Cached>(ctx, "plot_devices", (now, list.clone()));
    list
}

/// Installed OS printers, listed after the devices above (F14: real system-printer support
/// without unsafe OS-spooler FFI, see `cadcraft_engine::cmd::plotters::system_devices`). Read
/// again at most every 10 s: enumerating them shells out to the OS, heavier than reading a
/// plotter file.
fn system_printer_devices(ctx: &egui::Context) -> std::sync::Arc<Vec<cadcraft_doc::PlotterConfig>> {
    type Cached = (f64, std::sync::Arc<Vec<cadcraft_doc::PlotterConfig>>);
    let now = crate::now_ms();
    if let Some((at, list)) = temp::<Cached>(ctx, "plot_system_printers")
        && now - at < 10_000.0
    {
        return list;
    }
    let list = std::sync::Arc::new(cadcraft_engine::cmd::plotters::system_devices());
    set_temp::<Cached>(ctx, "plot_system_printers", (now, list.clone()));
    list
}

/// A page setup's device, or `"None"` (plot to PDF on the page's paper).
fn device_label(page: &cadcraft_doc::PageSetup) -> &str {
    if page.device.trim().is_empty() { "None" } else { page.device.as_str() }
}

/// A page setup's plot style table, or `"None"`.
fn style_label(page: &cadcraft_doc::PageSetup) -> &str {
    if cadcraft_doc::no_plot_style_table(&page.plot_style_table) { "None" } else { page.plot_style_table.as_str() }
}

fn area_label(a: &str) -> &str {
    match a {
        "layout" => "Layout",
        "extents" => "Extents",
        "display" => "Display",
        "limits" => "Limits",
        "window" => "Window",
        "view" => "View",
        other => other,
    }
}

/// A plot scale typed as a number (paper units per drawing unit) or a ratio such as `1:50`.
fn parse_ratio(t: &str) -> Option<f64> {
    let v = match t.trim().split_once([':', '/']) {
        Some((a, b)) => a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok()?,
        None => t.trim().trim_end_matches(['x', 'X']).parse().ok()?,
    };
    (v.is_finite() && v > 0.0).then_some(v)
}

/// The Scale row's preset list (paper units per drawing unit), the common ratios offered by
/// AutoCAD's own Plot/Page Setup scale dropdown, smallest to largest, 1:1 in the middle; "Custom"
/// (not a list entry) covers any ratio the text field beside it holds that isn't one of these.
const SCALE_LIST: &[(&str, f64)] = &[
    ("1:100", 0.01),
    ("1:50", 0.02),
    ("1:40", 0.025),
    ("1:30", 1.0 / 30.0),
    ("1:25", 0.04),
    ("1:20", 0.05),
    ("1:16", 0.0625),
    ("1:10", 0.1),
    ("1:8", 0.125),
    ("1:5", 0.2),
    ("1:4", 0.25),
    ("1:2", 0.5),
    ("1:1", 1.0),
    ("2:1", 2.0),
    ("4:1", 4.0),
    ("10:1", 10.0),
    ("100:1", 100.0),
];

/// `scale`'s [`SCALE_LIST`] label, or `"Custom"` when it matches none of them.
fn scale_list_label(scale: f64) -> &'static str {
    SCALE_LIST.iter().find(|(_, v)| (*v - scale).abs() <= scale.max(1.0) * 1e-9).map_or("Custom", |(n, _)| n)
}

/// The page-setup rows (device, paper, orientation, plot area, fit, scale, center, lineweights,
/// transparency, plot style table) shared by the Page Setup Manager and the Plot dialog, inside a
/// two-column grid. Returns the setting the user changed as a `pagesetup` parameter (`device`,
/// `paper`, `landscape`, `plotArea`, `scaleToFit`, `scale`, `center`, `lineweights`,
/// `plotTransparency` or `plotStyleTable`).
fn page_rows(
    ui: &mut egui::Ui,
    salt: egui::Id,
    page: &cadcraft_doc::PageSetup,
    rows: &PageRows,
    choices: &PageChoices,
    placement: Option<(&mut bool, &mut [f64; 2], bool)>,
) -> Option<(&'static str, Value)> {
    let mut change = None;
    ui.label("Printer/plotter");
    egui::ComboBox::from_id_salt(salt.with("device")).selected_text(device_label(page)).width(190.0).show_ui(ui, |ui| {
        if ui.selectable_label(device_label(page) == "None", "None").on_hover_text("PDF on the paper chosen below").clicked()
            && device_label(page) != "None"
        {
            change = Some(("device", json!("None")));
        }
        for dev in choices.devices.iter() {
            let on = dev.name.eq_ignore_ascii_case(&page.device);
            if ui.selectable_label(on, &dev.name).on_hover_text(format!("{} ({})", dev.description, dev.output.as_str().to_uppercase())).clicked()
                && !on
            {
                change = Some(("device", json!(dev.name)));
            }
        }
    });
    ui.end_row();
    // The device's papers, else the standard sizes.
    let device = choices.devices.iter().find(|dv| dv.name.eq_ignore_ascii_case(&page.device));
    ui.label("Paper size");
    egui::ComboBox::from_id_salt(salt.with("paper")).selected_text(page.paper.as_str()).width(190.0).show_ui(ui, |ui| match device {
        Some(dev) => {
            for p in &dev.papers {
                if ui.selectable_label(p.name == page.paper, &p.name).clicked() && p.name != page.paper {
                    change = Some(("paper", json!(p.name)));
                }
            }
        }
        None => {
            for p in cadcraft_render::PAPER_SIZES {
                if ui.selectable_label(p.name == page.paper, p.name).clicked() && p.name != page.paper {
                    change = Some(("paper", json!(p.name)));
                }
            }
            let is_custom = cadcraft_render::paper_size(&page.paper).is_none();
            if ui.selectable_label(is_custom, "Custom").on_hover_text("Type a width and height below").clicked() && !is_custom {
                change = Some(("customSize", json!({ "width": page.width_mm, "height": page.height_mm })));
            }
        }
    });
    ui.end_row();
    // A custom size (no device) types its own width/height; PAGESETUP's `width`/`height` already
    // took this directly, but no dialog offered it (same gap class as Display plot styles).
    if device.is_none() && cadcraft_render::paper_size(&page.paper).is_none() {
        for (i, label) in [(0, "Custom width (mm)"), (1, "Custom height (mm)")] {
            let field_label = ui.label(label);
            let current = if i == 0 { page.width_mm } else { page.height_mm };
            if let Some(v) = num_field(ui, salt.with(("custom_size", i)), current, Some(field_label.id)).filter(|v| v.is_finite() && *v > 0.0) {
                let (w, h) = if i == 0 { (v, page.height_mm) } else { (page.width_mm, v) };
                change = Some(("customSize", json!({ "width": w, "height": h })));
            }
            ui.end_row();
        }
    }
    ui.label("Orientation");
    ui.horizontal(|ui| {
        if ui.radio(!page.landscape, "Portrait").clicked() && page.landscape {
            change = Some(("landscape", json!(false)));
        }
        if ui.radio(page.landscape, "Landscape").clicked() && !page.landscape {
            change = Some(("landscape", json!(true)));
        }
    });
    ui.end_row();
    ui.label("Plot area");
    ui.add_enabled_ui(rows.areas.len() > 1, |ui| {
        egui::ComboBox::from_id_salt(salt.with("area")).selected_text(area_label(&page.plot_area)).show_ui(ui, |ui| {
            for a in rows.areas {
                if ui.selectable_label(page.plot_area == *a, area_label(a)).clicked() && page.plot_area != *a {
                    change = Some(("plotArea", json!(a)));
                }
            }
        });
    });
    ui.end_row();
    ui.label("");
    let mut fit = page.scale_to_fit;
    if ui.checkbox(&mut fit, "Fit to paper").changed() {
        change = Some(("scaleToFit", json!(fit)));
    }
    ui.end_row();
    if let Some((center, offset_mm, supported)) = placement {
        ui.label("Plot offset");
        ui.add_enabled_ui(supported, |ui| ui.checkbox(center, "Center the plot")).response.on_hover_text(if supported {
            "Center the plotted model bounds on the printable area"
        } else {
            "Model-space offset placement is not supported by SVG"
        });
        ui.end_row();
        for (i, label) in [(0, "X offset (mm)"), (1, "Y offset (mm)")] {
            let field_label = ui.label(label);
            ui.add_enabled_ui(supported && !*center, |ui| {
                if let Some(v) = num_field(ui, ("plot_offset", i), offset_mm[i], Some(field_label.id)) {
                    offset_mm[i] = v;
                }
            })
            .response
            .on_hover_text("Distance from the printable area's lower-left corner; values range from −100000 to 100000 mm");
            ui.end_row();
        }
        if supported && !*center && offset_mm.iter().any(|v| !v.is_finite() || v.abs() > cadcraft_render::paper::MAX_PLOT_OFFSET_MM) {
            ui.label("");
            ui.colored_label(Tokens::get().warn, "Offsets must be within ±100000 mm");
            ui.end_row();
        }
    }
    if rows.scale {
        let label = ui.label("Scale");
        ui.add_enabled_ui(!page.scale_to_fit, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(salt.with("scale_list")).selected_text(scale_list_label(page.scale)).width(90.0).show_ui(ui, |ui| {
                    for (name, ratio) in SCALE_LIST {
                        if ui.selectable_label(scale_list_label(page.scale) == *name, *name).clicked() && page.scale != *ratio {
                            change = Some(("scale", json!(*ratio)));
                        }
                    }
                    ui.selectable_label(scale_list_label(page.scale) == "Custom", "Custom")
                        .on_hover_text("Type any ratio in the field beside this list");
                });
                if let Some(v) = expr_field(ui, salt.with("scale"), &fmt_num(page.scale), Some(label.id)).and_then(|t| parse_ratio(&t)) {
                    change = Some(("scale", json!(v)));
                }
            });
        })
        .response
        .on_hover_text("Paper units per drawing unit, or a ratio such as 1:50");
        ui.end_row();
    }
    if rows.center {
        ui.label("");
        let mut center = page.center;
        if ui.checkbox(&mut center, "Center the plot").changed() {
            change = Some(("center", json!(center)));
        }
        ui.end_row();
    }
    ui.label("");
    let mut lw = page.lineweights;
    if ui.checkbox(&mut lw, "Plot object lineweights").changed() {
        change = Some(("lineweights", json!(lw)));
    }
    ui.end_row();
    ui.label("");
    let mut transparency = page.plot_transparency;
    if ui
        .checkbox(&mut transparency, "Plot transparency")
        .on_hover_text("Plot objects with their transparency (PLOTTRANSPARENCYOVERRIDE can override it)")
        .changed()
    {
        change = Some(("plotTransparency", json!(transparency)));
    }
    ui.end_row();
    ui.label("Plot style table");
    egui::ComboBox::from_id_salt(salt.with("styles")).selected_text(style_label(page)).width(190.0).show_ui(ui, |ui| {
        if ui.selectable_label(style_label(page) == "None", "None").clicked() && style_label(page) != "None" {
            change = Some(("plotStyleTable", json!("None")));
        }
        for name in &choices.styles {
            let on = name.eq_ignore_ascii_case(&page.plot_style_table);
            if ui.selectable_label(on, name).clicked() && !on {
                change = Some(("plotStyleTable", json!(name)));
            }
        }
    });
    ui.end_row();
    ui.label("");
    let has_table = style_label(page) != "None";
    let mut display_styles = page.show_plot_styles;
    ui.add_enabled_ui(has_table, |ui| ui.checkbox(&mut display_styles, crate::tl!("Display plot styles")))
        .response
        .on_hover_text("Draw the layout with its plot style table applied, on screen and in PNG/SVG exports");
    if has_table && display_styles != page.show_plot_styles {
        change = Some(("displayPlotStyles", json!(display_styles)));
    }
    ui.end_row();
    change
}

/// A [`page_rows`] change as the real `pagesetup` parameter(s) it sets: a custom-size change
/// (`"customSize"`, a dialog-only key) becomes the two parameters PAGESETUP actually takes,
/// `width` and `height`, together; every other change is already a real parameter name.
fn page_change_entries(key: &'static str, v: &Value) -> Vec<(&'static str, Value)> {
    match key {
        "customSize" => {
            vec![("width", v.get("width").cloned().unwrap_or(json!(210.0))), ("height", v.get("height").cloned().unwrap_or(json!(297.0)))]
        }
        _ => vec![(key, v.clone())],
    }
}

/// Apply a [`page_rows`] change to a page setup held by a dialog.
/// Device and paper changes follow PAGESETUP's rules (`plotters::page_device`): a device brings
/// its papers, orientation and printable areas.
fn apply_page_change(page: &mut cadcraft_doc::PageSetup, key: &str, v: &Value) {
    use cadcraft_engine::cmd::plotters::page_device;
    match key {
        "device" => {
            let _ = page_device("plot", &json!({ "device": v }), page);
        }
        "paper" => {
            // A device's paper, else a standard size (no device).
            if !page_device("plot", &json!({ "paper": v }), page).unwrap_or(false)
                && let Some(ps) = v.as_str().and_then(cadcraft_render::paper_size)
            {
                page.paper = ps.name.into();
                page.width_mm = ps.width_mm;
                page.height_mm = ps.height_mm;
            }
        }
        "plotStyleTable" => page.plot_style_table = v.as_str().unwrap_or_default().chars().take(260).collect(),
        "plotArea" => page.plot_area = v.as_str().unwrap_or("extents").into(),
        "scale" => page.scale = v.as_f64().filter(|s| s.is_finite() && *s > 0.0).unwrap_or(page.scale),
        "customSize" => {
            // Mirrors PAGESETUP's own custom-size normalization (`cmd/layout.rs::run_pagesetup`):
            // width/height are kept portrait (width <= height); `landscape` rotates it for display.
            let w = v.get("width").and_then(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0).unwrap_or(page.width_mm);
            let h = v.get("height").and_then(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0).unwrap_or(page.height_mm);
            page.paper = format!("User ({:.2} x {:.2} MM)", w.min(h), w.max(h));
            page.width_mm = w.min(h);
            page.height_mm = w.max(h);
        }
        _ => {
            let b = v.as_bool().unwrap_or_default();
            match key {
                "landscape" => page.landscape = b,
                "scaleToFit" => page.scale_to_fit = b,
                "center" => page.center = b,
                "lineweights" => page.lineweights = b,
                "plotTransparency" => page.plot_transparency = b,
                "displayPlotStyles" => page.show_plot_styles = b,
                _ => {}
            }
        }
    }
}

// ---------- Plot ----------

/// Bumped each time PLOT opens its dialog, so it starts again from the page setup.
static PLOT_GEN: AtomicU32 = AtomicU32::new(0);

/// Set while PLOTWINDOW picks the Plot dialog's window ("Window <").
const PICKING_WINDOW: &str = "plot_picking_window";
/// Set by Print... in a preview opened from the Plot dialog: plot as soon as the dialog is back.
pub(crate) const PLOT_NOW: &str = "plot_now";
/// Set while the Plot Style Manager (STYLESMANAGER), opened by the Plot dialog's own "Edit style
/// table…" button, is up; cleared once it closes so the Plot dialog can come back.
const EDITING_STYLE_TABLE: &str = "plot_editing_style_table";

/// Every frame: once PLOTWINDOW (started by the Plot dialog's "Window <") ends, bring the dialog
/// back with its settings, plotting the picked window (unchanged if the pick was cancelled).
pub fn plot_window_resume(app: &mut CadApp, ctx: &egui::Context) {
    if temp::<bool>(ctx, PICKING_WINDOW) != Some(true) || app.session.running.is_some() {
        return;
    }
    set_temp(ctx, PICKING_WINDOW, false);
    if let (Some(w), Some(mut st)) = (app.session.plot_window.take(), temp::<PlotState>(ctx, "plot_state")) {
        st.window = [w.min.x, w.min.y, w.max.x, w.max.y];
        st.page.plot_area = "window".into();
        set_temp(ctx, "plot_state", st);
    }
    app.ui.dialog = Some("plot".into());
}

/// Every frame: once the Plot Style Manager opened by "Edit style table…" closes (any way —
/// its own X, or by running a `stylesmanager`/`pagesetup` action), bring the Plot dialog back.
/// A no-op unless that button actually opened it (`EDITING_STYLE_TABLE`), so it never steals
/// focus from the Plot Style Manager reached some other way (the STYLESMANAGER command/menu).
pub fn plot_style_edit_resume(app: &mut CadApp, ctx: &egui::Context) {
    if temp::<bool>(ctx, EDITING_STYLE_TABLE) != Some(true) || app.ui.dialog.is_some() {
        return;
    }
    set_temp(ctx, EDITING_STYLE_TABLE, false);
    app.ui.dialog = Some("plot".into());
}

/// Set a flag the Plot dialog reads (see [`PLOT_NOW`]).
pub(crate) fn set_flag(ctx: &egui::Context, id: &str, on: bool) {
    set_temp(ctx, id, on);
}

/// Plot areas for model space (a layout always plots its sheet).
const MODEL_AREAS: &[&str] = &["extents", "display", "limits", "window", "view"];

/// The drawing's named model-space views (VIEW table, `layout: None`), by name.
fn model_views(d: &cadcraft_doc::Drawing) -> Vec<&cadcraft_doc::NamedView> {
    d.views.iter().filter(|v| v.layout.is_none()).collect()
}

/// The Plot dialog's settings until OK.
#[derive(Clone)]
struct PlotState {
    generation: u32,
    /// "Model" or a layout name.
    target: String,
    page: cadcraft_doc::PageSetup,
    /// Plot area "window" corners in drawing units: [x1, y1, x2, y2].
    window: [f64; 4],
    /// Plot area "view": the selected named model-space view's name (empty: none picked yet).
    view: String,
    /// Model-space placement; stays outside PageSetup so layouts keep their existing behavior.
    center: bool,
    offset_mm: [f64; 2],
    /// The plot stamp ("Plot stamp on" and its settings); not saved to the page setup.
    stamp: PlotStampUi,
}

/// The Plot dialog's "Plot stamp on" checkbox and its fields, until OK. The drawing name field
/// always shows the drawing's own title, so there is nothing to type for it here (matching the
/// rest of this dialog, which has no free-text fields either).
#[derive(Clone)]
struct PlotStampUi {
    on: bool,
    drawing_name: bool,
    layout: bool,
    device: bool,
    paper_size: bool,
    scale: bool,
    /// "bottomLeft" | "bottomRight" | "topLeft" | "topRight".
    corner: String,
    height_mm: f64,
}

impl Default for PlotStampUi {
    fn default() -> Self {
        PlotStampUi {
            on: false,
            drawing_name: true,
            layout: true,
            device: false,
            paper_size: false,
            scale: false,
            corner: "bottomLeft".into(),
            height_mm: 2.5,
        }
    }
}

/// The plot stamp JSON (`plotStamp`) from the dialog's settings, or `None` when it's off.
/// `title` is the drawing's own name/title (this dialog has no free-text field for it).
fn plot_stamp_params(st: &PlotStampUi, title: &str) -> Option<Value> {
    if !st.on {
        return None;
    }
    Some(json!({
        "on": true,
        "drawingName": if st.drawing_name { title } else { "" },
        "layout": st.layout,
        "device": st.device,
        "paperSize": st.paper_size,
        "scale": st.scale,
        "corner": st.corner,
        "height": st.height_mm,
    }))
}

/// The page setup a plot of `target` starts from: the layout's, model space's own saved one
/// (`d.model_page`; PAGESETUP `layout: "Model"`), with its plot area always re-asserted (the
/// layout branch likewise re-asserts "layout"), falling back to fitted extents on A4 in metric
/// drawings (ANSI A otherwise) only the first time, before anything was ever saved for Model.
fn plot_page(d: &cadcraft_doc::Drawing, target: &str) -> cadcraft_doc::PageSetup {
    if let Some(l) = d.layouts.iter().find(|l| l.name == target) {
        let mut page = l.page.clone();
        page.plot_area = "layout".into();
        return page;
    }
    let mut page = d.model_page.clone();
    if page == cadcraft_doc::PageSetup::default() {
        page.plot_area = "extents".into();
        page.scale_to_fit = true;
        if cadcraft_render::paper::paper_unit_mm(d) == 1.0
            && let Some(a4) = cadcraft_render::paper_size("A4")
        {
            page.paper = a4.name.into();
            page.width_mm = a4.width_mm;
            page.height_mm = a4.height_mm;
        }
    }
    page
}

/// The `plot` parameters for the dialog's settings (without the output path). `preview_dpi`
/// asks for a PNG at that resolution instead of the device's output, on the same sheet.
fn plot_params(st: &PlotState, preview_dpi: Option<f64>) -> Value {
    let page = &st.page;
    let mut p = json!({
        "layout": st.target,
        "landscape": page.landscape,
        "fit": page.scale_to_fit,
        "lineweights": page.lineweights,
        "plotTransparency": page.plot_transparency,
    });
    if let Some(o) = p.as_object_mut() {
        let device = device_label(page) != "None";
        let output = cadcraft_engine::cmd::plotters::find_plot_device(&page.device).map_or("pdf", |d| d.output.as_str());
        match preview_dpi {
            // The page's own sheet, so a device's paper and printable area show as they plot.
            Some(dpi) => {
                o.insert("device".into(), json!("None"));
                o.insert("output".into(), json!("png"));
                o.insert("resolution".into(), json!(dpi));
                o.insert("width".into(), json!(page.width_mm));
                o.insert("height".into(), json!(page.height_mm));
                o.insert("margins".into(), json!(page.margins_mm));
            }
            None if device => {
                o.insert("device".into(), json!(page.device));
                o.insert("paper".into(), json!(page.paper));
            }
            None if cadcraft_render::paper_size(&page.paper).is_some() => {
                o.insert("device".into(), json!("None"));
                o.insert("paper".into(), json!(page.paper));
            }
            None => {
                o.insert("device".into(), json!("None"));
                o.insert("width".into(), json!(page.width_mm));
                o.insert("height".into(), json!(page.height_mm));
            }
        }
        if style_label(page) != "None" {
            o.insert("plotStyleTable".into(), json!(page.plot_style_table));
        }
        if st.target == "Model" {
            o.insert("plotArea".into(), json!(page.plot_area));
            if output != "svg" {
                o.insert("center".into(), json!(st.center));
                if !st.center {
                    o.insert("offset".into(), json!(st.offset_mm));
                }
            }
            if !page.scale_to_fit {
                o.insert("scale".into(), json!(page.scale));
            }
            if page.plot_area == "window" {
                let [x1, y1, x2, y2] = st.window;
                o.insert("window".into(), json!([[x1, y1], [x2, y2]]));
            }
            if page.plot_area == "view" {
                o.insert("view".into(), json!(st.view));
            }
        }
    }
    p
}

/// The Plot dialog: what to plot, on which paper and at what scale; OK asks where to save the PDF
/// (where the host has a file dialog) and runs `plot` with those settings.
fn plot(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Plot", open);
        return None;
    };
    let mut targets = vec!["Model".to_string()];
    let mut layouts: Vec<(u32, String)> = d.layouts.iter().map(|l| (l.tab_order, l.name.clone())).collect();
    layouts.sort_by_key(|l| l.0);
    targets.extend(layouts.into_iter().map(|l| l.1));
    let generation = PLOT_GEN.load(Ordering::Relaxed);
    let mut st = temp::<PlotState>(ctx, "plot_state").filter(|s| s.generation == generation && targets.contains(&s.target)).unwrap_or_else(|| {
        let target = app.session.layout_space().tab_name().to_string();
        let mut ext = d.extents(&cadcraft_doc::Space::Model);
        if ext.is_empty() {
            ext = cadcraft_geom::Bounds2::new(cadcraft_geom::Vec2::ZERO, cadcraft_geom::Vec2::new(12.0, 9.0));
        }
        PlotState {
            generation,
            page: plot_page(d, &target),
            target,
            window: [ext.min.x, ext.min.y, ext.max.x, ext.max.y],
            view: model_views(d).first().map(|v| v.name.clone()).unwrap_or_default(),
            center: true,
            offset_mm: [0.0, 0.0],
            stamp: PlotStampUi::default(),
        }
    });
    let model = st.target == "Model";
    let choices = PageChoices::new(ctx, d);
    let offset_supported =
        choices.devices.iter().find(|dev| dev.name.eq_ignore_ascii_case(&st.page.device)).is_none_or(|dev| dev.output.as_str() != "svg");
    // Print... in a preview opened from here plots with these settings.
    let mut ok = temp::<bool>(ctx, PLOT_NOW) == Some(true);
    set_temp(ctx, PLOT_NOW, false);
    let (mut cancel, mut action, mut pick, mut preview, mut edit_style) = (false, None, false, false, false);
    let center = ctx.content_rect().center();
    egui::Window::new("Plot").open(open).collapsible(false).resizable(false).pivot(egui::Align2::CENTER_CENTER).default_pos(center).show(ctx, |ui| {
        egui::Grid::new("plot_target").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
            ui.label("Layout");
            egui::ComboBox::from_id_salt("plot_layout").selected_text(st.target.as_str()).width(190.0).show_ui(ui, |ui| {
                for n in &targets {
                    if ui.selectable_label(*n == st.target, n).clicked() && *n != st.target {
                        st.page = plot_page(d, n);
                        st.target = n.clone();
                    }
                }
            });
            ui.end_row();
        });
        ui.separator();
        ui.horizontal_top(|ui| {
            egui::Grid::new("plot_grid").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                let rows = if model {
                    PageRows { areas: MODEL_AREAS, scale: true, center: false }
                } else {
                    PageRows { areas: &["layout"], scale: false, center: false }
                };
                let placement = model.then_some((&mut st.center, &mut st.offset_mm, offset_supported));
                if let Some((k, v)) = page_rows(ui, egui::Id::unique(("plot", st.target.as_str())), &st.page, &rows, &choices, placement) {
                    apply_page_change(&mut st.page, k, &v);
                }
                // A real Edit button for the selected plot style table (AutoCAD's own button
                // beside the dropdown), opening the Plot Style Manager (STYLESMANAGER, already
                // engine-backed) on that table rather than only letting it be picked blind.
                if style_label(&st.page) != "None" {
                    ui.label("");
                    edit_style = ui.button("Edit style table…").on_hover_text("Open the Plot Style Manager for the selected table").clicked();
                    ui.end_row();
                }
                if model && st.page.plot_area == "window" {
                    for (i, label) in [(0, "First corner"), (2, "Opposite corner")] {
                        ui.label(label);
                        ui.horizontal(|ui| {
                            for (j, axis) in ["X", "Y"].iter().enumerate() {
                                let axis_label = ui.label(*axis);
                                let k = i + j;
                                if let Some(slot) = st.window.get_mut(k)
                                    && let Some(v) = num_field(ui, ("plot_window", k), *slot, Some(axis_label.id))
                                {
                                    *slot = v;
                                }
                            }
                        });
                        ui.end_row();
                    }
                    ui.label("");
                    pick = ui.button("Window <").on_hover_text("Pick the window's corners in the drawing").clicked();
                    ui.end_row();
                }
                if model && st.page.plot_area == "view" {
                    let views = model_views(d);
                    ui.label("View");
                    if views.is_empty() {
                        ui.label("No named model-space views (create one with VIEW)");
                    } else {
                        egui::ComboBox::from_id_salt("plot_view")
                            .selected_text(if st.view.is_empty() { "<choose a view>" } else { st.view.as_str() })
                            .width(190.0)
                            .show_ui(ui, |ui| {
                                for v in &views {
                                    if ui.selectable_label(st.view == v.name, &v.name).clicked() {
                                        st.view = v.name.clone();
                                    }
                                }
                            });
                    }
                    ui.end_row();
                }
            });
            sheet_sketch(ui, &st.page, &t);
        });
        ui.separator();
        // AutoCAD's PLOTSTAMP: a small line of identifying text (drawing name, layout, device,
        // paper size, scale) drawn in a sheet corner; off by default.
        ui.horizontal(|ui| {
            ui.checkbox(&mut st.stamp.on, "Plot stamp on").on_hover_text("Draw a small line of identifying text in a sheet corner");
        });
        if st.stamp.on {
            egui::Grid::new("plot_stamp_grid").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                ui.label("Fields");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut st.stamp.drawing_name, "Drawing name");
                    ui.checkbox(&mut st.stamp.layout, "Layout");
                    ui.checkbox(&mut st.stamp.device, "Device");
                    ui.checkbox(&mut st.stamp.paper_size, "Paper size");
                    ui.checkbox(&mut st.stamp.scale, "Scale");
                });
                ui.end_row();
                ui.label("Location on page");
                let corner_label = |c: &str| match c {
                    "bottomRight" => "Lower right",
                    "topLeft" => "Upper left",
                    "topRight" => "Upper right",
                    _ => "Lower left",
                };
                egui::ComboBox::from_id_salt("plot_stamp_corner").selected_text(corner_label(&st.stamp.corner)).show_ui(ui, |ui| {
                    for v in ["bottomLeft", "bottomRight", "topLeft", "topRight"] {
                        if ui.selectable_label(st.stamp.corner == v, corner_label(v)).clicked() {
                            st.stamp.corner = v.into();
                        }
                    }
                });
                ui.end_row();
                ui.label("Text height (mm)");
                if let Some(v) = num_field(ui, "plot_stamp_height", st.stamp.height_mm, None) {
                    st.stamp.height_mm = v.max(0.1);
                }
                ui.end_row();
            });
        }
        ui.separator();
        // AutoCAD's "Shaded viewport options" panel (how 3D shaded/rendered viewports plot) has
        // nothing to configure here: this build does not model 3D visual styles or shaded
        // viewports (no SHADEMODE, no renderer) at all, so a real option list would be fiction.
        // Disclosed as a disabled stub, matching the repo's own disclosed-limitation convention,
        // rather than silently omitting the row or claiming support that doesn't exist.
        ui.horizontal(|ui| {
            ui.label("Shaded viewport options");
            ui.add_enabled_ui(false, |ui| {
                egui::ComboBox::from_id_salt("plot_shade").selected_text("As Displayed").show_ui(ui, |_| {});
            })
            .response
            .on_hover_text("Not available yet: this build does not model 3D visual styles or shaded/rendered viewports");
        });
        ui.separator();
        ui.horizontal(|ui| {
            let apply_label = if model { "Apply to Model" } else { "Apply to Layout" };
            if ui.button(apply_label).on_hover_text("Save these settings in this tab's own page setup").clicked() {
                let page = &st.page;
                let mut fields = json!({
                    "layout": st.target,
                    "landscape": page.landscape,
                    "scaleToFit": page.scale_to_fit,
                    "lineweights": page.lineweights,
                    "plotTransparency": page.plot_transparency,
                    "displayPlotStyles": page.show_plot_styles,
                });
                if let Some(obj) = fields.as_object_mut() {
                    if style_label(page) != "None" {
                        obj.insert("plotStyleTable".into(), json!(page.plot_style_table));
                    }
                    // A custom (device-less) size isn't a known paper name PAGESETUP can look
                    // up; send the width/height it actually took instead (`run_pagesetup`).
                    if cadcraft_render::paper_size(&page.paper).is_some() {
                        obj.insert("paper".into(), json!(page.paper));
                    } else {
                        obj.insert("width".into(), json!(page.width_mm));
                        obj.insert("height".into(), json!(page.height_mm));
                    }
                }
                action = Some(("pagesetup", fields));
            }
            preview = ui.button("Preview").on_hover_text("The sheet as these settings plot it").clicked();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel = ui.button("Cancel").clicked();
                ok |= ui.button("OK").clicked();
            });
        });
    });
    // The output file type follows the device.
    let ext = choices.devices.iter().find(|dv| dv.name.eq_ignore_ascii_case(&st.page.device)).map_or("pdf", |dv| dv.output.as_str());
    set_temp(ctx, "plot_state", st.clone());
    if cancel {
        *open = false;
    }
    if pick {
        // The dialog comes back with these settings and the picked window (`plot_window_resume`).
        set_temp(ctx, PICKING_WINDOW, true);
        *open = false;
        app.start("plotwindow");
        return action;
    }
    if edit_style {
        // Opens the Plot Style Manager on the table this dialog has selected (not necessarily
        // the layout's saved one); `plot_style_edit_resume` brings this dialog back once it's
        // closed, mirroring the Window-pick round trip above.
        set_temp(ctx, EDITING_STYLE_TABLE, true);
        set_temp(ctx, "pstyle_sel", st.page.plot_style_table.clone());
        *open = false;
        app.ui.dialog = Some("stylesmanager".into());
        return action;
    }
    if preview {
        // A sheet about 1600 pixels on its long side.
        let long_in = st.page.width_mm.max(st.page.height_mm).max(1.0) / 25.4;
        let mut info = format!("{} · {}", st.target, st.page.paper);
        if st.page.landscape {
            info.push_str(" · landscape");
        }
        let mut params = plot_params(&st, Some((1600.0 / long_in).clamp(50.0, 300.0)));
        let title = app.session.state().map(|s| s.title.clone()).unwrap_or_default();
        if let Some(o) = params.as_object_mut()
            && let Some(sv) = plot_stamp_params(&st.stamp, &title)
        {
            o.insert("plotStamp".into(), sv);
        }
        crate::exchange::preview_plot(app, ctx, params, info);
        return action;
    }
    if ok {
        let mut params = plot_params(&st, None);
        let title = app.session.state().map(|s| s.title.clone()).unwrap_or_default();
        if let Some(o) = params.as_object_mut()
            && let Some(sv) = plot_stamp_params(&st.stamp, &title)
        {
            o.insert("plotStamp".into(), sv);
        }
        if let Some(pick) = app.services.pick_save.as_ref() {
            let stem = std::path::Path::new(&title).file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty());
            let suggested = format!("{}-{}.{ext}", stem.unwrap_or_else(|| "Drawing".into()), st.target);
            // Cancelling the file dialog keeps the Plot dialog open with its settings.
            let Some(path) = pick(&suggested) else { return action };
            if let Some(o) = params.as_object_mut() {
                o.insert("path".into(), json!(path));
            }
        }
        *open = false;
        match app.run("plot", params) {
            Ok(r) => {
                let msg = match r.get("path").and_then(Value::as_str) {
                    Some(path) => format!("Plotted {} to {path}", st.target),
                    None => format!("Plotted {} ({} bytes of PDF; there is no file dialog here)", st.target, r["bytes"]),
                };
                app.session.echo(msg);
            }
            // `run` already echoed the error; keep the dialog open to fix the settings.
            Err(_) => *open = true,
        }
    }
    action
}

// ---------- Publish (batch plotting) ----------

static PUBLISH_GEN: AtomicU32 = AtomicU32::new(0);

/// The Publish dialog's sheet list until OK.
#[derive(Clone)]
struct PublishState {
    generation: u32,
    /// Sheet names in plot order: `Model` (if it has entities), then layouts by tab order.
    sheets: Vec<String>,
    /// Parallel to `sheets`: whether PUBLISH includes it.
    included: Vec<bool>,
    /// AutoCAD's Publish Options "Multi-sheet File": combine every checked sheet into one
    /// multi-page PDF instead of a separate file per sheet.
    multi_sheet: bool,
}

/// Every sheet PUBLISH can plot, in its default order (same rule as the engine's `run_publish`
/// with no `layouts` filter): `Model` first if it has entities, then layouts by tab order.
fn publish_sheets(d: &cadcraft_doc::Drawing) -> Vec<String> {
    let mut layouts: Vec<(u32, String)> = d.layouts.iter().map(|l| (l.tab_order, l.name.clone())).collect();
    layouts.sort_by_key(|l| l.0);
    let model = (!d.model.is_empty()).then(|| "Model".to_string());
    model.into_iter().chain(layouts.into_iter().map(|l| l.1)).collect()
}

/// The Publish (batch plot) dialog: a checkbox list of every sheet (Model and layouts), with
/// Select All / Clear All; OK asks where to save and PUBLISHes the checked sheets as one PDF.
fn publish_dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Publish", open);
        return None;
    };
    let generation = PUBLISH_GEN.load(Ordering::Relaxed);
    let mut st = temp::<PublishState>(ctx, "publish_state").filter(|s| s.generation == generation).unwrap_or_else(|| {
        let sheets = publish_sheets(d);
        PublishState { generation, included: vec![true; sheets.len()], sheets, multi_sheet: false }
    });
    let (mut cancel, mut ok) = (false, false);
    let center = ctx.content_rect().center();
    egui::Window::new("Publish").open(open).collapsible(false).resizable(false).pivot(egui::Align2::CENTER_CENTER).default_pos(center).show(
        ctx,
        |ui| {
            ui.label(RichText::new("Sheets to publish").color(t.text_dim));
            ui.horizontal(|ui| {
                if ui.button("Select All").clicked() {
                    st.included.iter_mut().for_each(|c| *c = true);
                }
                if ui.button("Clear All").clicked() {
                    st.included.iter_mut().for_each(|c| *c = false);
                }
            });
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                for (name, included) in st.sheets.iter().zip(st.included.iter_mut()) {
                    ui.checkbox(included, name.as_str());
                }
                if st.sheets.is_empty() {
                    ui.label("This drawing has no sheets to publish.");
                }
            });
            ui.checkbox(&mut st.multi_sheet, "Combine into a single multi-sheet PDF");
            ui.separator();
            let any = st.included.iter().any(|c| *c);
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                ui.add_enabled_ui(any, |ui| {
                    ok = ui.button("Publish...").clicked();
                });
            });
        },
    );
    set_temp(ctx, "publish_state", st.clone());
    if cancel {
        *open = false;
    }
    if ok {
        let chosen: Vec<&String> = st.sheets.iter().zip(&st.included).filter(|(_, c)| **c).map(|(n, _)| n).collect();
        if let Some(pick) = app.services.pick_save.as_ref() {
            let title = app.session.state().map(|s| s.title.clone()).unwrap_or_default();
            let stem = std::path::Path::new(&title).file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty());
            let suggested = format!("{}.pdf", stem.unwrap_or_else(|| "Drawing".into()));
            // Cancelling the file dialog keeps the Publish dialog open with its selection.
            let path = pick(&suggested)?;
            *open = false;
            let params = json!({ "path": path, "layouts": chosen, "multiSheet": st.multi_sheet });
            if let Err(e) = app.run("publish", params) {
                app.session.echo(e);
                *open = true;
            }
        }
    }
    None
}

#[cfg(test)]
mod publish_dialog_tests {
    use cadcraft_engine::Session;
    use cadcraft_engine::cmd::file::{IoHooks, io, set_io};

    use super::*;
    use crate::Services;

    fn fake_plot(_: &cadcraft_doc::Drawing, _: &cadcraft_doc::Space, _: &Value) -> Result<Vec<u8>, String> {
        Ok(b"%PDF-1.4 test".to_vec())
    }

    fn ensure_plot_hook() -> bool {
        set_io(IoHooks { read: |_, _| Err("no reader in tests".into()), write: |_, _| Err("no writer in tests".into()), plot: Some(fake_plot) });
        io().and_then(|h| h.plot).is_some()
    }

    /// An app whose save dialog records the suggested name and answers `answer`.
    fn app_with_picker(answer: Option<String>) -> (CadApp, Rc<RefCell<Vec<String>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&asked);
        let services = Services {
            pick_open: None,
            pick_save: Some(Box::new(move |name: &str| {
                log.borrow_mut().push(name.to_string());
                answer.clone()
            })),
            ..Services::default()
        };
        (CadApp::new(Session::new(), services), asked)
    }

    /// A frame through the real dispatcher (`dialogs::show`), so a dialog's own OK/Cancel
    /// closing `app.ui.dialog` (not just a local `open` flag) is exercised like the live app.
    fn frame(app: &mut CadApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0))),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| crate::dialogs::show(app, ui.ctx()),
        )
    }

    /// Click the first text widget whose exact text is `label` (a checkbox's own label text or a
    /// button's text, as laid out by the previous frame).
    fn click(app: &mut CadApp, ctx: &egui::Context, label: &str) {
        for _ in 0..3 {
            frame(app, ctx, Vec::new()).drop_without_applying_deltas();
        }
        let out = frame(app, ctx, Vec::new());
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing widget label {label}"));
        out.drop_without_applying_deltas();
        frame(app, ctx, vec![egui::Event::PointerMoved(pos)]).drop_without_applying_deltas();
        frame(
            app,
            ctx,
            [true, false]
                .into_iter()
                .map(|pressed| egui::Event::PointerButton { pos, pressed, button: egui::PointerButton::Primary, modifiers: Default::default() })
                .collect(),
        )
        .drop_without_applying_deltas();
    }

    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn publish_sheets_orders_model_then_layouts_by_tab_order_and_skips_an_empty_model() {
        let mut s = Session::new();
        let empty = cadcraft_doc::Drawing::new_metric();
        // A fresh drawing starts with Layout1 and Layout2 but nothing in Model.
        assert_eq!(publish_sheets(&empty), vec!["Layout1".to_string(), "Layout2".to_string()]);
        s.execute("point", &json!({ "at": [0.0, 0.0] })).unwrap();
        s.execute("layout.new", &json!({ "name": "Cover", "viewport": false })).unwrap();
        let d = s.doc().unwrap();
        assert_eq!(publish_sheets(d), vec!["Model".to_string(), "Layout1".to_string(), "Layout2".to_string(), "Cover".to_string()]);
    }

    #[test]
    fn route_opens_the_publish_dialog_only_when_a_save_picker_is_installed() {
        let mut app = CadApp::new(Session::new(), Services::default());
        assert!(route(&mut app, "publish", &Value::Null).is_none(), "no picker: the plain PUBLISH path handles it instead");
        assert!(app.ui.dialog.is_none());

        let (mut app, _) = app_with_picker(None);
        assert_eq!(route(&mut app, "publish", &Value::Null), Some(Ok(Value::Null)));
        assert_eq!(app.ui.dialog.as_deref(), Some("publish"));
        // JSON calls (params not null) never open the dialog.
        app.ui.dialog = None;
        assert!(route(&mut app, "publish", &json!({ "layouts": [] })).is_none());
        assert!(app.ui.dialog.is_none());
    }

    #[test]
    fn default_selection_is_every_sheet_and_ok_publishes_only_the_checked_ones() {
        assert!(ensure_plot_hook(), "another test installed hooks without a plotter first");
        let (mut app, asked) = app_with_picker(Some(std::env::temp_dir().join("cadcraft-publish-test.pdf").to_string_lossy().to_string()));
        app.session.execute("point", &json!({ "at": [0.0, 0.0] })).unwrap();
        app.session.execute("layout.new", &json!({ "name": "Cover", "viewport": false })).unwrap();
        app.ui.dialog = Some("publish".into());
        let ctx = egui::Context::default();

        // Every sheet starts checked; unchecking "Layout1" leaves Model and Cover.
        click(&mut app, &ctx, "Layout1");
        click(&mut app, &ctx, "Publish...");
        assert_eq!(asked.borrow().len(), 1, "OK asked for the output file once");
        assert_eq!(asked.borrow()[0], "Drawing1.pdf");
        assert!(app.ui.dialog.is_none(), "the dialog closed after a successful publish");
    }

    #[test]
    fn clear_all_disables_publish_until_a_sheet_is_checked_again() {
        assert!(ensure_plot_hook(), "another test installed hooks without a plotter first");
        // A real path (not a bare relative name): PUBLISH writes one real file per checked
        // sheet, and a relative name would land wherever the test process's cwd happens to be
        // (the crate source directory under `cargo test`) instead of a disposable temp file.
        let (mut app, asked) = app_with_picker(Some(std::env::temp_dir().join("cadcraft-publish-clear-all-test.pdf").to_string_lossy().to_string()));
        app.session.execute("point", &json!({ "at": [0.0, 0.0] })).unwrap();
        app.ui.dialog = Some("publish".into());
        let ctx = egui::Context::default();

        click(&mut app, &ctx, "Clear All");
        click(&mut app, &ctx, "Publish...");
        assert!(asked.borrow().is_empty(), "nothing is checked: Publish... is disabled");
        assert_eq!(app.ui.dialog.as_deref(), Some("publish"), "the dialog stays open");

        click(&mut app, &ctx, "Select All");
        click(&mut app, &ctx, "Publish...");
        assert_eq!(asked.borrow().len(), 1, "re-checking sheets re-enables Publish...");
    }

    #[test]
    fn cancelling_the_file_dialog_keeps_the_selection_and_does_not_publish() {
        assert!(ensure_plot_hook(), "another test installed hooks without a plotter first");
        let (mut app, asked) = app_with_picker(None);
        app.session.execute("point", &json!({ "at": [0.0, 0.0] })).unwrap();
        app.ui.dialog = Some("publish".into());
        let ctx = egui::Context::default();

        click(&mut app, &ctx, "Publish...");
        assert_eq!(asked.borrow().len(), 1, "the file dialog was asked once");
        assert_eq!(app.ui.dialog.as_deref(), Some("publish"), "cancelling the save keeps the dialog open");
    }

    /// AutoCAD's Publish Options "Multi-sheet File": checking the new "Combine into a single
    /// multi-sheet PDF" box must change what PUBLISH actually writes to disk — one combined file
    /// at the chosen path instead of one suffixed file per sheet — proven by the real files a
    /// full dialog interaction (click checkbox, click Publish..., answer the save picker)
    /// produces. (`IoHooks` is a process-wide `OnceLock`: reusing `ensure_plot_hook`'s own
    /// plotter, like every other test in this module, rather than installing a capturing one of
    /// our own, which a sibling test's earlier `ensure_plot_hook()` call would have already
    /// permanently pre-empted.)
    #[test]
    fn multi_sheet_checkbox_combines_every_sheet_into_one_written_file() {
        assert!(ensure_plot_hook(), "another test installed hooks without a plotter first");
        let dir = std::env::temp_dir().join("cadcraft-publish-multisheet-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("Drawing1.pdf");
        let suffixed = [dir.join("Drawing1-Model.pdf"), dir.join("Drawing1-Layout1.pdf"), dir.join("Drawing1-Layout2.pdf")];
        for f in [&path].into_iter().chain(&suffixed) {
            let _ = std::fs::remove_file(f);
        }
        let (mut app, _) = app_with_picker(Some(path.to_string_lossy().to_string()));
        app.session.execute("point", &json!({ "at": [0.0, 0.0] })).unwrap();
        app.ui.dialog = Some("publish".into());
        let ctx = egui::Context::default();

        click(&mut app, &ctx, "Combine into a single multi-sheet PDF");
        click(&mut app, &ctx, "Publish...");
        assert!(app.ui.dialog.is_none(), "the dialog closed after a successful publish");
        assert!(path.exists(), "checked: one combined PDF at the chosen path itself");
        for f in &suffixed {
            assert!(!f.exists(), "checked: no separate per-sheet file {f:?}");
        }
        let combined_len = std::fs::metadata(&path).unwrap().len();
        let _ = std::fs::remove_file(&path);

        // Unchecked (the default, same as before this box existed): back to one file per sheet,
        // none of them the bare chosen name. A fresh context: Publish's dialog state persists in
        // egui temp storage keyed by generation, and this test drives the dialog directly
        // (`app.ui.dialog = ...`) rather than through `route`'s generation bump.
        let (mut app, _) = app_with_picker(Some(path.to_string_lossy().to_string()));
        app.session.execute("point", &json!({ "at": [0.0, 0.0] })).unwrap();
        app.ui.dialog = Some("publish".into());
        let ctx = egui::Context::default();
        click(&mut app, &ctx, "Publish...");
        assert!(!path.exists(), "unchecked: no single combined file at the bare chosen path");
        assert!(suffixed.iter().all(|f| f.exists()), "unchecked: one suffixed file per sheet");
        assert!(combined_len > 0);
        for f in [&path].into_iter().chain(&suffixed) {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// The sheet in the chosen orientation with its printable area, and its size.
fn sheet_sketch(ui: &mut egui::Ui, page: &cadcraft_doc::PageSetup, t: &Tokens) {
    let (w, h) = if page.landscape { (page.height_mm, page.width_mm) } else { (page.width_mm, page.height_mm) };
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::hover());
        let k = (110.0 / w.max(h).max(1.0)) as f32;
        let sheet = egui::Rect::from_center_size(rect.center(), vec2(w as f32 * k, h as f32 * k));
        ui.painter().rect_filled(sheet, 0.0, t.field);
        ui.painter().rect_stroke(sheet, 0.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        let [l, b, r, top] = page.margins_mm.map(|m| m as f32 * k);
        let printable = egui::Rect::from_min_max(sheet.min + vec2(l, top), sheet.max - vec2(r, b));
        if printable.is_positive() {
            ui.painter().rect_stroke(printable, 0.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        }
        ui.label(RichText::new(format!("{w:.1} × {h:.1} mm")).color(t.text_dim));
    });
}

// ---------- Constraint Settings ----------

/// Constraint Settings dialog editing the drawing's parametric settings; returns the `constraintsettings` action.
fn constraint_settings(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Constraint Settings", open);
        return None;
    };
    let s = d.parametric.settings.clone();
    let types = cadcraft_doc::ParametricSettings::default().auto_types;
    let mut action = None;
    let set = |k: &str, v: Value| Some(("constraintsettings", json!({ k: v })));
    egui::Window::new("Constraint Settings").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.heading("Geometric");
        let mut infer = s.infer;
        if ui.checkbox(&mut infer, "Infer geometric constraints").changed() {
            action = set("infer", json!(infer));
        }
        let mut bars = s.bars_visible;
        if ui.checkbox(&mut bars, "Show constraint bars").changed() {
            action = set("barsVisible", json!(bars));
        }
        ui.horizontal(|ui| {
            let label = ui.label("Constraint bar transparency (%)");
            if let Some(v) = num_field(ui, "csettings_transp", f64::from(s.bar_transparency), Some(label.id)) {
                action = set("barTransparency", json!(v));
            }
        });
        ui.separator();
        ui.heading("Dimensional");
        let mut dims = s.dims_visible;
        if ui.checkbox(&mut dims, "Show dynamic constraints").changed() {
            action = set("dimsVisible", json!(dims));
        }
        ui.separator();
        ui.heading("AutoConstrain");
        ui.label(RichText::new("Constraint types AUTOCONSTRAIN applies").color(t.text_dim));
        egui::Grid::new("csettings_types").num_columns(3).show(ui, |ui| {
            for (i, ty) in types.iter().enumerate() {
                let mut on = s.auto_types.iter().any(|a| a.eq_ignore_ascii_case(ty));
                if ui.checkbox(&mut on, ty.as_str()).changed() {
                    let list: Vec<&String> =
                        types.iter().filter(|x| if *x == ty { on } else { s.auto_types.iter().any(|a| a.eq_ignore_ascii_case(x)) }).collect();
                    action = set("autoTypes", json!(list));
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
        egui::Grid::new("csettings_tol").num_columns(2).show(ui, |ui| {
            let label = ui.label("Distance tolerance");
            if let Some(v) = num_field(ui, "csettings_dist", s.distance_tolerance, Some(label.id)) {
                action = set("distanceTolerance", json!(v));
            }
            ui.end_row();
            let label = ui.label("Angle tolerance (degrees)");
            if let Some(v) = num_field(ui, "csettings_angle", s.angle_tolerance, Some(label.id)) {
                action = set("angleTolerance", json!(v));
            }
            ui.end_row();
        });
    });
    action
}

#[cfg(test)]
mod plot_dialog_tests {
    use super::*;
    use cadcraft_engine::Session;

    fn state(target: &str) -> PlotState {
        let d = cadcraft_doc::Drawing::new_metric();
        PlotState {
            generation: 0,
            page: plot_page(&d, target),
            target: target.into(),
            window: [0.0, 0.0, 10.0, 10.0],
            view: String::new(),
            center: true,
            offset_mm: [0.0, 0.0],
            stamp: PlotStampUi::default(),
        }
    }

    #[test]
    fn model_plot_style_table_persists_through_pagesetup_and_reopens_with_it() {
        // F14: model-space plots had no page setup to persist a plot style table in at all
        // (`Drawing` had no `model_page`); PAGESETUP errored on model space and the Plot
        // dialog's "Apply to Layout" button was disabled for it. Prove the whole loop: picking
        // a table for Model in the dialog, saving it through `pagesetup`, and reopening the
        // dialog for Model later sees that same table, the way a layout always has.
        let mut st = state("Model");
        apply_page_change(&mut st.page, "plotStyleTable", &json!("monochrome.ctb"));
        assert_eq!(st.page.plot_style_table, "monochrome.ctb");

        let mut s = Session::new();
        // No `layout` while the session's own current tab is Model (the default) reaches the
        // same page setup PAGESETUP uses for a named layout.
        let r = s.execute("pagesetup", &json!({ "plotStyleTable": "monochrome.ctb", "lineweights": false })).unwrap();
        assert_eq!(r["layout"], "Model");
        assert_eq!(s.doc().unwrap().model_page.plot_style_table, "monochrome.ctb");
        assert!(!s.doc().unwrap().model_page.lineweights);

        // Reopening the Plot dialog for Model (as `plot_page` does on every open) now starts
        // from that saved table instead of a fresh, table-less default.
        let reopened = plot_page(s.doc().unwrap(), "Model");
        assert_eq!(reopened.plot_style_table, "monochrome.ctb");
        assert!(!reopened.lineweights);

        // Explicit `layout: "Model"` (any case) reaches the identical page setup.
        s.execute("pagesetup", &json!({ "layout": "MODEL", "plotStyleTable": "grayscale.ctb" })).unwrap();
        assert_eq!(plot_page(s.doc().unwrap(), "Model").plot_style_table, "grayscale.ctb");
    }

    #[test]
    fn a_device_brings_its_papers_and_the_plot_names_them() {
        let mut st = state("Model");
        apply_page_change(&mut st.page, "device", &json!("CADCraft PNG"));
        assert_eq!(st.page.device, "CADCraft PNG");
        let dev = cadcraft_engine::cmd::plotters::find_device("CADCraft PNG").unwrap();
        assert!(dev.papers.iter().any(|p| p.name == st.page.paper), "a paper of the device: {}", st.page.paper);
        assert!(st.page.margins_mm.iter().any(|m| *m > 0.0), "the paper's printable area");
        apply_page_change(&mut st.page, "plotStyleTable", &json!("monochrome.ctb"));
        let p = plot_params(&st, None);
        assert_eq!((p["device"].as_str(), p["paper"].as_str()), (Some("CADCraft PNG"), Some(st.page.paper.as_str())));
        assert_eq!(p["plotStyleTable"], json!("monochrome.ctb"));
        // The preview plots the same sheet to PNG, whatever the device.
        let q = plot_params(&st, Some(150.0));
        assert_eq!((q["output"].as_str(), q["device"].as_str()), (Some("png"), Some("None")));
        assert_eq!(q["width"].as_f64(), Some(st.page.width_mm));
        assert_eq!(q["margins"], json!(st.page.margins_mm));
        // Back to no device: a standard paper, no device sent.
        apply_page_change(&mut st.page, "device", &json!("None"));
        apply_page_change(&mut st.page, "paper", &json!("A3"));
        let p = plot_params(&st, None);
        let a3 = cadcraft_render::paper_size("A3").unwrap().name;
        assert_eq!((p["device"].as_str(), p["paper"].as_str()), (Some("None"), Some(a3)));
        apply_page_change(&mut st.page, "plotStyleTable", &json!("None"));
        assert!(plot_params(&st, None).get("plotStyleTable").is_none());
    }

    #[test]
    fn page_choices_appends_system_printers_after_file_devices_and_never_panics() {
        let ctx = egui::Context::default();
        let d = cadcraft_doc::Drawing::new_metric();
        let choices = PageChoices::new(&ctx, &d);
        let file_devices = cadcraft_engine::cmd::plotters::devices();
        assert!(choices.devices.len() >= file_devices.len(), "built-in/user devices are always present");
        assert_eq!(&choices.devices[..file_devices.len()], &file_devices[..], "file devices come first, unchanged");
        // Whatever OS printers this machine has (possibly none) show up after them, resolvable
        // by name the same way a saved device is.
        for extra in &choices.devices[file_devices.len()..] {
            assert_eq!(extra.output, cadcraft_doc::PlotOutput::Pdf, "plots PDF until the OS spooler is wired up");
            let resolved = cadcraft_engine::cmd::plotters::find_plot_device(&extra.name);
            assert!(resolved.is_some(), "a system printer resolves through find_plot_device");
        }
        // Calling it again (within the cache windows) must stay stable and not panic.
        let choices2 = PageChoices::new(&ctx, &d);
        assert_eq!(choices.devices.len(), choices2.devices.len());
    }

    #[test]
    fn plot_transparency_checkbox_reaches_the_plot() {
        let mut st = state("Model");
        assert!(!st.page.plot_transparency, "off by default");
        assert_eq!(plot_params(&st, None)["plotTransparency"], json!(false));
        apply_page_change(&mut st.page, "plotTransparency", &json!(true));
        assert!(st.page.plot_transparency);
        assert_eq!(plot_params(&st, None)["plotTransparency"], json!(true));
        // The preview plots it the same way.
        assert_eq!(plot_params(&st, Some(150.0))["plotTransparency"], json!(true));
        // Into a layout's page setup and back out to its Plot dialog.
        let mut s = Session::new();
        s.execute("pagesetup", &json!({ "layout": "Layout1", "plotTransparency": true })).unwrap();
        let page = plot_page(s.doc().unwrap(), "Layout1");
        assert!(page.plot_transparency);
        apply_page_change(&mut st.page, "plotTransparency", &json!(false));
        assert_eq!(plot_params(&st, None)["plotTransparency"], json!(false));
    }

    #[test]
    fn display_plot_styles_checkbox_reaches_page_setup_and_the_shared_page_rows() {
        // F14: the Plot dialog's shared `page_rows` used to omit "Display plot styles" (AutoCAD's
        // checkbox under the plot style table, PAGESETUP's `displayPlotStyles`), even though
        // `pagesetup` already accepted it (only STYLESMANAGER exposed it). Prove the dialog's
        // state plumbing now carries it through `apply_page_change` to a real `pagesetup` call.
        let mut st = state("Model");
        assert!(!st.page.show_plot_styles, "off by default");
        apply_page_change(&mut st.page, "plotStyleTable", &json!("monochrome.ctb"));
        apply_page_change(&mut st.page, "displayPlotStyles", &json!(true));
        assert!(st.page.show_plot_styles);

        let mut s = Session::new();
        s.execute("pagesetup", &json!({ "layout": "Layout1", "plotStyleTable": "monochrome.ctb", "displayPlotStyles": true })).unwrap();
        let page = plot_page(s.doc().unwrap(), "Layout1");
        assert!(page.show_plot_styles, "PAGESETUP's displayPlotStyles round-trips into the layout");

        // Turning it off again through the dialog's own state also round-trips.
        apply_page_change(&mut st.page, "displayPlotStyles", &json!(false));
        assert!(!st.page.show_plot_styles);
    }

    #[test]
    fn custom_paper_size_reaches_page_setup_and_the_shared_page_rows() {
        // F14 (2026-12-17 audit): PAGESETUP's own `width`/`height` (mm, device-less custom size)
        // were never reachable from either dialog sharing `page_rows` — only the standard paper
        // list and a device's own papers were offered, so a non-standard sheet size had no UI at
        // all. Prove the dialog's "Custom" size plumbing (the `customSize` dialog-only key) reaches
        // a real `pagesetup` call with `width`/`height`, and that `plot`'s own params follow it.
        let mut st = state("Model");
        apply_page_change(&mut st.page, "device", &json!("None"));
        apply_page_change(&mut st.page, "customSize", &json!({ "width": 500.0, "height": 300.0 }));
        assert_eq!((st.page.width_mm, st.page.height_mm), (300.0, 500.0), "kept portrait: width <= height, like PAGESETUP itself");
        assert_eq!(st.page.paper, "User (300.00 x 500.00 MM)");

        // page_change_entries turns the dialog-only key into PAGESETUP's real parameters.
        assert_eq!(
            page_change_entries("customSize", &json!({ "width": 500.0, "height": 300.0 })),
            vec![("width", json!(500.0)), ("height", json!(300.0))]
        );
        assert_eq!(page_change_entries("landscape", &json!(true)), vec![("landscape", json!(true))], "other keys pass through unchanged");

        let mut s = Session::new();
        s.execute("pagesetup", &json!({ "layout": "Layout1", "width": 500.0, "height": 300.0 })).unwrap();
        let page = plot_page(s.doc().unwrap(), "Layout1");
        assert_eq!((page.width_mm, page.height_mm), (300.0, 500.0), "PAGESETUP's own width/height round-trip into the layout");
        assert!(page.paper.starts_with("User ("));

        // A custom size isn't a standard paper name PLOT can look up: `plot_params` sends
        // width/height instead of `paper` for it (same rule `plot_params`'s no-device branch
        // already used for a standard size vs. a custom one).
        st.target = "Layout1".into();
        st.page = page;
        let params = plot_params(&st, None);
        assert_eq!(params.get("paper"), None, "a custom size has no standard paper name to send");
        assert_eq!((params["width"].as_f64(), params["height"].as_f64()), (Some(300.0), Some(500.0)));
    }

    #[test]
    fn plot_center_and_offsets_are_model_only_and_omitted_for_svg() {
        let mut st = state("Model");
        assert_eq!(plot_params(&st, None)["center"], json!(true));
        st.center = false;
        st.offset_mm = [12.5, -7.0];
        let params = plot_params(&st, None);
        assert_eq!(params["center"], json!(false));
        assert_eq!(params["offset"], json!([12.5, -7.0]));
        let preview = plot_params(&st, Some(150.0));
        assert_eq!(preview["output"], json!("png"));
        assert_eq!(preview["offset"], json!([12.5, -7.0]));

        let svg = cadcraft_engine::cmd::plotters::devices().into_iter().find(|dev| dev.output.as_str() == "svg").expect("built-in SVG device");
        apply_page_change(&mut st.page, "device", &json!(svg.name));
        let params = plot_params(&st, None);
        assert!(params.get("center").is_none() && params.get("offset").is_none(), "SVG does not receive unsupported placement options: {params}");
        let preview = plot_params(&st, Some(150.0));
        assert!(
            preview.get("center").is_none() && preview.get("offset").is_none(),
            "disabled SVG placement controls cannot affect preview output either"
        );

        st.target = "Layout1".into();
        st.page = plot_page(&cadcraft_doc::Drawing::new_metric(), "Layout1");
        let params = plot_params(&st, None);
        assert!(params.get("center").is_none() && params.get("offset").is_none(), "layout plots retain their page setup mapping");
    }

    #[test]
    fn window_pick_brings_the_dialog_back_with_the_picked_window() {
        let ctx = egui::Context::default();
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        set_temp(&ctx, "plot_state", state("Model"));
        set_temp(&ctx, PICKING_WINDOW, true);
        app.start("plotwindow");
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog, None, "still picking");
        app.session.cmdline("2,3").unwrap();
        app.session.cmdline("12,9").unwrap();
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("plot"));
        let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
        assert_eq!((st.page.plot_area.as_str(), st.window), ("window", [2.0, 3.0, 12.0, 9.0]));
        // A cancelled pick brings the dialog back unchanged.
        app.ui.dialog = None;
        set_temp(&ctx, PICKING_WINDOW, true);
        app.start("plotwindow");
        app.session.input(cadcraft_engine::Input::Cancel).ok();
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("plot"));
        assert_eq!(temp::<PlotState>(&ctx, "plot_state").unwrap().window, [2.0, 3.0, 12.0, 9.0]);
    }

    #[test]
    fn plot_dialog_renders_the_display_plot_styles_checkbox_enabled_only_with_a_table() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let mut open = true;
        let mut st = state("Model");
        apply_page_change(&mut st.page, "plotStyleTable", &json!("monochrome.ctb"));
        set_temp(&ctx, "plot_state", st);
        // Must not panic whether a plot style table is assigned (checkbox enabled) or not
        // ("None": disabled, matching AutoCAD, since the option has nothing to apply).
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "plot", &mut open)).drop_without_applying_deltas();
        assert!(open);
        let mut st2 = temp::<PlotState>(&ctx, "plot_state").unwrap();
        apply_page_change(&mut st2.page, "plotStyleTable", &json!("None"));
        set_temp(&ctx, "plot_state", st2);
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "plot", &mut open)).drop_without_applying_deltas();
        assert!(open);
    }

    #[test]
    fn scale_list_label_matches_presets_and_falls_back_to_custom() {
        for (name, ratio) in SCALE_LIST {
            assert_eq!(scale_list_label(*ratio), *name, "{name} should self-match");
        }
        assert_eq!(scale_list_label(1.0 / 30.0), "1:30", "a non-terminating ratio still matches its preset");
        assert_eq!(scale_list_label(0.0333), "Custom", "close to, but not, 1:30");
        assert_eq!(scale_list_label(1.23456), "Custom");
    }

    #[test]
    fn picking_a_scale_list_preset_sets_the_exact_ratio_and_reaches_plot_params() {
        // Start from a page whose scale is a hand-typed ratio that matches none of the presets.
        // Model space is the one target whose scale isn't forced by a layout's own fit setting.
        let mut st = state("Model");
        st.page.scale_to_fit = false;
        apply_page_change(&mut st.page, "scale", &json!(0.0333));
        assert_eq!(scale_list_label(st.page.scale), "Custom");
        assert_eq!(plot_params(&st, None)["scale"], json!(0.0333));

        // Picking "1:30" from the list (what the Scale combo box sends) lands on the exact ratio,
        // not an approximation of what was typed, and the preview sees the same value.
        let exact = SCALE_LIST.iter().find(|(n, _)| *n == "1:30").map(|(_, v)| *v).unwrap();
        apply_page_change(&mut st.page, "scale", &json!(exact));
        assert_eq!(scale_list_label(st.page.scale), "1:30");
        assert_eq!(plot_params(&st, None)["scale"], json!(exact));
        assert_eq!(plot_params(&st, Some(150.0))["scale"], json!(exact));
    }

    #[test]
    fn plot_dialog_renders_the_scale_row_with_its_preset_list_and_free_text_field() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.session.execute("point", &json!({ "at": [0.0, 0.0] })).unwrap();
        let ctx = egui::Context::default();
        let mut open = true;
        // A layout plots at a fixed scale (not "fit to paper"), so the Scale row is enabled and
        // rendered; this must not panic and must show the preset list's own selected-text label
        // next to a free-text field holding the same ratio.
        set_temp(&ctx, "plot_state", state("Layout1"));
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "plot", &mut open)).drop_without_applying_deltas();
        assert!(open);
        let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
        assert!(!st.page.scale_to_fit, "Layout1's default page setup plots at a fixed scale");
        assert_eq!(scale_list_label(st.page.scale), "1:1", "the default scale (1.0) is a listed preset");
    }

    /// A frame through the Plot dialog itself (not the full `dialogs::show` dispatcher, since
    /// `plot()` already sets `app.ui.dialog` directly for its own dialog-to-dialog hops, the same
    /// way `plot_window_resume` does): close/reopen transitions are visible on `*open` and
    /// `app.ui.dialog` without a second dispatcher layer in the way.
    fn frame(app: &mut CadApp, ctx: &egui::Context, open: &mut bool, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0))),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| dialog(app, ui.ctx(), "plot", open),
        )
    }

    /// Click the first text widget whose exact text is `label` (mirrors `publish_dialog_tests`'s
    /// own helper, which isn't reachable from this sibling module).
    fn click(app: &mut CadApp, ctx: &egui::Context, open: &mut bool, label: &str) {
        for _ in 0..3 {
            frame(app, ctx, open, Vec::new()).drop_without_applying_deltas();
        }
        let out = frame(app, ctx, open, Vec::new());
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing widget label {label}"));
        out.drop_without_applying_deltas();
        frame(app, ctx, open, vec![egui::Event::PointerMoved(pos)]).drop_without_applying_deltas();
        frame(
            app,
            ctx,
            open,
            [true, false]
                .into_iter()
                .map(|pressed| egui::Event::PointerButton { pos, pressed, button: egui::PointerButton::Primary, modifiers: Default::default() })
                .collect(),
        )
        .drop_without_applying_deltas();
    }

    #[test]
    fn edit_style_table_button_opens_the_plot_style_manager_and_the_plot_dialog_resumes() {
        // F14 (2026-12-18 audit): the plot style table dropdown had no Edit button at all, unlike
        // AutoCAD's own Plot dialog, even though the Plot Style Manager (STYLESMANAGER) already
        // existed as a separate dialog reachable only from the menu/command line. Prove the new
        // "Edit style table…" button opens it on the table this Plot dialog has selected (via the
        // shared `pstyle_sel` temp key), that the button is absent with no table assigned (nothing
        // to edit), and that closing the Plot Style Manager brings the Plot dialog back.
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let mut open = true;
        let mut st = state("Model");
        apply_page_change(&mut st.page, "plotStyleTable", &json!("monochrome.ctb"));
        set_temp(&ctx, "plot_state", st);

        click(&mut app, &ctx, &mut open, "Edit style table…");
        assert!(!open, "the Plot dialog's own window closed in favour of the Plot Style Manager");
        assert_eq!(app.ui.dialog.as_deref(), Some("stylesmanager"));
        assert_eq!(temp::<String>(&ctx, "pstyle_sel").as_deref(), Some("monochrome.ctb"), "preselects the Plot dialog's own table");
        assert_eq!(temp::<bool>(&ctx, EDITING_STYLE_TABLE), Some(true));

        // Closing the Plot Style Manager (any way) clears `app.ui.dialog`; the resume function
        // then brings the Plot dialog itself back, exactly like the Window-pick round trip.
        app.ui.dialog = None;
        plot_style_edit_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("plot"));
        assert_eq!(temp::<bool>(&ctx, EDITING_STYLE_TABLE), Some(false));

        // Running it again with no dialog open at all, and the flag already clear, is a no-op
        // (it must never steal focus from some unrelated dialog the user has open).
        app.ui.dialog = Some("layers".into());
        plot_style_edit_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("layers"));

        // With no table assigned there is nothing to edit: the button does not render at all.
        let mut open2 = true;
        let mut st2 = temp::<PlotState>(&ctx, "plot_state").unwrap();
        apply_page_change(&mut st2.page, "plotStyleTable", &json!("None"));
        set_temp(&ctx, "plot_state", st2);
        let out = frame(&mut app, &ctx, &mut open2, Vec::new());
        let found = out.shapes.iter().any(|s| matches!(&s.shape, egui::epaint::Shape::Text(t) if t.galley.text() == "Edit style table…"));
        out.drop_without_applying_deltas();
        assert!(!found, "nothing to edit without an assigned plot style table");
        assert!(open2);
    }

    #[test]
    fn shaded_viewport_options_render_as_a_disabled_disclosed_stub() {
        // F14: AutoCAD's "Shaded viewport options" panel has nothing to back it — this build
        // models no 3D visual styles or shaded/rendered viewports at all — so it is disclosed as
        // a disabled, clearly-labelled stub rather than silently missing or falsely interactive.
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let mut open = true;
        set_temp(&ctx, "plot_state", state("Model"));
        // The Window's open animation only settles after a few frames (same reason `click`
        // above warms up with three throwaway frames before capturing one to search).
        for _ in 0..3 {
            frame(&mut app, &ctx, &mut open, Vec::new()).drop_without_applying_deltas();
        }
        let out = frame(&mut app, &ctx, &mut open, Vec::new());
        let labelled = out.shapes.iter().any(|s| matches!(&s.shape, egui::epaint::Shape::Text(t) if t.galley.text() == "Shaded viewport options"));
        out.drop_without_applying_deltas();
        assert!(labelled, "the row is disclosed, not omitted");
        assert!(open, "a disabled stub must not panic or close the dialog");
    }

    #[test]
    fn plot_dialog_renders_with_a_degenerate_window_and_nan_offsets_without_panicking() {
        // Hostile dialog state (never actually reachable through normal typing because `num_field`
        // and the picker both reject non-finite values, but a corrupted/replayed temp value must
        // still render safely): a zero-size window-pick rectangle and non-finite offsets.
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let mut open = true;
        let mut st = state("Model");
        st.page.plot_area = "window".into();
        st.window = [5.0, 5.0, 5.0, 5.0];
        st.center = false;
        st.offset_mm = [f64::NAN, f64::NEG_INFINITY];
        set_temp(&ctx, "plot_state", st);
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "plot", &mut open)).drop_without_applying_deltas();
        assert!(open, "rendering hostile dialog state must not panic or close the dialog");

        // `plot_params` (what Preview/OK actually send) must not panic on it either; a degenerate
        // window and non-finite offsets are caught by the real `plot` command with a clear error,
        // never a panic (`run_plot`'s own `is_finite`/`width() > 1e-9` checks in `cmd/layout.rs`).
        let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
        let params = plot_params(&st, None);
        let mut s = Session::new();
        assert!(s.execute("plot", &params).is_err(), "a degenerate window and non-finite offsets must be rejected, not panic");
        let preview = plot_params(&st, Some(150.0));
        assert!(s.execute("plot", &preview).is_err());
    }

    #[test]
    fn selecting_view_plot_area_lists_named_model_space_views_and_plots_the_chosen_one() {
        // F14: the Plot dialog's "What to plot" offered Extents/Display/Limits/Window but not
        // View (AutoCAD's fifth plot area: a saved VIEW), even though named views and their own
        // Plot dialog combo infrastructure (the Window area's picker row) already existed. Drive
        // the real dialog end to end through the same click/frame helpers the other interaction
        // tests here use: open the plot-area combo, pick "View", open the now-shown view combo,
        // pick a specific saved view, and OK it — proving the chosen view's own bounds (not the
        // other saved view's, and not a stale default) reach the real `plot` command.
        static CAPTURED: std::sync::Mutex<Option<Value>> = std::sync::Mutex::new(None);
        fn fake_plot_capture(_: &cadcraft_doc::Drawing, _: &cadcraft_doc::Space, opts: &Value) -> std::result::Result<Vec<u8>, String> {
            *CAPTURED.lock().unwrap_or_else(|e| e.into_inner()) = Some(opts.clone());
            Ok(b"%PDF-1.4 test".to_vec())
        }
        use cadcraft_engine::cmd::file::{IoHooks, io, set_io};
        set_io(IoHooks {
            read: |_, _| Err("no reader in tests".into()),
            write: |_, _| Err("no writer in tests".into()),
            plot: Some(fake_plot_capture),
        });
        if io().and_then(|h| h.plot).is_none() {
            return; // another test installed hooks without a plotter first
        }

        let mut session = Session::new();
        session.execute("view", &json!({"option": "window", "name": "North", "p1": [0, 0], "p2": [10, 10]})).unwrap();
        session.execute("view", &json!({"option": "window", "name": "South", "p1": [20, 0], "p2": [40, 10]})).unwrap();
        let mut app = CadApp::new(session, crate::Services::default());
        let ctx = egui::Context::default();
        let mut open = true;
        set_temp(&ctx, "plot_state", state("Model"));

        click(&mut app, &ctx, &mut open, "Extents");
        click(&mut app, &ctx, &mut open, "View");
        {
            let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
            assert_eq!(st.page.plot_area, "view");
            assert_eq!(st.view, "", "no view picked yet");
        }
        click(&mut app, &ctx, &mut open, "<choose a view>");
        click(&mut app, &ctx, &mut open, "South");
        {
            let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
            assert_eq!(st.view, "South", "the clicked item, not the other saved view");
        }
        click(&mut app, &ctx, &mut open, "OK");
        assert!(!open, "a successful plot closes the dialog");
        assert_eq!(app.session.log.last().map(String::as_str), Some("Plotted Model (13 bytes of PDF; there is no file dialog here)"));
        let opts = CAPTURED.lock().unwrap_or_else(|e| e.into_inner()).take().expect("the hook ran");
        assert_eq!(opts["plotArea"], json!("view"));
        assert_eq!(opts["window"], json!([[20.0, 0.0], [40.0, 10.0]]), "South's own bounds, not North's: {opts}");
    }

    #[test]
    fn plot_stamp_checkbox_reveals_its_settings_and_builds_the_real_plot_option() {
        // F14 remainder: AutoCAD's "Plot stamp on" checkbox and its settings (fields, corner,
        // text height) exist in the real Plot dialog, driven exactly like a user would (click
        // the checkbox). Off by default, no plot option at all; on, the dialog's own state
        // builds the same `plotStamp` JSON the real `plot` command accepts (proved against the
        // actual command in `cadcraft-engine`'s `plot_stamp_option_reaches_the_plot_hook_unchanged`
        // and against real plotted bytes in `cadcraft-io`'s `plot_stamp` tests).
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let mut open = true;
        set_temp(&ctx, "plot_state", state("Model"));

        // Off by default: no settings grid, no `plotStamp` option.
        {
            let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
            assert!(!st.stamp.on);
            assert!(plot_stamp_params(&st.stamp, "Drawing1.dwg").is_none());
        }
        frame(&mut app, &ctx, &mut open, Vec::new()).drop_without_applying_deltas();
        let shown_before = frame(&mut app, &ctx, &mut open, Vec::new());
        let height_row_before =
            shown_before.shapes.iter().any(|s| matches!(&s.shape, egui::epaint::Shape::Text(t) if t.galley.text() == "Text height (mm)"));
        shown_before.drop_without_applying_deltas();
        assert!(!height_row_before, "the stamp's settings are hidden until the checkbox is on");

        click(&mut app, &ctx, &mut open, "Plot stamp on");
        assert!(open);
        let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
        assert!(st.stamp.on, "clicking the checkbox must turn the stamp on");
        // The default fields (drawing name + layout on; device/paper/scale off) and corner.
        let params = plot_stamp_params(&st.stamp, "Site Plan.dwg").expect("on now");
        assert_eq!(params["on"], json!(true));
        assert_eq!(params["drawingName"], json!("Site Plan.dwg"));
        assert_eq!(params["layout"], json!(true));
        assert_eq!(params["device"], json!(false));
        assert_eq!(params["corner"], json!("bottomLeft"));
        assert_eq!(params["height"], json!(2.5));

        // Settings now render, including a working corner combo.
        let shown_after = frame(&mut app, &ctx, &mut open, Vec::new());
        let height_row_after =
            shown_after.shapes.iter().any(|s| matches!(&s.shape, egui::epaint::Shape::Text(t) if t.galley.text() == "Text height (mm)"));
        shown_after.drop_without_applying_deltas();
        assert!(height_row_after, "turning the stamp on reveals its settings");

        click(&mut app, &ctx, &mut open, "Lower left");
        click(&mut app, &ctx, &mut open, "Upper right");
        let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
        assert_eq!(st.stamp.corner, "topRight", "the clicked corner, not the default");
        assert_eq!(plot_stamp_params(&st.stamp, "x").unwrap()["corner"], json!("topRight"));

        // Turning `drawingName` off drops the drawing's title from the option, not just blanks it.
        let mut off_name = st.stamp.clone();
        off_name.drawing_name = false;
        assert_eq!(plot_stamp_params(&off_name, "Site Plan.dwg").unwrap()["drawingName"], json!(""));
    }
}

#[cfg(test)]
mod mleaderstyle_dialog_tests {
    use super::*;
    use cadcraft_engine::Session;

    /// MLEADERSTYLE's annotative/block/blockScale/blockCenter fields (already real in the
    /// engine and doc model, see `docs/gaps.md` F10) render in the dialog without panicking,
    /// whether the style's default content is MText (`block: None`) or a named block, and the
    /// `BlockChoice` field's JSON mapping round-trips through the real `mleaderstyle` command.
    #[test]
    fn dialog_renders_block_content_fields_for_mtext_and_block_defaults() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("point", json!({"at": [0.0, 0.0]})).unwrap();
        let pt = app.session.doc().unwrap().model.iter().next().unwrap().handle.hex();
        app.run("block", json!({"name": "Tag", "base": [0.0, 0.0], "handles": [pt], "keep": "retain"})).unwrap();

        // Default (MText) content: the dialog must render `block: None` without panicking.
        route(&mut app, "mleaderstyle", &Value::Null).unwrap().unwrap();
        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "mleaderstyle", &mut open)).drop_without_applying_deltas();
        assert!(open);

        // Switch Standard to block content through the real command, then render again.
        app.run(
            "mleaderstyle",
            json!({"name": "Standard", "annotative": true, "block": "Tag", "blockScale": 2.0, "blockCenter": true, "current": false}),
        )
        .unwrap();
        let st = app.session.doc().unwrap().mleader_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
        assert_eq!(st.block.as_deref(), Some("Tag"));
        assert!(st.annotative && st.block_center);
        assert_eq!(st.block_scale, 2.0);
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "mleaderstyle", &mut open)).drop_without_applying_deltas();
        assert!(open);
    }

    /// `blockAttribs` (default values for the default content block's nonconstant attributes)
    /// had no dialog widget at all (see `docs/gaps.md` F10): the dialog rendered 8 of
    /// `MLeaderStyle`'s 9 settable fields. This exercises the new dynamic key/value table: the
    /// dialog renders without panicking for an empty map and a populated one, and a map set
    /// through the real `mleaderstyle` command (as the table's own add/edit/remove would send)
    /// round-trips into the doc model, including rejecting an invalid entry (empty tag) the
    /// same way the engine already does for every other `mleaderstyle` field.
    #[test]
    fn dialog_renders_block_attribs_table_and_round_trips_through_the_real_command() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("point", json!({"at": [0.0, 0.0]})).unwrap();

        // Empty map (the default): must render without panicking.
        route(&mut app, "mleaderstyle", &Value::Null).unwrap().unwrap();
        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "mleaderstyle", &mut open)).drop_without_applying_deltas();
        assert!(open);

        // Set a populated map through the real command, same as the table's "Add attribute"
        // row followed by typing would.
        app.run("mleaderstyle", json!({"name": "Standard", "blockAttribs": {"NUM": "1", "DESC": "Pipe"}, "current": false})).unwrap();
        let st = app.session.doc().unwrap().mleader_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
        assert_eq!(st.block_attribs.len(), 2);
        assert_eq!(st.block_attribs.get("NUM").map(String::as_str), Some("1"));
        assert_eq!(st.block_attribs.get("DESC").map(String::as_str), Some("Pipe"));

        // Render again with the populated map: still must not panic.
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "mleaderstyle", &mut open)).drop_without_applying_deltas();
        assert!(open);

        // An empty tag (as a cleared-out "Tag" field would send) is rejected by the engine's
        // own `valid_block_attribs`, leaving the style untouched — matching every other
        // `mleaderstyle` field's hostile-input handling, not a new UI-side data path.
        let err = app.run("mleaderstyle", json!({"name": "Standard", "blockAttribs": {"": "x"}, "current": false})).unwrap_err().to_string();
        assert!(!err.is_empty());
        let st2 = app.session.doc().unwrap().mleader_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
        assert_eq!(st2.block_attribs, st.block_attribs, "rejected edit leaves the style untouched");
    }

    /// F10: `leaderType` (straight/spline/none, the per-style default MLEADER creation falls
    /// back to) had no dialog widget. The dialog renders the new `Field::Choice` dropdown without
    /// panicking for every value, and setting it through the real `mleaderstyle` command — the
    /// same path the dropdown sends on selection — round-trips into the doc model.
    #[test]
    fn dialog_renders_leader_type_choice_and_round_trips_through_the_real_command() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        app.run("point", json!({"at": [0.0, 0.0]})).unwrap();

        // Default (Straight): must render without panicking.
        route(&mut app, "mleaderstyle", &Value::Null).unwrap().unwrap();
        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "mleaderstyle", &mut open)).drop_without_applying_deltas();
        assert!(open);
        let st = app.session.doc().unwrap().mleader_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
        assert_eq!(st.leader_type, cadcraft_doc::LeaderType::Straight);

        // Set it through the real command, same as the dropdown's selection would send.
        for (value, want) in
            [("spline", cadcraft_doc::LeaderType::Spline), ("none", cadcraft_doc::LeaderType::None), ("straight", cadcraft_doc::LeaderType::Straight)]
        {
            app.run("mleaderstyle", json!({"name": "Standard", "leaderType": value, "current": false})).unwrap();
            let st = app.session.doc().unwrap().mleader_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
            assert_eq!(st.leader_type, want, "{value}");
            // Must still render without panicking for every leader type value.
            ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "mleaderstyle", &mut open)).drop_without_applying_deltas();
            assert!(open);
        }

        // An invalid value is rejected by the engine, leaving the style untouched.
        let before = app.session.doc().unwrap().mleader_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
        let err = app.run("mleaderstyle", json!({"name": "Standard", "leaderType": "wavy", "current": false})).unwrap_err().to_string();
        assert!(!err.is_empty());
        let after = app.session.doc().unwrap().mleader_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
        assert_eq!(before, after, "rejected edit leaves the style untouched");
    }
}

#[cfg(test)]
mod dimstyle_tests;

#[cfg(test)]
mod dimstyle_dialog_tests {
    use super::*;
    use cadcraft_engine::Session;

    /// DIMSTYLE had no manager dialog at all before this (typed bare `dimstyle` just errored
    /// "`name` is required" — no route() entry opened a dialog, unlike every other style
    /// command). This renders the new dialog, with all of `DIM_NUM_FIELDS`/`DIM_BOOL_FIELDS`
    /// present, and round-trips a representative field of each kind through the real
    /// `dimstyle` command (not a dialog-local copy): a negative-valued field (centre mark,
    /// confirming the `>= 0` clamp was correctly widened) and a boolean.
    #[test]
    fn dialog_opens_and_round_trips_fields_through_the_real_command() {
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        route(&mut app, "dimstyle", &Value::Null).unwrap().unwrap();
        assert_eq!(app.ui.dialog.as_deref(), Some("dimstyle"));
        let ctx = egui::Context::default();
        let mut open = true;
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "dimstyle", &mut open)).drop_without_applying_deltas();
        assert!(open);

        app.run("dimstyle", json!({"name": "Standard", "centerMark": -2.5, "tolerance": true, "current": false})).unwrap();
        let st = app.session.doc().unwrap().dim_styles.iter().find(|s| s.name == "Standard").cloned().unwrap();
        assert_eq!(st.center_mark, -2.5, "negative centre-mark (lines) must reach the style");
        assert!(st.tolerance);
        ctx.run_ui(egui::RawInput::default(), |ui| dialog(&mut app, ui.ctx(), "dimstyle", &mut open)).drop_without_applying_deltas();
        assert!(open);
    }
}
