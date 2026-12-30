//! Turning records (already ordered by the group fields) into rows for the grid: a header for each
//! group, nested up to three deep, and the records of the groups that aren't collapsed.
use std::collections::HashSet;

use crate::models::{CellValue, FieldDto, RecordDto};

#[derive(Clone, Debug, PartialEq)]
pub enum GridRow {
    Header {
        /// Identifies the group (its path of values) for collapsing.
        key: String,
        depth: usize,
        /// The field this level groups by.
        field: FieldDto,
        value: CellValue,
        /// Records in the group (also when it is collapsed).
        count: usize,
        collapsed: bool,
        /// Field and value of every level down to this one (what a record added here starts with).
        path: Vec<(String, CellValue)>,
        /// The innermost level, which shows the "+".
        last_level: bool,
    },
    Record {
        /// 1-based position among all the records (the row number stays put when groups collapse).
        number: usize,
        record: RecordDto,
    },
}

fn value_key(v: &CellValue) -> String {
    format!("{v:?}")
}

/// `records` must already be ordered so each group is contiguous (the server does that).
/// ponytail: counts are of the loaded page (500 records); with pagination they must come from the
/// server (a GROUP BY query).
pub fn build_rows(records: &[RecordDto], group_fields: &[FieldDto], collapsed: &HashSet<String>) -> Vec<GridRow> {
    let numbered: Vec<(usize, &RecordDto)> = records.iter().enumerate().map(|(i, r)| (i + 1, r)).collect();
    let mut out = Vec::new();
    emit(&numbered, group_fields, 0, "", &[], collapsed, &mut out);
    out
}

fn emit(
    recs: &[(usize, &RecordDto)],
    fields: &[FieldDto],
    depth: usize,
    parent: &str,
    path: &[(String, CellValue)],
    collapsed: &HashSet<String>,
    out: &mut Vec<GridRow>,
) {
    let Some(field) = fields.get(depth) else {
        out.extend(recs.iter().map(|(n, r)| GridRow::Record { number: *n, record: (*r).clone() }));
        return;
    };
    let mut i = 0;
    while i < recs.len() {
        let value = recs[i].1.cells.get(&field.id).cloned().unwrap_or(CellValue::Null);
        let k = value_key(&value);
        let mut j = i;
        while j < recs.len() && value_key(&recs[j].1.cells.get(&field.id).cloned().unwrap_or(CellValue::Null)) == k {
            j += 1;
        }
        let key = format!("{parent}/{}={k}", field.id);
        let is_collapsed = collapsed.contains(&key);
        let mut here = path.to_vec();
        here.push((field.id.clone(), value.clone()));
        out.push(GridRow::Header {
            key: key.clone(),
            depth,
            field: field.clone(),
            value,
            count: j - i,
            collapsed: is_collapsed,
            path: here.clone(),
            last_level: depth + 1 == fields.len(),
        });
        if !is_collapsed {
            emit(&recs[i..j], fields, depth + 1, &key, &here, collapsed, out);
        }
        i = j;
    }
}

/// The keys of every group header (to collapse or expand them all).
pub fn all_group_keys(records: &[RecordDto], group_fields: &[FieldDto]) -> Vec<String> {
    build_rows(records, group_fields, &HashSet::new())
        .into_iter()
        .filter_map(|r| match r {
            GridRow::Header { key, .. } => Some(key),
            GridRow::Record { .. } => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::FieldType;

    fn field(id: &str) -> FieldDto {
        FieldDto { id: id.into(), table_id: "t".into(), name: id.into(), field_type: FieldType::SingleLineText, options: None, is_primary: false, order: 1.0, has_error: false }
    }

    fn rec(id: &str, a: Option<&str>, b: Option<&str>) -> RecordDto {
        let mut cells = std::collections::HashMap::new();
        cells.insert("a".to_string(), a.map_or(CellValue::Null, |s| CellValue::Text(s.into())));
        cells.insert("b".to_string(), b.map_or(CellValue::Null, |s| CellValue::Text(s.into())));
        RecordDto { id: id.into(), auto_number: 1, cells }
    }

    fn shape(rows: &[GridRow]) -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                GridRow::Header { depth, count, collapsed, .. } => {
                    format!("{}H{}{}", "-".repeat(*depth), count, if *collapsed { "!" } else { "" })
                }
                GridRow::Record { record, .. } => format!("r{}", record.id),
            })
            .collect()
    }

    #[test]
    fn no_grouping_is_just_records() {
        let rows = build_rows(&[rec("1", None, None), rec("2", None, None)], &[], &HashSet::new());
        assert_eq!(shape(&rows), ["r1", "r2"]);
    }

    #[test]
    fn nested_groups_with_counts() {
        // Ordered by a, then b: (x,1) (x,1) (x,2) (y,-)
        let recs = [rec("1", Some("x"), Some("1")), rec("2", Some("x"), Some("1")), rec("3", Some("x"), Some("2")), rec("4", Some("y"), None)];
        let rows = build_rows(&recs, &[field("a"), field("b")], &HashSet::new());
        assert_eq!(shape(&rows), ["H3", "-H2", "r1", "r2", "-H1", "r3", "H1", "-H1", "r4"]);
        let GridRow::Header { last_level, path, .. } = &rows[1] else { panic!() };
        assert!(*last_level && path.len() == 2);
        let GridRow::Header { last_level, .. } = &rows[0] else { panic!() };
        assert!(!*last_level);
    }

    #[test]
    fn collapsing_hides_the_group_but_keeps_its_count() {
        let recs = [rec("1", Some("x"), None), rec("2", Some("x"), None), rec("3", Some("y"), None)];
        let all = build_rows(&recs, &[field("a")], &HashSet::new());
        let GridRow::Header { key, .. } = &all[0] else { panic!() };
        let collapsed: HashSet<String> = [key.clone()].into();
        let rows = build_rows(&recs, &[field("a")], &collapsed);
        assert_eq!(shape(&rows), ["H2!", "H1", "r3"]);
        // Record numbers don't change when a group is collapsed.
        let GridRow::Record { number, .. } = &rows[2] else { panic!() };
        assert_eq!(*number, 3);
        assert_eq!(all_group_keys(&recs, &[field("a")]).len(), 2);
    }

    #[test]
    fn an_empty_value_is_its_own_group_and_a_collapsed_parent_hides_the_children() {
        let recs = [rec("1", None, Some("p")), rec("2", Some("x"), Some("p"))];
        let rows = build_rows(&recs, &[field("a"), field("b")], &HashSet::new());
        let GridRow::Header { value, .. } = &rows[0] else { panic!() };
        assert_eq!(*value, CellValue::Null);
        assert_eq!(rows.len(), 6);
        let GridRow::Header { key, .. } = &rows[0] else { panic!() };
        let rows = build_rows(&recs, &[field("a"), field("b")], &[key.clone()].into());
        assert_eq!(rows.len(), 4); // the empty group's header only, then x with its p and record
    }
}
