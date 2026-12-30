use dioxus::prelude::*;

use super::filter_draft::FilterDraft;
use crate::models::{FieldDto, FieldType, FilterCondition, FilterOperator};
use crate::modules::tables::queries::list_link_candidates;
use crate::modules::tables::helpers::{field_type_glyph, filter_tree};

fn set_value(fd: FilterDraft, path: &[usize], index: usize, v: String, save: bool) {
    fd.edit(save, |g| {
        if let Some(c) = filter_tree::condition_mut(g, path, index) {
            c.value = (!v.is_empty()).then_some(v);
        }
    });
}

/// Value of a link field's "has any of": records of the linked table, as checkboxes.
#[component]
fn LinkValue(field: FieldDto, condition: FilterCondition, path: Vec<usize>, index: usize) -> Element {
    let fd = use_context::<FilterDraft>();
    let id = field.id.clone();
    let candidates = use_resource(move || list_link_candidates(id.clone(), String::new(), 0, 50));
    let picked: Vec<String> = condition.value.unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(Into::into).collect();
    let list = candidates.read().as_ref().and_then(|r| r.as_ref().ok()).cloned().unwrap_or_default();
    rsx! {
        div { class: "tb-grow tb-checks",
            for c in list {
                label { key: "{c.id}", class: "af-check",
                    input {
                        r#type: "checkbox",
                        checked: picked.contains(&c.id),
                        onchange: {
                            let (path, picked, id) = (path.clone(), picked.clone(), c.id.clone());
                            move |e: Event<FormData>| {
                                let mut next: Vec<String> = picked.iter().filter(|p| **p != id).cloned().collect();
                                if e.checked() {
                                    next.push(id.clone());
                                }
                                set_value(fd, &path, index, next.join(","), true);
                            }
                        },
                    }
                    if c.title.is_empty() { "Untitled" } else { "{c.title}" }
                }
            }
        }
    }
}

/// Value of a select field's condition: one choice in a dropdown, or several as checkboxes.
#[component]
fn SelectValue(field: FieldDto, condition: FilterCondition, path: Vec<usize>, index: usize) -> Element {
    let fd = use_context::<FilterDraft>();
    let value = condition.value.clone().unwrap_or_default();
    if !condition.operator.takes_many() {
        return rsx! {
            select {
                class: "tb-select tb-grow",
                aria_label: "Value",
                onchange: move |e| set_value(fd, &path, index, e.value(), true),
                option { value: "", selected: value.is_empty(), disabled: true, "Choose…" }
                for c in field.choices().iter().cloned() {
                    option { key: "{c.id}", value: "{c.id}", selected: c.id == value, "{c.name}" }
                }
            }
        };
    }
    let picked: Vec<String> = value.split(',').filter(|s| !s.is_empty()).map(Into::into).collect();
    rsx! {
        div { class: "tb-grow tb-checks",
            for c in field.choices().iter().cloned() {
                label { key: "{c.id}", class: "af-check",
                    input {
                        r#type: "checkbox",
                        checked: picked.contains(&c.id),
                        onchange: {
                            let (path, picked, id) = (path.clone(), picked.clone(), c.id.clone());
                            move |e: Event<FormData>| {
                                let mut next: Vec<String> = picked.iter().filter(|p| **p != id).cloned().collect();
                                if e.checked() {
                                    next.push(id.clone());
                                }
                                set_value(fd, &path, index, next.join(","), true);
                            }
                        },
                    }
                    span { class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                }
            }
        }
    }
}

/// One condition: [field] [operator] [value] [delete].
#[component]
pub fn FilterConditionRow(path: Vec<usize>, index: usize, condition: FilterCondition) -> Element {
    let fd = use_context::<FilterDraft>();
    let fields = fd.state.data.read().as_ref().map(|d| d.table.fields.clone()).unwrap_or_default();
    let field = fields.iter().find(|f| f.id == condition.field_id).cloned();
    let field_type = field.as_ref().map(|f| f.field_type);
    let operators = field_type.map(FilterOperator::for_type).unwrap_or(&[]);
    let value = condition.value.clone().unwrap_or_default();
    let condition_many = condition.operator.takes_many();
    let (p_field, p_op, p_input, p_blur, p_key, p_del) =
        (path.clone(), path.clone(), path.clone(), path.clone(), path.clone(), path);
    let p_pick = p_input.to_vec();

    rsx! {
        div { class: "tb-condition",
            select {
                class: "tb-select tb-grow",
                aria_label: "Field",
                onchange: move |e| {
                    let id = e.value();
                    let new_type = fields.iter().find(|f| f.id == id).map(|f| f.field_type);
                    let p = p_field.clone();
                    fd.edit(true, |g| {
                        if let Some(c) = filter_tree::condition_mut(g, &p, index) {
                            c.field_id = id;
                            // A value only makes sense for the type it was typed for.
                            if new_type != field_type {
                                c.value = None;
                            }
                            // Keep the operator if the new field's type supports it.
                            if !new_type.is_some_and(|t| FilterOperator::for_type(t).contains(&c.operator)) {
                                c.operator = new_type.map_or(FilterOperator::Is, |t| FilterOperator::for_type(t)[0]);
                                if !c.operator.needs_value() {
                                    c.value = None;
                                }
                            }
                        }
                    });
                },
                if field_type.is_none() {
                    option { value: "", selected: true, disabled: true, "Deleted field" }
                }
                for f in fd.state.data.read().as_ref().map(|d| d.table.fields.clone()).unwrap_or_default() {
                    option { key: "{f.id}", value: "{f.id}", selected: f.id == condition.field_id,
                        "{field_type_glyph(f.field_type)}  {f.name}"
                    }
                }
            }
            select {
                class: "tb-select",
                aria_label: "Condition",
                onchange: move |e| {
                    if let Some(op) = FilterOperator::parse(&e.value()) {
                        let p = p_op.clone();
                        fd.edit(true, |g| {
                            if let Some(c) = filter_tree::condition_mut(g, &p, index) {
                                c.operator = op;
                                // Single-value and list operators don't share a value.
                                if !op.needs_value() || op.takes_many() != condition_many {
                                    c.value = None;
                                }
                            }
                        });
                    }
                },
                for op in operators.iter().copied() {
                    option { value: op.as_str(), selected: op == condition.operator, "{op.label()}" }
                }
            }
            if condition.operator.needs_value() {
                if let Some(f) = field.clone().filter(|f| f.field_type == FieldType::Link && condition.operator.takes_many()) {
                    LinkValue { field: f, condition: condition.clone(), path: p_pick.clone(), index }
                } else if let Some(f) = field.clone().filter(|f| f.field_type.is_select()) {
                    SelectValue { field: f, condition: condition.clone(), path: p_pick.clone(), index }
                } else if field_type.is_some_and(|t| t.is_numeric() || t == FieldType::Rollup || t.is_date()) {
                    input {
                        class: "tb-input tb-grow",
                        r#type: if field_type.is_some_and(|t| t.is_date()) && !condition.operator.takes_days() { "date" } else { "number" },
                        min: if condition.operator.takes_days() { "0" },
                        step: "any",
                        aria_label: "Value",
                        value: "{value}",
                        onchange: move |e| set_value(fd, &p_input, index, e.value(), true),
                    }
                } else {
                    input {
                        class: "tb-input tb-grow",
                        placeholder: "Enter a value",
                        aria_label: "Value",
                        value: "{value}",
                        oninput: {
                            let p = p_input.clone();
                            move |e| set_value(fd, &p, index, e.value(), false)
                        },
                        onblur: move |_| {
                            let p = p_blur.clone();
                            fd.edit(true, |_| drop(p));
                        },
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                let p = p_key.clone();
                                fd.edit(true, |_| drop(p));
                            }
                        },
                    }
                }
            } else {
                span { class: "tb-grow" }
            }
            button {
                class: "tb-icon-btn",
                title: "Delete condition",
                aria_label: "Delete condition",
                onclick: move |_| {
                    let p = p_del.clone();
                    fd.edit(true, |g| filter_tree::remove(g, &p, index));
                },
                icons::Trash2 { class: "tb-svg".to_string() }
            }
        }
    }
}
