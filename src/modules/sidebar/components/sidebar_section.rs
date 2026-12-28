use dioxus::prelude::*;

use super::SidebarItem;
use crate::modules::sidebar::types::SidebarSection;

#[component]
pub fn SidebarSectionView(section: SidebarSection) -> Element {
    rsx! {
        if let Some(title) = section.title {
            h6 { "{title}" }
        }
        for entry in section.entries {
            SidebarItem { key: "{entry.id}", entry }
        }
    }
}
