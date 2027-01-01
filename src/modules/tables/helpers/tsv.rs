//! Tab-separated text, the way spreadsheets copy and paste it: rows by newline, cells by tab, and a
//! cell holding a tab, newline or quote is wrapped in quotes with inner quotes doubled.

/// Rows of cells as TSV (no trailing newline).
pub fn to_tsv(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|r| r.iter().map(|c| quote(c)).collect::<Vec<_>>().join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn quote(cell: &str) -> String {
    if cell.contains(['\t', '\n', '\r', '"']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

/// TSV back into rows of cells. Handles quoted cells (with tabs, newlines and `""`), `\r\n`, and the
/// trailing newline spreadsheets add. Empty text is no rows.
pub fn parse_tsv(text: &str) -> Vec<Vec<String>> {
    parse_delimited(text, '\t')
}

/// A CSV (or `;`- or tab-separated) file: the delimiter is whichever of the three the first line has
/// most of, outside quotes; a leading BOM (Excel's UTF-8 mark) is dropped.
pub fn parse_file(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut in_quotes = false;
    let first: String = text.chars().take_while(|&c| { in_quotes ^= c == '"'; in_quotes || c != '\n' }).collect();
    let delim = [',', ';', '\t'].into_iter().max_by_key(|d| first.matches(*d).count()).unwrap_or(',');
    parse_delimited(text, delim)
}

/// Rows of cells split on `delim`, with the quoting rules above.
pub fn parse_delimited(text: &str, delim: char) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut row, mut cell) = (Vec::new(), String::new());
    let mut chars = text.chars().peekable();
    let mut in_quotes = false;
    let mut started = false; // anything seen on this row
    while let Some(c) = chars.next() {
        started = true;
        if in_quotes {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    cell.push('"');
                }
                '"' => in_quotes = false,
                c => cell.push(c),
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() => in_quotes = true,
            c if c == delim => row.push(std::mem::take(&mut cell)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
                started = false;
            }
            c => cell.push(c),
        }
    }
    if started {
        row.push(cell);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
    }

    #[test]
    fn plain_blocks() {
        assert_eq!(parse_tsv("a\tb\nc\td"), g(&[&["a", "b"], &["c", "d"]]));
        assert_eq!(parse_tsv("a\tb\r\nc\td\r\n"), g(&[&["a", "b"], &["c", "d"]])); // Excel
        assert_eq!(parse_tsv("a\n"), g(&[&["a"]]));
        assert_eq!(parse_tsv("a\t\tc"), g(&[&["a", "", "c"]]));
        assert_eq!(parse_tsv(""), Vec::<Vec<String>>::new());
        assert_eq!(parse_tsv("\n"), g(&[&[""]]));
    }

    #[test]
    fn quoted_cells_round_trip() {
        let rows = g(&[&["plain", "has\ttab", "two\nlines"], &["say \"hi\"", "", "x"]]);
        let text = to_tsv(&rows);
        assert!(text.contains("\"has\ttab\"") && text.contains("\"say \"\"hi\"\"\""));
        assert_eq!(parse_tsv(&text), rows);
    }

    #[test]
    fn a_quote_inside_a_cell_is_just_a_quote() {
        assert_eq!(parse_tsv("5\" pipe\tx"), g(&[&["5\" pipe", "x"]]));
    }

    #[test]
    fn csv_files() {
        // Excel: BOM, commas, CRLF, a quoted comma and newline.
        assert_eq!(parse_file("\u{feff}Name,Note\r\nAcme,\"a, b\"\r\nBeta,\"two\nlines\"\r\n"), g(&[&["Name", "Note"], &["Acme", "a, b"], &["Beta", "two\nlines"]]));
        // European Excel uses ';' (a comma inside a quoted header doesn't fool the detection).
        assert_eq!(parse_file("\"Price, EUR\";Qty;Note\n1,5;2;x"), g(&[&["Price, EUR", "Qty", "Note"], &["1,5", "2", "x"]]));
        assert_eq!(parse_file("a\tb\n1\t2"), g(&[&["a", "b"], &["1", "2"]]));
    }
}
