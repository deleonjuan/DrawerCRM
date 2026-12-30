use dioxus::prelude::*;

use crate::models::{CellValue, LinkRef, RecordDetailDto, RecordDto};

/// Rows as the view shows them; `search` narrows to rows where a visible column contains it.
#[get("/api/table/{table_id}/record?offset&limit&search")]
pub async fn list_records(
    table_id: String,
    offset: u32,
    limit: u32,
    search: Option<String>,
) -> Result<Vec<RecordDto>, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::record_service::list_records(c, &table_id, offset, limit, search.as_deref())
    })
    .await
}

#[post("/api/table/{table_id}/record")]
pub async fn create_record(table_id: String) -> Result<RecordDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::record_service::create_record(c, &table_id)).await
}

/// Returns the value as stored (the server normalises it).
#[put("/api/table/{table_id}/record/{record_id}")]
pub async fn update_cell(table_id: String, record_id: String, field_id: String, value: CellValue) -> Result<CellValue, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::record_service::update_cell(c, &table_id, &record_id, &field_id, value)
    })
    .await
}

/// Records a link field can point at (foreign primary field text contains `search`).
#[get("/api/field/{field_id}/link-candidates?search&offset&limit")]
pub async fn list_link_candidates(field_id: String, search: String, offset: u32, limit: u32) -> Result<Vec<LinkRef>, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::link_service::candidates(c, &field_id, &search, offset, limit)
    })
    .await
}

/// One record, all fields, for the expanded view.
#[get("/api/table/{table_id}/record/{record_id}")]
pub async fn get_record(table_id: String, record_id: String) -> Result<RecordDetailDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::record_service::get_record(c, &table_id, &record_id)).await
}
