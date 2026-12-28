use dioxus::prelude::*;

use super::folder_item::FolderItem;
use super::table_item::TableItem;
use crate::models::NodeDto;

/// Root level of the tree, one item per row.
#[component]
pub fn NodeTreeView(nodes: Vec<NodeDto>) -> Element {
    rsx! {
        for node in nodes {
            if node.is_folder() {
                FolderItem { key: "{node.id}", node }
            } else {
                TableItem { key: "{node.id}", node }
            }
        }
    }
}
