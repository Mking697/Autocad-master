//! Original literal DXF VIEWPORT fixture: DCS center, WCS target and group 51 twist.
//! Public Autodesk VIEWPORT DXF and Viewport.TwistAngle references define the contract.

use cadcraft_doc::Space;
use cadcraft_geom::Vec2;
use cadcraft_render::{Options, VIEWPORT_CONTENT};

fn fixture(twist: f64) -> String {
    let tags = [
        (0, "SECTION".to_string()),
        (2, "HEADER".into()),
        (9, "$ACADVER".into()),
        (1, "AC1027".into()),
        (0, "ENDSEC".into()),
        (0, "SECTION".into()),
        (2, "ENTITIES".into()),
        (0, "LINE".into()),
        (5, "30".into()),
        (8, "0".into()),
        (10, "100".into()),
        (20, "200".into()),
        (11, "104".into()),
        (21, "200".into()),
        (0, "VIEWPORT".into()),
        (5, "40".into()),
        (8, "0".into()),
        (67, "1".into()),
        (410, "Layout1".into()),
        (10, "50".into()),
        (20, "60".into()),
        (40, "40".into()),
        (41, "20".into()),
        (12, "3".into()),
        (22, "4".into()),
        (17, "100".into()),
        (27, "200".into()),
        (37, "7".into()),
        (16, "0".into()),
        (26, "0".into()),
        (36, "1".into()),
        (45, "10".into()),
        (51, twist.to_string()),
        (68, "2".into()),
        (69, "2".into()),
        (90, "32768".into()),
        (0, "ENDSEC".into()),
        (0, "EOF".into()),
    ];
    tags.into_iter().map(|(code, value)| format!("{code}\n{value}\n")).collect()
}

#[test]
fn imported_quarter_turn_uses_dcs_center_and_wcs_target_in_canvas_and_plot() {
    let drawing = cadcraft_io::read_dxf(fixture(90.0).as_bytes()).unwrap();
    let space = Space::Paper("Layout1".into());
    // Model (100,200) is DCS (0,0), not the view center DCS (3,4).
    // Quarter-turn WCS +X maps to display +Y, with 2 paper units/model unit.
    for list in [cadcraft_render::build(&drawing, &space, &Options::default()), cadcraft_render::build_plot(&drawing, &space, &Options::default())] {
        let points: Vec<Vec2> = list.prims.iter().filter(|p| p.handle == VIEWPORT_CONTENT).flat_map(|p| list.points(p).iter().copied()).collect();
        assert!(points.iter().any(|p| p.near(Vec2::new(44.0, 52.0), 1e-8)), "missing first projected endpoint: {points:?}");
        assert!(points.iter().any(|p| p.near(Vec2::new(44.0, 60.0), 1e-8)), "missing rotated endpoint: {points:?}");
    }
}

#[test]
fn native_formats_preserve_twist_target_and_projected_geometry() {
    use cadcraft_doc::EntityKind;
    for angle in [0.0, 90.0, -30.0, 450.0] {
        let original = cadcraft_io::read_dxf(fixture(angle).as_bytes()).unwrap();
        let viewport = |drawing: &cadcraft_doc::Drawing| {
            drawing
                .layout("Layout1")
                .unwrap()
                .entities
                .iter()
                .find_map(|e| match &e.kind {
                    EntityKind::Viewport(v) if v.id == 2 => Some(v.clone()),
                    _ => None,
                })
                .unwrap()
        };
        let before = viewport(&original);
        for name in ["view.dxf", "view.dwg", "view.dwt"] {
            let bytes = cadcraft_io::write(&original, name).unwrap();
            let after = cadcraft_io::read(&bytes, name).unwrap();
            let got = viewport(&after);
            assert!((got.twist - before.twist).abs() < 1e-10, "{angle} {name}: {got:?}");
            assert!(got.view_center.near(before.view_center, 1e-9), "{angle} {name}");
            assert_eq!(got.view_target, before.view_target, "{angle} {name}");
            let a = before.model_to_paper().unwrap();
            let b = got.model_to_paper().unwrap();
            for p in [Vec2::new(100.0, 200.0), Vec2::new(104.0, 200.0)] {
                assert!(a.apply(p).near(b.apply(p), 1e-8), "{angle} {name}");
                assert!(got.paper_to_model().unwrap().apply(b.apply(p)).near(p, 1e-8));
            }
        }
    }
}

#[test]
fn old_json_defaults_and_hostile_projection_do_not_panic() {
    use cadcraft_doc::Viewport;
    let old = serde_json::json!({"center":{"x":0,"y":0,"z":0},"width":10,"height":10,"viewCenter":{"x":0,"y":0},"viewHeight":10});
    let legacy: Viewport = serde_json::from_value(old).unwrap();
    assert_eq!(legacy.twist, 0.0);
    assert_eq!(legacy.view_target, cadcraft_geom::Vec3::ZERO);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0, 1e-310] {
        let invalid = Viewport { view_height: value, ..legacy.clone() };
        assert!(invalid.model_to_paper().is_none());
        assert!(invalid.paper_to_model().is_none());
    }
    let invalid = Viewport { twist: f64::NAN, ..legacy };
    assert!(invalid.model_to_paper().is_none());
}
