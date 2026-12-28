//! Server functions for the base and its sidebar tree (folders + table nodes).
use dioxus::prelude::*;

use crate::models::NodeDto;

#[get("/api/base/{base_id}/node/tree")]
pub async fn get_node_tree(base_id: String) -> Result<Vec<NodeDto>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::node_service::tree(c, &base_id)).await
}

#[post("/api/base/{base_id}/folder")]
pub async fn create_folder(base_id: String, name: Option<String>) -> Result<NodeDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::node_service::create_folder(c, &base_id, name)).await
}

#[put("/api/folder/{folder_id}/name")]
pub async fn rename_folder(folder_id: String, name: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::node_service::rename_folder(c, &folder_id, &name)).await
}

/// `parent_id` None = root; `before_id` None = last.
#[put("/api/node/{node_id}/move")]
pub async fn move_node(node_id: String, parent_id: Option<String>, before_id: Option<String>) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::node_service::move_node(c, &node_id, parent_id.as_deref(), before_id.as_deref())
    })
    .await
}
