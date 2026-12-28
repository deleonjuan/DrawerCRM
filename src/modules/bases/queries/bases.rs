use dioxus::prelude::*;

use crate::models::{BaseDto, BaseListItem};

#[get("/api/space/{space_id}/base")]
pub async fn list_bases(space_id: String) -> Result<Vec<BaseListItem>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::base_service::list_bases(c, &space_id)).await
}

#[post("/api/space/{space_id}/base")]
pub async fn create_base(space_id: String) -> Result<BaseDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::base_service::create_base(c, &space_id, None)).await
}

/// Records the visit (last opened + last space) and returns the base.
#[post("/api/base/{base_id}/open")]
pub async fn open_base(base_id: String) -> Result<BaseDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::base_service::open_base(c, &base_id)).await
}
