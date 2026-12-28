use dioxus::prelude::*;

use super::filter_draft::FilterDraft;
use super::filter_group_items::FilterGroupItems;
use crate::components::icon_button::IconButton;
use crate::components::popover::Popover;
use crate::models::{Conjunction, FilterGroup};
use crate::modules::tables::helpers::filter_tree;
use crate::modules::tables::hooks::use_table_state;

/// "Filter": conditions joined by all/any, plus condition groups one level deep (as in Teable).
#[component]
pub fn FilterMenu() -> Element {
    let state = use_table_state();
    let mut open = use_signal(|| false);
    let mut draft = use_signal(FilterGroup::default);
    let fd = use_context_provider(|| FilterDraft { draft, state });
    let Some(data) = (state.data)() else { return rsx! {} };

    let count = data.view.filter_count();
    let label = match count {
        0 => "Filter".to_string(),
        1 => "Filter (1 condition applied)".to_string(),
        n => format!("Filter ({n} conditions applied)"),
    };
    let saved = data.view.filter.clone();
    let first_field = data.table.fields.first().map(|f| f.id.clone()).unwrap_or_default();
    let first_field2 = first_field.clone();
    let empty = draft.read().items.is_empty();

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: "tb-menu tb-menu-wide",
            trigger: rsx! {
                IconButton {
                    icon: rsx! { icons::Filter { class: "icon-svg".to_string() } },
                    label,
                    active: count > 0,
                    badge: Some(count),
                    onclick: move |_| {
                        draft.set(saved.clone().unwrap_or_default());
                        open.toggle();
                    },
                }
            },
            if empty {
                p { class: "tb-empty", "No filter conditions are applied" }
            } else {
                div { class: "tb-filter-head",
                    "Match"
                    ConjunctionSelect { path: vec![], value: draft.read().conjunction }
                }
                FilterGroupItems { path: vec![] }
            }
            div { class: "tb-filter-actions",
                button {
                    class: "tb-footer-btn",
                    onclick: move |_| fd.edit(true, |g| filter_tree::add_condition(g, &[], &first_field)),
                    span { class: "tb-btn-icon", icons::Plus { class: "tb-svg".to_string() } }
                    "Add condition"
                }
                button {
                    class: "tb-footer-btn",
                    onclick: move |_| fd.edit(true, |g| filter_tree::add_group(g, &first_field2)),
                    span { class: "tb-btn-icon", icons::Plus { class: "tb-svg".to_string() } }
                    "Add condition group"
                }
            }
        }
    }
}

/// "all conditions" / "any condition" for the group at `path`.
#[component]
pub fn ConjunctionSelect(path: Vec<usize>, value: Conjunction) -> Element {
    let fd = use_context::<FilterDraft>();
    rsx! {
        select {
            class: "tb-select",
            aria_label: "Match all or any conditions",
            onchange: move |e| {
                if let Some(c) = Conjunction::parse(&e.value()) {
                    let path = path.clone();
                    fd.edit(true, |g| filter_tree::set_conjunction(g, &path, c));
                }
            },
            for c in Conjunction::ALL {
                option { value: c.as_str(), selected: c == value, "{c.label()}" }
            }
        }
    }
}
