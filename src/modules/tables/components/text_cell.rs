use dioxus::prelude::*;

use super::cell::save_cell;
use super::grid_cursor::{EditStart, Move};
use crate::models::{CellValue, FieldDto, FieldType};
use crate::modules::tables::hooks::use_table_state;
use crate::utils::today::TODAY;

/// What the editor starts with for a stored value (dates are trimmed to what the input can hold).
fn editable(field: &FieldDto, v: &CellValue) -> String {
    match v {
        CellValue::Number(n) => n.to_string(),
        CellValue::Date(s) => s.chars().take(if field.include_time() { 16 } else { 10 }).collect(),
        v => v.as_text().to_string(),
    }
}

/// What the cell shows when it isn't being edited: numbers formatted (symbol, precision).
fn shown(field: &FieldDto, v: &CellValue) -> String {
    match v.as_number() {
        Some(n) if field.field_type != FieldType::Rating => field.format_number(n),
        _ => editable(field, v),
    }
}

/// Text-like cell: single and long text, number, currency, date, email, phone, URL. At rest it is
/// plain text; the input exists only while the cell is being edited (see `TextEditor`). A failed
/// save leaves the stored value on show and reports the error.
#[component]
pub fn TextCell(
    table_id: String,
    record_id: String,
    field: FieldDto,
    value: CellValue,
    editing: bool,
    start: EditStart,
    on_done: EventHandler<Move>,
    /// In the record panel: the editor is always there and doesn't grab the focus.
    #[props(default)] form: bool,
) -> Element {
    let state = use_table_state();
    let ft = field.field_type;

    let commit = {
        let (field, value) = (field.clone(), value.clone());
        move |text: String, mv: Move| {
            if text != editable(&field, &value) {
                let new = if text.trim().is_empty() {
                    Some(CellValue::Null)
                } else if ft.is_numeric() {
                    match text.trim().parse::<f64>() {
                        Ok(n) => Some(CellValue::Number(n)),
                        Err(_) => {
                            state.report(ServerFnError::new("That isn't a number"));
                            None
                        }
                    }
                } else if ft == FieldType::Date {
                    Some(CellValue::Date(text))
                } else {
                    Some(CellValue::Text(text))
                };
                if let Some(new) = new {
                    let (t, r, f) = (table_id.clone(), record_id.clone(), field.id.clone());
                    state.spawn(async move {
                        save_cell(state, t, r, f, new).await;
                    });
                }
            }
            on_done.call(mv);
        }
    };

    if editing {
        // A date input can't take a typed letter, so a date always starts with its own text.
        let initial = match (&start, ft) {
            (EditStart::Replace(c), t) if t != FieldType::Date => c.clone(),
            _ => editable(&field, &value),
        };
        return rsx! {
            TextEditor { field, initial, autofocus: !form, on_commit: move |(text, mv)| commit(text, mv), on_cancel: move |_| on_done.call(Move::Stay) }
        };
    }

    // Only http(s) URLs are ever stored (the server checks), so the link can't run script.
    let text = editable(&field, &value);
    let link = match (ft, text.is_empty()) {
        (_, true) => None,
        (FieldType::Email, _) => Some(format!("mailto:{text}")),
        (FieldType::Phone, _) => Some(format!("tel:{}", text.replace(' ', ""))),
        (FieldType::Url, _) => Some(text.clone()),
        _ => None,
    };
    // A date before the user's today (see `TODAY`); ISO text compares by day.
    let overdue = field.highlight_overdue() && text.get(..10).is_some_and(|d| !TODAY().is_empty() && d < TODAY().as_str());
    rsx! {
        div { class: "grid-cell-wrap",
            div { class: if overdue { "grid-cell grid-cell-display grid-cell-overdue" } else { "grid-cell grid-cell-display" }, "{shown(&field, &value)}" }
            if let Some(href) = link {
                a { class: "grid-link", href, target: "_blank", rel: "noopener noreferrer", title: "Open", "↗" }
            }
        }
    }
}

/// The input of a cell being edited. Enter saves and moves down, Tab saves and moves right,
/// Escape cancels, and leaving it saves without moving the cursor.
#[component]
fn TextEditor(field: FieldDto, initial: String, autofocus: bool, on_commit: EventHandler<(String, Move)>, on_cancel: EventHandler) -> Element {
    let mut draft = use_signal(|| initial.clone());
    let mut done = use_signal(|| false);
    let ft = field.field_type;
    let long = ft == FieldType::LongText;
    let input_type = match ft {
        FieldType::Date if field.include_time() => "datetime-local",
        FieldType::Date => "date",
        _ => "text",
    };

    let mut finish = move |mv: Move| {
        if !done() {
            done.set(true);
            on_commit.call((draft(), mv));
        }
    };
    let on_key = move |e: Event<KeyboardData>| {
        let m = e.modifiers();
        match e.key() {
            // In a long text Enter is a new line; Cmd/Ctrl+Enter saves.
            Key::Enter if !long || m.meta() || m.ctrl() => {
                e.prevent_default();
                finish(Move::Down);
            }
            Key::Tab => {
                e.prevent_default();
                finish(if m.shift() { Move::Left } else { Move::Right });
            }
            Key::Escape => {
                e.prevent_default();
                if !done() {
                    done.set(true);
                    on_cancel.call(());
                }
            }
            _ => {}
        }
        e.stop_propagation(); // the grid's own keys are off while editing
    };

    rsx! {
        div { class: "grid-cell-wrap",
            if long {
                textarea {
                    class: "grid-cell grid-cell-long",
                    value: "{draft}",
                    onmounted: move |e| async move {
                        if autofocus {
                            let _ = e.set_focus(true).await;
                        }
                    },
                    // Typing again after a save (the form keeps the editor) can be saved again.
                    oninput: move |e| {
                        done.set(false);
                        draft.set(e.value());
                    },
                    onblur: move |_| finish(Move::Blur),
                    onkeydown: on_key,
                }
            } else {
                input {
                    class: "grid-cell",
                    r#type: input_type,
                    inputmode: if ft.is_numeric() { "decimal" },
                    value: "{draft}",
                    onmounted: move |e| async move {
                        if autofocus {
                            let _ = e.set_focus(true).await;
                        }
                    },
                    // Typing again after a save (the form keeps the editor) can be saved again.
                    oninput: move |e| {
                        done.set(false);
                        draft.set(e.value());
                    },
                    onblur: move |_| finish(Move::Blur),
                    onkeydown: on_key,
                }
            }
        }
    }
}
