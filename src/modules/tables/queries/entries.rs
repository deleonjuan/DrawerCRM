//! The Activity tab: notes, calls and meetings on a record.
use dioxus::prelude::*;

use crate::models::{EntryDto, EntryKind};

/// Newest first by when they happened.
#[get("/api/table/{table_id}/record/{record_id}/entries")]
pub async fn list_entries(table_id: String, record_id: String) -> Result<Vec<EntryDto>, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::entry_service::list_entries(c, &table_id, &record_id, &EntryKind::ACTIVITY)
    })
    .await
}

/// `occurred_time` is `YYYY-MM-DDTHH:MM`; none means now.
#[post("/api/table/{table_id}/record/{record_id}/entries")]
pub async fn add_entry(
    table_id: String,
    record_id: String,
    kind: EntryKind,
    title: Option<String>,
    body: String,
    occurred_time: Option<String>,
) -> Result<EntryDto, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::entry_service::add_entry(c, &table_id, &record_id, kind, title, body, occurred_time)
    })
    .await
}

#[put("/api/entry/{entry_id}")]
pub async fn edit_entry(entry_id: String, title: Option<String>, body: String, occurred_time: String) -> Result<EntryDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::entry_service::edit_entry(c, &entry_id, title, body, occurred_time)).await
}

#[post("/api/entry/{entry_id}/delete")]
pub async fn delete_entry(entry_id: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::entry_service::delete_entry(c, &entry_id)).await
}
