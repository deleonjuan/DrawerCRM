use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use super::computed_cell::ComputedCell;
use super::grid_cursor::{use_grid_cursor, CellPos, EditStart, Move};
use super::grid_keys::{kind_of, Kind};
use super::link_cell::LinkCell;
use super::select_cell::SelectCell;
use super::text_cell::TextCell;
use super::toggle_cells::{CheckboxCell, RatingCell};
use crate::models::{CellChange, CellValue, FieldDto, FieldType};
use crate::modules::tables::hooks::{use_table_state, Action, TableState};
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
pub fn CellFrame(table_id: String, record_id: String, field: FieldDto, value: CellValue, row: usize, col: usize) -> Element {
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
    // Part of the selected range? (cheap: two index comparisons)
    let in_range = use_memo(move || {
        let (Some((ar, ac)), Some((r, c))) = (*cursor.anchor.read(), *cursor.at.read()) else { return false };
        (ar.min(r)..=ar.max(r)).contains(&row) && (ac.min(c)..=ac.max(c)).contains(&col)
    });
    let ix = (row, col);
    let (down_pos, enter_pos, edit_pos) = (pos.clone(), pos.clone(), pos);
    let dom_id = format!("c-{record_id}-{}", field.id);

    rsx! {
        div {
            class: match (is_active(), in_range()) {
                (true, true) => "tg-hit is-active in-range",
                (true, false) => "tg-hit is-active",
                (false, true) => "tg-hit in-range",
                (false, false) => "tg-hit",
            },
            id: "{dom_id}",
            // Click selects; Shift+click and dragging across cells select a range.
            onmousedown: move |e: Event<MouseData>| {
                if e.trigger_button() != Some(MouseButton::Primary) {
                    return;
                }
                if e.modifiers().shift() && cursor.active.peek().is_some() {
                    cursor.extend_to(down_pos.clone(), ix);
                } else {
                    cursor.activate(down_pos.clone(), ix);
                }
            },
            onmouseenter: move |e: Event<MouseData>| {
                if e.held_buttons().contains(MouseButton::Primary) && cursor.active.peek().is_some() {
                    cursor.extend_to(enter_pos.clone(), ix);
                }
            },
            ondoubleclick: move |_| {
                if kind == Kind::Text {
                    let mut c = cursor;
                    c.activate(edit_pos.clone(), ix);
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
    let before = state
        .data
        .peek()
        .as_ref()
        .and_then(|d| d.records.iter().find(|r| r.id == record_id))
        .and_then(|r| r.cells.get(&field_id).cloned())
        .unwrap_or(CellValue::Null);
    match update_cell(table_id, record_id.clone(), field_id.clone(), value).await {
        Ok(stored) => {
            state.set_cell(&record_id, &field_id, stored.clone());
            if stored != before {
                let change = CellChange { record_id, field_id, before, after: stored.clone() };
                state.record(Action::Cells(vec![change]));
            }
            Some(stored)
        }
        Err(e) => {
            state.report(e);
            None
        }
    }
}
