use dioxus::prelude::*;

use crate::components::dropdown::{Dropdown, DropdownItem};
use crate::modules::bases::queries::list_bases;
use crate::modules::bases::use_current_base;
use crate::routes::Route;

/// Top of the sidebar: `<<` back to the space's Bases screen, and a dropdown of that space's bases.
#[component]
pub fn BaseSwitcher() -> Element {
    let current = use_current_base();
    let nav = navigator();
    let bases = use_resource(move || {
        let space_id = current.get().map(|b| b.space_id);
        async move {
            match space_id {
                Some(id) => list_bases(id).await.unwrap_or_default(),
                None => Vec::new(),
            }
        }
    });
    let Some(base) = current.get() else { return rsx! { div { class: "base-switcher" } } };
    let items: Vec<DropdownItem> = bases
        .read()
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|i| DropdownItem { id: i.base.id, label: i.base.name })
        .collect();
    let space_id = base.space_id.clone();

    rsx! {
        div { class: "base-switcher",
            button {
                class: "base-back",
                title: "All bases",
                aria_label: "Back to all bases",
                onclick: move |_| {
                    nav.push(Route::SpacePage { space_id: space_id.clone() });
                },
                icons::ChevronsLeft { class: "icon-svg".to_string() }
            }
            Dropdown {
                label: base.name.clone(),
                aria_label: "Switch base",
                items,
                selected: Some(base.id.clone()),
                class: "base-switcher-trigger",
                on_select: move |id: String| {
                    nav.push(Route::BaseHome { base_id: id });
                },
            }
        }
    }
}
