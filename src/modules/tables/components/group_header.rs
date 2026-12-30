use dioxus::prelude::*;

use crate::models::{display, CellValue, FieldDto};
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::create_record_with;

/// One group's header in the grid: chevron to fold it, the field and the value it groups by, the
/// number of records, and (on the innermost level) a "+" that adds a record with those values.
#[component]
pub fn GroupHeaderRow(
    group_key: String,
    depth: usize,
    field: FieldDto,
    value: CellValue,
    count: usize,
    collapsed: bool,
    path: Vec<(String, CellValue)>,
    last_level: bool,
    cols: usize,
    table_id: String,
) -> Element {
    let state = use_table_state();
    let key = group_key.clone();
    let indent = 12 + depth * 22;

    rsx! {
        tr { class: "tg-group-row",
            td { colspan: "{cols}",
                // Sticky, so the label stays in view while the grid scrolls sideways.
                div { class: "tg-group", style: "padding-left: {indent}px",
                    button {
                        class: "tg-group-toggle",
                        r#type: "button",
                        aria_expanded: "{!collapsed}",
                        aria_label: if collapsed { "Expand group" } else { "Collapse group" },
                        onclick: move |_| state.toggle_collapsed(&key),
                        if collapsed {
                            icons::ChevronRight { class: "icon-svg".to_string() }
                        } else {
                            icons::ChevronDown { class: "icon-svg".to_string() }
                        }
                    }
                    span { class: "tg-group-field", "{field.name}" }
                    GroupValue { field: field.clone(), value }
                    span { class: "tg-group-count", "{count}" }
                    if last_level {
                        button {
                            class: "tg-group-add",
                            r#type: "button",
                            title: "Add a record to this group",
                            aria_label: "Add a record to this group",
                            onclick: move |_| {
                                // The group's own values, so the new record lands in it.
                                let cells: Vec<(String, CellValue)> = path.iter().filter(|(_, v)| *v != CellValue::Null).cloned().collect();
                                let t = table_id.clone();
                                state.spawn(async move {
                                    match create_record_with(t, cells).await {
                                        Ok(_) => state.reload(),
                                        Err(e) => state.report(e),
                                    }
                                });
                            },
                            icons::Plus { class: "icon-svg".to_string() }
                        }
                    }
                }
            }
        }
    }
}

/// The value a group is for: chips for selects, titles for links, "(Empty)" for nothing.
#[component]
fn GroupValue(field: FieldDto, value: CellValue) -> Element {
    match &value {
        CellValue::Select(ids) => rsx! {
            span { class: "tg-group-value",
                for c in field.choices().iter().filter(|c| ids.contains(&c.id)) {
                    span { key: "{c.id}", class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                }
            }
        },
        v => match display(&field, v) {
            Some(text) => rsx! { span { class: "tg-group-value", "{text}" } },
            None => rsx! { span { class: "tg-group-value tg-group-empty", "(Empty)" } },
        },
    }
}
