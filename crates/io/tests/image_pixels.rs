//! Exporters must embed real pixels, not substitute vector outline boxes.
use cadcraft_doc::{Common, Drawing, EntityKind, Image, Space};
use cadcraft_geom::Vec2;
use cadcraft_io::{PdfOptions, pdf, svg};
use craft_pdf::syntax::object::{Dict, Name, Stream};
use std::ops::Deref;

#[test]
fn png_and_jpeg_pixels_reach_pdf_xobjects_and_svg_embedded_images() {
    for extension in ["png", "jpg"] {
        let dir = std::env::temp_dir().join(format!("cadcraft-image-export-{}-{extension}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("colors.{extension}"));
        let mut original = image::RgbImage::new(8, 8);
        for (x, y, p) in original.enumerate_pixels_mut() {
            *p = image::Rgb(match (x < 4, y < 4) {
                (true, true) => [255, 0, 0],
                (false, true) => [0, 255, 0],
                (true, false) => [0, 0, 255],
                (false, false) => [255, 255, 0],
            });
        }
        original.save(&path).unwrap();
        let mut d = Drawing::new_metric();
        d.source_path = Some(dir.join("host.dxf"));
        d.header.set_i64("IMAGEFRAME", 0);
        let kind = EntityKind::Image(Image { path: format!("colors.{extension}"), size: Vec2::new(8.0, 8.0), ..Default::default() });
        d.add(&Space::Model, Common::default(), kind.clone()).unwrap();
        d.add(&Space::Model, Common::default(), kind).unwrap();

        let svg = svg::export(&d, &Space::Model);
        assert_eq!(svg.matches("data:image/png,").count(), 1, "one shared pixel resource");
        assert_eq!(svg.matches("<use ").count(), 2);
        let matrix: Vec<f64> =
            svg.split("matrix(").nth(1).unwrap().split(')').next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect();
        assert_eq!(&matrix[..4], &[8.0, 0.0, 0.0, 8.0]);
        let encoded = svg.split("data:image/png,").nth(1).unwrap().split('"').next().unwrap();
        let bytes: Vec<u8> = encoded.split('%').skip(1).map(|p| u8::from_str_radix(p, 16).unwrap()).collect();
        let embedded = image::load_from_memory(&bytes).unwrap().to_rgb8();
        let red = embedded.get_pixel(1, 1).0;
        let blue = embedded.get_pixel(1, 6).0;
        assert!(red[0] > 200 && red[1] < 60 && red[2] < 60, "{red:?}");
        assert!(blue[2] > 200 && blue[0] < 60 && blue[1] < 60, "{blue:?}");

        let bytes = pdf(&d, &Space::Model, &PdfOptions::default()).unwrap();
        let doc = craft_pdf::open_slice(&bytes, None).unwrap();
        let resources = doc.pages()[0].raw().get::<Dict<'_>>(b"Resources").unwrap();
        let objects = resources.get::<Dict<'_>>(b"XObject").unwrap();
        let images: Vec<_> = objects
            .keys()
            .filter_map(|k| objects.get::<Stream<'_>>(k.deref()))
            .filter(|s| s.dict().get::<Name<'_>>(b"Subtype").is_some_and(|n| n.as_str() == "Image"))
            .collect();
        assert_eq!(images.len(), 1, "one shared PDF image object");
        let rgb = images[0].decoded().unwrap();
        assert_eq!(rgb.len(), 8 * 8 * 3);
        let sample = |x: usize, y: usize| &rgb[(y * 8 + x) * 3..(y * 8 + x) * 3 + 3];
        assert!(sample(1, 1)[0] > 200 && sample(1, 1)[2] < 60);
        assert!(sample(1, 6)[2] > 200 && sample(1, 6)[0] < 60);
        let content = String::from_utf8_lossy(doc.pages()[0].page_stream().unwrap());
        assert!(content.matches(" Do").count() >= 2, "both placements actually paint the resource");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
