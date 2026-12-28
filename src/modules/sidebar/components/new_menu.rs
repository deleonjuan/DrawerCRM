use dioxus::prelude::*;

use crate::modules::sidebar::hooks::use_node_tree;

#[component]
pub fn NewMenu(on_close: EventHandler) -> Element {
    let tree = use_node_tree();

    rsx! {
        div { class: "new-menu",
            button {
                onclick: move |_| {
                    on_close.call(());
                    tree.new_table(None);
                },
                span { class: "sidebar-icon", icons::Table2 { class: "sidebar-svg".to_string() } }
                "New table"
            }
            button {
                onclick: move |_| {
                    on_close.call(());
                    tree.new_folder();
                },
                span { class: "sidebar-icon", icons::Folder { class: "sidebar-svg".to_string() } }
                "New folder"
            }
        }
    }
}
