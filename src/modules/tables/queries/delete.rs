//! Delete and duplicate (plan 07).
use dioxus::prelude::*;

use crate::models::{DeleteKind, DeleteSummary, FieldDto, RecordDto, TableDto};

/// What deleting would remove (for the confirmation text).
#[get("/api/delete-summary?kind&id")]
pub async fn describe_delete(kind: DeleteKind, id: String) -> Result<DeleteSummary, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::purge::describe(c, kind, &id)).await
}

/// Space, base, table, folder (empty) or field, with everything that goes with it.
#[post("/api/delete")]
pub async fn delete_item(kind: DeleteKind, id: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::purge::delete(c, kind, &id)).await
}

/// Returns the ids deleted.
#[post("/api/table/{table_id}/record/delete")]
pub async fn delete_records(table_id: String, ids: Vec<String>) -> Result<Vec<String>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::record_service::delete_records(c, &table_id, ids)).await
}

#[post("/api/table/{table_id}/record/duplicate")]
pub async fn duplicate_records(table_id: String, ids: Vec<String>) -> Result<Vec<RecordDto>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::record_service::duplicate_records(c, &table_id, ids)).await
}

#[post("/api/field/{field_id}/duplicate")]
pub async fn duplicate_field(field_id: String, with_data: bool) -> Result<FieldDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::field_service::duplicate_field(c, &field_id, with_data)).await
}

#[post("/api/table/{table_id}/duplicate")]
pub async fn duplicate_table(table_id: String, with_data: bool) -> Result<TableDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::table_service::duplicate_table(c, &table_id, with_data)).await
}
