use dioxus::prelude::*;

use super::cell::save_cell;
use super::grid_cursor::Move;
use crate::components::popover::Popover;
use crate::models::{CellValue, Choice, FieldDto, FieldType, FilterOperator};
use crate::modules::tables::helpers::filter_tree::with_choice;
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::add_choices;

/// One row of the picker: an existing choice, or a new one named after the search.
#[derive(Clone, PartialEq)]
enum Pick {
    Choice(Choice),
    Create(String),
}

/// Single and multiple select: chips in the cell, a popover to change them. The popover searches
/// the choices; a name that matches none can be created on the spot (Enter). ↑/↓ move, Enter
/// picks, Esc closes. A single select closes after a pick and clears when its current choice is
/// picked again. Right-clicking a chip filters the view by it.
#[component]
pub fn SelectCell(
    table_id: String,
    record_id: String,
    field: FieldDto,
    value: CellValue,
    #[props(default)] editing: bool,
    on_done: EventHandler<Move>,
) -> Element {
    let state = use_table_state();
    let mut open = use_signal(|| false);
    let mut query = use_signal(String::new);
    let mut highlight = use_signal(|| 0usize);
    // The chip that was right-clicked: the popover shows its filter actions instead of the list.
    let mut menu_for = use_signal(|| None::<Choice>);
    let mut busy = use_signal(|| false);
    let multi = field.field_type == FieldType::MultipleSelect;
    let selected = value.as_select().to_vec();
    let chosen: Vec<_> = field.choices().iter().filter(|c| selected.contains(&c.id)).cloned().collect();

    let q = query().trim().to_lowercase();
    let mut rows: Vec<Pick> =
        field.choices().iter().filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q)).cloned().map(Pick::Choice).collect();
    if !q.is_empty() && !field.choices().iter().any(|c| c.name.to_lowercase() == q) {
        rows.insert(0, Pick::Create(query().trim().to_string()));
    }
    let hi = highlight().min(rows.len().saturating_sub(1));

    let close = use_callback(move |_: ()| {
        open.set(false);
        menu_for.set(None);
        query.set(String::new());
        highlight.set(0);
        if editing {
            on_done.call(Move::Stay);
        }
    });

    // Toggle choice `id` in the cell and save it.
    let pick = use_callback({
        let (t, r, f) = (table_id.clone(), record_id.clone(), field.id.clone());
        let selected = selected.clone();
        move |id: String| {
            let mut next = selected.clone();
            if let Some(i) = next.iter().position(|s| *s == id) {
                next.remove(i);
            } else if multi {
                next.push(id);
            } else {
                next = vec![id];
            }
            if !multi {
                close.call(());
            }
            let (t, r, f) = (t.clone(), r.clone(), f.clone());
            state.spawn(async move {
                save_cell(state, t, r, f, CellValue::Select(next)).await;
            });
        }
    });

    // Add a choice named `name`, then pick it.
    let create = use_callback({
        let field_id = field.id.clone();
        move |name: String| {
            if busy() {
                return;
            }
            busy.set(true);
            let field_id = field_id.clone();
            state.spawn(async move {
                match add_choices(field_id, vec![name.clone()]).await {
                    Ok(f) => {
                        let id = f.choices().iter().find(|c| c.name.eq_ignore_ascii_case(name.trim())).map(|c| c.id.clone());
                        state.replace_field(f);
                        query.set(String::new());
                        if let Some(id) = id {
                            pick.call(id);
                        }
                    }
                    Err(e) => state.report(e),
                }
                busy.set(false);
            });
        }
    });

    let choose = move |p: Pick| match p {
        Pick::Choice(c) => pick.call(c.id),
        Pick::Create(name) => create.call(name),
    };

    let filter_by = {
        let field_id = field.id.clone();
        move |choice_id: String, only: bool| {
            let op = if multi { FilterOperator::HasAnyOf } else { FilterOperator::IsAnyOf };
            let current = state.data.peek().as_ref().and_then(|d| d.view.filter.clone());
            state.set_filter(Some(with_choice(current.as_ref(), &field_id, op, &choice_id, only)));
            close.call(());
        }
    };

    rsx! {
        Popover {
            // Opened with the mouse, or with Enter / Space on the active cell.
            open: open() || editing || menu_for().is_some(),
            on_close: move |_| close.call(()),
            class: "tg-choices",
            trigger: rsx! {
                button { class: "grid-cell grid-chips", aria_label: "Choose", onclick: move |_| open.toggle(),
                    for c in chosen {
                        span {
                            key: "{c.id}",
                            class: "tg-chip tg-chip-{c.color}",
                            title: "Right-click to filter by “{c.name}”",
                            oncontextmenu: {
                                let c = c.clone();
                                move |e: Event<MouseData>| {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    menu_for.set(Some(c.clone()));
                                }
                            },
                            "{c.name}"
                        }
                    }
                }
            },
            if let Some(c) = menu_for() {
                div { class: "tg-choice-menu",
                    span { class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                    button {
                        class: "tb-option",
                        onclick: {
                            let (id, f) = (c.id.clone(), filter_by.clone());
                            move |_| f(id.clone(), false)
                        },
                        "Filter by this"
                    }
                    button {
                        class: "tb-option",
                        onclick: {
                            let (id, f) = (c.id.clone(), filter_by.clone());
                            move |_| f(id.clone(), true)
                        },
                        "Only this (replace this field's filters)"
                    }
                }
            } else {
                div {
                    onkeydown: {
                        let rows = rows.clone();
                        move |e: Event<KeyboardData>| match e.key() {
                            Key::ArrowDown => {
                                e.prevent_default();
                                highlight.set((hi + 1).min(rows.len().saturating_sub(1)));
                            }
                            Key::ArrowUp => {
                                e.prevent_default();
                                highlight.set(hi.saturating_sub(1));
                            }
                            Key::Enter => {
                                e.prevent_default();
                                if let Some(p) = rows.get(hi) {
                                    choose(p.clone());
                                }
                            }
                            _ => {}
                        }
                    },
                    label { class: "tb-search",
                        span { class: "tb-btn-icon", icons::Search { class: "tb-svg".to_string() } }
                        input {
                            r#type: "search",
                            placeholder: "Find or create",
                            aria_label: "Find or create a choice",
                            value: "{query}",
                            onmounted: move |e| async move {
                                let _ = e.set_focus(true).await;
                            },
                            oninput: move |e| {
                                query.set(e.value());
                                highlight.set(0);
                            },
                        }
                    }
                    if rows.is_empty() {
                        p { class: "tg-choices-empty", "No choices yet: type a name to create one" }
                    }
                    for (i, p) in rows.iter().cloned().enumerate() {
                        button {
                            key: "{i}",
                            class: if i == hi { "tb-option is-active" } else { "tb-option" },
                            onmouseenter: move |_| highlight.set(i),
                            onclick: {
                                let p = p.clone();
                                move |_| choose(p.clone())
                            },
                            match p.clone() {
                                Pick::Create(name) => rsx! {
                                    span { class: "tg-choice-create", "Create “{name}”" }
                                },
                                Pick::Choice(c) => rsx! {
                                    if multi {
                                        input { r#type: "checkbox", checked: selected.contains(&c.id), tabindex: "-1" }
                                    }
                                    span { class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                                    if !multi && selected.contains(&c.id) {
                                        span { class: "tg-choice-check", aria_label: "Current", "✓" }
                                    }
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}
