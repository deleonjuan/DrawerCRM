use dioxus::prelude::*;

use super::cell::save_cell;
use crate::models::{CellValue, FieldDto, FieldType};
use crate::modules::tables::hooks::use_table_state;

/// What the editor shows for a stored value (dates are trimmed to what the input can hold).
fn editable(field: &FieldDto, v: &CellValue) -> String {
    match v {
        CellValue::Number(n) => n.to_string(),
        CellValue::Date(s) => s.chars().take(if field.include_time() { 16 } else { 10 }).collect(),
        v => v.as_text().to_string(),
    }
}

/// Text-like cell: single and long text, number, currency, date, email, phone, URL. Saves on
/// Enter or when the cell loses focus; a failed save puts the last saved text back and shows the
/// error. Numbers show formatted (symbol, precision) until focused.
#[component]
pub fn TextCell(table_id: String, record_id: String, field: FieldDto, value: CellValue) -> Element {
    let state = use_table_state();
    let mut draft = use_signal(|| editable(&field, &value));
    let mut saved = use_signal(|| editable(&field, &value));
    let mut stored = use_signal(|| value.clone());
    let mut focused = use_signal(|| false);
    let ft = field.field_type;

    let commit = use_callback({
        let field = field.clone();
        move |_: ()| {
            let text = draft();
            if text == saved() {
                return;
            }
            let new = if text.trim().is_empty() {
                CellValue::Null
            } else if ft.is_numeric() {
                match text.trim().parse::<f64>() {
                    Ok(n) => CellValue::Number(n),
                    Err(_) => {
                        draft.set(saved());
                        return state.report(ServerFnError::new("That isn't a number"));
                    }
                }
            } else if ft == FieldType::Date {
                CellValue::Date(text)
            } else {
                CellValue::Text(text)
            };
            let (table_id, record_id, field_id, field) = (table_id.clone(), record_id.clone(), field.id.clone(), field.clone());
            state.spawn(async move {
                match save_cell(state, table_id, record_id, field_id, new).await {
                    Some(s) => {
                        let t = editable(&field, &s);
                        saved.set(t.clone());
                        draft.set(t);
                        stored.set(s);
                    }
                    None => draft.set(saved()),
                }
            });
        }
    });

    let shown = match (stored().as_number(), focused()) {
        (Some(n), false) if ft != FieldType::Rating => field.format_number(n),
        _ => draft(),
    };
    let input_type = match ft {
        FieldType::Date if field.include_time() => "datetime-local",
        FieldType::Date => "date",
        _ => "text",
    };
    let on_key = move |e: Event<KeyboardData>| match e.key() {
        Key::Enter if ft != FieldType::LongText => commit.call(()),
        Key::Escape => draft.set(saved()),
        _ => {}
    };
    // Only http(s) URLs are ever stored (the server checks), so the link can't run script.
    let link = match (ft, saved()) {
        (_, s) if s.is_empty() => None,
        (FieldType::Email, s) => Some(format!("mailto:{s}")),
        (FieldType::Phone, s) => Some(format!("tel:{}", s.replace(' ', ""))),
        (FieldType::Url, s) => Some(s),
        _ => None,
    };

    rsx! {
        div { class: "grid-cell-wrap",
            if ft == FieldType::LongText {
                // ponytail: an inline textarea; swap for a popover editor if rows should stay one line.
                textarea {
                    class: "grid-cell grid-cell-long",
                    value: "{draft}",
                    oninput: move |e| draft.set(e.value()),
                    onfocus: move |_| focused.set(true),
                    onblur: move |_| {
                        focused.set(false);
                        commit.call(());
                    },
                    onkeydown: on_key,
                }
            } else {
                input {
                    class: "grid-cell",
                    r#type: input_type,
                    inputmode: if ft.is_numeric() { "decimal" },
                    value: "{shown}",
                    oninput: move |e| draft.set(e.value()),
                    onfocus: move |_| focused.set(true),
                    onblur: move |_| {
                        focused.set(false);
                        commit.call(());
                    },
                    onkeydown: on_key,
                }
            }
            if let Some(href) = link {
                a { class: "grid-link", href, target: "_blank", rel: "noopener noreferrer", title: "Open", "↗" }
            }
        }
    }
}
