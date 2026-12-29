//! `trash_batch` rows and the deleted marks on the metadata tables (records: see `record_repo`).
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

use crate::models::{TrashItem, TrashKind, TrashScope};
use crate::server::ids::{new_id, TRASH};

pub struct Batch {
    pub id: String,
    pub space_id: String,
    pub base_id: Option<String>,
    pub kind: TrashKind,
    pub resource_id: String,
    pub table_id: Option<String>,
    pub name: String,
}

#[allow(clippy::too_many_arguments)]
pub fn insert(
    c: &Connection,
    space_id: &str,
    base_id: Option<&str>,
    kind: TrashKind,
    resource_id: &str,
    table_id: Option<&str>,
    name: &str,
    count: usize,
) -> rusqlite::Result<String> {
    let id = new_id(TRASH);
    c.execute(
        "INSERT INTO trash_batch (id, space_id, base_id, resource_type, resource_id, table_id, name, count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, space_id, base_id, kind.as_str(), resource_id, table_id, name, count as i64],
    )?;
    Ok(id)
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<Batch>> {
    c.query_row(
        "SELECT id, space_id, base_id, resource_type, resource_id, table_id, name FROM trash_batch WHERE id = ?1",
        [id],
        |r| {
            let kind: String = r.get(3)?;
            Ok(Batch {
                id: r.get(0)?,
                space_id: r.get(1)?,
                base_id: r.get(2)?,
                kind: TrashKind::parse(&kind).unwrap_or(TrashKind::Record),
                resource_id: r.get(4)?,
                table_id: r.get(5)?,
                name: r.get(6)?,
            })
        },
    )
    .optional()
}

pub fn delete(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM trash_batch WHERE id = ?1", [id])
}

/// Batches that belonged to something now gone for good.
pub fn delete_for_table(c: &Connection, table_id: &str) -> rusqlite::Result<usize> {
    c.execute(
        "DELETE FROM trash_batch WHERE table_id = ?1 OR (resource_type = 'table' AND resource_id = ?1)",
        [table_id],
    )
}

pub fn delete_for_base(c: &Connection, base_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM trash_batch WHERE base_id = ?1 OR (resource_type = 'base' AND resource_id = ?1)", [base_id])
}

pub fn delete_for_space(c: &Connection, space_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM trash_batch WHERE space_id = ?1", [space_id])
}

/// Newest first, with where each item was.
pub fn list(c: &Connection, scope: &TrashScope) -> rusqlite::Result<Vec<TrashItem>> {
    let (filter, arg) = match scope {
        TrashScope::Spaces => ("b.resource_type = 'space'", None),
        TrashScope::Space(id) => ("b.resource_type = 'base' AND b.space_id = ?1", Some(id.as_str())),
        TrashScope::Base(id) => ("b.resource_type NOT IN ('base', 'space') AND b.base_id = ?1", Some(id.as_str())),
    };
    let mut st = c.prepare(&format!(
        "SELECT b.id, b.resource_type, b.name, b.count,
                CAST(strftime('%s','now') AS INTEGER) - CAST(strftime('%s', b.deleted_time) AS INTEGER),
                COALESCE(CASE b.resource_type
                  WHEN 'record' THEN (SELECT name FROM table_meta WHERE id = b.table_id)
                  WHEN 'field'  THEN (SELECT name FROM table_meta WHERE id = b.table_id)
                  WHEN 'table'  THEN (SELECT name FROM base WHERE id = b.base_id)
                  WHEN 'folder' THEN (SELECT name FROM base WHERE id = b.base_id)
                  WHEN 'base'   THEN (SELECT name FROM space WHERE id = b.space_id)
                END, '')
         FROM trash_batch b WHERE {filter} ORDER BY b.deleted_time DESC, b.rowid DESC",
    ))?;
    let args: Vec<&str> = arg.into_iter().collect();
    let rows = st
        .query_map(params_from_iter(args), |r| {
            let kind: String = r.get(1)?;
            Ok(TrashItem {
                id: r.get(0)?,
                kind: TrashKind::parse(&kind).unwrap_or(TrashKind::Record),
                name: r.get(2)?,
                count: r.get::<_, i64>(3)? as usize,
                deleted_ago_secs: r.get(4)?,
                parent: r.get(5)?,
            })
        })?
        .collect();
    rows
}

/// Batches deleted more than `days` ago.
pub fn older_than(c: &Connection, days: u32) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare("SELECT id FROM trash_batch WHERE deleted_time < strftime('%Y-%m-%dT%H:%M:%fZ','now', ?1) ORDER BY deleted_time")?;
    let rows = st.query_map([format!("-{days} days")], |r| r.get(0))?.collect();
    rows
}

/// Marks rows of a metadata table as deleted under `batch`, those matching `where_sql` (with `args`)
/// that aren't in the trash already. `table` is one of ours, never user text.
pub fn mark(c: &Connection, table: &'static str, batch: &str, where_sql: &str, args: &[&str]) -> rusqlite::Result<usize> {
    c.execute(
        &format!(
            "UPDATE {table} SET deleted_time = strftime('%Y-%m-%dT%H:%M:%fZ','now'), deleted_batch = ?
             WHERE deleted_time IS NULL AND ({where_sql})"
        ),
        params_from_iter(std::iter::once(batch).chain(args.iter().copied())),
    )
}

pub fn unmark(c: &Connection, table: &'static str, batch: &str) -> rusqlite::Result<usize> {
    c.execute(&format!("UPDATE {table} SET deleted_time = NULL, deleted_batch = NULL WHERE deleted_batch = ?1"), [batch])
}

pub fn ids_in_batch(c: &Connection, table: &'static str, batch: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare(&format!("SELECT id FROM {table} WHERE deleted_batch = ?1"))?;
    let rows = st.query_map([batch], |r| r.get(0))?.collect();
    rows
}

/// The folder a table sits in, if that folder is in the trash: its name.
pub fn trashed_parent_folder(c: &Connection, table_id: &str) -> rusqlite::Result<Option<String>> {
    c.query_row(
        "SELECT f.name FROM base_node n
           JOIN base_node p ON p.id = n.parent_id
           JOIN base_node_folder f ON f.id = p.resource_id
         WHERE n.resource_type = 'table' AND n.resource_id = ?1 AND f.deleted_time IS NOT NULL",
        [table_id],
        |r| r.get(0),
    )
    .optional()
}
