use dioxus::prelude::*;

use crate::models::{CellValue, FieldDto};

fn show(v: &CellValue) -> String {
    match v {
        CellValue::Text(s) => s.clone(),
        // ponytail: shown in UTC as written (2024-05-01 10:30); convert to local time when a date format option exists.
        CellValue::Date(s) => s.replace('T', " ").chars().take(16).collect(),
        CellValue::Number(n) => n.to_string(),
        CellValue::Bool(b) => if *b { "✓" } else { "✗" }.into(),
        _ => String::new(),
    }
}

/// Lookup and rollup: read-only. A lookup shows one chip per linked record; a rollup its value.
#[component]
pub fn ComputedCell(field: FieldDto, value: CellValue) -> Element {
    rsx! {
        div { class: "grid-cell grid-chips grid-readonly", aria_readonly: "true",
            match &value {
                CellValue::Array(items) => rsx! {
                    for (i, v) in items.iter().enumerate() {
                        span { key: "{i}", class: "tg-chip tg-chip-gray", "{show(v)}" }
                    }
                },
                CellValue::Number(n) => rsx! { "{field.format_number(*n)}" },
                v => rsx! { "{show(v)}" },
            }
        }
    }
}
