//! A foreign program's table records and OBJECTS-section entries keep their original handles
//! through CADCraft's first save: table records (LAYER, STYLE, APPID, DIMSTYLE, BLOCK_RECORD)
//! and the named object dictionary's own structure (a sub-dictionary and a GROUP) are looked up
//! by role (kind, name) against what the file had, instead of always being renumbered from a
//! fresh counter (issue #1861, gaps FF7). Entity handles (already kept since #495) are not
//! touched by this and are re-checked here as a regression guard. A source file where two
//! different records claim the same original handle (hostile input) never makes the write
//! duplicate a handle: the second claimant falls back to a fresh one.

use cadcraft_io::{read_dxf, write_dxf};

/// (code, value) pairs of an ASCII DXF.
fn pairs(dxf: &str) -> Vec<(i32, String)> {
    let lines: Vec<&str> = dxf.lines().collect();
    lines.chunks(2).filter_map(|c| Some((c.first()?.trim().parse().ok()?, c.get(1)?.trim().to_string()))).collect()
}

/// Records of a written or hand-authored DXF: (kind, groups after its `0` group).
fn records(dxf: &str) -> Vec<(String, Vec<(i32, String)>)> {
    let mut out: Vec<(String, Vec<(i32, String)>)> = Vec::new();
    for (code, v) in pairs(dxf) {
        if code == 0 {
            out.push((v, Vec::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push((code, v));
        }
    }
    out
}

/// The handle (group 5 or 105) of a record of type `kind` named `name` (group 2 or 3).
fn handle_of(recs: &[(String, Vec<(i32, String)>)], kind: &str, name: &str) -> Option<String> {
    recs.iter()
        .find(|(k, body)| k == kind && body.iter().any(|(c, v)| matches!(c, 2 | 3) && v == name))
        .and_then(|(_, body)| body.iter().find(|(c, _)| matches!(c, 5 | 105)).map(|(_, v)| v.clone()))
}

/// Every handle (group 5 or 105) anywhere in the file.
fn all_handles(dxf: &str) -> Vec<String> {
    pairs(dxf).into_iter().filter(|(c, _)| matches!(c, 5 | 105)).map(|(_, v)| v).collect()
}

/// Records with `$HANDSEED` (the "next free handle" hint, not a record's own handle) removed,
/// so comparing two saves for drift isn't tripped up by it changing on its own.
fn strip_handseed(recs: &[(String, Vec<(i32, String)>)]) -> Vec<(String, Vec<(i32, String)>)> {
    recs.iter()
        .map(|(k, body)| {
            let mut out = Vec::new();
            let mut skip_next = false;
            for (c, v) in body {
                if skip_next {
                    skip_next = false;
                    continue;
                }
                if *c == 9 && v == "$HANDSEED" {
                    skip_next = true;
                    continue;
                }
                out.push((*c, v.clone()));
            }
            (k.clone(), out)
        })
        .collect()
}

/// Panics with the first differing record (or a length mismatch) when `a` and `b` disagree.
fn assert_same_records(a: &[(String, Vec<(i32, String)>)], b: &[(String, Vec<(i32, String)>)]) {
    let (a, b) = (strip_handseed(a), strip_handseed(b));
    if a == b {
        return;
    }
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        assert_eq!(x, y, "record {i} differs");
    }
    panic!("length differs: {} vs {}", a.len(), b.len());
}

/// A minimal file in the shape another program writes: table records and a dictionary/group
/// structure under sparse, non-sequential handles, with no `CADCRAFT_HANDSEED` xrecord (so
/// CADCraft treats it as foreign, not its own).
fn tags(layer_name: &str, layer_handle: &str, second_layer: Option<(&str, &str)>) -> String {
    let mut t = vec![
        (0, "SECTION".into()),
        (2, "TABLES".into()),
        (0, "TABLE".into()),
        (2, "LAYER".into()),
        (0, "LAYER".into()),
        (5, layer_handle.into()),
        (2, layer_name.into()),
        (70, "0".into()),
        (62, "5".into()),
        (6, "Continuous".into()),
    ];
    if let Some((name, handle)) = second_layer {
        t.extend([(0, "LAYER".into()), (5, handle.into()), (2, name.into()), (70, "0".into()), (62, "5".into()), (6, "Continuous".into())]);
    }
    t.extend([
        (0, "ENDTAB".into()),
        (0, "TABLE".into()),
        (2, "STYLE".into()),
        (0, "STYLE".into()),
        (5, "51".into()),
        (2, "Standard".into()),
        (70, "0".into()),
        (40, "0".into()),
        (41, "1".into()),
        (50, "0".into()),
        (71, "0".into()),
        (42, "0.2".into()),
        (3, "txt".into()),
        (4, "".into()),
        (0, "ENDTAB".into()),
        (0, "TABLE".into()),
        (2, "APPID".into()),
        (0, "APPID".into()),
        (5, "71".into()),
        (2, "ACAD".into()),
        (70, "0".into()),
        (0, "ENDTAB".into()),
        (0, "TABLE".into()),
        (2, "DIMSTYLE".into()),
        (0, "DIMSTYLE".into()),
        (105, "81".into()),
        (2, "Standard".into()),
        (70, "0".into()),
        (0, "ENDTAB".into()),
        (0, "TABLE".into()),
        (2, "BLOCK_RECORD".into()),
        (0, "BLOCK_RECORD".into()),
        (5, "9A1".into()),
        (2, "DOOR".into()),
        (0, "ENDTAB".into()),
        (0, "ENDSEC".into()),
        (0, "SECTION".into()),
        (2, "BLOCKS".into()),
        (0, "BLOCK".into()),
        (5, "9A2".into()),
        (330, "9A1".into()),
        (8, "0".into()),
        (2, "DOOR".into()),
        (70, "0".into()),
        (10, "0".into()),
        (20, "0".into()),
        (30, "0".into()),
        (3, "DOOR".into()),
        (1, "".into()),
        (0, "ENDBLK".into()),
        (5, "9A3".into()),
        (8, "0".into()),
        (0, "ENDSEC".into()),
        (0, "SECTION".into()),
        (2, "ENTITIES".into()),
        (0, "LINE".into()),
        (5, "100".into()),
        (8, "0".into()),
        (10, "0".into()),
        (20, "0".into()),
        (30, "0".into()),
        (11, "1".into()),
        (21, "1".into()),
        (31, "0".into()),
        (0, "ENDSEC".into()),
        (0, "SECTION".into()),
        (2, "OBJECTS".into()),
        (0, "DICTIONARY".into()),
        (5, "B0".into()),
        (3, "ACAD_GROUP".into()),
        (350, "B1".into()),
        (0, "DICTIONARY".into()),
        (5, "B1".into()),
        (3, "Doors".into()),
        (350, "B10".into()),
        (0, "GROUP".into()),
        (5, "B10".into()),
        (330, "B1".into()),
        (300, "the doors".into()),
        (70, "0".into()),
        (71, "1".into()),
        (340, "100".into()),
        (0, "ENDSEC".into()),
        (0, "EOF".into()),
    ]);
    t.into_iter().map(|(c, v): (i32, String)| format!("{c}\n{v}\n")).collect()
}

#[test]
fn table_records_and_dictionary_group_handles_survive_the_first_save() {
    let dxf = tags("Walls", "4A2", None);
    let d = read_dxf(dxf.as_bytes()).expect("read");
    assert!(d.layer("Walls").is_some());
    assert!(d.block("DOOR").is_some());
    assert_eq!(d.groups.first().map(|g| g.name.as_str()), Some("Doors"));
    // Nothing was renumbered yet; the entity handle is kept as always (#495 regression guard).
    assert!(d.entity(cadcraft_doc::Handle::parse_hex("100").unwrap()).is_some());

    let out = write_dxf(&d);
    let recs = records(&out);
    assert_eq!(handle_of(&recs, "LAYER", "Walls").as_deref(), Some("4A2"), "layer handle not kept");
    assert_eq!(handle_of(&recs, "STYLE", "Standard").as_deref(), Some("51"), "style handle not kept");
    assert_eq!(handle_of(&recs, "APPID", "ACAD").as_deref(), Some("71"), "appid handle not kept");
    assert_eq!(handle_of(&recs, "DIMSTYLE", "Standard").as_deref(), Some("81"), "dimstyle handle not kept");
    assert_eq!(handle_of(&recs, "BLOCK_RECORD", "DOOR").as_deref(), Some("9A1"), "block_record handle not kept");

    // The root named object dictionary and its ACAD_GROUP entry keep their own handles too, so
    // the chain root -> ACAD_GROUP dict -> "Doors" group -> GROUP object is intact by handle.
    let root = recs.iter().find(|(k, _)| k == "DICTIONARY").expect("root dictionary");
    let root_handle = root.1.iter().find(|(c, _)| *c == 5).map(|(_, v)| v.clone());
    assert_eq!(root_handle.as_deref(), Some("B0"), "root NOD handle not kept");
    let group_dict_handle =
        root.1.windows(2).find(|w| w[0] == (3, "ACAD_GROUP".to_string())).and_then(|w| if w[1].0 == 350 { Some(w[1].1.clone()) } else { None });
    assert_eq!(group_dict_handle.as_deref(), Some("B1"), "ACAD_GROUP dictionary handle not kept");
    let group_dict = recs.iter().find(|(k, b)| k == "DICTIONARY" && b.iter().any(|(c, v)| *c == 5 && v == "B1")).expect("ACAD_GROUP dictionary");
    let doors_handle =
        group_dict.1.windows(2).find(|w| w[0] == (3, "Doors".to_string())).and_then(|w| if w[1].0 == 350 { Some(w[1].1.clone()) } else { None });
    assert_eq!(doors_handle.as_deref(), Some("B10"), "Doors group entry handle not kept");
    assert!(recs.iter().any(|(k, b)| k == "GROUP" && b.iter().any(|(c, v)| *c == 5 && v == "B10")), "GROUP object handle not kept");

    // The file keeps the original handles through this first save, and once it is CADCraft's
    // own file (round two on) every handle is stable from then on, matching every other
    // round-trip in this codebase (round one can still gain brand-new CADCraft-only records —
    // e.g. the layout and scale-list objects a sparse foreign file never had — so it is round
    // two vs. round three that proves stability, not round one vs. round two).
    let twice = write_dxf(&read_dxf(out.as_bytes()).expect("reopen"));
    let thrice = write_dxf(&read_dxf(twice.as_bytes()).expect("reopen"));
    assert_same_records(&records(&twice), &records(&thrice));
    for dxf in [&out, &twice, &thrice] {
        let handles = all_handles(dxf);
        let mut sorted = handles.clone();
        sorted.sort();
        let dupes: Vec<&String> = sorted.windows(2).filter(|w| w[0] == w[1]).map(|w| &w[0]).collect();
        if !dupes.is_empty() {
            eprintln!("duplicate handle(s): {dupes:?}");
            for d in &dupes {
                for (k, b) in records(dxf) {
                    if b.iter().any(|(c, v)| matches!(c, 5 | 105) && v == *d) {
                        eprintln!("  {k}: {b:?}");
                    }
                }
                if let Some(seed_line) = pairs(dxf).windows(2).find(|w| w[0] == (9, "$HANDSEED".to_string())) {
                    eprintln!("  $HANDSEED = {:?}", seed_line[1]);
                }
            }
        }
        let unique: std::collections::HashSet<&String> = handles.iter().collect();
        assert_eq!(unique.len(), handles.len(), "a duplicate handle");
    }
}

#[test]
fn entity_handles_are_still_kept_across_several_own_saves() {
    // Regression guard for #495: entity handles must still be stable on CADCraft's own
    // re-saves, independent of the new table/object preservation added for foreign files.
    let dxf = tags("Walls", "4A2", None);
    let d = read_dxf(dxf.as_bytes()).expect("read");
    let once = write_dxf(&d);
    let twice = write_dxf(&read_dxf(once.as_bytes()).expect("reopen"));
    assert!(all_handles(&once).contains(&"100".to_string()));
    assert!(all_handles(&twice).contains(&"100".to_string()));
}

#[test]
fn colliding_original_handles_never_write_a_duplicate() {
    // A hostile source file: two different LAYER records both claim handle 4A2. Both cannot
    // keep it; the second must fall back to a fresh handle rather than the write duplicating
    // one handle on two records.
    let dxf = tags("Walls", "4A2", Some(("Ceiling", "4A2")));
    let d = read_dxf(dxf.as_bytes()).expect("read (never panics on a hostile file)");
    assert!(d.layer("Walls").is_some());
    assert!(d.layer("Ceiling").is_some());

    let out = write_dxf(&d);
    let recs = records(&out);
    let walls = handle_of(&recs, "LAYER", "Walls").expect("Walls handle");
    let ceiling = handle_of(&recs, "LAYER", "Ceiling").expect("Ceiling handle");
    assert_ne!(walls, ceiling, "both layers ended up with the same handle");
    // Exactly one of the two keeps the original handle; the other was never silently duplicated.
    assert!(walls == "4A2" || ceiling == "4A2");

    let handles = all_handles(&out);
    let unique: std::collections::HashSet<&String> = handles.iter().collect();
    assert_eq!(unique.len(), handles.len(), "the written file has a duplicate handle: {handles:?}");

    // Stable from the second save on (see the comment in the other test for why round one is
    // allowed to differ from round two but round two must match round three).
    let twice = write_dxf(&read_dxf(out.as_bytes()).expect("reopen"));
    let thrice = write_dxf(&read_dxf(twice.as_bytes()).expect("reopen"));
    assert_same_records(&records(&twice), &records(&thrice));
}
