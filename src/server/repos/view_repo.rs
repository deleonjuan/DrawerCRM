use rusqlite::types::Type;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::models::ViewDto;
use crate::server::constants::{DEFAULT_VIEW_NAME, VIEW_TYPE_GRID};
use crate::server::ids::{new_id, VIEW};

const COLS: &str = r#"id, table_id, name, filter, sort, column_meta, "group", options"#;

fn json<T: DeserializeOwned + Default>(r: &Row, i: usize) -> rusqlite::Result<T> {
    let raw: Option<String> = r.get(i)?;
    match raw {
        None => Ok(T::default()),
        Some(s) => serde_json::from_str(&s).map_err(|e| rusqlite::Error::FromSqlConversionFailure(i, Type::Text, e.into())),
    }
}

pub fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("view settings serialise")
}

fn from_row(r: &Row) -> rusqlite::Result<ViewDto> {
    Ok(ViewDto {
        id: r.get(0)?,
        table_id: r.get(1)?,
        name: r.get(2)?,
        filter: json(r, 3)?,
        sort: json(r, 4)?,
        column_meta: json(r, 5)?,
        group: json(r, 6)?,
        options: json(r, 7)?,
    })
}

pub fn first_for_table(c: &Connection, table_id: &str) -> rusqlite::Result<Option<ViewDto>> {
    c.query_row(
        &format!(r#"SELECT {COLS} FROM view WHERE table_id = ?1 ORDER BY "order" LIMIT 1"#),
        [table_id],
        from_row,
    )
    .optional()
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<ViewDto>> {
    c.query_row(&format!("SELECT {COLS} FROM view WHERE id = ?1"), [id], from_row).optional()
}

pub fn insert_default(c: &Connection, table_id: &str) -> rusqlite::Result<ViewDto> {
    let id = new_id(VIEW);
    c.execute(
        r#"INSERT INTO view (id, table_id, name, type, "order") VALUES (?1, ?2, ?3, ?4, 1)"#,
        params![id, table_id, DEFAULT_VIEW_NAME, VIEW_TYPE_GRID],
    )?;
    Ok(ViewDto {
        id,
        table_id: table_id.into(),
        name: DEFAULT_VIEW_NAME.into(),
        filter: None,
        sort: Vec::new(),
        column_meta: Default::default(),
        group: Vec::new(),
        options: Default::default(),
    })
}

/// Writes filter, sort, group and column_meta together (the service changes one and passes the rest).
pub fn save(c: &Connection, view: &ViewDto) -> rusqlite::Result<usize> {
    c.execute(
        r#"UPDATE view SET filter = ?1, sort = ?2, column_meta = ?3, "group" = ?4, options = ?5,
                last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?6"#,
        params![
            view.filter.as_ref().map(to_json),
            (!view.sort.is_empty()).then(|| to_json(&view.sort)),
            to_json(&view.column_meta),
            (!view.group.is_empty()).then(|| to_json(&view.group)),
            to_json(&view.options),
            view.id
        ],
    )
}

pub fn delete_for_table(c: &Connection, table_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM view WHERE table_id = ?1", [table_id])
}
