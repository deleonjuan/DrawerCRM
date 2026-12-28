use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A cell's value. New field types add variants (Number, Bool, Date…).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum CellValue {
    Null,
    Text(String),
}

impl CellValue {
    pub fn as_text(&self) -> &str {
        match self {
            CellValue::Text(s) => s,
            CellValue::Null => "",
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
