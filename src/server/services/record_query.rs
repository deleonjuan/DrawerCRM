//! Turns a view's filter and sort into SQL for the physical table. Column names come from field
//! rows (generated ids); every user value is a bound parameter.
use std::collections::HashMap;

use rusqlite::types::Value;

use crate::models::{FilterCondition, FilterGroup, FilterItem, FilterOperator, SortOrder, ViewDto};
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
    let cols: HashMap<&str, String> = fields.iter().map(|f| (f.dto.id.as_str(), ident(&f.db_field_name))).collect();
    let mut params = Vec::new();
    let mut clauses: Vec<String> = view.filter.as_ref().and_then(|g| group_sql(g, &cols, &mut params)).into_iter().collect();
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        let any: Vec<String> = fields
            .iter()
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
            let col = cols.get(s.field_id.as_str())?;
            let dir = match s.order {
                SortOrder::Asc => "ASC",
                SortOrder::Desc => "DESC",
            };
            Some(format!("{col} COLLATE NOCASE {dir}"))
        })
        .collect();
    order.push("__auto_number".into());
    RecordQuery { where_sql, params, order_sql: format!("ORDER BY {}", order.join(", ")) }
}

/// None when the group has nothing that applies (so it doesn't filter anything out).
fn group_sql(group: &FilterGroup, cols: &HashMap<&str, String>, params: &mut Vec<Value>) -> Option<String> {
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

/// A condition still being written (no value yet) or on a field that's gone is skipped, as Teable does.
fn condition_sql(c: &FilterCondition, cols: &HashMap<&str, String>, params: &mut Vec<Value>) -> Option<String> {
    let col = cols.get(c.field_id.as_str())?;
    let value = c.value.as_deref().unwrap_or("");
    if c.operator.needs_value() && value.is_empty() {
        return None;
    }
    let mut bind = || params.push(Value::Text(value.to_string()));
    // Empty cells are stored as NULL, so "is not" / "does not contain" must keep NULL rows.
    Some(match c.operator {
        FilterOperator::Is => {
            bind();
            format!("{col} = ? COLLATE NOCASE")
        }
        FilterOperator::IsNot => {
            bind();
            format!("({col} IS NULL OR {col} != ? COLLATE NOCASE)")
        }
        FilterOperator::Contains => {
            bind();
            format!("instr(lower({col}), lower(?)) > 0")
        }
        FilterOperator::DoesNotContain => {
            bind();
            format!("({col} IS NULL OR instr(lower({col}), lower(?)) = 0)")
        }
        FilterOperator::IsEmpty => format!("({col} IS NULL OR {col} = '')"),
        FilterOperator::IsNotEmpty => format!("({col} IS NOT NULL AND {col} != '')"),
    })
}
