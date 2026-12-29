use rusqlite::Connection;

use super::names::uniq_name;
use super::order;
use super::space_service::require_space;
use crate::models::{BaseDto, BaseListItem};
use crate::server::constants::DEFAULT_BASE_NAME;
use crate::server::repos::{base_repo, visit_repo};
use crate::server::{validate, AppError, AppResult};

pub fn require_base(c: &Connection, id: &str) -> AppResult<BaseDto> {
    base_repo::get(c, id)?.ok_or(AppError::NotFound("base"))
}

pub fn list_bases(c: &Connection, space_id: &str) -> AppResult<Vec<BaseListItem>> {
    require_space(c, space_id)?;
    Ok(base_repo::list_in_space(c, space_id)?)
}

/// New base at the end of the space; the name is unique within the space.
pub fn create_base(c: &Connection, space_id: &str, name: Option<String>) -> AppResult<BaseDto> {
    require_space(c, space_id)?;
    let name = match name {
        Some(n) => validate::name(&n)?,
        None => DEFAULT_BASE_NAME.to_string(),
    };
    let name = uniq_name(&name, &base_repo::names_in_space(c, space_id)?);
    let order = order::between(base_repo::max_order(c, space_id)?, None);
    Ok(base_repo::insert(c, space_id, &name, order)?)
}

pub fn rename_base(c: &Connection, base_id: &str, name: &str) -> AppResult<BaseDto> {
    let mut base = require_base(c, base_id)?;
    base.name = validate::name(name)?;
    base_repo::rename(c, base_id, &base.name)?;
    Ok(base)
}

/// Opening a base records it (its "last opened") and its space (the one to reopen after login).
pub fn open_base(c: &mut Connection, base_id: &str) -> AppResult<BaseDto> {
    let base = require_base(c, base_id)?;
    let tx = c.transaction()?;
    visit_repo::touch(&tx, visit_repo::BASE, &base.id, &base.space_id)?;
    visit_repo::touch(&tx, visit_repo::SPACE, &base.space_id, "")?;
    tx.commit()?;
    Ok(base)
}

pub fn delete_base(c: &mut Connection, base_id: &str) -> AppResult<()> {
    require_base(c, base_id)?;
    let tx = c.transaction()?;
    super::purge::purge_base(&tx, base_id)?;
    Ok(tx.commit()?)
}
