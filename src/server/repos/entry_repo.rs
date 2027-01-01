//! `record_entry`: notes, calls, meetings (and comments) logged on a record.
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

use crate::models::{EntryDto, EntryKind};
use crate::server::ids::{new_id, ENTRY};

const COLS: &str = "id, record_id, kind, title, body, occurred_time, created_time, last_modified_time";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<EntryDto> {
    let kind: String = r.get(2)?;
    Ok(EntryDto {
        id: r.get(0)?,
        record_id: r.get(1)?,
        kind: EntryKind::parse(&kind).unwrap_or(EntryKind::Note),
        title: r.get(3)?,
        body: r.get(4)?,
        occurred_time: r.get(5)?,
        created_time: r.get(6)?,
        edited: r.get::<_, Option<String>>(7)?.is_some(),
    })
}

/// Without `occurred_time` the entry happened now, in local time like every other occurred_time.
pub fn insert(
    c: &Connection,
    table_id: &str,
    record_id: &str,
    kind: EntryKind,
    title: Option<&str>,
    body: &str,
    occurred_time: Option<&str>,
) -> rusqlite::Result<EntryDto> {
    let id = new_id(ENTRY);
    c.execute(
        "INSERT INTO record_entry (id, table_id, record_id, kind, title, body, occurred_time)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, strftime('%Y-%m-%dT%H:%M','now','localtime')))",
        params![id, table_id, record_id, kind.as_str(), title, body, occurred_time],
    )?;
    Ok(get(c, &id)?.expect("just inserted").0)
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<(EntryDto, String)>> {
    // The table id comes along so the service can check the record is still there.
    c.query_row(
        &format!("SELECT {COLS}, table_id FROM record_entry WHERE id = ?1"),
        [id],
        |r| Ok((from_row(r)?, r.get(8)?)),
    )
    .optional()
}

/// Newest first by when it happened (then by when it was written).
pub fn list_for_record(c: &Connection, table_id: &str, record_id: &str, kinds: &[EntryKind]) -> rusqlite::Result<Vec<EntryDto>> {
    let marks = vec!["?"; kinds.len()].join(",");
    let mut st = c.prepare(&format!(
        "SELECT {COLS} FROM record_entry WHERE table_id = ? AND record_id = ? AND kind IN ({marks})
         ORDER BY occurred_time DESC, created_time DESC, rowid DESC"
    ))?;
    let args = [table_id, record_id].into_iter().chain(kinds.iter().map(|k| k.as_str()));
    let rows = st.query_map(params_from_iter(args), from_row)?.collect();
    rows
}

pub fn count_for_record(c: &Connection, table_id: &str, record_id: &str, kinds: &[EntryKind]) -> rusqlite::Result<usize> {
    let marks = vec!["?"; kinds.len()].join(",");
    let args = [table_id, record_id].into_iter().chain(kinds.iter().map(|k| k.as_str()));
    c.query_row(
        &format!("SELECT COUNT(*) FROM record_entry WHERE table_id = ? AND record_id = ? AND kind IN ({marks})"),
        params_from_iter(args),
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n as usize)
}

pub fn update(c: &Connection, id: &str, title: Option<&str>, body: &str, occurred_time: &str) -> rusqlite::Result<usize> {
    c.execute(
        "UPDATE record_entry SET title = ?1, body = ?2, occurred_time = ?3,
                last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?4",
        params![title, body, occurred_time, id],
    )
}

pub fn delete(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM record_entry WHERE id = ?1", [id])
}

/// When records are deleted for good.
pub fn delete_for_records(c: &Connection, ids: &[String]) -> rusqlite::Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let marks = vec!["?"; ids.len()].join(",");
    c.execute(&format!("DELETE FROM record_entry WHERE record_id IN ({marks})"), params_from_iter(ids))
}

pub fn delete_for_table(c: &Connection, table_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM record_entry WHERE table_id = ?1", [table_id])
}

/// Moves the entries of `from` records onto `to` (a merge).
pub fn move_to(c: &Connection, table_id: &str, from: &[String], to: &str) -> rusqlite::Result<usize> {
    if from.is_empty() {
        return Ok(0);
    }
    let marks = vec!["?"; from.len()].join(",");
    c.execute(
        &format!("UPDATE record_entry SET record_id = ? WHERE table_id = ? AND record_id IN ({marks})"),
        params_from_iter([to, table_id].into_iter().chain(from.iter().map(String::as_str))),
    )
}
