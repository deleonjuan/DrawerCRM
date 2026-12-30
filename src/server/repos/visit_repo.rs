use rusqlite::{params, Connection, OptionalExtension};

pub const SPACE: &str = "space";
pub const BASE: &str = "base";
/// The last view opened in a table (`parent_resource_id` is the table).
pub const VIEW: &str = "view";

/// Record a visit now (one row per resource; a later visit moves its time forward).
pub fn touch(c: &Connection, resource_type: &str, resource_id: &str, parent_id: &str) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO last_visit (resource_type, resource_id, parent_resource_id) VALUES (?1, ?2, ?3)
         ON CONFLICT (resource_type, resource_id) DO UPDATE SET
           parent_resource_id = excluded.parent_resource_id,
           last_visit_time = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        params![resource_type, resource_id, parent_id],
    )?;
    Ok(())
}

/// Most recently visited resource of a type under a parent.
pub fn latest(c: &Connection, resource_type: &str, parent_id: &str) -> rusqlite::Result<Option<String>> {
    c.query_row(
        "SELECT resource_id FROM last_visit WHERE resource_type = ?1 AND parent_resource_id = ?2
         ORDER BY last_visit_time DESC LIMIT 1",
        params![resource_type, parent_id],
        |r| r.get(0),
    )
    .optional()
}

pub fn delete(c: &Connection, resource_type: &str, resource_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM last_visit WHERE resource_type = ?1 AND resource_id = ?2", params![resource_type, resource_id])
}
