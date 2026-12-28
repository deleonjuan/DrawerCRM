use dioxus::prelude::*;

use super::filter_condition_row::FilterConditionRow;
use super::filter_draft::FilterDraft;
use super::filter_menu::ConjunctionSelect;
use crate::models::FilterItem;
use crate::modules::tables::helpers::filter_tree;

/// The conditions of the group at `path`; nested groups render in a box with their own
/// all/any choice, delete and "Add condition".
#[component]
pub fn FilterGroupItems(path: Vec<usize>) -> Element {
    let fd = use_context::<FilterDraft>();
    let items = fd.draft.read().clone();
    let Some(group) = filter_tree::group_ref(&items, &path) else { return rsx! {} };
    let first_field = fd
        .state
        .data
        .read()
        .as_ref()
        .and_then(|d| d.table.fields.first().map(|f| f.id.clone()))
        .unwrap_or_default();

    rsx! {
        for (i, item) in group.items.iter().cloned().enumerate() {
            match item {
                FilterItem::Condition(condition) => rsx! {
                    FilterConditionRow { key: "{i}", path: path.clone(), index: i, condition }
                },
                FilterItem::Group(inner) => {
                    let mut inner_path = path.clone();
                    inner_path.push(i);
                    let (p1, p2, p3) = (inner_path.clone(), path.clone(), inner_path.clone());
                    let field = first_field.clone();
                    rsx! {
                        div { key: "{i}", class: "tb-filter-group",
                            div { class: "tb-filter-head",
                                "Match"
                                ConjunctionSelect { path: p1, value: inner.conjunction }
                                span { class: "tb-spacer" }
                                button {
                                    class: "tb-icon-btn",
                                    title: "Delete group",
                                    aria_label: "Delete group",
                                    onclick: move |_| {
                                        let p = p2.clone();
                                        fd.edit(true, |g| filter_tree::remove(g, &p, i));
                                    },
                                    icons::Trash2 { class: "tb-svg".to_string() }
                                }
                            }
                            FilterGroupItems { path: inner_path }
                            button {
                                class: "tb-footer-btn tb-small",
                                onclick: move |_| {
                                    let p = p3.clone();
                                    let field = field.clone();
                                    fd.edit(true, |g| filter_tree::add_condition(g, &p, &field));
                                },
                                span { class: "tb-btn-icon", icons::Plus { class: "tb-svg".to_string() } }
                                "Add condition"
                            }
                        }
                    }
                }
            }
        }
    }
}
