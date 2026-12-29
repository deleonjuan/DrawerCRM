use rusqlite::{params, Connection, OptionalExtension};

pub struct TableRow {
    pub id: String,
    pub base_id: String,
    pub name: String,
    pub icon: Option<String>,
    pub plugin_id: Option<String>,
    pub db_table_name: String,
}

pub fn insert(c: &Connection, id: &str, base_id: &str, name: &str, db_table_name: &str) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO table_meta (id, base_id, name, db_table_name) VALUES (?1, ?2, ?3, ?4)",
        params![id, base_id, name, db_table_name],
    )?;
    Ok(())
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<TableRow>> {
    get_where(c, id, "AND deleted_time IS NULL")
}

/// Also a table in the trash (to purge or restore it).
pub fn get_any(c: &Connection, id: &str) -> rusqlite::Result<Option<TableRow>> {
    get_where(c, id, "")
}

fn get_where(c: &Connection, id: &str, extra: &str) -> rusqlite::Result<Option<TableRow>> {
    c.query_row(
        &format!("SELECT id, base_id, name, icon, plugin_id, db_table_name FROM table_meta WHERE id = ?1 {extra}"),
        [id],
        |r| {
            Ok(TableRow {
                id: r.get(0)?,
                base_id: r.get(1)?,
                name: r.get(2)?,
                icon: r.get(3)?,
                plugin_id: r.get(4)?,
                db_table_name: r.get(5)?,
            })
        },
    )
    .optional()
}

pub fn rename(c: &Connection, id: &str, name: &str) -> rusqlite::Result<usize> {
    c.execute(
        "UPDATE table_meta SET name = ?1, last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
        params![name, id],
    )
}

pub fn count_in_base(c: &Connection, base_id: &str) -> rusqlite::Result<i64> {
    c.query_row("SELECT COUNT(*) FROM table_meta WHERE base_id = ?1 AND deleted_time IS NULL", [base_id], |r| r.get(0))
}

/// `(id, name)` of the base's tables, oldest first.
/// `all`: also the ones in the trash.
pub fn list_in_base(c: &Connection, base_id: &str, all: bool) -> rusqlite::Result<Vec<(String, String)>> {
    let mut st = c.prepare(if all {
        "SELECT id, name FROM table_meta WHERE base_id = ?1 ORDER BY rowid"
    } else {
        "SELECT id, name FROM table_meta WHERE base_id = ?1 AND deleted_time IS NULL ORDER BY rowid"
    })?;
    let rows = st.query_map([base_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
    rows
}

pub fn delete(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM table_meta WHERE id = ?1", [id])
}

pub fn names_in_base(c: &Connection, base_id: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare("SELECT name FROM table_meta WHERE base_id = ?1 AND deleted_time IS NULL")?;
    let rows = st.query_map([base_id], |r| r.get(0))?.collect();
    rows
}
