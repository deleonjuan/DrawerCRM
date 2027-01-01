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
    let f = field_service::create_field(&mut c, &t.id, None, FieldType::SingleLineText, None).unwrap();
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
        let tag = field_service::create_field(&mut c, &t.id, Some("Tag".into()), FieldType::SingleLineText, None).unwrap().id;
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

mod field_types {
    use super::setup;
    use crate::models::{
        CellValue as V, Choice, Conjunction, FieldDto, FieldOptions, FieldType, FilterCondition, FilterGroup, FilterItem,
        FilterOperator, SortItem, SortOrder,
    };
    use crate::server::services::{field_service, record_service, table_service, view_service};
    use rusqlite::Connection;

    fn table_with(
        ft: FieldType,
        options: Option<FieldOptions>,
    ) -> (Connection, String, String, FieldDto, Vec<String>) {
        let (mut c, base) = setup();
        let t = table_service::create_table(&mut c, &base, None, None).unwrap();
        let f = field_service::create_field(&mut c, &t.id, None, ft, options).unwrap();
        let view = view_service::default_view(&c, &t.id).unwrap().id;
        let recs = record_service::list_records(&c, &t.id, 0, 10, None).unwrap().into_iter().map(|r| r.id).collect();
        (c, t.id, view, f, recs)
    }

    fn set(c: &Connection, t: &str, recs: &[String], f: &FieldDto, vals: Vec<V>) {
        for (r, v) in recs.iter().zip(vals) {
            record_service::update_cell(c, t, r, &f.id, v).unwrap();
        }
    }

    fn col(c: &Connection, t: &str, f: &FieldDto) -> Vec<V> {
        record_service::list_records(c, t, 0, 10, None).unwrap().iter().map(|r| r.cells[&f.id].clone()).collect()
    }

    fn filter(c: &Connection, view: &str, f: &FieldDto, op: FilterOperator, v: Option<&str>) {
        let cond = FilterCondition { field_id: f.id.clone(), operator: op, value: v.map(Into::into) };
        let g = FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] };
        view_service::set_filter(c, view, Some(g)).unwrap();
    }

    fn sort(c: &Connection, view: &str, f: &FieldDto, order: SortOrder) {
        view_service::set_sort(c, view, vec![SortItem { field_id: f.id.clone(), order }]).unwrap();
    }

    #[test]
    fn number_round_trip_filter_sort() {
        let (c, t, v, f, r) = table_with(FieldType::Number, None);
        set(&c, &t, &r, &f, vec![V::Number(10.0), V::Number(2.5), V::Null]);
        assert_eq!(col(&c, &t, &f), [V::Number(10.0), V::Number(2.5), V::Null]);
        assert!(record_service::update_cell(&c, &t, &r[0], &f.id, V::Text("1".into())).is_err());
        assert!(record_service::update_cell(&c, &t, &r[0], &f.id, V::Number(f64::NAN)).is_err());
        filter(&c, &v, &f, FilterOperator::Gt, Some("3"));
        assert_eq!(col(&c, &t, &f), [V::Number(10.0)]);
        filter(&c, &v, &f, FilterOperator::Lte, Some("2.5"));
        assert_eq!(col(&c, &t, &f), [V::Number(2.5)]);
        filter(&c, &v, &f, FilterOperator::Gt, Some("abc")); // unreadable value: ignored
        assert_eq!(col(&c, &t, &f).len(), 3);
        view_service::set_filter(&c, &v, None).unwrap();
        sort(&c, &v, &f, SortOrder::Desc);
        assert_eq!(col(&c, &t, &f), [V::Number(10.0), V::Number(2.5), V::Null]);
        assert_eq!(f.format_number(1.5), "2"); // precision 0
        assert!(FieldOptions::default_for(FieldType::Number).is_some());
    }

    #[test]
    fn options_validated() {
        let (mut c, base) = setup();
        let t = table_service::create_table(&mut c, &base, None, None).unwrap();
        let mut mk = |ft, o| field_service::create_field(&mut c, &t.id, None, ft, o);
        assert!(mk(FieldType::Number, Some(FieldOptions::Number { precision: 9, percent: false })).is_err());
        assert!(mk(FieldType::Rating, Some(FieldOptions::Rating { max: 11 })).is_err());
        assert!(mk(FieldType::SingleLineText, Some(FieldOptions::Rating { max: 5 })).is_err());
        let ch = |id: &str, name: &str| Choice { id: id.into(), name: name.into(), color: "blue".into() };
        assert!(mk(FieldType::SingleSelect, Some(FieldOptions::Select { choices: vec![ch("", " ")] })).is_err());
        assert!(mk(FieldType::SingleSelect, Some(FieldOptions::Select { choices: vec![ch("a", "A"), ch("a", "B")] })).is_err());
        assert!(mk(FieldType::SingleSelect, Some(FieldOptions::Select { choices: vec![ch("a'", "A")] })).is_err());
        let ok = mk(FieldType::SingleSelect, Some(FieldOptions::Select { choices: vec![ch("", "A")] })).unwrap();
        assert!(!ok.choices()[0].id.is_empty());
        assert_eq!(mk(FieldType::Currency, None).unwrap().options, FieldOptions::default_for(FieldType::Currency));
    }

    #[test]
    fn rating_checkbox_date() {
        let (c, t, v, f, r) = table_with(FieldType::Rating, Some(FieldOptions::Rating { max: 5 }));
        set(&c, &t, &r, &f, vec![V::Number(9.0), V::Number(2.0), V::Number(0.0)]);
        assert_eq!(col(&c, &t, &f), [V::Number(5.0), V::Number(2.0), V::Null]); // clamped; 0 clears
        filter(&c, &v, &f, FilterOperator::Gte, Some("3"));
        assert_eq!(col(&c, &t, &f), [V::Number(5.0)]);

        let (c, t, v, f, r) = table_with(FieldType::Checkbox, None);
        set(&c, &t, &r, &f, vec![V::Bool(true), V::Bool(false), V::Bool(true)]);
        assert_eq!(col(&c, &t, &f), [V::Bool(true), V::Null, V::Bool(true)]);
        filter(&c, &v, &f, FilterOperator::IsChecked, None);
        assert_eq!(col(&c, &t, &f).len(), 2);
        filter(&c, &v, &f, FilterOperator::IsNotChecked, None);
        assert_eq!(col(&c, &t, &f).len(), 1);

        let (c, t, v, f, r) = table_with(FieldType::Date, None);
        set(&c, &t, &r, &f, vec![V::Date("2024-03-01".into()), V::Date("2024-01-15T10:00".into()), V::Null]);
        assert!(record_service::update_cell(&c, &t, &r[2], &f.id, V::Date("2024-02-30".into())).is_err());
        filter(&c, &v, &f, FilterOperator::IsBefore, Some("2024-02-01"));
        assert_eq!(col(&c, &t, &f), [V::Date("2024-01-15T10:00".into())]);
        filter(&c, &v, &f, FilterOperator::IsOnOrAfter, Some("2024-03-01"));
        assert_eq!(col(&c, &t, &f), [V::Date("2024-03-01".into())]);
        view_service::set_filter(&c, &v, None).unwrap();
        sort(&c, &v, &f, SortOrder::Asc);
        assert_eq!(col(&c, &t, &f)[1], V::Date("2024-01-15T10:00".into()));
    }

    #[test]
    fn text_like_validation() {
        for (ft, good, bad) in [
            (FieldType::Email, "a@b.co", "nope"),
            (FieldType::Phone, "+1 555 123", "abc"),
            (FieldType::Url, "https://x.io", "ftp://x"),
        ] {
            let (c, t, _, f, r) = table_with(ft, None);
            assert_eq!(record_service::update_cell(&c, &t, &r[0], &f.id, V::Text(good.into())).unwrap(), V::Text(good.into()));
            assert!(record_service::update_cell(&c, &t, &r[0], &f.id, V::Text(bad.into())).is_err());
        }
        let (c, t, _, f, r) = table_with(FieldType::LongText, None);
        let v = record_service::update_cell(&c, &t, &r[0], &f.id, V::Text("a\nb".into())).unwrap();
        assert_eq!(v, V::Text("a\nb".into()));
    }

    #[test]
    fn add_choices_appends_without_touching_data() {
        let ch = |n: &str| Choice { id: String::new(), name: n.into(), color: "green".into() };
        let (mut c, t, _, f, r) = table_with(FieldType::MultipleSelect, Some(FieldOptions::Select { choices: vec![ch("Hot")] }));
        let hot = f.choices()[0].id.clone();
        set(&c, &t, &r, &f, vec![V::Select(vec![hot.clone()])]);

        // "hot" is already there (case is ignored), blanks are dropped, the rest get ids and colours.
        let f2 = field_service::add_choices(&c, &f.id, vec!["VIP".into(), "hot".into(), " ".into(), "Partner".into()]).unwrap();
        let names: Vec<&str> = f2.choices().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Hot", "VIP", "Partner"]);
        assert_eq!(f2.choices()[0].id, hot);
        assert!(f2.choices().iter().all(|c| !c.id.is_empty() && crate::models::CHOICE_COLORS.contains(&c.color.as_str())));
        assert_eq!(col(&c, &t, &f2)[0], V::Select(vec![hot.clone()]));

        // Not a select; a colour outside the palette.
        let text = field_service::create_field(&mut c, &t, None, FieldType::SingleLineText, None).unwrap();
        assert!(field_service::add_choices(&c, &text.id, vec!["x".into()]).is_err());
        let bad = Some(FieldOptions::Select { choices: vec![Choice { id: String::new(), name: "x".into(), color: "url(evil)".into() }] });
        assert!(field_service::create_field(&mut c, &t, None, FieldType::SingleSelect, bad).is_err());
    }

    #[test]
    fn choice_usage_counts_live_records() {
        let ch = |n: &str| Choice { id: String::new(), name: n.into(), color: "blue".into() };
        let opts = Some(FieldOptions::Select { choices: vec![ch("A"), ch("B"), ch("C")] });

        let (mut c, t, _, f, r) = table_with(FieldType::MultipleSelect, opts.clone());
        let id: Vec<String> = f.choices().iter().map(|c| c.id.clone()).collect();
        let s = |ix: &[usize]| V::Select(ix.iter().map(|&i| id[i].clone()).collect());
        set(&c, &t, &r, &f, vec![s(&[0, 1]), s(&[1]), s(&[1, 2])]);
        let mut usage = field_service::choice_usage(&c, &f.id).unwrap();
        usage.sort();
        let want = |v: &[(usize, i64)]| v.iter().map(|&(i, n)| (id[i].clone(), n)).collect::<Vec<_>>();
        assert_eq!(usage, { let mut w = want(&[(0, 1), (1, 3), (2, 1)]); w.sort(); w });
        // A record in the trash doesn't count.
        crate::server::services::trash_service::trash_records(&mut c, &t, vec![r[2].clone()]).unwrap();
        let mut usage = field_service::choice_usage(&c, &f.id).unwrap();
        usage.sort();
        assert_eq!(usage, { let mut w = want(&[(0, 1), (1, 2)]); w.sort(); w });

        let (c, t, _, f, r) = table_with(FieldType::SingleSelect, opts);
        let id: Vec<String> = f.choices().iter().map(|c| c.id.clone()).collect();
        set(&c, &t, &r, &f, vec![V::Select(vec![id[0].clone()]), V::Select(vec![id[0].clone()]), V::Null]);
        assert_eq!(field_service::choice_usage(&c, &f.id).unwrap(), [(id[0].clone(), 2)]);
    }

    #[test]
    fn selects() {
        let ch = |n: &str| Choice { id: String::new(), name: n.into(), color: "green".into() };
        let opts = Some(FieldOptions::Select { choices: vec![ch("A"), ch("B"), ch("C")] });

        let (c, t, v, f, r) = table_with(FieldType::SingleSelect, opts.clone());
        let id: Vec<String> = f.choices().iter().map(|c| c.id.clone()).collect();
        set(&c, &t, &r, &f, vec![V::Select(vec![id[2].clone()]), V::Select(vec![id[0].clone(), id[1].clone()]), V::Select(vec!["zzz".into()])]);
        assert_eq!(col(&c, &t, &f), [V::Select(vec![id[2].clone()]), V::Select(vec![id[0].clone()]), V::Null]);
        sort(&c, &v, &f, SortOrder::Asc); // by choice order, empty first
        assert_eq!(col(&c, &t, &f), [V::Null, V::Select(vec![id[0].clone()]), V::Select(vec![id[2].clone()])]);
        filter(&c, &v, &f, FilterOperator::IsAnyOf, Some(&format!("{},{}", id[0], id[1])));
        assert_eq!(col(&c, &t, &f), [V::Select(vec![id[0].clone()])]);
        filter(&c, &v, &f, FilterOperator::IsNot, Some(&id[0]));
        assert_eq!(col(&c, &t, &f).len(), 2);

        let (c, t, v, f, r) = table_with(FieldType::MultipleSelect, opts);
        let id: Vec<String> = f.choices().iter().map(|c| c.id.clone()).collect();
        let s = |ix: &[usize]| V::Select(ix.iter().map(|&i| id[i].clone()).collect());
        set(&c, &t, &r, &f, vec![s(&[0, 1, 0]), s(&[1, 2]), V::Null]);
        assert_eq!(col(&c, &t, &f), [s(&[0, 1]), s(&[1, 2]), V::Null]); // deduped
        let ids = |ix: &[usize]| ix.iter().map(|&i| id[i].as_str()).collect::<Vec<_>>().join(",");
        filter(&c, &v, &f, FilterOperator::HasAnyOf, Some(&ids(&[0, 2])));
        assert_eq!(col(&c, &t, &f), [s(&[0, 1]), s(&[1, 2])]);
        filter(&c, &v, &f, FilterOperator::HasAllOf, Some(&ids(&[1, 2])));
        assert_eq!(col(&c, &t, &f), [s(&[1, 2])]);
        filter(&c, &v, &f, FilterOperator::HasNoneOf, Some(&ids(&[0])));
        assert_eq!(col(&c, &t, &f), [s(&[1, 2]), V::Null]);
        assert!(view_service::set_filter(&c, &v, Some(FilterGroup {
            conjunction: Conjunction::And,
            items: vec![FilterItem::Condition(FilterCondition { field_id: f.id.clone(), operator: FilterOperator::Contains, value: Some("x".into()) })],
        })).is_err());
    }
}

mod links {
    use super::setup;
    use crate::models::{
        CellValue as V, Conjunction, FieldDto, FieldOptions, FieldType, FilterCondition, FilterGroup, FilterItem,
        FilterOperator, LinkRef, Relationship, SortItem, SortOrder, TableDto,
    };
    use crate::server::services::{field_service, record_service, table_service, view_service};
    use rusqlite::Connection;

    fn link(c: &mut Connection, from: &TableDto, to: &TableDto, rel: Relationship, one_way: bool) -> FieldDto {
        let o = FieldOptions::Link { foreign_table_id: to.id.clone(), relationship: rel, symmetric_field_id: None, is_one_way: one_way, title_field_id: None };
        field_service::create_field(c, &from.id, None, FieldType::Link, Some(o)).unwrap()
    }

    fn set(c: &Connection, t: &TableDto, rec: &str, f: &FieldDto, to: &[&str]) -> Result<V, crate::server::AppError> {
        let v = V::Links(to.iter().map(|id| LinkRef { id: id.to_string(), title: String::new() }).collect());
        record_service::update_cell(c, &t.id, rec, &f.id, v)
    }

    fn titles(c: &Connection, t: &TableDto, rec: &str, f: &FieldDto) -> Vec<String> {
        let rows = record_service::list_records(c, &t.id, 0, 50, None).unwrap();
        rows.iter().find(|r| r.id == rec).unwrap().cells[&f.id].as_links().iter().map(|l| l.title.clone()).collect()
    }

    /// People (Ann, Bob, Cy) and Companies (Acme, Beta); Person.company is manyOne with a mirror.
    fn fixture() -> (Connection, TableDto, TableDto, FieldDto, FieldDto, Vec<String>, Vec<String>) {
        let (mut c, base) = setup();
        let people = table_service::create_table(&mut c, &base, None, Some("People".into())).unwrap();
        let cos = table_service::create_table(&mut c, &base, None, Some("Companies".into())).unwrap();
        let ids = |c: &Connection, t: &TableDto, names: [&str; 3]| {
            let recs = record_service::list_records(c, &t.id, 0, 10, None).unwrap();
            for (r, n) in recs.iter().zip(names) {
                record_service::update_cell(c, &t.id, &r.id, &t.fields[0].id, V::Text(n.into())).unwrap();
            }
            recs.into_iter().map(|r| r.id).collect::<Vec<_>>()
        };
        let p = ids(&c, &people, ["Ann", "Bob", "Cy"]);
        let co = ids(&c, &cos, ["Acme", "Beta", "Gamma"]);
        let company = link(&mut c, &people, &cos, Relationship::ManyOne, false);
        let cos = table_service::get_table(&c, &cos.id).unwrap();
        let people_field = cos.fields.iter().find(|f| f.field_type == FieldType::Link).unwrap().clone();
        (c, people, cos, company, people_field, p, co)
    }

    #[test]
    fn both_directions_and_cardinality() {
        let (c, people, cos, company, staff, p, co) = fixture();
        assert_eq!(staff.link().unwrap().1, Relationship::OneMany);
        assert_eq!(staff.name, "People");

        let v = set(&c, &people, &p[0], &company, &[&co[0]]).unwrap();
        assert_eq!(v, V::Links(vec![LinkRef { id: co[0].clone(), title: "Acme".into() }]));
        assert_eq!(titles(&c, &cos, &co[0], &staff), ["Ann"]);

        // From the company side: replacing Acme's people drops Ann; Ann then moves to Beta.
        set(&c, &cos, &co[0], &staff, &[&p[1]]).unwrap();
        assert!(titles(&c, &people, &p[0], &company).is_empty());
        set(&c, &people, &p[0], &company, &[&co[0]]).unwrap();
        assert_eq!(titles(&c, &cos, &co[0], &staff), ["Bob", "Ann"]);
        set(&c, &cos, &co[1], &staff, &[&p[0], &p[2]]).unwrap();
        assert_eq!(titles(&c, &people, &p[0], &company), ["Beta"]); // moved off Acme
        assert_eq!(titles(&c, &cos, &co[0], &staff), ["Bob"]);
        assert_eq!(titles(&c, &cos, &co[1], &staff), ["Ann", "Cy"]);

        // manyOne takes at most one; unknown ids are rejected; clearing removes the mirror too.
        assert!(set(&c, &people, &p[1], &company, &[&co[0], &co[1]]).is_err());
        assert!(set(&c, &people, &p[1], &company, &["recNope"]).is_err());
        assert_eq!(set(&c, &people, &p[0], &company, &[]).unwrap(), V::Null);
        assert_eq!(titles(&c, &cos, &co[1], &staff), ["Cy"]);
        assert!(record_service::update_cell(&c, &people.id, &p[0], &company.id, V::Text("x".into())).is_err());
    }

    #[test]
    fn many_many_self_link_one_way_and_base_rule() {
        let (mut c, base) = setup();
        let a = table_service::create_table(&mut c, &base, None, None).unwrap();
        let recs: Vec<String> = record_service::list_records(&c, &a.id, 0, 10, None).unwrap().into_iter().map(|r| r.id).collect();
        let f = link(&mut c, &a, &a, Relationship::ManyMany, false); // self-link with a mirror
        let t = table_service::get_table(&c, &a.id).unwrap();
        assert_eq!(t.fields.len(), 3);
        set(&c, &t, &recs[0], &f, &[&recs[1], &recs[2]]).unwrap();
        let mirror_id = match f.options.as_ref().unwrap() {
            FieldOptions::Link { symmetric_field_id: Some(s), .. } => s.clone(),
            _ => panic!("no mirror"),
        };
        let mirror = t.fields.iter().find(|x| x.id == mirror_id).unwrap();
        assert_eq!(titles(&c, &t, &recs[1], mirror).len(), 1);
        assert_eq!(titles(&c, &t, &recs[0], &f).len(), 2);

        let one_way = link(&mut c, &a, &a, Relationship::ManyMany, true);
        assert_eq!(table_service::get_table(&c, &a.id).unwrap().fields.len(), 4);
        set(&c, &t, &recs[0], &one_way, &[&recs[1]]).unwrap();

        let space = crate::server::services::space_service::create_space(&c, None).unwrap();
        let b2 = crate::server::services::base_service::create_base(&c, &space.id, None).unwrap();
        let foreign = table_service::create_table(&mut c, &b2.id, None, None).unwrap();
        let o = FieldOptions::Link { foreign_table_id: foreign.id, relationship: Relationship::ManyMany, symmetric_field_id: None, is_one_way: true, title_field_id: None };
        assert!(field_service::create_field(&mut c, &a.id, None, FieldType::Link, Some(o)).is_err());
        assert!(field_service::create_field(&mut c, &a.id, None, FieldType::Link, None).is_err());
    }

    #[test]
    fn label_field_is_chosen() {
        let (mut c, base) = setup();
        let people = table_service::create_table(&mut c, &base, None, Some("People".into())).unwrap();
        let cos = table_service::create_table(&mut c, &base, None, Some("Cos".into())).unwrap();
        let code = field_service::create_field(&mut c, &cos.id, Some("Code".into()), FieldType::Number, None).unwrap();
        let (r_co, r_p) = (
            record_service::list_records(&c, &cos.id, 0, 1, None).unwrap()[0].id.clone(),
            record_service::list_records(&c, &people.id, 0, 1, None).unwrap()[0].id.clone(),
        );
        record_service::update_cell(&c, &cos.id, &r_co, &cos.fields[0].id, V::Text("Acme".into())).unwrap();
        record_service::update_cell(&c, &cos.id, &r_co, &code.id, V::Number(7.0)).unwrap();
        let opts = |t: Option<String>| FieldOptions::Link {
            foreign_table_id: cos.id.clone(), relationship: Relationship::ManyOne, symmetric_field_id: None, is_one_way: true, title_field_id: t,
        };
        let bad = field_service::create_field(&mut c, &people.id, None, FieldType::Link, Some(opts(Some(people.fields[0].id.clone()))));
        assert!(bad.is_err()); // a field of another table
        let f = field_service::create_field(&mut c, &people.id, None, FieldType::Link, Some(opts(Some(code.id.clone())))).unwrap();
        assert_eq!(set(&c, &people, &r_p, &f, &[&r_co]).unwrap().as_links()[0].title, "7");
    }

    #[test]
    fn filter_sort_and_candidates() {
        let (c, people, _cos, company, _staff, p, co) = fixture();
        set(&c, &people, &p[0], &company, &[&co[1]]).unwrap(); // Ann -> Beta
        set(&c, &people, &p[1], &company, &[&co[0]]).unwrap(); // Bob -> Acme
        let view = view_service::default_view(&c, &people.id).unwrap().id;
        let names = |c: &Connection| -> Vec<String> {
            record_service::list_records(c, &people.id, 0, 10, None).unwrap().iter().map(|r| r.cells[&people.fields[0].id].as_text().to_string()).collect()
        };
        let filter = |op, v: Option<String>| {
            let cond = FilterCondition { field_id: company.id.clone(), operator: op, value: v };
            let g = FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] };
            view_service::set_filter(&c, &view, Some(g)).unwrap();
        };
        filter(FilterOperator::HasAnyOf, Some(co[0].clone()));
        assert_eq!(names(&c), ["Bob"]);
        filter(FilterOperator::HasNoneOf, Some(co[0].clone()));
        assert_eq!(names(&c), ["Ann", "Cy"]);
        filter(FilterOperator::IsEmpty, None);
        assert_eq!(names(&c), ["Cy"]);
        filter(FilterOperator::IsNotEmpty, None);
        assert_eq!(names(&c), ["Ann", "Bob"]);
        filter(FilterOperator::Contains, Some("ACM".into()));
        assert_eq!(names(&c), ["Bob"]);
        view_service::set_filter(&c, &view, None).unwrap();
        view_service::set_sort(&c, &view, vec![SortItem { field_id: company.id.clone(), order: SortOrder::Asc }]).unwrap();
        assert_eq!(names(&c), ["Cy", "Bob", "Ann"]); // empty, Acme, Beta

        use crate::server::services::link_service::candidates;
        assert_eq!(candidates(&c, &company.id, "", 0, 10).unwrap().len(), 3);
        assert_eq!(candidates(&c, &company.id, "gam", 0, 10).unwrap()[0].title, "Gamma");
    }

    #[test]
    fn duplicates_found_and_merged() {
        use crate::models::EntryKind;
        use crate::server::services::{duplicate_service, entry_service, trash_service};
        let (mut c, people, cos, company, staff, p, co) = fixture();
        let email = field_service::create_field(&mut c, &people.id, Some("Email".into()), FieldType::Email, None).unwrap();
        let note = field_service::create_field(&mut c, &people.id, Some("Notes".into()), FieldType::SingleLineText, None).unwrap();
        let owner = link(&mut c, &cos, &people, Relationship::ManyOne, true);
        record_service::update_cell(&c, &people.id, &p[0], &email.id, V::Text("ann@x.com".into())).unwrap();
        record_service::update_cell(&c, &people.id, &p[2], &email.id, V::Text("ANN@x.com".into())).unwrap();
        record_service::update_cell(&c, &people.id, &p[2], &note.id, V::Text("vip".into())).unwrap();
        set(&c, &people, &p[2], &company, &[&co[1]]).unwrap();
        set(&c, &cos, &co[2], &owner, &[&p[2]]).unwrap();
        entry_service::add_entry(&c, &people.id, &p[2], EntryKind::Note, None, "called".into(), None).unwrap();

        let groups = duplicate_service::find_groups(&c, &people.id, &[email.id.clone()], false).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].key, "ann@x.com");
        assert_eq!(groups[0].records.iter().map(|r| r.id.clone()).collect::<Vec<_>>(), [p[0].clone(), p[2].clone()]);

        let t = duplicate_service::merge(&mut c, &people.id, &p[0], vec![p[2].clone()], vec![]).unwrap();
        let rows = record_service::list_records(&c, &people.id, 0, 10, None).unwrap();
        assert_eq!(rows.len(), 2);
        let ann = rows.iter().find(|r| r.id == p[0]).unwrap();
        assert_eq!(ann.cells[&note.id], V::Text("vip".into())); // empty filled from the other
        assert_eq!(ann.cells[&email.id], V::Text("ann@x.com".into())); // kept its own
        assert_eq!(titles(&c, &people, &p[0], &company), ["Beta"]); // link moved
        assert_eq!(titles(&c, &cos, &co[1], &staff), ["Ann"]); // and its mirror
        assert_eq!(titles(&c, &cos, &co[2], &owner), ["Ann"]); // a one-way link pointing at Cy
        assert_eq!(entry_service::list_entries(&c, &people.id, &p[0], &[EntryKind::Note]).unwrap().len(), 1);

        // A chosen value wins; the merged-away record comes back from the trash.
        trash_service::restore_batch(&mut c, &t.batch_id).unwrap();
        assert_eq!(record_service::list_records(&c, &people.id, 0, 10, None).unwrap().len(), 3);
        duplicate_service::merge(&mut c, &people.id, &p[0], vec![p[2].clone()], vec![(email.id.clone(), p[2].clone())]).unwrap();
        let rows = record_service::list_records(&c, &people.id, 0, 10, None).unwrap();
        assert_eq!(rows.iter().find(|r| r.id == p[0]).unwrap().cells[&email.id], V::Text("ANN@x.com".into()));
    }
}

mod computed {
    use super::setup;
    use crate::models::{
        CellValue as V, Choice, Conjunction, FieldDto, FieldOptions as O, FieldType as T, FilterCondition, FilterGroup,
        FilterItem, FilterOperator, LinkRef, Relationship, RollupExpr as X, SortItem, SortOrder, TableDto,
    };
    use crate::server::services::{field_service, record_service, table_service, view_service};
    use rusqlite::Connection;

    struct Fx {
        c: Connection,
        deals: TableDto,
        cos: TableDto,
        deal_ids: Vec<String>,
        co_ids: Vec<String>,
        value: FieldDto,
        won: FieldDto,
        industry: FieldDto,
        company: FieldDto,
        deals_link: FieldDto,
    }

    /// Companies Acme (tech) and Beta (food); deals 10/20 -> Acme (first won), 5 -> Beta, one deal with no company.
    fn fx() -> Fx {
        let (mut c, base) = setup();
        let deals = table_service::create_table(&mut c, &base, None, Some("Deals".into())).unwrap();
        let cos = table_service::create_table(&mut c, &base, None, Some("Companies".into())).unwrap();
        record_service::create_record(&c, &deals.id).unwrap(); // 4 deals
        let mk = |c: &mut Connection, t: &TableDto, n: &str, ft, o| field_service::create_field(c, &t.id, Some(n.into()), ft, o).unwrap();
        let value = mk(&mut c, &deals, "Value", T::Number, None);
        let won = mk(&mut c, &deals, "Won", T::Checkbox, None);
        let industry = mk(&mut c, &cos, "Industry", T::SingleLineText, None);
        let lo = O::Link { foreign_table_id: cos.id.clone(), relationship: Relationship::ManyOne, symmetric_field_id: None, is_one_way: false, title_field_id: None };
        let company = mk(&mut c, &deals, "Company", T::Link, Some(lo));
        let cos_t = table_service::get_table(&c, &cos.id).unwrap();
        let deals_link = cos_t.fields.iter().find(|f| f.field_type == T::Link).unwrap().clone();
        let ids = |c: &Connection, t: &TableDto| record_service::list_records(c, &t.id, 0, 10, None).unwrap().into_iter().map(|r| r.id).collect::<Vec<_>>();
        let (d, co) = (ids(&c, &deals), ids(&c, &cos));
        let set = |t: &TableDto, r: &str, f: &FieldDto, v: V| {
            record_service::update_cell(&c, &t.id, r, &f.id, v).unwrap();
        };
        for (r, n, w) in [(&d[0], 10.0, true), (&d[1], 20.0, false), (&d[2], 5.0, true)] {
            set(&deals, r, &value, V::Number(n));
            set(&deals, r, &won, V::Bool(w));
        }
        set(&cos, &co[0], &industry, V::Text("tech".into()));
        set(&cos, &co[1], &industry, V::Text("food".into()));
        set(&cos, &co[0], &cos_t.fields[0], V::Text("Acme".into()));
        set(&cos, &co[1], &cos_t.fields[0], V::Text("Beta".into()));
        let l = |id: &str| V::Links(vec![LinkRef { id: id.into(), title: String::new() }]);
        set(&deals, &d[0], &company, l(&co[0]));
        set(&deals, &d[1], &company, l(&co[0]));
        set(&deals, &d[2], &company, l(&co[1]));
        Fx { c, deals, cos: cos_t, deal_ids: d, co_ids: co, value, won, industry, company, deals_link }
    }

    fn rollup(f: &mut Fx, target: &FieldDto, expression: X) -> FieldDto {
        let o = O::Rollup { link_field_id: f.deals_link.id.clone(), lookup_field_id: target.id.clone(), expression, precision: 2 };
        field_service::create_field(&mut f.c, &f.cos.id, None, T::Rollup, Some(o)).unwrap()
    }

    fn col(f: &Fx, t: &TableDto, field: &FieldDto) -> Vec<V> {
        record_service::list_records(&f.c, &t.id, 0, 10, None).unwrap().iter().map(|r| r.cells[&field.id].clone()).collect()
    }

    #[test]
    fn lookup_and_rollups() {
        let mut f = fx();
        let lo = O::Lookup { link_field_id: f.company.id.clone(), lookup_field_id: f.industry.id.clone() };
        let ind = field_service::create_field(&mut f.c, &f.deals.id, None, T::Lookup, Some(lo)).unwrap();
        assert_eq!(col(&f, &f.deals, &ind), [V::Array(vec![V::Text("tech".into())]), V::Array(vec![V::Text("tech".into())]), V::Array(vec![V::Text("food".into())]), V::Null]);

        let n = |x| V::Number(x);
        for (target, expr, want) in [
            (f.value.clone(), X::Sum, [n(30.0), n(5.0), V::Null]),
            (f.value.clone(), X::Average, [n(15.0), n(5.0), V::Null]),
            (f.value.clone(), X::Min, [n(10.0), n(5.0), V::Null]),
            (f.value.clone(), X::Max, [n(20.0), n(5.0), V::Null]),
            (f.value.clone(), X::CountAll, [n(2.0), n(1.0), n(0.0)]),
            (f.value.clone(), X::CountA, [n(2.0), n(1.0), n(0.0)]),
            (f.value.clone(), X::CountDistinct, [n(2.0), n(1.0), n(0.0)]),
            (f.won.clone(), X::And, [V::Bool(false), V::Bool(true), V::Null]),
            (f.won.clone(), X::Or, [V::Bool(true), V::Bool(true), V::Null]),
            (f.value.clone(), X::ArrayJoin, [V::Text("10.0, 20.0".into()), V::Text("5.0".into()), V::Null]),
        ] {
            let r = rollup(&mut f, &target, expr);
            assert_eq!(col(&f, &f.cos, &r), want, "{expr:?}");
        }
        // Read-only, and an expression the target can't take is refused.
        let r = { let v = f.value.clone(); rollup(&mut f, &v, X::Sum) };
        assert!(record_service::update_cell(&f.c, &f.cos.id, &f.co_ids[0], &r.id, V::Number(1.0)).is_err());
        let o = O::Rollup { link_field_id: f.deals_link.id.clone(), lookup_field_id: f.won.id.clone(), expression: X::Sum, precision: 2 };
        assert!(field_service::create_field(&mut f.c, &f.cos.id, None, T::Rollup, Some(o)).is_err());
        let o = O::Lookup { link_field_id: f.company.id.clone(), lookup_field_id: f.value.id.clone() }; // value isn't in the linked table
        assert!(field_service::create_field(&mut f.c, &f.deals.id, None, T::Lookup, Some(o)).is_err());
    }

    #[test]
    fn filter_sort_and_select_lookup() {
        let mut f = fx();
        let sum = { let v = f.value.clone(); rollup(&mut f, &v, X::Sum) };
        let view = view_service::default_view(&f.c, &f.cos.id).unwrap().id;
        let names = |f: &Fx| -> Vec<String> {
            record_service::list_records(&f.c, &f.cos.id, 0, 10, None).unwrap().iter().map(|r| r.cells[&f.cos.fields[0].id].as_text().to_string()).collect()
        };
        let cond = FilterCondition { field_id: sum.id.clone(), operator: FilterOperator::Gt, value: Some("10".into()) };
        view_service::set_filter(&f.c, &view, Some(FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
        assert_eq!(names(&f), ["Acme"]);
        view_service::set_filter(&f.c, &view, None).unwrap();
        view_service::set_sort(&f.c, &view, vec![SortItem { field_id: sum.id.clone(), order: SortOrder::Desc }]).unwrap();
        assert_eq!(names(&f), ["Acme", "Beta", ""]);

        // A single-select target comes back as the choice's name.
        let ch = Choice { id: String::new(), name: "Hot".into(), color: "red".into() };
        let stage = field_service::create_field(&mut f.c, &f.cos.id, None, T::SingleSelect, Some(O::Select { choices: vec![ch] })).unwrap();
        let id = stage.choices()[0].id.clone();
        record_service::update_cell(&f.c, &f.cos.id, &f.co_ids[0], &stage.id, V::Select(vec![id])).unwrap();
        let lo = O::Lookup { link_field_id: f.company.id.clone(), lookup_field_id: stage.id.clone() };
        let l = field_service::create_field(&mut f.c, &f.deals.id, None, T::Lookup, Some(lo)).unwrap();
        assert_eq!(col(&f, &f.deals, &l)[0], V::Array(vec![V::Text("Hot".into())]));
        let _ = (&f.industry, &f.deal_ids);
    }

    #[test]
    fn broken_references_are_flagged() {
        let mut f = fx();
        let sum = { let v = f.value.clone(); rollup(&mut f, &v, X::Sum) };
        let t = table_service::get_table(&f.c, &f.cos.id).unwrap();
        assert!(!t.fields.iter().find(|x| x.id == sum.id).unwrap().has_error);
        f.c.execute("DELETE FROM field WHERE id = ?1", [&f.value.id]).unwrap();
        let t = table_service::get_table(&f.c, &f.cos.id).unwrap();
        assert!(t.fields.iter().find(|x| x.id == sum.id).unwrap().has_error);
        // The table still lists; the broken field reads as empty.
        assert_eq!(col(&f, &f.cos, &sum), [V::Null, V::Null, V::Null]);
    }
}

mod auto_fields {
    use super::setup;
    use crate::models::{
        CellValue as V, Conjunction, FieldType as T, FilterCondition, FilterGroup, FilterItem, FilterOperator, SortItem, SortOrder,
    };
    use crate::server::services::{field_service, record_service, table_service, view_service};

    #[test]
    fn auto_number_created_and_modified() {
        let (mut c, base) = setup();
        let t = table_service::create_table(&mut c, &base, None, None).unwrap();
        let mk = |c: &mut rusqlite::Connection, ft| field_service::create_field(c, &t.id, None, ft, None).unwrap();
        let (num, created, modified) = (mk(&mut c, T::AutoNumber), mk(&mut c, T::CreatedTime), mk(&mut c, T::LastModifiedTime));
        assert_eq!((num.name.as_str(), created.name.as_str()), ("Auto number", "Created time"));

        // Existing rows have values at once; a new record comes back with its own.
        let rows = record_service::list_records(&c, &t.id, 0, 10, None).unwrap();
        assert_eq!(rows.iter().map(|r| r.cells[&num.id].clone()).collect::<Vec<_>>(), [V::Number(1.0), V::Number(2.0), V::Number(3.0)]);
        let new = record_service::create_record(&c, &t.id).unwrap();
        assert_eq!(new.cells[&num.id], V::Number(4.0));
        assert!(matches!(new.cells[&created.id], V::Date(_)));
        assert_eq!(new.cells[&created.id], new.cells[&modified.id]); // never edited: modified = created

        // Editing a cell moves only last-modified; the auto fields can't be written.
        let rec = &rows[0].id;
        c.execute(&format!("UPDATE \"t_{}\" SET __created_time = '2020-01-01T00:00:00.000Z'", t.id), []).unwrap();
        record_service::update_cell(&c, &t.id, rec, &t.fields[0].id, V::Text("x".into())).unwrap();
        let rows = record_service::list_records(&c, &t.id, 0, 10, None).unwrap();
        assert_eq!(rows[0].cells[&created.id], V::Date("2020-01-01T00:00:00.000Z".into()));
        assert_ne!(rows[0].cells[&modified.id], rows[0].cells[&created.id]);
        assert_eq!(rows[1].cells[&modified.id], rows[1].cells[&created.id]);
        for f in [&num, &created, &modified] {
            assert!(record_service::update_cell(&c, &t.id, rec, &f.id, V::Number(1.0)).is_err());
        }

        // Filter by created date, sort by auto number descending.
        let view = view_service::default_view(&c, &t.id).unwrap().id;
        let cond = FilterCondition { field_id: created.id.clone(), operator: FilterOperator::IsBefore, value: Some("2021-01-01".into()) };
        view_service::set_filter(&c, &view, Some(FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
        assert_eq!(record_service::list_records(&c, &t.id, 0, 10, None).unwrap().len(), 4);
        view_service::set_filter(&c, &view, None).unwrap();
        view_service::set_sort(&c, &view, vec![SortItem { field_id: num.id.clone(), order: SortOrder::Desc }]).unwrap();
        let rows = record_service::list_records(&c, &t.id, 0, 10, None).unwrap();
        assert_eq!(rows[0].cells[&num.id], V::Number(4.0));

        // Removing a field row leaves the system columns (and so the other auto fields) intact.
        c.execute("DELETE FROM field WHERE id = ?1", [&num.id]).unwrap();
        assert_eq!(record_service::list_records(&c, &t.id, 0, 10, None).unwrap().len(), 4);
    }
}

mod edit_field {
    use super::setup;
    use crate::models::{
        CellValue as V, Choice, Conjunction, FieldDto, FieldOptions as O, FieldType as T, FilterCondition, FilterGroup,
        FilterItem, FilterOperator, TableDto,
    };
    use crate::server::services::{field_service as fs, record_service, table_service, view_service};
    use rusqlite::Connection;

    /// A table with a text column "Col" holding the given values (one row each).
    fn fx(vals: &[&str]) -> (Connection, TableDto, FieldDto, Vec<String>) {
        let (mut c, base) = setup();
        let t = table_service::create_table(&mut c, &base, None, None).unwrap();
        let f = fs::create_field(&mut c, &t.id, Some("Col".into()), T::SingleLineText, None).unwrap();
        while record_service::list_records(&c, &t.id, 0, 100, None).unwrap().len() < vals.len() {
            record_service::create_record(&c, &t.id).unwrap();
        }
        let ids: Vec<String> = record_service::list_records(&c, &t.id, 0, 100, None).unwrap().into_iter().map(|r| r.id).collect();
        for (id, v) in ids.iter().zip(vals) {
            let v = if v.is_empty() { V::Null } else { V::Text(v.to_string()) };
            record_service::update_cell(&c, &t.id, id, &f.id, v).unwrap();
        }
        (c, t, f, ids)
    }

    fn col(c: &Connection, t: &TableDto, f: &FieldDto, n: usize) -> Vec<V> {
        record_service::list_records(c, &t.id, 0, 100, None).unwrap().iter().take(n).map(|r| r.cells[&f.id].clone()).collect()
    }

    #[test]
    fn text_to_number_and_back_with_preview() {
        let (mut c, t, f, _) = fx(&["$1,200.50", "abc", "5", ""]);
        let p = fs::preview_field_change(&c, &f.id, Some(T::Number), None).unwrap();
        assert_eq!((p.will_lose, p.sample), (1, vec!["abc".to_string()]));
        let n = fs::update_field(&mut c, &f.id, None, Some(T::Number), None).unwrap();
        assert_eq!(n.field_type, T::Number);
        assert_eq!(col(&c, &t, &f, 4), [V::Number(1200.5), V::Null, V::Number(5.0), V::Null]);
        fs::update_field(&mut c, &f.id, Some("Renamed".into()), Some(T::SingleLineText), None).unwrap();
        assert_eq!(col(&c, &t, &f, 3)[2], V::Text("5".into()));
        assert_eq!(table_service::get_table(&c, &t.id).unwrap().fields[1].name, "Renamed");
    }

    #[test]
    fn text_to_select_makes_choices_and_back() {
        let (mut c, t, f, _) = fx(&["red", "Blue", "red", ""]);
        let s = fs::update_field(&mut c, &f.id, None, Some(T::SingleSelect), None).unwrap();
        assert_eq!(s.choices().iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["red", "Blue"]);
        let ids: Vec<String> = s.choices().iter().map(|c| c.id.clone()).collect();
        let sel = |i: usize| V::Select(vec![ids[i].clone()]);
        assert_eq!(col(&c, &t, &f, 4), [sel(0), sel(1), sel(0), V::Null]);
        fs::update_field(&mut c, &f.id, None, Some(T::SingleLineText), None).unwrap();
        assert_eq!(col(&c, &t, &f, 3), [V::Text("red".into()), V::Text("Blue".into()), V::Text("red".into())]);
    }

    #[test]
    fn other_conversions() {
        let (mut c, t, f, _) = fx(&["yes", "no", "2024/03/01", ""]);
        fs::update_field(&mut c, &f.id, None, Some(T::Checkbox), None).unwrap();
        assert_eq!(col(&c, &t, &f, 3), [V::Bool(true), V::Null, V::Null]); // "no" and unknown text are unchecked
        let (mut c, t, f, _) = fx(&["2024/03/01", "x"]);
        fs::update_field(&mut c, &f.id, None, Some(T::Date), None).unwrap();
        assert_eq!(col(&c, &t, &f, 2), [V::Date("2024-03-01".into()), V::Null]);
        fs::update_field(&mut c, &f.id, None, Some(T::SingleLineText), None).unwrap();
        assert_eq!(col(&c, &t, &f, 1), [V::Text("2024-03-01".into())]);
    }

    #[test]
    fn removing_a_choice_clears_it_and_rating_shrinks() {
        let (mut c, t, f, ids) = fx(&["a, b", "b"]);
        let m = fs::update_field(&mut c, &f.id, None, Some(T::MultipleSelect), None).unwrap();
        let (a, b) = (m.choices()[0].clone(), m.choices()[1].clone());
        assert_eq!(col(&c, &t, &f, 2), [V::Select(vec![a.id.clone(), b.id.clone()]), V::Select(vec![b.id.clone()])]);
        // Keep only "b" (same id), rename it, add "c".
        let opts = O::Select { choices: vec![Choice { name: "B!".into(), ..b.clone() }, Choice { id: String::new(), name: "c".into(), color: "red".into() }] };
        fs::update_field(&mut c, &f.id, None, None, Some(opts)).unwrap();
        assert_eq!(col(&c, &t, &f, 2), [V::Select(vec![b.id.clone()]), V::Select(vec![b.id.clone()])]);
        let _ = ids;

        let (mut c, t, f, ids) = fx(&["5", "2"]);
        let r = fs::update_field(&mut c, &f.id, None, Some(T::Rating), Some(O::Rating { max: 10 })).unwrap();
        assert_eq!(col(&c, &t, &f, 2), [V::Number(5.0), V::Number(2.0)]);
        let _ = (r, ids);
        fs::update_field(&mut c, &f.id, None, None, Some(O::Rating { max: 3 })).unwrap();
        assert_eq!(col(&c, &t, &f, 2), [V::Number(3.0), V::Number(2.0)]);
    }

    #[test]
    fn rules_and_pruned_filters() {
        let (mut c, t, f, _) = fx(&["a", "b"]);
        // Primary field: can't become a multiple select; links and computed fields keep their type.
        let primary = t.fields[0].clone();
        assert!(fs::update_field(&mut c, &primary.id, None, Some(T::MultipleSelect), None).is_err());
        assert!(fs::update_field(&mut c, &primary.id, None, Some(T::LongText), None).is_ok());
        let auto = fs::create_field(&mut c, &t.id, None, T::AutoNumber, None).unwrap();
        assert!(fs::update_field(&mut c, &auto.id, None, Some(T::SingleLineText), None).is_err());
        assert!(fs::update_field(&mut c, &f.id, None, Some(T::Link), None).is_err());
        assert!(fs::update_field(&mut c, &auto.id, Some("No.".into()), None, None).is_ok()); // renaming is fine

        // A filter on the field goes when its type changes.
        let view = view_service::default_view(&c, &t.id).unwrap().id;
        let cond = FilterCondition { field_id: f.id.clone(), operator: FilterOperator::Contains, value: Some("a".into()) };
        view_service::set_filter(&c, &view, Some(FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
        assert_eq!(record_service::list_records(&c, &t.id, 0, 10, None).unwrap().len(), 1);
        fs::update_field(&mut c, &f.id, None, Some(T::Number), None).unwrap();
        assert!(view_service::default_view(&c, &t.id).unwrap().filter.is_none());
        assert_eq!(record_service::list_records(&c, &t.id, 0, 10, None).unwrap().len(), 3);
    }

    #[test]
    fn reorder_and_width() {
        let (mut c, t, a, _) = fx(&["x"]);
        let b = fs::create_field(&mut c, &t.id, Some("B".into()), T::Number, None).unwrap();
        let d = fs::create_field(&mut c, &t.id, Some("D".into()), T::Number, None).unwrap();
        let names = |c: &Connection| table_service::get_table(c, &t.id).unwrap().fields.into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(names(&c), ["Name", "Col", "B", "D"]);
        fs::move_field(&c, &d.id, Some(&a.id)).unwrap();
        assert_eq!(names(&c), ["Name", "D", "Col", "B"]);
        fs::move_field(&c, &d.id, Some(&t.fields[0].id)).unwrap(); // before the primary: right after it
        assert_eq!(names(&c), ["Name", "D", "Col", "B"]);
        fs::move_field(&c, &a.id, None).unwrap();
        assert_eq!(names(&c), ["Name", "D", "B", "Col"]);
        assert!(fs::move_field(&c, &t.fields[0].id, None).is_err());
        let _ = b;

        let view = view_service::default_view(&c, &t.id).unwrap().id;
        assert_eq!(view_service::set_column_width(&c, &view, &a.id, 5).unwrap().column_meta[&a.id].width, Some(60));
        assert_eq!(view_service::set_column_width(&c, &view, &a.id, 99999).unwrap().column_meta[&a.id].width, Some(800));
        assert_eq!(view_service::set_column_width(&c, &view, &a.id, 240).unwrap().column_meta[&a.id].width, Some(240));
        assert!(view_service::set_column_width(&c, &view, "fldNope", 100).is_err());
    }
}

mod deletes {
    use super::setup;
    use crate::models::{
        CellValue as V, Conjunction, DeleteKind, FieldDto, FieldOptions as O, FieldType as T, FilterCondition, FilterGroup,
        FilterItem, FilterOperator, LinkRef, Relationship, SortItem, SortOrder, TableDto,
    };
    use crate::server::services::{
        base_service, field_service as fs, node_service, purge, record_service as rs, space_service, table_service as ts,
        view_service,
    };
    use rusqlite::Connection;

    use crate::server::services::trash_service as tr;
    use crate::server::AppResult;

    /// Trash, then delete forever: what the plan-07 cascade tests check.
    mod forever {
        use super::*;
        pub fn records(c: &mut Connection, t: &str, ids: Vec<String>) -> AppResult<()> {
            let b = tr::trash_records(c, t, ids)?;
            tr::purge_batch(c, &b.batch_id)
        }
        pub fn field(c: &mut Connection, id: &str) -> AppResult<()> {
            let b = tr::trash_field(c, id)?;
            tr::purge_batch(c, &b.batch_id)
        }
        pub fn table(c: &mut Connection, id: &str) -> AppResult<()> {
            let b = tr::trash_table(c, id)?;
            tr::purge_batch(c, &b.batch_id)
        }
        pub fn folder(c: &mut Connection, id: &str) -> AppResult<()> {
            let b = tr::trash_folder(c, id)?;
            tr::purge_batch(c, &b.batch_id)
        }
        pub fn base(c: &mut Connection, id: &str) -> AppResult<()> {
            let b = tr::trash_base(c, id)?;
            tr::purge_batch(c, &b.batch_id)
        }
        pub fn space(c: &mut Connection, id: &str) -> AppResult<()> {
            let b = tr::trash_space(c, id)?;
            tr::purge_batch(c, &b.batch_id)
        }
    }

    fn count(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn links(ids: &[&String]) -> V {
        V::Links(ids.iter().map(|i| LinkRef { id: (*i).clone(), title: String::new() }).collect())
    }

    /// People (Ann, Bob, Cy) -> Company (Acme, Beta) (manyOne, two-way); returns tables, link fields, record ids.
    struct Fx {
        c: Connection,
        people: TableDto,
        cos: TableDto,
        company: FieldDto,
        staff: FieldDto,
        p: Vec<String>,
        co: Vec<String>,
    }

    fn fx() -> Fx {
        let (mut c, base) = setup();
        let people = ts::create_table(&mut c, &base, None, Some("People".into())).unwrap();
        let cos = ts::create_table(&mut c, &base, None, Some("Companies".into())).unwrap();
        let o = O::Link { foreign_table_id: cos.id.clone(), relationship: Relationship::ManyOne, symmetric_field_id: None, is_one_way: false, title_field_id: None };
        let company = fs::create_field(&mut c, &people.id, None, T::Link, Some(o)).unwrap();
        let cos = ts::get_table(&c, &cos.id).unwrap();
        let staff = cos.fields.iter().find(|f| f.field_type == T::Link).unwrap().clone();
        let ids = |c: &Connection, t: &TableDto, names: [&str; 3]| {
            let recs = rs::list_records(c, &t.id, 0, 10, None).unwrap();
            for (r, n) in recs.iter().zip(names) {
                rs::update_cell(c, &t.id, &r.id, &t.fields[0].id, V::Text(n.into())).unwrap();
            }
            recs.into_iter().map(|r| r.id).collect::<Vec<_>>()
        };
        let p = ids(&c, &people, ["Ann", "Bob", "Cy"]);
        let co = ids(&c, &cos, ["Acme", "Beta", "Gamma"]);
        rs::update_cell(&c, &people.id, &p[0], &company.id, links(&[&co[0]])).unwrap();
        rs::update_cell(&c, &people.id, &p[1], &company.id, links(&[&co[0]])).unwrap();
        rs::update_cell(&c, &people.id, &p[2], &company.id, links(&[&co[1]])).unwrap();
        Fx { c, people, cos, company, staff, p, co }
    }

    #[test]
    fn deleting_records_removes_their_links() {
        let mut f = fx();
        assert_eq!(count(&f.c, "SELECT COUNT(*) FROM link_edge"), 6);
        forever::records(&mut f.c, &f.cos.id, vec![f.co[0].clone(), "recNope".into()]).unwrap();
        // Both directions of Acme's two links are gone; Ann and Bob keep their rows, with no company.
        assert_eq!(count(&f.c, "SELECT COUNT(*) FROM link_edge"), 2);
        let rows = rs::list_records(&f.c, &f.people.id, 0, 10, None).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].cells[&f.company.id], V::Null);
        assert_eq!(rs::list_records(&f.c, &f.cos.id, 0, 10, None).unwrap().len(), 2);
    }

    #[test]
    fn deleting_fields() {
        let mut f = fx();
        let extra = fs::create_field(&mut f.c, &f.people.id, Some("Age".into()), T::Number, None).unwrap();
        let view = view_service::default_view(&f.c, &f.people.id).unwrap().id;
        let cond = FilterCondition { field_id: extra.id.clone(), operator: FilterOperator::Gt, value: Some("1".into()) };
        view_service::set_filter(&f.c, &view, Some(FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
        view_service::set_sort(&f.c, &view, vec![SortItem { field_id: extra.id.clone(), order: SortOrder::Asc }]).unwrap();
        view_service::set_hidden(&f.c, &view, &[extra.id.clone()], true).unwrap();

        // The summary counts what depends on it; the primary field is protected.
        assert!(forever::field(&mut f.c, &f.people.fields[0].id).is_err());
        assert_eq!(purge::describe(&f.c, DeleteKind::Field, &f.company.id).unwrap().fields, 2);

        forever::field(&mut f.c, &extra.id).unwrap();
        let v = view_service::default_view(&f.c, &f.people.id).unwrap();
        assert!(v.filter.is_none() && v.sort.is_empty() && v.column_meta.is_empty());
        let cols: Vec<String> = f.c.prepare("SELECT name FROM pragma_table_info(?1)").unwrap()
            .query_map([format!("t_{}", f.people.id)], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert!(!cols.iter().any(|c| c.contains(&extra.id)));

        // A two-way link takes its mirror and every edge with it.
        forever::field(&mut f.c, &f.company.id).unwrap();
        assert_eq!(count(&f.c, "SELECT COUNT(*) FROM link_edge"), 0);
        assert_eq!(ts::get_table(&f.c, &f.cos.id).unwrap().fields.len(), 1);
        let _ = &f.staff;
    }

    #[test]
    fn deleting_a_table_cleans_up_links_and_dependents() {
        let mut f = fx();
        let rollup = fs::create_field(&mut f.c, &f.people.id, Some("N".into()), T::Lookup,
            Some(O::Lookup { link_field_id: f.company.id.clone(), lookup_field_id: f.cos.fields[0].id.clone() })).unwrap();
        forever::table(&mut f.c, &f.cos.id).unwrap();
        assert_eq!(count(&f.c, &format!("SELECT COUNT(*) FROM sqlite_master WHERE name = 't_{}'", f.cos.id)), 0);
        assert_eq!(count(&f.c, &format!("SELECT COUNT(*) FROM field WHERE table_id = '{}'", f.cos.id)), 0);
        assert_eq!(count(&f.c, "SELECT COUNT(*) FROM link_edge"), 0);
        assert_eq!(count(&f.c, &format!("SELECT COUNT(*) FROM base_node WHERE resource_id = '{}'", f.cos.id)), 0);
        assert_eq!(count(&f.c, &format!("SELECT COUNT(*) FROM view WHERE table_id = '{}'", f.cos.id)), 0);
        // People lost its link field; the lookup that used it is flagged, and the table still lists.
        let t = ts::get_table(&f.c, &f.people.id).unwrap();
        assert!(t.fields.iter().all(|x| x.id != f.company.id));
        assert!(t.fields.iter().find(|x| x.id == rollup.id).unwrap().has_error);
        assert_eq!(rs::list_records(&f.c, &f.people.id, 0, 10, None).unwrap().len(), 3);
    }

    #[test]
    fn folders_bases_and_spaces() {
        let (mut c, base) = setup();
        let folder = node_service::create_folder(&mut c, &base, None).unwrap();
        let t = ts::create_table(&mut c, &base, Some(&folder.id), None).unwrap();
        assert!(forever::folder(&mut c, &folder.resource_id).is_err()); // not empty
        forever::table(&mut c, &t.id).unwrap();
        forever::folder(&mut c, &folder.resource_id).unwrap();
        assert_eq!(count(&c, "SELECT COUNT(*) FROM base_node_folder"), 0);

        let t2 = ts::create_table(&mut c, &base, None, None).unwrap();
        let space = base_service::require_base(&c, &base).unwrap().space_id;
        let s = purge::describe(&c, DeleteKind::Space, &space).unwrap();
        assert_eq!((s.bases, s.tables, s.records), (1, 1, 3));
        assert_eq!(s.describe(), "This deletes 1 base, 1 table and 3 records.");
        let _ = t2;
        base_service::open_base(&mut c, &base).unwrap();
        forever::space(&mut c, &space).unwrap();
        for q in ["space", "base", "table_meta", "field", "view", "base_node", "last_visit", "link_edge"] {
            assert_eq!(count(&c, &format!("SELECT COUNT(*) FROM {q}")), 0, "{q}");
        }
        assert_eq!(count(&c, "SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 't\\_%' ESCAPE '\\'"), 0);

        let (mut c, base) = setup();
        ts::create_table(&mut c, &base, None, None).unwrap();
        forever::base(&mut c, &base).unwrap();
        assert_eq!(count(&c, "SELECT COUNT(*) FROM table_meta"), 0);
        assert_eq!(count(&c, "SELECT COUNT(*) FROM space"), 1);
    }

    #[test]
    fn duplicating_records_and_fields() {
        let mut f = fx();
        let new = rs::duplicate_records(&mut f.c, &f.people.id, vec![f.p[0].clone()]).unwrap();
        assert_eq!(new.len(), 1);
        assert_ne!(new[0].id, f.p[0]);
        assert_eq!(new[0].cells[&f.people.fields[0].id], V::Text("Ann".into()));
        assert_eq!(new[0].cells[&f.company.id].as_links()[0].title, "Acme");
        assert_eq!(rs::list_records(&f.c, &f.people.id, 0, 10, None).unwrap().len(), 4);
        // Acme's people (oneMany side) aren't copied onto a copy of Acme: that would take them from it.
        let acme = rs::duplicate_records(&mut f.c, &f.cos.id, vec![f.co[0].clone()]).unwrap();
        assert_eq!(acme[0].cells[&f.staff.id], V::Null);

        let name = f.people.fields[0].clone();
        let copy = fs::duplicate_field(&mut f.c, &name.id, true).unwrap();
        assert_eq!((copy.name.as_str(), copy.is_primary), ("Name copy", false));
        assert_eq!(rs::list_records(&f.c, &f.people.id, 0, 10, None).unwrap()[1].cells[&copy.id], V::Text("Bob".into()));
        let names: Vec<String> = ts::get_table(&f.c, &f.people.id).unwrap().fields.into_iter().map(|x| x.name).collect();
        assert_eq!(names[..2], ["Name", "Name copy"]);

        let link_copy = fs::duplicate_field(&mut f.c, &f.company.id, true).unwrap();
        assert!(matches!(link_copy.options, Some(O::Link { is_one_way: true, symmetric_field_id: None, .. })));
        assert_eq!(rs::list_records(&f.c, &f.people.id, 0, 10, None).unwrap()[2].cells[&link_copy.id].as_links()[0].title, "Beta");
        let empty = fs::duplicate_field(&mut f.c, &f.company.id, false).unwrap();
        assert_eq!(rs::list_records(&f.c, &f.people.id, 0, 10, None).unwrap()[0].cells[&empty.id], V::Null);

        let created = fs::create_field(&mut f.c, &f.people.id, None, T::CreatedTime, None).unwrap();
        assert!(fs::duplicate_field(&mut f.c, &created.id, true).is_err());
        assert!(fs::create_field(&mut f.c, &f.people.id, None, T::CreatedTime, None).is_err());
    }

    #[test]
    fn duplicating_a_table() {
        let mut f = fx();
        // A self-link (Parent) on People, plus a hidden column and a sort to carry over.
        let o = O::Link { foreign_table_id: f.people.id.clone(), relationship: Relationship::ManyOne, symmetric_field_id: None, is_one_way: true, title_field_id: None };
        let parent = fs::create_field(&mut f.c, &f.people.id, Some("Parent".into()), T::Link, Some(o)).unwrap();
        rs::update_cell(&f.c, &f.people.id, &f.p[1], &parent.id, links(&[&f.p[0]])).unwrap();
        let view = view_service::default_view(&f.c, &f.people.id).unwrap().id;
        view_service::set_sort(&f.c, &view, vec![SortItem { field_id: f.people.fields[0].id.clone(), order: SortOrder::Desc }]).unwrap();

        let copy = ts::duplicate_table(&mut f.c, &f.people.id, true).unwrap();
        assert_eq!(copy.name, "People copy");
        assert_eq!(copy.fields.len(), f.people.fields.len() + 2);
        let find = |n: &str| copy.fields.iter().find(|x| x.name == n).unwrap().clone();
        let c_company = copy.fields.iter().find(|x| x.field_type == T::Link && x.link().is_some_and(|l| l.0 == f.cos.id)).unwrap().clone();
        let c_parent = find("Parent");
        // Links to other tables become one-way; a self-link points at the copy.
        assert!(matches!(c_company.options, Some(O::Link { is_one_way: true, symmetric_field_id: None, .. })));
        assert_eq!(c_parent.link().unwrap().0, copy.id);
        let rows = rs::list_records(&f.c, &copy.id, 0, 10, None).unwrap();
        let names: Vec<&str> = rows.iter().map(|r| r.cells[&copy.fields[0].id].as_text()).collect();
        assert_eq!(names, ["Cy", "Bob", "Ann"]); // sorted as the original view is
        assert_eq!(rows[0].cells[&c_company.id].as_links()[0].title, "Beta");
        assert_eq!(rows[1].cells[&c_parent.id].as_links()[0].title, "Ann");
        assert!(rows.iter().all(|r| f.p.iter().all(|p| *p != r.id))); // new record ids
        // The original is untouched, the copy sits right after it in the sidebar.
        assert_eq!(rs::list_records(&f.c, &f.people.id, 0, 10, None).unwrap().len(), 3);
        let tree = node_service::tree(&f.c, &f.people.base_id).unwrap();
        let order: Vec<&str> = tree.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(order, ["People", "People copy", "Companies"]);
        // Without data: same fields, no rows.
        let empty = ts::duplicate_table(&mut f.c, &f.people.id, false).unwrap();
        assert_eq!(empty.name, "People copy 2");
        assert!(rs::list_records(&f.c, &empty.id, 0, 10, None).unwrap().is_empty());
    }
}

mod trash {
    use super::setup;
    use crate::models::{CellValue as V, FieldOptions as O, FieldType as T, LinkRef, Relationship, TableDto, TrashKind, TrashScope};
    use crate::server::services::{
        base_service, field_service as fs, link_service, node_service, record_service as rs, space_service,
        table_service as ts, trash_service as tr,
    };
    use rusqlite::Connection;

    fn count(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn links(ids: &[&String]) -> V {
        V::Links(ids.iter().map(|i| LinkRef { id: (*i).clone(), title: String::new() }).collect())
    }

    /// Deals (D1, D2) -> Companies (Acme, Beta), D1 -> Acme, two-way.
    struct Fx {
        c: Connection,
        base: String,
        deals: TableDto,
        cos: TableDto,
        link: crate::models::FieldDto,
        mirror: crate::models::FieldDto,
        d: Vec<String>,
        co: Vec<String>,
    }

    fn fx() -> Fx {
        let (mut c, base) = setup();
        let deals = ts::create_table(&mut c, &base, None, Some("Deals".into())).unwrap();
        let cos = ts::create_table(&mut c, &base, None, Some("Companies".into())).unwrap();
        let o = O::Link { foreign_table_id: cos.id.clone(), relationship: Relationship::ManyOne, symmetric_field_id: None, is_one_way: false, title_field_id: None };
        let link = fs::create_field(&mut c, &deals.id, Some("Company".into()), T::Link, Some(o)).unwrap();
        let cos = ts::get_table(&c, &cos.id).unwrap();
        let mirror = cos.fields.iter().find(|f| f.field_type == T::Link).unwrap().clone();
        let ids = |c: &Connection, t: &TableDto, names: [&str; 3]| {
            let recs = rs::list_records(c, &t.id, 0, 10, None).unwrap();
            for (r, n) in recs.iter().zip(names) {
                rs::update_cell(c, &t.id, &r.id, &t.fields[0].id, V::Text(n.into())).unwrap();
            }
            recs.into_iter().map(|r| r.id).collect::<Vec<_>>()
        };
        let d = ids(&c, &deals, ["D1", "D2", "D3"]);
        let co = ids(&c, &cos, ["Acme", "Beta", "Gamma"]);
        rs::update_cell(&c, &deals.id, &d[0], &link.id, links(&[&co[0]])).unwrap();
        Fx { c, base, deals, cos, link, mirror, d, co }
    }

    fn names(c: &Connection, t: &TableDto) -> Vec<String> {
        rs::list_records(c, &t.id, 0, 10, None).unwrap().iter().map(|r| r.cells[&t.fields[0].id].as_text().to_string()).collect()
    }

    #[test]
    fn records_hide_and_come_back_together() {
        let mut f = fx();
        let t = tr::trash_records(&mut f.c, &f.cos.id, vec![f.co[0].clone(), f.co[1].clone()]).unwrap();
        assert_eq!(t.message, "2 records deleted");
        assert_eq!(names(&f.c, &f.cos), ["Gamma"]);
        // Hidden everywhere: the link cell, the picker, the record count.
        assert_eq!(rs::list_records(&f.c, &f.deals.id, 0, 10, None).unwrap()[0].cells[&f.link.id], V::Null);
        assert_eq!(link_service::candidates(&f.c, &f.link.id, "", 0, 10).unwrap().len(), 1);
        assert!(rs::update_cell(&f.c, &f.cos.id, &f.co[0], &f.cos.fields[0].id, V::Text("x".into())).is_err());
        let item = &tr::list_trash(&f.c, &TrashScope::Base(f.base.clone())).unwrap()[0];
        assert_eq!((item.kind, item.count, item.parent.as_str()), (TrashKind::Record, 2, "Companies"));

        // Undo brings back both, with their links.
        tr::restore_batch(&mut f.c, &t.batch_id).unwrap();
        assert_eq!(names(&f.c, &f.cos), ["Acme", "Beta", "Gamma"]);
        assert_eq!(rs::list_records(&f.c, &f.deals.id, 0, 10, None).unwrap()[0].cells[&f.link.id].as_links()[0].title, "Acme");
        assert!(tr::list_trash(&f.c, &TrashScope::Base(f.base.clone())).unwrap().is_empty());
    }

    #[test]
    fn fields_keep_their_data_in_the_trash() {
        let mut f = fx();
        let note = fs::create_field(&mut f.c, &f.cos.id, Some("Note".into()), T::SingleLineText, None).unwrap();
        rs::update_cell(&f.c, &f.cos.id, &f.co[0], &note.id, V::Text("vip".into())).unwrap();
        let t = tr::trash_field(&mut f.c, &note.id).unwrap();
        assert!(ts::get_table(&f.c, &f.cos.id).unwrap().fields.iter().all(|x| x.id != note.id));
        assert!(tr::trash_field(&mut f.c, &f.cos.fields[0].id).is_err()); // primary
        tr::restore_batch(&mut f.c, &t.batch_id).unwrap();
        assert_eq!(rs::list_records(&f.c, &f.cos.id, 0, 10, None).unwrap()[0].cells[&note.id], V::Text("vip".into()));

        // A two-way link goes with its mirror, and both return.
        let t = tr::trash_field(&mut f.c, &f.link.id).unwrap();
        assert!(ts::get_table(&f.c, &f.cos.id).unwrap().fields.iter().all(|x| x.id != f.mirror.id));
        tr::restore_batch(&mut f.c, &t.batch_id).unwrap();
        assert_eq!(ts::get_table(&f.c, &f.cos.id).unwrap().fields.len(), 3);
        assert_eq!(rs::list_records(&f.c, &f.cos.id, 0, 10, None).unwrap()[0].cells[&f.mirror.id].as_links()[0].title, "D1");

        // Deleting forever drops the column.
        let t = tr::trash_field(&mut f.c, &note.id).unwrap();
        tr::purge_batch(&mut f.c, &t.batch_id).unwrap();
        let cols: Vec<String> = f.c.prepare("SELECT name FROM pragma_table_info(?1)").unwrap()
            .query_map([format!("t_{}", f.cos.id)], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert!(!cols.iter().any(|c| c.contains(&note.id)));
    }

    #[test]
    fn tables_and_their_parents() {
        let mut f = fx();
        let t = tr::trash_table(&mut f.c, &f.cos.id).unwrap();
        // The table, its sidebar node and the link fields pointing at it are hidden; Deals still lists.
        let tree = node_service::tree(&f.c, &f.base).unwrap();
        assert_eq!(tree.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Deals"]);
        assert!(ts::get_table(&f.c, &f.cos.id).is_err());
        assert!(ts::get_table(&f.c, &f.deals.id).unwrap().fields.iter().all(|x| x.id != f.link.id));
        assert_eq!(rs::list_records(&f.c, &f.deals.id, 0, 10, None).unwrap().len(), 3);
        // A record or field of a trashed table can't be restored on its own... and the table can't while its base is gone.
        let r = tr::trash_base(&mut f.c, &f.base).unwrap();
        let err = tr::restore_batch(&mut f.c, &t.batch_id).unwrap_err().to_string();
        assert!(err.contains("Restore the base"), "{err}");
        tr::restore_batch(&mut f.c, &r.batch_id).unwrap();
        tr::restore_batch(&mut f.c, &t.batch_id).unwrap();
        assert_eq!(ts::get_table(&f.c, &f.deals.id).unwrap().fields.len(), 2);
        assert_eq!(rs::list_records(&f.c, &f.deals.id, 0, 10, None).unwrap()[0].cells[&f.link.id].as_links()[0].title, "Acme");
        assert_eq!(node_service::tree(&f.c, &f.base).unwrap().len(), 2);

        // Records of a table in the trash: restoring them needs the table first.
        let rec = tr::trash_records(&mut f.c, &f.cos.id, vec![f.co[2].clone()]).unwrap();
        let tbl = tr::trash_table(&mut f.c, &f.cos.id).unwrap();
        assert!(tr::restore_batch(&mut f.c, &rec.batch_id).is_err());
        tr::restore_batch(&mut f.c, &tbl.batch_id).unwrap();
        tr::restore_batch(&mut f.c, &rec.batch_id).unwrap();
        assert_eq!(names(&f.c, &f.cos).len(), 3);
    }

    #[test]
    fn folders_bases_and_spaces() {
        let (mut c, base) = setup();
        let folder = node_service::create_folder(&mut c, &base, Some("Sales".into())).unwrap();
        let t = tr::trash_folder(&mut c, &folder.resource_id).unwrap();
        // The name is free again; restoring next to a new "Sales" renames the old one.
        assert_eq!(node_service::tree(&c, &base).unwrap().len(), 0);
        node_service::create_folder(&mut c, &base, Some("Sales".into())).unwrap();
        tr::restore_batch(&mut c, &t.batch_id).unwrap();
        let mut names: Vec<String> = node_service::tree(&c, &base).unwrap().into_iter().map(|n| n.name).collect();
        names.sort();
        assert_eq!(names, ["Sales", "Sales (restored)"]);

        // A folder holding a live table can't be trashed; one holding only trashed tables can.
        let f2 = node_service::create_folder(&mut c, &base, Some("Ops".into())).unwrap();
        let tbl = ts::create_table(&mut c, &base, Some(&f2.id), None).unwrap();
        assert!(tr::trash_folder(&mut c, &f2.resource_id).is_err());
        let tt = tr::trash_table(&mut c, &tbl.id).unwrap();
        let ft = tr::trash_folder(&mut c, &f2.resource_id).unwrap();
        assert!(tr::restore_batch(&mut c, &tt.batch_id).unwrap_err().to_string().contains("folder"));
        tr::restore_batch(&mut c, &ft.batch_id).unwrap();
        tr::restore_batch(&mut c, &tt.batch_id).unwrap();

        // A base and a space: hidden whole, restored whole, then gone for good.
        let space = base_service::require_base(&c, &base).unwrap().space_id;
        let sp = tr::trash_space(&mut c, &space).unwrap();
        assert!(space_service::list_spaces(&c).unwrap().is_empty());
        assert!(base_service::list_bases(&c, &space).is_err());
        assert!(ts::get_table(&c, &tbl.id).is_err());
        tr::restore_batch(&mut c, &sp.batch_id).unwrap();
        assert_eq!(space_service::list_spaces(&c).unwrap().len(), 1);
        assert!(ts::get_table(&c, &tbl.id).is_ok());
        let b = tr::trash_base(&mut c, &base).unwrap();
        assert!(base_service::list_bases(&c, &space).unwrap().is_empty());
        tr::empty_trash(&mut c, &TrashScope::Space(space.clone())).unwrap();
        let _ = b;
        for q in ["base", "table_meta", "field", "view", "base_node", "base_node_folder", "trash_batch"] {
            assert_eq!(count(&c, &format!("SELECT COUNT(*) FROM {q}")), 0, "{q}");
        }
        assert_eq!(count(&c, "SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 't\\_%' ESCAPE '\\'"), 0);
    }

    #[test]
    fn old_trash_is_purged_and_old_databases_migrate() {
        let mut f = fx();
        let old = tr::trash_records(&mut f.c, &f.cos.id, vec![f.co[0].clone()]).unwrap();
        let fresh = tr::trash_table(&mut f.c, &f.deals.id).unwrap();
        f.c.execute("UPDATE trash_batch SET deleted_time = strftime('%Y-%m-%dT%H:%M:%fZ','now','-31 days') WHERE id = ?1", [&old.batch_id]).unwrap();
        tr::purge_expired(&mut f.c).unwrap();
        let left: Vec<String> = tr::list_trash(&f.c, &TrashScope::Base(f.base.clone())).unwrap().into_iter().map(|i| i.id).collect();
        assert_eq!(left, [fresh.batch_id.clone()]);
        assert_eq!(count(&f.c, &format!("SELECT COUNT(*) FROM \"t_{}\"", f.cos.id)), 2);

        // A database from before the trash: record tables get the new columns.
        f.c.execute_batch(&format!("ALTER TABLE \"t_{0}\" DROP COLUMN __deleted_time; ALTER TABLE \"t_{0}\" DROP COLUMN __deleted_batch; ALTER TABLE view DROP COLUMN \"group\"; ALTER TABLE view DROP COLUMN options; DROP TABLE record_entry; PRAGMA user_version = 5;", f.cos.id)).unwrap();
        crate::server::db::migrate::run(&mut f.c).unwrap();
        assert_eq!(count(&f.c, &format!("SELECT COUNT(*) FROM pragma_table_info('t_{}') WHERE name = '__deleted_time'", f.cos.id)), 1);
    }
}

mod expand_record {
    use super::setup;
    use crate::models::{CellValue as V, FieldOptions as O, FieldType as T, LinkRef, Relationship};
    use crate::server::services::{field_service as fs, record_service as rs, table_service as ts, trash_service as tr, view_service};

    #[test]
    fn record_with_every_field_links_computed_and_times() {
        let (mut c, base) = setup();
        let deals = ts::create_table(&mut c, &base, None, Some("Deals".into())).unwrap();
        let cos = ts::create_table(&mut c, &base, None, Some("Companies".into())).unwrap();
        let o = O::Link { foreign_table_id: cos.id.clone(), relationship: Relationship::ManyOne, symmetric_field_id: None, is_one_way: true, title_field_id: None };
        let link = fs::create_field(&mut c, &deals.id, Some("Company".into()), T::Link, Some(o)).unwrap();
        let note = fs::create_field(&mut c, &deals.id, Some("Note".into()), T::SingleLineText, None).unwrap();
        let created = fs::create_field(&mut c, &deals.id, None, T::CreatedTime, None).unwrap();
        let lookup = fs::create_field(&mut c, &deals.id, Some("Co".into()), T::Lookup, Some(O::Lookup { link_field_id: link.id.clone(), lookup_field_id: cos.fields[0].id.clone() })).unwrap();
        let d = rs::list_records(&c, &deals.id, 0, 10, None).unwrap()[0].id.clone();
        let co = rs::list_records(&c, &cos.id, 0, 10, None).unwrap()[0].id.clone();
        rs::update_cell(&c, &cos.id, &co, &cos.fields[0].id, V::Text("Acme".into())).unwrap();
        rs::update_cell(&c, &deals.id, &d, &link.id, V::Links(vec![LinkRef { id: co, title: String::new() }])).unwrap();
        rs::update_cell(&c, &deals.id, &d, &note.id, V::Text("hi".into())).unwrap();

        // A field hidden in the view is still in the record.
        let view = view_service::default_view(&c, &deals.id).unwrap().id;
        view_service::set_hidden(&c, &view, &[note.id.clone()], true).unwrap();
        let r = rs::get_record(&c, &deals.id, &d).unwrap();
        assert_eq!(r.record.id, d);
        assert_eq!(r.record.cells[&note.id], V::Text("hi".into()));
        assert_eq!(r.record.cells[&link.id].as_links()[0].title, "Acme");
        assert_eq!(r.record.cells[&lookup.id], V::Array(vec![V::Text("Acme".into())]));
        assert!(matches!(r.record.cells[&created.id], V::Date(_)));
        assert!(r.last_modified_time.is_some() && !r.created_time.is_empty());

        // Not found: another table's record, an unknown id, a record in the trash.
        assert!(rs::get_record(&c, &cos.id, &d).is_err());
        assert!(rs::get_record(&c, &deals.id, "recNope").is_err());
        tr::trash_records(&mut c, &deals.id, vec![d.clone()]).unwrap();
        assert!(rs::get_record(&c, &deals.id, &d).is_err());
    }
}

mod paste {
    use super::setup;
    use crate::models::{CellEdit, CellValue as V, FieldOptions as O, FieldType as T, LinkRef, Relationship, TableDto};
    use crate::server::services::{field_service as fs, record_service as rs, table_service as ts, trash_service as tr};
    use rusqlite::Connection;

    struct Fx {
        c: Connection,
        t: TableDto,
        recs: Vec<String>,
        ids: Vec<String>, // field ids: Name, Qty, Stage, Day, Done, Tags, Co (link), Calc (lookup)
    }

    fn fx() -> Fx {
        let (mut c, base) = setup();
        let cos = ts::create_table(&mut c, &base, None, Some("Companies".into())).unwrap();
        let acme = rs::list_records(&c, &cos.id, 0, 10, None).unwrap()[0].id.clone();
        rs::update_cell(&c, &cos.id, &acme, &cos.fields[0].id, V::Text("Acme".into())).unwrap();
        let t = ts::create_table(&mut c, &base, None, Some("Deals".into())).unwrap();
        let mut mk = |n: &str, ft, o| fs::create_field(&mut c, &t.id, Some(n.into()), ft, o).unwrap().id;
        let qty = mk("Qty", T::Number, None);
        let stage = mk("Stage", T::SingleSelect, None);
        let day = mk("Day", T::Date, None);
        let done = mk("Done", T::Checkbox, None);
        let tags = mk("Tags", T::MultipleSelect, None);
        let link = O::Link { foreign_table_id: cos.id.clone(), relationship: Relationship::ManyOne, symmetric_field_id: None, is_one_way: true, title_field_id: None };
        let co = mk("Co", T::Link, Some(link));
        let calc = mk("Calc", T::Lookup, Some(O::Lookup { link_field_id: co.clone(), lookup_field_id: cos.fields[0].id.clone() }));
        let recs = rs::list_records(&c, &t.id, 0, 10, None).unwrap().into_iter().map(|r| r.id).collect();
        Fx { c, t: t.clone(), recs, ids: vec![t.fields[0].id.clone(), qty, stage, day, done, tags, co, calc] }
    }

    fn grid(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
    }

    #[test]
    fn a_block_is_read_per_field_type() {
        let mut f = fx();
        let rows = grid(&[
            &["Alpha", "$1,200.50", "Hot", "2024/03/01", "yes", "x, y", "acme", "ignored"],
            &["Beta", "abc", "hot", "03/01/2024", "no", "y", "Nowhere", ""],
        ]);
        let r = rs::paste_cells(&mut f.c, &f.t.id, f.ids.clone(), f.recs[..2].to_vec(), rows, 0).unwrap();
        let get = |rec: usize, fi: usize| r.changes.iter().find(|c| c.record_id == f.recs[rec] && c.field_id == f.ids[fi]).map(|c| c.after.clone());
        assert_eq!(get(0, 0), Some(V::Text("Alpha".into())));
        assert_eq!(get(0, 1), Some(V::Number(1200.5)));
        assert_eq!(get(0, 3), Some(V::Date("2024-03-01".into())));
        assert_eq!(get(0, 4), Some(V::Bool(true)));
        assert_eq!(get(0, 6).unwrap().as_links()[0].title, "Acme");
        // New names become choices (case-insensitively the same one), and the stored ids are those.
        assert_eq!(r.new_choices, 3); // Hot, x, y
        let stage = ts::get_table(&f.c, &f.t.id).unwrap().fields.into_iter().find(|x| x.id == f.ids[2]).unwrap();
        assert_eq!(stage.choices().len(), 1);
        assert_eq!(get(0, 2), get(1, 2));
        // What can't be read or isn't editable is skipped and said so; the rest still lands.
        assert_eq!(get(1, 1), None);
        assert_eq!(get(1, 3), None);
        assert_eq!(get(1, 6), None);
        assert!(get(0, 7).is_none());
        let said = r.skipped.join("|");
        assert!(said.contains("doesn't fit") && said.contains("Nowhere") && said.contains("calculated"), "{said}");
        assert_eq!(get(1, 4), Some(V::Bool(false))); // "no" -> unchecked
    }

    #[test]
    fn before_values_new_rows_and_the_cap() {
        let mut f = fx();
        rs::update_cell(&f.c, &f.t.id, &f.recs[0], &f.ids[1], V::Number(7.0)).unwrap();
        let r = rs::paste_cells(&mut f.c, &f.t.id, vec![f.ids[1].clone()], vec![f.recs[0].clone()], grid(&[&["9"], &["10"], &["11"]]), 2).unwrap();
        assert_eq!(r.changes[0].before, V::Number(7.0));
        assert_eq!(r.changes[0].after, V::Number(9.0));
        assert_eq!(r.new_records.len(), 2);
        assert_eq!(r.changes[1].before, V::Null); // a brand new row
        assert_eq!(r.new_records[0].cells[&f.ids[1]], V::Number(10.0));
        assert_eq!(rs::list_records(&f.c, &f.t.id, 0, 10, None).unwrap().len(), 5);
        // More rows than places, and too many cells.
        assert!(rs::paste_cells(&mut f.c, &f.t.id, vec![f.ids[1].clone()], vec![f.recs[0].clone()], grid(&[&["1"], &["2"]]), 0).is_err());
        let big = vec![vec!["1".to_string(); 101]; 101];
        assert!(rs::paste_cells(&mut f.c, &f.t.id, vec![f.ids[1].clone()], f.recs.clone(), big, 200).is_err());
    }

    #[test]
    fn batch_edits_are_all_or_nothing_and_undo_with_before() {
        let mut f = fx();
        let edit = |r: usize, fi: usize, v: V| CellEdit { record_id: f.recs[r].clone(), field_id: f.ids[fi].clone(), value: v };
        let changes = rs::update_cells(&mut f.c, &f.t.id, vec![edit(0, 1, V::Number(1.0)), edit(1, 1, V::Number(2.0))]).unwrap();
        assert_eq!(changes.iter().map(|c| c.after.clone()).collect::<Vec<_>>(), [V::Number(1.0), V::Number(2.0)]);
        // The second value is wrong for its field: nothing of the batch is written.
        let bad = vec![edit(0, 1, V::Number(5.0)), edit(1, 1, V::Text("x".into()))];
        assert!(rs::update_cells(&mut f.c, &f.t.id, bad).is_err());
        assert_eq!(rs::list_records(&f.c, &f.t.id, 0, 10, None).unwrap()[0].cells[&f.ids[1]], V::Number(1.0));
        // Undo = write the `before` values back.
        let undo: Vec<CellEdit> = changes.iter().map(|c| CellEdit { record_id: c.record_id.clone(), field_id: c.field_id.clone(), value: c.before.clone() }).collect();
        rs::update_cells(&mut f.c, &f.t.id, undo).unwrap();
        assert_eq!(rs::list_records(&f.c, &f.t.id, 0, 10, None).unwrap()[0].cells[&f.ids[1]], V::Null);
        // Links come back as links, and read-only fields refuse.
        assert!(rs::update_cells(&mut f.c, &f.t.id, vec![edit(0, 7, V::Text("x".into()))]).is_err());
        let _ = LinkRef::default();
    }

    #[test]
    fn restoring_twice_is_harmless() {
        let mut f = fx();
        let t = tr::trash_records(&mut f.c, &f.t.id, vec![f.recs[0].clone()]).unwrap();
        tr::restore_batch(&mut f.c, &t.batch_id).unwrap();
        tr::restore_batch(&mut f.c, &t.batch_id).unwrap();
    }

    /// CSV export is what the view shows: visible fields only, every row (past the 500 page), its sort.
    #[test]
    fn exports_the_view_as_csv() {
        use crate::models::{SortItem, SortOrder};
        use crate::server::services::{csv_service, view_service as vs};
        let mut f = fx();
        let rows: Vec<Vec<String>> = (0..600).map(|i| vec![format!("R{i:03}"), i.to_string()]).collect();
        rs::paste_cells(&mut f.c, &f.t.id, f.ids[..2].to_vec(), vec![], rows, 600).unwrap();
        let view = vs::default_view(&f.c, &f.t.id).unwrap();
        let hidden: Vec<String> = f.ids[2..].to_vec();
        vs::set_hidden(&f.c, &view.id, &hidden, true).unwrap();
        vs::set_sort(&f.c, &view.id, vec![SortItem { field_id: f.ids[1].clone(), order: SortOrder::Desc }]).unwrap();
        let (name, csv) = csv_service::export_view(&f.c, &f.t.id, &view.id, "").unwrap();
        assert_eq!(name, "Deals.csv");
        let lines: Vec<&str> = csv.split("\r\n").collect();
        assert_eq!(lines[0], "Name,Qty");
        assert_eq!(lines[1], "R599,599");
        assert_eq!(lines.len(), 1 + 600 + f.recs.len() + 1); // header, pasted rows, the table's starting rows, trailing ""
    }
}

mod group_by {
    use super::setup;
    use crate::models::{CellValue as V, Choice, FieldOptions as O, FieldType as T, GroupItem, SortOrder};
    use crate::server::services::{field_service as fs, record_service as rs, table_service as ts, view_service};

    fn names(c: &rusqlite::Connection, t: &crate::models::TableDto) -> Vec<String> {
        rs::list_records(c, &t.id, 0, 20, None).unwrap().iter().map(|r| r.cells[&t.fields[0].id].as_text().to_string()).collect()
    }

    #[test]
    fn grouping_orders_by_group_first_empties_first_and_validates() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let ch = |n: &str| Choice { id: String::new(), name: n.into(), color: "blue".into() };
        let stage = fs::create_field(&mut c, &t.id, Some("Stage".into()), T::SingleSelect, Some(O::Select { choices: vec![ch("Open"), ch("Won")] })).unwrap();
        let long = fs::create_field(&mut c, &t.id, Some("Notes".into()), T::LongText, None).unwrap();
        let recs: Vec<String> = rs::list_records(&c, &t.id, 0, 10, None).unwrap().into_iter().map(|r| r.id).collect();
        let (open, won) = (stage.choices()[0].id.clone(), stage.choices()[1].id.clone());
        // a: Won, b: (none), c: Open
        for (r, n, s) in [(&recs[0], "a", Some(&won)), (&recs[1], "b", None), (&recs[2], "c", Some(&open))] {
            rs::update_cell(&c, &t.id, r, &t.fields[0].id, V::Text(n.into())).unwrap();
            if let Some(s) = s {
                rs::update_cell(&c, &t.id, r, &stage.id, V::Select(vec![s.clone()])).unwrap();
            }
        }
        let view = view_service::default_view(&c, &t.id).unwrap().id;
        let group = |f: &str, order| GroupItem { field_id: f.into(), order };
        view_service::set_group(&c, &view, vec![group(&stage.id, SortOrder::Asc)]).unwrap();
        assert_eq!(names(&c, &t), ["b", "c", "a"]); // empty first, then Open, then Won (choice order)
        view_service::set_group(&c, &view, vec![group(&stage.id, SortOrder::Desc)]).unwrap();
        assert_eq!(names(&c, &t), ["b", "a", "c"]);
        assert_eq!(view_service::default_view(&c, &t.id).unwrap().group.len(), 1); // saved with the view

        // The group comes before the view's own sort.
        view_service::set_sort(&c, &view, vec![group(&t.fields[0].id, SortOrder::Desc)]).unwrap();
        view_service::set_group(&c, &view, vec![group(&stage.id, SortOrder::Asc)]).unwrap();
        assert_eq!(names(&c, &t), ["b", "c", "a"]);

        // Validation: duplicates, too many, not groupable, unknown field.
        assert!(view_service::set_group(&c, &view, vec![group(&stage.id, SortOrder::Asc), group(&stage.id, SortOrder::Asc)]).is_err());
        assert!(view_service::set_group(&c, &view, vec![group(&long.id, SortOrder::Asc)]).is_err());
        assert!(view_service::set_group(&c, &view, vec![group("fldNope", SortOrder::Asc)]).is_err());
        let many: Vec<GroupItem> = (0..4).map(|i| group(&format!("f{i}"), SortOrder::Asc)).collect();
        assert!(view_service::set_group(&c, &view, many).is_err());

        // A field going away, or becoming something that can't group, leaves the grouping.
        fs::update_field(&mut c, &stage.id, None, Some(T::LongText), None).unwrap();
        assert!(view_service::default_view(&c, &t.id).unwrap().group.is_empty());
        view_service::set_group(&c, &view, vec![group(&t.fields[0].id, SortOrder::Asc)]).unwrap();
        let extra = fs::create_field(&mut c, &t.id, None, T::Number, None).unwrap();
        view_service::set_group(&c, &view, vec![group(&extra.id, SortOrder::Asc)]).unwrap();
        crate::server::services::trash_service::trash_field(&mut c, &extra.id).unwrap();
        assert!(view_service::default_view(&c, &t.id).unwrap().group.iter().all(|g| g.field_id != extra.id));
    }

    #[test]
    fn a_record_can_start_with_the_groups_values() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let n = fs::create_field(&mut c, &t.id, Some("N".into()), T::Number, None).unwrap();
        let r = rs::create_record_with(&mut c, &t.id, vec![(n.id.clone(), V::Number(4.0))]).unwrap();
        assert_eq!(r.cells[&n.id], V::Number(4.0));
        // All or nothing: a bad value leaves no record behind.
        let before = rs::list_records(&c, &t.id, 0, 20, None).unwrap().len();
        assert!(rs::create_record_with(&mut c, &t.id, vec![(n.id.clone(), V::Text("x".into()))]).is_err());
        assert_eq!(rs::list_records(&c, &t.id, 0, 20, None).unwrap().len(), before);
    }
}

mod view_options {
    use super::setup;
    use crate::models::{RowHeight, ViewOptions};
    use crate::server::services::{table_service as ts, view_service};

    #[test]
    fn defaults_round_trip_and_clamp() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let view = view_service::default_view(&c, &t.id).unwrap();
        // A view that never had options: short rows, only the primary field frozen.
        assert_eq!(view.options, ViewOptions { row_height: RowHeight::Short, frozen_count: 1, stack_field_id: None, date_field_id: None });
        let v = view_service::set_options(&c, &view.id, ViewOptions { row_height: RowHeight::Tall, frozen_count: 3, stack_field_id: None, date_field_id: None }).unwrap();
        assert_eq!((v.options.row_height, v.options.frozen_count), (RowHeight::Tall, 3));
        assert_eq!(view_service::default_view(&c, &t.id).unwrap().options, v.options); // saved
        let v = view_service::set_options(&c, &view.id, ViewOptions { row_height: RowHeight::Short, frozen_count: 0, stack_field_id: None, date_field_id: None }).unwrap();
        assert_eq!(v.options.frozen_count, 1);
        let v = view_service::set_options(&c, &view.id, ViewOptions { row_height: RowHeight::ExtraTall, frozen_count: 99, stack_field_id: None, date_field_id: None }).unwrap();
        assert_eq!(v.options.frozen_count, crate::models::MAX_FROZEN);
        // Saving a filter or sort leaves them alone.
        view_service::set_sort(&c, &view.id, vec![]).unwrap();
        assert_eq!(view_service::default_view(&c, &t.id).unwrap().options.row_height, RowHeight::ExtraTall);
        assert_eq!(RowHeight::ALL.map(RowHeight::px), [36, 56, 84, 108]);
    }
}

mod many_views {
    use super::setup;
    use crate::models::{
        CellValue as V, Conjunction, FieldType as T, FilterCondition, FilterGroup, FilterItem, FilterOperator, ViewType,
    };
    use crate::server::services::{field_service as fs, record_service as rs, table_service as ts, view_service as vs};

    fn names(c: &rusqlite::Connection, t: &str, v: &str, f: &str) -> Vec<String> {
        rs::list_records_in(c, t, v, 0, 50, None, "").unwrap().iter().map(|r| r.cells[f].as_text().to_string()).collect()
    }

    #[test]
    fn create_rename_duplicate_move_delete() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let first = vs::list_views(&c, &t.id).unwrap();
        assert_eq!(first.len(), 1);
        let v2 = vs::create_view(&c, &t.id, None, ViewType::Grid).unwrap();
        let v3 = vs::create_view(&c, &t.id, Some("Mine".into()), ViewType::Grid).unwrap();
        assert_eq!((first[0].name.as_str(), v2.name.as_str()), ("Grid view", "Grid view 2"));
        let order = |c: &rusqlite::Connection| vs::list_views(c, &t.id).unwrap().into_iter().map(|v| v.name).collect::<Vec<_>>();
        assert_eq!(order(&c), ["Grid view", "Grid view 2", "Mine"]);

        assert_eq!(vs::rename_view(&c, &v2.id, "  All deals ").unwrap().name, "All deals");
        assert!(vs::rename_view(&c, &v2.id, " ").is_err());
        // A copy keeps the settings and lands right after the original.
        vs::set_sort(&c, &v2.id, vec![crate::models::SortItem { field_id: t.fields[0].id.clone(), order: crate::models::SortOrder::Desc }]).unwrap();
        let copy = vs::duplicate_view(&c, &v2.id).unwrap();
        assert_eq!(copy.name, "All deals copy");
        assert_eq!(copy.sort.len(), 1);
        assert_eq!(order(&c), ["Grid view", "All deals", "All deals copy", "Mine"]);
        // Reorder: "Mine" to the front, then the first to the end.
        vs::move_view(&c, &v3.id, Some(&first[0].id)).unwrap();
        assert_eq!(order(&c), ["Mine", "Grid view", "All deals", "All deals copy"]);
        vs::move_view(&c, &first[0].id, None).unwrap();
        assert_eq!(order(&c), ["Mine", "All deals", "All deals copy", "Grid view"]);

        for v in [&copy.id, &v3.id, &v2.id] {
            vs::delete_view(&c, v).unwrap();
        }
        assert!(vs::delete_view(&c, &first[0].id).is_err()); // the last one stays
        assert_eq!(order(&c), ["Grid view"]);
    }

    #[test]
    fn each_view_lists_records_with_its_own_filter_and_the_last_visited_opens() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let name = t.fields[0].id.clone();
        let recs = rs::list_records(&c, &t.id, 0, 10, None).unwrap();
        for (r, n) in recs.iter().zip(["ann", "bob", "cy"]) {
            rs::update_cell(&c, &t.id, &r.id, &name, V::Text(n.into())).unwrap();
        }
        let all = vs::list_views(&c, &t.id).unwrap()[0].id.clone();
        let only_b = vs::create_view(&c, &t.id, None, ViewType::Grid).unwrap().id;
        let cond = FilterCondition { field_id: name.clone(), operator: FilterOperator::Contains, value: Some("b".into()) };
        vs::set_filter(&c, &only_b, Some(FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
        assert_eq!(names(&c, &t.id, &all, &name), ["ann", "bob", "cy"]);
        assert_eq!(names(&c, &t.id, &only_b, &name), ["bob"]);
        // A view of another table is refused.
        let other = ts::create_table(&mut c, &base, None, None).unwrap();
        assert!(rs::list_records_in(&c, &other.id, &only_b, 0, 10, None, "").is_err());

        assert_eq!(vs::last_view(&c, &t.id).unwrap().id, all); // nothing visited: the first
        vs::visit_view(&c, &only_b).unwrap();
        assert_eq!(vs::last_view(&c, &t.id).unwrap().id, only_b);
        vs::delete_view(&c, &only_b).unwrap();
        assert_eq!(vs::last_view(&c, &t.id).unwrap().id, all); // a deleted one isn't returned
    }

    #[test]
    fn field_changes_clean_every_view_and_a_copied_table_copies_them_all() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let n = fs::create_field(&mut c, &t.id, Some("N".into()), T::Number, None).unwrap();
        let v1 = vs::list_views(&c, &t.id).unwrap()[0].id.clone();
        let v2 = vs::create_view(&c, &t.id, None, ViewType::Grid).unwrap().id;
        for v in [&v1, &v2] {
            vs::set_sort(&c, v, vec![crate::models::SortItem { field_id: n.id.clone(), order: crate::models::SortOrder::Asc }]).unwrap();
        }
        // Copying the table keeps both views, pointing at the new field.
        let copy = ts::duplicate_table(&mut c, &t.id, false).unwrap();
        let copied = vs::list_views(&c, &copy.id).unwrap();
        assert_eq!(copied.len(), 2);
        let new_n = copy.fields.iter().find(|f| f.name == "N").unwrap().id.clone();
        for v in &copied {
            assert_eq!(vs::get_view(&c, &v.id).unwrap().sort[0].field_id, new_n);
        }
        // Deleting a field leaves neither original view sorting by it.
        crate::server::services::trash_service::trash_field(&mut c, &n.id).unwrap();
        for v in [&v1, &v2] {
            assert!(vs::get_view(&c, v).unwrap().sort.is_empty());
        }
    }
}

mod kanban {
    use super::setup;
    use crate::models::{Choice, FieldOptions as O, FieldType as T, ViewOptions, ViewType};
    use crate::server::services::{field_service as fs, table_service as ts, trash_service, view_service as vs};

    #[test]
    fn a_board_is_stacked_by_a_single_select() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        // No select yet: the board starts without a stack field.
        let empty = vs::create_view(&c, &t.id, None, ViewType::Kanban).unwrap();
        assert_eq!((empty.name.as_str(), empty.view_type, empty.options.stack_field_id.clone()), ("Kanban view", ViewType::Kanban, None));
        let ch = |n: &str| Choice { id: String::new(), name: n.into(), color: "blue".into() };
        let stage = fs::create_field(&mut c, &t.id, Some("Stage".into()), T::SingleSelect, Some(O::Select { choices: vec![ch("Open"), ch("Won")] })).unwrap();
        let tags = fs::create_field(&mut c, &t.id, Some("Tags".into()), T::MultipleSelect, None).unwrap();
        let board = vs::create_view(&c, &t.id, None, ViewType::Kanban).unwrap();
        assert_eq!(board.name, "Kanban view 2");
        assert_eq!(board.options.stack_field_id.as_deref(), Some(stage.id.as_str())); // the first single select

        // Only a single select can stack; a copy of the view keeps its stack field.
        let bad = ViewOptions { stack_field_id: Some(tags.id.clone()), ..board.options.clone() };
        assert!(vs::set_options(&c, &board.id, bad).is_err());
        let bad = ViewOptions { stack_field_id: Some(t.fields[0].id.clone()), ..board.options.clone() };
        assert!(vs::set_options(&c, &board.id, bad).is_err());
        let copy = vs::duplicate_view(&c, &board.id).unwrap();
        assert_eq!(copy.options.stack_field_id, board.options.stack_field_id);

        // A table copy remaps the stack field to the copy's own.
        let table_copy = ts::duplicate_table(&mut c, &t.id, false).unwrap();
        let new_stage = table_copy.fields.iter().find(|f| f.name == "Stage").unwrap().id.clone();
        let copied: Vec<_> = vs::list_views(&c, &table_copy.id).unwrap();
        let kanban = copied.iter().filter(|v| v.view_type == ViewType::Kanban).map(|v| vs::get_view(&c, &v.id).unwrap()).collect::<Vec<_>>();
        assert!(kanban.iter().any(|v| v.options.stack_field_id.as_deref() == Some(new_stage.as_str())));

        // Changing the field's type, or deleting it, leaves the board without a stack field.
        fs::update_field(&mut c, &stage.id, None, Some(T::SingleLineText), None).unwrap();
        assert_eq!(vs::get_view(&c, &board.id).unwrap().options.stack_field_id, None);
        assert_eq!(vs::get_view(&c, &copy.id).unwrap().options.stack_field_id, None);
        let again = fs::create_field(&mut c, &t.id, Some("Phase".into()), T::SingleSelect, None).unwrap();
        vs::set_options(&c, &board.id, ViewOptions { stack_field_id: Some(again.id.clone()), ..Default::default() }).unwrap();
        trash_service::trash_field(&mut c, &again.id).unwrap();
        assert_eq!(vs::get_view(&c, &board.id).unwrap().options.stack_field_id, None);
    }
}

mod calendar {
    use super::setup;
    use crate::models::{CellValue as V, Conjunction, FieldOptions as O, FieldType as T, FilterCondition, FilterGroup, FilterItem, FilterOperator, ViewOptions, ViewType};
    use crate::server::services::{field_service as fs, record_service as rs, table_service as ts, trash_service, view_service as vs};

    #[test]
    fn a_calendar_is_placed_by_a_date_and_reads_a_range() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        // No date field: the calendar falls back to the created time.
        let created = fs::create_field(&mut c, &t.id, Some("Created".into()), T::CreatedTime, None).unwrap();
        let first = vs::create_view(&c, &t.id, None, ViewType::Calendar).unwrap();
        assert_eq!((first.name.as_str(), first.options.date_field_id.as_deref()), ("Calendar view", Some(created.id.as_str())));
        let due = fs::create_field(&mut c, &t.id, Some("Due".into()), T::Date, Some(O::Date { include_time: true, highlight_overdue: false })).unwrap();
        let cal = vs::create_view(&c, &t.id, None, ViewType::Calendar).unwrap();
        assert_eq!(cal.options.date_field_id.as_deref(), Some(due.id.as_str())); // a movable date wins
        let bad = ViewOptions { date_field_id: Some(t.fields[0].id.clone()), ..cal.options.clone() };
        assert!(vs::set_options(&c, &cal.id, bad).is_err());

        // Three records: Jan 5 (with a time), Feb 1, and no date.
        let recs: Vec<String> = rs::list_records(&c, &t.id, 0, 10, None).unwrap().into_iter().map(|r| r.id).collect();
        rs::update_cell(&c, &t.id, &recs[0], &due.id, V::Date("2027-01-05T10:30".into())).unwrap();
        rs::update_cell(&c, &t.id, &recs[1], &due.id, V::Date("2027-02-01".into())).unwrap();
        let ids = |from: Option<&str>, to: Option<&str>| {
            let range = from.map(String::from).zip(to.map(String::from));
            rs::list_records_by_date(&c, &t.id, &cal.id, &due.id, range, None, "").unwrap().into_iter().map(|r| r.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(Some("2027-01-05"), Some("2027-01-31")), [recs[0].clone()]); // datetimes compare by day
        assert_eq!(ids(Some("2027-01-06"), Some("2027-02-01")), [recs[1].clone()]);
        assert_eq!(ids(None, None), [recs[2].clone()]);
        assert!(rs::list_records_by_date(&c, &t.id, &cal.id, &due.id, Some(("2027-01-01".into(), "2027-03-31".into())), None, "").is_err());
        assert!(rs::list_records_by_date(&c, &t.id, &cal.id, &due.id, Some(("2027-02-01".into(), "2027-01-01".into())), None, "").is_err());
        assert!(rs::list_records_by_date(&c, &t.id, &cal.id, &t.fields[0].id, None, None, "").is_err());

        // The view's own filter still applies.
        let cond = FilterCondition { field_id: due.id.clone(), operator: FilterOperator::IsAfter, value: Some("2027-01-10".into()) };
        vs::set_filter(&c, &cal.id, Some(FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
        assert_eq!(ids(Some("2027-01-01"), Some("2027-02-28")), [recs[1].clone()]);

        // Retyping or deleting the date field leaves the calendar without one.
        fs::update_field(&mut c, &due.id, None, Some(T::SingleLineText), None).unwrap();
        assert_eq!(vs::get_view(&c, &cal.id).unwrap().options.date_field_id, None);
        trash_service::trash_field(&mut c, &created.id).unwrap();
        assert_eq!(vs::get_view(&c, &first.id).unwrap().options.date_field_id, None);
    }
}

mod entries {
    use super::setup;
    use crate::models::{EntryKind, TableDto};
    use crate::server::services::{entry_service as es, record_service as rs, table_service as ts, trash_service as tr};
    use rusqlite::Connection;

    fn fx() -> (Connection, TableDto, String) {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let r = rs::list_records(&c, &t.id, 0, 5, None).unwrap()[0].id.clone();
        (c, t, r)
    }

    fn add(c: &Connection, t: &TableDto, r: &str, kind: EntryKind, body: &str, when: Option<&str>) -> crate::models::EntryDto {
        es::add_entry(c, &t.id, r, kind, None, body.into(), when.map(String::from)).unwrap()
    }

    #[test]
    fn entries_are_ordered_by_when_they_happened_and_can_change() {
        let (c, t, r) = fx();
        let call = add(&c, &t, &r, EntryKind::Call, "Intro call", Some("2024-03-01T10:00"));
        let now = add(&c, &t, &r, EntryKind::Note, "Sent the quote", None); // now
        let old = es::add_entry(&c, &t.id, &r, EntryKind::Meeting, Some(" Kickoff ".into()), "On site".into(), Some("2024-01-15T09:30".into())).unwrap();
        assert_eq!(old.title.as_deref(), Some("Kickoff"));
        let all = es::list_entries(&c, &t.id, &r, &EntryKind::ACTIVITY).unwrap();
        assert_eq!(all.iter().map(|e| e.id.clone()).collect::<Vec<_>>(), [now.id.clone(), call.id.clone(), old.id.clone()]);
        assert!(!all[0].edited);

        let edited = es::edit_entry(&c, &call.id, None, "Intro call, 20 min".into(), "2024-03-02T11:00".into()).unwrap();
        assert!(edited.edited);
        assert_eq!((edited.body.as_str(), edited.occurred_time.as_str()), ("Intro call, 20 min", "2024-03-02T11:00"));
        es::delete_entry(&c, &now.id).unwrap();
        assert_eq!(es::list_entries(&c, &t.id, &r, &EntryKind::ACTIVITY).unwrap().len(), 2);
        // A comment isn't part of the activity list.
        add(&c, &t, &r, EntryKind::Comment, "remember", None);
        assert_eq!(es::list_entries(&c, &t.id, &r, &EntryKind::ACTIVITY).unwrap().len(), 2);
        assert_eq!(rs::get_record(&c, &t.id, &r).unwrap().entry_count, 2);
    }

    #[test]
    fn validation() {
        let (c, t, r) = fx();
        let bad = |body: &str, when: Option<&str>| es::add_entry(&c, &t.id, &r, EntryKind::Note, None, body.into(), when.map(String::from)).is_err();
        assert!(bad("   ", None));
        assert!(bad("x", Some("tomorrow")));
        assert!(bad(&"x".repeat(100_001), None));
        assert!(!bad("planned for next week", Some("2099-01-01T09:00"))); // the future is fine
        assert!(es::add_entry(&c, &t.id, "recNope", EntryKind::Note, None, "x".into(), None).is_err());
        assert!(es::edit_entry(&c, "entNope", None, "x".into(), "2024-01-01T00:00".into()).is_err());
    }

    #[test]
    fn they_follow_the_record_into_the_trash_and_out_for_good() {
        let (mut c, t, r) = fx();
        let e = add(&c, &t, &r, EntryKind::Note, "keep", None);
        let batch = tr::trash_records(&mut c, &t.id, vec![r.clone()]).unwrap().batch_id;
        // In the trash: no timeline, and the entry can't be changed.
        assert!(es::list_entries(&c, &t.id, &r, &EntryKind::ACTIVITY).is_err());
        assert!(es::delete_entry(&c, &e.id).is_err());
        tr::restore_batch(&mut c, &batch).unwrap();
        assert_eq!(es::list_entries(&c, &t.id, &r, &EntryKind::ACTIVITY).unwrap().len(), 1);
        // Deleted for good: gone with the record; and with the whole table.
        let batch = tr::trash_records(&mut c, &t.id, vec![r.clone()]).unwrap().batch_id;
        tr::purge_batch(&mut c, &batch).unwrap();
        let left: i64 = c.query_row("SELECT COUNT(*) FROM record_entry", [], |x| x.get(0)).unwrap();
        assert_eq!(left, 0);
        let r2 = rs::list_records(&c, &t.id, 0, 5, None).unwrap()[0].id.clone();
        add(&c, &t, &r2, EntryKind::Call, "x", None);
        let tb = tr::trash_table(&mut c, &t.id).unwrap().batch_id;
        tr::purge_batch(&mut c, &tb).unwrap();
        let left: i64 = c.query_row("SELECT COUNT(*) FROM record_entry", [], |x| x.get(0)).unwrap();
        assert_eq!(left, 0);
    }
}

mod relative_dates {
    use super::setup;
    use crate::models::{CellValue as V, Conjunction, FieldType, FilterCondition, FilterGroup, FilterItem, FilterOperator as Op};
    use crate::server::services::{field_service as fs, record_service as rs, table_service as ts, view_service as vs};

    // 2024-03-13 is a Wednesday: its week runs 03-11 to 03-17.
    const TODAY: &str = "2024-03-13";

    #[test]
    fn operators_follow_the_given_today() {
        let (mut c, base) = setup();
        let t = ts::create_table(&mut c, &base, None, None).unwrap();
        let f = fs::create_field(&mut c, &t.id, None, FieldType::Date, None).unwrap();
        let view = vs::default_view(&c, &t.id).unwrap().id;
        let dates = ["2024-03-06", "2024-03-10", "2024-03-11", "2024-03-13T23:30", "2024-03-17", "2024-03-18", "2024-03-31", "2024-04-01"];
        while rs::list_records(&c, &t.id, 0, 50, None).unwrap().len() < dates.len() + 1 {
            rs::create_record(&mut c, &t.id).unwrap();
        }
        let ids: Vec<String> = rs::list_records(&c, &t.id, 0, 50, None).unwrap().into_iter().map(|r| r.id).collect();
        for (id, d) in ids.iter().zip(dates) {
            rs::update_cell(&c, &t.id, id, &f.id, V::Date(d.into())).unwrap(); // the last row stays empty
        }
        let found = |c: &rusqlite::Connection, op: Op, v: Option<&str>, today: &str| -> Vec<String> {
            let cond = FilterCondition { field_id: f.id.clone(), operator: op, value: v.map(Into::into) };
            vs::set_filter(c, &view, Some(FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
            let mut got: Vec<String> = rs::list_records_in(c, &t.id, &view, 0, 50, None, today)
                .unwrap()
                .iter()
                .map(|r| match &r.cells[&f.id] { V::Date(d) => d.clone(), _ => "-".into() })
                .collect();
            got.sort();
            got
        };
        assert_eq!(found(&c, Op::IsToday, None, TODAY), ["2024-03-13T23:30"]); // the time of day doesn't matter
        assert_eq!(found(&c, Op::IsBeforeToday, None, TODAY), ["2024-03-06", "2024-03-10", "2024-03-11"]); // empty is not overdue
        assert_eq!(found(&c, Op::IsAfterToday, None, TODAY), ["2024-03-17", "2024-03-18", "2024-03-31", "2024-04-01"]);
        assert_eq!(found(&c, Op::IsWithinDays, Some("5"), TODAY), ["2024-03-13T23:30", "2024-03-17", "2024-03-18"]);
        assert_eq!(found(&c, Op::IsInLastDays, Some("3"), TODAY), ["2024-03-10", "2024-03-11", "2024-03-13T23:30"]);
        assert_eq!(found(&c, Op::IsThisWeek, None, TODAY), ["2024-03-11", "2024-03-13T23:30", "2024-03-17"]);
        assert_eq!(found(&c, Op::IsThisMonth, None, TODAY).len(), 7);
        // The same data tomorrow: yesterday's "today" is now overdue; a Sunday's week ends that day.
        assert_eq!(found(&c, Op::IsBeforeToday, None, "2024-03-14").len(), 4);
        assert_eq!(found(&c, Op::IsThisWeek, None, "2024-03-17"), ["2024-03-11", "2024-03-13T23:30", "2024-03-17"]);
        assert_eq!(found(&c, Op::IsThisMonth, None, "2024-04-20"), ["2024-04-01"]);
        // Unfinished conditions filter nothing: no today, or no number of days.
        assert_eq!(found(&c, Op::IsToday, None, "").len(), 9);
        assert_eq!(found(&c, Op::IsWithinDays, Some("x"), TODAY).len(), 9);
        assert!(rs::list_records_in(&c, &t.id, &view, 0, 10, None, "yesterday").is_err());
        // Only date fields offer them.
        assert!(Op::for_type(FieldType::Date).contains(&Op::IsThisWeek));
        assert!(!Op::for_type(FieldType::SingleLineText).contains(&Op::IsToday));
        assert!(!Op::IsToday.needs_value() && Op::IsWithinDays.needs_value() && Op::IsWithinDays.takes_days());
    }
}
