use dioxus::prelude::*;

use super::text_cell::TextCell;
use crate::models::{CellValue, FieldDto, FieldType};

/// Picks the editor for the field's type. New field types add an arm here.
#[component]
pub fn Cell(table_id: String, record_id: String, field: FieldDto, value: CellValue) -> Element {
    match field.field_type {
        FieldType::SingleLineText => rsx! {
            TextCell { table_id, record_id, field_id: field.id, value: value.as_text().to_string() }
        },
    }
}
