//! Shared Excel (.xlsx) table writer for `boq`/`boqpuf`'s `exportXlsx` parameter — the same
//! layer/row breakdown each command already writes as CSV, as a real workbook a spreadsheet can
//! open directly (one sheet, a bold header row, numeric-looking cells written as real numbers
//! so Excel can sum/sort them). Native only (`rust_xlsxwriter` needs a real filesystem to write
//! to); the web build gets the same disclosed CSV-only limitation this crate's other
//! native-only exports already have.

#[cfg(not(target_arch = "wasm32"))]
pub fn write_table(path: &str, headers: &[&str], rows: &[Vec<String>]) -> Result<(), String> {
    use rust_xlsxwriter::{Format, Workbook};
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
    workbook.save(path).map_err(|e| format!("{path}: {e}"))
}

#[cfg(target_arch = "wasm32")]
pub fn write_table(_path: &str, _headers: &[&str], _rows: &[Vec<String>]) -> Result<(), String> {
    Err("exportXlsx is not available on the web; there is no file system".into())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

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

    #[test]
    fn refuses_a_bad_path_as_an_error_not_a_panic() {
        let err = write_table("/does/not/exist/out.xlsx", &["A"], &[]).unwrap_err();
        assert!(!err.is_empty());
    }
}
