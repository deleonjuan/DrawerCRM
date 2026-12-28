use dioxus::prelude::*;

use super::components::{SidebarSectionView, TablesSection};
use super::constants::SIDEBAR_WIDTH_PX;
use super::registry::sidebar_registry;
use crate::modules::bases::BaseSwitcher;
use crate::utils::window::drag_window;

#[component]
pub fn Sidebar() -> Element {
    let sections = use_hook(sidebar_registry);

    rsx! {
        nav { id: "sidebar", style: "flex: 0 0 {SIDEBAR_WIDTH_PX}px",
            // Space for the traffic lights; doubles as a drag handle.
            div { class: "sidebar-drag", onmousedown: |_| drag_window() }
            BaseSwitcher {}
            for section in sections {
                SidebarSectionView { section }
            }
            TablesSection {}
        }
    }
}
