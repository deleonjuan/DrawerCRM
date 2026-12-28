use rusqlite::Connection;

use super::{order, require_table};
use crate::models::{FieldDto, FieldType};
use crate::server::constants::DEFAULT_FIELD_PREFIX;
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::record_repo;
use crate::server::{validate, AppError, AppResult};

/// Insert the field row and its physical column. Run inside the caller's transaction.
pub(super) fn add_field(
    c: &Connection,
    table_id: &str,
    db_table_name: &str,
    name: &str,
    field_type: FieldType,
    is_primary: bool,
) -> AppResult<FieldRow> {
    let order = order::between(field_repo::max_order(c, table_id)?, None);
    let row = field_repo::insert(c, table_id, name, field_type, is_primary, order)?;
    record_repo::add_column(c, db_table_name, &row.db_field_name, field_type.db_field_type())?;
    Ok(row)
}

pub fn create_field(c: &mut Connection, table_id: &str, name: Option<String>, field_type: FieldType) -> AppResult<FieldDto> {
    let table = require_table(c, table_id)?;
    let name = match name {
        Some(n) => validate::name(&n)?,
        None => format!("{DEFAULT_FIELD_PREFIX} {}", field_repo::count(c, table_id)? + 1),
    };
    let tx = c.transaction()?;
    let row = add_field(&tx, table_id, &table.db_table_name, &name, field_type, false)?;
    tx.commit()?;
    Ok(row.dto)
}

/// Metadata only: the physical column keeps its name, so no DDL runs.
pub fn rename_field(c: &Connection, field_id: &str, name: &str) -> AppResult<FieldDto> {
    let mut row = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    let name = validate::name(name)?;
    field_repo::rename(c, field_id, &name)?;
    row.dto.name = name;
    Ok(row.dto)
}
