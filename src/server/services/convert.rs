//! Moving values between field types when a field's type changes. Everything goes through text
//! ("what the cell shows"), then the new type reads that text; `record_service::normalize` has the last word.
use crate::models::{CellValue, FieldDto, FieldType};
use crate::server::validate;

/// What a cell shows, as text; None for an empty cell.
pub fn display(f: &FieldDto, v: &CellValue) -> Option<String> {
    let s = match v {
        CellValue::Text(s) | CellValue::Date(s) => s.clone(),
        CellValue::Number(n) => n.to_string(),
        CellValue::Bool(b) => b.to_string(),
        CellValue::Select(ids) => {
            let names: Vec<&str> = ids.iter().filter_map(|i| f.choices().iter().find(|c| c.id == *i)).map(|c| c.name.as_str()).collect();
            names.join(", ")
        }
        _ => String::new(),
    };
    (!s.is_empty()).then_some(s)
}

pub fn convert(from: &FieldDto, to: &FieldDto, v: CellValue) -> CellValue {
    // Same type: the value stays; `normalize` re-checks it against the new options.
    if from.field_type == to.field_type {
        return v;
    }
    let Some(text) = display(from, &v) else { return CellValue::Null };
    use FieldType::*;
    match to.field_type {
        t if t.is_text() => CellValue::Text(text),
        Number | Currency | Rating => number(&text).map_or(CellValue::Null, CellValue::Number),
        Checkbox => CellValue::Bool(truthy(&text)),
        Date => date(&text).map_or(CellValue::Null, CellValue::Date),
        SingleSelect | MultipleSelect => {
            let ids: Vec<String> = text
                .split(',')
                .filter_map(|n| to.choices().iter().find(|c| c.name.eq_ignore_ascii_case(n.trim())).map(|c| c.id.clone()))
                .collect();
            CellValue::Select(ids)
        }
        _ => CellValue::Null,
    }
}

/// "$1,200.50", "15 %", "true" -> number.
fn number(text: &str) -> Option<f64> {
    let t = text.trim();
    match t.to_ascii_lowercase().as_str() {
        "true" => return Some(1.0),
        "false" => return Some(0.0),
        _ => {}
    }
    let cleaned: String = t.chars().filter(|c| !matches!(c, '$' | '€' | '£' | ',' | '%' | ' ')).collect();
    cleaned.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn truthy(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    matches!(t.as_str(), "true" | "yes" | "y" | "checked" | "✓" | "x") || number(&t).is_some_and(|n| n != 0.0)
}

/// ISO dates, also with `/` between the parts. ponytail: no day-first or month-first formats (they're ambiguous).
fn date(text: &str) -> Option<String> {
    validate::iso_date(text).or_else(|_| validate::iso_date(&text.replace('/', "-"))).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_to_number_and_date() {
        assert_eq!(number("$1,200.50"), Some(1200.5));
        assert_eq!(number("15 %"), Some(15.0));
        assert_eq!(number("abc"), None);
        assert_eq!(number("TRUE"), Some(1.0));
        assert_eq!(date("2024/03/01").as_deref(), Some("2024-03-01"));
        assert_eq!(date("03/01/2024"), None);
        assert!(truthy("Yes") && truthy("2") && !truthy("no") && !truthy("0"));
    }
}
