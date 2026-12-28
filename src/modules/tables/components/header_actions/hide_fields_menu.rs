use dioxus::prelude::*;

use super::menu_search::MenuSearch;
use crate::components::icon_button::IconButton;
use crate::components::popover::Popover;
use crate::components::ui::switch::Switch;
use crate::modules::tables::helpers::field_type_glyph;
use crate::modules::tables::hooks::use_table_state;

/// "Hide fields": a switch per column (the primary one is always shown), search, show/hide all.
#[component]
pub fn HideFieldsMenu() -> Element {
    let state = use_table_state();
    let mut open = use_signal(|| false);
    let query = use_signal(String::new);
    let Some(data) = (state.data)() else { return rsx! {} };

    let hidden = data.view.hidden_count();
    let label = match hidden {
        0 => "Hide fields".to_string(),
        1 => "Hide fields (1 hidden)".to_string(),
        n => format!("Hide fields ({n} hidden)"),
    };
    let q = query().trim().to_lowercase();
    let rows: Vec<_> = data
        .table
        .fields
        .iter()
        .filter(|f| f.name.to_lowercase().contains(&q))
        .map(|f| (f.clone(), f.is_primary || !data.view.is_hidden(&f.id)))
        .collect();
    let hidden_ids: Vec<String> = data.table.fields.iter().filter(|f| data.view.is_hidden(&f.id)).map(|f| f.id.clone()).collect();
    let hideable_ids: Vec<String> = data.table.fields.iter().filter(|f| !f.is_primary).map(|f| f.id.clone()).collect();

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: "tb-menu",
            trigger: rsx! {
                IconButton {
                    icon: rsx! { icons::EyeOff { class: "icon-svg".to_string() } },
                    label,
                    active: hidden > 0,
                    badge: Some(hidden),
                    onclick: move |_| open.toggle(),
                }
            },
            MenuSearch { value: query, placeholder: "Search fields" }
            ul { class: "tb-list",
                for (field, visible) in rows {
                    li { key: "{field.id}", class: "tb-field-row",
                        Switch {
                            checked: visible,
                            disabled: field.is_primary,
                            aria_label: format!("Show {}", field.name),
                            on_change: {
                                let id = field.id.clone();
                                move |show: bool| {
                                    let id = id.clone();
                                    async move { state.set_hidden(vec![id], !show).await }
                                }
                            },
                        }
                        span { class: "tg-type", {field_type_glyph(field.field_type)} }
                        span { class: "tb-field-name", "{field.name}" }
                    }
                }
            }
            div { class: "tb-menu-footer",
                button {
                    class: "tb-footer-btn",
                    onclick: move |_| {
                        let ids = hidden_ids.clone();
                        async move { state.set_hidden(ids, false).await }
                    },
                    "Show all"
                }
                button {
                    class: "tb-footer-btn",
                    onclick: move |_| {
                        let ids = hideable_ids.clone();
                        async move { state.set_hidden(ids, true).await }
                    },
                    "Hide all"
                }
            }
        }
    }
}
