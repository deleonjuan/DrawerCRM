use std::collections::HashSet;

use rusqlite::Connection;

use super::{names::uniq_name, order, require_table};
use crate::models::{ViewSummary, ViewType, FieldDto, FilterGroup, FilterItem, FilterOperator, GroupItem, SortItem, ViewDto, ViewOptions, MAX_FROZEN, MAX_COLUMN_PX, MIN_COLUMN_PX};
use crate::server::constants::{MAX_FILTER_CONDITIONS, MAX_FILTER_DEPTH, MAX_GROUPS, MAX_SORTS, MAX_TEXT_CHARS};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::{view_repo, visit_repo};
use crate::server::{validate, AppError, AppResult};

/// The table's default view, created the first time it's asked for (tables made before views
/// existed get one here, so no data migration is needed).
pub fn default_view(c: &Connection, table_id: &str) -> AppResult<ViewDto> {
    require_table(c, table_id)?;
    match view_repo::first_for_table(c, table_id)? {
        Some(v) => Ok(v),
        None => Ok(view_repo::insert_default(c, table_id)?),
    }
}

/// The tabs: every view of the table in order (the default one is made if it has none yet).
pub fn list_views(c: &Connection, table_id: &str) -> AppResult<Vec<ViewSummary>> {
    default_view(c, table_id)?;
    Ok(view_repo::summaries(c, table_id)?)
}

/// One view.
pub fn get_view(c: &Connection, view_id: &str) -> AppResult<ViewDto> {
    let v = view_repo::get(c, view_id)?.ok_or(AppError::NotFound("view"))?;
    require_table(c, &v.table_id)?;
    Ok(v)
}

/// The view to open a table on: the last one visited, else the first.
pub fn last_view(c: &Connection, table_id: &str) -> AppResult<ViewDto> {
    let first = default_view(c, table_id)?;
    if let Some(id) = visit_repo::latest(c, visit_repo::VIEW, table_id)? {
        if let Some(v) = view_repo::get(c, &id)?.filter(|v| v.table_id == table_id) {
            return Ok(v);
        }
    }
    Ok(first)
}

pub fn visit_view(c: &Connection, view_id: &str) -> AppResult<()> {
    let v = get_view(c, view_id)?;
    Ok(visit_repo::touch(c, visit_repo::VIEW, &v.id, &v.table_id)?)
}

/// A view that belongs to `table_id`.
pub fn view_of_table(c: &Connection, table_id: &str, view_id: &str) -> AppResult<ViewDto> {
    get_view(c, view_id).and_then(|v| if v.table_id == table_id { Ok(v) } else { Err(AppError::NotFound("view")) })
}

/// A new, empty view after the last one ("Grid view 2", …).
pub fn create_view(c: &Connection, table_id: &str, name: Option<String>, view_type: ViewType) -> AppResult<ViewDto> {
    default_view(c, table_id)?;
    let views = view_repo::list_for_table(c, table_id)?;
    let name = match name {
        Some(n) => validate::name(&n)?,
        None => uniq_name(view_type.default_name(), &views.iter().map(|v| v.name.clone()).collect::<Vec<_>>()),
    };
    let order = order::between(views.last().map(|v| v.order), None);
    let mut view = view_repo::insert(c, table_id, &name, view_type, order, None)?;
    if view_type == ViewType::Kanban {
        // Starts stacked by the table's first single select (none: the board asks for one).
        let stack = field_repo::list(c, table_id)?.into_iter().find(|f| f.dto.field_type == crate::models::FieldType::SingleSelect);
        view.options.stack_field_id = stack.map(|f| f.dto.id);
        view_repo::save(c, &view)?;
    }
    if view_type == ViewType::Calendar {
        // Starts on the first date you can move records by, else a created/modified time.
        let fields = field_repo::list(c, table_id)?;
        let pick = fields
            .iter()
            .find(|f| f.dto.field_type == crate::models::FieldType::Date)
            .or_else(|| fields.iter().find(|f| f.dto.field_type.is_date_like()));
        view.options.date_field_id = pick.map(|f| f.dto.id.clone());
        view_repo::save(c, &view)?;
    }
    Ok(view)
}

/// A copy named "<name> copy" right after the original, with its filter, sort, group, columns and options.
pub fn duplicate_view(c: &Connection, view_id: &str) -> AppResult<ViewDto> {
    let src = get_view(c, view_id)?;
    let views = view_repo::list_for_table(c, &src.table_id)?;
    let name = uniq_name(&format!("{} copy", src.name), &views.iter().map(|v| v.name.clone()).collect::<Vec<_>>());
    let next = views.iter().find(|v| v.order > src.order).map(|v| v.order);
    Ok(view_repo::insert(c, &src.table_id, &name, src.view_type, order::between(Some(src.order), next), Some(&src))?)
}

pub fn rename_view(c: &Connection, view_id: &str, name: &str) -> AppResult<ViewDto> {
    let mut v = get_view(c, view_id)?;
    v.name = validate::name(name)?;
    view_repo::rename(c, view_id, &v.name)?;
    Ok(v)
}

/// Puts the view before `before_id` (last when None).
pub fn move_view(c: &Connection, view_id: &str, before_id: Option<&str>) -> AppResult<ViewSummary> {
    let v = get_view(c, view_id)?;
    let others: Vec<ViewDto> = view_repo::list_for_table(c, &v.table_id)?.into_iter().filter(|x| x.id != view_id).collect();
    let at = match before_id {
        Some(b) => others.iter().position(|x| x.id == b).ok_or(AppError::Invalid("That view isn't in this table".into()))?,
        None => others.len(),
    };
    let order = order::between(at.checked_sub(1).map(|i| others[i].order), others.get(at).map(|x| x.order));
    view_repo::set_order(c, view_id, order)?;
    Ok(ViewSummary { id: v.id, name: v.name, view_type: v.view_type, order })
}

/// Deletes a view for good (views aren't in the trash). A table keeps at least one.
pub fn delete_view(c: &Connection, view_id: &str) -> AppResult<()> {
    let v = get_view(c, view_id)?;
    if view_repo::count_for_table(c, &v.table_id)? <= 1 {
        return Err(AppError::Invalid("A table needs at least one view".into()));
    }
    view_repo::delete(c, view_id)?;
    crate::server::repos::visit_repo::delete(c, visit_repo::VIEW, view_id)?;
    Ok(())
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
                if !FilterOperator::for_type(f.dto.field_type).contains(&cond.operator) {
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

/// Row height and frozen columns. The frozen count is kept within 1..=`MAX_FROZEN`: it counts the
/// shown fields from the left, so nothing needs cleaning when a field goes.
pub fn set_options(c: &Connection, view_id: &str, mut options: ViewOptions) -> AppResult<ViewDto> {
    let (mut view, fields) = require_view(c, view_id)?;
    options.frozen_count = options.frozen_count.clamp(1, MAX_FROZEN);
    if let Some(id) = &options.stack_field_id {
        let ok = fields.iter().any(|f| f.dto.id == *id && f.dto.field_type == crate::models::FieldType::SingleSelect);
        if !ok {
            return Err(AppError::Invalid("A board is stacked by a single select field".into()));
        }
    }
    if let Some(id) = &options.date_field_id {
        if !fields.iter().any(|f| f.dto.id == *id && f.dto.field_type.is_date_like()) {
            return Err(AppError::Invalid("A calendar is placed by a date field".into()));
        }
    }
    view.options = options;
    view_repo::save(c, &view)?;
    Ok(view)
}

/// Group the records by up to `MAX_GROUPS` fields (the query orders by them first).
pub fn set_group(c: &Connection, view_id: &str, group: Vec<GroupItem>) -> AppResult<ViewDto> {
    let (mut view, fields) = require_view(c, view_id)?;
    if group.len() > MAX_GROUPS {
        return Err(AppError::Invalid(format!("You can group by at most {MAX_GROUPS} fields")));
    }
    let mut seen = HashSet::new();
    for g in &group {
        let f = field(&fields, &g.field_id)?;
        if !f.dto.field_type.is_groupable() {
            return Err(AppError::Invalid(format!("{} can't be used to group", f.dto.name)));
        }
        if !seen.insert(g.field_id.as_str()) {
            return Err(AppError::Invalid("Each field can only be grouped once".into()));
        }
    }
    view.group = group;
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

/// After a field changed: drop its filter conditions that no longer make sense (all of them when its
/// type changed, else only operators the type doesn't have) and any group left empty.
pub fn prune_field(c: &Connection, f: &FieldDto, type_changed: bool) -> AppResult<()> {
    fn prune(g: &mut FilterGroup, f: &FieldDto, all: bool) {
        g.items.retain(|i| match i {
            FilterItem::Condition(c) => c.field_id != f.id || (!all && FilterOperator::for_type(f.field_type).contains(&c.operator)),
            FilterItem::Group(_) => true,
        });
        for i in &mut g.items {
            if let FilterItem::Group(inner) = i {
                prune(inner, f, all);
            }
        }
        g.items.retain(|i| !matches!(i, FilterItem::Group(g) if g.items.is_empty()));
    }
    default_view(c, &f.table_id)?;
    for mut view in view_repo::list_for_table(c, &f.table_id)? {
        if !f.field_type.is_groupable() {
            view.group.retain(|g| g.field_id != f.id);
        }
        // A board stacked by a field that is no longer a single select has no columns left.
        if f.field_type != crate::models::FieldType::SingleSelect && view.options.stack_field_id.as_deref() == Some(f.id.as_str()) {
            view.options.stack_field_id = None;
        }
        if !f.field_type.is_date_like() && view.options.date_field_id.as_deref() == Some(f.id.as_str()) {
            view.options.date_field_id = None;
        }
        if let Some(g) = &mut view.filter {
            prune(g, f, type_changed);
            if g.items.is_empty() {
                view.filter = None;
            }
        }
        view_repo::save(c, &view)?;
    }
    Ok(())
}

/// Column width in px, clamped.
pub fn set_column_width(c: &Connection, view_id: &str, field_id: &str, width: u32) -> AppResult<ViewDto> {
    let (mut view, fields) = require_view(c, view_id)?;
    field(&fields, field_id)?;
    view.column_meta.entry(field_id.to_string()).or_default().width = Some(width.clamp(MIN_COLUMN_PX, MAX_COLUMN_PX));
    view_repo::save(c, &view)?;
    Ok(view)
}

/// A field is going away: drop its filter conditions (and groups left empty), sorts and column settings.
pub fn remove_field_refs(c: &Connection, table_id: &str, field_id: &str) -> AppResult<()> {
    fn prune(g: &mut FilterGroup, field_id: &str) {
        g.items.retain(|i| !matches!(i, FilterItem::Condition(c) if c.field_id == field_id));
        for i in &mut g.items {
            if let FilterItem::Group(inner) = i {
                prune(inner, field_id);
            }
        }
        g.items.retain(|i| !matches!(i, FilterItem::Group(g) if g.items.is_empty()));
    }
    for mut view in view_repo::list_for_table(c, table_id)? {
        if let Some(g) = &mut view.filter {
            prune(g, field_id);
            if g.items.is_empty() {
                view.filter = None;
            }
        }
        view.sort.retain(|s| s.field_id != field_id);
        view.group.retain(|g| g.field_id != field_id);
        if view.options.stack_field_id.as_deref() == Some(field_id) {
            view.options.stack_field_id = None;
        }
        if view.options.date_field_id.as_deref() == Some(field_id) {
            view.options.date_field_id = None;
        }
        view.column_meta.remove(field_id);
        view_repo::save(c, &view)?;
    }
    Ok(())
}
