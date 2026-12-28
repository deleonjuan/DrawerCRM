use std::rc::Rc;

use dioxus::prelude::*;

use crate::components::icon_button::IconButton;
use crate::modules::tables::hooks::use_table_state;

/// Search rows. On large windows (≥ 1024px) the field is always shown; on smaller ones only the
/// icon is, and clicking it opens the field and focuses it. Escape clears and closes it.
#[component]
pub fn TableSearch() -> Element {
    let state = use_table_state();
    let mut expanded = use_signal(|| false);
    let mut input = use_signal(|| None::<Rc<MountedData>>);
    let text = state.search;

    // Focus after the field is shown (effects run after the render that shows it).
    use_effect(move || {
        if expanded() {
            if let Some(el) = input() {
                spawn(async move {
                    let _ = el.set_focus(true).await;
                });
            }
        }
    });

    rsx! {
        div { class: if expanded() { "hdr-search expanded" } else { "hdr-search" }, role: "search",
            IconButton {
                icon: rsx! { icons::Search { class: "icon-svg".to_string() } },
                label: "Search records",
                active: !text().trim().is_empty(),
                onclick: move |_| {
                    // Already open (or always shown on large windows): just focus the field.
                    if expanded() {
                        if let Some(el) = input() {
                            spawn(async move {
                                let _ = el.set_focus(true).await;
                            });
                        }
                    }
                    expanded.set(true);
                },
            }
            input {
                class: "hdr-search-input",
                r#type: "search",
                placeholder: "Search",
                aria_label: "Search records",
                value: "{text}",
                onmounted: move |e| input.set(Some(e.data())),
                onfocus: move |_| expanded.set(true),
                oninput: move |e| state.set_search(e.value()),
                onblur: move |_| {
                    if text().trim().is_empty() {
                        expanded.set(false);
                    }
                },
                onkeydown: move |e| {
                    if e.key() == Key::Escape {
                        state.set_search(String::new());
                        expanded.set(false);
                    }
                },
            }
        }
    }
}
