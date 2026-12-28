use dioxus::prelude::*;

use super::menu_search::MenuSearch;
use crate::components::icon_button::IconButton;
use crate::components::popover::Popover;
use crate::models::{SortItem, SortOrder};
use crate::modules::tables::helpers::field_type_glyph;
use crate::modules::tables::hooks::use_table_state;

/// "Sort": pick a field to start; then one row per sort level (field, A → Z / Z → A, delete)
/// and "Add another sort" for fields not used yet. Changes apply immediately.
#[component]
pub fn SortMenu() -> Element {
    let state = use_table_state();
    let mut open = use_signal(|| false);
    let query = use_signal(String::new);
    let Some(data) = (state.data)() else { return rsx! {} };

    let sort = data.view.sort.clone();
    let fields = data.table.fields.clone();
    let label = match sort.len() {
        0 => "Sort".to_string(),
        1 => "Sort (by 1 field)".to_string(),
        n => format!("Sort (by {n} fields)"),
    };
    let q = query().trim().to_lowercase();
    let unused: Vec<_> = fields.iter().filter(|f| !sort.iter().any(|s| s.field_id == f.id)).cloned().collect();
    let matches: Vec<_> = fields.iter().filter(|f| f.name.to_lowercase().contains(&q)).cloned().collect();

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: if sort.is_empty() { "tb-menu" } else { "tb-menu tb-menu-wide" },
            trigger: rsx! {
                IconButton {
                    icon: rsx! { icons::ArrowUpDown { class: "icon-svg".to_string() } },
                    label,
                    active: !sort.is_empty(),
                    badge: Some(sort.len()),
                    onclick: move |_| open.toggle(),
                }
            },
            h4 { class: "tb-menu-title", "Sort by" }
            if sort.is_empty() {
                MenuSearch { value: query, placeholder: "Search fields" }
                ul { class: "tb-list",
                    for f in matches {
                        li { key: "{f.id}",
                            button {
                                class: "tb-option",
                                onclick: {
                                    let id = f.id.clone();
                                    move |_| {
                                        let item = SortItem { field_id: id.clone(), order: SortOrder::Asc };
                                        state.set_sort(vec![item])
                                    }
                                },
                                span { class: "tg-type", {field_type_glyph(f.field_type)} }
                                "{f.name}"
                            }
                        }
                    }
                }
            } else {
                for (i, item) in sort.iter().cloned().enumerate() {
                    div { key: "{item.field_id}", class: "tb-condition",
                        select {
                            class: "tb-select tb-grow",
                            aria_label: "Sort field",
                            onchange: {
                                let sort = sort.clone();
                                move |e: Event<FormData>| {
                                    let mut next = sort.clone();
                                    next[i].field_id = e.value();
                                    state.set_sort(next)
                                }
                            },
                            for f in fields.iter().filter(|f| f.id == item.field_id || unused.iter().any(|u| u.id == f.id)).cloned() {
                                option { key: "{f.id}", value: "{f.id}", selected: f.id == item.field_id,
                                    "{field_type_glyph(f.field_type)}  {f.name}"
                                }
                            }
                        }
                        select {
                            class: "tb-select",
                            aria_label: "Sort direction",
                            onchange: {
                                let sort = sort.clone();
                                move |e: Event<FormData>| {
                                    let mut next = sort.clone();
                                    next[i].order = SortOrder::parse(&e.value()).unwrap_or(SortOrder::Asc);
                                    state.set_sort(next)
                                }
                            },
                            {
                                let ft = fields.iter().find(|f| f.id == item.field_id).map(|f| f.filter_type());
                                rsx! {
                                    for order in [SortOrder::Asc, SortOrder::Desc] {
                                        option { value: order.as_str(), selected: order == item.order,
                                            {ft.map(|t| order.label(t)).unwrap_or(order.as_str())}
                                        }
                                    }
                                }
                            }
                        }
                        button {
                            class: "tb-icon-btn",
                            title: "Remove sort",
                            aria_label: "Remove sort",
                            onclick: {
                                let sort = sort.clone();
                                move |_| {
                                    let mut next = sort.clone();
                                    next.remove(i);
                                    state.set_sort(next)
                                }
                            },
                            icons::Trash2 { class: "tb-svg".to_string() }
                        }
                    }
                }
                if !unused.is_empty() {
                    select {
                        class: "tb-select tb-add-sort",
                        aria_label: "Add another sort",
                        onchange: {
                            let sort = sort.clone();
                            move |e: Event<FormData>| {
                                let id = e.value();
                                let mut next = sort.clone();
                                next.push(SortItem { field_id: id.clone(), order: SortOrder::Asc });
                                if !id.is_empty() {
                                    state.set_sort(next);
                                }
                            }
                        },
                        option { value: "", selected: true, "+ Add another sort" }
                        for f in unused.iter().cloned() {
                            option { key: "{f.id}", value: "{f.id}", "{field_type_glyph(f.field_type)}  {f.name}" }
                        }
                    }
                }
            }
        }
    }
}
