//! FIELD / UPDATEFIELD end-to-end: `cmd::field`'s unit tests cover the evaluator itself; these
//! prove the real `Session` commands on TEXT/MTEXT/block attributes, and that a field code
//! round-trips through DXF save/load unchanged (it is plain text — no `io`-crate change was
//! needed for that).

use cadcraft_engine::Session;
use cadcraft_engine::doc::geom::Vec3;
use cadcraft_engine::doc::{Attrib, Common, EntityKind, Handle, Insert, Space};
use serde_json::json;

fn handle(r: &serde_json::Value, key: &str) -> Handle {
    Handle::parse_hex(r[key].as_str().unwrap()).unwrap()
}

#[test]
fn field_command_generates_the_real_syntax() {
    let mut s = Session::new();
    let r = s.execute("field", &json!({ "type": "date", "format": "M/d/yyyy" })).unwrap();
    assert_eq!(r["code"], "%<\\AcVar Date \\f \"M/d/yyyy\">%");
    let r = s.execute("field", &json!({ "type": "filename" })).unwrap();
    assert_eq!(r["code"], "%<\\AcVar Filename \\f \"%fn6\">%");
}

#[test]
fn field_command_rejects_an_unknown_type() {
    let mut s = Session::new();
    assert!(s.execute("field", &json!({ "type": "sheetname" })).is_err());
    assert!(s.execute("field", &json!({})).is_err());
}

#[test]
fn updatefield_evaluates_a_date_field_inside_mtext() {
    let mut s = Session::new();
    let code = s.execute("field", &json!({ "type": "date", "format": "yyyy-MM-dd" })).unwrap()["code"].as_str().unwrap().to_string();
    let r = s.execute("mtext", &json!({ "at": [0, 0], "width": 50, "height": 2.5, "text": format!("Drawn {code}") })).unwrap();
    let h = handle(&r, "handle");
    let r = s.execute("updatefield", &json!({ "now": 1_798_885_845u64, "handles": [h.hex()] })).unwrap();
    assert_eq!(r["updated"], 1);
    assert_eq!(r["fields"], 1);
    let EntityKind::MText(t) = &s.doc().unwrap().entity(h).unwrap().kind else { panic!("not mtext") };
    assert_eq!(t.contents, "Drawn 2027-01-02");
}

#[test]
fn updatefield_evaluates_a_filename_field_inside_a_block_attribute() {
    let mut s = Session::new();
    let attrib: Attrib = serde_json::from_value(json!({
        "tag": "DWGNAME",
        "text": { "insert": [0.0, 0.0, 0.0], "height": 1.0, "value": "%<\\AcVar Filename \\f \"%fn2\">%" },
    }))
    .unwrap();
    let ins = Insert {
        block: "TITLEBLOCK".into(),
        insert: Vec3::new(0.0, 0.0, 0.0),
        scale: Vec3::new(1.0, 1.0, 1.0),
        rotation: 0.0,
        attribs: vec![attrib],
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip: None,
    };
    let h = s.doc_mut().unwrap().add(&Space::Model, Common::default(), EntityKind::Insert(ins)).unwrap();
    let r = s.execute("updatefield", &json!({ "now": 1_798_885_845u64, "handles": [h.hex()] })).unwrap();
    assert_eq!(r["updated"], 1);
    let EntityKind::Insert(ins) = &s.doc().unwrap().entity(h).unwrap().kind else { panic!("not an insert") };
    assert_eq!(ins.attribs[0].text.value, "Drawing1");
}

#[test]
fn updatefield_with_no_handles_sweeps_every_text_mtext_and_attribute_in_the_space() {
    let mut s = Session::new();
    let t1 = handle(&s.execute("text", &json!({ "at": [0, 0], "height": 1.0, "text": "%<\\AcVar Date \\f \"yyyy\">%" })).unwrap(), "handle");
    let t2 = handle(&s.execute("text", &json!({ "at": [10, 0], "height": 1.0, "text": "plain text, no field" })).unwrap(), "handle");
    let r = s.execute("updatefield", &json!({ "now": 1_798_885_845u64 })).unwrap();
    assert_eq!(r["updated"], 1);
    let EntityKind::Text(t) = &s.doc().unwrap().entity(t1).unwrap().kind else { panic!() };
    assert_eq!(t.value, "2027");
    let EntityKind::Text(t) = &s.doc().unwrap().entity(t2).unwrap().kind else { panic!() };
    assert_eq!(t.value, "plain text, no field");
}

#[test]
fn updatefield_rejects_a_bad_handle_and_an_unparsable_now() {
    let mut s = Session::new();
    assert!(s.execute("updatefield", &json!({ "handles": ["not-a-handle"] })).is_err());
    assert!(s.execute("updatefield", &json!({ "now": "yesterday" })).is_err());
}

/// A field code is just characters inside MTEXT contents: it already round-trips through DXF
/// save/load unchanged, proving no separate `io`-crate change was needed for this slice.
#[test]
fn field_code_round_trips_through_dxf_save_and_load() {
    let mut s = Session::new();
    let code = "%<\\AcVar Date \\f \"M/d/yyyy\">%";
    s.execute("mtext", &json!({ "at": [0, 0], "width": 50, "height": 2.5, "text": format!("Drawn {code}") })).unwrap();
    let dxf = cadcraft_io::write_dxf(s.doc().unwrap());
    let back = cadcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let mtexts: Vec<_> = back.model.iter().filter_map(|e| if let EntityKind::MText(t) = &e.kind { Some(t.contents.clone()) } else { None }).collect();
    assert!(mtexts.iter().any(|c| c.contains(code)), "{mtexts:?}");
}
