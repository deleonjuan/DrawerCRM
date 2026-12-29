//! Lookup and rollup fields. Nothing is stored: each one is a correlated subquery over `link_edge`
//! that queries inline (SELECT, filter and sort alike), so values are never stale.
//! ponytail: recomputed on every query; store values only if a table grows to tens of thousands of rows.
use std::collections::HashMap;

use rusqlite::Connection;

use super::link_service;
use crate::models::{CellValue, FieldDto, FieldOptions, FieldType, RollupExpr};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::record_repo::ident;
use crate::server::AppResult;

pub struct Computed {
    /// The subquery, ready to put in parentheses.
    pub sql: String,
    /// The linked table's field being looked up or aggregated.
    pub target: FieldDto,
    /// None for a lookup.
    pub rollup: Option<RollupExpr>,
}

impl Computed {
    /// What filters and sorts treat the value as.
    pub fn value_type(&self) -> FieldType {
        match self.rollup {
            None | Some(RollupExpr::ArrayJoin) => FieldType::SingleLineText,
            Some(RollupExpr::Min | RollupExpr::Max) if self.target.field_type.is_date() => FieldType::Date,
            Some(_) => FieldType::Number,
        }
    }
}

/// A generated id as an SQL string literal (ids are alphanumeric; anything else is a bug).
pub fn lit(id: &str) -> String {
    assert!(id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "unsafe id: {id}");
    format!("'{id}'")
}

/// `(link field id, target field id, rollup expression)` of a computed field.
pub fn refs(f: &FieldDto) -> Option<(&str, &str, Option<RollupExpr>)> {
    match &f.options {
        Some(FieldOptions::Lookup { link_field_id, lookup_field_id }) => Some((link_field_id, lookup_field_id, None)),
        Some(FieldOptions::Rollup { link_field_id, lookup_field_id, expression, .. }) => {
            Some((link_field_id, lookup_field_id, Some(*expression)))
        }
        _ => None,
    }
}

/// Checks the references of `f` (link field in `fields`, target field in the link's table, an
/// expression that fits the target's type) and builds its subquery. None when any is broken.
pub fn resolve(c: &Connection, f: &FieldDto, fields: &[FieldRow], main_table: &str) -> AppResult<Option<Computed>> {
    let Some((link_id, target_id, rollup)) = refs(f) else { return Ok(None) };
    let Some(link) = fields.iter().find(|l| l.dto.id == link_id && l.dto.field_type == FieldType::Link) else {
        return Ok(None);
    };
    let Ok(t) = link_service::target(c, link) else { return Ok(None) };
    let Some(target) = field_repo::get(c, target_id)?.filter(|x| x.dto.table_id == t.table.id && x.dto.field_type.has_column())
    else {
        return Ok(None);
    };
    let ft = target.dto.field_type;
    if rollup.is_some_and(|e| !e.accepts(ft)) {
        return Ok(None);
    }
    let col = format!("f.{}", ident(&target.db_field_name));
    let from = format!(
        "link_edge e JOIN {} f ON f.__id = e.to_record_id WHERE e.field_id = {} AND e.from_record_id = {}.__id AND f.__deleted_time IS NULL",
        ident(&t.table.db_table_name),
        lit(link_id),
        ident(main_table)
    );
    let ordered = |agg: &str| format!(r#"SELECT {agg} FROM (SELECT {col} AS v FROM {from} AND {col} IS NOT NULL ORDER BY e."order")"#);
    let sql = match rollup {
        None => format!(r#"SELECT NULLIF(json_group_array(v), '[]') FROM (SELECT {col} AS v FROM {from} ORDER BY e."order")"#),
        Some(RollupExpr::CountAll) => format!("SELECT COUNT(*) FROM {from}"),
        Some(RollupExpr::CountA) => format!("SELECT COUNT(NULLIF({col}, '')) FROM {from}"),
        Some(RollupExpr::CountDistinct) => format!("SELECT COUNT(DISTINCT NULLIF({col}, '')) FROM {from}"),
        Some(RollupExpr::Sum) => format!("SELECT SUM({col}) FROM {from}"),
        Some(RollupExpr::Average) => format!("SELECT AVG({col}) FROM {from}"),
        Some(RollupExpr::Min) => format!("SELECT MIN({col}) FROM {from}"),
        Some(RollupExpr::Max) => format!("SELECT MAX({col}) FROM {from}"),
        Some(RollupExpr::And) => format!("SELECT MIN(COALESCE({col}, 0)) FROM {from}"),
        Some(RollupExpr::Or) => format!("SELECT MAX(COALESCE({col}, 0)) FROM {from}"),
        Some(RollupExpr::ArrayJoin) => ordered("group_concat(v, ', ')"),
    };
    Ok(Some(Computed { sql, target: target.dto, rollup }))
}

/// Every resolvable computed field of the table, by field id.
pub fn build(c: &Connection, fields: &[FieldRow], main_table: &str) -> AppResult<HashMap<String, Computed>> {
    let mut out = HashMap::new();
    for f in fields.iter().filter(|f| f.dto.field_type.is_computed()) {
        if let Some(x) = resolve(c, &f.dto, fields, main_table)? {
            out.insert(f.dto.id.clone(), x);
        }
    }
    Ok(out)
}

/// The repo hands back the subquery's raw value (null, number or text); this gives it its type.
pub fn finish(comp: &Computed, raw: CellValue) -> CellValue {
    match (comp.rollup, raw) {
        (_, CellValue::Null) => CellValue::Null,
        (None, CellValue::Text(json)) => lookup_values(&comp.target, &json),
        (Some(RollupExpr::And | RollupExpr::Or), CellValue::Number(n)) => CellValue::Bool(n != 0.0),
        (Some(RollupExpr::Min | RollupExpr::Max), CellValue::Text(s)) if comp.target.field_type.is_date() => CellValue::Date(s),
        (_, v) => v,
    }
}

fn lookup_values(target: &FieldDto, json: &str) -> CellValue {
    use serde_json::Value as J;
    let Ok(J::Array(items)) = serde_json::from_str(json) else { return CellValue::Null };
    let name = |id: &str| target.choices().iter().find(|c| c.id == id).map(|c| c.name.clone());
    let out: Vec<CellValue> = items
        .into_iter()
        .filter_map(|v| match (target.field_type, v) {
            (FieldType::Checkbox, v) => Some(CellValue::Bool(v.as_i64() == Some(1))),
            (_, J::Null) => None,
            (t, J::Number(n)) if t.is_numeric() => n.as_f64().map(CellValue::Number),
            (t, J::String(s)) if t.is_date() => Some(CellValue::Date(s)),
            (FieldType::SingleSelect, J::String(id)) => name(&id).map(CellValue::Text),
            (FieldType::MultipleSelect, J::String(ids)) => {
                let names: Vec<String> =
                    serde_json::from_str::<Vec<String>>(&ids).unwrap_or_default().iter().filter_map(|i| name(i)).collect();
                (!names.is_empty()).then(|| CellValue::Text(names.join(", ")))
            }
            (_, J::String(s)) => Some(CellValue::Text(s)),
            _ => None,
        })
        .collect();
    if out.is_empty() { CellValue::Null } else { CellValue::Array(out) }
}
