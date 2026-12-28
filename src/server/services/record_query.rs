//! Turns a view's filter and sort into SQL for the physical table. Column names come from field
//! rows (generated ids); every user value is a bound parameter.
use std::collections::HashMap;

use rusqlite::types::Value;

use crate::models::{FieldOptions, FieldType, FilterCondition, FilterGroup, FilterItem, FilterOperator, SortOrder, ViewDto};
use crate::server::repos::field_repo::FieldRow;
use crate::server::repos::record_repo::ident;

pub struct RecordQuery {
    /// `WHERE …` or empty.
    pub where_sql: String,
    pub params: Vec<Value>,
    /// `ORDER BY …`, always ending in row order so results are stable.
    pub order_sql: String,
}

/// `search` (if any) keeps rows where any visible column contains it, on top of the filter.
pub fn build(view: &ViewDto, fields: &[FieldRow], search: Option<&str>) -> RecordQuery {
    let cols: HashMap<&str, (String, FieldType)> =
        fields.iter().map(|f| (f.dto.id.as_str(), (ident(&f.db_field_name), f.dto.field_type))).collect();
    let mut params = Vec::new();
    let mut clauses: Vec<String> = view.filter.as_ref().and_then(|g| group_sql(g, &cols, &mut params)).into_iter().collect();
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        let any: Vec<String> = fields
            .iter()
            // Selects hold ids, not the names the user sees, and a checkbox has no text.
            .filter(|f| !f.dto.field_type.is_select() && f.dto.field_type != FieldType::Checkbox)
            .filter(|f| f.dto.is_primary || !view.is_hidden(&f.dto.id))
            .map(|f| {
                params.push(Value::Text(q.to_string()));
                format!("instr(lower({}), lower(?)) > 0", ident(&f.db_field_name))
            })
            .collect();
        if !any.is_empty() {
            clauses.push(format!("({})", any.join(" OR ")));
        }
    }
    let where_sql = if clauses.is_empty() { String::new() } else { format!("WHERE {}", clauses.join(" AND ")) };

    // ponytail: SQLite's lower() and NOCASE only fold ASCII; add ICU or a folded shadow column if
    // accented text needs case-insensitive matching.
    let mut order: Vec<String> = view
        .sort
        .iter()
        .filter_map(|s| {
            let f = fields.iter().find(|f| f.dto.id == s.field_id)?;
            let dir = match s.order {
                SortOrder::Asc => "ASC",
                SortOrder::Desc => "DESC",
            };
            Some(format!("{} {dir}", sort_expr(f)))
        })
        .collect();
    order.push("__auto_number".into());
    RecordQuery { where_sql, params, order_sql: format!("ORDER BY {}", order.join(", ")) }
}

/// What a column sorts by: text ignores case, a single select follows its choices' order.
/// ponytail: a multi select sorts by its stored JSON text.
fn sort_expr(f: &FieldRow) -> String {
    let col = ident(&f.db_field_name);
    match (f.dto.field_type, &f.dto.options) {
        (FieldType::SingleSelect, Some(FieldOptions::Select { choices })) if !choices.is_empty() => {
            // Choice ids are checked to be alphanumeric when the field is created.
            let whens: String = choices.iter().enumerate().map(|(i, c)| format!(" WHEN '{}' THEN {i}", c.id)).collect();
            format!("CASE {col}{whens} END")
        }
        (t, _) if t.is_text() || t.is_select() => format!("{col} COLLATE NOCASE"),
        _ => col,
    }
}

/// None when the group has nothing that applies (so it doesn't filter anything out).
fn group_sql(group: &FilterGroup, cols: &HashMap<&str, (String, FieldType)>, params: &mut Vec<Value>) -> Option<String> {
    let parts: Vec<String> = group
        .items
        .iter()
        .filter_map(|item| match item {
            FilterItem::Condition(c) => condition_sql(c, cols, params),
            FilterItem::Group(g) => group_sql(g, cols, params),
        })
        .collect();
    let joiner = match group.conjunction {
        crate::models::Conjunction::And => " AND ",
        crate::models::Conjunction::Or => " OR ",
    };
    (!parts.is_empty()).then(|| format!("({})", parts.join(joiner)))
}

/// A condition still being written (no value yet, or one the field can't read) or on a field
/// that's gone is skipped, as Teable does.
fn condition_sql(c: &FilterCondition, cols: &HashMap<&str, (String, FieldType)>, params: &mut Vec<Value>) -> Option<String> {
    use FilterOperator::*;
    let (col, ft) = cols.get(c.field_id.as_str())?;
    let value = c.value.as_deref().unwrap_or("");
    if c.operator.needs_value() && value.is_empty() {
        return None;
    }
    // Empty cells are stored as NULL, so "is not" / "does not contain" must keep NULL rows.
    match c.operator {
        IsEmpty => return Some(format!("({col} IS NULL OR {col} = '')")),
        IsNotEmpty => return Some(format!("({col} IS NOT NULL AND {col} != '')")),
        IsChecked => return Some(format!("{col} = 1")),
        IsNotChecked => return Some(format!("({col} IS NULL OR {col} != 1)")),
        _ => {}
    }
    if ft.is_numeric() {
        let n: f64 = value.trim().parse().ok().filter(|n: &f64| n.is_finite())?;
        params.push(Value::Real(n));
        return Some(match c.operator {
            Is => format!("{col} = ?"),
            IsNot => format!("({col} IS NULL OR {col} != ?)"),
            Gt => format!("{col} > ?"),
            Gte => format!("{col} >= ?"),
            Lt => format!("{col} < ?"),
            Lte => format!("{col} <= ?"),
            _ => return None,
        });
    }
    if *ft == FieldType::Date {
        // ponytail: compares whole days, ignoring the time of day; add datetime(?) compares if needed.
        let op = match c.operator {
            Is => "=",
            IsBefore => "<",
            IsAfter => ">",
            IsOnOrBefore => "<=",
            IsOnOrAfter => ">=",
            _ => return None,
        };
        params.push(Value::Text(value.to_string()));
        return Some(format!("date({col}) {op} date(?)"));
    }
    if ft.is_select() {
        let ids: Vec<&str> = if c.operator.takes_many() { value.split(',').filter(|s| !s.is_empty()).collect() } else { vec![value] };
        if ids.is_empty() {
            return None;
        }
        let marks = vec!["?"; ids.len()].join(",");
        let one = |params: &mut Vec<Value>| params.extend(ids.iter().map(|i| Value::Text(i.to_string())));
        let in_set = format!("EXISTS (SELECT 1 FROM json_each({col}) WHERE value IN ({marks}))");
        one(params);
        return Some(match c.operator {
            Is => format!("{col} = ?"),
            IsNot => format!("({col} IS NULL OR {col} != ?)"),
            IsAnyOf => format!("{col} IN ({marks})"),
            IsNoneOf => format!("({col} IS NULL OR {col} NOT IN ({marks}))"),
            HasAnyOf => in_set,
            HasNoneOf => format!("NOT {in_set}"),
            HasAllOf => format!(
                "(SELECT COUNT(DISTINCT value) FROM json_each({col}) WHERE value IN ({marks})) = {}",
                ids.len()
            ),
            _ => return None,
        });
    }
    let mut bind = || params.push(Value::Text(value.to_string()));
    Some(match c.operator {
        Is => {
            bind();
            format!("{col} = ? COLLATE NOCASE")
        }
        IsNot => {
            bind();
            format!("({col} IS NULL OR {col} != ? COLLATE NOCASE)")
        }
        Contains => {
            bind();
            format!("instr(lower({col}), lower(?)) > 0")
        }
        DoesNotContain => {
            bind();
            format!("({col} IS NULL OR instr(lower({col}), lower(?)) = 0)")
        }
        _ => return None,
    })
}
