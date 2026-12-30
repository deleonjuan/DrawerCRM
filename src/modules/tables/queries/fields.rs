use dioxus::prelude::*;

use crate::models::{FieldChangePreview, FieldDto, FieldOptions, FieldType};

#[post("/api/table/{table_id}/field")]
pub async fn create_field(table_id: String, name: Option<String>, field_type: FieldType, options: Option<FieldOptions>) -> Result<FieldDto, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::field_service::create_field(c, &table_id, name, field_type, options)
    })
    .await
}

#[put("/api/field/{field_id}/name")]
pub async fn rename_field(field_id: String, name: String) -> Result<FieldDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::field_service::rename_field(c, &field_id, &name)).await
}

/// Any of name, type and options; a type change converts the values.
#[put("/api/field/{field_id}")]
pub async fn update_field(
    field_id: String,
    name: Option<String>,
    field_type: Option<FieldType>,
    options: Option<FieldOptions>,
) -> Result<FieldDto, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::field_service::update_field(c, &field_id, name, field_type, options)
    })
    .await
}

/// How many values a type or options change would empty.
#[post("/api/field/{field_id}/preview")]
pub async fn preview_field_change(
    field_id: String,
    field_type: Option<FieldType>,
    options: Option<FieldOptions>,
) -> Result<FieldChangePreview, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::field_service::preview_field_change(c, &field_id, field_type, options)
    })
    .await
}

/// Before `before_field_id`, or last when None.
#[put("/api/field/{field_id}/order")]
pub async fn move_field(field_id: String, before_field_id: Option<String>) -> Result<FieldDto, ServerFnError> {
    crate::server::db::run(move |c| {
        crate::server::services::field_service::move_field(c, &field_id, before_field_id.as_deref())
    })
    .await
}

/// Appends choices to a select (names it already has are skipped); returns the field.
#[post("/api/field/{field_id}/choices")]
pub async fn add_choices(field_id: String, names: Vec<String>) -> Result<FieldDto, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::field_service::add_choices(c, &field_id, names)).await
}

/// `(choice id, count)` of live records using each choice.
#[get("/api/field/{field_id}/choice-usage")]
pub async fn choice_usage(field_id: String) -> Result<Vec<(String, i64)>, ServerFnError> {
    crate::server::db::run(move |c| crate::server::services::field_service::choice_usage(c, &field_id)).await
}
