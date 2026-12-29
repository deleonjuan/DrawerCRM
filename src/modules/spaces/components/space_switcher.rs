use dioxus::prelude::*;

use crate::components::dropdown::{Dropdown, DropdownItem};
use crate::components::item_menu::ItemMenu;
use crate::models::{DeleteKind, SpaceDto};
use crate::routes::Route;

/// The space's name as the page title; a dropdown to switch spaces or create one.
#[component]
pub fn SpaceSwitcher(spaces: Vec<SpaceDto>, current: String, on_create: EventHandler, on_deleted: EventHandler) -> Element {
    let nav = navigator();
    let label = spaces.iter().find(|s| s.id == current).map(|s| s.name.clone()).unwrap_or_default();
    let (menu_id, menu_name) = (current.clone(), label.clone());
    let items = spaces.into_iter().map(|s| DropdownItem { id: s.id, label: s.name }).collect();

    rsx! {
        div { class: "space-switcher",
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
        ItemMenu { kind: DeleteKind::Space, id: menu_id, name: menu_name, on_deleted: move |_| on_deleted.call(()) }
        }
    }
}
