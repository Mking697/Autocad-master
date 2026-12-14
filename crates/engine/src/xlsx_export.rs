//! Shared Excel (.xlsx) table writer for `boq`/`boqpuf`'s `exportXlsx` parameter — the same
//! layer/row breakdown each command already writes as CSV, as a real workbook a spreadsheet can
//! open directly (one sheet, a bold header row, numeric-looking cells written as real numbers
//! so Excel can sum/sort them). [`write_table`] (native only — writes straight to a path) and
//! [`table_bytes`] (every target, including wasm32 — builds the same workbook fully in memory and
//! returns its bytes, for a caller to hand to a browser download instead of a file write) share
//! one `build_workbook` so the two outputs never drift apart.

use rust_xlsxwriter::{Format, Workbook};

fn build_workbook(headers: &[&str], rows: &[Vec<String>]) -> Result<Workbook, String> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    let bold = Format::new().set_bold();
    for (col, h) in headers.iter().enumerate() {
        worksheet.write_string_with_format(0, col as u16, *h, &bold).map_err(|e| e.to_string())?;
    }
    for (r, row) in rows.iter().enumerate() {
        let row_num = (r + 1) as u32;
        for (c, cell) in row.iter().enumerate() {
            let col_num = c as u16;
            if cell.is_empty() {
                continue;
            }
            match cell.parse::<f64>() {
                Ok(n) if n.is_finite() => worksheet.write_number(row_num, col_num, n),
                _ => worksheet.write_string(row_num, col_num, cell.as_str()),
            }
            .map_err(|e| e.to_string())?;
        }
    }
    let _ = worksheet.autofit();
    Ok(workbook)
}

/// Write `headers`/`rows` straight to `path` as a real .xlsx workbook. Native only: writes a
/// file, which the web build has no filesystem for — use [`table_bytes`] there instead and hand
/// the bytes to the host's browser-download delivery.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_table(path: &str, headers: &[&str], rows: &[Vec<String>]) -> Result<(), String> {
    let mut workbook = build_workbook(headers, rows)?;
    workbook.save(path).map_err(|e| format!("{path}: {e}"))
}

/// Build the same workbook entirely in memory and return its bytes (a real zip-backed .xlsx,
/// `PK\x03\x04`-prefixed) — works on every target, including wasm32, since it never touches a
/// filesystem.
pub fn table_bytes(headers: &[&str], rows: &[Vec<String>]) -> Result<Vec<u8>, String> {
    let mut workbook = build_workbook(headers, rows)?;
    workbook.save_to_buffer().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn writes_a_real_zip_backed_xlsx_file() {
        let dir = std::env::temp_dir().join(format!("cadcraft-xlsx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.xlsx");
        write_table(path.to_str().unwrap(), &["A", "B"], &[vec!["1".into(), "two".into()], vec!["3.5".into(), String::new()]]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        // An xlsx file is a ZIP archive: "PK\x03\x04" is the local file header signature.
        assert_eq!(&bytes[0..4], b"PK\x03\x04");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn refuses_a_bad_path_as_an_error_not_a_panic() {
        let err = write_table("/does/not/exist/out.xlsx", &["A"], &[]).unwrap_err();
        assert!(!err.is_empty());
    }

    #[test]
    fn table_bytes_produces_a_real_zip_backed_workbook_with_no_filesystem() {
        let bytes = table_bytes(&["A", "B"], &[vec!["1".into(), "two".into()], vec!["3.5".into(), String::new()]]).unwrap();
        assert_eq!(&bytes[0..4], b"PK\x03\x04");
    }
}
