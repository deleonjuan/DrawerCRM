use dioxus::prelude::*;

use crate::models::{FilterGroup, GroupItem, SortItem, ViewDto, ViewOptions};

#[get("/api/table/{table_id}/view")]
pub async fn get_view(table_id: String) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::default_view(c, &table_id)).await
}

/// None clears the filter.
#[put("/api/view/{view_id}/filter")]
pub async fn set_view_filter(view_id: String, filter: Option<FilterGroup>) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::set_filter(c, &view_id, filter)).await
}

#[put("/api/view/{view_id}/sort")]
pub async fn set_view_sort(view_id: String, sort: Vec<SortItem>) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::set_sort(c, &view_id, sort)).await
}

#[put("/api/view/{view_id}/hidden")]
pub async fn set_fields_hidden(view_id: String, field_ids: Vec<String>, hidden: bool) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::set_hidden(c, &view_id, &field_ids, hidden)).await
}

#[put("/api/view/{view_id}/column/{field_id}/width")]
pub async fn set_column_width(view_id: String, field_id: String, width: u32) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::set_column_width(c, &view_id, &field_id, width)).await
}

/// Group by these fields (empty clears the grouping).
#[put("/api/view/{view_id}/group")]
pub async fn set_view_group(view_id: String, group: Vec<GroupItem>) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::set_group(c, &view_id, group)).await
}

/// Row height and frozen columns.
#[put("/api/view/{view_id}/options")]
pub async fn set_view_options(view_id: String, options: ViewOptions) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::set_options(c, &view_id, options)).await
}
