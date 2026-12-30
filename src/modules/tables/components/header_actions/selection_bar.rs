use dioxus::prelude::*;

use crate::components::button_group::ButtonGroup;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::icon_button::IconButton;
use crate::components::toast::use_toasts;
use super::bulk_tag_menu::BulkTagMenu;
use crate::modules::tables::components::view_menu::ViewMoreMenu;
use crate::modules::tables::hooks::{use_table_state, Action};
use crate::modules::tables::queries::{delete_records, duplicate_records};

/// Duplicate and Delete for the records ticked in the grid; both are disabled until one is.
#[component]
pub fn SelectionBar(table_id: String) -> Element {
    let state = use_table_state();
    let mut confirm = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let toasts = use_toasts();
    let ids: Vec<String> = (state.selected)().into_iter().collect();
    let n = ids.len();
    let none = n == 0;
    let s = if n == 1 { "" } else { "s" };
    let (tag_table, tag_ids) = (table_id.clone(), ids.clone());
    let (dup_table, dup_ids, del_table, del_ids) = (table_id.clone(), ids.clone(), table_id, ids);

    rsx! {
        ButtonGroup { label: "Selected records",
            IconButton {
                icon: rsx! { icons::CopyPlus { class: "icon-svg".to_string() } },
                label: if none { "Duplicate selected records".to_string() } else { format!("Duplicate {n} record{s}") },
                disabled: none || busy(),
                onclick: move |_| {
                    let (t, ids) = (dup_table.clone(), dup_ids.clone());
                    busy.set(true);
                    state.spawn(async move {
                        match duplicate_records(t, ids).await {
                            Ok(copies) => {
                                state.record(Action::Records { ids: copies.iter().map(|r| r.id.clone()).collect(), batch: String::new(), deleted: false });
                                state.set_selection(Default::default());
                                state.reload();
                            }
                            Err(e) => state.report(e),
                        }
                        busy.set(false);
                    });
                },
            }
            BulkTagMenu { table_id: tag_table, ids: tag_ids }
            IconButton {
                icon: rsx! { icons::Trash2 { class: "icon-svg".to_string() } },
                label: if none { "Delete selected records".to_string() } else { format!("Delete {n} record{s}") },
                disabled: none,
                onclick: move |_| confirm.set(true),
            }
            ViewMoreMenu {}
        }
        if confirm() && !none {
            ConfirmDialog {
                title: "Delete records",
                message: format!("Move {n} record{s} to the trash? You can undo this right after, or restore from the trash for 30 days."),
                confirm_label: "Move to trash",
                busy: busy(),
                on_close: move |_| confirm.set(false),
                on_confirm: move |_| {
                    let (t, ids) = (del_table.clone(), del_ids.clone());
                    let ids_for_removal = ids.clone();
                    busy.set(true);
                    state.spawn(async move {
                        match delete_records(t, ids).await {
                            Ok(t) => {
                                state.record(Action::Records { ids: ids_for_removal.clone(), batch: t.batch_id.clone(), deleted: true });
                                state.remove_records(&ids_for_removal);
                                toasts.show(t.message, Some(t.batch_id));
                            }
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
