use rusqlite::{params, Connection, OptionalExtension};

use crate::server::ids::{new_id, FOLDER};

pub fn insert(c: &Connection, base_id: &str, name: &str) -> rusqlite::Result<String> {
    let id = new_id(FOLDER);
    c.execute("INSERT INTO base_node_folder (id, base_id, name) VALUES (?1, ?2, ?3)", params![id, base_id, name])?;
    Ok(id)
}

/// Returns the folder's base id.
pub fn base_of(c: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    c.query_row("SELECT base_id FROM base_node_folder WHERE id = ?1 AND deleted_time IS NULL", [id], |r| r.get(0)).optional()
}

pub fn rename(c: &Connection, id: &str, name: &str) -> rusqlite::Result<usize> {
    c.execute(
        "UPDATE base_node_folder SET name = ?1, last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
        params![name, id],
    )
}

pub fn name_taken(c: &Connection, base_id: &str, name: &str, except_id: Option<&str>) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT 1 FROM base_node_folder WHERE base_id = ?1 AND name = ?2 AND id IS NOT ?3 AND deleted_time IS NULL",
        params![base_id, name, except_id],
        |_| Ok(()),
    )
    .optional()
    .map(|r| r.is_some())
}

pub fn delete(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM base_node_folder WHERE id = ?1", [id])
}

pub fn delete_for_base(c: &Connection, base_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM base_node_folder WHERE base_id = ?1", [base_id])
}
