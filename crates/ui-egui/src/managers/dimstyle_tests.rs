use super::*;
use cadcraft_engine::Session;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

struct State {
    app: CadApp,
    last: Action,
}

fn harness_with(app: CadApp) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(vec2(1400.0, 1000.0)).build_ui_state(
        |ui, state: &mut State| {
            crate::theme::apply(ui.ctx(), egui::Theme::Dark, false);
            if let Some((cmd, params)) = dimstyle(&mut state.app, ui.ctx(), &mut true) {
                state.last = Some((cmd, params.clone()));
                let result = state.app.run(cmd, params).unwrap();
                assert!(result.get("ignored").is_none(), "{result}");
            }
        },
        State { app, last: None },
    );
    h.run_steps(4);
    h
}

fn harness() -> Harness<'static, State> {
    harness_with(CadApp::new(Session::new(), crate::Services::default()))
}

fn choose(h: &mut Harness<'_, State>, row: &str, option: &str) {
    goto_tab(h, row);
    h.get_by_role_and_label(Role::ComboBox, row).scroll_to_me();
    h.run_steps(5);
    h.get_by_role_and_label(Role::ComboBox, row).click();
    h.run_steps(5);
    h.get_by_label(option).scroll_to_me();
    h.run_steps(5);
    h.get_by_label(option).click();
    h.run_steps(4);
}

/// Which of [`super::DIMSTYLE_TABS`] a field's dialog label renders on, mirroring
/// `super::dimstyle_tab` but keyed by the human label the tests click rather than the JSON key
/// (both must group the same field the same way, and every row the tests touch is listed here).
fn tab_for_label(row: &str) -> &'static str {
    match row {
        "Main arrow (DIMBLK)" | "First arrow (DIMBLK1)" | "Second arrow (DIMBLK2)" | "Leader arrow (DIMLDRBLK)" => "Symbols and Arrows",
        "Dimension text color" | "Text fill color" | "Text justification (DIMJUST)" => "Text",
        row if row.starts_with("Text background") => "Text",
        "Fit priority (DIMATFIT)" => "Fit",
        "Linear unit format (DIMLUNIT)" => "Primary Units",
        _ => "Lines",
    }
}

/// Selects the tab a row lives on (idempotent: clicking an already-active tab is harmless), so
/// a direct widget access that bypasses [`choose`] still lands on the right tab after the dialog
/// is freshly opened or rebuilt (each new `Harness` starts back on the first tab, "Lines").
fn goto_tab(h: &mut Harness<'_, State>, row: &str) {
    let tab = tab_for_label(row);
    if h.query_by_label(tab).is_some() {
        h.get_by_label(tab).click();
        h.run_steps(3);
    }
}

#[test]
fn numeric_enum_widgets_dispatch_integer_choices_to_a_non_current_style_and_reopen() {
    let mut app = CadApp::new(Session::new(), crate::Services::default());
    app.run("dimstyle", json!({"name": "F7 enums", "current": false})).unwrap();
    let mut h = harness_with(app);
    h.get_by_label("F7 enums").click();
    h.run_steps(5);
    for (row, key, options) in [
        (
            "Linear unit format (DIMLUNIT)",
            "linearUnit",
            vec![
                (1, "Scientific"),
                (2, "Decimal"),
                (3, "Engineering"),
                (4, "Architectural"),
                (5, "Fractional"),
                (6, "Windows desktop (decimal fallback)"),
            ],
        ),
        (
            "Text justification (DIMJUST)",
            "textJust",
            vec![
                (1, "Next to extension line 1"),
                (2, "Next to extension line 2"),
                (3, "Above and aligned with extension line 1"),
                (4, "Above and aligned with extension line 2"),
                (0, "Centered between extension lines"),
            ],
        ),
        (
            "Fit priority (DIMATFIT)",
            "fit",
            vec![(0, "Both text and arrows outside"), (1, "Arrows first, then text"), (2, "Text first, then arrows"), (3, "Whichever fits best")],
        ),
    ] {
        for (value, option) in options {
            choose(&mut h, row, option);
            let expected = json!({"name": "F7 enums", key: value, "current": false});
            assert_eq!(h.state().last, Some(("dimstyle", expected.clone())));
            assert!(h.state().last.as_ref().unwrap().1[key].as_u64().is_some(), "the widget must emit an integer, not a label or float");
            let listed = h.state_mut().app.run("dimstyle.list", json!({"name": "F7 enums"})).unwrap();
            assert_eq!(listed["style"][key], json!(value));
            let doc = h.state().app.session.doc().unwrap();
            assert_eq!(doc.header.str("DIMSTYLE", "Standard"), "Standard");
            assert_eq!(
                serde_json::to_value(doc.dim_style("Standard").unwrap()).unwrap()[key],
                serde_json::to_value(cadcraft_doc::DimStyle::default()).unwrap()[key]
            );
            let mut reopened = harness_with(h.into_state().app);
            reopened.get_by_label("F7 enums").click();
            reopened.run_steps(5);
            goto_tab(&mut reopened, row);
            let node = reopened.get_by_role_and_label(Role::ComboBox, row);
            assert_eq!(node.value().as_deref(), Some(option));
            assert_eq!(node.accesskit_node().labelled_by().count(), 1);
            assert!(reopened.state().last.is_none(), "opening a manager must not dispatch a change");
            h = reopened;
        }
    }
    if let Some(path) = std::env::var_os("CADCRAFT_F7_ENUM_CAPTURE") {
        h.get_by_role_and_label(Role::ComboBox, "Fit priority (DIMATFIT)").scroll_to_me();
        h.run_steps(5);
        h.render().unwrap().save(path).unwrap();
    }
}

#[test]
fn loaded_unsupported_numeric_enums_survive_drawing_and_unrelated_edits_until_explicit_selection() {
    // Simulate a loaded style, bypassing command validation only in the input fixture.
    let mut loaded = cadcraft_doc::Drawing::default();
    let mut style = serde_json::to_value(cadcraft_doc::DimStyle::default()).unwrap();
    style["linearUnit"] = json!(0);
    style["textJust"] = json!(255);
    style["fit"] = json!(255);
    loaded.dim_styles = vec![serde_json::from_value(style).unwrap()];
    let mut session = Session::new();
    session.open_drawing(loaded, "Unsupported enums", None);
    let mut h = harness_with(CadApp::new(session, crate::Services::default()));
    let fields = [
        ("Linear unit format (DIMLUNIT)", "linearUnit", 0, "Decimal", 2),
        ("Text justification (DIMJUST)", "textJust", 255, "Centered between extension lines", 0),
        ("Fit priority (DIMATFIT)", "fit", 255, "Whichever fits best", 3),
    ];
    assert!(h.state().last.is_none());
    for (row, _, value, _, _) in fields {
        goto_tab(&mut h, row);
        assert_eq!(h.get_by_role_and_label(Role::ComboBox, row).value(), Some(format!("Unsupported ({value})")));
    }
    choose(&mut h, "Dimension lineweight", "0.25 mm");
    let mut h = harness_with(h.into_state().app);
    assert!(h.state().last.is_none());
    for (row, key, value, option, replacement) in fields {
        let listed = h.state_mut().app.run("dimstyle.list", json!({"name": "Standard"})).unwrap();
        assert_eq!(listed["style"][key], json!(value));
        goto_tab(&mut h, row);
        h.get_by_role_and_label(Role::ComboBox, row).scroll_to_me();
        h.run_steps(5);
        h.get_by_role_and_label(Role::ComboBox, row).click();
        h.run_steps(5);
        h.key_press(egui::Key::Escape);
        h.run_steps(5);
        assert!(h.state().last.is_none(), "opening and dismissing a picker must preserve unsupported codes");
        choose(&mut h, row, option);
        assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "Standard", key: replacement, "current": false}))));
        let listed = h.state_mut().app.run("dimstyle.list", json!({"name": "Standard"})).unwrap();
        assert_eq!(listed["style"][key], json!(replacement));
        h.state_mut().last = None;
    }
}

#[test]
fn text_fill_mode_activates_fill_color_without_switching_the_current_style() {
    let mut app = CadApp::new(Session::new(), crate::Services::default());
    app.run("dimstyle", json!({"name": "F7 custom", "current": false})).unwrap();
    let mut h = harness_with(app);
    h.get_by_label("F7 custom").click();
    h.run_steps(5);
    let row = "Text background (0 none, 1 drawing, 2 fill color)";
    goto_tab(&mut h, row);
    for mode in [2, 1, 0] {
        h.get_by_role_and_label(Role::TextInput, row).scroll_to_me();
        h.run_steps(5);
        h.get_by_role_and_label(Role::TextInput, row).focus();
        h.run_steps(3);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.get_by_role_and_label(Role::TextInput, row).type_text(&mode.to_string());
        h.run_steps(3);
        h.key_press(egui::Key::Enter);
        h.run_steps(5);
        assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "F7 custom", "textFill": mode as f64, "current": false}))));
        let doc = h.state().app.session.doc().unwrap();
        assert_eq!(doc.dim_style("F7 custom").unwrap().text_fill, mode);
        assert_eq!(doc.header.str("DIMSTYLE", "Standard"), "Standard");
    }
    choose(&mut h, "Dimension lineweight", "0.25 mm");
    assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "F7 custom", "dimLineweight": 25, "current": false}))));
    assert_eq!(h.state().app.session.doc().unwrap().dim_style("Standard").unwrap().dim_lineweight, -2);
}

#[test]
fn color_widgets_use_the_shared_palette_and_preserve_logical_and_true_colors() {
    use cadcraft_color::{Color, Rgb};
    let mut h = harness();
    for (row, key) in [
        ("Dimension line color", "dimLineColor"),
        ("Extension line color", "extLineColor"),
        ("Dimension text color", "textColor"),
        ("Text fill color", "textFillColor"),
    ] {
        for (option, color) in [("ByLayer", Color::ByLayer), ("ByBlock", Color::ByBlock)] {
            choose(&mut h, row, option);
            assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "Standard", key: color, "current": false}))));
            let style = h.state_mut().app.run("dimstyle.list", json!({"name": "Standard"})).unwrap();
            assert_eq!(style["style"][key], json!(color));
        }
        h.get_by_role_and_label(Role::ComboBox, row).click();
        h.run_steps(5);
        h.get_by_label("ByBlock").scroll_to_me();
        h.run_steps(5);
        // The shared ACI palette paints its swatches rather than using labelled buttons.
        // Click the actual primary-red swatch, located from its painted bounds (not a
        // hard-coded screen coordinate or a separate JSON mutation).
        fn red_swatch(shape: &egui::Shape) -> Option<egui::Rect> {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().find_map(red_swatch),
                egui::Shape::Rect(rect) if rect.fill == egui::Color32::RED && (rect.rect.width() - 17.0).abs() < 0.1 => Some(rect.rect),
                _ => None,
            }
        }
        let red = h
            .output()
            .shapes
            .iter()
            .find_map(|shape| red_swatch(&shape.shape).filter(|rect| shape.clip_rect.contains(rect.center())))
            .expect("the shared palette's primary-red ACI swatch")
            .center();
        h.event(egui::Event::PointerMoved(red));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: red, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(5);
        assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "Standard", key: Color::Index(1), "current": false}))));
        let style = h.state_mut().app.run("dimstyle.list", json!({"name": "Standard"})).unwrap();
        assert_eq!(style["style"][key], json!(Color::Index(1)));
        h.get_by_role_and_label(Role::ComboBox, row).click();
        h.run_steps(5);
        h.get_by_label("True Color").scroll_to_me();
        h.run_steps(5);
        h.get_by_label("True Color").click();
        h.run_steps(5);
        h.get_by_label("Apply true color").scroll_to_me();
        h.run_steps(5);
        h.get_by_label("Apply true color").click();
        h.run_steps(5);
        assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "Standard", key: Color::True(Rgb(255, 0, 0)), "current": false}))));
        let style = h.state_mut().app.run("dimstyle.list", json!({"name": "Standard"})).unwrap();
        assert_eq!(style["style"][key], json!(Color::True(Rgb(255, 0, 0))));
        assert_eq!(h.get_by_role_and_label(Role::ComboBox, row).accesskit_node().labelled_by().count(), 1);
    }
    let mut h = harness_with(h.into_state().app);
    for row in ["Dimension line color", "Extension line color", "Dimension text color", "Text fill color"] {
        goto_tab(&mut h, row);
        assert_eq!(h.get_by_role_and_label(Role::ComboBox, row).value().as_deref(), Some("255,0,0"));
    }
}

#[test]
fn name_widgets_preserve_empty_defaults_and_choose_supported_names() {
    let mut app = CadApp::new(Session::new(), crate::Services::default());
    app.run("point", json!({"at": [0, 0]})).unwrap();
    let handle = app.session.doc().unwrap().model.iter().next().unwrap().handle.hex();
    app.run("block", json!({"name": "F7 Arrow", "base": [0, 0], "handles": [handle], "keep": "retain"})).unwrap();
    app.run("linetype", json!({"text": "*F7_DASH,Original test pattern\nA,.5,-.25\n"})).unwrap();
    let mut h = harness_with(app);
    for (row, key, default, options) in [
        ("Main arrow (DIMBLK)", "arrowBlock", "Closed filled (default)", vec!["_Open", "_Open30"]),
        ("First arrow (DIMBLK1)", "arrowBlock1", "Use main arrow (DIMBLK)", vec!["_Dot", "_DotSmall"]),
        ("Second arrow (DIMBLK2)", "arrowBlock2", "Use main arrow (DIMBLK)", vec!["_None", "_ClosedBlank"]),
        ("Leader arrow (DIMLDRBLK)", "leaderArrowBlock", "Closed filled (default)", vec!["_Open90", "_Origin"]),
        ("Dimension linetype", "dimLinetype", "ByBlock (default)", vec!["Continuous", "F7_DASH", "ByLayer", "ByBlock"]),
        ("First extension linetype", "extLinetype1", "ByBlock (default)", vec!["Continuous", "F7_DASH", "ByLayer", "ByBlock"]),
        ("Second extension linetype", "extLinetype2", "ByBlock (default)", vec!["Continuous", "F7_DASH", "ByLayer", "ByBlock"]),
    ] {
        for option in options.into_iter().chain(std::iter::once(default)) {
            let value = if option == default { "" } else { option };
            choose(&mut h, row, option);
            assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "Standard", key: value, "current": false}))));
            let style = h.state_mut().app.run("dimstyle.list", json!({"name": "Standard"})).unwrap();
            assert_eq!(style["style"][key], json!(value));
            let node = h.get_by_role_and_label(Role::ComboBox, row);
            assert_eq!(node.accesskit_node().labelled_by().count(), 1);
            assert_eq!(node.value().as_deref(), Some(option));
        }
    }
    // Rebuild the actual manager from the drawing, without retaining widget memory.
    let mut h = harness_with(h.into_state().app);
    choose(&mut h, "Main arrow (DIMBLK)", "_Open30");
    let mut h = harness_with(h.into_state().app);
    goto_tab(&mut h, "Main arrow (DIMBLK)");
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Main arrow (DIMBLK)").value().as_deref(), Some("_Open30"));
    choose(&mut h, "First arrow (DIMBLK1)", "_Dot");
    assert_eq!(h.state().app.session.doc().unwrap().dim_style("Standard").unwrap().arrow_block, "_Open30");
    if let Some(path) = std::env::var_os("CADCRAFT_F7_CAPTURE") {
        h.get_by_role_and_label(Role::ComboBox, "Dimension lineweight").scroll_to_me();
        h.run_steps(5);
        h.render().unwrap().save(path).unwrap();
    }
}

#[test]
fn custom_arrow_blocks_are_preserved_but_not_offered_as_renderable_choices() {
    let mut app = CadApp::new(Session::new(), crate::Services::default());
    app.run("point", json!({"at": [0, 0]})).unwrap();
    let handle = app.session.doc().unwrap().model.iter().next().unwrap().handle.hex();
    app.run("block", json!({"name": "F7 Unsupported Arrow", "base": [0, 0], "handles": [handle], "keep": "retain"})).unwrap();
    app.run("dimstyle", json!({"name": "Standard", "arrowBlock": "F7 Unsupported Arrow", "current": false})).unwrap();
    let mut h = harness_with(app);
    choose(&mut h, "Dimension lineweight", "0.25 mm");
    assert_eq!(h.state().app.session.doc().unwrap().dim_style("Standard").unwrap().arrow_block, "F7 Unsupported Arrow");
    goto_tab(&mut h, "Main arrow (DIMBLK)");
    h.get_by_role_and_label(Role::ComboBox, "Main arrow (DIMBLK)").scroll_to_me();
    h.run_steps(5);
    h.get_by_role_and_label(Role::ComboBox, "Main arrow (DIMBLK)").click();
    h.run_steps(5);
    assert!(h.query_by_label("F7 Unsupported Arrow").is_none(), "custom block geometry cannot render as an arrow yet");
}

#[test]
fn seven_tabs_render_and_switching_shows_only_that_tabs_fields() {
    let h = harness();
    // All seven of AutoCAD's real Dimension Style tabs render, in AutoCAD's order — this is
    // the actual structural change: DimStyle used to be one flat page, not seven named tabs.
    for name in super::DIMSTYLE_TABS {
        assert!(h.query_by_label(name).is_some(), "tab {name:?} must render");
    }
    // The default tab (Lines) shows a Lines-only field and hides a Symbols-and-Arrows-only
    // and a Text-only field; after selecting Symbols and Arrows, the reverse holds. This proves
    // the fields are actually partitioned per tab, not all shown on one page with a tab-looking
    // decoration on top.
    assert!(h.query_by_role_and_label(Role::ComboBox, "Dimension lineweight").is_some());
    assert!(h.query_by_role_and_label(Role::ComboBox, "Main arrow (DIMBLK)").is_none());
    assert!(h.query_by_role_and_label(Role::ComboBox, "Dimension text color").is_none());
    let mut h = h;
    h.get_by_label("Symbols and Arrows").click();
    h.run_steps(5);
    assert!(h.query_by_role_and_label(Role::ComboBox, "Main arrow (DIMBLK)").is_some());
    assert!(h.query_by_role_and_label(Role::ComboBox, "Dimension lineweight").is_none());
    h.get_by_label("Text").click();
    h.run_steps(5);
    assert!(h.query_by_role_and_label(Role::ComboBox, "Dimension text color").is_some());
    assert!(h.query_by_role_and_label(Role::ComboBox, "Main arrow (DIMBLK)").is_none());
}

#[test]
fn lineweight_widgets_dispatch_dxf_hundredths_and_logical_values() {
    let mut h = harness();
    for (row, key) in [("Dimension lineweight", "dimLineweight"), ("Extension lineweight", "extLineweight")] {
        for (option, value) in [("0.25 mm", 25), ("ByLayer", -1), ("Default", -3), ("ByBlock", -2)] {
            choose(&mut h, row, option);
            assert_eq!(h.state().last, Some(("dimstyle", json!({"name": "Standard", key: value, "current": false}))));
            let style = h.state().app.session.doc().unwrap().dim_style("Standard").unwrap();
            assert_eq!(if key == "dimLineweight" { style.dim_lineweight } else { style.ext_lineweight }, value);
            assert_eq!(h.state().app.session.doc().unwrap().header.str("DIMSTYLE", "Standard"), "Standard");
            let node = h.get_by_role_and_label(Role::ComboBox, row);
            assert_eq!(node.accesskit_node().labelled_by().count(), 1);
            assert_eq!(node.value().as_deref(), Some(option));
        }
    }
}
