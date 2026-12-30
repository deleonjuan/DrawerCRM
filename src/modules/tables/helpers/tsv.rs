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
            '\t' => row.push(std::mem::take(&mut cell)),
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
}
