use rusqlite::Connection;

use super::db;
use super::services::{base_service, field_service, node_service, record_service, space_service, table_service};
use crate::models::{CellValue, FieldType, NodeKind};

/// Fresh database with one space and one base; returns the base id.
fn setup() -> (Connection, String) {
    let c = db::open(":memory:").unwrap();
    let space = space_service::create_space(&c, None).unwrap();
    let base = base_service::create_base(&c, &space.id, None).unwrap().id;
    (c, base)
}

#[test]
fn new_table_has_meta_primary_field_rows_and_node() {
    let (mut c, base) = setup();
    let t = table_service::create_table(&mut c, &base, None, None).unwrap();
    assert_eq!(t.name, "Table 1");
    assert_eq!(t.fields.len(), 1);
    assert!(t.fields[0].is_primary);
    assert_eq!(t.fields[0].name, "Name");
    assert_eq!(record_service::list_records(&c, &t.id, 0, 100, None).unwrap().len(), 3);
    let tree = node_service::tree(&c, &base).unwrap();
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].resource_id, t.id);
    assert_eq!(tree[0].kind, NodeKind::Table { plugin_id: None });
    let t2 = table_service::create_table(&mut c, &base, None, None).unwrap();
    assert_eq!(t2.name, "Table 2");
}

#[test]
fn cells_round_trip_and_field_rename_keeps_data() {
    let (mut c, base) = setup();
    let t = table_service::create_table(&mut c, &base, None, None).unwrap();
    let f = field_service::create_field(&mut c, &t.id, None, FieldType::SingleLineText).unwrap();
    assert_eq!(f.name, "Field 2");
    let rec = record_service::list_records(&c, &t.id, 0, 100, None).unwrap().remove(0);

    let v = record_service::update_cell(&c, &t.id, &rec.id, &f.id, CellValue::Text("a\nb".into())).unwrap();
    assert_eq!(v, CellValue::Text("a b".into()));
    field_service::rename_field(&c, &f.id, "  Title ").unwrap();

    let t = table_service::get_table(&c, &t.id).unwrap();
    assert_eq!(t.fields[1].name, "Title");
    let rec = record_service::list_records(&c, &t.id, 0, 100, None).unwrap().remove(0);
    assert_eq!(rec.cells[&f.id], CellValue::Text("a b".into()));
    assert_eq!(rec.cells[&t.fields[0].id], CellValue::Null);

    let empty = record_service::update_cell(&c, &t.id, &rec.id, &f.id, CellValue::Text(String::new())).unwrap();
    assert_eq!(empty, CellValue::Null);
}

#[test]
fn cell_update_rejects_field_from_another_table() {
    let (mut c, base) = setup();
    let a = table_service::create_table(&mut c, &base, None, None).unwrap();
    let b = table_service::create_table(&mut c, &base, None, None).unwrap();
    let rec = record_service::list_records(&c, &a.id, 0, 1, None).unwrap().remove(0);
    let err = record_service::update_cell(&c, &a.id, &rec.id, &b.fields[0].id, CellValue::Null);
    assert!(err.is_err());
}

#[test]
fn folders_names_and_moves() {
    let (mut c, base) = setup();
    let f1 = node_service::create_folder(&mut c, &base, None).unwrap();
    let f2 = node_service::create_folder(&mut c, &base, None).unwrap();
    assert_eq!((f1.name.as_str(), f2.name.as_str()), ("New folder", "New folder 2"));
    assert!(node_service::create_folder(&mut c, &base, Some("New folder".into())).is_err());
    assert!(node_service::rename_folder(&c, &f2.resource_id, "New folder").is_err());
    node_service::rename_folder(&c, &f2.resource_id, "Projects").unwrap();

    let t = table_service::create_table(&mut c, &base, Some(&f1.id), None).unwrap();
    let t2 = table_service::create_table(&mut c, &base, None, None).unwrap();
    let tree = node_service::tree(&c, &base).unwrap();
    assert_eq!(tree.len(), 3, "two folders + one root table");
    assert_eq!(tree[0].children[0].resource_id, t.id);

    // Move the root table into folder 1, before the table already there.
    let t2_node = tree.iter().find(|n| n.resource_id == t2.id).unwrap().id.clone();
    let t_node = tree[0].children[0].id.clone();
    node_service::move_node(&c, &t2_node, Some(&f1.id), Some(&t_node)).unwrap();
    let tree = node_service::tree(&c, &base).unwrap();
    let kids: Vec<_> = tree[0].children.iter().map(|n| n.resource_id.as_str()).collect();
    assert_eq!(kids, [t2.id.as_str(), t.id.as_str()]);

    // A table can't be a parent; folders stay at the root for now.
    assert!(node_service::move_node(&c, &f2.id, Some(&t_node), None).is_err());
    assert!(node_service::move_node(&c, &f2.id, Some(&f1.id), None).is_err());
    // Reordering folders at the root works.
    node_service::move_node(&c, &f2.id, None, Some(&f1.id)).unwrap();
    let tree = node_service::tree(&c, &base).unwrap();
    assert_eq!(tree[0].name, "Projects");
}

#[test]
fn names_are_validated() {
    let (mut c, base) = setup();
    assert!(table_service::create_table(&mut c, &base, None, Some("   ".into())).is_err());
    assert!(table_service::create_table(&mut c, &base, None, Some("x".repeat(256))).is_err());
    assert!(table_service::create_table(&mut c, "bseMissing", None, None).is_err());
}

#[test]
fn reopening_keeps_data() {
    let path = std::env::temp_dir().join(format!("dioxus_app_test_{}.db", std::process::id()));
    let p = path.to_str().unwrap();
    let base = {
        let mut c = db::open(p).unwrap();
        let space = space_service::create_space(&c, None).unwrap();
        let base = base_service::create_base(&c, &space.id, None).unwrap().id;
        table_service::create_table(&mut c, &base, None, None).unwrap();
        base
    };
    let c = db::open(p).unwrap();
    assert_eq!(space_service::list_spaces(&c).unwrap().len(), 1, "no extra space on reopen");
    assert_eq!(node_service::tree(&c, &base).unwrap().len(), 1);
    drop(c);
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{p}{ext}"));
    }
}

mod views {
    use rusqlite::Connection;

    use super::setup;
    use crate::models::{
        CellValue, Conjunction, FieldType, FilterCondition, FilterGroup, FilterItem, FilterOperator, SortItem, SortOrder,
    };
    use crate::server::services::{field_service, record_service, table_service, view_service};

    /// Table with Name + Tag columns and rows (name, tag): (Banana, x) (apple, y) (Cherry, —) (—, x).
    fn fixture() -> (Connection, String, String, String, String) {
        let (mut c, base) = setup();
        let t = table_service::create_table(&mut c, &base, None, None).unwrap();
        let name = t.fields[0].id.clone();
        let tag = field_service::create_field(&mut c, &t.id, Some("Tag".into()), FieldType::SingleLineText).unwrap().id;
        record_service::create_record(&c, &t.id).unwrap(); // 4th row
        let recs = record_service::list_records(&c, &t.id, 0, 10, None).unwrap();
        let data = [(Some("Banana"), Some("x")), (Some("apple"), Some("y")), (Some("Cherry"), None), (None, Some("x"))];
        for (r, (n, g)) in recs.iter().zip(data) {
            for (f, v) in [(&name, n), (&tag, g)] {
                let v = v.map_or(CellValue::Null, |s| CellValue::Text(s.into()));
                record_service::update_cell(&c, &t.id, &r.id, f, v).unwrap();
            }
        }
        let view = view_service::default_view(&c, &t.id).unwrap().id;
        (c, t.id, view, name, tag)
    }

    fn names(c: &Connection, table: &str, name: &str) -> Vec<String> {
        record_service::list_records(c, table, 0, 10, None)
            .unwrap()
            .iter()
            .map(|r| r.cells[name].as_text().to_string())
            .collect()
    }

    fn cond(field: &str, op: FilterOperator, v: Option<&str>) -> FilterItem {
        FilterItem::Condition(FilterCondition { field_id: field.into(), operator: op, value: v.map(Into::into) })
    }

    fn filter(c: &Connection, view: &str, conj: Conjunction, items: Vec<FilterItem>) {
        view_service::set_filter(c, view, Some(FilterGroup { conjunction: conj, items })).unwrap();
    }

    #[test]
    fn text_operators() {
        let (c, t, v, name, _) = fixture();
        use FilterOperator::*;
        for (op, val, want) in [
            (Is, Some("BANANA"), vec!["Banana"]),
            (IsNot, Some("banana"), vec!["apple", "Cherry", ""]),
            (Contains, Some("an"), vec!["Banana"]),
            (DoesNotContain, Some("e"), vec!["Banana", ""]),
            (IsEmpty, None, vec![""]),
            (IsNotEmpty, None, vec!["Banana", "apple", "Cherry"]),
            (Contains, None, vec!["Banana", "apple", "Cherry", ""]), // no value yet: ignored
        ] {
            filter(&c, &v, Conjunction::And, vec![cond(&name, op, val)]);
            assert_eq!(names(&c, &t, &name), want, "{op:?} {val:?}");
        }
    }

    #[test]
    fn conjunctions_and_groups() {
        let (c, t, v, name, tag) = fixture();
        use FilterOperator::*;
        filter(&c, &v, Conjunction::And, vec![cond(&tag, Is, Some("x")), cond(&name, IsNotEmpty, None)]);
        assert_eq!(names(&c, &t, &name), ["Banana"]);
        filter(&c, &v, Conjunction::Or, vec![cond(&name, Is, Some("apple")), cond(&name, Is, Some("cherry"))]);
        assert_eq!(names(&c, &t, &name), ["apple", "Cherry"]);
        // tag is x AND (name contains "b" OR name is empty)
        let group = FilterItem::Group(FilterGroup {
            conjunction: Conjunction::Or,
            items: vec![cond(&name, Contains, Some("b")), cond(&name, IsEmpty, None)],
        });
        filter(&c, &v, Conjunction::And, vec![cond(&tag, Is, Some("x")), group]);
        assert_eq!(names(&c, &t, &name), ["Banana", ""]);
        // Too deep: a group inside a group inside the top group.
        let deep = FilterItem::Group(FilterGroup {
            conjunction: Conjunction::And,
            items: vec![FilterItem::Group(FilterGroup { conjunction: Conjunction::And, items: vec![cond(&name, IsEmpty, None)] })],
        });
        assert!(view_service::set_filter(&c, &v, Some(FilterGroup { conjunction: Conjunction::And, items: vec![deep] })).is_err());
        // Clearing.
        view_service::set_filter(&c, &v, None).unwrap();
        assert_eq!(names(&c, &t, &name).len(), 4);
    }

    #[test]
    fn sorting() {
        let (c, t, v, name, tag) = fixture();
        view_service::set_sort(&c, &v, vec![SortItem { field_id: name.clone(), order: SortOrder::Asc }]).unwrap();
        assert_eq!(names(&c, &t, &name), ["", "apple", "Banana", "Cherry"]);
        view_service::set_sort(
            &c,
            &v,
            vec![
                SortItem { field_id: tag.clone(), order: SortOrder::Desc },
                SortItem { field_id: name.clone(), order: SortOrder::Desc },
            ],
        )
        .unwrap();
        assert_eq!(names(&c, &t, &name), ["apple", "Banana", "", "Cherry"]);
        let dup = vec![SortItem { field_id: name.clone(), order: SortOrder::Asc }; 2];
        assert!(view_service::set_sort(&c, &v, dup).is_err());
    }

    #[test]
    fn search_spans_visible_columns_and_combines_with_filter() {
        let (c, t, v, name, tag) = fixture();
        let search = |q: &str| -> Vec<String> {
            record_service::list_records(&c, &t, 0, 10, Some(q))
                .unwrap()
                .iter()
                .map(|r| r.cells[&name].as_text().to_string())
                .collect()
        };
        assert_eq!(search("AN"), ["Banana"]);
        assert_eq!(search("x"), ["Banana", ""], "matches the Tag column too");
        assert_eq!(search("  "), ["Banana", "apple", "Cherry", ""], "blank search = no search");
        view_service::set_hidden(&c, &v, &[tag.clone()], true).unwrap();
        assert!(search("x").is_empty(), "hidden columns aren't searched");
        view_service::set_hidden(&c, &v, &[tag.clone()], false).unwrap();
        filter(&c, &v, Conjunction::And, vec![cond(&name, FilterOperator::IsNotEmpty, None)]);
        assert_eq!(search("x"), ["Banana"]);
    }

    #[test]
    fn hiding_fields_and_persistence() {
        let (c, t, v, name, tag) = fixture();
        assert!(view_service::set_hidden(&c, &v, &[name.clone()], true).is_err(), "primary can't be hidden");
        let view = view_service::set_hidden(&c, &v, &[tag.clone()], true).unwrap();
        assert!(view.is_hidden(&tag));
        let reread = view_service::default_view(&c, &t).unwrap();
        assert!(reread.is_hidden(&tag));
        assert!(!view_service::set_hidden(&c, &v, &[tag.clone()], false).unwrap().is_hidden(&tag));
        // A field from another table is rejected.
        assert!(view_service::set_sort(&c, &v, vec![SortItem { field_id: "fldNope".into(), order: SortOrder::Asc }]).is_err());
    }
}

#[test]
fn filter_count_ignores_conditions_without_a_value() {
    use crate::models::{Conjunction, FilterCondition, FilterGroup, FilterItem, FilterOperator};
    let cond = |op, v: Option<&str>| {
        FilterItem::Condition(FilterCondition { field_id: "f".into(), operator: op, value: v.map(Into::into) })
    };
    let g = FilterGroup {
        conjunction: Conjunction::Or,
        items: vec![
            cond(FilterOperator::Is, None),
            cond(FilterOperator::Is, Some("")),
            cond(FilterOperator::Contains, Some("x")),
            cond(FilterOperator::IsEmpty, None),
            FilterItem::Group(FilterGroup { conjunction: Conjunction::And, items: vec![cond(FilterOperator::Is, None)] }),
        ],
    };
    assert_eq!(g.condition_count(), 5);
    assert_eq!(g.applied_condition_count(), 2);
}

mod spaces_and_bases {
    use super::*;

    #[test]
    fn new_database_has_no_space() {
        let c = db::open(":memory:").unwrap();
        assert!(space_service::list_spaces(&c).unwrap().is_empty());
        assert_eq!(space_service::last_space(&c).unwrap(), None);
    }

    #[test]
    fn spaces_get_unique_names_and_are_listed_oldest_first() {
        let c = db::open(":memory:").unwrap();
        let a = space_service::create_space(&c, Some(" Clínica ".into())).unwrap();
        let b = space_service::create_space(&c, Some("Clínica".into())).unwrap();
        let d = space_service::create_space(&c, None).unwrap();
        assert_eq!((a.name.as_str(), b.name.as_str(), d.name.as_str()), ("Clínica", "Clínica 2", "Space"));
        let names: Vec<_> = space_service::list_spaces(&c).unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["Clínica", "Clínica 2", "Space"]);
        assert!(space_service::create_space(&c, Some("  ".into())).is_err());
    }

    #[test]
    fn last_space_is_the_last_visited_else_the_first() {
        let mut c = db::open(":memory:").unwrap();
        let a = space_service::create_space(&c, Some("A".into())).unwrap();
        let b = space_service::create_space(&c, Some("B".into())).unwrap();
        assert_eq!(space_service::last_space(&c).unwrap().unwrap().id, a.id, "never visited: first");
        space_service::visit_space(&c, &b.id).unwrap();
        assert_eq!(space_service::last_space(&c).unwrap().unwrap().id, b.id);
        // Opening a base in A makes A the last space.
        let base = base_service::create_base(&c, &a.id, None).unwrap();
        base_service::open_base(&mut c, &base.id).unwrap();
        assert_eq!(space_service::last_space(&c).unwrap().unwrap().id, a.id);
        assert!(space_service::visit_space(&c, "spcMissing").is_err());
    }

    #[test]
    fn bases_belong_to_their_space() {
        let mut c = db::open(":memory:").unwrap();
        let a = space_service::create_space(&c, Some("A".into())).unwrap();
        let b = space_service::create_space(&c, Some("B".into())).unwrap();
        let b1 = base_service::create_base(&c, &a.id, None).unwrap();
        let b2 = base_service::create_base(&c, &a.id, None).unwrap();
        let other = base_service::create_base(&c, &b.id, None).unwrap();
        assert_eq!((b1.name.as_str(), b2.name.as_str(), other.name.as_str()), ("Untitled base", "Untitled base 2", "Untitled base"));

        let listed = base_service::list_bases(&c, &a.id).unwrap();
        assert_eq!(listed.iter().map(|i| i.base.id.clone()).collect::<Vec<_>>(), [b1.id.clone(), b2.id.clone()]);
        assert!(listed.iter().all(|i| i.opened_ago_secs.is_none() && i.created_ago_secs >= 0));

        base_service::open_base(&mut c, &b2.id).unwrap();
        let listed = base_service::list_bases(&c, &a.id).unwrap();
        assert_eq!(listed[1].opened_ago_secs, Some(0));

        // Tables stay in their base.
        table_service::create_table(&mut c, &b1.id, None, None).unwrap();
        assert_eq!(node_service::tree(&c, &b1.id).unwrap().len(), 1);
        assert!(node_service::tree(&c, &other.id).unwrap().is_empty());

        assert_eq!(base_service::rename_base(&c, &b1.id, "Pacientes").unwrap().name, "Pacientes");
        assert!(base_service::create_base(&c, "spcMissing", None).is_err());
        assert!(base_service::open_base(&mut c, "bseMissing").is_err());
    }
}
