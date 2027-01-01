use dioxus::prelude::*;

use crate::components::inline_edit::EditableText;
use crate::components::item_menu::ItemMenu;
use crate::components::toast::use_toasts;
use crate::models::{DeleteKind, NodeDto};
use crate::modules::tables::PENDING_IMPORT;
use crate::modules::tables::queries::{export_csv, get_last_view};
use crate::utils::today::today;
use crate::modules::sidebar::hooks::{use_node_tree, Dragged};
use crate::routes::Route;

/// A table row. Clicking opens it; double-clicking the name renames it; it can be dragged into a
/// folder or before another table.
#[component]
pub fn TableItem(node: NodeDto, #[props(default)] nested: bool) -> Element {
    let mut tree = use_node_tree();
    let nav = navigator();
    let route = use_route::<Route>();
    let mut drop_over = use_signal(|| false);

    let table_id = node.resource_id.clone();
    let selected = matches!(&route, Route::TablePage { table_id: t, .. } | Route::TableViewPage { table_id: t, .. } if *t == table_id);
    // Only the first render of a table just created starts in rename mode, not every later mount.
    let start_editing = use_hook(|| tree.just_created.peek().as_deref() == Some(table_id.as_str()));
    use_effect(move || {
        if start_editing {
            tree.just_created.set(None);
        }
    });
    let rename_request = use_signal(|| false);
    let mut class = String::from("sidebar-item");
    if nested {
        class.push_str(" nested");
    }
    if selected {
        class.push_str(" selected");
    }
    if drop_over() {
        class.push_str(" drop-before");
    }

    let drag_id = node.id.clone();
    let drop_id = node.id.clone();
    let parent_id = node.parent_id.clone();
    let rename_node = node.clone();
    let base_for_delete = route.base_id().map(String::from);
    let (menu_id, menu_name, dup_id) = (node.resource_id.clone(), node.name.clone(), node.resource_id.clone());
    let (import_id, export_id, import_base) = (node.resource_id.clone(), node.resource_id.clone(), route.base_id().map(String::from));
    let toasts = use_toasts();

    rsx! {
        div {
            class,
            draggable: "true",
            ondragstart: move |_| tree.dragging.set(Some(Dragged { node_id: drag_id.clone(), is_folder: false })),
            ondragover: move |e| {
                e.prevent_default();
                drop_over.set(true);
            },
            ondragleave: move |_| drop_over.set(false),
            ondrop: move |e| {
                e.prevent_default();
                drop_over.set(false);
                tree.drop_on(parent_id.clone(), Some(drop_id.clone()));
            },
            onclick: move |_| {
                if let Some(base_id) = route.base_id() {
                    nav.push(Route::TablePage { base_id: base_id.to_string(), table_id: table_id.clone() });
                }
            },
            span { class: "sidebar-icon", icons::Table2 { class: "sidebar-svg".to_string() } }
            EditableText {
                value: node.name.clone(),
                start_editing,
                edit_request: rename_request,
                on_commit: move |name| tree.rename(rename_node.clone(), name),
            }
            ItemMenu {
                kind: DeleteKind::Table,
                id: menu_id,
                name: menu_name,
                on_rename: move |_| {
                    let mut r = rename_request;
                    r.set(true);
                },
                on_duplicate: move |_| tree.duplicate_table(dup_id.clone()),
                on_import: move |_| {
                    // The dialog lives on the table page (undo, reload), so open the table and ask it.
                    if let Some(base_id) = import_base.clone() {
                        *PENDING_IMPORT.write() = Some(import_id.clone());
                        nav.push(Route::TablePage { base_id, table_id: import_id.clone() });
                    }
                },
                on_export: move |_| {
                    let t = export_id.clone();
                    spawn(async move {
                        let saved = match get_last_view(t.clone()).await {
                            Ok(v) => export_csv(t, v.id, today().await).await,
                            Err(e) => Err(e),
                        };
                        match saved {
                            Ok(path) => toasts.show(format!("Saved to {path}"), None),
                            Err(e) => toasts.show(format!("Export failed: {e}"), None),
                        }
                    });
                },
                on_deleted: move |_| {
                    tree.reload();
                    // Leave the table if it was the one open.
                    if let (true, Some(base_id)) = (selected, base_for_delete.clone()) {
                        nav.push(Route::BaseHome { base_id });
                    }
                },
            }
        }
    }
}
