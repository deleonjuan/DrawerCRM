use serde::{Deserialize, Serialize};

use super::FieldDto;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableDto {
    pub id: String,
    pub base_id: String,
    pub name: String,
    pub icon: Option<String>,
    pub plugin_id: Option<String>,
    /// Sorted by `order`.
    pub fields: Vec<FieldDto>,
}

/// A table's id and name (for pickers).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableRef {
    pub id: String,
    pub name: String,
}
