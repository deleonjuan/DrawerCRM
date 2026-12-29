//! Deleting for real, with the cascade (plan 07). Every function runs inside the caller's
//! transaction. Plan 08 puts "trash" in front of these; they stay as "delete forever".
use rusqlite::Connection;

use super::{base_service, field_service, node_service, space_service, table_service, view_service};
use crate::models::{DeleteKind, DeleteSummary, FieldType};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::{base_repo, folder_repo, link_repo, node_repo, record_repo, table_repo, view_repo, visit_repo};
use crate::server::{AppError, AppResult};

/// A field's row, its links, its column (not a system one: that belongs to the record table) and
/// its place in the table's view.
pub fn purge_field(c: &Connection, f: &FieldRow, db_table: &str) -> AppResult<()> {
    link_repo::delete_for_field(c, &f.dto.id)?;
    let t = f.dto.field_type;
    if t.has_column() && t.system_column().is_none() {
        record_repo::drop_column(c, db_table, &f.db_field_name)?;
    }
    view_service::remove_field_refs(c, &f.dto.table_id, &f.dto.id)?;
    field_repo::delete(c, &f.dto.id)?;
    Ok(())
}

/// The table, its fields, view, sidebar node and rows, and the link fields in other tables that
/// point at it (fields that used those links are left flagged by the next `get_table`).
pub fn purge_table(c: &Connection, table_id: &str) -> AppResult<()> {
    let table = table_repo::get(c, table_id)?.ok_or(AppError::NotFound("table"))?;
    for link in field_repo::links_to(c, table_id)? {
        let other = table_repo::get(c, &link.dto.table_id)?.ok_or(AppError::NotFound("table"))?;
        purge_field(c, &link, &other.db_table_name)?;
    }
    for f in field_repo::list(c, table_id)? {
        link_repo::delete_for_field(c, &f.dto.id)?;
        field_repo::delete(c, &f.dto.id)?;
    }
    view_repo::delete_for_table(c, table_id)?;
    node_repo::delete_resource(c, node_repo::TABLE, table_id)?;
    record_repo::drop_table(c, &table.db_table_name)?;
    table_repo::delete(c, table_id)?;
    Ok(())
}

pub fn purge_base(c: &Connection, base_id: &str) -> AppResult<()> {
    for (id, _) in table_repo::list_in_base(c, base_id)? {
        purge_table(c, &id)?;
    }
    node_repo::delete_for_base(c, base_id)?;
    folder_repo::delete_for_base(c, base_id)?;
    visit_repo::delete(c, visit_repo::BASE, base_id)?;
    base_repo::delete(c, base_id)?;
    Ok(())
}

pub fn purge_space(c: &Connection, space_id: &str) -> AppResult<()> {
    for id in base_repo::ids_in_space(c, space_id)? {
        purge_base(c, &id)?;
    }
    visit_repo::delete(c, visit_repo::SPACE, space_id)?;
    crate::server::repos::space_repo::delete(c, space_id)?;
    Ok(())
}

fn table_counts(c: &Connection, table_id: &str, s: &mut DeleteSummary) -> AppResult<()> {
    let t = table_repo::get(c, table_id)?.ok_or(AppError::NotFound("table"))?;
    s.tables += 1;
    s.fields += field_repo::list(c, table_id)?.len();
    s.records += record_repo::count(c, &t.db_table_name)? as usize;
    Ok(())
}

fn base_counts(c: &Connection, base_id: &str, s: &mut DeleteSummary) -> AppResult<()> {
    s.bases += 1;
    for (id, _) in table_repo::list_in_base(c, base_id)? {
        table_counts(c, &id, s)?;
    }
    Ok(())
}

/// What `delete` would remove, for the confirmation dialog.
pub fn describe(c: &Connection, kind: DeleteKind, id: &str) -> AppResult<DeleteSummary> {
    let mut s = DeleteSummary::default();
    match kind {
        DeleteKind::Table => table_counts(c, id, &mut s)?,
        DeleteKind::Base => {
            base_service::require_base(c, id)?;
            base_counts(c, id, &mut s)?;
            s.bases = 0; // the base itself isn't worth listing
        }
        DeleteKind::Space => {
            space_service::require_space(c, id)?;
            for b in base_repo::ids_in_space(c, id)? {
                base_counts(c, &b, &mut s)?;
            }
        }
        DeleteKind::Folder => {
            let base = folder_repo::base_of(c, id)?.ok_or(AppError::NotFound("folder"))?;
            let node = node_repo::position_of(c, node_repo::FOLDER, id)?.ok_or(AppError::NotFound("folder"))?;
            let _ = base;
            s.tables = node_repo::has_children(c, &node.0)? as usize;
        }
        DeleteKind::Field => {
            let f = field_repo::get(c, id)?.ok_or(AppError::NotFound("field"))?;
            let mirror = mirror_of(&f);
            s.fields = 1 + usize::from(mirror.is_some());
            let except: Vec<&str> = mirror.iter().map(String::as_str).collect();
            s.dependents = field_repo::count_mentions(c, id, &except)?;
        }
    }
    Ok(s)
}

/// The mirror field of a two-way link.
pub fn mirror_of(f: &FieldRow) -> Option<String> {
    match &f.dto.options {
        Some(crate::models::FieldOptions::Link { symmetric_field_id, .. }) if f.dto.field_type == FieldType::Link => symmetric_field_id.clone(),
        _ => None,
    }
}

/// One entry point for the confirmation dialogs.
pub fn delete(c: &mut Connection, kind: DeleteKind, id: &str) -> AppResult<()> {
    match kind {
        DeleteKind::Space => space_service::delete_space(c, id),
        DeleteKind::Base => base_service::delete_base(c, id),
        DeleteKind::Table => table_service::delete_table(c, id),
        DeleteKind::Folder => node_service::delete_folder(c, id),
        DeleteKind::Field => field_service::delete_field(c, id).map(|_| ()),
    }
}
