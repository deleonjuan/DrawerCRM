//! Notes, calls and meetings on a record. They are only reachable through a live record: one in the
//! trash has no timeline until it is restored, and its entries go when it is purged.
use rusqlite::Connection;

use super::require_table;
use crate::models::{EntryDto, EntryKind};
use crate::server::constants::{MAX_LONG_TEXT_CHARS, MAX_NAME_CHARS};
use crate::server::repos::{entry_repo, record_repo};
use crate::server::{validate, AppError, AppResult};

fn require_live_record(c: &Connection, table_id: &str, record_id: &str) -> AppResult<()> {
    let t = require_table(c, table_id)?;
    if record_repo::count_existing(c, &t.db_table_name, &[record_id.to_string()])? != 1 {
        return Err(AppError::NotFound("record"));
    }
    Ok(())
}

fn clean(title: Option<String>, body: &str, occurred: Option<String>) -> AppResult<(Option<String>, String, Option<String>)> {
    let body = body.trim_end().to_string();
    if body.trim().is_empty() {
        return Err(AppError::Invalid("Write something first".into()));
    }
    if body.chars().count() > MAX_LONG_TEXT_CHARS {
        return Err(AppError::Invalid(format!("That's longer than {MAX_LONG_TEXT_CHARS} characters")));
    }
    let title = title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if title.as_deref().is_some_and(|t| t.chars().count() > MAX_NAME_CHARS || t.chars().any(char::is_control)) {
        return Err(AppError::Invalid("The title is too long".into()));
    }
    // A date and time, like 2024-03-05T10:30 (a planned meeting may be in the future).
    let occurred = occurred.map(|o| validate::iso_date(&o)).transpose()?;
    Ok((title, body, occurred))
}

pub fn add_entry(
    c: &Connection,
    table_id: &str,
    record_id: &str,
    kind: EntryKind,
    title: Option<String>,
    body: String,
    occurred_time: Option<String>,
) -> AppResult<EntryDto> {
    require_live_record(c, table_id, record_id)?;
    let (title, body, occurred) = clean(title, &body, occurred_time)?;
    Ok(entry_repo::insert(c, table_id, record_id, kind, title.as_deref(), &body, occurred.as_deref())?)
}

pub fn list_entries(c: &Connection, table_id: &str, record_id: &str, kinds: &[EntryKind]) -> AppResult<Vec<EntryDto>> {
    require_live_record(c, table_id, record_id)?;
    Ok(entry_repo::list_for_record(c, table_id, record_id, kinds)?)
}

pub fn edit_entry(c: &Connection, entry_id: &str, title: Option<String>, body: String, occurred_time: String) -> AppResult<EntryDto> {
    let (old, table_id) = entry_repo::get(c, entry_id)?.ok_or(AppError::NotFound("entry"))?;
    require_live_record(c, &table_id, &old.record_id)?;
    let (title, body, occurred) = clean(title, &body, Some(occurred_time))?;
    entry_repo::update(c, entry_id, title.as_deref(), &body, &occurred.unwrap_or(old.occurred_time))?;
    Ok(entry_repo::get(c, entry_id)?.map(|(e, _)| e).ok_or(AppError::NotFound("entry"))?)
}

pub fn delete_entry(c: &Connection, entry_id: &str) -> AppResult<()> {
    let (old, table_id) = entry_repo::get(c, entry_id)?.ok_or(AppError::NotFound("entry"))?;
    require_live_record(c, &table_id, &old.record_id)?;
    entry_repo::delete(c, entry_id)?;
    Ok(())
}
