//! The physical per-table data tables ("t_<tableId>", columns "c_<fieldId>").
use std::collections::HashMap;

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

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

/// SQL for a field's value: its column, or for last-modified the creation time until the first edit.
pub fn column_sql(f: &FieldRow) -> String {
    match f.dto.field_type {
        FieldType::LastModifiedTime => format!("COALESCE({}, {})", ident("__last_modified_time"), ident("__created_time")),
        _ => ident(&f.db_field_name),
    }
}

pub fn create_table(c: &Connection, table: &str) -> rusqlite::Result<()> {
    c.execute_batch(&format!(
        "CREATE TABLE {} (
           __auto_number        INTEGER PRIMARY KEY AUTOINCREMENT,
           __id                 TEXT NOT NULL UNIQUE,
           __created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
           __last_modified_time TEXT,
           __deleted_time       TEXT,
           __deleted_batch      TEXT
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
    computed: &HashMap<String, String>,
) -> rusqlite::Result<Vec<RecordDto>> {
    // Link fields have no column; the service fills them from `link_edge`.
    // A computed field selects its subquery (`computed`, by field id); one with broken references selects NULL.
    let fields: Vec<&FieldRow> = fields.iter().filter(|f| f.dto.field_type != FieldType::Link).collect();
    let cols: String = fields
        .iter()
        .map(|f| match f.dto.field_type.is_computed() {
            true => format!(", ({})", computed.get(&f.dto.id).map_or("NULL", String::as_str)),
            false => format!(", {}", column_sql(f)),
        })
        .collect();
    let sql = format!("SELECT __id, __auto_number{cols} FROM {} {where_sql} {order_sql} LIMIT ? OFFSET ?", ident(table));
    let mut all = params;
    all.push(Value::Integer(limit.into()));
    all.push(Value::Integer(offset.into()));
    let mut st = c.prepare(&sql)?;
    let rows = st
        .query_map(params_from_iter(all), |r| {
            let mut cells = HashMap::new();
            for (i, f) in fields.iter().enumerate() {
                let raw = r.get::<_, Value>(2 + i)?;
                let v = if f.dto.field_type.is_computed() { raw_cell(raw) } else { cell_from_sql(f.dto.field_type, raw) };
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
            "UPDATE {} SET {} = ?1, __last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE __id = ?2 AND __deleted_time IS NULL",
            ident(table),
            ident(column)
        ),
        params![value, record_id],
    )
}

/// SQLite value -> cell, by the field's type (see `FieldType::db_field_type`). Checkbox stores
/// 1 or NULL; a multi select stores a JSON array of choice ids.
pub fn cell_from_sql(t: FieldType, v: Value) -> CellValue {
    match (t, v) {
        (_, Value::Null) => CellValue::Null,
        (FieldType::Checkbox, Value::Integer(i)) => CellValue::Bool(i != 0),
        (t, Value::Integer(i)) if t.is_numeric() => CellValue::Number(i as f64),
        (t, Value::Real(f)) if t.is_numeric() => CellValue::Number(f),
        (t, Value::Text(s)) if t.is_date() => CellValue::Date(s),
        (FieldType::SingleSelect, Value::Text(s)) => CellValue::Select(vec![s]),
        (FieldType::MultipleSelect, Value::Text(s)) => CellValue::Select(serde_json::from_str(&s).unwrap_or_default()),
        (_, Value::Text(s)) => CellValue::Text(s),
        _ => CellValue::Null,
    }
}

/// A column as display text: whole REALs without the ".0" SQLite adds.
fn text_of(col: &str) -> String {
    format!("CASE WHEN typeof({col}) = 'real' AND {col} = CAST({col} AS INTEGER) THEN CAST(CAST({col} AS INTEGER) AS TEXT) ELSE CAST({col} AS TEXT) END")
}

/// `id -> text of column` for these records (a link's title is the foreign primary column).
pub fn titles(c: &Connection, table: &str, column: &str, ids: &[String]) -> rusqlite::Result<HashMap<String, String>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let marks = vec!["?"; ids.len()].join(",");
    let sql = format!("SELECT __id, {} FROM {} WHERE __id IN ({marks}) AND __deleted_time IS NULL", text_of(&ident(column)), ident(table));
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(ids), |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default())))?;
    rows.collect()
}

/// How many of `ids` exist in the table.
pub fn count_existing(c: &Connection, table: &str, ids: &[String]) -> rusqlite::Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let marks = vec!["?"; ids.len()].join(",");
    let sql = format!("SELECT COUNT(*) FROM {} WHERE __id IN ({marks}) AND __deleted_time IS NULL", ident(table));
    c.query_row(&sql, params_from_iter(ids), |r| r.get::<_, i64>(0)).map(|n| n as usize)
}

pub fn touch(c: &Connection, table: &str, ids: &[String]) -> rusqlite::Result<()> {
    for id in ids {
        c.execute(
            &format!("UPDATE {} SET __last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE __id = ?1", ident(table)),
            [id],
        )?;
    }
    Ok(())
}

/// Records whose `column` contains `search` (all when empty), as `(id, text)`.
pub fn search_titles(
    c: &Connection,
    table: &str,
    column: &str,
    search: &str,
    offset: u32,
    limit: u32,
) -> rusqlite::Result<Vec<(String, String)>> {
    let txt = text_of(&ident(column));
    let sql = format!(
        "SELECT __id, COALESCE({txt}, '') FROM {} WHERE __deleted_time IS NULL AND (?1 = '' OR instr(lower({txt}), lower(?1)) > 0)
         ORDER BY __auto_number LIMIT ?2 OFFSET ?3",
        ident(table)
    );
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map(params![search, limit, offset], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
    rows
}

/// A computed field's raw value; `computed::finish` gives it its type.
fn raw_cell(v: Value) -> CellValue {
    match v {
        Value::Integer(i) => CellValue::Number(i as f64),
        Value::Real(f) => CellValue::Number(f),
        Value::Text(s) => CellValue::Text(s),
        _ => CellValue::Null,
    }
}

/// `(record id, raw value)` of one column for every record.
pub fn all_values(c: &Connection, table: &str, column: &str) -> rusqlite::Result<Vec<(String, Value)>> {
    let sql = format!("SELECT __id, {} FROM {} ORDER BY __auto_number", ident(column), ident(table));
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
    rows
}

/// Writes a column without touching `__last_modified_time` (a schema change isn't a record edit).
pub fn write_values(c: &Connection, table: &str, column: &str, rows: &[(String, Value)]) -> rusqlite::Result<()> {
    let mut st = c.prepare(&format!("UPDATE {} SET {} = ?1 WHERE __id = ?2", ident(table), ident(column)))?;
    for (id, v) in rows {
        st.execute(params![v, id])?;
    }
    Ok(())
}

/// Replaces a column by a new one of another type under the same name: the old name keeps working
/// for the field row. `db_type` comes from `FieldType::db_field_type`.
pub fn retype_column(c: &Connection, table: &str, column: &str, db_type: &'static str, rows: &[(String, Value)]) -> rusqlite::Result<()> {
    let tmp = format!("{column}_new");
    add_column(c, table, &tmp, db_type)?;
    write_values(c, table, &tmp, rows)?;
    c.execute_batch(&format!(
        "ALTER TABLE {t} DROP COLUMN {old}; ALTER TABLE {t} RENAME COLUMN {tmp} TO {old}",
        t = ident(table),
        old = ident(column),
        tmp = ident(&tmp)
    ))
}

pub fn delete_rows(c: &Connection, table: &str, ids: &[String]) -> rusqlite::Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let marks = vec!["?"; ids.len()].join(",");
    c.execute(&format!("DELETE FROM {} WHERE __id IN ({marks})", ident(table)), params_from_iter(ids))
}

pub fn count(c: &Connection, table: &str) -> rusqlite::Result<i64> {
    c.query_row(&format!("SELECT COUNT(*) FROM {} WHERE __deleted_time IS NULL", ident(table)), [], |r| r.get(0))
}

/// Not for system columns (they belong to the record table itself).
pub fn drop_column(c: &Connection, table: &str, column: &str) -> rusqlite::Result<()> {
    c.execute_batch(&format!("ALTER TABLE {} DROP COLUMN {}", ident(table), ident(column)))
}

pub fn drop_table(c: &Connection, table: &str) -> rusqlite::Result<()> {
    c.execute_batch(&format!("DROP TABLE {}", ident(table)))
}

/// `UPDATE t SET to = from` for every row (a duplicated field's data).
pub fn copy_column(c: &Connection, table: &str, from: &str, to: &str) -> rusqlite::Result<usize> {
    c.execute(&format!("UPDATE {} SET {} = {}", ident(table), ident(to), ident(from)), [])
}

/// Copies one row's stored columns into a new row `new_id` of `dst` (the same table, or a copy of it).
pub fn copy_row(
    c: &Connection,
    src: &str,
    dst: &str,
    src_cols: &[String],
    dst_cols: &[String],
    old_id: &str,
    new_id: &str,
) -> rusqlite::Result<usize> {
    let to: String = dst_cols.iter().map(|d| format!(", {}", ident(d))).collect();
    let from: String = src_cols.iter().map(|s| format!(", {}", ident(s))).collect();
    c.execute(
        &format!("INSERT INTO {} (__id{to}) SELECT ?1{from} FROM {} WHERE __id = ?2", ident(dst), ident(src)),
        params![new_id, old_id],
    )
}

/// Every record id, oldest first.
pub fn all_ids(c: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare(&format!("SELECT __id FROM {} WHERE __deleted_time IS NULL ORDER BY __auto_number", ident(table)))?;
    let rows = st.query_map([], |r| r.get(0))?.collect();
    rows
}

/// Puts records in the trash under `batch` (those already there keep their own batch).
pub fn mark_deleted(c: &Connection, table: &str, ids: &[String], batch: &str) -> rusqlite::Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let marks = vec!["?"; ids.len()].join(",");
    c.execute(
        &format!(
            "UPDATE {} SET __deleted_time = strftime('%Y-%m-%dT%H:%M:%fZ','now'), __deleted_batch = ?
             WHERE __deleted_time IS NULL AND __id IN ({marks})",
            ident(table)
        ),
        params_from_iter(std::iter::once(batch).chain(ids.iter().map(String::as_str))),
    )
}

pub fn unmark_deleted(c: &Connection, table: &str, batch: &str) -> rusqlite::Result<usize> {
    c.execute(&format!("UPDATE {} SET __deleted_time = NULL, __deleted_batch = NULL WHERE __deleted_batch = ?1", ident(table)), [batch])
}

pub fn ids_in_batch(c: &Connection, table: &str, batch: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare(&format!("SELECT __id FROM {} WHERE __deleted_batch = ?1", ident(table)))?;
    let rows = st.query_map([batch], |r| r.get(0))?.collect();
    rows
}

/// `(created, last modified)` of a record that isn't in the trash.
pub fn times(c: &Connection, table: &str, id: &str) -> rusqlite::Result<Option<(String, Option<String>)>> {
    c.query_row(
        &format!("SELECT __created_time, __last_modified_time FROM {} WHERE __id = ?1 AND __deleted_time IS NULL", ident(table)),
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// The first live record whose `column` text equals `title`, ignoring case.
pub fn id_by_title(c: &Connection, table: &str, column: &str, title: &str) -> rusqlite::Result<Option<String>> {
    let txt = text_of(&ident(column));
    c.query_row(
        &format!("SELECT __id FROM {} WHERE __deleted_time IS NULL AND lower({txt}) = lower(?1) ORDER BY __auto_number LIMIT 1", ident(table)),
        [title],
        |r| r.get(0),
    )
    .optional()
}

/// `(choice id, records using it)` for a select column, live records only, most used first. A
/// multi select stores a JSON array, so its ids are counted through `json_each`.
pub fn choice_counts(c: &Connection, table: &str, column: &str, multi: bool) -> rusqlite::Result<Vec<(String, i64)>> {
    let (t, col) = (ident(table), ident(column));
    let sql = if multi {
        format!(
            "SELECT j.value, COUNT(*) FROM {t}, json_each({t}.{col}) j
             WHERE {t}.__deleted_time IS NULL AND json_valid({t}.{col}) GROUP BY j.value ORDER BY 2 DESC"
        )
    } else {
        format!("SELECT {col}, COUNT(*) FROM {t} WHERE __deleted_time IS NULL AND {col} IS NOT NULL GROUP BY {col} ORDER BY 2 DESC")
    };
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
    rows
}
