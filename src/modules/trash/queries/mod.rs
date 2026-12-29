//! Server functions for the trash.
use dioxus::prelude::*;

use crate::models::{TrashItem, TrashScope};

/// What `scope` shows of the trash, newest first.
#[post("/api/trash/list")]
pub async fn list_trash(scope: TrashScope) -> Result<Vec<TrashItem>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::trash_service::list_trash(c, &scope)).await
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

/// Delete forever everything `scope` shows.
#[post("/api/trash/empty")]
pub async fn empty_trash(scope: TrashScope) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::trash_service::empty_trash(c, &scope)).await
}
