//! Turns a view's filter and sort into SQL for the physical table. Column names come from field
//! rows (generated ids); every user value is a bound parameter.
use std::collections::HashMap;

use rusqlite::types::Value;

use super::computed::{lit, Computed};
use crate::models::{FieldOptions, FieldType, FilterCondition, FilterGroup, FilterItem, FilterOperator, SortOrder, ViewDto};
use crate::server::repos::field_repo::FieldRow;
use crate::server::repos::record_repo::{column_sql, ident};

/// Link field id -> (foreign physical table, foreign title column): what filter and sort need
/// to reach a link's title.
pub type LinkTargets = HashMap<String, (String, String)>;

/// What a query needs to know about link and computed fields (see `QueryCtx::load`).
pub struct QueryCtx {
    pub links: LinkTargets,
    pub computed: HashMap<String, Computed>,
}

impl QueryCtx {
    pub fn load(c: &rusqlite::Connection, fields: &[FieldRow], main_table: &str) -> crate::server::AppResult<Self> {
        let mut links = HashMap::new();
        for f in fields.iter().filter(|f| f.dto.field_type == FieldType::Link) {
            let t = super::link_service::target(c, f)?;
            links.insert(f.dto.id.clone(), (t.table.db_table_name, t.title_col));
        }
        Ok(QueryCtx { links, computed: super::computed::build(c, fields, main_table)? })
    }
}

pub struct RecordQuery {
    /// `WHERE …` or empty.
    pub where_sql: String,
    pub params: Vec<Value>,
    /// `ORDER BY …`, always ending in row order so results are stable.
    pub order_sql: String,
}

/// `search` (if any) keeps rows where any visible column contains it, on top of the filter.
/// `today` is the user's `YYYY-MM-DD` (empty: relative date conditions are skipped).
pub fn build(view: &ViewDto, fields: &[FieldRow], search: Option<&str>, table: &str, qc: &QueryCtx, today: &str) -> RecordQuery {
    let ctx = Ctx { table: ident(table), links: &qc.links, computed: &qc.computed, today };
    // Computed fields stand in with their subquery; ones with broken references are left out.
    let cols: HashMap<&str, (String, FieldType)> = fields
        .iter()
        .filter_map(|f| match qc.computed.get(&f.dto.id) {
            Some(c) => Some((f.dto.id.as_str(), (format!("({})", c.sql), c.value_type()))),
            None if f.dto.field_type.is_computed() => None,
            None => Some((f.dto.id.as_str(), (column_sql(f), f.dto.field_type))),
        })
        .collect();
    let mut params = Vec::new();
    // Records in the trash are never listed.
    let mut clauses: Vec<String> = vec!["__deleted_time IS NULL".into()];
    clauses.extend(view.filter.as_ref().and_then(|g| group_sql(g, &cols, &ctx, &mut params)));
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        let any: Vec<String> = fields
            .iter()
            // Selects hold ids, not the names the user sees, and a checkbox has no text.
            .filter(|f| f.dto.field_type.has_column() && !f.dto.field_type.is_select() && f.dto.field_type != FieldType::Checkbox)
            .filter(|f| f.dto.is_primary || !view.is_hidden(&f.dto.id))
            .map(|f| {
                params.push(Value::Text(q.to_string()));
                format!("instr(lower({}), lower(?)) > 0", column_sql(f))
            })
            .collect();
        if !any.is_empty() {
            clauses.push(format!("({})", any.join(" OR ")));
        }
    }
    let where_sql = if clauses.is_empty() { String::new() } else { format!("WHERE {}", clauses.join(" AND ")) };

    // ponytail: SQLite's lower() and NOCASE only fold ASCII; add ICU or a folded shadow column if
    // accented text needs case-insensitive matching.
    // Group fields come first so every group is contiguous, empties leading ("(Empty)" is the first
    // group); then the view's own sort.
    let dir = |o: SortOrder| if o == SortOrder::Asc { "ASC" } else { "DESC" };
    let mut order: Vec<String> = Vec::new();
    for g in &view.group {
        if let Some(f) = fields.iter().find(|f| f.dto.id == g.field_id) {
            let e = sort_expr(f, &ctx);
            order.push(format!("({e}) IS NULL DESC"));
            order.push(format!("{e} {}", dir(g.order)));
        }
    }
    order.extend(view.sort.iter().filter_map(|s| {
        let f = fields.iter().find(|f| f.dto.id == s.field_id)?;
        Some(format!("{} {}", sort_expr(f, &ctx), dir(s.order)))
    }));
    order.push("__auto_number".into());
    RecordQuery { where_sql, params, order_sql: format!("ORDER BY {}", order.join(", ")) }
}

/// What a column sorts by: text ignores case, a single select follows its choices' order.
/// ponytail: a multi select sorts by its stored JSON text.
fn sort_expr(f: &FieldRow, ctx: &Ctx) -> String {
    let col = column_sql(f);
    match (f.dto.field_type, &f.dto.options) {
        (t, _) if t.is_computed() => match ctx.computed.get(&f.dto.id) {
            Some(c) if c.value_type() == FieldType::SingleLineText => format!("({}) COLLATE NOCASE", c.sql),
            Some(c) => format!("({})", c.sql),
            None => "__auto_number".into(),
        },
        (FieldType::Link, _) => match ctx.links.get(&f.dto.id) {
            // The first linked record's title.
            Some((ft, fc)) => format!(
                r#"(SELECT CAST(f.{} AS TEXT) FROM link_edge e JOIN {} f ON f.__id = e.to_record_id
                    WHERE e.field_id = {} AND e.from_record_id = {}.__id AND f.__deleted_time IS NULL
                    ORDER BY e."order" LIMIT 1) COLLATE NOCASE"#,
                ident(fc),
                ident(ft),
                lit(&f.dto.id),
                ctx.table
            ),
            None => "__auto_number".into(),
        },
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
fn group_sql(group: &FilterGroup, cols: &HashMap<&str, (String, FieldType)>, ctx: &Ctx, params: &mut Vec<Value>) -> Option<String> {
    let parts: Vec<String> = group
        .items
        .iter()
        .filter_map(|item| match item {
            FilterItem::Condition(c) => condition_sql(c, cols, ctx, params),
            FilterItem::Group(g) => group_sql(g, cols, ctx, params),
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
struct Ctx<'a> {
    /// Quoted physical table being queried (subqueries reach its row as `<table>.__id`).
    table: String,
    links: &'a LinkTargets,
    computed: &'a HashMap<String, Computed>,
    today: &'a str,
}

fn condition_sql(
    c: &FilterCondition,
    cols: &HashMap<&str, (String, FieldType)>,
    ctx: &Ctx,
    params: &mut Vec<Value>,
) -> Option<String> {
    use FilterOperator::*;
    let (col, ft) = cols.get(c.field_id.as_str())?;
    let value = c.value.as_deref().unwrap_or("");
    if c.operator.needs_value() && value.is_empty() {
        return None;
    }
    if *ft == FieldType::Link {
        let (fname, fcol) = ctx.links.get(c.field_id.as_str())?;
        let mine = format!("e.field_id = ? AND e.from_record_id = {}.__id", ctx.table);
        params.push(Value::Text(c.field_id.clone()));
        return Some(match c.operator {
            IsEmpty => format!("NOT EXISTS (SELECT 1 FROM link_edge e WHERE {mine})"),
            IsNotEmpty => format!("EXISTS (SELECT 1 FROM link_edge e WHERE {mine})"),
            HasAnyOf | HasNoneOf => {
                let ids: Vec<&str> = value.split(',').filter(|s| !s.is_empty()).collect();
                if ids.is_empty() {
                    params.pop();
                    return None;
                }
                params.extend(ids.iter().map(|i| Value::Text(i.to_string())));
                let any = format!("EXISTS (SELECT 1 FROM link_edge e WHERE {mine} AND e.to_record_id IN ({}))", vec!["?"; ids.len()].join(","));
                if c.operator == HasAnyOf { any } else { format!("NOT {any}") }
            }
            Contains => {
                params.push(Value::Text(value.to_string()));
                format!(
                    "EXISTS (SELECT 1 FROM link_edge e JOIN {} f ON f.__id = e.to_record_id WHERE {mine}
                     AND f.__deleted_time IS NULL AND instr(lower(CAST(f.{} AS TEXT)), lower(?)) > 0)",
                    ident(fname),
                    ident(fcol)
                )
            }
            _ => {
                params.pop();
                return None;
            }
        });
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
    if ft.is_date() && matches!(c.operator, IsToday | IsBeforeToday | IsAfterToday | IsWithinDays | IsInLastDays | IsThisWeek | IsThisMonth) {
        if ctx.today.is_empty() {
            return None;
        }
        let t = || Value::Text(ctx.today.to_string());
        let days = |sign: &str| -> Option<Value> {
            let n: u32 = value.trim().parse().ok().filter(|n| *n <= 36_500)?;
            Some(Value::Text(format!("{sign}{n} days")))
        };
        return Some(match c.operator {
            IsToday | IsBeforeToday | IsAfterToday => {
                params.push(t());
                let op = match c.operator { IsToday => "=", IsBeforeToday => "<", _ => ">" };
                format!("date({col}) {op} date(?)")
            }
            IsWithinDays => {
                params.extend([t(), t(), days("+")?]);
                format!("date({col}) BETWEEN date(?) AND date(?, ?)")
            }
            IsInLastDays => {
                params.extend([t(), days("-")?, t()]);
                format!("date({col}) BETWEEN date(?, ?) AND date(?)")
            }
            // Monday to Sunday.
            IsThisWeek => {
                params.extend([t(), t()]);
                format!("date({col}) BETWEEN date(?, 'weekday 0', '-6 days') AND date(?, 'weekday 0')")
            }
            _ => {
                params.extend([t(), t()]);
                format!("date({col}) BETWEEN date(?, 'start of month') AND date(?, 'start of month', '+1 month', '-1 day')")
            }
        });
    }
    if ft.is_date() {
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
