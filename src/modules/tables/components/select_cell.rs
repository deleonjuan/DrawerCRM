use dioxus::prelude::*;

use super::cell::save_cell;
use super::grid_cursor::Move;
use crate::components::popover::Popover;
use crate::models::{CellValue, FieldDto, FieldType};
use crate::modules::tables::hooks::use_table_state;

/// Single and multiple select: chips in the cell, a popover with the choices to change them.
/// A single select closes after a pick and clears when its current choice is picked again.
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
    let multi = field.field_type == FieldType::MultipleSelect;
    let selected = value.as_select().to_vec();
    let chosen: Vec<_> = field.choices().iter().filter(|c| selected.contains(&c.id)).cloned().collect();

    rsx! {
        Popover {
            // Opened with the mouse, or with Enter / Space on the active cell.
            open: open() || editing,
            on_close: move |_| {
                open.set(false);
                if editing {
                    on_done.call(Move::Stay);
                }
            },
            class: "tg-choices",
            trigger: rsx! {
                button { class: "grid-cell grid-chips", aria_label: "Choose", onclick: move |_| open.toggle(),
                    for c in chosen {
                        span { key: "{c.id}", class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                    }
                }
            },
            if field.choices().is_empty() {
                p { class: "tg-choices-empty", "No choices" }
            }
            for c in field.choices().iter().cloned() {
                button {
                    key: "{c.id}",
                    class: "tb-option",
                    onclick: {
                        let (t, r, f, id) = (table_id.clone(), record_id.clone(), field.id.clone(), c.id.clone());
                        let selected = selected.clone();
                        move |_| {
                            let mut next = selected.clone();
                            if let Some(i) = next.iter().position(|s| *s == id) {
                                next.remove(i);
                            } else if multi {
                                next.push(id.clone());
                            } else {
                                next = vec![id.clone()];
                            }
                            if !multi {
                                open.set(false);
                                if editing {
                                    on_done.call(Move::Stay);
                                }
                            }
                            let (t, r, f) = (t.clone(), r.clone(), f.clone());
                            state.spawn(async move {
                                save_cell(state, t, r, f, CellValue::Select(next)).await;
                            });
                        }
                    },
                    if multi {
                        input { r#type: "checkbox", checked: selected.contains(&c.id), tabindex: "-1" }
                    }
                    span { class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                }
            }
        }
    }
}
