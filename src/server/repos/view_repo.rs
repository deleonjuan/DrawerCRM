use rusqlite::types::Type;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::models::{ViewDto, ViewSummary, ViewType};
use crate::server::constants::{DEFAULT_VIEW_NAME, VIEW_TYPE_GRID};
use crate::server::ids::{new_id, VIEW};

const COLS: &str = r#"id, table_id, name, filter, sort, column_meta, "group", options, type, "order""#;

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
        view_type: ViewType::parse(&r.get::<_, String>(8)?).unwrap_or_default(),
        order: r.get(9)?,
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
    insert(c, table_id, DEFAULT_VIEW_NAME, ViewType::Grid, 1.0, None)
}

/// A new view; with `copy_of`, it starts with that view's filter, sort, group, columns and options.
pub fn insert(c: &Connection, table_id: &str, name: &str, view_type: ViewType, order: f64, copy_of: Option<&ViewDto>) -> rusqlite::Result<ViewDto> {
    let id = new_id(VIEW);
    c.execute(
        r#"INSERT INTO view (id, table_id, name, type, "order") VALUES (?1, ?2, ?3, ?4, ?5)"#,
        params![id, table_id, name, view_type.as_str(), order],
    )?;
    let mut view = ViewDto {
        id,
        table_id: table_id.into(),
        name: name.into(),
        view_type,
        order,
        filter: None,
        sort: Vec::new(),
        column_meta: Default::default(),
        group: Vec::new(),
        options: Default::default(),
    };
    if let Some(src) = copy_of {
        view.filter = src.filter.clone();
        view.sort = src.sort.clone();
        view.group = src.group.clone();
        view.column_meta = src.column_meta.clone();
        view.options = src.options.clone();
        save(c, &view)?;
    }
    Ok(view)
}

pub fn list_for_table(c: &Connection, table_id: &str) -> rusqlite::Result<Vec<ViewDto>> {
    let mut st = c.prepare(&format!(r#"SELECT {COLS} FROM view WHERE table_id = ?1 ORDER BY "order", rowid"#))?;
    let rows = st.query_map([table_id], from_row)?.collect();
    rows
}

pub fn summaries(c: &Connection, table_id: &str) -> rusqlite::Result<Vec<ViewSummary>> {
    Ok(list_for_table(c, table_id)?
        .into_iter()
        .map(|v| ViewSummary { id: v.id, name: v.name, view_type: v.view_type, order: v.order })
        .collect())
}

pub fn rename(c: &Connection, id: &str, name: &str) -> rusqlite::Result<usize> {
    c.execute("UPDATE view SET name = ?1, last_modified_time = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2", params![name, id])
}

pub fn set_order(c: &Connection, id: &str, order: f64) -> rusqlite::Result<usize> {
    c.execute(r#"UPDATE view SET "order" = ?1 WHERE id = ?2"#, params![order, id])
}

pub fn delete(c: &Connection, id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM view WHERE id = ?1", [id])
}

pub fn count_for_table(c: &Connection, table_id: &str) -> rusqlite::Result<i64> {
    c.query_row("SELECT COUNT(*) FROM view WHERE table_id = ?1", [table_id], |r| r.get(0))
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
