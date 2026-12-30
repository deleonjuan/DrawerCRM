use dioxus::prelude::*;

use crate::components::button::{Button, ButtonVariant};
use crate::components::popover::Popover;
use crate::models::{Choice, FieldChangePreview, FieldDto, FieldOptions, FieldType, Relationship, RollupExpr, choice_color, CHOICE_COLORS, MAX_PRECISION, MAX_RATING};
use crate::modules::layout::use_drawer;
use crate::modules::tables::helpers::{field_type_glyph, field_type_label};
use crate::modules::tables::queries::{choice_usage, create_field, get_table, list_base_tables, preview_field_change, update_field};

/// Value of the "Tags" entry in the type list (not a field type of its own).
const TAGS_PRESET: &str = "tags";

/// Body of the field drawer: name, type and that type's options. Save creates the column, or with
/// `edit` changes that field (`on_created` gets the saved field either way). Changing the type
/// first asks how many values can't be converted.
#[component]
pub fn AddFieldForm(
    table_id: String,
    base_id: String,
    fields: Vec<FieldDto>,
    on_created: Callback<FieldDto>,
    #[props(default)] edit: Option<FieldDto>,
) -> Element {
    let drawer = use_drawer();
    let o = edit.as_ref().and_then(|f| f.options.clone());
    // Links, computed and auto fields can only be renamed.
    let locked = edit.as_ref().is_some_and(|f| !f.field_type.is_plain());
    let is_primary = edit.as_ref().is_some_and(|f| f.is_primary);
    let mut name = use_signal(|| edit.as_ref().map(|f| f.name.clone()).unwrap_or_default());
    let mut ft = use_signal(|| edit.as_ref().map_or(FieldType::SingleLineText, |f| f.field_type));
    let mut precision = use_signal(|| match &o {
        Some(FieldOptions::Number { precision, .. } | FieldOptions::Currency { precision, .. }) => *precision,
        _ => 0u8,
    });
    let mut percent = use_signal(|| matches!(&o, Some(FieldOptions::Number { percent: true, .. })));
    let mut symbol = use_signal(|| match &o {
        Some(FieldOptions::Currency { symbol, .. }) => symbol.clone(),
        _ => "$".to_string(),
    });
    let mut include_time = use_signal(|| matches!(&o, Some(FieldOptions::Date { include_time: true, .. })));
    let mut overdue = use_signal(|| matches!(&o, Some(FieldOptions::Date { highlight_overdue: true, .. })));
    let mut max = use_signal(|| match &o {
        Some(FieldOptions::Rating { max }) => *max,
        _ => 5u8,
    });
    let mut choices = use_signal(|| match &o {
        Some(FieldOptions::Select { choices }) => choices.clone(),
        _ => Vec::<Choice>::new(),
    });
    // "Tags" in the type list: a multiple select with a ready name.
    let mut tags_preset = use_signal(|| false);
    // Which choice row has its colour palette open.
    let mut color_for = use_signal(|| None::<usize>);
    // Records using each existing choice (editing a select only).
    let usage_field = edit.as_ref().filter(|f| f.field_type.is_select()).map(|f| f.id.clone());
    let usage = use_resource(move || {
        let id = usage_field.clone();
        async move {
            match id {
                Some(id) => choice_usage(id).await.unwrap_or_default(),
                None => Vec::new(),
            }
        }
    });
    let used = move |choice_id: &str| usage.read().as_ref().and_then(|u| u.iter().find(|(id, _)| id == choice_id).map(|(_, n)| *n));
    let mut pending = use_signal(|| None::<FieldChangePreview>);
    let original_type = edit.as_ref().map(|f| f.field_type);
    let editing = edit.is_some();
    let edit_for_save = edit.clone();
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut foreign = use_signal(String::new);
    let mut multiple = use_signal(|| true);
    let mut symmetric = use_signal(|| true);
    let mut title_field = use_signal(String::new);
    let mut link_field = use_signal(String::new);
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
    let foreign_table = use_resource(move || async move {
        match chosen() {
            Some(id) => get_table(id).await.ok(),
            None => None,
        }
    });

    let save = use_callback(move |confirmed: bool| {
        let t = ft();
        let options = if locked { None } else { match t {
            FieldType::Number => Some(FieldOptions::Number { precision: precision(), percent: percent() }),
            FieldType::Currency => Some(FieldOptions::Currency { symbol: symbol(), precision: precision() }),
            FieldType::Date => Some(FieldOptions::Date { include_time: include_time(), highlight_overdue: overdue() }),
            FieldType::Rating => Some(FieldOptions::Rating { max: max() }),
            FieldType::SingleSelect | FieldType::MultipleSelect => Some(FieldOptions::Select {
                choices: choices(),
            }),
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
        } };
        let n = name().trim().to_string();
        let name_opt = (!n.is_empty()).then_some(n);
        let table_id = table_id.clone();
        busy.set(true);
        error.set(None);
        let mut finish = move |r: Result<FieldDto, ServerFnError>| match r {
            Ok(f) => {
                on_created.call(f);
                drawer.close();
            }
            Err(e) => {
                error.set(Some(e.to_string()));
                busy.set(false);
            }
        };
        if let Some(orig) = edit_for_save.clone() {
            let id = orig.id.clone();
            let new_type = (t != orig.field_type).then_some(t);
            spawn(async move {
                if locked {
                    return finish(update_field(id, name_opt, None, None).await);
                }
                if !confirmed {
                    match preview_field_change(id.clone(), new_type, options.clone()).await {
                        Ok(p) if p.will_lose > 0 => {
                            pending.set(Some(p));
                            busy.set(false);
                            return;
                        }
                        Ok(_) => {}
                        Err(e) => {
                            error.set(Some(e.to_string()));
                            busy.set(false);
                            return;
                        }
                    }
                }
                finish(update_field(id, name_opt, new_type, options).await)
            });
            return;
        }
        spawn(async move { finish(create_field(table_id, name_opt, t, options).await) });
    });

    rsx! {
        div { class: "af",
            label { class: "af-label", "Name" }
            input {
                class: "tb-input",
                placeholder: if editing { "Field name" } else { "Field name (optional)" },
                value: "{name}",
                oninput: move |e| name.set(e.value()),
            }

            if locked {
                p { class: "af-hint", "The type and options of this field can't be changed. Delete it and add a new one to change them." }
            }
            if !locked {
            label { class: "af-label", "Type" }
            select {
                class: "tb-select",
                aria_label: "Type",
                onchange: move |e| {
                    let v = e.value();
                    tags_preset.set(v == TAGS_PRESET);
                    if v == TAGS_PRESET && name.peek().trim().is_empty() {
                        name.set("Tags".into());
                    }
                    let parsed = if v == TAGS_PRESET { Some(FieldType::MultipleSelect) } else { FieldType::parse(&v) };
                    if let Some(t) = parsed {
                        pending.set(None);
                        ft.set(t);
                        precision.set(if matches!(t, FieldType::Currency | FieldType::Rollup) { 2 } else { 0 });
                        target.set(String::new());
                    }
                },
                for t in FieldType::ALL.into_iter().filter(|t| !editing || (t.is_plain() && !(is_primary && *t == FieldType::MultipleSelect))) {
                    option {
                        key: "{t.as_str()}",
                        value: t.as_str(),
                        selected: t == ft() && !tags_preset(),
                        disabled: t.is_computed() && link_fields.is_empty(),
                        "{field_type_glyph(t)}  {field_type_label(t)}"
                        if t.is_computed() && link_fields.is_empty() {
                            " (add a link field first)"
                        }
                    }
                    if t == FieldType::MultipleSelect && !editing {
                        option { key: "{TAGS_PRESET}", value: TAGS_PRESET, selected: tags_preset(), "{field_type_glyph(t)}  Tags" }
                    }
                }
            }

            if ft().is_computed() {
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
                label { class: "af-check",
                    input { r#type: "checkbox", checked: overdue(), onchange: move |e| overdue.set(e.checked()) }
                    "Show past dates in red"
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
                if editing && original_type.is_some_and(|t| !t.is_select()) && choices().is_empty() {
                    p { class: "af-hint", "Leave empty to create the choices from the values already in this column." }
                }
                for (i, c) in choices().into_iter().enumerate() {
                    div { key: "{i}", class: "tb-condition",
                        Popover {
                            open: color_for() == Some(i),
                            on_close: move |_| color_for.set(None),
                            class: "af-palette",
                            trigger: rsx! {
                                button {
                                    class: "af-swatch tg-chip-{c.color}",
                                    aria_label: "Colour of {c.name}",
                                    title: "Colour",
                                    onclick: move |_| color_for.set(if color_for() == Some(i) { None } else { Some(i) }),
                                }
                            },
                            for color in CHOICE_COLORS {
                                button {
                                    key: "{color}",
                                    class: if color == c.color { "af-swatch tg-chip-{color} is-current" } else { "af-swatch tg-chip-{color}" },
                                    aria_label: "{color}",
                                    title: "{color}",
                                    onclick: move |_| {
                                        choices.write()[i].color = color.to_string();
                                        color_for.set(None);
                                    },
                                }
                            }
                        }
                        input {
                            class: "tb-input tb-grow",
                            placeholder: "Choice name",
                            value: "{c.name}",
                            oninput: move |e| choices.write()[i].name = e.value(),
                        }
                        if let Some(n) = used(&c.id) {
                            span { class: "af-usage", title: "Records using it", "{n}" }
                        }
                        button {
                            class: "tb-icon-btn",
                            aria_label: "Move up",
                            disabled: i == 0,
                            onclick: move |_| choices.write().swap(i - 1, i),
                            icons::ArrowUp { class: "tb-svg".to_string() }
                        }
                        button {
                            class: "tb-icon-btn",
                            aria_label: "Move down",
                            disabled: i + 1 == choices.read().len(),
                            onclick: move |_| choices.write().swap(i, i + 1),
                            icons::ArrowDown { class: "tb-svg".to_string() }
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
                    onclick: move |_| {
                        let color = choice_color(choices.read().len());
                        choices.write().push(Choice { id: String::new(), name: String::new(), color });
                    },
                    "Add choice"
                }
            }

            }
            if let Some(p) = pending() {
                div { class: "af-warn", role: "alert",
                    "{p.will_lose} value(s) can't be converted and will be emptied"
                    if !p.sample.is_empty() {
                        " (for example: {p.sample.join(\", \")})"
                    }
                    "."
                    div { class: "af-actions",
                        Button { variant: ButtonVariant::Ghost, onclick: move |_| pending.set(None), "Back" }
                        Button { onclick: move |_| save.call(true), "Convert anyway" }
                    }
                }
            }
            if let Some(e) = error() {
                p { class: "af-error", role: "alert", "{e}" }
            }
            div { class: "af-actions",
                Button { variant: ButtonVariant::Ghost, onclick: move |_| drawer.close(), "Cancel" }
                Button { disabled: busy() || pending().is_some(), onclick: move |_| save.call(false), "Save" }
            }
        }
    }
}
