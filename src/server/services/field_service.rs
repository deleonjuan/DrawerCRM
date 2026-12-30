use rusqlite::types::Value;
use rusqlite::Connection;

use super::{order, require_table};
use crate::models::{CellValue, Choice, FieldChangePreview, FieldDto, FieldOptions, FieldType, CHOICE_COLORS, choice_color, MAX_PRECISION, MAX_RATING};
use crate::server::repos::table_repo;
use crate::server::constants::{CHOICE_ID_PREFIX, DEFAULT_FIELD_PREFIX, MAX_CHOICES, MAX_NAME_CHARS};
use crate::server::ids::new_id;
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
    options: Option<FieldOptions>,
    is_primary: bool,
) -> AppResult<FieldRow> {
    let order = order::between(field_repo::max_order(c, table_id)?, None);
    let row = field_repo::insert(c, table_id, name, field_type, options, is_primary, order)?;
    if field_type.has_column() && field_type.system_column().is_none() {
        record_repo::add_column(c, db_table_name, &row.db_field_name, field_type.db_field_type())?;
    }
    Ok(row)
}

/// Checks `options` fit the type (defaults when none), assigns ids to new choices.
pub(super) fn clean_options(field_type: FieldType, options: Option<FieldOptions>) -> AppResult<Option<FieldOptions>> {
    let bad = || AppError::Invalid("Those options don't fit this field type".into());
    let Some(options) = options.or_else(|| FieldOptions::default_for(field_type)) else { return Ok(None) };
    let precision_ok = |p: u8| {
        (p <= MAX_PRECISION).then_some(()).ok_or_else(|| AppError::Invalid(format!("Precision can be 0 to {MAX_PRECISION}")))
    };
    Ok(Some(match (field_type, options) {
        (FieldType::Number, o @ FieldOptions::Number { precision, .. }) => {
            precision_ok(precision)?;
            o
        }
        (FieldType::Currency, FieldOptions::Currency { symbol, precision }) => {
            precision_ok(precision)?;
            let symbol = symbol.trim().to_string();
            if symbol.is_empty() || symbol.chars().count() > 5 || symbol.chars().any(char::is_control) {
                return Err(AppError::Invalid("Currency symbol must be 1 to 5 characters".into()));
            }
            FieldOptions::Currency { symbol, precision }
        }
        (FieldType::Date, o @ FieldOptions::Date { .. }) => o,
        (FieldType::Rating, o @ FieldOptions::Rating { max }) => {
            if !(1..=MAX_RATING).contains(&max) {
                return Err(AppError::Invalid(format!("Rating can go up to 1 to {MAX_RATING}")));
            }
            o
        }
        (FieldType::SingleSelect | FieldType::MultipleSelect, FieldOptions::Select { mut choices }) => {
            if choices.len() > MAX_CHOICES {
                return Err(AppError::Invalid(format!("At most {MAX_CHOICES} choices")));
            }
            let mut seen = std::collections::HashSet::new();
            for ch in &mut choices {
                ch.name = ch.name.trim().to_string();
                if ch.name.is_empty() || ch.name.chars().count() > MAX_NAME_CHARS || ch.name.chars().any(char::is_control) {
                    return Err(AppError::Invalid("Choice names can't be empty".into()));
                }
                if ch.id.is_empty() {
                    ch.id = new_id(CHOICE_ID_PREFIX);
                }
                // Ids end up in SQL text, colours in CSS class names.
                let safe = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                if !safe(&ch.id) || !seen.insert(ch.id.clone()) {
                    return Err(AppError::Invalid("Choices need unique ids".into()));
                }
                if !CHOICE_COLORS.contains(&ch.color.as_str()) {
                    return Err(AppError::Invalid(format!("\"{}\" isn't one of the choice colours", ch.color)));
                }
            }
            FieldOptions::Select { choices }
        }
        // Links need the database; see `create_link_field`.
        _ => return Err(bad()),
    }))
}

pub fn create_field(
    c: &mut Connection,
    table_id: &str,
    name: Option<String>,
    field_type: FieldType,
    options: Option<FieldOptions>,
) -> AppResult<FieldDto> {
    let table = require_table(c, table_id)?;
    // An auto field reads a system column, which a table has only once.
    if let Some(col) = field_type.system_column() {
        // Trashed ones count too: they still hold the column until deleted for good.
        if field_repo::system_column_taken(c, table_id, col)? {
            return Err(AppError::Invalid("This table already has that automatic field (it may be in the trash)".into()));
        }
    }
    let name = match name {
        Some(n) => validate::name(&n)?,
        None => match field_type.default_name() {
            Some(n) => n.to_string(),
            None => format!("{DEFAULT_FIELD_PREFIX} {}", field_repo::count(c, table_id)? + 1),
        },
    };
    if field_type == FieldType::Link {
        return create_link_field(c, table_id, &table.db_table_name, &table.base_id, &table.name, name, options);
    }
    if field_type.is_computed() {
        return create_computed_field(c, table_id, &table.db_table_name, name, field_type, options);
    }
    let options = clean_options(field_type, options)?;
    let tx = c.transaction()?;
    let row = add_field(&tx, table_id, &table.db_table_name, &name, field_type, options, false)?;
    tx.commit()?;
    Ok(row.dto)
}

/// Appends a choice for each of `names` the select doesn't have yet (names match ignoring case),
/// with the next default colours. Cell data is untouched. Returns how many were added.
pub(super) fn append_choices(c: &Connection, f: &FieldRow, names: &[&str]) -> AppResult<usize> {
    if !f.dto.field_type.is_select() {
        return Err(AppError::Invalid("Only select fields have choices".into()));
    }
    let mut choices = f.dto.choices().to_vec();
    let known = choices.len();
    for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        if !choices.iter().any(|ch| ch.name.eq_ignore_ascii_case(name)) {
            choices.push(Choice { id: String::new(), name: name.to_string(), color: choice_color(choices.len()) });
        }
    }
    let added = choices.len() - known;
    if added > 0 {
        let opts = clean_options(f.dto.field_type, Some(FieldOptions::Select { choices }))?;
        field_repo::update_def(c, &f.dto.id, &f.dto.name, f.dto.field_type, opts.as_ref())?;
    }
    Ok(added)
}

/// New choices from a cell ("Create \"VIP\""), without the full field edit.
pub fn add_choices(c: &Connection, field_id: &str, names: Vec<String>) -> AppResult<FieldDto> {
    let f = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    append_choices(c, &f, &names)?;
    Ok(field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?.dto)
}

/// How many live records use each choice: `(choice id, count)`, most used first.
pub fn choice_usage(c: &Connection, field_id: &str) -> AppResult<Vec<(String, i64)>> {
    let f = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    if !f.dto.field_type.is_select() {
        return Err(AppError::Invalid("Only select fields have choices".into()));
    }
    let t = require_table(c, &f.dto.table_id)?;
    let multi = f.dto.field_type == FieldType::MultipleSelect;
    Ok(record_repo::choice_counts(c, &t.db_table_name, &f.db_field_name, multi)?)
}

/// Metadata only: the physical column keeps its name, so no DDL runs.
pub fn rename_field(c: &Connection, field_id: &str, name: &str) -> AppResult<FieldDto> {
    let mut row = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    let name = validate::name(name)?;
    field_repo::rename(c, field_id, &name)?;
    row.dto.name = name;
    Ok(row.dto)
}

/// A link field and, unless one-way, its mirror in the foreign table, in one transaction. Both
/// point at each other through `symmetric_field_id`.
fn create_link_field(
    c: &mut Connection,
    table_id: &str,
    db_table_name: &str,
    base_id: &str,
    table_name: &str,
    name: String,
    options: Option<FieldOptions>,
) -> AppResult<FieldDto> {
    let Some(FieldOptions::Link { foreign_table_id, relationship, is_one_way, title_field_id, .. }) = options else {
        return Err(AppError::Invalid("Choose the table to link to".into()));
    };
    let foreign = table_repo::get(c, &foreign_table_id)?.filter(|t| t.base_id == base_id).ok_or_else(|| {
        AppError::Invalid("Links can only point at a table in the same base".into())
    })?;
    // The label field must be a plain field of the foreign table (a link has no text of its own).
    if let Some(id) = &title_field_id {
        let ok = field_repo::get(c, id)?.is_some_and(|f| f.dto.table_id == foreign.id && f.dto.field_type.has_column());
        if !ok {
            return Err(AppError::Invalid("Pick a field of the linked table to show".into()));
        }
    }
    let link = |foreign_table_id: &str, relationship, symmetric, title_field_id| FieldOptions::Link {
        foreign_table_id: foreign_table_id.into(),
        relationship,
        symmetric_field_id: symmetric,
        is_one_way,
        title_field_id,
    };
    let tx = c.transaction()?;
    let mut row = add_field(&tx, table_id, db_table_name, &name, FieldType::Link, Some(link(&foreign.id, relationship, None, title_field_id.clone())), false)?;
    if !is_one_way {
        let mirror = add_field(
            &tx,
            &foreign.id,
            &foreign.db_table_name,
            table_name,
            FieldType::Link,
            Some(link(table_id, relationship.flip(), Some(row.dto.id.clone()), None)),
            false,
        )?;
        let opts = link(&foreign.id, relationship, Some(mirror.dto.id), title_field_id);
        field_repo::set_options(&tx, &row.dto.id, &opts)?;
        row.dto.options = Some(opts);
    }
    tx.commit()?;
    Ok(row.dto)
}

/// Lookup or rollup: no column, only the options. Checks them the way reading will.
fn create_computed_field(
    c: &mut Connection,
    table_id: &str,
    db_table_name: &str,
    name: String,
    field_type: FieldType,
    options: Option<FieldOptions>,
) -> AppResult<FieldDto> {
    let options = options.ok_or_else(|| AppError::Invalid("Choose a link field and a field to show".into()))?;
    let options = match (field_type, options) {
        (FieldType::Lookup, o @ FieldOptions::Lookup { .. }) => o,
        (FieldType::Rollup, FieldOptions::Rollup { link_field_id, lookup_field_id, expression, precision }) => {
            if precision > MAX_PRECISION {
                return Err(AppError::Invalid(format!("Precision can be 0 to {MAX_PRECISION}")));
            }
            FieldOptions::Rollup { link_field_id, lookup_field_id, expression, precision }
        }
        _ => return Err(AppError::Invalid("Those options don't fit this field type".into())),
    };
    let fields = field_repo::list(c, table_id)?;
    let probe = FieldDto {
        id: String::new(),
        table_id: table_id.into(),
        name: name.clone(),
        field_type,
        options: Some(options.clone()),
        is_primary: false,
        order: 0.0,
        has_error: false,
    };
    if super::computed::resolve(c, &probe, &fields, db_table_name)?.is_none() {
        return Err(AppError::Invalid("Pick a link field of this table and a field of the table it links to that fits".into()));
    }
    let tx = c.transaction()?;
    let row = add_field(&tx, table_id, db_table_name, &name, field_type, Some(options), false)?;
    tx.commit()?;
    Ok(row.dto)
}

/// Types whose values live in a column of their own and can be converted (not links, computed or auto fields).
fn plain(t: FieldType) -> bool {
    t.has_column() && t.system_column().is_none()
}

/// A change worked out but not yet applied: the new definition and every value as it would be stored.
struct Change {
    old: FieldRow,
    new: FieldDto,
    table: crate::server::repos::table_repo::TableRow,
    /// None when the stored values stay as they are.
    rows: Option<Vec<(String, Value)>>,
    /// Old values (as text) that become empty.
    lost: Vec<String>,
}

fn plan(c: &Connection, field_id: &str, name: Option<&str>, new_type: Option<FieldType>, options: Option<FieldOptions>) -> AppResult<Change> {
    use super::convert::convert;
    use crate::models::display;
    let old = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    let table = require_table(c, &old.dto.table_id)?;
    let (old_type, new_type) = (old.dto.field_type, new_type.unwrap_or(old.dto.field_type));
    let type_changed = new_type != old_type;
    if (type_changed || options.is_some()) && !(plain(old_type) && plain(new_type)) {
        return Err(AppError::Invalid("This field's type and options can't be changed; delete it and add a new one".into()));
    }
    if old.dto.is_primary && (type_changed && new_type == FieldType::MultipleSelect) {
        return Err(AppError::Invalid("The primary field can't be a multiple select".into()));
    }
    let mut new = FieldDto { name: name.map_or_else(|| old.dto.name.clone(), String::from), field_type: new_type, ..old.dto.clone() };
    let given = options.or_else(|| (!type_changed).then(|| old.dto.options.clone()).flatten());
    new.options = clean_options(new_type, given)?;
    let selects = matches!(new_type, FieldType::SingleSelect | FieldType::MultipleSelect | FieldType::Rating);
    if !type_changed && !(selects && new.options != old.dto.options) {
        return Ok(Change { old, new, table, rows: None, lost: vec![] });
    }

    let raw = record_repo::all_values(c, &table.db_table_name, &old.db_field_name)?;
    let cells: Vec<(String, CellValue)> = raw.into_iter().map(|(id, v)| (id, record_repo::cell_from_sql(old_type, v))).collect();
    // Becoming a select from something else: the distinct values become the choices.
    if type_changed && new.field_type.is_select() && new.choices().is_empty() {
        let mut names: Vec<String> = Vec::new();
        for (_, v) in &cells {
            if let Some(t) = display(&old.dto, v) {
                for part in t.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    if !names.iter().any(|n| n.eq_ignore_ascii_case(part)) && names.len() < crate::server::constants::MAX_CHOICES {
                        names.push(part.chars().take(crate::server::constants::MAX_NAME_CHARS).collect());
                    }
                }
            }
        }
        let choices = names.into_iter().enumerate().map(|(i, name)| Choice { id: String::new(), name, color: choice_color(i) }).collect();
        new.options = clean_options(new_type, Some(FieldOptions::Select { choices }))?;
    }
    let (mut rows, mut lost) = (Vec::with_capacity(cells.len()), Vec::new());
    for (id, v) in cells {
        let shown = display(&old.dto, &v);
        let (stored, sql) = match super::record_service::normalize(&new, convert(&old.dto, &new, v)) {
            Ok(x) => x,
            Err(_) => (CellValue::Null, Value::Null),
        };
        if stored == CellValue::Null {
            lost.extend(shown);
        }
        rows.push((id, sql));
    }
    Ok(Change { old, new, table, rows: Some(rows), lost })
}

/// Changes a field's name, type and/or options in one transaction. A type change converts every
/// value (see `convert`); values that don't fit become empty (`preview_field_change` counts them).
pub fn update_field(
    c: &mut Connection,
    field_id: &str,
    name: Option<String>,
    new_type: Option<FieldType>,
    options: Option<FieldOptions>,
) -> AppResult<FieldDto> {
    let name = name.map(|n| validate::name(&n)).transpose()?;
    let ch = plan(c, field_id, name.as_deref(), new_type, options)?;
    let tx = c.transaction()?;
    if let Some(rows) = &ch.rows {
        let (table, col) = (&ch.table.db_table_name, &ch.old.db_field_name);
        if ch.new.field_type.db_field_type() == ch.old.dto.field_type.db_field_type() {
            record_repo::write_values(&tx, table, col, rows)?;
        } else {
            record_repo::retype_column(&tx, table, col, ch.new.field_type.db_field_type(), rows)?;
        }
    }
    field_repo::update_def(&tx, field_id, &ch.new.name, ch.new.field_type, ch.new.options.as_ref())?;
    super::view_service::prune_field(&tx, &ch.new, ch.new.field_type != ch.old.dto.field_type)?;
    tx.commit()?;
    Ok(ch.new)
}

pub fn preview_field_change(
    c: &Connection,
    field_id: &str,
    new_type: Option<FieldType>,
    options: Option<FieldOptions>,
) -> AppResult<FieldChangePreview> {
    let ch = plan(c, field_id, None, new_type, options)?;
    Ok(FieldChangePreview { will_lose: ch.lost.len(), sample: ch.lost.into_iter().take(5).collect() })
}

/// Puts the field before `before_field_id` (at the end when None). The primary field stays first.
pub fn move_field(c: &Connection, field_id: &str, before_field_id: Option<&str>) -> AppResult<FieldDto> {
    let moved = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    if moved.dto.is_primary {
        return Err(AppError::Invalid("The primary field stays first".into()));
    }
    let others: Vec<FieldRow> = field_repo::list(c, &moved.dto.table_id)?.into_iter().filter(|f| f.dto.id != field_id).collect();
    let at = match before_field_id {
        // Never ahead of the primary field.
        Some(b) => others.iter().position(|f| f.dto.id == b).ok_or(AppError::Invalid("That field isn't in this table".into()))?.max(1),
        None => others.len(),
    };
    let order = order::between(at.checked_sub(1).map(|i| others[i].dto.order), others.get(at).map(|f| f.dto.order));
    field_repo::set_order(c, field_id, order)?;
    let mut dto = moved.dto;
    dto.order = order;
    Ok(dto)
}


/// A copy named "<name> copy" right after the original. A link is copied as a one-way link; a
/// computed field keeps its options; with `with_data` the values come along.
pub fn duplicate_field(c: &mut Connection, field_id: &str, with_data: bool) -> AppResult<FieldDto> {
    let old = field_repo::get(c, field_id)?.ok_or(AppError::NotFound("field"))?;
    if old.dto.field_type.system_column().is_some() {
        return Err(AppError::Invalid("An automatic field can only appear once in a table".into()));
    }
    let table = require_table(c, &old.dto.table_id)?;
    let fields = field_repo::list(c, &table.id)?;
    let names = field_repo::names(c, &table.id)?;
    let name = super::names::uniq_name(&format!("{} copy", old.dto.name), &names);
    let options = match old.dto.options.clone() {
        Some(FieldOptions::Link { foreign_table_id, relationship, title_field_id, .. }) => Some(FieldOptions::Link {
            foreign_table_id,
            relationship,
            symmetric_field_id: None,
            is_one_way: true,
            title_field_id,
        }),
        o => o,
    };
    let tx = c.transaction()?;
    let mut row = add_field(&tx, &table.id, &table.db_table_name, &name, old.dto.field_type, options, false)?;
    if with_data {
        if old.dto.field_type.is_plain() {
            record_repo::copy_column(&tx, &table.db_table_name, &old.db_field_name, &row.db_field_name)?;
        } else if old.dto.field_type == FieldType::Link {
            crate::server::repos::link_repo::copy_field(&tx, &old.dto.id, &row.dto.id)?;
        }
    }
    let next = fields.iter().find(|f| f.dto.order > old.dto.order).map(|f| f.dto.order);
    row.dto.order = order::between(Some(old.dto.order), next);
    field_repo::set_order(&tx, &row.dto.id, row.dto.order)?;
    tx.commit()?;
    Ok(row.dto)
}
