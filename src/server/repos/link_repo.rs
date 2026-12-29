//! `link_edge`: every link stored once per direction (see migration 0004).
use rusqlite::{params, params_from_iter, Connection};

/// `(from, to)` pairs of `field_id` for these records, in link order.
pub fn edges_for(c: &Connection, field_id: &str, from_ids: &[String]) -> rusqlite::Result<Vec<(String, String)>> {
    if from_ids.is_empty() {
        return Ok(vec![]);
    }
    let marks = vec!["?"; from_ids.len()].join(",");
    let sql = format!(
        r#"SELECT from_record_id, to_record_id FROM link_edge WHERE field_id = ? AND from_record_id IN ({marks}) ORDER BY "order""#
    );
    let mut st = c.prepare(&sql)?;
    let args = std::iter::once(field_id).chain(from_ids.iter().map(String::as_str));
    let rows = st.query_map(params_from_iter(args), |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
    rows
}

/// Records that link to `to_id` through `field_id`.
pub fn owners(c: &Connection, field_id: &str, to_id: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare("SELECT from_record_id FROM link_edge WHERE field_id = ?1 AND to_record_id = ?2")?;
    let rows = st.query_map(params![field_id, to_id], |r| r.get(0))?.collect();
    rows
}

pub fn clear_from(c: &Connection, field_id: &str, from_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM link_edge WHERE field_id = ?1 AND from_record_id = ?2", params![field_id, from_id])
}

pub fn delete(c: &Connection, field_id: &str, from_id: &str, to_id: &str) -> rusqlite::Result<usize> {
    c.execute(
        "DELETE FROM link_edge WHERE field_id = ?1 AND from_record_id = ?2 AND to_record_id = ?3",
        params![field_id, from_id, to_id],
    )
}

/// Adds the edge after the record's other links under this field.
pub fn append(c: &Connection, field_id: &str, from_id: &str, to_id: &str) -> rusqlite::Result<usize> {
    c.execute(
        r#"INSERT OR IGNORE INTO link_edge (field_id, from_record_id, to_record_id, "order")
           VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX("order"), 0) + 1 FROM link_edge WHERE field_id = ?1 AND from_record_id = ?2))"#,
        params![field_id, from_id, to_id],
    )
}

/// Every edge touching these records, either side (when records are deleted).
pub fn delete_for_records(c: &Connection, ids: &[String]) -> rusqlite::Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let marks = vec!["?"; ids.len()].join(",");
    c.execute(
        &format!("DELETE FROM link_edge WHERE from_record_id IN ({marks}) OR to_record_id IN ({marks})"),
        params_from_iter(ids.iter().chain(ids)),
    )
}

pub fn delete_for_field(c: &Connection, field_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM link_edge WHERE field_id = ?1", [field_id])
}

/// All `(from, to)` of a field, in link order.
pub fn all_edges(c: &Connection, field_id: &str) -> rusqlite::Result<Vec<(String, String)>> {
    let mut st = c.prepare(r#"SELECT from_record_id, to_record_id FROM link_edge WHERE field_id = ?1 ORDER BY "order""#)?;
    let rows = st.query_map([field_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
    rows
}

/// A duplicated link field starts with the same links.
pub fn copy_field(c: &Connection, from_field: &str, to_field: &str) -> rusqlite::Result<usize> {
    c.execute(
        r#"INSERT INTO link_edge (field_id, from_record_id, to_record_id, "order")
           SELECT ?2, from_record_id, to_record_id, "order" FROM link_edge WHERE field_id = ?1"#,
        params![from_field, to_field],
    )
}
