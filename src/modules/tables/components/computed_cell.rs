use dioxus::prelude::*;

use crate::models::{CellValue, FieldDto};

fn show(v: &CellValue) -> String {
    match v {
        CellValue::Text(s) | CellValue::Date(s) => s.clone(),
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
