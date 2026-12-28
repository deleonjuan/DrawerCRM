use dioxus::prelude::*;

use crate::modules::sidebar::constants::COLOR_ICON_PREFIX;
use crate::modules::sidebar::hooks::use_sidebar_selection;
use crate::modules::sidebar::types::SidebarEntry;

#[component]
pub fn SidebarItem(entry: SidebarEntry) -> Element {
    let mut selected = use_sidebar_selection();
    let id = entry.id;
    let is_selected = selected() == id;

    rsx! {
        Link {
            to: entry.route.clone(),
            class: if is_selected { "sidebar-item selected" } else { "sidebar-item" },
            active_class: "",
            onclick: move |_| selected.set(id),
            if entry.icon.starts_with(COLOR_ICON_PREFIX) {
                i { class: "sidebar-dot", background: entry.icon }
            } else {
                i { "{entry.icon}" }
            }
            "{entry.label}"
        }
    }
}
