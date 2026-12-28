//! The physical per-table data tables ("t_<tableId>", columns "c_<fieldId>").
use std::collections::HashMap;

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection};

use super::field_repo::FieldRow;
use crate::models::{CellValue, FieldType, RecordDto};
use crate::server::ids::{new_id, RECORD};

/// Quote a physical identifier. Names are always generated from ids, never typed by a user; the
/// check is a second guard against anything else reaching DDL.
pub fn ident(name: &str) -> String {
    assert!(
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "unsafe SQL identifier: {name}"
    );
    format!("\"{name}\"")
}

pub fn create_table(c: &Connection, table: &str) -> rusqlite::Result<()> {
    c.execute_batch(&format!(
        "CREATE TABLE {} (
           __auto_number        INTEGER PRIMARY KEY AUTOINCREMENT,
           __id                 TEXT NOT NULL UNIQUE,
           __created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
           __last_modified_time TEXT
         )",
        ident(table)
    ))
}

/// `db_type` comes from `FieldType::db_field_type`, a fixed set of SQLite types.
pub fn add_column(c: &Connection, table: &str, column: &str, db_type: &'static str) -> rusqlite::Result<()> {
    c.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {} {db_type}", ident(table), ident(column)))
}

pub fn insert(c: &Connection, table: &str) -> rusqlite::Result<(String, i64)> {
    let id = new_id(RECORD);
    c.execute(&format!("INSERT INTO {} (__id) VALUES (?1)", ident(table)), [&id])?;
    Ok((id, c.last_insert_rowid()))
}

/// Rows matching `where_sql` (with `params`), in `order_sql`, paged.
pub fn list(
    c: &Connection,
    table: &str,
    fields: &[FieldRow],
    where_sql: &str,
    params: Vec<Value>,
    order_sql: &str,
    offset: u32,
    limit: u32,
) -> rusqlite::Result<Vec<RecordDto>> {
    let cols: String = fields.iter().map(|f| format!(", {}", ident(&f.db_field_name))).collect();
    let sql = format!("SELECT __id, __auto_number{cols} FROM {} {where_sql} {order_sql} LIMIT ? OFFSET ?", ident(table));
    let mut all = params;
    all.push(Value::Integer(limit.into()));
    all.push(Value::Integer(offset.into()));
    let mut st = c.prepare(&sql)?;
    let rows = st
        .query_map(params_from_iter(all), |r| {
            let mut cells = HashMap::new();
            for (i, f) in fields.iter().enumerate() {
                let v = cell_from_sql(f.dto.field_type, r.get::<_, Value>(2 + i)?);
                cells.insert(f.dto.id.clone(), v);
            }
            Ok(RecordDto { id: r.get(0)?, auto_number: r.get(1)?, cells })
        })?
        .collect();
    rows
}

pub fn update_cell(c: &Connection, table: &str, record_id: &str, column: &str, value: Value) -> rusqlite::Result<usize> {
    c.execute(
        &format!(
            "UPDATE {} SET {} = ?1, __last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE __id = ?2",
            ident(table),
            ident(column)
        ),
        params![value, record_id],
    )
}

/// SQLite value -> cell, by the field's type (see `FieldType::db_field_type`). Checkbox stores
/// 1 or NULL; a multi select stores a JSON array of choice ids.
fn cell_from_sql(t: FieldType, v: Value) -> CellValue {
    match (t, v) {
        (_, Value::Null) => CellValue::Null,
        (FieldType::Checkbox, Value::Integer(i)) => CellValue::Bool(i != 0),
        (t, Value::Integer(i)) if t.is_numeric() => CellValue::Number(i as f64),
        (t, Value::Real(f)) if t.is_numeric() => CellValue::Number(f),
        (FieldType::Date, Value::Text(s)) => CellValue::Date(s),
        (FieldType::SingleSelect, Value::Text(s)) => CellValue::Select(vec![s]),
        (FieldType::MultipleSelect, Value::Text(s)) => CellValue::Select(serde_json::from_str(&s).unwrap_or_default()),
        (_, Value::Text(s)) => CellValue::Text(s),
        _ => CellValue::Null,
    }
}
