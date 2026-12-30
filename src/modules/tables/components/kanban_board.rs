use dioxus::prelude::*;

use super::cell::save_cell;
use super::record_panel::open_record;
use crate::models::{display, CellValue, FieldDto, FieldType, RecordDto, ViewOptions};
use crate::modules::layout::use_drawer;
use crate::modules::tables::helpers::kanban::{bucket, Column};
use crate::modules::tables::hooks::{use_table_state, Action};
use crate::modules::tables::queries::create_record_with;

/// Most fields (besides the title) a card shows.
const CARD_FIELDS: usize = 4;

/// What is being dragged (a record id) and which column it is over (`""` = the "No value" column).
#[derive(Clone, Copy)]
struct Drag {
    dragging: Signal<Option<String>>,
    over: Signal<Option<String>>,
}

/// A Kanban view: a column per choice of the stack field, a card per record. Dragging a card to
/// another column sets the field (undoable like any cell edit); "+" adds a card with that value.
#[component]
pub fn KanbanBoard() -> Element {
    let state = use_table_state();
    let dragging = use_signal(|| None);
    let over = use_signal(|| None);
    use_context_provider(|| Drag { dragging, over });
    let Some(data) = (state.data)() else {
        return rsx! { p { class: "grid-loading", "Loading…" } };
    };

    let stack = data.view.options.stack_field_id.as_ref().and_then(|id| data.table.fields.iter().find(|f| f.id == *id)).cloned();
    let Some(stack) = stack else {
        return rsx! { NoStackField {} };
    };
    let columns = bucket(&data.records, &stack);
    // The card's body: the fields this view shows, without the title and the stack field.
    let shown: Vec<FieldDto> = data.visible_fields().into_iter().filter(|f| !f.is_primary && f.id != stack.id).take(CARD_FIELDS).collect();
    let primary = data.table.fields.iter().find(|f| f.is_primary).cloned();
    let table_id = data.table.id.clone();

    rsx! {
        div { class: "kb-board",
            for col in columns {
                KanbanColumn {
                    key: "{col.choice_id.clone().unwrap_or_default()}",
                    column: col,
                    stack: stack.clone(),
                    fields: shown.clone(),
                    primary: primary.clone(),
                    table_id: table_id.clone(),
                }
            }
        }
    }
}

#[component]
fn KanbanColumn(column: Column, stack: FieldDto, fields: Vec<FieldDto>, primary: Option<FieldDto>, table_id: String) -> Element {
    let state = use_table_state();
    let drag = use_context::<Drag>();
    let key = column.choice_id.clone().unwrap_or_default();
    let target = match &column.choice_id {
        Some(id) => CellValue::Select(vec![id.clone()]),
        None => CellValue::Null,
    };
    let is_over = drag.over.read().as_deref() == Some(key.as_str()) && drag.dragging.read().is_some();
    let count = column.records.len();

    let (drop_target, drop_stack, drop_table, over_key) = (target.clone(), stack.id.clone(), table_id.clone(), key.clone());
    let (add_target, add_stack, add_table) = (target, stack.id.clone(), table_id.clone());

    rsx! {
        div {
            class: if is_over { "kb-col drop-over" } else { "kb-col" },
            ondragover: move |e: Event<DragData>| {
                if drag.dragging.read().is_some() {
                    e.prevent_default();
                    let mut o = drag.over;
                    if o.read().as_deref() != Some(over_key.as_str()) {
                        o.set(Some(over_key.clone()));
                    }
                }
            },
            ondrop: move |e: Event<DragData>| {
                e.prevent_default();
                let (mut d, mut o) = (drag.dragging, drag.over);
                let moved = d.write().take();
                o.set(None);
                let Some(record_id) = moved else { return };
                // Dropped back on its own column: nothing to change.
                let same = state.data.peek().as_ref().and_then(|d| d.records.iter().find(|r| r.id == record_id)).and_then(|r| r.cells.get(&drop_stack)) == Some(&drop_target)
                    || (drop_target == CellValue::Null
                        && state.data.peek().as_ref().and_then(|d| d.records.iter().find(|r| r.id == record_id)).is_some_and(|r| r.cells.get(&drop_stack).is_none_or(|v| *v == CellValue::Null)));
                if same {
                    return;
                }
                let (t, f, v) = (drop_table.clone(), drop_stack.clone(), drop_target.clone());
                state.spawn(async move {
                    save_cell(state, t, record_id, f, v).await;
                });
            },
            div { class: "kb-col-head",
                span { class: "tg-chip tg-chip-{column.color}", "{column.name}" }
                span { class: "tg-group-count", "{count}" }
                button {
                    class: "kb-add",
                    r#type: "button",
                    title: "Add a card",
                    aria_label: "Add a card to {column.name}",
                    onclick: move |_| {
                        let cells = match &add_target {
                            CellValue::Null => vec![],
                            v => vec![(add_stack.clone(), v.clone())],
                        };
                        let t = add_table.clone();
                        state.spawn(async move {
                            match create_record_with(t, cells).await {
                                Ok(r) => {
                                    state.record(Action::Records { ids: vec![r.id.clone()], batch: String::new(), deleted: false });
                                    state.reload();
                                }
                                Err(e) => state.report(e),
                            }
                        });
                    },
                    icons::Plus { class: "icon-svg".to_string() }
                }
            }
            div { class: "kb-cards",
                for record in column.records {
                    KanbanCard {
                        key: "{record.id}",
                        record,
                        fields: fields.clone(),
                        primary: primary.clone(),
                        table_id: table_id.clone(),
                    }
                }
            }
        }
    }
}

#[component]
fn KanbanCard(record: RecordDto, fields: Vec<FieldDto>, primary: Option<FieldDto>, table_id: String) -> Element {
    let state = use_table_state();
    let drawer = use_drawer();
    let drag = use_context::<Drag>();
    let title = primary
        .as_ref()
        .and_then(|p| record.cells.get(&p.id).and_then(|v| display(p, v)))
        .unwrap_or_else(|| "Untitled".to_string());
    let open_expanded = (state.expanded)().as_deref() == Some(record.id.as_str());
    let (drag_id, open_id) = (record.id.clone(), record.id.clone());

    rsx! {
        div {
            class: if open_expanded { "kb-card is-expanded" } else { "kb-card" },
            draggable: "true",
            ondragstart: move |e: Event<DragData>| {
                let _ = e.data_transfer().set_data("text/plain", &drag_id);
                let mut d = drag.dragging;
                d.set(Some(drag_id.clone()));
            },
            ondragend: move |_| {
                let (mut d, mut o) = (drag.dragging, drag.over);
                d.set(None);
                o.set(None);
            },
            onclick: move |_| open_record(drawer, table_id.clone(), open_id.clone(), Some(state)),
            div { class: "kb-card-title", "{title}" }
            for f in fields {
                CardValue { key: "{f.id}", value: record.cells.get(&f.id).cloned().unwrap_or(CellValue::Null), field: f }
            }
        }
    }
}

/// One labelled value on a card; fields with nothing in them are left out.
#[component]
fn CardValue(field: FieldDto, value: CellValue) -> Element {
    match &value {
        CellValue::Select(ids) if !ids.is_empty() => rsx! {
            div { class: "kb-card-row",
                for c in field.choices().iter().filter(|c| ids.contains(&c.id)) {
                    span { key: "{c.id}", class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                }
            }
        },
        CellValue::Bool(false) | CellValue::Null => rsx! {},
        v => match display(&field, v) {
            Some(text) => rsx! {
                div { class: "kb-card-row",
                    span { class: "kb-card-label", "{field.name}" }
                    span { class: "kb-card-value",
                        if field.field_type == FieldType::Number || field.field_type == FieldType::Currency {
                            {v.as_number().map(|n| field.format_number(n)).unwrap_or(text)}
                        } else {
                            "{text}"
                        }
                    }
                }
            },
            None => rsx! {},
        },
    }
}

/// A board with no stack field yet: pick one of the table's single selects, or explain how to get one.
#[component]
fn NoStackField() -> Element {
    let state = use_table_state();
    let selects: Vec<FieldDto> = (state.data)()
        .map(|d| d.table.fields.iter().filter(|f| f.field_type == FieldType::SingleSelect).cloned().collect())
        .unwrap_or_default();
    let options = (state.data)().map(|d| d.view.options.clone()).unwrap_or_default();

    rsx! {
        div { class: "kb-empty",
            h2 { "Choose what the columns are" }
            if selects.is_empty() {
                p { "A board puts a column for each choice of a single select field, like a deal's stage. This table has no single select field yet: add one with the + in the grid's header, then come back." }
            } else {
                p { "Stack the cards by:" }
                div { class: "kb-empty-list",
                    for f in selects {
                        button {
                            key: "{f.id}",
                            class: "pill-btn",
                            r#type: "button",
                            onclick: {
                                let options = options.clone();
                                move |_| state.set_options(ViewOptions { stack_field_id: Some(f.id.clone()), ..options.clone() })
                            },
                            "{f.name}"
                        }
                    }
                }
            }
        }
    }
}
