use dioxus::prelude::*;

use crate::models::TableDto;

/// `parent_id` is a folder node id, or None for the root.
#[post("/api/base/{base_id}/table")]
pub async fn create_table(base_id: String, parent_id: Option<String>, name: Option<String>) -> Result<TableDto, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::table_service::create_table(c, &base_id, parent_id.as_deref(), name)
    })
    .await
}

#[get("/api/table/{table_id}")]
pub async fn get_table(table_id: String) -> Result<TableDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::table_service::get_table(c, &table_id)).await
}

#[put("/api/table/{table_id}/name")]
pub async fn rename_table(table_id: String, name: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::table_service::rename_table(c, &table_id, &name)).await
}
