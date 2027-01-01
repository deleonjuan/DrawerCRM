//! CSV export: what a view shows (its visible fields, all its rows in its filter and sort order), as
//! a file Excel and Numbers open. Import needs nothing here: the dialog sends rows through paste.
use std::path::PathBuf;

use rusqlite::Connection;

use super::{record_service, table_service, view_service};
use crate::models::display;
use crate::server::constants::MAX_PAGE_SIZE;
use crate::server::{AppError, AppResult};

/// Rows as RFC 4180 CSV: `,` between cells, `\r\n` between rows, quotes when needed. A cell starting
/// with `= + - @` gets a leading `'`, or a spreadsheet would run it as a formula (numbers like -5 don't).
pub fn to_csv(rows: &[Vec<String>]) -> String {
    let cell = |c: &String| {
        let c = if c.starts_with(['=', '+', '-', '@']) && c.parse::<f64>().is_err() { format!("'{c}") } else { c.clone() };
        if c.contains([',', '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c }
    };
    rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n").collect()
}

/// `(file name, csv)` for the view. `today` as in `list_records_in` (relative date filters).
pub fn export_view(c: &Connection, table_id: &str, view_id: &str, today: &str) -> AppResult<(String, String)> {
    let table = table_service::get_table(c, table_id)?;
    let view = view_service::view_of_table(c, table_id, view_id)?;
    let fields: Vec<_> = table.fields.into_iter().filter(|f| f.is_primary || !view.is_hidden(&f.id)).collect();
    let mut rows = vec![fields.iter().map(|f| f.name.clone()).collect::<Vec<_>>()];
    let mut offset = 0;
    loop {
        let page = record_service::list_records_in(c, table_id, view_id, offset, MAX_PAGE_SIZE, None, today)?;
        let n = page.len() as u32;
        rows.extend(page.iter().map(|r| fields.iter().map(|f| r.cells.get(&f.id).and_then(|v| display(f, v)).unwrap_or_default()).collect()));
        if n < MAX_PAGE_SIZE {
            break;
        }
        offset += n;
    }
    let name = format!("{}.csv", table.name.replace(['/', ':', '\\'], "-"));
    Ok((name, to_csv(&rows)))
}

/// Writes it to the user's Downloads folder ("Deals (2).csv" if taken), UTF-8 with a BOM so Excel
/// reads accents; returns the path.
pub fn save_to_downloads(name: &str, csv: &str) -> AppResult<String> {
    let dir = dirs::download_dir().ok_or_else(|| AppError::Invalid("Couldn't find the Downloads folder".into()))?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "csv"));
    let path = (1..)
        .map(|i| if i == 1 { dir.join(name) } else { dir.join(format!("{stem} ({i}).{ext}")) })
        .find(|p: &PathBuf| !p.exists())
        .expect("some name is free");
    std::fs::write(&path, format!("\u{feff}{csv}")).map_err(|e| AppError::Invalid(format!("Couldn't save the file: {e}")))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_guards_cells() {
        let rows = vec![vec!["a".into(), "b,c".into(), "say \"hi\"".into()], vec!["two\nlines".into(), "=SUM(A1)".into(), "".into()]];
        assert_eq!(to_csv(&rows), "a,\"b,c\",\"say \"\"hi\"\"\"\r\n\"two\nlines\",'=SUM(A1),\r\n");
        assert_eq!(to_csv(&[vec!["-5".into(), "-x".into()]]), "-5,'-x\r\n");
    }
}
