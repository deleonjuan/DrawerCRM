use dioxus::prelude::*;

use super::new_menu::NewMenu;
use super::node_tree::NodeTreeView;
use crate::components::ui::alert::{Alert, AlertDescription, AlertVariant};
use crate::modules::sidebar::hooks::use_node_tree;

/// "Tables" section: folders and tables of the current base, from the node tree.
#[component]
pub fn TablesSection() -> Element {
    let tree = use_node_tree();
    let mut menu_open = use_signal(|| false);

    rsx! {
        div { class: "sidebar-section-head",
            h6 { "Tables" }
            button {
                class: "sidebar-add",
                title: "New table or folder",
                onclick: move |_| menu_open.toggle(),
                icons::Plus { class: "sidebar-svg".to_string() }
            }
            if menu_open() {
                NewMenu { on_close: move |_| menu_open.set(false) }
            }
        }
        if let Some(err) = tree.error() {
            div { class: "mx-2 my-1 cursor-default", title: "Click to dismiss", onclick: move |_| tree.clear_error(),
                Alert { variant: AlertVariant::Destructive, class: "px-2 py-1.5",
                    AlertDescription { class: "text-xs", "{err}" }
                }
            }
        }
        NodeTreeView { nodes: tree.nodes() }
        // Drop here to move an item to the end of the root.
        div {
            class: "sidebar-drop-end",
            ondragover: |e| e.prevent_default(),
            ondrop: move |e| {
                e.prevent_default();
                tree.drop_on(None, None);
            },
        }
    }
}
