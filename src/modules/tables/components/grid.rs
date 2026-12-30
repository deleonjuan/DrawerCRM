use dioxus::prelude::*;

use super::add_column::AddColumn;
use super::add_row::AddRow;
use super::cell::{save_cell, CellFrame};
use super::grid_cursor::{provide_grid_cursor, EditStart};
use super::grid_actions::{clear_range, copy_range, plan_paste, run_paste, PastePlan};
use super::grid_keys::{kind_of, nav_for, Kind, Nav};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::toast::use_toasts;
use super::record_panel::open_record;
use crate::modules::layout::use_drawer;
use super::column_header::ColumnHeader;
use crate::components::ui::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow, TableWrapper};
use crate::models::CellValue;
use crate::modules::tables::constants::{ADD_COL_PX, FIELD_COL_PX, INDEX_COL_PX};
use super::column_header::provide_header_drag;
use super::group_header::GroupHeaderRow;
use crate::modules::tables::helpers::groups::GridRow;
use crate::modules::tables::helpers::{effective_frozen, frozen_class, frozen_lefts, frozen_style, grid_width_px};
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
    let toasts = use_toasts();
    let mut pending_paste = use_signal(|| None::<PastePlan>);
    // Scrolled sideways (the last frozen column then casts a shadow), and the grid's visible width.
    let mut scrolled = use_signal(|| false);
    let mut view_w = use_signal(|| 0.0f64);
    // Pasting: the page reports the clipboard text when the grid itself has the focus (a paste into
    // an input or a header field is left to that input), and Rust works out where it goes.
    use_hook(move || {
        let mut feed = document::eval(
            r#"if (window.__tgPaste) document.removeEventListener('paste', window.__tgPaste);
               window.__tgPaste = (e) => {
                 const el = document.getElementById('tg-scroll');
                 if (!el || e.target !== el) return;
                 e.preventDefault();
                 dioxus.send(e.clipboardData.getData('text/plain'));
               };
               document.addEventListener('paste', window.__tgPaste);"#,
        );
        spawn(async move {
            while let Ok(text) = feed.recv::<String>().await {
                if cursor.is_editing() {
                    continue;
                }
                let Some(plan) = plan_paste(state, cursor, &text) else { continue };
                // Adding a lot of records at once is asked about first.
                if plan.new_rows > 50 {
                    pending_paste.set(Some(plan));
                } else {
                    run_paste(state, plan, toasts).await;
                }
            }
        });
    });
    let Some(data) = (state.data)() else {
        return rsx! { p { class: "grid-loading", "Loading…" } };
    };
    let table_id = data.table.id.clone();
    let selected = (state.selected)();
    let expanded = (state.expanded)();
    let all_ids: Vec<String> = data.records.iter().map(|r| r.id.clone()).collect();
    let fields = data.visible_fields();
    // Group headers and the records of the groups that are open; each record knows its place among
    // the rows on show (what the keyboard cursor counts).
    let collapsed = (state.collapsed)();
    let mut shown = 0usize;
    let rows: Vec<(GridRow, usize)> = data
        .grid_rows(&collapsed)
        .into_iter()
        .map(|r| {
            let at = shown;
            shown += usize::from(matches!(r, GridRow::Record { .. }));
            (r, at)
        })
        .collect();
    let widths: Vec<u32> =
        fields.iter().map(|f| data.view.column_meta.get(&f.id).and_then(|m| m.width).unwrap_or(FIELD_COL_PX)).collect();
    let width = grid_width_px(&widths);
    // Frozen columns: the wanted count, fewer if they would take most of the window.
    let opts = data.view.options;
    let frozen = effective_frozen(&widths, opts.frozen_count as usize, view_w());
    let lefts = frozen_lefts(&widths, frozen);
    let frozen_w = INDEX_COL_PX + widths.iter().take(frozen).sum::<u32>();
    let wrap = if opts.row_height.lines() > 1 { "wrap" } else { "nowrap" };
    let table_style = format!(
        "width: {width}px; --tg-row-h: {}px; --tg-lines: {}; --tg-wrap: {wrap}",
        opts.row_height.px(),
        opts.row_height.lines()
    );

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
            // Shift+arrows grow the selection; Shift+Tab is just Tab backwards.
            let extend = m.shift() && !matches!(nav, Nav::TabNext | Nav::TabPrev);
            cursor.go(state, nav, extend);
            return;
        }
        if cmd {
            if let Key::Character(c) = &key {
                match c.to_lowercase().as_str() {
                    "a" => {
                        e.prevent_default();
                        cursor.select_all(state);
                        return;
                    }
                    "c" | "x" => {
                        e.prevent_default();
                        copy_range(state, cursor, toasts, c.eq_ignore_ascii_case("x"));
                        return;
                    }
                    "z" => {
                        e.prevent_default();
                        if m.shift() { state.redo_last() } else { state.undo_last() }
                        return;
                    }
                    _ => {}
                }
            }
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
            Key::Delete | Key::Backspace if cursor.anchor.peek().is_some() => {
                e.prevent_default();
                clear_range(state, cursor);
            }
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
            id: "tg-scroll",
            class: if scrolled() { "tg-scroll is-scrolled" } else { "tg-scroll" },
            // The keyboard's scrolling keeps the active cell clear of the frozen columns.
            style: "scroll-padding-left: {frozen_w}px",
            onscroll: move |e: Event<ScrollData>| {
                let past = e.data().scroll_left() > 0.0;
                if past != scrolled() {
                    scrolled.set(past);
                }
            },
            onkeydown: on_keydown,
            onmounted: move |e: MountedEvent| {
                let mut c = cursor;
                c.focus.set(Some(e.data()));
                // Measured once: it keeps the frozen columns from filling a narrow window.
                let el = e.data();
                spawn(async move {
                    if let Ok(r) = el.get_client_rect().await {
                        view_w.set(r.size.width);
                    }
                });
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
            Table { class: "tg", style: "{table_style}",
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
                        for (j, field) in fields.iter().cloned().enumerate() {
                            ColumnHeader { key: "{field.id}", field, frozen: frozen_class(j, &lefts), style: frozen_style(j, &lefts) }
                        }
                        TableHead { class: "tg-add-col", AddColumn { table_id: table_id.clone() } }
                    }
                }
                TableBody {
                    for (row, vi) in rows {
                        match row {
                            GridRow::Header { key, depth, field, value, count, collapsed, path, last_level } => rsx! {
                                GroupHeaderRow {
                                    key: "g{key}",
                                    group_key: key,
                                    depth,
                                    field,
                                    value,
                                    count,
                                    collapsed,
                                    path,
                                    last_level,
                                    cols: fields.len() + 2,
                                    table_id: table_id.clone(),
                                }
                            },
                            GridRow::Record { number, record } => rsx! {
                        TableRow { key: "{record.id}", class: if expanded.as_deref() == Some(record.id.as_str()) { "tg-row is-expanded" } else { "tg-row" },
                            TableCell { class: if selected.contains(&record.id) { "tg-index tg-frozen tg-checked" } else { "tg-index tg-frozen" },
                                span { class: "tg-rownum", "{number}" }
                                button {
                                    class: "tg-expand",
                                    r#type: "button",
                                    title: "Expand record",
                                    aria_label: "Expand record {number}",
                                    onclick: {
                                        let (t, r) = (table_id.clone(), record.id.clone());
                                        move |_| open_record(drawer, t.clone(), r.clone(), Some(state))
                                    },
                                    icons::Maximize2 { class: "icon-svg".to_string() }
                                }
                                input {
                                    r#type: "checkbox",
                                    class: "tg-select",
                                    aria_label: "Select record {number}",
                                    checked: selected.contains(&record.id),
                                    onchange: {
                                        let id = record.id.clone();
                                        move |_| state.toggle_selected(&id)
                                    },
                                }
                            }
                            for (j, field) in fields.iter().cloned().enumerate() {
                                TableCell {
                                    key: "{field.id}",
                                    class: "tg-cell{frozen_class(j, &lefts)}",
                                    style: frozen_style(j, &lefts),
                                    CellFrame {
                                        table_id: table_id.clone(),
                                        record_id: record.id.clone(),
                                        value: record.cells.get(&field.id).cloned().unwrap_or(CellValue::Null),
                                        field,
                                        row: vi,
                                        col: j,
                                    }
                                }
                            }
                            TableCell { class: "tg-add-col" }
                        }
                            },
                        }
                    }
                    AddRow { table_id, columns: fields.len(), lefts: lefts.clone() }
                }
            }
        }
        if let Some(n) = pending_paste.read().as_ref().map(|p| p.new_rows) {
            ConfirmDialog {
                title: "Paste",
                message: format!("This paste adds {n} new records. Paste anyway?"),
                confirm_label: "Paste",
                on_close: move |_| pending_paste.set(None),
                on_confirm: move |_| {
                    let plan = pending_paste.write().take();
                    if let Some(plan) = plan {
                        state.spawn(async move { run_paste(state, plan, toasts).await });
                    }
                },
            }
        }
    }
}

/// The record id of the active cell (the cell the key was pressed on).
fn pos_record(cursor: &super::grid_cursor::GridCursor, state: crate::modules::tables::hooks::TableState) -> String {
    cursor.current(state).map(|p| p.record_id).unwrap_or_default()
}
