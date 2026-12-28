use dioxus::prelude::*;

use crate::components::button::{Button, ButtonVariant};
use crate::models::{Choice, FieldDto, FieldOptions, FieldType, Relationship, ResultType, RollupExpr, CHOICE_COLORS, MAX_PRECISION, MAX_RATING};
use crate::modules::layout::use_drawer;
use crate::modules::tables::helpers::{field_type_glyph, field_type_label};
use crate::modules::tables::queries::{check_formula, create_field, get_table, list_base_tables};

/// Formula functions with a one-line help each, for the "Insert function" list.
const FUNCTIONS: &[(&str, &str)] = &[
    ("IF", "IF(condition, then, else)"),
    ("SWITCH", "SWITCH(value, match1, result1, …, default)"),
    ("AND", "AND(a, b, …)"),
    ("OR", "OR(a, b, …)"),
    ("NOT", "NOT(a)"),
    ("BLANK", "BLANK() — an empty value"),
    ("IS_ERROR", "IS_ERROR(x) — true when x couldn't be calculated"),
    ("SUM", "SUM(a, b, …)"),
    ("AVERAGE", "AVERAGE(a, b, …)"),
    ("MIN", "MIN(a, b, …)"),
    ("MAX", "MAX(a, b, …)"),
    ("ROUND", "ROUND(x, places)"),
    ("CEILING", "CEILING(x)"),
    ("FLOOR", "FLOOR(x)"),
    ("ABS", "ABS(x)"),
    ("VALUE", "VALUE(text) — text to number"),
    ("CONCATENATE", "CONCATENATE(a, b, …)"),
    ("LEN", "LEN(text)"),
    ("UPPER", "UPPER(text)"),
    ("LOWER", "LOWER(text)"),
    ("TRIM", "TRIM(text)"),
    ("LEFT", "LEFT(text, count)"),
    ("RIGHT", "RIGHT(text, count)"),
    ("MID", "MID(text, start, count)"),
    ("SUBSTITUTE", "SUBSTITUTE(text, old, new)"),
    ("FIND", "FIND(needle, text) — position, 0 if missing"),
    ("TODAY", "TODAY()"),
    ("NOW", "NOW()"),
    ("YEAR", "YEAR(date)"),
    ("MONTH", "MONTH(date)"),
    ("DAY", "DAY(date)"),
    ("DATETIME_DIFF", "DATETIME_DIFF(date1, date2, \"day\")"),
    ("DATEADD", "DATEADD(date, count, \"day\")"),
];

/// Body of the "Add field" drawer: name, type and that type's options. Save creates the column.
#[component]
pub fn AddFieldForm(table_id: String, base_id: String, fields: Vec<FieldDto>, on_created: Callback<FieldDto>) -> Element {
    let drawer = use_drawer();
    let mut name = use_signal(String::new);
    let mut ft = use_signal(|| FieldType::SingleLineText);
    let mut precision = use_signal(|| 0u8);
    let mut percent = use_signal(|| false);
    let mut symbol = use_signal(|| "$".to_string());
    let mut include_time = use_signal(|| false);
    let mut max = use_signal(|| 5u8);
    let mut choices = use_signal(Vec::<String>::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut foreign = use_signal(String::new);
    let mut multiple = use_signal(|| true);
    let mut symmetric = use_signal(|| true);
    let mut title_field = use_signal(String::new);
    let mut link_field = use_signal(String::new);
    let mut expression = use_signal(String::new);
    let mut formula_places = use_signal(String::new);
    let mut target = use_signal(String::new);
    let mut expr = use_signal(|| RollupExpr::Sum);
    let link_fields: Vec<FieldDto> = fields.iter().filter(|f| f.field_type == FieldType::Link).cloned().collect();
    let tables = use_resource(move || list_base_tables(base_id.clone()));
    // The table being linked to (the first one until the user picks), and its fields for the label.
    let chosen = move || {
        Some(foreign()).filter(|f| !f.is_empty()).or_else(|| {
            tables.read().as_ref().and_then(|r| r.as_ref().ok()).and_then(|t| t.first().map(|t| t.id.clone()))
        })
    };
    // Lookup and rollup: the link field in use (the first until picked) and the table it points at.
    let links = link_fields.clone();
    let chosen_link = use_memo(move || links.iter().find(|f| f.id == link_field()).or(links.first()).cloned());
    let source_table = use_resource(move || {
        // Read the signal before the future starts, so picking another link field reruns this.
        let foreign = chosen_link().and_then(|f| f.link().map(|(t, _)| t.to_string()));
        async move {
            match foreign {
                Some(id) => get_table(id).await.ok(),
                None => None,
            }
        }
    });
    let table_name = move |id: &str| {
        tables.read().as_ref().and_then(|r| r.as_ref().ok()).and_then(|t| t.iter().find(|t| t.id == id).map(|t| t.name.clone())).unwrap_or_default()
    };
    // Target candidates: stored fields of the linked table that the rollup expression can take.
    let candidates = move || -> Vec<FieldDto> {
        let (t, e) = (ft(), expr());
        source_table
            .read()
            .clone()
            .flatten()
            .map(|t| t.fields)
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f.field_type.has_column() && (t != FieldType::Rollup || e.accepts(f.field_type)))
            .collect()
    };
    let chosen_target = move || {
        let c = candidates();
        c.iter().find(|f| f.id == target()).or(c.first()).map(|f| f.id.clone())
    };
    // Live check of the formula: its type, the first record's value, or what's wrong and where.
    let formula_table = table_id.clone();
    let checked = use_resource(move || {
        let (t, e, on) = (formula_table.clone(), expression(), ft() == FieldType::Formula);
        async move {
            if on && !e.trim().is_empty() { check_formula(t, e).await.ok() } else { None }
        }
    });
    let insertable: Vec<FieldDto> = fields
        .iter()
        .filter(|f| !matches!(f.field_type, FieldType::Link | FieldType::Lookup | FieldType::MultipleSelect))
        .cloned()
        .collect();
    let foreign_table = use_resource(move || async move {
        match chosen() {
            Some(id) => get_table(id).await.ok(),
            None => None,
        }
    });

    let save = move |_| {
        let t = ft();
        let options = match t {
            FieldType::Number => Some(FieldOptions::Number { precision: precision(), percent: percent() }),
            FieldType::Currency => Some(FieldOptions::Currency { symbol: symbol(), precision: precision() }),
            FieldType::Date => Some(FieldOptions::Date { include_time: include_time() }),
            FieldType::Rating => Some(FieldOptions::Rating { max: max() }),
            FieldType::SingleSelect | FieldType::MultipleSelect => Some(FieldOptions::Select {
                choices: choices()
                    .into_iter()
                    .enumerate()
                    .map(|(i, name)| Choice { id: String::new(), name, color: CHOICE_COLORS[i % CHOICE_COLORS.len()].into() })
                    .collect(),
            }),
            FieldType::Formula => {
                if expression().trim().is_empty() {
                    error.set(Some("Write the formula".into()));
                    return;
                }
                Some(FieldOptions::Formula {
                    expression: expression(),
                    result_type: ResultType::Text, // the server works out the real one
                    precision: formula_places().trim().parse().ok(),
                })
            }
            FieldType::Lookup | FieldType::Rollup => {
                let (Some(link), Some(lookup_field_id)) = (chosen_link(), chosen_target()) else {
                    error.set(Some("Choose a link field and a field to show".into()));
                    return;
                };
                Some(if t == FieldType::Lookup {
                    FieldOptions::Lookup { link_field_id: link.id, lookup_field_id }
                } else {
                    FieldOptions::Rollup { link_field_id: link.id, lookup_field_id, expression: expr(), precision: precision() }
                })
            }
            FieldType::Link => {
                let Some(foreign_table_id) = chosen() else {
                    error.set(Some("Choose the table to link to".into()));
                    return;
                };
                Some(FieldOptions::Link {
                    foreign_table_id,
                    relationship: if multiple() { Relationship::ManyMany } else { Relationship::ManyOne },
                    symmetric_field_id: None,
                    is_one_way: !symmetric(),
                    title_field_id: Some(title_field()).filter(|f| !f.is_empty()),
                })
            }
            _ => None,
        };
        let n = name().trim().to_string();
        let table_id = table_id.clone();
        busy.set(true);
        spawn(async move {
            match create_field(table_id, (!n.is_empty()).then_some(n), t, options).await {
                Ok(f) => {
                    on_created.call(f);
                    drawer.close();
                }
                Err(e) => {
                    error.set(Some(e.to_string()));
                    busy.set(false);
                }
            }
        });
    };

    rsx! {
        div { class: "af",
            label { class: "af-label", "Name" }
            input {
                class: "tb-input",
                placeholder: "Field name (optional)",
                value: "{name}",
                oninput: move |e| name.set(e.value()),
            }

            label { class: "af-label", "Type" }
            select {
                class: "tb-select",
                aria_label: "Type",
                onchange: move |e| {
                    if let Some(t) = FieldType::parse(&e.value()) {
                        ft.set(t);
                        precision.set(if matches!(t, FieldType::Currency | FieldType::Rollup) { 2 } else { 0 });
                        target.set(String::new());
                    }
                },
                for t in FieldType::ALL {
                    option {
                        key: "{t.as_str()}",
                        value: t.as_str(),
                        selected: t == ft(),
                        disabled: matches!(t, FieldType::Lookup | FieldType::Rollup) && link_fields.is_empty(),
                        "{field_type_glyph(t)}  {field_type_label(t)}"
                        if matches!(t, FieldType::Lookup | FieldType::Rollup) && link_fields.is_empty() {
                            " (add a link field first)"
                        }
                    }
                }
            }

            if ft() == FieldType::Formula {
                label { class: "af-label", "Formula" }
                textarea {
                    class: "tb-input af-formula",
                    rows: "5",
                    spellcheck: "false",
                    placeholder: "{{Price}} * {{Qty}}",
                    value: "{expression}",
                    oninput: move |e| expression.set(e.value()),
                }
                select {
                    class: "tb-select",
                    aria_label: "Insert field",
                    onchange: move |e| {
                        let name = e.value();
                        if !name.is_empty() {
                            expression.write().push_str(&format!("{{{name}}}"));
                        }
                    },
                    option { value: "", selected: true, "Insert field…" }
                    for f in insertable.iter().cloned() {
                        option { key: "{f.id}", value: "{f.name}", "{field_type_glyph(f.field_type)}  {f.name}" }
                    }
                }
                select {
                    class: "tb-select",
                    aria_label: "Insert function",
                    onchange: move |e| {
                        let name = e.value();
                        if !name.is_empty() {
                            expression.write().push_str(&format!("{name}("));
                        }
                    },
                    option { value: "", selected: true, "Insert function…" }
                    for (name, help) in FUNCTIONS.iter().copied() {
                        option { key: "{name}", value: "{name}", "{help}" }
                    }
                }
                match checked.read().clone().flatten() {
                    Some(c) => rsx! {
                        if let Some(e) = c.error {
                            p { class: "af-error", role: "alert", "{e.message} (character {e.position + 1})" }
                            pre { class: "af-echo",
                                {
                                    let chars: Vec<char> = expression().chars().collect();
                                    let at = e.position.min(chars.len());
                                    let end = (at..chars.len()).find(|&i| chars[i].is_whitespace()).unwrap_or(chars.len()).max((at + 1).min(chars.len()));
                                    rsx! {
                                        "{chars[..at].iter().collect::<String>()}"
                                        mark { "{chars[at..end].iter().collect::<String>()}" }
                                        "{chars[end..].iter().collect::<String>()}"
                                    }
                                }
                            }
                        } else if let Some(t) = c.result_type {
                            p { class: "af-hint",
                                "Result: {t.label()}"
                                if let Some(v) = c.preview {
                                    " · first record: "
                                    code { "{preview_text(&v)}" }
                                }
                            }
                        }
                    },
                    None => rsx! {},
                }
                label { class: "af-label", "Decimal places (optional)" }
                input {
                    class: "tb-input",
                    r#type: "number",
                    min: "0",
                    max: "{MAX_PRECISION}",
                    placeholder: "as calculated",
                    value: "{formula_places}",
                    oninput: move |e| formula_places.set(e.value()),
                }
                p { class: "af-hint", "A calculation that fails (like dividing by zero) shows as empty." }
            }
            if matches!(ft(), FieldType::Lookup | FieldType::Rollup) {
                label { class: "af-label", "Through link field" }
                select {
                    class: "tb-select",
                    aria_label: "Link field",
                    onchange: move |e| {
                        link_field.set(e.value());
                        target.set(String::new());
                    },
                    for f in link_fields.iter().cloned() {
                        option { key: "{f.id}", value: "{f.id}", selected: Some(f.id.clone()) == chosen_link().map(|l| l.id),
                            "{f.name} → {table_name(f.link().map_or(\"\", |l| l.0))}"
                        }
                    }
                }
                if ft() == FieldType::Rollup {
                    label { class: "af-label", "Calculate" }
                    select {
                        class: "tb-select",
                        aria_label: "Calculation",
                        onchange: move |e| {
                            if let Some(x) = RollupExpr::parse(&e.value()) {
                                expr.set(x);
                                target.set(String::new());
                            }
                        },
                        for x in RollupExpr::ALL {
                            option { key: "{x.as_str()}", value: x.as_str(), selected: x == expr(), "{x.label()}" }
                        }
                    }
                }
                label { class: "af-label", "Field of the linked table" }
                select {
                    class: "tb-select",
                    aria_label: "Field of the linked records",
                    onchange: move |e| target.set(e.value()),
                    for f in candidates() {
                        option { key: "{f.id}", value: "{f.id}", selected: Some(f.id.clone()) == chosen_target(),
                            "{field_type_glyph(f.field_type)}  {f.name}"
                        }
                    }
                }
            }
            if ft() == FieldType::Rollup {
                label { class: "af-label", "Decimal places" }
                input {
                    class: "tb-input",
                    r#type: "number",
                    min: "0",
                    max: "{MAX_PRECISION}",
                    value: "{precision}",
                    oninput: move |e| precision.set(e.value().parse().unwrap_or(0)),
                }
            }
            if matches!(ft(), FieldType::Number | FieldType::Currency) {
                label { class: "af-label", "Decimal places" }
                input {
                    class: "tb-input",
                    r#type: "number",
                    min: "0",
                    max: "{MAX_PRECISION}",
                    value: "{precision}",
                    oninput: move |e| precision.set(e.value().parse().unwrap_or(0)),
                }
            }
            if ft() == FieldType::Number {
                label { class: "af-check",
                    input { r#type: "checkbox", checked: percent(), onchange: move |e| percent.set(e.checked()) }
                    "Show as percent"
                }
            }
            if ft() == FieldType::Currency {
                label { class: "af-label", "Symbol" }
                input {
                    class: "tb-input",
                    maxlength: "5",
                    value: "{symbol}",
                    oninput: move |e| symbol.set(e.value()),
                }
            }
            if ft() == FieldType::Date {
                label { class: "af-check",
                    input { r#type: "checkbox", checked: include_time(), onchange: move |e| include_time.set(e.checked()) }
                    "Include time"
                }
            }
            if ft() == FieldType::Rating {
                label { class: "af-label", "Maximum" }
                input {
                    class: "tb-input",
                    r#type: "number",
                    min: "1",
                    max: "{MAX_RATING}",
                    value: "{max}",
                    oninput: move |e| max.set(e.value().parse().unwrap_or(5)),
                }
            }
            if ft() == FieldType::Link {
                label { class: "af-label", "Link to" }
                select {
                    class: "tb-select",
                    aria_label: "Table to link to",
                    onchange: move |e| {
                        foreign.set(e.value());
                        title_field.set(String::new());
                    },
                    for t in tables.read().as_ref().and_then(|r| r.as_ref().ok()).cloned().unwrap_or_default() {
                        option { key: "{t.id}", value: "{t.id}", selected: t.id == foreign(), "{t.name}" }
                    }
                }
                label { class: "af-label", "Show records by field" }
                select {
                    class: "tb-select",
                    aria_label: "Field shown for linked records",
                    onchange: move |e| title_field.set(e.value()),
                    for f in foreign_table.read().clone().flatten().map(|t| t.fields).unwrap_or_default().into_iter().filter(|f| f.field_type.has_column()) {
                        option { key: "{f.id}", value: if f.is_primary { "" } else { "{f.id}" }, selected: f.id == title_field() || (f.is_primary && title_field().is_empty()),
                            "{field_type_glyph(f.field_type)}  {f.name}"
                        }
                    }
                }
                label { class: "af-check",
                    input { r#type: "checkbox", checked: multiple(), onchange: move |e| multiple.set(e.checked()) }
                    "Allow linking to multiple records"
                }
                label { class: "af-check",
                    input { r#type: "checkbox", checked: symmetric(), onchange: move |e| symmetric.set(e.checked()) }
                    "Create a matching field in the linked table"
                }
            }
            if ft().is_select() {
                label { class: "af-label", "Choices" }
                for (i, c) in choices().into_iter().enumerate() {
                    div { key: "{i}", class: "tb-condition",
                        span { class: "tg-chip tg-chip-{CHOICE_COLORS[i % CHOICE_COLORS.len()]}", "●" }
                        input {
                            class: "tb-input tb-grow",
                            placeholder: "Choice name",
                            value: "{c}",
                            oninput: move |e| choices.write()[i] = e.value(),
                        }
                        button {
                            class: "tb-icon-btn",
                            aria_label: "Remove choice",
                            onclick: move |_| {
                                choices.write().remove(i);
                            },
                            icons::Trash2 { class: "tb-svg".to_string() }
                        }
                    }
                }
                Button {
                    variant: ButtonVariant::Outline,
                    onclick: move |_| choices.write().push(String::new()),
                    "Add choice"
                }
            }

            if let Some(e) = error() {
                p { class: "af-error", role: "alert", "{e}" }
            }
            div { class: "af-actions",
                Button { variant: ButtonVariant::Ghost, onclick: move |_| drawer.close(), "Cancel" }
                Button { disabled: busy(), onclick: save, "Save" }
            }
        }
    }
}

fn preview_text(v: &crate::models::CellValue) -> String {
    use crate::models::CellValue as V;
    match v {
        V::Text(s) | V::Date(s) => s.clone(),
        V::Number(n) => n.to_string(),
        V::Bool(b) => b.to_string(),
        _ => "(empty)".into(),
    }
}
