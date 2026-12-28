use serde::{Deserialize, Serialize};

/// Column type. Stored as Teable's string name, so later types add an arm without touching data.
/// Only single-line text exists for now; every `match` on this enum is a place a new type plugs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldType {
    SingleLineText,
}

impl FieldType {
    pub fn as_str(self) -> &'static str {
        match self {
            FieldType::SingleLineText => "singleLineText",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "singleLineText" => Some(FieldType::SingleLineText),
            _ => None,
        }
    }

    /// Kind of value a cell holds (Teable: string | number | boolean | dateTime).
    pub fn cell_value_type(self) -> &'static str {
        match self {
            FieldType::SingleLineText => "string",
        }
    }

    /// SQLite column type of the physical column.
    pub fn db_field_type(self) -> &'static str {
        match self {
            FieldType::SingleLineText => "TEXT",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldDto {
    pub id: String,
    pub table_id: String,
    pub name: String,
    pub field_type: FieldType,
    pub is_primary: bool,
    pub order: f64,
}
