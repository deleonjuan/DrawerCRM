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
}
