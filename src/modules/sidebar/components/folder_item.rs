use dioxus::prelude::*;

use super::table_item::TableItem;
use crate::components::inline_edit::EditableText;
use crate::components::item_menu::ItemMenu;
use crate::models::{DeleteKind, NodeDto};
use crate::modules::sidebar::hooks::{use_node_tree, Dragged};

#[component]
pub fn FolderItem(node: NodeDto) -> Element {
    let mut tree = use_node_tree();
    let mut open = use_signal(|| true);
    let mut drop_over = use_signal(|| false);
    // Only the first render of a folder just created starts in rename mode, not every later mount.
    let created_id = node.id.clone();
    let start_editing = use_hook(|| tree.just_created.peek().as_deref() == Some(created_id.as_str()));
    use_effect(move || {
        if start_editing {
            tree.just_created.set(None);
        }
    });
    let rename_request = use_signal(|| false);

    let id = node.id.clone();
    let drag_id = node.id.clone();
    let add_id = node.id.clone();
    let rename_node = node.clone();
    let (menu_id, menu_name) = (node.resource_id.clone(), node.name.clone());

    rsx! {
        div {
            class: if drop_over() { "sidebar-item folder drop-over" } else { "sidebar-item folder" },
            draggable: "true",
            ondragstart: move |_| tree.dragging.set(Some(Dragged { node_id: drag_id.clone(), is_folder: true })),
            ondragover: move |e| {
                e.prevent_default();
                drop_over.set(true);
            },
            ondragleave: move |_| drop_over.set(false),
            ondrop: move |e| {
                e.prevent_default();
                drop_over.set(false);
                let folder_dragged = tree.dragging.peek().as_ref().is_some_and(|d| d.is_folder);
                if folder_dragged {
                    // Folder onto folder: reorder at the root, before this one.
                    tree.drop_on(None, Some(id.clone()));
                } else {
                    open.set(true);
                    tree.drop_on(Some(id.clone()), None);
                }
            },
            onclick: move |_| open.toggle(),
            // The icon shows whether the folder is open; clicking the row toggles it.
            span { class: "sidebar-icon",
                if open() {
                    icons::FolderOpen { class: "sidebar-svg".to_string() }
                } else {
                    icons::Folder { class: "sidebar-svg".to_string() }
                }
            }
            EditableText {
                value: node.name.clone(),
                start_editing,
                edit_request: rename_request,
                on_commit: move |name| tree.rename(rename_node.clone(), name),
            }
            button {
                class: "sidebar-add",
                title: "New table in this folder",
                onclick: move |e| {
                    e.stop_propagation();
                    open.set(true);
                    tree.new_table(Some(add_id.clone()));
                },
                icons::Plus { class: "sidebar-svg".to_string() }
            }
            ItemMenu {
                kind: DeleteKind::Folder,
                id: menu_id,
                name: menu_name,
                class: "after-add",
                on_rename: move |_| {
                    let mut r = rename_request;
                    r.set(true);
                },
                on_deleted: move |_| tree.reload(),
            }
        }
        if open() {
            for child in node.children.clone() {
                TableItem { key: "{child.id}", node: child, nested: true }
            }
        }
    }
}
