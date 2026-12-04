//! The editing transform must agree with the rotated paper projection.
use cadcraft_geom::Vec2;
use cadcraft_ui_egui::canvas::Xf;
use egui::{Pos2, Rect};

#[test]
fn rotated_editing_points_vectors_and_four_corner_bounds() {
    for degrees in [0.0_f64, 90.0, -30.0, 45.0] {
        let xf = Xf {
            rect: Rect::from_min_max(Pos2::new(50.0, 30.0), Pos2::new(1050.0, 430.0)),
            center: Vec2::new(120.0, -35.0),
            scale: 4.0,
            twist: degrees.to_radians(),
        };
        for point in [xf.center, Vec2::new(123.0, -34.0), Vec2::new(50.0, 60.0)] {
            assert!(xf.to_world(xf.to_screen(point)).near(point, 2e-5), "{degrees} {point:?}");
        }
        let a = Pos2::new(250.0, 130.0);
        let b = Pos2::new(550.0, 330.0);
        assert!((xf.to_world(b) - xf.to_world(a)).near(xf.world_delta(b - a), 1e-10));
        let bounds = xf.world_bounds();
        for corner in [xf.rect.left_top(), xf.rect.right_top(), xf.rect.right_bottom(), xf.rect.left_bottom()] {
            let p = xf.to_world(corner);
            assert!(bounds.expand(1e-9).contains(p), "{degrees} missed {p:?}: {bounds:?}");
        }
    }
}
