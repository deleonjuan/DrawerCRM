use dioxus::prelude::*;

use super::add_column::AddColumn;
use super::add_row::AddRow;
use super::cell::{save_cell, CellFrame};
use super::grid_cursor::{provide_grid_cursor, EditStart};
use super::grid_keys::{kind_of, nav_for, Kind};
use super::record_panel::open_record;
use crate::modules::layout::use_drawer;
use super::column_header::ColumnHeader;
use crate::components::ui::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow, TableWrapper};
use crate::models::CellValue;
use crate::modules::tables::constants::{ADD_COL_PX, FIELD_COL_PX, INDEX_COL_PX};
use super::column_header::provide_header_drag;
use crate::modules::tables::helpers::grid_width_px;
use crate::modules::tables::hooks::use_table_state;

/// Spreadsheet grid in Teable's style: fixed-width columns, sticky header, the row number and the
/// primary column frozen on the left, and a scroll area that fills the page in both directions.
/// Structure comes from Rust/UI's table; the look is in assets/styles/table.css (`tg-*`).
#[component]
pub fn Grid() -> Element {
    let state = use_table_state();
    provide_header_drag();
    let cursor = provide_grid_cursor();
    let drawer = use_drawer();
    let Some(data) = (state.data)() else {
        return rsx! { p { class: "grid-loading", "Loading…" } };
    };
    let table_id = data.table.id.clone();
    let selected = (state.selected)();
    let expanded = (state.expanded)();
    let all_ids: Vec<String> = data.records.iter().map(|r| r.id.clone()).collect();
    let fields = data.visible_fields();
    let widths: Vec<u32> =
        fields.iter().map(|f| data.view.column_meta.get(&f.id).and_then(|m| m.width).unwrap_or(FIELD_COL_PX)).collect();
    let width = grid_width_px(&widths);

    // Keys act on the active cell while the grid itself (not an editor or a header input) has the focus.
    let on_keydown = move |e: Event<KeyboardData>| {
        if !(cursor.has_focus)() || cursor.is_editing() {
            return;
        }
        let m = e.modifiers();
        let cmd = m.meta() || m.ctrl();
        let key = e.key();
        if let Some(nav) = nav_for(&key, cmd, m.shift()) {
            e.prevent_default();
            cursor.go(state, nav);
            return;
        }
        let Some(pos) = cursor.current(state) else { return };
        let found = state.data.peek().as_ref().and_then(|d| {
            let field = d.visible_fields().into_iter().find(|f| f.id == pos.field_id)?;
            let value = d.records.iter().find(|r| r.id == pos.record_id)?.cells.get(&field.id).cloned().unwrap_or(CellValue::Null);
            Some((d.table.id.clone(), field, value))
        });
        let Some((table_id, field, value)) = found else { return };
        let kind = kind_of(field.field_type);
        let pos_rec = pos.record_id.clone();
        let save_table = table_id.clone();
        let save = move |v: CellValue| {
            let (t, r, f) = (save_table.clone(), pos.record_id.clone(), pos.field_id.clone());
            state.spawn(async move {
                save_cell(state, t, r, f, v).await;
            });
        };
        let mut cursor = cursor;
        match key {
            Key::Escape => cursor.clear(),
            // Shift+Enter (and Enter on a cell with nothing to edit) opens the record.
            Key::Enter if m.shift() || kind == Kind::ReadOnly => open_record(drawer, table_id.clone(), pos_rec.clone(), Some(state)),
            Key::Enter | Key::F2 => match kind {
                Kind::Text | Kind::Popup => cursor.editing.set(Some(EditStart::Keep)),
                Kind::Toggle => save(CellValue::Bool(!value.as_bool())),
                _ => {}
            },
            Key::Delete | Key::Backspace if kind != Kind::ReadOnly => {
                e.prevent_default();
                save(if kind == Kind::Toggle { CellValue::Bool(false) } else { CellValue::Null });
            }
            Key::Character(c) if !cmd && !c.is_empty() => {
                e.prevent_default();
                if c == " " && !(state.selected)().is_empty() {
                    state.toggle_selected(&pos_record(&cursor, state));
                    return;
                }
                match kind {
                    Kind::Text => cursor.editing.set(Some(EditStart::Replace(c))),
                    Kind::Toggle if c == " " => save(CellValue::Bool(!value.as_bool())),
                    Kind::Popup if c == " " => cursor.editing.set(Some(EditStart::Keep)),
                    Kind::Rating => {
                        if let Ok(n) = c.parse::<u8>() {
                            if n <= field.rating_max().min(9) {
                                save(CellValue::Number(f64::from(n)));
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    };

    rsx! {
        TableWrapper {
            class: "tg-scroll",
            onkeydown: on_keydown,
            onmounted: move |e: MountedEvent| {
                let mut c = cursor;
                c.focus.set(Some(e.data()));
            },
            onfocus: move |_| {
                let mut c = cursor;
                c.has_focus.set(true);
            },
            onblur: move |_| {
                let mut c = cursor;
                c.has_focus.set(false);
                // Clicking elsewhere ends the cursor; an editor or picker taking the focus doesn't.
                if !c.is_editing() {
                    c.active.set(None);
                }
            },
            Table { class: "tg", style: "width: {width}px",
                colgroup {
                    col { style: "width: {INDEX_COL_PX}px" }
                    for (field, w) in fields.iter().zip(widths.iter()) {
                        col { key: "{field.id}", style: "width: {w}px" }
                    }
                    col { style: "width: {ADD_COL_PX}px" }
                }
                TableHeader { class: "tg-header",
                    TableRow { class: "tg-row",
                        TableHead { class: "tg-index tg-frozen",
                            input {
                                r#type: "checkbox",
                                class: "tg-select",
                                aria_label: "Select all records",
                                checked: !all_ids.is_empty() && all_ids.iter().all(|i| selected.contains(i)),
                                onchange: {
                                    let all_ids = all_ids.clone();
                                    move |e: Event<FormData>| {
                                        state.set_selection(if e.checked() { all_ids.iter().cloned().collect() } else { Default::default() })
                                    }
                                },
                            }
                        }
                        for field in fields.iter().cloned() {
                            ColumnHeader { key: "{field.id}", field }
                        }
                        TableHead { class: "tg-add-col", AddColumn { table_id: table_id.clone() } }
                    }
                }
                TableBody {
                    for (i, record) in data.records.into_iter().enumerate() {
                        TableRow { key: "{record.id}", class: if expanded.as_deref() == Some(record.id.as_str()) { "tg-row is-expanded" } else { "tg-row" },
                            TableCell { class: if selected.contains(&record.id) { "tg-index tg-frozen tg-checked" } else { "tg-index tg-frozen" },
                                span { class: "tg-rownum", "{i + 1}" }
                                button {
                                    class: "tg-expand",
                                    r#type: "button",
                                    title: "Expand record",
                                    aria_label: "Expand record {i + 1}",
                                    onclick: {
                                        let (t, r) = (table_id.clone(), record.id.clone());
                                        move |_| open_record(drawer, t.clone(), r.clone(), Some(state))
                                    },
                                    icons::Maximize2 { class: "icon-svg".to_string() }
                                }
                                input {
                                    r#type: "checkbox",
                                    class: "tg-select",
                                    aria_label: "Select record {i + 1}",
                                    checked: selected.contains(&record.id),
                                    onchange: {
                                        let id = record.id.clone();
                                        move |_| state.toggle_selected(&id)
                                    },
                                }
                            }
                            for field in fields.iter().cloned() {
                                TableCell {
                                    key: "{field.id}",
                                    class: if field.is_primary { "tg-cell tg-primary tg-frozen" } else { "tg-cell" },
                                    CellFrame {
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

/// The record id of the active cell (the cell the key was pressed on).
fn pos_record(cursor: &super::grid_cursor::GridCursor, state: crate::modules::tables::hooks::TableState) -> String {
    cursor.current(state).map(|p| p.record_id).unwrap_or_default()
}
