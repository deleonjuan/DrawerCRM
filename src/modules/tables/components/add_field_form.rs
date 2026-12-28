use dioxus::prelude::*;

use crate::components::button::{Button, ButtonVariant};
use crate::models::{Choice, FieldDto, FieldOptions, FieldType, Relationship, CHOICE_COLORS, MAX_PRECISION, MAX_RATING};
use crate::modules::layout::use_drawer;
use crate::modules::tables::helpers::{field_type_glyph, field_type_label};
use crate::modules::tables::queries::{create_field, get_table, list_base_tables};

/// Body of the "Add field" drawer: name, type and that type's options. Save creates the column.
#[component]
pub fn AddFieldForm(table_id: String, base_id: String, on_created: Callback<FieldDto>) -> Element {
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
    let tables = use_resource(move || list_base_tables(base_id.clone()));
    // The table being linked to (the first one until the user picks), and its fields for the label.
    let chosen = move || {
        Some(foreign()).filter(|f| !f.is_empty()).or_else(|| {
            tables.read().as_ref().and_then(|r| r.as_ref().ok()).and_then(|t| t.first().map(|t| t.id.clone()))
        })
    };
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
                        precision.set(if t == FieldType::Currency { 2 } else { 0 });
                    }
                },
                for t in FieldType::ALL {
                    option { key: "{t.as_str()}", value: t.as_str(), selected: t == ft(),
                        "{field_type_glyph(t)}  {field_type_label(t)}"
                    }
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
