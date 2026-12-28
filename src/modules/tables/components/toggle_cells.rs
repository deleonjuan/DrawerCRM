use dioxus::prelude::*;

use super::cell::save_cell;
use crate::models::{CellValue, FieldDto};
use crate::modules::tables::hooks::use_table_state;

/// Click to toggle; there's no edit mode. Shows what the table holds, so a failed save just
/// leaves it as it was.
#[component]
pub fn CheckboxCell(table_id: String, record_id: String, field_id: String, value: CellValue) -> Element {
    let state = use_table_state();
    let checked = value.as_bool();
    rsx! {
        div { class: "grid-cell-wrap grid-cell-center",
            input {
                r#type: "checkbox",
                class: "grid-check",
                aria_label: "Checked",
                checked,
                onchange: move |e| {
                    let (t, r, f) = (table_id.clone(), record_id.clone(), field_id.clone());
                    state.spawn(async move {
                        save_cell(state, t, r, f, CellValue::Bool(e.checked())).await;
                    });
                },
            }
        }
    }
}

/// Clickable stars; clicking the current rating clears it.
#[component]
pub fn RatingCell(table_id: String, record_id: String, field: FieldDto, value: CellValue) -> Element {
    let state = use_table_state();
    let current = value.as_number().unwrap_or(0.0) as u8;
    rsx! {
        div { class: "grid-cell-wrap grid-rating",
            for n in 1..=field.rating_max() {
                button {
                    key: "{n}",
                    class: if n <= current { "grid-star grid-star-on" } else { "grid-star" },
                    aria_label: "Rate {n}",
                    onclick: {
                        let (t, r, f) = (table_id.clone(), record_id.clone(), field.id.clone());
                        move |_| {
                            let (t, r, f) = (t.clone(), r.clone(), f.clone());
                            let new = if n == current { 0 } else { n };
                            state.spawn(async move {
                                save_cell(state, t, r, f, CellValue::Number(f64::from(new))).await;
                            });
                        }
                    },
                    "★"
                }
            }
        }
    }
}
