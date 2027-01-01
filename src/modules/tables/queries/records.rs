use dioxus::prelude::*;

use crate::models::{CellChange, CellEdit, CellValue, LinkRef, PasteResult, RecordDetailDto, RecordDto};

/// Rows as the view shows them; `search` narrows to rows where a visible column contains it.
#[get("/api/table/{table_id}/view/{view_id}/record?offset&limit&search&today")]
pub async fn list_records(
    table_id: String,
    view_id: String,
    offset: u32,
    limit: u32,
    search: Option<String>,
    today: String,
) -> Result<Vec<RecordDto>, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::record_service::list_records_in(c, &table_id, &view_id, offset, limit, search.as_deref(), &today)
    })
    .await
}

#[post("/api/table/{table_id}/record")]
pub async fn create_record(table_id: String) -> Result<RecordDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::record_service::create_record(c, &table_id)).await
}

/// A new record with these cells set (for "+" inside a group).
#[post("/api/table/{table_id}/record-with")]
pub async fn create_record_with(table_id: String, cells: Vec<(String, CellValue)>) -> Result<RecordDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::record_service::create_record_with(c, &table_id, cells)).await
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

/// Many cells in one transaction (undo, redo, clearing a range); returns before and after of each.
#[put("/api/table/{table_id}/cells")]
pub async fn update_cells(table_id: String, edits: Vec<CellEdit>) -> Result<Vec<CellChange>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::record_service::update_cells(c, &table_id, edits)).await
}

/// Pastes text into the cells at `record_ids` x `field_ids` (and `new_rows` new records after them).
#[post("/api/table/{table_id}/paste")]
pub async fn paste_cells(
    table_id: String,
    field_ids: Vec<String>,
    record_ids: Vec<String>,
    rows: Vec<Vec<String>>,
    new_rows: u32,
) -> Result<PasteResult, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::record_service::paste_cells(c, &table_id, field_ids, record_ids, rows, new_rows)
    })
    .await
}

/// Saves what the view shows (visible fields, every row in its order) as CSV in Downloads; returns
/// the file's path. `today` as in `list_records`.
#[post("/api/table/{table_id}/view/{view_id}/export")]
pub async fn export_csv(table_id: String, view_id: String, today: String) -> Result<String, ServerFnError> {
    crate::server::db::run(move |c| {
        let (name, csv) = crate::server::services::csv_service::export_view(c, &table_id, &view_id, &today)?;
        crate::server::services::csv_service::save_to_downloads(&name, &csv)
    })
    .await
}

/// Groups of records that share the values of `field_ids` (`any`: one of them is enough).
#[post("/api/table/{table_id}/duplicates")]
pub async fn find_duplicates(table_id: String, field_ids: Vec<String>, any: bool) -> Result<Vec<crate::models::DuplicateGroup>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::duplicate_service::find_groups(c, &table_id, &field_ids, any)).await
}

/// Merges `other_ids` into `keep_id`; `choices` are (field id, record id to take it from).
#[post("/api/table/{table_id}/merge")]
pub async fn merge_records(
    table_id: String,
    keep_id: String,
    other_ids: Vec<String>,
    choices: Vec<(String, String)>,
) -> Result<crate::models::Trashed, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::duplicate_service::merge(c, &table_id, &keep_id, other_ids, choices)).await
}

/// The view's rows whose date field falls in `from..=to` (ISO dates); with both None, the rows
/// where it is empty. For the calendar.
#[post("/api/table/{table_id}/view/{view_id}/by-date")]
pub async fn list_records_by_date(
    table_id: String,
    view_id: String,
    field_id: String,
    from: Option<String>,
    to: Option<String>,
    search: Option<String>,
    today: String,
) -> Result<Vec<RecordDto>, ServerFnError> {
    crate::server::db::run(move |c| {
        let range = from.zip(to);
        crate::server::services::record_service::list_records_by_date(c, &table_id, &view_id, &field_id, range, search.as_deref(), &today)
    })
    .await
}
