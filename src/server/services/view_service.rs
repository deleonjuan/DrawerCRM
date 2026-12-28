use std::collections::HashSet;

use rusqlite::Connection;

use super::require_table;
use crate::models::{FilterGroup, FilterItem, FilterOperator, SortItem, ViewDto};
use crate::server::constants::{MAX_FILTER_CONDITIONS, MAX_FILTER_DEPTH, MAX_SORTS, MAX_TEXT_CHARS};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::view_repo;
use crate::server::{AppError, AppResult};

/// The table's default view, created the first time it's asked for (tables made before views
/// existed get one here, so no data migration is needed).
pub fn default_view(c: &Connection, table_id: &str) -> AppResult<ViewDto> {
    require_table(c, table_id)?;
    match view_repo::first_for_table(c, table_id)? {
        Some(v) => Ok(v),
        None => Ok(view_repo::insert_default(c, table_id)?),
    }
}

fn require_view(c: &Connection, view_id: &str) -> AppResult<(ViewDto, Vec<FieldRow>)> {
    let view = view_repo::get(c, view_id)?.ok_or(AppError::NotFound("view"))?;
    let fields = field_repo::list(c, &view.table_id)?;
    Ok((view, fields))
}

fn field<'a>(fields: &'a [FieldRow], id: &str) -> AppResult<&'a FieldRow> {
    fields.iter().find(|f| f.dto.id == id).ok_or(AppError::Invalid("That field isn't in this table".into()))
}

/// Checks every condition against the table's fields and drops values operators don't use.
fn clean_group(group: &mut FilterGroup, fields: &[FieldRow]) -> AppResult<()> {
    for item in &mut group.items {
        match item {
            FilterItem::Condition(cond) => {
                let f = field(fields, &cond.field_id)?;
                if !FilterOperator::for_type(f.dto.filter_type()).contains(&cond.operator) {
                    return Err(AppError::Invalid(format!("\"{}\" can't be used on {}", cond.operator.label(), f.dto.name)));
                }
                if !cond.operator.needs_value() {
                    cond.value = None;
                } else if cond.value.as_deref().is_some_and(|v| v.chars().count() > MAX_TEXT_CHARS) {
                    return Err(AppError::Invalid("Filter value is too long".into()));
                }
            }
            FilterItem::Group(inner) => clean_group(inner, fields)?,
        }
    }
    // A nested group left empty is meaningless.
    group.items.retain(|i| !matches!(i, FilterItem::Group(g) if g.items.is_empty()));
    Ok(())
}

pub fn set_filter(c: &Connection, view_id: &str, filter: Option<FilterGroup>) -> AppResult<ViewDto> {
    let (mut view, fields) = require_view(c, view_id)?;
    view.filter = match filter {
        Some(mut g) => {
            if g.depth() > MAX_FILTER_DEPTH {
                return Err(AppError::Invalid("Condition groups can't be nested that deep".into()));
            }
            if g.condition_count() > MAX_FILTER_CONDITIONS {
                return Err(AppError::Invalid(format!("A filter can have at most {MAX_FILTER_CONDITIONS} conditions")));
            }
            clean_group(&mut g, &fields)?;
            (!g.items.is_empty()).then_some(g)
        }
        None => None,
    };
    view_repo::save(c, &view)?;
    Ok(view)
}

pub fn set_sort(c: &Connection, view_id: &str, sort: Vec<SortItem>) -> AppResult<ViewDto> {
    let (mut view, fields) = require_view(c, view_id)?;
    if sort.len() > MAX_SORTS {
        return Err(AppError::Invalid(format!("You can sort by at most {MAX_SORTS} fields")));
    }
    let mut seen = HashSet::new();
    for s in &sort {
        field(&fields, &s.field_id)?;
        if !seen.insert(s.field_id.as_str()) {
            return Err(AppError::Invalid("Each field can only be sorted once".into()));
        }
    }
    view.sort = sort;
    view_repo::save(c, &view)?;
    Ok(view)
}

/// Hide or show columns. The primary column can't be hidden (it identifies the row).
pub fn set_hidden(c: &Connection, view_id: &str, field_ids: &[String], hidden: bool) -> AppResult<ViewDto> {
    let (mut view, fields) = require_view(c, view_id)?;
    for id in field_ids {
        let f = field(&fields, id)?;
        if hidden && f.dto.is_primary {
            return Err(AppError::Invalid("The primary field can't be hidden".into()));
        }
        view.column_meta.entry(id.clone()).or_default().hidden = hidden;
    }
    view_repo::save(c, &view)?;
    Ok(view)
}
