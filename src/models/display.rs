use super::{CellValue, FieldDto};

/// What a cell shows as text, the same on the client (copy) and the server (type changes, paste);
/// None for an empty cell. Dates are as stored (ISO), a checked box is "checked", a select shows its
/// choice names, a link its titles, a lookup its items, all joined with ", ".
pub fn display(f: &FieldDto, v: &CellValue) -> Option<String> {
    let s = match v {
        CellValue::Text(s) | CellValue::Date(s) => s.clone(),
        CellValue::Number(n) => n.to_string(),
        CellValue::Bool(true) => "checked".to_string(),
        CellValue::Bool(false) => String::new(),
        CellValue::Select(ids) => {
            let names: Vec<&str> = ids.iter().filter_map(|i| f.choices().iter().find(|c| c.id == *i)).map(|c| c.name.as_str()).collect();
            names.join(", ")
        }
        CellValue::Links(l) => l.iter().map(|l| l.title.as_str()).collect::<Vec<_>>().join(", "),
        CellValue::Array(items) => items.iter().filter_map(|i| display(f, i)).collect::<Vec<_>>().join(", "),
        CellValue::Null => String::new(),
    };
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Choice, FieldOptions, FieldType, LinkRef};

    fn field(options: Option<FieldOptions>) -> FieldDto {
        FieldDto { id: "f".into(), table_id: "t".into(), name: "F".into(), field_type: FieldType::MultipleSelect, options, is_primary: false, order: 1.0, has_error: false }
    }

    #[test]
    fn shows_every_kind_as_text() {
        let ch = |id: &str, n: &str| Choice { id: id.into(), name: n.into(), color: "blue".into() };
        let f = field(Some(FieldOptions::Select { choices: vec![ch("a", "Red"), ch("b", "Blue")] }));
        assert_eq!(display(&f, &CellValue::Select(vec!["a".into(), "b".into()])).as_deref(), Some("Red, Blue"));
        assert_eq!(display(&f, &CellValue::Bool(true)).as_deref(), Some("checked"));
        assert_eq!(display(&f, &CellValue::Bool(false)), None);
        assert_eq!(display(&f, &CellValue::Number(5.0)).as_deref(), Some("5"));
        assert_eq!(display(&f, &CellValue::Links(vec![LinkRef { id: "1".into(), title: "Acme".into() }])).as_deref(), Some("Acme"));
        assert_eq!(display(&f, &CellValue::Array(vec![CellValue::Text("x".into()), CellValue::Number(2.0)])).as_deref(), Some("x, 2"));
        assert_eq!(display(&f, &CellValue::Null), None);
    }
}
