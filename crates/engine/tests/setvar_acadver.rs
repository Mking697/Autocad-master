//! SETVAR ACADVER (#U10): validated and canonicalized through `Version::for_acadver`, the same
//! fold SAVEAS's own `drawing_version` already uses to pick a save format from the header's
//! `$ACADVER` when no explicit version is asked for — so setting it through SETVAR genuinely
//! changes the version SAVEAS reports and would write at, not just a stored string nothing reads.

use cadcraft_doc::Drawing;
use cadcraft_engine::Session;
use cadcraft_engine::cmd::file::{IoHooks, set_io};
use serde_json::json;

fn install() {
    set_io(IoHooks { read: |_, _| Ok(Drawing::new_metric()), write: |_, _| Ok(b"plain".to_vec()), plot: None });
}

#[test]
fn setvar_acadver_changes_the_version_saveas_reports() {
    install();
    let dir = std::env::temp_dir().join(format!("cadcraft-setvar-acadver-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| dir.join(name).to_string_lossy().to_string();

    let mut s = Session::new();
    s.cmdline("circle 0,0 5").unwrap();
    assert_eq!(s.doc().unwrap().header.str("ACADVER", ""), "AC1032", "a new drawing is 2018");

    // Lower-case folds to the exact known code's own case (AC1021 = 2007), as CELTYPE etc. do.
    s.execute("setvar", &json!({"name": "ACADVER", "value": "ac1021"})).unwrap();
    assert_eq!(s.doc().unwrap().header.str("ACADVER", ""), "AC1021");
    let r = s.execute("saveas", &json!({"path": path("a.dxf")})).unwrap();
    assert_eq!(r["version"], json!("2007"), "a plain SAVEAS with no explicit version reads the header's own ACADVER");

    // Garbage is refused without touching the stored header value.
    assert!(s.execute("setvar", &json!({"name": "ACADVER", "value": "not-a-version"})).is_err());
    assert_eq!(s.doc().unwrap().header.str("ACADVER", ""), "AC1021");
    assert!(s.execute("setvar", &json!({"name": "ACADVER", "value": 123})).is_err());

    // A code newer than anything CADCraft writes folds to the newest format it does (2018), the
    // same fold `Version::for_acadver` already applies when reading or saving such a file.
    s.execute("setvar", &json!({"name": "ACADVER", "value": "AC9999"})).unwrap();
    assert_eq!(s.doc().unwrap().header.str("ACADVER", ""), "AC1032");
    let r = s.execute("saveas", &json!({"path": path("b.dxf")})).unwrap();
    assert_eq!(r["version"], json!("2018"));
}
