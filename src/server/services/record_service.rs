use std::collections::HashMap;

use rusqlite::Connection;

use super::{record_query, require_table, view_service};
use crate::models::{CellValue, FieldType, RecordDto};
use crate::server::constants::{MAX_PAGE_SIZE, MAX_TEXT_CHARS};
use crate::server::repos::{field_repo, record_repo};
use crate::server::{validate, AppError, AppResult};

/// Rows of the table as its default view shows them (filtered, sorted), narrowed by `search`.
pub fn list_records(
    c: &Connection,
    table_id: &str,
    offset: u32,
    limit: u32,
    search: Option<&str>,
) -> AppResult<Vec<RecordDto>> {
    let t = require_table(c, table_id)?;
    let fields = field_repo::list(c, table_id)?;
    let view = view_service::default_view(c, table_id)?;
    if search.is_some_and(|s| s.chars().count() > MAX_TEXT_CHARS) {
        return Err(AppError::Invalid("Search text is too long".into()));
    }
    let q = record_query::build(&view, &fields, search);
    Ok(record_repo::list(
        c,
        &t.db_table_name,
        &fields,
        &q.where_sql,
        q.params,
        &q.order_sql,
        offset,
        limit.min(MAX_PAGE_SIZE),
    )?)
}

pub fn create_record(c: &Connection, table_id: &str) -> AppResult<RecordDto> {
    let t = require_table(c, table_id)?;
    let (id, auto_number) = record_repo::insert(c, &t.db_table_name)?;
    let cells: HashMap<_, _> =
        field_repo::list(c, table_id)?.into_iter().map(|f| (f.dto.id, CellValue::Null)).collect();
    Ok(RecordDto { id, auto_number, cells })
}

/// Writes one cell after checking the field belongs to the table and the value fits its type.
/// Returns the value as stored.
pub fn update_cell(
    c: &Connection,
    table_id: &str,
    record_id: &str,
    field_id: &str,
    value: CellValue,
) -> AppResult<CellValue> {
    let t = require_table(c, table_id)?;
    let field = field_repo::get(c, field_id)?
        .filter(|f| f.dto.table_id == table_id)
        .ok_or(AppError::NotFound("field"))?;
    let stored = match (field.dto.field_type, value) {
        (FieldType::SingleLineText, CellValue::Text(s)) => CellValue::Text(validate::single_line_text(&s)?),
        (_, CellValue::Null) => CellValue::Null,
    };
    let text = match &stored {
        CellValue::Text(s) if !s.is_empty() => Some(s.as_str()),
        _ => None,
    };
    if record_repo::update_cell(c, &t.db_table_name, record_id, &field.db_field_name, text)? == 0 {
        return Err(AppError::NotFound("record"));
    }
    Ok(text.map_or(CellValue::Null, |s| CellValue::Text(s.into())))
}
