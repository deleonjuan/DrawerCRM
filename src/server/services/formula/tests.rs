use rusqlite::Connection;

use crate::models::{CellValue as V, Choice, FieldDto, FieldOptions as O, FieldType as T, FilterCondition, FilterGroup, FilterItem, FilterOperator, ResultType, SortItem, SortOrder, TableDto};
use crate::server::db;
use crate::server::services::{base_service, field_service, record_service, space_service, table_service, view_service};

struct Fx {
    c: Connection,
    t: TableDto,
    price: FieldDto,
    stage: FieldDto,
}

/// Name, Price, Qty, Stage (select), Done, Day: rows (Ann, 10, 3, Won, ✓, 2024-03-01) (Bob, 4, 2, Lost, -, 2024-03-10) (Cy, blank…).
fn fx() -> Fx {
    let mut c = db::open(":memory:").unwrap();
    let space = space_service::create_space(&c, None).unwrap();
    let base = base_service::create_base(&c, &space.id, None).unwrap().id;
    let t = table_service::create_table(&mut c, &base, None, Some("Deals".into())).unwrap();
    let mut mk = |n: &str, ft, o| field_service::create_field(&mut c, &t.id, Some(n.into()), ft, o).unwrap();
    let price = mk("Price", T::Number, None);
    let qty = mk("Qty", T::Number, None);
    let ch = |n: &str| Choice { id: String::new(), name: n.into(), color: "blue".into() };
    let stage = mk("Stage", T::SingleSelect, Some(O::Select { choices: vec![ch("Won"), ch("Lost")] }));
    let done = mk("Done", T::Checkbox, None);
    let day = mk("Day", T::Date, None);
    let recs: Vec<String> = record_service::list_records(&c, &t.id, 0, 10, None).unwrap().into_iter().map(|r| r.id).collect();
    let id = |i: usize| stage.choices()[i].id.clone();
    let rows = [("Ann", 10.0, 3.0, 0, true, "2024-03-01"), ("Bob", 4.0, 2.0, 1, false, "2024-03-10")];
    for (r, (n, p, q, s, d, dy)) in recs.iter().zip(rows) {
        let set = |f: &FieldDto, v: V| {
            record_service::update_cell(&c, &t.id, r, &f.id, v).unwrap();
        };
        set(&t.fields[0], V::Text(n.into()));
        set(&price, V::Number(p));
        set(&qty, V::Number(q));
        set(&stage, V::Select(vec![id(s)]));
        set(&done, V::Bool(d));
        set(&day, V::Date(dy.into()));
    }
    let t = table_service::get_table(&c, &t.id).unwrap();
    Fx { c, t, price, stage }
}

/// Result type and first-record value of `expr`, or the error.
fn eval(f: &Fx, expr: &str) -> Result<(ResultType, V), crate::models::FormulaError> {
    let r = field_service::check_formula(&f.c, &f.t.id, expr).unwrap();
    match r.error {
        Some(e) => Err(e),
        None => Ok((r.result_type.unwrap(), r.preview.unwrap_or(V::Null))),
    }
}

fn add(f: &mut Fx, name: &str, expr: &str) -> FieldDto {
    let o = O::Formula { expression: expr.into(), result_type: ResultType::Text, precision: None };
    field_service::create_field(&mut f.c, &f.t.id, Some(name.into()), T::Formula, Some(o)).unwrap()
}

#[test]
fn functions_and_operators() {
    let f = fx();
    let n = |x| (ResultType::Number, V::Number(x));
    let s = |x: &str| (ResultType::Text, V::Text(x.into()));
    let b = |x| (ResultType::Bool, V::Bool(x));
    for (expr, want) in [
        ("{Price} * {Qty}", n(30.0)),
        ("{Price} / 4", n(2.5)),
        ("7 % 4 + -1", n(2.0)),
        ("1 + 2 * 3", n(7.0)),
        ("{Name} & \"-\" & {Qty}", s("Ann-3")),
        ("IF({Stage} = \"Won\", \"Closed\", \"Open\")", s("Closed")),
        ("IF({Price} > 100, 1)", (ResultType::Number, V::Null)),
        ("SWITCH({Qty}, 1, \"one\", 3, \"three\", \"many\")", s("three")),
        ("AND({Done}, {Price} >= 10)", b(true)),
        ("NOT({Done}) OR {Qty} = 3", b(true)),
        ("IS_ERROR({Price} / 0)", b(true)),
        ("SUM({Price}, {Qty}, 1)", n(14.0)),
        ("AVERAGE({Price}, {Qty})", n(6.5)),
        ("MIN({Price}, {Qty})", n(3.0)),
        ("MAX({Price}, {Qty})", n(10.0)),
        ("ROUND(2.567, 1)", n(2.6)),
        ("CEILING(2.1)", n(3.0)),
        ("FLOOR(-2.1)", n(-3.0)),
        ("ABS(-4)", n(4.0)),
        ("VALUE(\"12.5\")", n(12.5)),
        ("CONCATENATE({Name}, \" \", {Stage})", s("Ann Won")),
        ("LEN({Name})", n(3.0)),
        ("UPPER({Name}) & LOWER(\"X\")", s("ANNx")),
        ("TRIM(\"  a \")", s("a")),
        ("LEFT({Name}, 2) & RIGHT({Name}, 1) & MID({Name}, 2, 1)", s("Annn")),
        ("SUBSTITUTE({Name}, \"n\", \"N\")", s("ANN")),
        ("FIND(\"n\", {Name})", n(2.0)),
        ("YEAR({Day}) * 100 + MONTH({Day})", n(202403.0)),
        ("DAY({Day})", n(1.0)),
        ("DATETIME_DIFF(\"2024-03-10\", {Day}, \"day\")", n(9.0)),
        ("{Day} < \"2024-03-05\"", b(true)),
        ("DATEADD({Day}, 2, \"day\")", (ResultType::Date, V::Date("2024-03-03T00:00:00".into()))),
        ("BLANK()", (ResultType::Text, V::Null)),
        ("\"it's\" & \" \\\"q\\\"\"", s("it's \"q\"")),
    ] {
        assert_eq!(eval(&f, expr), Ok(want), "{expr}");
    }
    let t = eval(&f, "TODAY()").unwrap();
    assert_eq!(t.0, ResultType::Date);
}

#[test]
fn errors_have_positions() {
    let f = fx();
    for (expr, pos) in [
        ("", 0),
        ("{Price} + ", 10),
        ("{Nope} + 1", 0),
        ("{Price} + \"a\"", 10),
        ("1 +* 2", 3),
        ("(1 + 2", 6),
        ("FOO(1)", 0),
        ("IF(1, 2, 3)", 3),
        ("IF(TRUE, 1, \"a\")", 0),
        ("\"abc", 0),
        ("{Stage} > 1", 8),
        ("DATETIME_DIFF({Day}, {Day}, {Qty})", 28),
        ("{Name} # 3", 7),
        ("LEN()", 0),
    ] {
        let e = eval(&f, expr).unwrap_err();
        assert_eq!(e.position, pos, "{expr}: {}", e.message);
    }
    let long = "1+".repeat(300) + "1";
    assert!(eval(&f, &long).is_err()); // more than 500 nodes
    let deep = "(".repeat(100) + "1" + &")".repeat(100);
    assert!(eval(&f, &deep).is_err());
}

#[test]
fn stored_with_ids_survives_rename_and_nesting() {
    let mut f = fx();
    let total = add(&mut f, "Total", "{Price} * {Qty}");
    let Some(O::Formula { expression, result_type, .. }) = &total.options else { panic!() };
    assert!(expression.contains(&f.price.id) && !expression.contains("Price"));
    assert_eq!(*result_type, ResultType::Number);

    // A formula can use another formula; a rename of a referenced field changes nothing.
    let big = add(&mut f, "Big", "IF({Total} > 20, \"big\", \"small\")");
    f.c.execute("UPDATE field SET name = 'Cost' WHERE id = ?1", [&f.price.id]).unwrap();
    let rows = record_service::list_records(&f.c, &f.t.id, 0, 10, None).unwrap();
    assert_eq!(rows[0].cells[&total.id], V::Number(30.0));
    assert_eq!(rows[0].cells[&big.id], V::Text("big".into()));
    assert_eq!(rows[1].cells[&big.id], V::Text("small".into()));
    assert_eq!(rows[2].cells[&total.id], V::Null);

    // Read-only; failing to compile creates nothing.
    assert!(record_service::update_cell(&f.c, &f.t.id, &rows[0].id, &total.id, V::Number(1.0)).is_err());
    let before = table_service::get_table(&f.c, &f.t.id).unwrap().fields.len();
    let bad = O::Formula { expression: "{Cost} +".into(), result_type: ResultType::Number, precision: None };
    assert!(field_service::create_field(&mut f.c, &f.t.id, None, T::Formula, Some(bad)).is_err());
    assert_eq!(table_service::get_table(&f.c, &f.t.id).unwrap().fields.len(), before);

    // Deleting a referenced field flags the formulas, directly and through nesting.
    f.c.execute("DELETE FROM field WHERE id = ?1", [&f.price.id]).unwrap();
    let fields = table_service::get_table(&f.c, &f.t.id).unwrap().fields;
    assert!(fields.iter().find(|x| x.id == total.id).unwrap().has_error);
    assert!(fields.iter().find(|x| x.id == big.id).unwrap().has_error);
}

#[test]
fn cycles_are_rejected() {
    let mut f = fx();
    let a = add(&mut f, "A", "1 + 1");
    let b = add(&mut f, "B", "{A} + 1");
    // Make A point at B behind the service's back: reading must not loop, and both are flagged.
    let loopy = O::Formula { expression: format!("{{{}}} + 1", b.id), result_type: ResultType::Number, precision: None };
    f.c.execute("UPDATE field SET options = ?1 WHERE id = ?2", rusqlite::params![serde_json::to_string(&loopy).unwrap(), a.id]).unwrap();
    let fields = table_service::get_table(&f.c, &f.t.id).unwrap().fields;
    assert!(fields.iter().find(|x| x.id == a.id).unwrap().has_error);
    assert!(fields.iter().find(|x| x.id == b.id).unwrap().has_error);
    assert!(record_service::list_records(&f.c, &f.t.id, 0, 10, None).is_ok());
}

#[test]
fn filter_and_sort_on_formulas() {
    let mut f = fx();
    let total = add(&mut f, "Total", "{Price} * {Qty}");
    let state = add(&mut f, "State", "IF({Stage} = \"Won\", \"Closed\", \"Open\")");
    let view = view_service::default_view(&f.c, &f.t.id).unwrap().id;
    let names = |f: &Fx| -> Vec<String> {
        record_service::list_records(&f.c, &f.t.id, 0, 10, None).unwrap().iter().map(|r| r.cells[&f.t.fields[0].id].as_text().to_string()).collect()
    };
    let filter = |field: &FieldDto, op, v: &str| {
        let cond = FilterCondition { field_id: field.id.clone(), operator: op, value: Some(v.into()) };
        view_service::set_filter(&f.c, &view, Some(FilterGroup { conjunction: crate::models::Conjunction::And, items: vec![FilterItem::Condition(cond)] })).unwrap();
    };
    filter(&total, FilterOperator::Gt, "10");
    assert_eq!(names(&f), ["Ann"]);
    filter(&state, FilterOperator::Is, "open");
    assert_eq!(names(&f), ["Bob", ""]); // a blank Stage isn't "Won"
    view_service::set_filter(&f.c, &view, None).unwrap();
    view_service::set_sort(&f.c, &view, vec![SortItem { field_id: total.id.clone(), order: SortOrder::Desc }]).unwrap();
    assert_eq!(&names(&f)[..2], ["Ann", "Bob"]);
    let _ = &f.stage;
}
