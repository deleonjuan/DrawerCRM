use dioxus::prelude::*;

use super::components::{SidebarSectionView, TablesSection};
use super::constants::SIDEBAR_WIDTH_PX;
use super::registry::sidebar_registry;
use crate::modules::bases::BaseSwitcher;
use crate::routes::Route;
use crate::utils::window::drag_window;

#[component]
pub fn Sidebar() -> Element {
    let sections = use_hook(sidebar_registry);
    let route = use_route::<Route>();
    let base_id = route.base_id().map(String::from);

    rsx! {
        nav { id: "sidebar", style: "flex: 0 0 {SIDEBAR_WIDTH_PX}px",
            // Space for the traffic lights; doubles as a drag handle.
            div { class: "sidebar-drag", onmousedown: |_| drag_window() }
            BaseSwitcher {}
            for section in sections {
                SidebarSectionView { section }
            }
            TablesSection {}
            if let Some(base_id) = base_id {
                Link {
                    to: Route::BaseTrash { base_id },
                    class: if matches!(route, Route::BaseTrash { .. }) { "sidebar-item sidebar-trash selected" } else { "sidebar-item sidebar-trash" },
                    active_class: "",
                    span { class: "sidebar-icon", icons::Trash2 { class: "sidebar-svg".to_string() } }
                    "Trash"
                }
            }
        }
    }
}
