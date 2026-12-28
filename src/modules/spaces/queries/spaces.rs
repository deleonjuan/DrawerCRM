use dioxus::prelude::*;

use crate::models::SpaceDto;

#[get("/api/space")]
pub async fn list_spaces() -> Result<Vec<SpaceDto>, ServerFnError> {
    crate::server::db::run(|c| crate::server::services::space_service::list_spaces(c)).await
}

#[post("/api/space")]
pub async fn create_space(name: String) -> Result<SpaceDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::space_service::create_space(c, Some(name))).await
}

/// The space to open after login: last visited, else the first; None when there are no spaces.
#[get("/api/space/last")]
pub async fn get_last_space() -> Result<Option<SpaceDto>, ServerFnError> {
    crate::server::db::run(|c| crate::server::services::space_service::last_space(c)).await
}

#[post("/api/space/{space_id}/visit")]
pub async fn visit_space(space_id: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::space_service::visit_space(c, &space_id)).await
}
