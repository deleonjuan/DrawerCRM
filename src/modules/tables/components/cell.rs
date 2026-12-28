use dioxus::prelude::*;

use super::computed_cell::ComputedCell;
use super::link_cell::LinkCell;
use super::select_cell::SelectCell;
use super::text_cell::TextCell;
use super::toggle_cells::{CheckboxCell, RatingCell};
use crate::models::{CellValue, FieldDto, FieldType};
use crate::modules::tables::hooks::TableState;
use crate::modules::tables::queries::update_cell;

/// Picks the editor for the field's type. New field types add an arm here.
#[component]
pub fn Cell(table_id: String, record_id: String, field: FieldDto, value: CellValue) -> Element {
    match field.field_type {
        FieldType::Checkbox => rsx! { CheckboxCell { table_id, record_id, field_id: field.id, value } },
        FieldType::Rating => rsx! { RatingCell { table_id, record_id, field, value } },
        FieldType::Lookup | FieldType::Rollup | FieldType::AutoNumber | FieldType::CreatedTime | FieldType::LastModifiedTime => rsx! { ComputedCell { field, value } },
        FieldType::Link => rsx! { LinkCell { table_id, record_id, field, value } },
        FieldType::SingleSelect | FieldType::MultipleSelect => rsx! { SelectCell { table_id, record_id, field, value } },
        _ => rsx! { TextCell { table_id, record_id, field, value } },
    }
}

/// Saves one cell; on success the table shows what the server stored, on failure the error is
/// reported. Returns the stored value.
pub async fn save_cell(
    state: TableState,
    table_id: String,
    record_id: String,
    field_id: String,
    value: CellValue,
) -> Option<CellValue> {
    match update_cell(table_id, record_id.clone(), field_id.clone(), value).await {
        Ok(stored) => {
            state.set_cell(&record_id, &field_id, stored.clone());
            Some(stored)
        }
        Err(e) => {
            state.report(e);
            None
        }
    }
}
