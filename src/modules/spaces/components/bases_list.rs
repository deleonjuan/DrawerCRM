use dioxus::prelude::*;

use crate::models::BaseListItem;
use crate::routes::Route;
use crate::utils::relative_time::ago;

/// The space's bases (Teable's project list): name, created, last opened. A row opens its base.
#[component]
pub fn BasesList(items: Vec<BaseListItem>) -> Element {
    let nav = navigator();
    if items.is_empty() {
        return rsx! {
            div { class: "empty-state",
                span { class: "empty-state-icon", icons::LayoutGrid { class: "icon-svg".to_string() } }
                h2 { "No bases yet" }
                p { class: "empty-state-text", "A base holds your tables. Create one with “New base”." }
            }
        };
    }

    rsx! {
        table { class: "bases-list",
            thead {
                tr {
                    th { scope: "col", "All bases" }
                    th { scope: "col", class: "bases-col-time", "Created" }
                    th { scope: "col", class: "bases-col-time", "Last opened" }
                }
            }
            tbody {
                for item in items {
                    tr {
                        key: "{item.base.id}",
                        class: "bases-row",
                        tabindex: "0",
                        onclick: {
                            let id = item.base.id.clone();
                            move |_| {
                                nav.push(Route::BaseHome { base_id: id.clone() });
                            }
                        },
                        onkeydown: {
                            let id = item.base.id.clone();
                            move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    nav.push(Route::BaseHome { base_id: id.clone() });
                                }
                            }
                        },
                        td {
                            span { class: "bases-name",
                                span { class: "bases-icon", icons::LayoutGrid { class: "icon-svg".to_string() } }
                                "{item.base.name}"
                            }
                        }
                        td { class: "bases-col-time", "{ago(item.created_ago_secs)}" }
                        td { class: "bases-col-time",
                            {item.opened_ago_secs.map(ago).unwrap_or_else(|| "Never".to_string())}
                        }
                    }
                }
            }
        }
    }
}
