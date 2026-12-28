use dioxus::prelude::*;

use crate::components::dropdown::{Dropdown, DropdownItem};
use crate::models::SpaceDto;
use crate::routes::Route;

/// The space's name as the page title; a dropdown to switch spaces or create one.
#[component]
pub fn SpaceSwitcher(spaces: Vec<SpaceDto>, current: String, on_create: EventHandler) -> Element {
    let nav = navigator();
    let label = spaces.iter().find(|s| s.id == current).map(|s| s.name.clone()).unwrap_or_default();
    let items = spaces.into_iter().map(|s| DropdownItem { id: s.id, label: s.name }).collect();

    rsx! {
        Dropdown {
            label,
            aria_label: "Switch space",
            items,
            selected: Some(current),
            class: "space-switcher-trigger",
            on_select: move |id: String| {
                nav.push(Route::SpacePage { space_id: id });
            },
            action_label: "Create a space",
            on_action: move |_| on_create.call(()),
        }
    }
}
