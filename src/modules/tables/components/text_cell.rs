use dioxus::prelude::*;

use crate::models::CellValue;
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::update_cell;

/// Single-line text cell. Saves on Enter or when the cell loses focus; a failed save puts the
/// last saved text back and shows the error.
#[component]
pub fn TextCell(table_id: String, record_id: String, field_id: String, value: String) -> Element {
    let state = use_table_state();
    let mut draft = use_signal(|| value.clone());
    let mut saved = use_signal(|| value.clone());

    let commit = use_callback(move |_: ()| {
        let text = draft();
        if text == saved() {
            return;
        }
        let (table_id, record_id, field_id) = (table_id.clone(), record_id.clone(), field_id.clone());
        state.spawn(async move {
            match update_cell(table_id, record_id.clone(), field_id.clone(), CellValue::Text(text)).await {
                Ok(stored) => {
                    let s = stored.as_text().to_string();
                    saved.set(s.clone());
                    draft.set(s);
                    state.set_cell(&record_id, &field_id, stored);
                }
                Err(e) => {
                    draft.set(saved());
                    state.report(e);
                }
            }
        });
    });

    rsx! {
        input {
            class: "grid-cell",
            value: "{draft}",
            oninput: move |e| draft.set(e.value()),
            onblur: move |_| commit.call(()),
            onkeydown: move |e| match e.key() {
                Key::Enter => commit.call(()),
                Key::Escape => draft.set(saved()),
                _ => {}
            },
        }
    }
}
