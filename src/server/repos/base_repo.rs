use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::models::{BaseDto, BaseListItem};
use crate::server::ids::{new_id, BASE};

fn dto(r: &Row) -> rusqlite::Result<BaseDto> {
    Ok(BaseDto { id: r.get(0)?, space_id: r.get(1)?, name: r.get(2)? })
}

pub fn exists(c: &Connection, id: &str) -> rusqlite::Result<bool> {
    c.query_row("SELECT 1 FROM base WHERE id = ?1 AND deleted_time IS NULL", [id], |_| Ok(())).optional().map(|r| r.is_some())
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<BaseDto>> {
    c.query_row("SELECT id, space_id, name FROM base WHERE id = ?1 AND deleted_time IS NULL", [id], dto).optional()
}

pub fn insert(c: &Connection, space_id: &str, name: &str, order: f64) -> rusqlite::Result<BaseDto> {
    let id = new_id(BASE);
    c.execute(
        r#"INSERT INTO base (id, space_id, name, "order") VALUES (?1, ?2, ?3, ?4)"#,
        params![id, space_id, name, order],
    )?;
    Ok(BaseDto { id, space_id: space_id.into(), name: name.into() })
}

pub fn rename(c: &Connection, id: &str, name: &str) -> rusqlite::Result<usize> {
    c.execute(
        "UPDATE base SET name = ?1, last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
        params![name, id],
    )
}

pub fn max_order(c: &Connection, space_id: &str) -> rusqlite::Result<Option<f64>> {
    c.query_row(r#"SELECT MAX("order") FROM base WHERE space_id = ?1"#, [space_id], |r| r.get(0))
}

pub fn names_in_space(c: &Connection, space_id: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare("SELECT name FROM base WHERE space_id = ?1 AND deleted_time IS NULL")?;
    let rows = st.query_map([space_id], |r| r.get(0))?.collect();
    rows
}

/// Bases of a space in order, with how long ago each was created and last opened.
pub fn list_in_space(c: &Connection, space_id: &str) -> rusqlite::Result<Vec<BaseListItem>> {
    let mut st = c.prepare(
        r#"SELECT b.id, b.space_id, b.name,
                  CAST(strftime('%s','now') AS INTEGER) - CAST(strftime('%s', b.created_time) AS INTEGER),
                  CAST(strftime('%s','now') AS INTEGER) - CAST(strftime('%s', v.last_visit_time) AS INTEGER)
           FROM base b
           LEFT JOIN last_visit v ON v.resource_type = 'base' AND v.resource_id = b.id
           WHERE b.space_id = ?1 AND b.deleted_time IS NULL
           ORDER BY b."order", b.created_time"#,
    )?;
    let rows = st
        .query_map([space_id], |r| {
            Ok(BaseListItem { base: dto(r)?, created_ago_secs: r.get(3)?, opened_ago_secs: r.get(4)? })
        })?
        .collect();
    rows
}

pub fn delete(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM base WHERE id = ?1", [id])
}

/// `all`: also the ones in the trash.
pub fn ids_in_space(c: &Connection, space_id: &str, all: bool) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare(if all {
        "SELECT id FROM base WHERE space_id = ?1"
    } else {
        "SELECT id FROM base WHERE space_id = ?1 AND deleted_time IS NULL"
    })?;
    let rows = st.query_map([space_id], |r| r.get(0))?.collect();
    rows
}
