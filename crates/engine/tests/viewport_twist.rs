//! Paper-viewport twist follows editing, navigation and projected object snaps.
use cadcraft_doc::{EntityKind, Handle, Viewport};
use cadcraft_engine::snap::{mode, osnap};
use cadcraft_engine::{Session, View};
use cadcraft_geom::Vec2;
use serde_json::json;

fn session() -> (Session, String) {
    let mut s = Session::new();
    s.new_drawing(true);
    s.execute("line", &json!({"points":[[0,0],[4,0]]})).unwrap();
    s.execute("layout.set", &json!({"name":"Layout1"})).unwrap();
    let r = s.execute("mview", &json!({"p1":[30,50],"p2":[70,70]})).unwrap();
    let h = r["viewports"][0].as_str().unwrap().to_string();
    s.execute("viewport.set", &json!({"handle":h,"scale":2,"center":[0,0]})).unwrap();
    (s, h)
}
fn vp(s: &Session, h: &str) -> Viewport {
    match &s.doc().unwrap().entity(Handle::parse_hex(h).unwrap()).unwrap().kind {
        EntityKind::Viewport(v) => v.clone(),
        _ => panic!("viewport"),
    }
}

#[test]
fn rotated_clip_recenter_and_chspace_preserve_appearance() {
    let (mut s, h) = session();
    s.execute("viewport.set", &json!({"handle":h,"twist":90})).unwrap();
    let before = vp(&s, &h);
    let point = Vec2::new(4.0, 0.0);
    let paper = before.model_to_paper().unwrap().apply(point);
    s.execute("vpclip", &json!({"handle":h,"points":[[40,53],[68,53],[68,69],[40,69]]})).unwrap();
    assert!(vp(&s, &h).model_to_paper().unwrap().apply(point).near(paper, 1e-9));
    s.execute("layout.set", &json!({"name":"Model"})).unwrap();
    let line = s.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).unwrap().handle;
    s.execute("chspace", &json!({"handles":[line.hex()],"to":"Layout1","viewport":h})).unwrap();
    let projected = s
        .doc()
        .unwrap()
        .layout("Layout1")
        .unwrap()
        .entities
        .iter()
        .find_map(|e| if let EntityKind::Line(l) = &e.kind { Some((e.handle, l.clone())) } else { None })
        .unwrap();
    assert!(projected.1.b.xy().near(paper, 1e-9));
    s.execute("layout.set", &json!({"name":"Layout1"})).unwrap();
    s.execute("chspace", &json!({"handles":[projected.0.hex()],"viewport":h})).unwrap();
    let restored = s.doc().unwrap().model.iter().find_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l) } else { None }).unwrap();
    assert!(restored.a.xy().near(Vec2::ZERO, 1e-9));
    assert!(restored.b.xy().near(point, 1e-9));
}

#[test]
fn matchprop_copies_viewport_twist_but_not_destination_paper_placement() {
    let (mut s, h) = session();
    s.execute("viewport.set", &json!({"handle":h,"twist":90})).unwrap();
    let result = s.execute("mview", &json!({"p1":[100,40],"p2":[120,70]})).unwrap();
    let other = result["viewports"][0].as_str().unwrap().to_owned();
    let before = vp(&s, &other);
    s.execute("matchprop", &json!({"source":h,"targets":[other],"properties":["viewport"]})).unwrap();
    let got = vp(&s, &other);
    assert!((got.twist - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(got.center, before.center);
    assert_eq!(got.width, before.width);
    assert_eq!(got.height, before.height);
    assert_eq!(got.view_center, before.view_center);
    s.execute("undo", &json!({})).unwrap();
    assert_eq!(vp(&s, &other), before);
    s.execute("matchprop", &json!({"source":h,"targets":[other],"properties":["layer"]})).unwrap();
    assert_eq!(vp(&s, &other).twist, before.twist);
}

#[test]
fn rotated_zoom_extents_fits_display_axes_and_locked_pan_moves_only_paper() {
    let (mut s, h) = session();
    s.execute("viewport.set", &json!({"handle":h,"twist":90})).unwrap();
    s.execute("mspace", &json!({"handle":h})).unwrap();
    s.zoom_extents().unwrap();
    assert!(vp(&s, &h).view_height >= 4.0);
    s.execute("viewport.set", &json!({"handle":h,"locked":true})).unwrap();
    let before = vp(&s, &h);
    let paper = s.state().unwrap().paper_view();
    let view = s.state().unwrap().view();
    s.state_mut().unwrap().set_view_quiet(View { center: view.center + Vec2::new(1.0, 0.0), height: view.height });
    let after = s.state().unwrap().paper_view();
    assert_eq!(vp(&s, &h), before);
    assert!(after.center.near(paper.center + Vec2::new(0.0, before.height / before.view_height), 1e-9));
}

#[test]
fn rotated_interactive_window_is_screen_aligned() {
    let (mut s, h) = session();
    s.execute("viewport.set", &json!({"handle":h,"twist":90})).unwrap();
    s.execute("mspace", &json!({"handle":h})).unwrap();
    let a = Vec2::new(-1.0, 1.0);
    let b = Vec2::new(5.0, -1.0);
    assert!(s.begin_window(a));
    s.idle_click(b, false).unwrap();
    assert_eq!(s.selection().len(), 1);
    assert!(cadcraft_engine::select::window_crossing(b, a, std::f64::consts::FRAC_PI_2));
    assert!(!cadcraft_engine::select::window_crossing(a, b, std::f64::consts::FRAC_PI_2));
}

#[test]
fn set_twist_is_degrees_undoable_and_respects_display_lock() {
    let (mut s, h) = session();
    let result = s.execute("viewport.set", &json!({"handle":h,"twist":450})).unwrap();
    assert_eq!(result[0]["twist"], json!(90.0));
    assert!((vp(&s, &h).twist - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    s.execute("u", &json!({})).unwrap();
    assert_eq!(vp(&s, &h).twist, 0.0);
    s.execute("redo", &json!({})).unwrap();
    s.execute("viewport.set", &json!({"handle":h,"locked":true})).unwrap();
    let before = vp(&s, &h);
    assert!(s.execute("viewport.set", &json!({"handle":h,"twist":0})).is_err());
    assert_eq!(vp(&s, &h), before);
    for bad in [json!(null), json!("90"), json!([]), json!({}), json!(1e308)] {
        assert!(s.execute("viewport.set", &json!({"handle":h,"twist":bad,"locked":false})).is_err());
        assert_eq!(vp(&s, &h), before);
    }
}

#[test]
fn quarter_turn_projects_paper_snaps_and_keeps_model_coordinates() {
    let (mut s, h) = session();
    s.doc_mut()
        .unwrap()
        .modify_entity(Handle::parse_hex(&h).unwrap(), |e| {
            if let EntityKind::Viewport(v) = &mut e.kind {
                v.twist = std::f64::consts::FRAC_PI_2;
            }
        })
        .unwrap();
    let hit = osnap(s.doc().unwrap(), &s.space(), Vec2::new(50.1, 68.1), 0.5, mode::END, None, false).expect("rotated endpoint");
    assert!(hit.point.near(Vec2::new(50.0, 68.0), 1e-9));
    assert!(hit.viewport.unwrap().point.near(Vec2::new(4.0, 0.0), 1e-9));
}

#[test]
fn active_rotated_view_maps_screen_center_and_stores_pan_in_model_axes() {
    let (mut s, h) = session();
    s.doc_mut()
        .unwrap()
        .modify_entity(Handle::parse_hex(&h).unwrap(), |e| {
            if let EntityKind::Viewport(v) = &mut e.kind {
                v.twist = std::f64::consts::FRAC_PI_2;
            }
        })
        .unwrap();
    s.execute("view.set", &json!({"center":[54,60],"height":40})).unwrap();
    s.execute("mspace", &json!({"handle":h})).unwrap();
    let v = s.state().unwrap().view();
    assert!(v.center.near(Vec2::new(0.0, -2.0), 1e-9), "{v:?}");
    let old = vp(&s, &h);
    s.state_mut().unwrap().set_view_quiet(View { center: v.center + Vec2::new(1.0, 0.0), height: v.height });
    let new = vp(&s, &h);
    assert!(new.view_center.near(old.view_center + Vec2::new(1.0, 0.0), 1e-9));
}
