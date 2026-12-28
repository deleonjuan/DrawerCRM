use dioxus::prelude::*;

use super::filter_draft::FilterDraft;
use crate::models::{FilterCondition, FilterOperator};
use crate::modules::tables::helpers::{field_type_glyph, filter_tree};

/// One condition: [field] [operator] [value] [delete].
#[component]
pub fn FilterConditionRow(path: Vec<usize>, index: usize, condition: FilterCondition) -> Element {
    let fd = use_context::<FilterDraft>();
    let fields = fd.state.data.read().as_ref().map(|d| d.table.fields.clone()).unwrap_or_default();
    let field_type = fields.iter().find(|f| f.id == condition.field_id).map(|f| f.field_type);
    let operators = field_type.map(FilterOperator::for_type).unwrap_or(&[]);
    let value = condition.value.clone().unwrap_or_default();
    let (p_field, p_op, p_input, p_blur, p_key, p_del) =
        (path.clone(), path.clone(), path.clone(), path.clone(), path.clone(), path);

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
                            // Keep the operator if the new field's type supports it.
                            if !new_type.is_some_and(|t| FilterOperator::for_type(t).contains(&c.operator)) {
                                c.operator = FilterOperator::Is;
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
                                if !op.needs_value() {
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
                input {
                    class: "tb-input tb-grow",
                    placeholder: "Enter a value",
                    aria_label: "Value",
                    value: "{value}",
                    oninput: move |e| {
                        let p = p_input.clone();
                        let v = e.value();
                        fd.edit(false, |g| {
                            if let Some(c) = filter_tree::condition_mut(g, &p, index) {
                                c.value = (!v.is_empty()).then_some(v);
                            }
                        });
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
