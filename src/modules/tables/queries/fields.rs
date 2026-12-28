use dioxus::prelude::*;

use crate::models::{FieldDto, FieldOptions, FieldType};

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
