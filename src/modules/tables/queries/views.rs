use dioxus::prelude::*;

use crate::models::{FilterGroup, GroupItem, SortItem, ViewDto, ViewOptions, ViewSummary, ViewType};

/// One view with its settings.
#[get("/api/view/{view_id}")]
pub async fn get_view(view_id: String) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::get_view(c, &view_id)).await
}

/// The view a table opens on: the last one visited, else the first.
#[get("/api/table/{table_id}/last-view")]
pub async fn get_last_view(table_id: String) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::last_view(c, &table_id)).await
}

/// The table's views in order, for the tabs.
#[get("/api/table/{table_id}/views")]
pub async fn list_views(table_id: String) -> Result<Vec<ViewSummary>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::list_views(c, &table_id)).await
}

#[post("/api/table/{table_id}/views")]
pub async fn create_view(table_id: String, view_type: ViewType) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::create_view(c, &table_id, None, view_type)).await
}

#[post("/api/view/{view_id}/duplicate")]
pub async fn duplicate_view(view_id: String) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::duplicate_view(c, &view_id)).await
}

#[put("/api/view/{view_id}/name")]
pub async fn rename_view(view_id: String, name: String) -> Result<ViewDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::rename_view(c, &view_id, &name)).await
}

/// Before `before_id`, or last when None.
#[put("/api/view/{view_id}/order")]
pub async fn move_view(view_id: String, before_id: Option<String>) -> Result<ViewSummary, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::move_view(c, &view_id, before_id.as_deref())).await
}

/// Deletes the view for good; a table keeps at least one.
#[post("/api/view/{view_id}/delete")]
pub async fn delete_view(view_id: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::delete_view(c, &view_id)).await
}

/// Remembers this as the view to open the table on next time.
#[post("/api/view/{view_id}/visit")]
pub async fn visit_view(view_id: String) -> Result<(), ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::view_service::visit_view(c, &view_id)).await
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
