use rusqlite::Connection;

use super::names::uniq_name;
use crate::models::SpaceDto;
use crate::server::constants::DEFAULT_SPACE_NAME;
use crate::server::repos::{space_repo, visit_repo};
use crate::server::{validate, AppError, AppResult};

pub fn list_spaces(c: &Connection) -> AppResult<Vec<SpaceDto>> {
    Ok(space_repo::list(c)?)
}

pub(super) fn require_space(c: &Connection, id: &str) -> AppResult<SpaceDto> {
    space_repo::get(c, id)?.ok_or(AppError::NotFound("space"))
}

/// New space; the name is made unique ("Space", "Space 2", …) as in Teable.
pub fn create_space(c: &Connection, name: Option<String>) -> AppResult<SpaceDto> {
    let name = match name {
        Some(n) => validate::name(&n)?,
        None => DEFAULT_SPACE_NAME.to_string(),
    };
    let name = uniq_name(&name, &space_repo::names(c)?);
    Ok(space_repo::insert(c, &name)?)
}

/// The space to open after login: the last one visited, else the first one, else None.
pub fn last_space(c: &Connection) -> AppResult<Option<SpaceDto>> {
    if let Some(id) = visit_repo::latest(c, visit_repo::SPACE, "")? {
        if let Some(space) = space_repo::get(c, &id)? {
            return Ok(Some(space));
        }
    }
    Ok(space_repo::list(c)?.into_iter().next())
}

pub fn visit_space(c: &Connection, space_id: &str) -> AppResult<()> {
    require_space(c, space_id)?;
    Ok(visit_repo::touch(c, visit_repo::SPACE, space_id, "")?)
}

/// The space with all its bases, tables and records.
pub fn delete_space(c: &mut Connection, space_id: &str) -> AppResult<()> {
    require_space(c, space_id)?;
    let tx = c.transaction()?;
    super::purge::purge_space(&tx, space_id)?;
    Ok(tx.commit()?)
}
