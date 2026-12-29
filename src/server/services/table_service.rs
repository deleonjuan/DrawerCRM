use std::collections::HashMap;

use rusqlite::Connection;

use super::field_service::add_field;
use super::{node_service, order, require_base, require_table};
use crate::models::{FieldOptions, FieldType, TableDto, TableRef, ViewDto};
use crate::server::constants::{DEFAULT_TABLE_PREFIX, NEW_TABLE_ROWS, PRIMARY_FIELD_NAME};
use crate::server::ids::{new_id, TABLE};
use crate::server::repos::{field_repo, node_repo, record_repo, table_repo, view_repo};
use crate::server::{validate, AppError, AppResult};

/// One transaction: metadata, physical table, primary "Name" field, sidebar node, empty rows.
pub fn create_table(
    c: &mut Connection,
    base_id: &str,
    parent_id: Option<&str>,
    name: Option<String>,
) -> AppResult<TableDto> {
    require_base(c, base_id)?;
    if let Some(p) = parent_id {
        node_service::require_folder(c, base_id, p)?;
    }
    let name = match name {
        Some(n) => validate::name(&n)?,
        None => format!("{DEFAULT_TABLE_PREFIX} {}", table_repo::count_in_base(c, base_id)? + 1),
    };

    let id = new_id(TABLE);
    let db_table_name = format!("t_{id}");
    let tx = c.transaction()?;
    table_repo::insert(&tx, &id, base_id, &name, &db_table_name)?;
    record_repo::create_table(&tx, &db_table_name)?;
    add_field(&tx, &id, &db_table_name, PRIMARY_FIELD_NAME, FieldType::SingleLineText, None, true)?;
    let order = order::between(node_repo::max_order(&tx, base_id, parent_id)?, None);
    node_repo::insert(&tx, base_id, parent_id, node_repo::TABLE, &id, order)?;
    view_repo::insert_default(&tx, &id)?;
    for _ in 0..NEW_TABLE_ROWS {
        record_repo::insert(&tx, &db_table_name)?;
    }
    tx.commit()?;
    get_table(c, &id)
}

pub fn get_table(c: &Connection, table_id: &str) -> AppResult<TableDto> {
    let t = require_table(c, table_id)?;
    let rows = field_repo::list(c, table_id)?;
    let ok = super::computed::build(c, &rows, &t.db_table_name)?;
    let fields = rows
        .into_iter()
        .map(|mut f| {
            f.dto.has_error = f.dto.field_type.is_computed() && !ok.contains_key(&f.dto.id);
            f.dto
        })
        .collect();
    Ok(TableDto { id: t.id, base_id: t.base_id, name: t.name, icon: t.icon, plugin_id: t.plugin_id, fields })
}

pub fn rename_table(c: &Connection, table_id: &str, name: &str) -> AppResult<()> {
    require_table(c, table_id)?;
    table_repo::rename(c, table_id, &validate::name(name)?)?;
    Ok(())
}

pub fn list_tables(c: &Connection, base_id: &str) -> AppResult<Vec<TableRef>> {
    require_base(c, base_id)?;
    Ok(table_repo::list_in_base(c, base_id)?.into_iter().map(|(id, name)| TableRef { id, name }).collect())
}

pub fn delete_table(c: &mut Connection, table_id: &str) -> AppResult<()> {
    require_table(c, table_id)?;
    let tx = c.transaction()?;
    super::purge::purge_table(&tx, table_id)?;
    Ok(tx.commit()?)
}

/// A copy named "<name> copy" next to the original, with new field and record ids. Links to other
/// tables become one-way links; links to the table itself point at the copy. `with_data` copies
/// the rows (and their links).
pub fn duplicate_table(c: &mut Connection, table_id: &str, with_data: bool) -> AppResult<TableDto> {
    use crate::server::repos::link_repo;
    let old = require_table(c, table_id)?;
    let fields = field_repo::list(c, table_id)?;
    let name = super::names::uniq_name(&format!("{} copy", old.name), &table_repo::names_in_base(c, &old.base_id)?);
    let old_view = super::view_service::default_view(c, table_id)?;

    let id = new_id(TABLE);
    let db_table_name = format!("t_{id}");
    let tx = c.transaction()?;
    table_repo::insert(&tx, &id, &old.base_id, &name, &db_table_name)?;
    record_repo::create_table(&tx, &db_table_name)?;

    // Fields first, then the options that point at other fields (they need the new ids).
    let mut map: HashMap<String, field_repo::FieldRow> = HashMap::new();
    for f in &fields {
        let row = add_field(&tx, &id, &db_table_name, &f.dto.name, f.dto.field_type, f.dto.options.clone(), f.dto.is_primary)?;
        map.insert(f.dto.id.clone(), row);
    }
    let new_id_of = |old_id: &str| map.get(old_id).map_or_else(|| old_id.to_string(), |r| r.dto.id.clone());
    for f in &fields {
        let remapped = match &f.dto.options {
            Some(FieldOptions::Link { foreign_table_id, relationship, symmetric_field_id, is_one_way, title_field_id }) => {
                Some(if foreign_table_id == table_id {
                    FieldOptions::Link {
                        foreign_table_id: id.clone(),
                        relationship: *relationship,
                        symmetric_field_id: symmetric_field_id.as_deref().map(&new_id_of),
                        is_one_way: *is_one_way,
                        title_field_id: title_field_id.as_deref().map(&new_id_of),
                    }
                } else {
                    FieldOptions::Link {
                        foreign_table_id: foreign_table_id.clone(),
                        relationship: *relationship,
                        symmetric_field_id: None,
                        is_one_way: true,
                        title_field_id: title_field_id.clone(),
                    }
                })
            }
            Some(FieldOptions::Lookup { link_field_id, lookup_field_id }) => {
                Some(FieldOptions::Lookup { link_field_id: new_id_of(link_field_id), lookup_field_id: new_id_of(lookup_field_id) })
            }
            Some(FieldOptions::Rollup { link_field_id, lookup_field_id, expression, precision }) => Some(FieldOptions::Rollup {
                link_field_id: new_id_of(link_field_id),
                lookup_field_id: new_id_of(lookup_field_id),
                expression: *expression,
                precision: *precision,
            }),
            _ => None,
        };
        if let Some(o) = remapped {
            field_repo::set_options(&tx, &map[&f.dto.id].dto.id, &o)?;
        }
    }

    if with_data {
        let plain: Vec<&field_repo::FieldRow> = fields.iter().filter(|f| f.dto.field_type.is_plain()).collect();
        let src: Vec<String> = plain.iter().map(|f| f.db_field_name.clone()).collect();
        let dst: Vec<String> = plain.iter().map(|f| map[&f.dto.id].db_field_name.clone()).collect();
        let mut records: HashMap<String, String> = HashMap::new();
        for old_rec in record_repo::all_ids(&tx, &old.db_table_name)? {
            let new_rec = new_id(crate::server::ids::RECORD);
            record_repo::copy_row(&tx, &old.db_table_name, &db_table_name, &src, &dst, &old_rec, &new_rec)?;
            records.insert(old_rec, new_rec);
        }
        for f in fields.iter().filter(|f| f.dto.field_type == FieldType::Link) {
            let self_link = f.dto.link().is_some_and(|(t, _)| t == table_id);
            for (from, to) in link_repo::all_edges(&tx, &f.dto.id)? {
                let to = if self_link { records.get(&to).cloned() } else { Some(to) };
                if let (Some(from), Some(to)) = (records.get(&from), to) {
                    link_repo::append(&tx, &map[&f.dto.id].dto.id, from, &to)?;
                }
            }
        }
    }

    // The copy's view: the same filter, sort and hidden columns, on the new fields.
    let mut json = serde_json::to_string(&old_view).expect("view serialises");
    for (o, n) in &map {
        json = json.replace(o.as_str(), &n.dto.id);
    }
    let remapped: ViewDto = serde_json::from_str(&json).map_err(|e| AppError::Invalid(e.to_string()))?;
    let mut view = view_repo::insert_default(&tx, &id)?;
    (view.filter, view.sort, view.column_meta) = (remapped.filter, remapped.sort, remapped.column_meta);
    view_repo::save(&tx, &view)?;

    // Right after the original in the sidebar.
    let (_, parent, at) = node_repo::position_of(&tx, node_repo::TABLE, table_id)?.ok_or(AppError::NotFound("table"))?;
    let next = node_repo::next_order(&tx, &old.base_id, parent.as_deref(), at)?;
    node_repo::insert(&tx, &old.base_id, parent.as_deref(), node_repo::TABLE, &id, order::between(Some(at), next))?;
    tx.commit()?;
    get_table(c, &id)
}
