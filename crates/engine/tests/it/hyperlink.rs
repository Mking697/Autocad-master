//! Insert ▸ Hyperlink...: set, clear and report a `PE_URL` hyperlink on selected entities,
//! matching AutoCAD's HYPERLINK command.

use cadcraft_engine::Session;
use serde_json::json;

fn line_handle(s: &Session) -> String {
    s.doc().unwrap().model.iter().next().unwrap().handle.hex()
}

#[test]
fn set_report_and_clear_round_trip_through_properties() {
    let mut s = Session::new();
    s.script("line 0,0 10,0\n").unwrap();
    let h = line_handle(&s);

    // Nothing set yet: reporting gives a null url.
    let r = s.execute("hyperlink", &json!({ "handles": [h] })).unwrap();
    assert_eq!(r["links"][0]["url"], json!(null));

    // Set it: it round-trips through properties.get.
    let r = s.execute("hyperlink", &json!({ "handles": [h], "url": "https://example.com/door-7" })).unwrap();
    assert_eq!(r["changed"], json!(1));
    let props = s.execute("properties", &json!({ "handles": [h] })).unwrap();
    assert_eq!(props["objects"][0]["hyperlink"], json!("https://example.com/door-7"));
    let r = s.execute("hyperlink", &json!({ "handles": [h] })).unwrap();
    assert_eq!(r["links"][0]["url"], json!("https://example.com/door-7"));

    // Clear it: gone again, and other xdata on the entity would be untouched (none here).
    s.execute("hyperlink", &json!({ "handles": [h], "clear": true })).unwrap();
    let props = s.execute("properties", &json!({ "handles": [h] })).unwrap();
    assert_eq!(props["objects"][0]["hyperlink"], json!(null));
}

#[test]
fn dangerous_schemes_and_oversized_urls_are_refused() {
    let mut s = Session::new();
    s.script("line 0,0 10,0\n").unwrap();
    let h = line_handle(&s);
    for bad in ["javascript:alert(1)", "vbscript:bad", "data:text/html,x"] {
        assert!(s.execute("hyperlink", &json!({ "handles": [h], "url": bad })).is_err(), "{bad}");
    }
    let huge = "https://example.com/".to_string() + &"a".repeat(3000);
    assert!(s.execute("hyperlink", &json!({ "handles": [h], "url": huge })).is_err());
    // The line never got a link from any of the refused attempts.
    let props = s.execute("properties", &json!({ "handles": [h] })).unwrap();
    assert_eq!(props["objects"][0]["hyperlink"], json!(null));
}

#[test]
fn empty_selection_is_an_error() {
    let mut s = Session::new();
    assert!(s.execute("hyperlink", &json!({ "handles": [], "url": "https://example.com" })).is_err());
}
