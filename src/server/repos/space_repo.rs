use rusqlite::{params, Connection, OptionalExtension};

use crate::models::SpaceDto;
use crate::server::ids::{new_id, SPACE};

pub fn insert(c: &Connection, name: &str) -> rusqlite::Result<SpaceDto> {
    let id = new_id(SPACE);
    c.execute("INSERT INTO space (id, name) VALUES (?1, ?2)", params![id, name])?;
    Ok(SpaceDto { id, name: name.into() })
}

/// Oldest first (Teable lists spaces by creation time).
pub fn list(c: &Connection) -> rusqlite::Result<Vec<SpaceDto>> {
    let mut st = c.prepare("SELECT id, name FROM space WHERE deleted_time IS NULL ORDER BY created_time, rowid")?;
    let rows = st.query_map([], |r| Ok(SpaceDto { id: r.get(0)?, name: r.get(1)? }))?.collect();
    rows
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<SpaceDto>> {
    c.query_row("SELECT id, name FROM space WHERE id = ?1 AND deleted_time IS NULL", [id], |r| Ok(SpaceDto { id: r.get(0)?, name: r.get(1)? }))
        .optional()
}

pub fn names(c: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare("SELECT name FROM space WHERE deleted_time IS NULL")?;
    let rows = st.query_map([], |r| r.get(0))?.collect();
    rows
}

pub fn delete(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM space WHERE id = ?1", [id])
}
