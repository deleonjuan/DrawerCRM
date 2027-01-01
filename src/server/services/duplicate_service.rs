//! Duplicate detection and merge (plan 24). Records match on normalised values of chosen fields;
//! merging keeps one record, fills it from the others, moves their links and notes onto it and puts
//! the others in the trash, all in one transaction.
use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::record_service::{fetch_records, write_cell};
use super::{link_service, require_table};
use crate::models::{display, CellValue, DuplicateGroup, FieldOptions, FieldType, LinkRef, TrashKind, Trashed};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::{base_repo, entry_repo, link_repo, record_repo, trash_repo};
use crate::server::{AppError, AppResult};

const MAX_GROUP: usize = 50;
const MAX_GROUPS: usize = 500;

/// Lowercase with common Latin accents folded ("José" -> "jose").
// ponytail: hand-made fold of Latin-1 accents; use a Unicode normalisation crate if other scripts matter.
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect()
}

/// What two values must share to count as the same; None for an empty value (never a match).
pub fn match_key(t: FieldType, v: &CellValue) -> Option<String> {
    let k = match v {
        CellValue::Text(s) => match t {
            FieldType::Phone => s.chars().filter(char::is_ascii_digit).collect(),
            FieldType::Email => s.trim().to_lowercase(),
            FieldType::Url => {
                let s = s.trim().to_lowercase();
                let s = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(&s);
                let s = s.strip_prefix("www.").unwrap_or(s);
                s.trim_end_matches('/').to_string()
            }
            _ => fold(s).split_whitespace().collect::<Vec<_>>().join(" "),
        },
        CellValue::Number(n) => n.to_string(),
        CellValue::Date(s) => s.clone(),
        CellValue::Bool(true) => "checked".into(),
        CellValue::Select(ids) => {
            let mut ids = ids.clone();
            ids.sort();
            ids.join(",")
        }
        _ => String::new(),
    };
    (!k.is_empty()).then_some(k)
}

/// A field you type into and that lives in its own column (not a link, formula or auto field).
fn stored(f: &FieldRow) -> bool {
    let t = f.dto.field_type;
    t != FieldType::Link && !t.is_computed() && t.system_column().is_none()
}

fn is_empty(v: &CellValue) -> bool {
    match v {
        CellValue::Null | CellValue::Bool(false) => true,
        CellValue::Text(s) | CellValue::Date(s) => s.trim().is_empty(),
        CellValue::Select(v) => v.is_empty(),
        _ => false,
    }
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    parent[i] = r;
    r
}

/// Groups of record indexes: `keys[record][field]`. `any`: one shared field is enough (and chains,
/// A~B by email, B~C by phone); otherwise every field must match.
pub fn group_indexes(keys: &[Vec<Option<String>>], any: bool) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..keys.len()).collect();
    let mut first: HashMap<String, usize> = HashMap::new();
    for (i, ks) in keys.iter().enumerate() {
        let joined: Vec<String> = if any {
            ks.iter().enumerate().filter_map(|(f, k)| k.as_ref().map(|k| format!("{f}\u{0}{k}"))).collect()
        } else if ks.iter().all(Option::is_some) {
            vec![ks.iter().flatten().cloned().collect::<Vec<_>>().join("\u{0}")]
        } else {
            vec![]
        };
        for k in joined {
            match first.get(&k) {
                Some(&j) => {
                    let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                    parent[a] = b;
                }
                None => {
                    first.insert(k, i);
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..keys.len() {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut out: Vec<Vec<usize>> = groups.into_values().filter(|g| (2..=MAX_GROUP).contains(&g.len())).collect();
    out.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));
    out.truncate(MAX_GROUPS);
    out
}

/// Live records of the table that share the chosen fields' values, biggest groups first.
// ponytail: reads the whole table into memory; fine for a local CRM, page it if tables reach 100k+.
pub fn find_groups(c: &Connection, table_id: &str, field_ids: &[String], any: bool) -> AppResult<Vec<DuplicateGroup>> {
    let t = require_table(c, table_id)?;
    let fields: Vec<FieldRow> = field_repo::list(c, table_id)?.into_iter().filter(|f| stored(f) && field_ids.contains(&f.dto.id)).collect();
    if fields.is_empty() {
        return Err(AppError::Invalid("Pick at least one field to compare".into()));
    }
    let ids = record_repo::all_ids(c, &t.db_table_name)?;
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let records = fetch_records(c, table_id, &t.db_table_name, &ids)?;
    let cell = |r: &crate::models::RecordDto, f: &FieldRow| r.cells.get(&f.dto.id).cloned().unwrap_or(CellValue::Null);
    let keys: Vec<Vec<Option<String>>> =
        records.iter().map(|r| fields.iter().map(|f| match_key(f.dto.field_type, &cell(r, f))).collect()).collect();
    Ok(group_indexes(&keys, any)
        .into_iter()
        .map(|g| {
            // What every record of the group shares, as the first one shows it.
            let key = fields
                .iter()
                .enumerate()
                .filter(|(fi, _)| keys[g[0]][*fi].is_some() && g.iter().all(|&i| keys[i][*fi] == keys[g[0]][*fi]))
                .filter_map(|(_, f)| display(&f.dto, &cell(&records[g[0]], f)))
                .collect::<Vec<_>>()
                .join(" · ");
            DuplicateGroup { key, records: g.into_iter().map(|i| records[i].clone()).collect() }
        })
        .collect())
}

/// Merges `other_ids` into `keep_id`. Each stored field takes the value of the record named in
/// `choices` (field id, record id), else the kept record's, else the first non-empty one of the
/// others. Links of all of them end up on the kept record (a one-link field keeps its own), links
/// pointing at the others point at it instead, their notes move to it, and they go to the trash as
/// one batch (restoring brings them back without the links and notes that moved).
pub fn merge(c: &mut Connection, table_id: &str, keep_id: &str, other_ids: Vec<String>, choices: Vec<(String, String)>) -> AppResult<Trashed> {
    let t = require_table(c, table_id)?;
    let mut others: Vec<String> = Vec::new();
    for id in other_ids {
        if id != keep_id && !others.contains(&id) {
            others.push(id);
        }
    }
    if others.is_empty() {
        return Err(AppError::Invalid("Pick at least two records to merge".into()));
    }
    let all: Vec<String> = std::iter::once(keep_id.to_string()).chain(others.iter().cloned()).collect();
    let records = fetch_records(c, table_id, &t.db_table_name, &all)?;
    if records.len() != all.len() {
        return Err(AppError::NotFound("record"));
    }
    let by_id: HashMap<&str, &crate::models::RecordDto> = records.iter().map(|r| (r.id.as_str(), r)).collect();
    let value = |rid: &str, fid: &str| by_id.get(rid).and_then(|r| r.cells.get(fid)).cloned().unwrap_or(CellValue::Null);
    let fields = field_repo::list(c, table_id)?;
    let primary = fields.iter().find(|f| f.dto.is_primary);
    let title = primary.and_then(|p| display(&p.dto, &value(keep_id, &p.dto.id))).unwrap_or_else(|| "a record".into());
    let space = base_repo::get(c, &t.base_id)?.ok_or(AppError::NotFound("base"))?.space_id;

    let tx = c.transaction()?;
    // 1. Values.
    for f in fields.iter().filter(|f| stored(f)) {
        let id = &f.dto.id;
        let kept = value(keep_id, id);
        let picked = choices.iter().find(|(fid, rid)| fid == id && all.contains(rid)).map(|(_, rid)| value(rid, id));
        let next = picked.unwrap_or_else(|| {
            if is_empty(&kept) {
                others.iter().map(|o| value(o, id)).find(|v| !is_empty(v)).unwrap_or(CellValue::Null)
            } else {
                kept.clone()
            }
        });
        if next != kept {
            write_cell(&tx, &t, f, keep_id, next)?;
        }
    }

    // 2. Links of this table's link fields: the others' are added to the kept record.
    let group: HashSet<&str> = all.iter().map(String::as_str).collect();
    for f in fields.iter().filter(|f| f.dto.field_type == FieldType::Link) {
        let target = link_service::target(&tx, f)?;
        let live = |id: &String| record_repo::count_existing(&tx, &target.table.db_table_name, &[id.clone()]).map(|n| n == 1);
        let mut links: Vec<String> = Vec::new();
        for (_, to) in link_repo::edges_for(&tx, &f.dto.id, &[keep_id.to_string()])? {
            if live(&to)? {
                links.push(to);
            }
        }
        let had = links.clone();
        for o in &others {
            for (_, to) in link_repo::edges_for(&tx, &f.dto.id, &[o.clone()])? {
                if !group.contains(to.as_str()) && !links.contains(&to) && live(&to)? {
                    links.push(to);
                }
            }
            link_service::set_links(&tx, &t, f, o, vec![])?;
        }
        if target.relationship.single() {
            links.truncate(1);
        }
        if links != had {
            let refs = links.into_iter().map(|id| LinkRef { id, title: String::new() }).collect();
            link_service::set_links(&tx, &t, f, keep_id, refs)?;
        }
    }

    // One-way links elsewhere (and in this table) that point at the others now point at the kept
    // record. Two-way ones were moved above, through their mirror here.
    let elsewhere = field_repo::links_to(&tx, table_id, false)?;
    for f in elsewhere.iter().chain(fields.iter().filter(|f| f.dto.field_type == FieldType::Link)) {
        let Some(FieldOptions::Link { foreign_table_id, relationship, symmetric_field_id: None, .. }) = &f.dto.options else { continue };
        if foreign_table_id != table_id {
            continue;
        }
        for o in &others {
            for owner in link_repo::owners(&tx, &f.dto.id, o)? {
                link_repo::delete(&tx, &f.dto.id, &owner, o)?;
                let taken = relationship.exclusive_targets() && !link_repo::owners(&tx, &f.dto.id, keep_id)?.is_empty();
                if !group.contains(owner.as_str()) && !taken {
                    link_repo::append(&tx, &f.dto.id, &owner, keep_id)?;
                }
            }
        }
    }

    // 3. Notes.
    entry_repo::move_to(&tx, table_id, &others, keep_id)?;

    // 4. The others go to the trash together.
    let n = others.len();
    let batch = trash_repo::insert(&tx, &space, Some(&t.base_id), TrashKind::Record, table_id, Some(table_id), &format!("Merged into {title}"), n)?;
    record_repo::mark_deleted(&tx, &t.db_table_name, &others, &batch)?;
    record_repo::touch(&tx, &t.db_table_name, &[keep_id.to_string()])?;
    tx.commit()?;
    Ok(Trashed { batch_id: batch, message: format!("Merged {} records into “{title}”", n + 1) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_normalised() {
        let text = |s: &str| CellValue::Text(s.into());
        assert_eq!(match_key(FieldType::SingleLineText, &text("  José   PÉREZ ")), Some("jose perez".into()));
        assert_eq!(match_key(FieldType::Phone, &text("+1 (555) 010-2030")), Some("15550102030".into()));
        assert_eq!(match_key(FieldType::Email, &text(" Ann@X.com ")), Some("ann@x.com".into()));
        assert_eq!(match_key(FieldType::Url, &text("https://www.Acme.com/")), Some("acme.com".into()));
        assert_eq!(match_key(FieldType::Email, &text("  ")), None);
        assert_eq!(match_key(FieldType::Number, &CellValue::Null), None);
    }

    #[test]
    fn groups_in_both_modes() {
        let k = |v: &[Option<&str>]| v.iter().map(|s| s.map(String::from)).collect::<Vec<_>>();
        // email, phone
        let keys = vec![k(&[Some("a@x"), Some("1")]), k(&[Some("a@x"), Some("2")]), k(&[Some("b@x"), Some("2")]), k(&[None, None]), k(&[None, None])];
        assert_eq!(group_indexes(&keys, true), vec![vec![0, 1, 2]]);
        assert!(group_indexes(&keys, false).is_empty());
        let same = vec![k(&[Some("a@x"), Some("1")]), k(&[Some("a@x"), Some("1")]), k(&[Some("a@x"), None])];
        assert_eq!(group_indexes(&same, false), vec![vec![0, 1]]);
    }
}
