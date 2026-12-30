//! Link fields: reading titles, writing edges (both directions), candidates.
use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::require_table;
use crate::models::{CellValue, FieldOptions, FieldType, LinkRef, RecordDto};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::table_repo::TableRow;
use crate::server::repos::{link_repo, record_repo};
use crate::server::{AppError, AppResult};

pub const MAX_LINKS_PER_CELL: usize = 500;

/// What a link field points at: its settings plus the foreign table and its primary column.
pub struct Target {
    pub relationship: crate::models::Relationship,
    pub symmetric: Option<String>,
    pub table: TableRow,
    /// Physical column of the foreign primary field (a link's title).
    pub title_col: String,
}

pub fn target(c: &Connection, f: &FieldRow) -> AppResult<Target> {
    let Some(FieldOptions::Link { foreign_table_id, relationship, symmetric_field_id, title_field_id, .. }) = &f.dto.options else {
        return Err(AppError::Invalid("Not a link field".into()));
    };
    let table = require_table(c, foreign_table_id)?;
    // The chosen label field, or the primary one (also when the chosen one has been deleted).
    let foreign_fields = field_repo::list(c, foreign_table_id)?;
    let title_col = foreign_fields
        .iter()
        .find(|p| title_field_id.as_ref().is_some_and(|id| p.dto.id == *id))
        .or_else(|| foreign_fields.iter().find(|p| p.dto.is_primary))
        .map(|p| p.db_field_name.clone())
        .ok_or(AppError::NotFound("field"))?;
    Ok(Target { relationship: *relationship, symmetric: symmetric_field_id.clone(), table, title_col })
}

/// Fills every link cell of `records` (the page just read): one edge query and one title query
/// per link field.
pub fn fill(c: &Connection, fields: &[FieldRow], records: &mut [RecordDto]) -> AppResult<()> {
    let ids: Vec<String> = records.iter().map(|r| r.id.clone()).collect();
    for f in fields.iter().filter(|f| f.dto.field_type == FieldType::Link) {
        let t = target(c, f)?;
        let edges = link_repo::edges_for(c, &f.dto.id, &ids)?;
        let to: Vec<String> = edges.iter().map(|(_, to)| to.clone()).collect::<HashSet<_>>().into_iter().collect();
        let titles = record_repo::titles(c, &t.table.db_table_name, &t.title_col, &to)?;
        let mut by_record: HashMap<&str, Vec<LinkRef>> = HashMap::new();
        for (from, to) in &edges {
            // A linked record in the trash has no title here: it stays hidden until restored.
            let Some(title) = titles.get(to).cloned() else { continue };
            by_record.entry(from).or_default().push(LinkRef { id: to.clone(), title });
        }
        for r in records.iter_mut() {
            let links = by_record.remove(r.id.as_str()).unwrap_or_default();
            r.cells.insert(f.dto.id.clone(), if links.is_empty() { CellValue::Null } else { CellValue::Links(links) });
        }
    }
    Ok(())
}

/// Replaces the links of `record_id` under `field`, and the mirror links under its symmetric
/// field. Keeps the relationship true: one-sided relationships hold at most one link, and a record
/// that may be linked from only one record is moved off its previous owner.
/// Runs inside the caller's transaction.
pub fn set_links(c: &Connection, table: &TableRow, field: &FieldRow, record_id: &str, links: Vec<LinkRef>) -> AppResult<CellValue> {
    if record_repo::count_existing(c, &table.db_table_name, &[record_id.to_string()])? != 1 {
        return Err(AppError::NotFound("record"));
    }
    let t = target(c, field)?;
    let mut ids: Vec<String> = Vec::new();
    for l in links {
        if !ids.contains(&l.id) {
            ids.push(l.id);
        }
    }
    if ids.len() > MAX_LINKS_PER_CELL {
        return Err(AppError::Invalid(format!("A cell can link at most {MAX_LINKS_PER_CELL} records")));
    }
    if t.relationship.single() && ids.len() > 1 {
        return Err(AppError::Invalid("This field can link only one record".into()));
    }
    if record_repo::count_existing(c, &t.table.db_table_name, &ids)? != ids.len() {
        return Err(AppError::Invalid("A linked record doesn't exist".into()));
    }
    let old: Vec<String> = link_repo::edges_for(c, &field.dto.id, &[record_id.to_string()])?.into_iter().map(|(_, to)| to).collect();
    let mut touched_here = vec![record_id.to_string()];
    let mut touched_there: Vec<String> = old.iter().chain(&ids).cloned().collect();

    if t.relationship.exclusive_targets() {
        for to in &ids {
            for owner in link_repo::owners(c, &field.dto.id, to)?.into_iter().filter(|o| o != record_id) {
                link_repo::delete(c, &field.dto.id, &owner, to)?;
                if let Some(s) = &t.symmetric {
                    link_repo::delete(c, s, to, &owner)?;
                }
                touched_here.push(owner);
            }
        }
    }

    link_repo::clear_from(c, &field.dto.id, record_id)?;
    for to in &ids {
        link_repo::append(c, &field.dto.id, record_id, to)?;
    }
    if let Some(s) = &t.symmetric {
        for gone in old.iter().filter(|o| !ids.contains(o)) {
            link_repo::delete(c, s, gone, record_id)?;
        }
        for to in ids.iter().filter(|i| !old.contains(i)) {
            link_repo::append(c, s, to, record_id)?;
        }
    }
    record_repo::touch(c, &table.db_table_name, &touched_here)?;
    record_repo::touch(c, &t.table.db_table_name, &touched_there)?;

    let titles = record_repo::titles(c, &t.table.db_table_name, &t.title_col, &ids)?;
    let out: Vec<LinkRef> = ids.into_iter().map(|id| LinkRef { title: titles.get(&id).cloned().unwrap_or_default(), id }).collect();
    Ok(if out.is_empty() { CellValue::Null } else { CellValue::Links(out) })
}

/// Records the field can link to, by primary field text.
pub fn candidates(c: &Connection, field_id: &str, search: &str, offset: u32, limit: u32) -> AppResult<Vec<LinkRef>> {
    let f = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    let t = target(c, &f)?;
    let limit = limit.min(crate::server::constants::MAX_PAGE_SIZE);
    Ok(record_repo::search_titles(c, &t.table.db_table_name, &t.title_col, search.trim(), offset, limit)?
        .into_iter()
        .map(|(id, title)| LinkRef { id, title })
        .collect())
}

/// A duplicated record keeps the links of `old` (unless the field lets a record be linked from only
/// one place, where a copy would take them from the original).
pub fn copy_links(c: &Connection, field: &FieldRow, old: &str, new: &str) -> AppResult<()> {
    let Some(FieldOptions::Link { relationship, symmetric_field_id, .. }) = &field.dto.options else { return Ok(()) };
    if relationship.exclusive_targets() {
        return Ok(());
    }
    for (_, to) in link_repo::edges_for(c, &field.dto.id, &[old.to_string()])? {
        link_repo::append(c, &field.dto.id, new, &to)?;
        if let Some(s) = symmetric_field_id {
            link_repo::append(c, s, &to, new)?;
        }
    }
    Ok(())
}

/// Records of the field's linked table whose title is one of `titles` (case-insensitive); the
/// titles with no match come back separately.
pub fn resolve_titles(c: &Connection, field: &FieldRow, titles: &[String]) -> AppResult<(Vec<LinkRef>, Vec<String>)> {
    let t = target(c, field)?;
    let (mut found, mut unknown) = (Vec::new(), Vec::new());
    for title in titles.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match record_repo::id_by_title(c, &t.table.db_table_name, &t.title_col, title)? {
            Some(id) => found.push(LinkRef { id, title: title.to_string() }),
            None => unknown.push(title.to_string()),
        }
    }
    Ok((found, unknown))
}
