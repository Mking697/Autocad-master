//! A table cell formula round-trips through DXF as a real AutoCAD FIELD-object field code
//! (`%<\AcExpr (…) \f "…">%`, `cadcraft_io::dxf_field`), not CADCraft-only internal state: see
//! that module's doc comment for exactly what field-code subset is supported.

use cadcraft_doc::{CellFormat, CellStyle, Drawing, EntityKind, Space, Table, TableCell, TableStyle};
use cadcraft_geom::Vec3;

fn cell(text: &str) -> TableCell {
    TableCell { text: text.into(), ..Default::default() }
}

/// A one-row, two-column table whose B1 cell holds `=Sum(A1:A1)*2`, evaluating to "8.00".
fn sample() -> (Drawing, Table) {
    let mut d = Drawing::new_imperial();
    let mut st = TableStyle { name: "Calc".into(), ..TableStyle::default() };
    let mut data = st.cell_style(CellStyle::DATA);
    data.format = CellFormat::Decimal;
    data.precision = 2;
    st.set_cell_style(data);
    d.table_styles.push(st);
    let mut cells = vec![vec![cell("4"), cell("8.00")]];
    cells[0][1].formula = Some("=Sum(A1:A1)*2".into());
    let t = Table {
        insert: Vec3::new(0.0, 0.0, 0.0),
        col_widths: vec![2.0, 2.0],
        row_heights: vec![0.3],
        cells,
        style: "Calc".into(),
        text_height: 0.18,
        ..Table::default()
    };
    d.add(&Space::Model, Default::default(), EntityKind::Table(t.clone())).unwrap();
    (d, t)
}

fn first_table(d: &Drawing) -> Table {
    d.model.iter().find_map(|e| if let EntityKind::Table(t) = &e.kind { Some(t.clone()) } else { None }).unwrap()
}

#[test]
fn formula_cell_is_written_as_the_real_field_code() {
    let (d, _) = sample();
    let text = String::from_utf8(cadcraft_io::write(&d, "t.dxf").unwrap()).unwrap();
    // The exact, publicly documented AutoCAD field-code syntax, not a CADCraft-only string: a
    // real field-aware reader (AutoCAD, BricsCAD, …) can refresh this cell.
    assert!(text.contains("%<\\AcExpr (Sum(A1:A1)*2) \\f \"%lu2%pr2\">%"), "{text}");
}

#[test]
fn formula_and_value_round_trip_through_dxf() {
    let (d, t) = sample();
    let bytes = cadcraft_io::write(&d, "t.dxf").unwrap();
    let back = cadcraft_io::read(&bytes, "t.dxf").unwrap();
    let bt = first_table(&back);
    assert_eq!(bt, t);
    assert_eq!(bt.cells[0][1].formula.as_deref(), Some("=Sum(A1:A1)*2"));
    assert_eq!(bt.cells[0][1].text, "8.00");
}

/// A field code this reader has never produced itself: different whitespace, lowercase function
/// name, no `\f` format suffix (all valid per the real syntax) — substituted by hand into an
/// otherwise CADCraft-written file, to prove the reader understands AutoCAD's real syntax and
/// not merely its own round trip.
#[test]
fn hand_authored_autocad_style_field_code_is_understood() {
    let (d, _) = sample();
    let text = String::from_utf8(cadcraft_io::write(&d, "t.dxf").unwrap()).unwrap();
    let ours = "%<\\AcExpr (Sum(A1:A1)*2) \\f \"%lu2%pr2\">%";
    assert!(text.contains(ours));
    let hand_authored = "%<\\AcExpr(average(A1:A1,A1))>%";
    // Also drop CADCraft's own xdata (`TABLEX`), so the field code in the cell's own text is the
    // only source for the formula — a stand-in for a file CADCraft didn't write.
    let patched = text.replace(ours, hand_authored).replace("TABLEX", "NOT_OURS");
    let back = cadcraft_io::read(patched.as_bytes(), "t.dxf").unwrap();
    let bt = first_table(&back);
    assert_eq!(bt.cells[0][1].formula.as_deref(), Some("=average(A1:A1,A1)"));
}

/// Malformed, truncated, oversized or field-nesting-another-field text in the cell never panics
/// the reader; it is treated as plain text (no formula recovered). CADCraft's own xdata is
/// dropped too, so the (corrupted) field code is the only source, as in a foreign file.
#[test]
fn hostile_field_code_text_never_panics() {
    let (d, _) = sample();
    let text = String::from_utf8(cadcraft_io::write(&d, "t.dxf").unwrap()).unwrap();
    let ours = "%<\\AcExpr (Sum(A1:A1)*2) \\f \"%lu2%pr2\">%";
    assert!(text.contains(ours));
    let text = text.replace("TABLEX", "NOT_OURS");
    let hostiles = [
        "%<\\AcExpr (Sum(A1:A1",
        "%<\\AcExpr (((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((",
        "%<\\AcObjProp Object(%<\\_ObjId 12345>%).Area \\f \"%lu2\">%",
        "%<\\AcExpr (Table(%<\\_ObjId 12345>%).B1)>%",
        &format!("%<\\AcExpr ({})>%", "1+".repeat(5000)),
        "",
    ];
    for h in hostiles {
        let patched = text.replace(ours, h);
        let back = cadcraft_io::read(patched.as_bytes(), "t.dxf");
        // The file as a whole must still open without panicking, regardless of the result.
        if let Ok(back) = back {
            let bt = first_table(&back);
            assert_eq!(bt.cells[0][1].formula, None, "{h}");
        }
    }
}
