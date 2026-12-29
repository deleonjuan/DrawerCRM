//! Server functions for the trash.
use dioxus::prelude::*;

use crate::models::TrashItem;

/// Everything in the trash, newest first.
#[get("/api/trash")]
pub async fn list_trash() -> Result<Vec<TrashItem>, ServerFnError> {
    crate::server::db::run(|c| crate::server::services::trash_service::list_trash(c)).await
}

/// Brings one delete back (its parent must not be in the trash).
#[post("/api/trash/{batch_id}/restore")]
pub async fn restore_batch(batch_id: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::trash_service::restore_batch(c, &batch_id)).await
}

/// Delete forever.
#[post("/api/trash/{batch_id}/purge")]
pub async fn purge_batch(batch_id: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::trash_service::purge_batch(c, &batch_id)).await
}

#[post("/api/trash/empty")]
pub async fn empty_trash() -> Result<(), ServerFnError> {
    crate::server::db::run(|c| crate::server::services::trash_service::empty_trash(c)).await
}
