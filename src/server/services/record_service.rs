use std::collections::HashMap;

use rusqlite::types::Value;
use rusqlite::Connection;

use super::{computed, link_service, record_query, require_table, view_service};
use crate::models::{CellChange, CellEdit, CellValue, FieldDto, FieldType, PasteResult, RecordDetailDto, RecordDto};
use crate::server::constants::{MAX_PAGE_SIZE, MAX_PASTE_CELLS, MAX_TEXT_CHARS};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::record_repo;
use crate::server::repos::table_repo::TableRow;
use crate::server::{validate, AppError, AppResult};

/// Rows of the table as its first view shows them (filtered, sorted), narrowed by `search`.
pub fn list_records(c: &Connection, table_id: &str, offset: u32, limit: u32, search: Option<&str>) -> AppResult<Vec<RecordDto>> {
    let view = view_service::default_view(c, table_id)?;
    list_records_in(c, table_id, &view.id, offset, limit, search, "")
}

/// Rows of the table as that view shows them (its filter, sort and group), narrowed by `search`.
/// `today` is the user's local `YYYY-MM-DD`, for "is today" and the like; empty skips those.
pub fn list_records_in(
    c: &Connection,
    table_id: &str,
    view_id: &str,
    offset: u32,
    limit: u32,
    search: Option<&str>,
    today: &str,
) -> AppResult<Vec<RecordDto>> {
    list_in_range(c, table_id, view_id, offset, limit, search, today, None)
}

/// Most days a calendar asks for at once (six weeks is 42).
pub const MAX_RANGE_DAYS: i64 = 62;

/// The view's rows whose date field `field_id` falls in `from..=to` (ISO dates), or with `range`
/// None, the rows where it is empty. For the calendar, which can't rely on the first page of rows.
pub fn list_records_by_date(
    c: &Connection,
    table_id: &str,
    view_id: &str,
    field_id: &str,
    range: Option<(String, String)>,
    search: Option<&str>,
    today: &str,
) -> AppResult<Vec<RecordDto>> {
    if let Some((from, to)) = &range {
        if from.len() != 10 || to.len() != 10 || validate::iso_date(from).is_err() || validate::iso_date(to).is_err() {
            return Err(AppError::Invalid("That isn't a valid date range".into()));
        }
        let days: f64 = c.query_row("SELECT julianday(?2) - julianday(?1)", [from, to], |r| r.get(0))?;
        if days < 0.0 || days as i64 >= MAX_RANGE_DAYS {
            return Err(AppError::Invalid(format!("A range is 1 to {MAX_RANGE_DAYS} days")));
        }
    }
    let range = range.as_ref().map(|(a, b)| (a.as_str(), b.as_str()));
    // ponytail: at most one page (500) per range; a busier month needs paging here.
    list_in_range(c, table_id, view_id, 0, MAX_PAGE_SIZE, search, today, Some((field_id, range)))
}

#[allow(clippy::too_many_arguments)]
fn list_in_range(
    c: &Connection,
    table_id: &str,
    view_id: &str,
    offset: u32,
    limit: u32,
    search: Option<&str>,
    today: &str,
    range: Option<(&str, Option<(&str, &str)>)>,
) -> AppResult<Vec<RecordDto>> {
    if !today.is_empty() && (today.len() != 10 || validate::iso_date(today).is_err()) {
        return Err(AppError::Invalid("Today isn't a valid date".into()));
    }
    let t = require_table(c, table_id)?;
    let fields = field_repo::list(c, table_id)?;
    let view = view_service::view_of_table(c, table_id, view_id)?;
    if search.is_some_and(|s| s.chars().count() > MAX_TEXT_CHARS) {
        return Err(AppError::Invalid("Search text is too long".into()));
    }
    let ctx = record_query::QueryCtx::load(c, &fields, &t.db_table_name)?;
    let mut q = record_query::build(&view, &fields, search, &t.db_table_name, &ctx, today);
    if let Some((field_id, range)) = range {
        let f = fields.iter().find(|f| f.dto.id == field_id && f.dto.field_type.is_date_like()).ok_or(AppError::NotFound("field"))?;
        let col = record_repo::column_sql(f);
        // `where_sql` always has the trash clause, so this only narrows it.
        match range {
            Some((from, to)) => {
                q.where_sql.push_str(&format!(" AND date({col}) BETWEEN ? AND ?"));
                q.params.extend([Value::Text(from.to_string()), Value::Text(to.to_string())]);
            }
            None => q.where_sql.push_str(&format!(" AND ({col} IS NULL OR {col} = '')")),
        }
    }
    let exprs: HashMap<String, String> = ctx.computed.iter().map(|(id, x)| (id.clone(), x.sql.clone())).collect();
    let mut records = record_repo::list(
        c,
        &t.db_table_name,
        &fields,
        &q.where_sql,
        q.params,
        &q.order_sql,
        offset,
        limit.min(MAX_PAGE_SIZE),
        &exprs,
    )?;
    finish_records(c, &fields, &ctx, &mut records)?;
    Ok(records)
}

/// Fills what the row query can't: link titles and typed computed values.
fn finish_records(c: &Connection, fields: &[FieldRow], ctx: &record_query::QueryCtx, records: &mut [RecordDto]) -> AppResult<()> {
    link_service::fill(c, fields, records)?;
    for r in records.iter_mut() {
        for (id, x) in &ctx.computed {
            let raw = r.cells.remove(id).unwrap_or(CellValue::Null);
            r.cells.insert(id.clone(), computed::finish(x, raw));
        }
    }
    Ok(())
}

pub fn create_record(c: &Connection, table_id: &str) -> AppResult<RecordDto> {
    let t = require_table(c, table_id)?;
    let (id, _) = record_repo::insert(c, &t.db_table_name)?;
    // Read the new row back so auto fields (auto number, created time) already have their values.
    fetch_records(c, table_id, &t.db_table_name, &[id])?.pop().ok_or(AppError::NotFound("record"))
}

/// A new record with some cells already set (a record added inside a group starts with the group's
/// values). All or nothing.
pub fn create_record_with(c: &mut Connection, table_id: &str, cells: Vec<(String, CellValue)>) -> AppResult<RecordDto> {
    let t = require_table(c, table_id)?;
    let fields = field_repo::list(c, table_id)?;
    let tx = c.transaction()?;
    let (id, _) = record_repo::insert(&tx, &t.db_table_name)?;
    for (field_id, value) in cells {
        let field = fields.iter().find(|f| f.dto.id == field_id).ok_or(AppError::NotFound("field"))?;
        write_cell(&tx, &t, field, &id, value)?;
    }
    tx.commit()?;
    fetch_records(c, table_id, &t.db_table_name, &[id])?.pop().ok_or(AppError::NotFound("record"))
}

/// Writes one cell after checking the field belongs to the table and the value fits its type.
/// Returns the value as stored.
pub fn update_cell(
    c: &Connection,
    table_id: &str,
    record_id: &str,
    field_id: &str,
    value: CellValue,
) -> AppResult<CellValue> {
    let t = require_table(c, table_id)?;
    let field = field_repo::get(c, field_id)?
        .filter(|f| f.dto.table_id == table_id)
        .ok_or(AppError::NotFound("field"))?;
    let tx = c.unchecked_transaction()?;
    let stored = write_cell(&tx, &t, &field, record_id, value)?;
    tx.commit()?;
    Ok(stored)
}

/// The write itself, inside the caller's transaction.
pub(crate) fn write_cell(c: &Connection, t: &TableRow, field: &FieldRow, record_id: &str, value: CellValue) -> AppResult<CellValue> {
    if field.dto.field_type.is_computed() || field.dto.field_type.system_column().is_some() {
        return Err(AppError::Invalid("This field is read-only".into()));
    }
    if field.dto.field_type == FieldType::Link {
        let links = match value {
            CellValue::Links(l) => l,
            CellValue::Null => vec![],
            _ => return Err(AppError::Invalid("That value doesn't fit this field".into())),
        };
        return link_service::set_links(c, t, field, record_id, links);
    }
    let (stored, sql) = normalize(&field.dto, value)?;
    if record_repo::update_cell(c, &t.db_table_name, record_id, &field.db_field_name, sql)? == 0 {
        return Err(AppError::NotFound("record"));
    }
    Ok(stored)
}

/// Values of these records as they are now: `record id -> field id -> value`.
fn current_values(c: &Connection, table_id: &str, db_table: &str, ids: &[String]) -> AppResult<HashMap<String, HashMap<String, CellValue>>> {
    let mut seen = Vec::new();
    for id in ids {
        if !seen.contains(id) {
            seen.push(id.clone());
        }
    }
    if seen.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(fetch_records(c, table_id, db_table, &seen)?.into_iter().map(|r| (r.id, r.cells)).collect())
}

fn too_many(n: usize) -> AppResult<()> {
    if n > MAX_PASTE_CELLS {
        return Err(AppError::Invalid(format!("That's {n} cells; at most {MAX_PASTE_CELLS} at a time")));
    }
    Ok(())
}

/// Sets many cells in one transaction (undo, redo, clearing a range). One bad value undoes the
/// whole batch. Returns what each cell held before and holds now.
pub fn update_cells(c: &mut Connection, table_id: &str, edits: Vec<CellEdit>) -> AppResult<Vec<CellChange>> {
    too_many(edits.len())?;
    let t = require_table(c, table_id)?;
    let fields = field_repo::list(c, table_id)?;
    let ids: Vec<String> = edits.iter().map(|e| e.record_id.clone()).collect();
    let before = current_values(c, table_id, &t.db_table_name, &ids)?;
    let tx = c.transaction()?;
    let mut changes = Vec::with_capacity(edits.len());
    for e in edits {
        let field = fields.iter().find(|f| f.dto.id == e.field_id).ok_or(AppError::NotFound("field"))?;
        let old = before.get(&e.record_id).and_then(|m| m.get(&e.field_id)).cloned().ok_or(AppError::NotFound("record"))?;
        let after = write_cell(&tx, &t, field, &e.record_id, e.value)?;
        changes.push(CellChange { record_id: e.record_id, field_id: e.field_id, before: old, after });
    }
    tx.commit()?;
    Ok(changes)
}

/// Pastes a block of text: `rows[i][j]` goes to record `record_ids[i]` (then to `new_rows` new
/// records after them), field `field_ids[j]`. The caller sends the ids it means; positions are never
/// guessed here. Values are read per field type; a select gets a choice for any new name; cells that
/// can't be read, or aren't editable, are skipped and reported. One transaction.
pub fn paste_cells(
    c: &mut Connection,
    table_id: &str,
    field_ids: Vec<String>,
    record_ids: Vec<String>,
    rows: Vec<Vec<String>>,
    new_rows: u32,
) -> AppResult<PasteResult> {
    too_many(rows.iter().map(Vec::len).sum())?;
    if rows.len() > record_ids.len() + new_rows as usize {
        return Err(AppError::Invalid("More rows than places to put them".into()));
    }
    let t = require_table(c, table_id)?;
    let before = current_values(c, table_id, &t.db_table_name, &record_ids)?;
    let tx = c.transaction()?;
    let mut result = PasteResult::default();

    let mut ids = record_ids;
    let mut created = Vec::new();
    for _ in 0..new_rows {
        let (id, _) = record_repo::insert(&tx, &t.db_table_name)?;
        ids.push(id.clone());
        created.push(id);
    }

    // A select takes the names it doesn't know yet as new choices (as Teable does).
    let mut fields = field_repo::list(&tx, table_id)?;
    for (j, fid) in field_ids.iter().enumerate() {
        let Some(f) = fields.iter().find(|f| f.dto.id == *fid) else { continue };
        if !f.dto.field_type.is_select() {
            continue;
        }
        let multi = f.dto.field_type == FieldType::MultipleSelect;
        let names: Vec<&str> = rows
            .iter()
            .filter_map(|row| row.get(j))
            .flat_map(|text| if multi { text.split(',').collect::<Vec<_>>() } else { vec![text.as_str()] })
            .collect();
        result.new_choices += super::field_service::append_choices(&tx, f, &names)?;
    }
    if result.new_choices > 0 {
        fields = field_repo::list(&tx, table_id)?;
    }

    for (i, row) in rows.iter().enumerate() {
        for (j, text) in row.iter().enumerate() {
            let Some(fid) = field_ids.get(j) else { break };
            let Some(field) = fields.iter().find(|f| f.dto.id == *fid) else { continue };
            let place = format!("row {}, {}", i + 1, field.dto.name);
            if field.dto.field_type.is_computed() || field.dto.field_type.system_column().is_some() {
                result.skipped.push(format!("{} is calculated", field.dto.name));
                continue;
            }
            let value = if field.dto.field_type == FieldType::Link {
                let titles: Vec<String> = text.split(',').map(String::from).collect();
                let (mut links, unknown) = link_service::resolve_titles(&tx, field, &titles)?;
                if field.dto.link().is_some_and(|(_, r)| r.single()) {
                    links.truncate(1);
                }
                for u in unknown {
                    result.skipped.push(format!("{place}: no record titled “{u}”"));
                }
                if links.is_empty() && !text.trim().is_empty() { continue } else { CellValue::Links(links) }
            } else {
                match super::convert::parse_text(&field.dto, text) {
                    Some(v) => v,
                    None => {
                        result.skipped.push(format!("{place}: “{text}” doesn't fit"));
                        continue;
                    }
                }
            };
            let old = before.get(&ids[i]).and_then(|m| m.get(fid)).cloned().unwrap_or(CellValue::Null);
            match write_cell(&tx, &t, field, &ids[i], value) {
                Ok(after) => result.changes.push(CellChange { record_id: ids[i].clone(), field_id: fid.clone(), before: old, after }),
                Err(e) => result.skipped.push(format!("{place}: {e}")),
            }
        }
    }
    tx.commit()?;
    if !created.is_empty() {
        result.new_records = fetch_records(c, table_id, &t.db_table_name, &created)?;
    }
    Ok(result)
}

/// The value as stored plus its SQLite form. Empty values are NULL; a type mismatch is rejected.
pub(super) fn normalize(f: &FieldDto, value: CellValue) -> AppResult<(CellValue, Value)> {
    use FieldType::*;
    let text = |s: String| if s.is_empty() { (CellValue::Null, Value::Null) } else { (CellValue::Text(s.clone()), Value::Text(s)) };
    Ok(match (f.field_type, value) {
        (_, CellValue::Null) => (CellValue::Null, Value::Null),
        (SingleLineText, CellValue::Text(s)) => text(validate::single_line_text(&s)?),
        (LongText, CellValue::Text(s)) => text(validate::long_text(&s)?),
        (Email, CellValue::Text(s)) if s.trim().is_empty() => text(String::new()),
        (Email, CellValue::Text(s)) => text(validate::email(&s)?),
        (Phone, CellValue::Text(s)) if s.trim().is_empty() => text(String::new()),
        (Phone, CellValue::Text(s)) => text(validate::phone(&s)?),
        (Url, CellValue::Text(s)) if s.trim().is_empty() => text(String::new()),
        (Url, CellValue::Text(s)) => text(validate::url(&s)?),
        (Number | Currency, CellValue::Number(n)) if n.is_finite() => (CellValue::Number(n), Value::Real(n)),
        (Rating, CellValue::Number(n)) if n.is_finite() => {
            let n = n.round().clamp(0.0, f64::from(f.rating_max()));
            if n == 0.0 { (CellValue::Null, Value::Null) } else { (CellValue::Number(n), Value::Integer(n as i64)) }
        }
        (Checkbox, CellValue::Bool(b)) => (CellValue::Bool(b), if b { Value::Integer(1) } else { Value::Null }),
        (Date, CellValue::Date(s)) if s.trim().is_empty() => (CellValue::Null, Value::Null),
        (Date, CellValue::Date(s)) => {
            let s = validate::iso_date(&s)?;
            (CellValue::Date(s.clone()), Value::Text(s))
        }
        (SingleSelect | MultipleSelect, CellValue::Select(ids)) => {
            let mut keep: Vec<String> = Vec::new();
            for id in ids {
                if f.choices().iter().any(|c| c.id == id) && !keep.contains(&id) {
                    keep.push(id);
                }
            }
            if f.field_type == SingleSelect {
                keep.truncate(1);
            }
            match keep.as_slice() {
                [] => (CellValue::Null, Value::Null),
                [one] if f.field_type == SingleSelect => (CellValue::Select(keep.clone()), Value::Text(one.clone())),
                _ => {
                    let json = serde_json::to_string(&keep).expect("ids serialize");
                    (CellValue::Select(keep), Value::Text(json))
                }
            }
        }
        _ => return Err(AppError::Invalid("That value doesn't fit this field".into())),
    })
}

/// These records as `list_records` shows them, in row order.
pub(crate) fn fetch_records(c: &Connection, table_id: &str, db_table: &str, ids: &[String]) -> AppResult<Vec<RecordDto>> {
    let fields = field_repo::list(c, table_id)?;
    let ctx = record_query::QueryCtx::load(c, &fields, db_table)?;
    let exprs: HashMap<String, String> = ctx.computed.iter().map(|(k, x)| (k.clone(), x.sql.clone())).collect();
    let marks = vec!["?"; ids.len()].join(",");
    let params = ids.iter().map(|i| rusqlite::types::Value::Text(i.clone())).collect();
    let mut rows = record_repo::list(
        c, db_table, &fields, &format!("WHERE __deleted_time IS NULL AND __id IN ({marks})"), params, "ORDER BY __auto_number", 0, ids.len() as u32, &exprs,
    )?;
    finish_records(c, &fields, &ctx, &mut rows)?;
    Ok(rows)
}

/// Only ids that exist in the table, each once.
fn existing_ids(c: &Connection, db_table: &str, ids: Vec<String>) -> AppResult<Vec<String>> {
    let mut seen = Vec::new();
    for id in ids {
        if !seen.contains(&id) && record_repo::count_existing(c, db_table, &[id.clone()])? == 1 {
            seen.push(id);
        }
    }
    Ok(seen)
}


/// Copies of these records (stored values and links), as new rows at the end.
pub fn duplicate_records(c: &mut Connection, table_id: &str, ids: Vec<String>) -> AppResult<Vec<RecordDto>> {
    let t = require_table(c, table_id)?;
    let ids = existing_ids(c, &t.db_table_name, ids)?;
    let fields = field_repo::list(c, table_id)?;
    let cols: Vec<String> =
        fields.iter().filter(|f| f.dto.field_type.is_plain()).map(|f| f.db_field_name.clone()).collect();
    let tx = c.transaction()?;
    let mut new_ids = Vec::new();
    for old in &ids {
        let new = crate::server::ids::new_id(crate::server::ids::RECORD);
        record_repo::copy_row(&tx, &t.db_table_name, &t.db_table_name, &cols, &cols, old, &new)?;
        for f in fields.iter().filter(|f| f.dto.field_type == FieldType::Link) {
            link_service::copy_links(&tx, f, old, &new)?;
        }
        new_ids.push(new);
    }
    tx.commit()?;
    fetch_records(c, table_id, &t.db_table_name, &new_ids)
}

/// One record with all its fields filled (links and computed values too) and its times.
/// A record in the trash is not found.
pub fn get_record(c: &Connection, table_id: &str, record_id: &str) -> AppResult<RecordDetailDto> {
    let t = require_table(c, table_id)?;
    let (created_time, last_modified_time) = record_repo::times(c, &t.db_table_name, record_id)?.ok_or(AppError::NotFound("record"))?;
    let record = fetch_records(c, table_id, &t.db_table_name, &[record_id.to_string()])?.pop().ok_or(AppError::NotFound("record"))?;
    let entry_count = crate::server::repos::entry_repo::count_for_record(c, table_id, record_id, &crate::models::EntryKind::ACTIVITY)?;
    Ok(RecordDetailDto { record, created_time, last_modified_time, entry_count })
}
