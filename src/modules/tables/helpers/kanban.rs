//! Sorting a board's records into its columns.
use crate::models::{CellValue, FieldDto, RecordDto};

/// One column of the board: a choice of the stack field, or the records with none.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// None for the "No value" column.
    pub choice_id: Option<String>,
    pub name: String,
    pub color: String,
    pub records: Vec<RecordDto>,
}

/// A column per choice of `field` in the field's own order, with the records in the order given
/// (the view's sort). Records with no value, or a choice that no longer exists, go to a "No value"
/// column that comes first and only exists when it has records.
pub fn bucket(records: &[RecordDto], field: &FieldDto) -> Vec<Column> {
    let mut columns: Vec<Column> = field
        .choices()
        .iter()
        .map(|c| Column { choice_id: Some(c.id.clone()), name: c.name.clone(), color: c.color.clone(), records: vec![] })
        .collect();
    let mut none = Column { choice_id: None, name: "No value".into(), color: "gray".into(), records: vec![] };
    for r in records {
        let id = match r.cells.get(&field.id) {
            Some(CellValue::Select(ids)) => ids.first(),
            _ => None,
        };
        match id.and_then(|id| columns.iter_mut().find(|c| c.choice_id.as_deref() == Some(id.as_str()))) {
            Some(col) => col.records.push(r.clone()),
            None => none.records.push(r.clone()),
        }
    }
    if none.records.is_empty() {
        columns
    } else {
        columns.insert(0, none);
        columns
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Choice, FieldOptions, FieldType};
    use std::collections::HashMap;

    fn field() -> FieldDto {
        let ch = |id: &str, n: &str| Choice { id: id.into(), name: n.into(), color: "blue".into() };
        FieldDto {
            id: "stage".into(),
            table_id: "t".into(),
            name: "Stage".into(),
            field_type: FieldType::SingleSelect,
            options: Some(FieldOptions::Select { choices: vec![ch("a", "Open"), ch("b", "Won")] }),
            is_primary: false,
            order: 1.0,
            has_error: false,
        }
    }

    fn rec(id: &str, v: Option<&str>) -> RecordDto {
        let mut cells = HashMap::new();
        if let Some(v) = v {
            cells.insert("stage".to_string(), CellValue::Select(vec![v.into()]));
        }
        RecordDto { id: id.into(), auto_number: 1, cells }
    }

    fn shape(cols: &[Column]) -> Vec<(String, Vec<String>)> {
        cols.iter().map(|c| (c.name.clone(), c.records.iter().map(|r| r.id.clone()).collect())).collect()
    }

    #[test]
    fn columns_follow_the_choices_and_keep_record_order() {
        let cols = bucket(&[rec("1", Some("b")), rec("2", Some("a")), rec("3", Some("b"))], &field());
        assert_eq!(shape(&cols), [("Open".into(), vec!["2".into()]), ("Won".into(), vec!["1".into(), "3".into()])]);
    }

    #[test]
    fn no_value_comes_first_and_only_when_needed() {
        let cols = bucket(&[rec("1", Some("a")), rec("2", None), rec("3", Some("gone"))], &field());
        assert_eq!(shape(&cols)[0], ("No value".into(), vec!["2".into(), "3".into()])); // empty and a deleted choice
        assert_eq!(cols.len(), 3);
        assert_eq!(bucket(&[rec("1", Some("a"))], &field()).len(), 2);
        assert_eq!(bucket(&[], &field()).len(), 2); // empty columns still show
    }
}
