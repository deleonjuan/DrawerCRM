use dioxus::prelude::*;

use super::add_column::AddColumn;
use super::add_row::AddRow;
use super::cell::Cell;
use super::column_header::ColumnHeader;
use crate::components::ui::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow, TableWrapper};
use crate::models::CellValue;
use crate::modules::tables::constants::{ADD_COL_PX, FIELD_COL_PX, INDEX_COL_PX};
use crate::modules::tables::helpers::grid_width_px;
use crate::modules::tables::hooks::use_table_state;

/// Spreadsheet grid in Teable's style: fixed-width columns, sticky header, the row number and the
/// primary column frozen on the left, and a scroll area that fills the page in both directions.
/// Structure comes from Rust/UI's table; the look is in assets/styles/table.css (`tg-*`).
#[component]
pub fn Grid() -> Element {
    let state = use_table_state();
    let Some(data) = (state.data)() else {
        return rsx! { p { class: "grid-loading", "Loading…" } };
    };
    let table_id = data.table.id.clone();
    let fields = data.visible_fields();
    let width = grid_width_px(fields.len());

    rsx! {
        TableWrapper { class: "tg-scroll",
            Table { class: "tg", style: "width: {width}px",
                colgroup {
                    col { style: "width: {INDEX_COL_PX}px" }
                    for field in fields.iter() {
                        col { key: "{field.id}", style: "width: {FIELD_COL_PX}px" }
                    }
                    col { style: "width: {ADD_COL_PX}px" }
                }
                TableHeader { class: "tg-header",
                    TableRow { class: "tg-row",
                        TableHead { class: "tg-index tg-frozen" }
                        for field in fields.iter().cloned() {
                            ColumnHeader { key: "{field.id}", field }
                        }
                        TableHead { class: "tg-add-col", AddColumn { table_id: table_id.clone() } }
                    }
                }
                TableBody {
                    for (i, record) in data.records.into_iter().enumerate() {
                        TableRow { key: "{record.id}", class: "tg-row",
                            TableCell { class: "tg-index tg-frozen", "{i + 1}" }
                            for field in fields.iter().cloned() {
                                TableCell {
                                    key: "{field.id}",
                                    class: if field.is_primary { "tg-cell tg-primary tg-frozen" } else { "tg-cell" },
                                    Cell {
                                        table_id: table_id.clone(),
                                        record_id: record.id.clone(),
                                        value: record.cells.get(&field.id).cloned().unwrap_or(CellValue::Null),
                                        field,
                                    }
                                }
                            }
                            TableCell { class: "tg-add-col" }
                        }
                    }
                    AddRow { table_id, columns: fields.len() }
                }
            }
        }
    }
}
