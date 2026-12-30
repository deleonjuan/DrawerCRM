use dioxus::prelude::*;

use super::menu_search::MenuSearch;
use crate::components::icon_button::IconButton;
use crate::components::popover::Popover;
use crate::models::{GroupItem, SortOrder};
use crate::modules::tables::helpers::field_type_glyph;
use crate::modules::tables::hooks::use_table_state;

/// "Group": pick a field to start; then one row per level (field, order, delete), up to 3, and
/// "Add another group"; Collapse all / Expand all fold the groups in the grid. Changes apply at once.
#[component]
pub fn GroupMenu() -> Element {
    let state = use_table_state();
    let mut open = use_signal(|| false);
    let query = use_signal(String::new);
    let Some(data) = (state.data)() else { return rsx! {} };

    let group = data.view.group.clone();
    let fields: Vec<_> = data.table.fields.iter().filter(|f| f.field_type.is_groupable()).cloned().collect();
    let label = match group.len() {
        0 => "Group".to_string(),
        1 => "Group (by 1 field)".to_string(),
        n => format!("Group (by {n} fields)"),
    };
    let q = query().trim().to_lowercase();
    let unused: Vec<_> = fields.iter().filter(|f| !group.iter().any(|s| s.field_id == f.id)).cloned().collect();
    let matches: Vec<_> = fields.iter().filter(|f| f.name.to_lowercase().contains(&q)).cloned().collect();

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: if group.is_empty() { "tb-menu" } else { "tb-menu tb-menu-wide" },
            trigger: rsx! {
                IconButton {
                    icon: rsx! { icons::Group { class: "icon-svg".to_string() } },
                    label,
                    active: !group.is_empty(),
                    badge: Some(group.len()),
                    onclick: move |_| open.toggle(),
                }
            },
            h4 { class: "tb-menu-title", "Group by" }
            if group.is_empty() {
                MenuSearch { value: query, placeholder: "Search fields" }
                ul { class: "tb-list",
                    for f in matches {
                        li { key: "{f.id}",
                            button {
                                class: "tb-option",
                                onclick: {
                                    let id = f.id.clone();
                                    move |_| {
                                        let item = GroupItem { field_id: id.clone(), order: SortOrder::Asc };
                                        state.set_group(vec![item])
                                    }
                                },
                                span { class: "tg-type", {field_type_glyph(f.field_type)} }
                                "{f.name}"
                            }
                        }
                    }
                }
            } else {
                for (i, item) in group.iter().cloned().enumerate() {
                    div { key: "{item.field_id}", class: "tb-condition",
                        select {
                            class: "tb-select tb-grow",
                            aria_label: "Group field",
                            onchange: {
                                let group = group.clone();
                                move |e: Event<FormData>| {
                                    let mut next = group.clone();
                                    next[i].field_id = e.value();
                                    state.set_group(next)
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
                            aria_label: "Group direction",
                            onchange: {
                                let group = group.clone();
                                move |e: Event<FormData>| {
                                    let mut next = group.clone();
                                    next[i].order = SortOrder::parse(&e.value()).unwrap_or(SortOrder::Asc);
                                    state.set_group(next)
                                }
                            },
                            {
                                let ft = fields.iter().find(|f| f.id == item.field_id).map(|f| f.field_type);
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
                            title: "Remove group",
                            aria_label: "Remove group",
                            onclick: {
                                let group = group.clone();
                                move |_| {
                                    let mut next = group.clone();
                                    next.remove(i);
                                    state.set_group(next)
                                }
                            },
                            icons::Trash2 { class: "tb-svg".to_string() }
                        }
                    }
                }
                if !unused.is_empty() && group.len() < crate::models::MAX_GROUP_LEVELS {
                    select {
                        class: "tb-select tb-add-sort",
                        aria_label: "Add another group",
                        onchange: {
                            let group = group.clone();
                            move |e: Event<FormData>| {
                                let id = e.value();
                                let mut next = group.clone();
                                next.push(GroupItem { field_id: id.clone(), order: SortOrder::Asc });
                                if !id.is_empty() {
                                    state.set_group(next);
                                }
                            }
                        },
                        option { value: "", selected: true, "+ Add another group" }
                        for f in unused.iter().cloned() {
                            option { key: "{f.id}", value: "{f.id}", "{field_type_glyph(f.field_type)}  {f.name}" }
                        }
                    }
                }
            }
            if !group.is_empty() {
                div { class: "tb-filter-actions",
                    button { class: "tb-footer-btn", onclick: move |_| state.collapse_all(true), "Collapse all" }
                    button { class: "tb-footer-btn", onclick: move |_| state.collapse_all(false), "Expand all" }
                }
            }
        }
    }
}
