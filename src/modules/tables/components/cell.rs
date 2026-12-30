use dioxus::prelude::*;

use super::computed_cell::ComputedCell;
use super::grid_cursor::{use_grid_cursor, CellPos, EditStart, Move};
use super::grid_keys::{kind_of, Kind};
use super::link_cell::LinkCell;
use super::select_cell::SelectCell;
use super::text_cell::TextCell;
use super::toggle_cells::{CheckboxCell, RatingCell};
use crate::models::{CellValue, FieldDto, FieldType};
use crate::modules::tables::hooks::{use_table_state, TableState};
use crate::modules::tables::queries::update_cell;

/// Picks the cell for the field's type. New field types add an arm here. `editing` is true for the
/// one cell being edited with the keyboard (or a double click); the others are plain display.
#[component]
pub fn Cell(
    table_id: String,
    record_id: String,
    field: FieldDto,
    value: CellValue,
    #[props(default)] editing: bool,
    #[props(default = EditStart::Keep)] start: EditStart,
    on_done: EventHandler<Move>,
    #[props(default)] form: bool,
) -> Element {
    match field.field_type {
        FieldType::Checkbox => rsx! { CheckboxCell { table_id, record_id, field_id: field.id, value } },
        FieldType::Rating => rsx! { RatingCell { table_id, record_id, field, value } },
        FieldType::Lookup | FieldType::Rollup | FieldType::AutoNumber | FieldType::CreatedTime | FieldType::LastModifiedTime => rsx! { ComputedCell { field, value } },
        FieldType::Link => rsx! { LinkCell { table_id, record_id, field, value, editing, on_done } },
        FieldType::SingleSelect | FieldType::MultipleSelect => rsx! { SelectCell { table_id, record_id, field, value, editing, on_done } },
        _ => rsx! { TextCell { table_id, record_id, field, value, editing, start, on_done, form } },
    }
}

/// One grid cell: the clickable, ringed box around `Cell`. It watches only whether it is the
/// active cell, so moving the cursor re-renders two cells, not the grid.
#[component]
pub fn CellFrame(table_id: String, record_id: String, field: FieldDto, value: CellValue) -> Element {
    let state = use_table_state();
    let cursor = use_grid_cursor();
    let pos = CellPos { record_id: record_id.clone(), field_id: field.id.clone() };
    let is_active = use_memo({
        let pos = pos.clone();
        move || cursor.active.read().as_ref() == Some(&pos)
    });
    let is_editing = use_memo({
        let pos = pos.clone();
        move || cursor.editing.read().is_some() && cursor.active.read().as_ref() == Some(&pos)
    });
    let kind = kind_of(field.field_type);
    let start = if is_editing() { cursor.editing.peek().clone().unwrap_or(EditStart::Keep) } else { EditStart::Keep };
    let (click_pos, edit_pos) = (pos.clone(), pos);
    let dom_id = format!("c-{record_id}-{}", field.id);

    rsx! {
        div {
            class: if is_active() { "tg-hit is-active" } else { "tg-hit" },
            id: "{dom_id}",
            onclick: move |_| cursor.activate(click_pos.clone()),
            ondoubleclick: move |_| {
                if kind == Kind::Text {
                    let mut c = cursor;
                    c.activate(edit_pos.clone());
                    c.editing.set(Some(EditStart::Keep));
                }
            },
            Cell {
                table_id,
                record_id,
                field,
                value,
                editing: is_editing(),
                start,
                on_done: move |mv| cursor.finish_edit(state, mv),
            }
        }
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
