//! Lookup and rollup fields. Nothing is stored: each one is a correlated subquery over `link_edge`
//! that queries inline (SELECT, filter and sort alike), so values are never stale.
//! ponytail: recomputed on every query; store values only if a table grows to tens of thousands of rows.
use std::collections::HashMap;

use rusqlite::Connection;

use super::link_service;
use super::formula;
use crate::models::{CellValue, FieldDto, FieldOptions, FieldType, ResultType, RollupExpr};
use crate::server::repos::field_repo::{self, FieldRow};
use crate::server::repos::record_repo::ident;
use crate::server::AppResult;

pub struct Computed {
    /// The expression, ready to put in parentheses.
    pub sql: String,
    pub kind: Kind,
}

pub enum Kind {
    /// The linked table's field being looked up.
    Lookup(FieldDto),
    Rollup(RollupExpr, FieldDto),
    Formula(ResultType),
}

impl Computed {
    /// What filters and sorts treat the value as.
    pub fn value_type(&self) -> FieldType {
        match &self.kind {
            Kind::Lookup(_) | Kind::Rollup(RollupExpr::ArrayJoin, _) => FieldType::SingleLineText,
            Kind::Rollup(RollupExpr::Min | RollupExpr::Max, t) if t.field_type == FieldType::Date => FieldType::Date,
            Kind::Rollup(..) => FieldType::Number,
            Kind::Formula(ResultType::Number) => FieldType::Number,
            Kind::Formula(ResultType::Text) => FieldType::SingleLineText,
            Kind::Formula(ResultType::Bool) => FieldType::Checkbox,
            Kind::Formula(ResultType::Date) => FieldType::Date,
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
        "link_edge e JOIN {} f ON f.__id = e.to_record_id WHERE e.field_id = {} AND e.from_record_id = {}.__id",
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
    let kind = match rollup {
        None => Kind::Lookup(target.dto),
        Some(e) => Kind::Rollup(e, target.dto),
    };
    Ok(Some(Computed { sql, kind }))
}

/// Every computed field of the table that still resolves, by field id. Lookups and rollups first,
/// since formulas may refer to them.
pub fn build(c: &Connection, fields: &[FieldRow], main_table: &str) -> AppResult<HashMap<String, Computed>> {
    let mut out = HashMap::new();
    for f in fields.iter().filter(|f| f.dto.field_type.is_computed()) {
        if let Some(x) = resolve(c, &f.dto, fields, main_table)? {
            out.insert(f.dto.id.clone(), x);
        }
    }
    for f in fields.iter().filter(|f| f.dto.field_type == FieldType::Formula) {
        let Some(FieldOptions::Formula { expression, .. }) = &f.dto.options else { continue };
        let done = formula::compile(expression, &formula::Scope { fields, computed: &out }, Some(&f.dto.id));
        if let Ok(d) = done {
            out.insert(f.dto.id.clone(), Computed { sql: d.sql, kind: Kind::Formula(d.result_type) });
        }
    }
    Ok(out)
}

/// The repo hands back the expression's raw value (null, number or text); this gives it its type.
pub fn finish(comp: &Computed, raw: CellValue) -> CellValue {
    match (&comp.kind, raw) {
        (_, CellValue::Null) => CellValue::Null,
        (Kind::Lookup(target), CellValue::Text(json)) => lookup_values(target, &json),
        (Kind::Rollup(RollupExpr::And | RollupExpr::Or, _), CellValue::Number(n)) => CellValue::Bool(n != 0.0),
        (Kind::Rollup(RollupExpr::Min | RollupExpr::Max, t), CellValue::Text(s)) if t.field_type == FieldType::Date => CellValue::Date(s),
        (Kind::Formula(ResultType::Bool), CellValue::Number(n)) => CellValue::Bool(n != 0.0),
        (Kind::Formula(ResultType::Date), CellValue::Text(s)) => CellValue::Date(s),
        (Kind::Formula(ResultType::Text), CellValue::Number(n)) => CellValue::Text(n.to_string()),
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
            (FieldType::Date, J::String(s)) => Some(CellValue::Date(s)),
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
