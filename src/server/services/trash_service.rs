//! The trash (plan 08). Deleting marks what goes (the item and everything inside it) with one
//! batch id; restoring clears the marks of a batch; "delete forever" hands the batch to `purge`.
//! Records are marked in their own table; link edges stay in place (hidden with their records).
use rusqlite::Connection;

use super::{purge, view_service};
use crate::models::{TrashItem, TrashKind, TrashScope, Trashed};
use crate::server::constants::TRASH_RETENTION_DAYS;
use crate::server::repos::field_repo;
use crate::server::repos::{base_repo, folder_repo, link_repo, node_repo, record_repo, space_repo, table_repo, trash_repo};
use crate::server::{AppError, AppResult};

fn trashed(batch_id: String, message: String) -> Trashed {
    Trashed { batch_id, message }
}

fn quote(kind: &str, name: &str) -> String {
    format!("{kind} “{name}” deleted")
}

fn space_of_base(c: &Connection, base_id: &str) -> AppResult<String> {
    Ok(base_repo::get(c, base_id)?.ok_or(AppError::NotFound("base"))?.space_id)
}

/// Marks the tables with their fields (and so their links) and, if asked, the folders of a base.
fn mark_base_contents(c: &Connection, batch: &str, base_id: &str) -> AppResult<()> {
    trash_repo::mark(c, "field", batch, "table_id IN (SELECT id FROM table_meta WHERE base_id = ?)", &[base_id])?;
    trash_repo::mark(c, "table_meta", batch, "base_id = ?", &[base_id])?;
    trash_repo::mark(c, "base_node_folder", batch, "base_id = ?", &[base_id])?;
    Ok(())
}

/// Records of `table_id`, by id. Returns the batch to restore them.
pub fn trash_records(c: &mut Connection, table_id: &str, ids: Vec<String>) -> AppResult<Trashed> {
    let t = super::require_table(c, table_id)?;
    let mut live = Vec::new();
    for id in ids {
        if !live.contains(&id) && record_repo::count_existing(c, &t.db_table_name, &[id.clone()])? == 1 {
            live.push(id);
        }
    }
    if live.is_empty() {
        return Err(AppError::Invalid("No records to delete".into()));
    }
    let n = live.len();
    let primary = field_repo::list(c, table_id)?.into_iter().find(|f| f.dto.is_primary);
    let title = match (&primary, n) {
        (Some(p), 1) => record_repo::titles(c, &t.db_table_name, &p.db_field_name, &live)?.into_values().next().unwrap_or_default(),
        _ => String::new(),
    };
    let name = if n == 1 && !title.is_empty() { title } else { format!("{n} record{}", if n == 1 { "" } else { "s" }) };
    let space = space_of_base(c, &t.base_id)?;
    let tx = c.transaction()?;
    let batch = trash_repo::insert(&tx, &space, Some(&t.base_id), TrashKind::Record, table_id, Some(table_id), &name, n)?;
    record_repo::mark_deleted(&tx, &t.db_table_name, &live, &batch)?;
    tx.commit()?;
    Ok(trashed(batch, format!("{n} record{} deleted", if n == 1 { "" } else { "s" })))
}

/// A field (not the primary one) and, for a two-way link, its mirror. Its column and data stay.
pub fn trash_field(c: &mut Connection, field_id: &str) -> AppResult<Trashed> {
    let f = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    if f.dto.is_primary {
        return Err(AppError::Invalid("The primary field can't be deleted".into()));
    }
    let table = super::require_table(c, &f.dto.table_id)?;
    let mut doomed = vec![f];
    if let Some(m) = purge::mirror_of(&doomed[0]).and_then(|id| field_repo::get(c, &id).transpose()) {
        doomed.push(m?);
    }
    let space = space_of_base(c, &table.base_id)?;
    let tx = c.transaction()?;
    let batch = trash_repo::insert(&tx, &space, Some(&table.base_id), TrashKind::Field, field_id, Some(&table.id), &doomed[0].dto.name, 1)?;
    for f in &doomed {
        trash_repo::mark(&tx, "field", &batch, "id = ?", &[&f.dto.id])?;
        // Filters and sorts on it go (they don't come back on restore).
        view_service::remove_field_refs(&tx, &f.dto.table_id, &f.dto.id)?;
    }
    tx.commit()?;
    Ok(trashed(batch, quote("Field", &doomed[0].dto.name)))
}

/// A table, its fields, and the link fields in other tables that point at it.
pub fn trash_table(c: &mut Connection, table_id: &str) -> AppResult<Trashed> {
    let t = super::require_table(c, table_id)?;
    let space = space_of_base(c, &t.base_id)?;
    let links = field_repo::links_to(c, table_id, false)?;
    let tx = c.transaction()?;
    let batch = trash_repo::insert(&tx, &space, Some(&t.base_id), TrashKind::Table, table_id, None, &t.name, 1)?;
    trash_repo::mark(&tx, "table_meta", &batch, "id = ?", &[table_id])?;
    trash_repo::mark(&tx, "field", &batch, "table_id = ?", &[table_id])?;
    for l in &links {
        trash_repo::mark(&tx, "field", &batch, "id = ?", &[&l.dto.id])?;
        view_service::remove_field_refs(&tx, &l.dto.table_id, &l.dto.id)?;
    }
    tx.commit()?;
    Ok(trashed(batch, quote("Table", &t.name)))
}

/// An empty folder.
pub fn trash_folder(c: &mut Connection, folder_id: &str) -> AppResult<Trashed> {
    let base_id = folder_repo::base_of(c, folder_id)?.ok_or(AppError::NotFound("folder"))?;
    let (node_id, _, _) = node_repo::position_of(c, node_repo::FOLDER, folder_id)?.ok_or(AppError::NotFound("folder"))?;
    if node_repo::has_children(c, &node_id)? {
        return Err(AppError::Invalid("Move or delete the tables in this folder first".into()));
    }
    let name = folder_name(c, folder_id)?;
    let space = space_of_base(c, &base_id)?;
    let tx = c.transaction()?;
    let batch = trash_repo::insert(&tx, &space, Some(&base_id), TrashKind::Folder, folder_id, None, &name, 1)?;
    trash_repo::mark(&tx, "base_node_folder", &batch, "id = ?", &[folder_id])?;
    tx.commit()?;
    Ok(trashed(batch, quote("Folder", &name)))
}

fn folder_name(c: &Connection, folder_id: &str) -> AppResult<String> {
    Ok(c.query_row("SELECT name FROM base_node_folder WHERE id = ?1", [folder_id], |r| r.get(0))?)
}

pub fn trash_base(c: &mut Connection, base_id: &str) -> AppResult<Trashed> {
    let base = base_repo::get(c, base_id)?.ok_or(AppError::NotFound("base"))?;
    let tx = c.transaction()?;
    let batch = trash_repo::insert(&tx, &base.space_id, Some(base_id), TrashKind::Base, base_id, None, &base.name, 1)?;
    mark_base_contents(&tx, &batch, base_id)?;
    trash_repo::mark(&tx, "base", &batch, "id = ?", &[base_id])?;
    tx.commit()?;
    Ok(trashed(batch, quote("Base", &base.name)))
}

pub fn trash_space(c: &mut Connection, space_id: &str) -> AppResult<Trashed> {
    let space = space_repo::get(c, space_id)?.ok_or(AppError::NotFound("space"))?;
    let bases = base_repo::ids_in_space(c, space_id, false)?;
    let tx = c.transaction()?;
    let batch = trash_repo::insert(&tx, space_id, None, TrashKind::Space, space_id, None, &space.name, 1)?;
    for b in &bases {
        mark_base_contents(&tx, &batch, b)?;
    }
    trash_repo::mark(&tx, "base", &batch, "space_id = ?", &[space_id])?;
    trash_repo::mark(&tx, "space", &batch, "id = ?", &[space_id])?;
    tx.commit()?;
    Ok(trashed(batch, quote("Space", &space.name)))
}

/// One entry point for the confirmation dialogs.
pub fn trash(c: &mut Connection, kind: crate::models::DeleteKind, id: &str) -> AppResult<Trashed> {
    use crate::models::DeleteKind::*;
    match kind {
        Space => trash_space(c, id),
        Base => trash_base(c, id),
        Table => trash_table(c, id),
        Folder => trash_folder(c, id),
        Field => trash_field(c, id),
    }
}

fn need_alive(what: &str, alive: bool, name: &str) -> AppResult<()> {
    if alive { Ok(()) } else { Err(AppError::Invalid(format!("Restore the {what} “{name}” first"))) }
}

/// Brings a batch back. Its parent has to be out of the trash already (restoring a table needs its
/// base, a record its table…). A folder whose name was taken meanwhile comes back as "name (restored)".
pub fn restore_batch(c: &mut Connection, batch_id: &str) -> AppResult<()> {
    // Restoring what is already back (the toast and Cmd+Z can both ask) changes nothing.
    let Some(b) = trash_repo::get(c, batch_id)? else { return Ok(()) };
    let tx = c.transaction()?;
    let name_of = |sql: &str, id: &str| -> String { tx.query_row(sql, [id], |r| r.get(0)).unwrap_or_default() };
    match b.kind {
        TrashKind::Record | TrashKind::Field => {
            let table_id = b.table_id.clone().unwrap_or_default();
            let t = table_repo::get(&tx, &table_id)?;
            need_alive("table", t.is_some(), &name_of("SELECT name FROM table_meta WHERE id = ?1", &table_id))?;
            if b.kind == TrashKind::Record {
                record_repo::unmark_deleted(&tx, &t.expect("checked").db_table_name, batch_id)?;
            } else {
                trash_repo::unmark(&tx, "field", batch_id)?;
            }
        }
        TrashKind::Table => {
            let base_id = b.base_id.clone().unwrap_or_default();
            need_alive("base", base_repo::exists(&tx, &base_id)?, &name_of("SELECT name FROM base WHERE id = ?1", &base_id))?;
            if let Some(folder) = trash_repo::trashed_parent_folder(&tx, &b.resource_id)? {
                return Err(AppError::Invalid(format!("Restore the folder “{folder}” first")));
            }
            trash_repo::unmark(&tx, "table_meta", batch_id)?;
            trash_repo::unmark(&tx, "field", batch_id)?;
        }
        TrashKind::Folder => {
            let base_id = b.base_id.clone().unwrap_or_default();
            need_alive("base", base_repo::exists(&tx, &base_id)?, &name_of("SELECT name FROM base WHERE id = ?1", &base_id))?;
            restore_folders(&tx, batch_id)?;
        }
        TrashKind::Base => {
            need_alive("space", space_repo::get(&tx, &b.space_id)?.is_some(), &name_of("SELECT name FROM space WHERE id = ?1", &b.space_id))?;
            restore_folders(&tx, batch_id)?;
            for t in ["base", "table_meta", "field"] {
                trash_repo::unmark(&tx, t, batch_id)?;
            }
        }
        TrashKind::Space => {
            restore_folders(&tx, batch_id)?;
            for t in ["space", "base", "table_meta", "field"] {
                trash_repo::unmark(&tx, t, batch_id)?;
            }
        }
    }
    trash_repo::delete(&tx, batch_id)?;
    tx.commit()?;
    Ok(())
}

/// Un-trashes the folders of a batch, renaming one whose name another folder has taken.
fn restore_folders(c: &Connection, batch_id: &str) -> AppResult<()> {
    for id in trash_repo::ids_in_batch(c, "base_node_folder", batch_id)? {
        let base_id = folder_base(c, &id)?;
        let mut name = folder_name(c, &id)?;
        let original = name.clone();
        let mut n = 0;
        while folder_repo::name_taken(c, &base_id, &name, Some(&id))? {
            n += 1;
            name = if n == 1 { format!("{original} (restored)") } else { format!("{original} (restored {n})") };
        }
        if name != original {
            c.execute("UPDATE base_node_folder SET name = ?1 WHERE id = ?2", rusqlite::params![name, id])?;
        }
    }
    trash_repo::unmark(c, "base_node_folder", batch_id)?;
    Ok(())
}

fn folder_base(c: &Connection, folder_id: &str) -> AppResult<String> {
    Ok(c.query_row("SELECT base_id FROM base_node_folder WHERE id = ?1", [folder_id], |r| r.get(0))?)
}

/// "Delete forever" for one batch.
pub fn purge_batch(c: &mut Connection, batch_id: &str) -> AppResult<()> {
    let Some(b) = trash_repo::get(c, batch_id)? else { return Ok(()) };
    let tx = c.transaction()?;
    match b.kind {
        TrashKind::Record => {
            let table = table_repo::get_any(&tx, b.table_id.as_deref().unwrap_or_default())?;
            if let Some(t) = table {
                let ids = record_repo::ids_in_batch(&tx, &t.db_table_name, batch_id)?;
                link_repo::delete_for_records(&tx, &ids)?;
                crate::server::repos::entry_repo::delete_for_records(&tx, &ids)?;
                record_repo::delete_rows(&tx, &t.db_table_name, &ids)?;
            }
        }
        TrashKind::Field => {
            for id in trash_repo::ids_in_batch(&tx, "field", batch_id)? {
                let Some(f) = field_repo::get_any(&tx, &id)? else { continue };
                if let Some(t) = table_repo::get_any(&tx, &f.dto.table_id)? {
                    purge::purge_field(&tx, &f, &t.db_table_name)?;
                }
            }
        }
        TrashKind::Table => purge::purge_table(&tx, &b.resource_id)?,
        TrashKind::Folder => {
            node_repo::delete_resource(&tx, node_repo::FOLDER, &b.resource_id)?;
            folder_repo::delete(&tx, &b.resource_id)?;
        }
        TrashKind::Base => purge::purge_base(&tx, &b.resource_id)?,
        TrashKind::Space => purge::purge_space(&tx, &b.resource_id)?,
    }
    trash_repo::delete(&tx, batch_id)?;
    tx.commit()?;
    Ok(())
}

/// Deletes forever everything `scope` shows.
pub fn empty_trash(c: &mut Connection, scope: &TrashScope) -> AppResult<()> {
    for item in trash_repo::list(c, scope)? {
        purge_batch(c, &item.id)?;
    }
    Ok(())
}

pub fn list_trash(c: &Connection, scope: &TrashScope) -> AppResult<Vec<TrashItem>> {
    Ok(trash_repo::list(c, scope)?)
}

/// Removes for good what has been in the trash longer than the retention period.
pub fn purge_expired(c: &mut Connection) -> AppResult<()> {
    for id in trash_repo::older_than(c, TRASH_RETENTION_DAYS)? {
        purge_batch(c, &id)?;
    }
    Ok(())
}
