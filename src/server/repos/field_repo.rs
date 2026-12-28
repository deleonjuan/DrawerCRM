use rusqlite::types::Type;
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::models::{FieldDto, FieldType};
use crate::server::ids::{new_id, FIELD};

pub struct FieldRow {
    pub dto: FieldDto,
    pub db_field_name: String,
}

const COLS: &str = r#"id, table_id, name, type, is_primary, "order", db_field_name"#;

fn from_row(r: &Row) -> rusqlite::Result<FieldRow> {
    let type_name: String = r.get(3)?;
    let field_type = FieldType::parse(&type_name).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(3, Type::Text, format!("unknown field type {type_name}").into())
    })?;
    Ok(FieldRow {
        dto: FieldDto {
            id: r.get(0)?,
            table_id: r.get(1)?,
            name: r.get(2)?,
            field_type,
            is_primary: r.get(4)?,
            order: r.get(5)?,
        },
        db_field_name: r.get(6)?,
    })
}

pub fn insert(
    c: &Connection,
    table_id: &str,
    name: &str,
    field_type: FieldType,
    is_primary: bool,
    order: f64,
) -> rusqlite::Result<FieldRow> {
    let id = new_id(FIELD);
    let db_field_name = format!("c_{id}");
    c.execute(
        r#"INSERT INTO field (id, table_id, name, type, cell_value_type, db_field_type, db_field_name, is_primary, "order")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
        params![
            id,
            table_id,
            name,
            field_type.as_str(),
            field_type.cell_value_type(),
            field_type.db_field_type(),
            db_field_name,
            is_primary,
            order
        ],
    )?;
    Ok(FieldRow {
        dto: FieldDto { id, table_id: table_id.into(), name: name.into(), field_type, is_primary, order },
        db_field_name,
    })
}

pub fn list(c: &Connection, table_id: &str) -> rusqlite::Result<Vec<FieldRow>> {
    let mut st = c.prepare(&format!(r#"SELECT {COLS} FROM field WHERE table_id = ?1 ORDER BY "order""#))?;
    let rows = st.query_map([table_id], from_row)?.collect();
    rows
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<FieldRow>> {
    c.query_row(&format!("SELECT {COLS} FROM field WHERE id = ?1"), [id], from_row).optional()
}

pub fn rename(c: &Connection, id: &str, name: &str) -> rusqlite::Result<usize> {
    c.execute(
        "UPDATE field SET name = ?1, last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
        params![name, id],
    )
}

pub fn max_order(c: &Connection, table_id: &str) -> rusqlite::Result<Option<f64>> {
    c.query_row(r#"SELECT MAX("order") FROM field WHERE table_id = ?1"#, [table_id], |r| r.get(0))
}

pub fn count(c: &Connection, table_id: &str) -> rusqlite::Result<i64> {
    c.query_row("SELECT COUNT(*) FROM field WHERE table_id = ?1", [table_id], |r| r.get(0))
}
