use dioxus::prelude::*;

use crate::components::button_group::ButtonGroup;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::icon_button::IconButton;
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::{delete_records, duplicate_records};

/// Duplicate and Delete for the records ticked in the grid; both are disabled until one is.
#[component]
pub fn SelectionBar(table_id: String) -> Element {
    let state = use_table_state();
    let mut confirm = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let ids: Vec<String> = (state.selected)().into_iter().collect();
    let n = ids.len();
    let none = n == 0;
    let s = if n == 1 { "" } else { "s" };
    let (dup_table, dup_ids, del_table, del_ids) = (table_id.clone(), ids.clone(), table_id, ids);

    rsx! {
        ButtonGroup { label: "Selected records",
            IconButton {
                icon: rsx! { icons::Copy { class: "icon-svg".to_string() } },
                label: if none { "Duplicate selected records".to_string() } else { format!("Duplicate {n} record{s}") },
                disabled: none || busy(),
                onclick: move |_| {
                    let (t, ids) = (dup_table.clone(), dup_ids.clone());
                    busy.set(true);
                    state.spawn(async move {
                        match duplicate_records(t, ids).await {
                            Ok(_) => {
                                state.set_selection(Default::default());
                                state.reload();
                            }
                            Err(e) => state.report(e),
                        }
                        busy.set(false);
                    });
                },
            }
            IconButton {
                icon: rsx! { icons::Trash2 { class: "icon-svg".to_string() } },
                label: if none { "Delete selected records".to_string() } else { format!("Delete {n} record{s}") },
                disabled: none,
                onclick: move |_| confirm.set(true),
            }
        }
        if confirm() && !none {
            ConfirmDialog {
                title: "Delete records",
                message: format!("Delete {n} record{s}? Links to them are removed too. This can't be undone."),
                confirm_label: "Delete",
                busy: busy(),
                on_close: move |_| confirm.set(false),
                on_confirm: move |_| {
                    let (t, ids) = (del_table.clone(), del_ids.clone());
                    busy.set(true);
                    state.spawn(async move {
                        match delete_records(t, ids).await {
                            Ok(gone) => state.remove_records(&gone),
                            Err(e) => state.report(e),
                        }
                        busy.set(false);
                        confirm.set(false);
                    });
                },
            }
        }
    }
}
