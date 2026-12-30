use dioxus::prelude::*;

use crate::components::icon_button::IconButton;
use crate::components::popover::Popover;
use crate::models::{CellEdit, CellValue, FieldType};
use crate::modules::tables::hooks::{use_table_state, Action, TableState};
use crate::modules::tables::queries::update_cells;

/// Tags for the ticked records: one list per multiple select of the table. Clicking a tag adds it
/// to every selected record, or removes it when they all have it already. Each click is one undo step.
#[component]
pub fn BulkTagMenu(table_id: String, ids: Vec<String>) -> Element {
    let state = use_table_state();
    let mut open = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let data = state.data.read().clone();
    let Some(data) = data else { return rsx! {} };
    let tag_fields: Vec<_> = data.table.fields.iter().filter(|f| f.field_type == FieldType::MultipleSelect).cloned().collect();
    let records: Vec<_> = data.records.iter().filter(|r| ids.contains(&r.id)).cloned().collect();
    let n = records.len();
    let has = move |field_id: &str, choice_id: &str| {
        records.iter().filter(|r| r.cells.get(field_id).is_some_and(|v| v.as_select().iter().any(|c| c == choice_id))).count()
    };

    let label = if tag_fields.is_empty() { "Tag selected records (add a multiple select field first)".to_string() } else { "Tag selected records".to_string() };
    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: "tg-choices",
            trigger: rsx! {
                IconButton {
                    icon: rsx! { icons::Tag { class: "icon-svg".to_string() } },
                    label,
                    disabled: n == 0 || tag_fields.is_empty() || busy(),
                    onclick: move |_| open.toggle(),
                }
            },
            for f in tag_fields.iter().cloned() {
                p { key: "{f.id}", class: "tg-choices-empty", "{f.name}" }
                if f.choices().is_empty() {
                    p { class: "tg-choices-empty", "No tags yet" }
                }
                for c in f.choices().iter().cloned() {
                    {
                        let count = has(&f.id, &c.id);
                        let all = n > 0 && count == n;
                        let (table_id, field_id, choice_id) = (table_id.clone(), f.id.clone(), c.id.clone());
                        let ids = ids.clone();
                        rsx! {
                            button {
                                key: "{f.id}-{c.id}",
                                class: "tb-option",
                                title: if all { "Remove from all {n}" } else { "Add to all {n}" },
                                disabled: busy(),
                                onclick: move |_| {
                                    let edits = toggle_edits(state, &ids, &field_id, &choice_id, !all);
                                    if edits.is_empty() {
                                        return;
                                    }
                                    busy.set(true);
                                    let t = table_id.clone();
                                    state.spawn(async move {
                                        match update_cells(t, edits).await {
                                            Ok(changes) => {
                                                for ch in &changes {
                                                    state.set_cell(&ch.record_id, &ch.field_id, ch.after.clone());
                                                }
                                                state.record(Action::Cells(changes));
                                            }
                                            Err(e) => state.report(e),
                                        }
                                        busy.set(false);
                                    });
                                },
                                input { r#type: "checkbox", checked: all, tabindex: "-1" }
                                span { class: "tg-chip tg-chip-{c.color}", "{c.name}" }
                                span { class: "af-usage", "{count}/{n}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The cell edits that add (or remove) `choice_id` on the selected records that need it.
fn toggle_edits(state: TableState, ids: &[String], field_id: &str, choice_id: &str, add: bool) -> Vec<CellEdit> {
    let data = state.data.peek();
    let Some(d) = data.as_ref() else { return Vec::new() };
    d.records
        .iter()
        .filter(|r| ids.contains(&r.id))
        .filter_map(|r| {
            let mut v = r.cells.get(field_id).map(|v| v.as_select().to_vec()).unwrap_or_default();
            let had = v.iter().any(|c| c == choice_id);
            match (add, had) {
                (true, false) => v.push(choice_id.to_string()),
                (false, true) => v.retain(|c| c != choice_id),
                _ => return None,
            }
            let value = if v.is_empty() { CellValue::Null } else { CellValue::Select(v) };
            Some(CellEdit { record_id: r.id.clone(), field_id: field_id.to_string(), value })
        })
        .collect()
}
