use rusqlite::Connection;

use super::field_service::add_field;
use super::{node_service, order, require_base, require_table};
use crate::models::{FieldType, TableDto, TableRef};
use crate::server::constants::{DEFAULT_TABLE_PREFIX, NEW_TABLE_ROWS, PRIMARY_FIELD_NAME};
use crate::server::ids::{new_id, TABLE};
use crate::server::repos::{field_repo, node_repo, record_repo, table_repo, view_repo};
use crate::server::{validate, AppResult};

/// One transaction: metadata, physical table, primary "Name" field, sidebar node, empty rows.
pub fn create_table(
    c: &mut Connection,
    base_id: &str,
    parent_id: Option<&str>,
    name: Option<String>,
) -> AppResult<TableDto> {
    require_base(c, base_id)?;
    if let Some(p) = parent_id {
        node_service::require_folder(c, base_id, p)?;
    }
    let name = match name {
        Some(n) => validate::name(&n)?,
        None => format!("{DEFAULT_TABLE_PREFIX} {}", table_repo::count_in_base(c, base_id)? + 1),
    };

    let id = new_id(TABLE);
    let db_table_name = format!("t_{id}");
    let tx = c.transaction()?;
    table_repo::insert(&tx, &id, base_id, &name, &db_table_name)?;
    record_repo::create_table(&tx, &db_table_name)?;
    add_field(&tx, &id, &db_table_name, PRIMARY_FIELD_NAME, FieldType::SingleLineText, None, true)?;
    let order = order::between(node_repo::max_order(&tx, base_id, parent_id)?, None);
    node_repo::insert(&tx, base_id, parent_id, node_repo::TABLE, &id, order)?;
    view_repo::insert_default(&tx, &id)?;
    for _ in 0..NEW_TABLE_ROWS {
        record_repo::insert(&tx, &db_table_name)?;
    }
    tx.commit()?;
    get_table(c, &id)
}

pub fn get_table(c: &Connection, table_id: &str) -> AppResult<TableDto> {
    let t = require_table(c, table_id)?;
    let rows = field_repo::list(c, table_id)?;
    let ok = super::computed::build(c, &rows, &t.db_table_name)?;
    let fields = rows
        .into_iter()
        .map(|mut f| {
            f.dto.has_error = f.dto.field_type.is_computed() && !ok.contains_key(&f.dto.id);
            f.dto
        })
        .collect();
    Ok(TableDto { id: t.id, base_id: t.base_id, name: t.name, icon: t.icon, plugin_id: t.plugin_id, fields })
}

pub fn rename_table(c: &Connection, table_id: &str, name: &str) -> AppResult<()> {
    require_table(c, table_id)?;
    table_repo::rename(c, table_id, &validate::name(name)?)?;
    Ok(())
}

pub fn list_tables(c: &Connection, base_id: &str) -> AppResult<Vec<TableRef>> {
    require_base(c, base_id)?;
    Ok(table_repo::list_in_base(c, base_id)?.into_iter().map(|(id, name)| TableRef { id, name }).collect())
}
