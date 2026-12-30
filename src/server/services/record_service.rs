use std::collections::HashMap;

use rusqlite::types::Value;
use rusqlite::Connection;

use super::{computed, link_service, record_query, require_table, view_service};
use crate::models::{CellValue, FieldDto, FieldType, RecordDetailDto, RecordDto};
use crate::server::constants::{MAX_PAGE_SIZE, MAX_TEXT_CHARS};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::record_repo;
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
    let ctx = record_query::QueryCtx::load(c, &fields, &t.db_table_name)?;
    let q = record_query::build(&view, &fields, search, &t.db_table_name, &ctx);
    let exprs: HashMap<String, String> = ctx.computed.iter().map(|(id, x)| (id.clone(), x.sql.clone())).collect();
    let mut records = record_repo::list(
        c,
        &t.db_table_name,
        &fields,
        &q.where_sql,
        q.params,
        &q.order_sql,
        offset,
        limit.min(MAX_PAGE_SIZE),
        &exprs,
    )?;
    finish_records(c, &fields, &ctx, &mut records)?;
    Ok(records)
}

/// Fills what the row query can't: link titles and typed computed values.
fn finish_records(c: &Connection, fields: &[FieldRow], ctx: &record_query::QueryCtx, records: &mut [RecordDto]) -> AppResult<()> {
    link_service::fill(c, fields, records)?;
    for r in records.iter_mut() {
        for (id, x) in &ctx.computed {
            let raw = r.cells.remove(id).unwrap_or(CellValue::Null);
            r.cells.insert(id.clone(), computed::finish(x, raw));
        }
    }
    Ok(())
}

pub fn create_record(c: &Connection, table_id: &str) -> AppResult<RecordDto> {
    let t = require_table(c, table_id)?;
    let (id, _) = record_repo::insert(c, &t.db_table_name)?;
    // Read the new row back so auto fields (auto number, created time) already have their values.
    fetch_records(c, table_id, &t.db_table_name, &[id])?.pop().ok_or(AppError::NotFound("record"))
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
    if field.dto.field_type.is_computed() || field.dto.field_type.system_column().is_some() {
        return Err(AppError::Invalid("This field is read-only".into()));
    }
    if field.dto.field_type == FieldType::Link {
        let links = match value {
            CellValue::Links(l) => l,
            CellValue::Null => vec![],
            _ => return Err(AppError::Invalid("That value doesn't fit this field".into())),
        };
        let tx = c.unchecked_transaction()?;
        let stored = link_service::set_links(&tx, &t, &field, record_id, links)?;
        tx.commit()?;
        return Ok(stored);
    }
    let (stored, sql) = normalize(&field.dto, value)?;
    if record_repo::update_cell(c, &t.db_table_name, record_id, &field.db_field_name, sql)? == 0 {
        return Err(AppError::NotFound("record"));
    }
    Ok(stored)
}

/// The value as stored plus its SQLite form. Empty values are NULL; a type mismatch is rejected.
pub(super) fn normalize(f: &FieldDto, value: CellValue) -> AppResult<(CellValue, Value)> {
    use FieldType::*;
    let text = |s: String| if s.is_empty() { (CellValue::Null, Value::Null) } else { (CellValue::Text(s.clone()), Value::Text(s)) };
    Ok(match (f.field_type, value) {
        (_, CellValue::Null) => (CellValue::Null, Value::Null),
        (SingleLineText, CellValue::Text(s)) => text(validate::single_line_text(&s)?),
        (LongText, CellValue::Text(s)) => text(validate::long_text(&s)?),
        (Email, CellValue::Text(s)) if s.trim().is_empty() => text(String::new()),
        (Email, CellValue::Text(s)) => text(validate::email(&s)?),
        (Phone, CellValue::Text(s)) if s.trim().is_empty() => text(String::new()),
        (Phone, CellValue::Text(s)) => text(validate::phone(&s)?),
        (Url, CellValue::Text(s)) if s.trim().is_empty() => text(String::new()),
        (Url, CellValue::Text(s)) => text(validate::url(&s)?),
        (Number | Currency, CellValue::Number(n)) if n.is_finite() => (CellValue::Number(n), Value::Real(n)),
        (Rating, CellValue::Number(n)) if n.is_finite() => {
            let n = n.round().clamp(0.0, f64::from(f.rating_max()));
            if n == 0.0 { (CellValue::Null, Value::Null) } else { (CellValue::Number(n), Value::Integer(n as i64)) }
        }
        (Checkbox, CellValue::Bool(b)) => (CellValue::Bool(b), if b { Value::Integer(1) } else { Value::Null }),
        (Date, CellValue::Date(s)) if s.trim().is_empty() => (CellValue::Null, Value::Null),
        (Date, CellValue::Date(s)) => {
            let s = validate::iso_date(&s)?;
            (CellValue::Date(s.clone()), Value::Text(s))
        }
        (SingleSelect | MultipleSelect, CellValue::Select(ids)) => {
            let mut keep: Vec<String> = Vec::new();
            for id in ids {
                if f.choices().iter().any(|c| c.id == id) && !keep.contains(&id) {
                    keep.push(id);
                }
            }
            if f.field_type == SingleSelect {
                keep.truncate(1);
            }
            match keep.as_slice() {
                [] => (CellValue::Null, Value::Null),
                [one] if f.field_type == SingleSelect => (CellValue::Select(keep.clone()), Value::Text(one.clone())),
                _ => {
                    let json = serde_json::to_string(&keep).expect("ids serialize");
                    (CellValue::Select(keep), Value::Text(json))
                }
            }
        }
        _ => return Err(AppError::Invalid("That value doesn't fit this field".into())),
    })
}

/// These records as `list_records` shows them, in row order.
fn fetch_records(c: &Connection, table_id: &str, db_table: &str, ids: &[String]) -> AppResult<Vec<RecordDto>> {
    let fields = field_repo::list(c, table_id)?;
    let ctx = record_query::QueryCtx::load(c, &fields, db_table)?;
    let exprs: HashMap<String, String> = ctx.computed.iter().map(|(k, x)| (k.clone(), x.sql.clone())).collect();
    let marks = vec!["?"; ids.len()].join(",");
    let params = ids.iter().map(|i| rusqlite::types::Value::Text(i.clone())).collect();
    let mut rows = record_repo::list(
        c, db_table, &fields, &format!("WHERE __deleted_time IS NULL AND __id IN ({marks})"), params, "ORDER BY __auto_number", 0, ids.len() as u32, &exprs,
    )?;
    finish_records(c, &fields, &ctx, &mut rows)?;
    Ok(rows)
}

/// Only ids that exist in the table, each once.
fn existing_ids(c: &Connection, db_table: &str, ids: Vec<String>) -> AppResult<Vec<String>> {
    let mut seen = Vec::new();
    for id in ids {
        if !seen.contains(&id) && record_repo::count_existing(c, db_table, &[id.clone()])? == 1 {
            seen.push(id);
        }
    }
    Ok(seen)
}


/// Copies of these records (stored values and links), as new rows at the end.
pub fn duplicate_records(c: &mut Connection, table_id: &str, ids: Vec<String>) -> AppResult<Vec<RecordDto>> {
    let t = require_table(c, table_id)?;
    let ids = existing_ids(c, &t.db_table_name, ids)?;
    let fields = field_repo::list(c, table_id)?;
    let cols: Vec<String> =
        fields.iter().filter(|f| f.dto.field_type.is_plain()).map(|f| f.db_field_name.clone()).collect();
    let tx = c.transaction()?;
    let mut new_ids = Vec::new();
    for old in &ids {
        let new = crate::server::ids::new_id(crate::server::ids::RECORD);
        record_repo::copy_row(&tx, &t.db_table_name, &t.db_table_name, &cols, &cols, old, &new)?;
        for f in fields.iter().filter(|f| f.dto.field_type == FieldType::Link) {
            link_service::copy_links(&tx, f, old, &new)?;
        }
        new_ids.push(new);
    }
    tx.commit()?;
    fetch_records(c, table_id, &t.db_table_name, &new_ids)
}

/// One record with all its fields filled (links and computed values too) and its times.
/// A record in the trash is not found.
pub fn get_record(c: &Connection, table_id: &str, record_id: &str) -> AppResult<RecordDetailDto> {
    let t = require_table(c, table_id)?;
    let (created_time, last_modified_time) = record_repo::times(c, &t.db_table_name, record_id)?.ok_or(AppError::NotFound("record"))?;
    let record = fetch_records(c, table_id, &t.db_table_name, &[record_id.to_string()])?.pop().ok_or(AppError::NotFound("record"))?;
    Ok(RecordDetailDto { record, created_time, last_modified_time })
}
