//! U10 batch 2: header variables newly exposed through SETVAR (UNITS' own fields, LTSCALE,
//! CELTSCALE, TEXTSIZE, PSLTSCALE, SNAPANG) round-trip through DXF.

use cadcraft_doc::{Drawing, HVal};

#[test]
fn units_and_scale_variables_round_trip_through_dxf() {
    let mut d = Drawing::new_imperial();
    d.header.set_i64("LUNITS", 4);
    d.header.set_i64("LUPREC", 6);
    d.header.set_i64("AUNITS", 2);
    d.header.set_i64("AUPREC", 3);
    d.header.set_i64("INSUNITS", 4);
    d.header.set_f64("LTSCALE", 2.5);
    d.header.set_f64("CELTSCALE", 0.5);
    d.header.set_f64("TEXTSIZE", 3.25);
    d.header.set_i64("PSLTSCALE", 0);

    let text = cadcraft_io::write_dxf(&d);
    let r = cadcraft_io::read_dxf(text.as_bytes()).unwrap();

    assert_eq!(r.header.get("LUNITS"), Some(&HVal::Int(4)));
    assert_eq!(r.header.get("LUPREC"), Some(&HVal::Int(6)));
    assert_eq!(r.header.get("AUNITS"), Some(&HVal::Int(2)));
    assert_eq!(r.header.get("AUPREC"), Some(&HVal::Int(3)));
    assert_eq!(r.header.get("INSUNITS"), Some(&HVal::Int(4)));
    assert_eq!(r.header.f64("LTSCALE", 0.0), 2.5);
    assert_eq!(r.header.f64("CELTSCALE", 0.0), 0.5);
    assert_eq!(r.header.f64("TEXTSIZE", 0.0), 3.25);
    assert_eq!(r.header.get("PSLTSCALE"), Some(&HVal::Int(0)));
}

#[test]
fn snapang_round_trips_through_dxf_in_degrees_unconverted() {
    // SNAPANG (group 50 of the VPORT table entry) is kept in degrees directly, unlike ANGBASE
    // which DXF always carries in degrees but CADCraft holds in radians; `snap::grid_frame` does
    // its own `.to_radians()` conversion at the point of use, so the header value must survive a
    // save/reopen completely unconverted.
    let mut d = Drawing::new_metric();
    d.header.set_f64("SNAPANG", 45.0);

    let text = cadcraft_io::write_dxf(&d);
    let r = cadcraft_io::read_dxf(text.as_bytes()).unwrap();

    assert_eq!(r.header.f64("SNAPANG", 0.0), 45.0);
}
