use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A cell's value. Checkbox is `Bool` (unchecked may also be `Null`); selects hold choice ids.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum CellValue {
    Null,
    Text(String),
    Number(f64),
    Bool(bool),
    /// ISO-8601: `YYYY-MM-DD`, or with a time.
    Date(String),
    Select(Vec<String>),
    /// Linked records. Clients send ids only; the server fills `title` (the foreign primary field).
    Links(Vec<LinkRef>),
    /// A lookup's values, one per linked record.
    Array(Vec<CellValue>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LinkRef {
    pub id: String,
    #[serde(default)]
    pub title: String,
}

impl CellValue {
    pub fn as_text(&self) -> &str {
        match self {
            CellValue::Text(s) | CellValue::Date(s) => s,
            _ => "",
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            CellValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> bool {
        matches!(self, CellValue::Bool(true))
    }

    pub fn as_links(&self) -> &[LinkRef] {
        match self {
            CellValue::Links(v) => v,
            _ => &[],
        }
    }

    pub fn as_array(&self) -> &[CellValue] {
        match self {
            CellValue::Array(v) => v,
            _ => &[],
        }
    }

    pub fn as_select(&self) -> &[String] {
        match self {
            CellValue::Select(v) => v,
            _ => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordDto {
    pub id: String,
    pub auto_number: i64,
    /// Keyed by field id.
    pub cells: HashMap<String, CellValue>,
}

/// One record for the expanded view: every field's value (hidden ones too) and its times.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordDetailDto {
    pub record: RecordDto,
    pub created_time: String,
    pub last_modified_time: Option<String>,
    /// Notes, calls and meetings logged on it (for the Activity tab's count).
    #[serde(default)]
    pub entry_count: usize,
}

/// One cell to set (the batch endpoints take a list of these).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellEdit {
    pub record_id: String,
    pub field_id: String,
    pub value: CellValue,
}

/// A cell that changed: what it held and what it holds now (what undo and redo need).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellChange {
    pub record_id: String,
    pub field_id: String,
    pub before: CellValue,
    pub after: CellValue,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PasteResult {
    pub changes: Vec<CellChange>,
    pub new_records: Vec<RecordDto>,
    /// Cells that were left alone, and why.
    pub skipped: Vec<String>,
    /// Choices added to select fields because the pasted names were new.
    pub new_choices: usize,
}

/// Records that look like the same thing, and what they share ("ann@x.com · Ann Smith").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub key: String,
    pub records: Vec<RecordDto>,
}
