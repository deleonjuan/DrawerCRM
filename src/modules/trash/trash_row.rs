use dioxus::prelude::*;

use crate::components::icon_button::IconButton;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::models::{TrashItem, TrashKind};
use crate::modules::trash::queries::{purge_batch, restore_batch};
use crate::utils::relative_time::ago;

fn icon(kind: TrashKind) -> Element {
    let c = "icon-svg".to_string();
    match kind {
        TrashKind::Record => rsx! { icons::Rows3 { class: c } },
        TrashKind::Field => rsx! { icons::Columns3 { class: c } },
        TrashKind::Table => rsx! { icons::Table2 { class: c } },
        TrashKind::Folder => rsx! { icons::Folder { class: c } },
        TrashKind::Base | TrashKind::Space => rsx! { icons::LayoutGrid { class: c } },
    }
}

/// One delete: what it was, where, when; Restore and Delete forever. A failed restore (its
/// parent is still in the trash) is shown on the row.
#[component]
pub fn TrashRow(item: TrashItem, on_changed: EventHandler) -> Element {
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    let (restore_id, purge_id) = (item.id.clone(), item.id.clone());
    let what = match item.kind {
        TrashKind::Record => item.name.clone(),
        k => format!("{}: {}", k.label(), item.name),
    };

    rsx! {
        div { class: "trash-row",
            span { class: "trash-icon", {icon(item.kind)} }
            div { class: "trash-text",
                span { class: "trash-name",
                    "{what}"
                    if !item.parent.is_empty() {
                        " • in {item.parent}"
                    }
                }
                span { class: "trash-meta", "{ago(item.deleted_ago_secs)}" }
                if let Some(e) = error() {
                    span { class: "form-error", role: "alert", "{e}" }
                }
            }
            IconButton {
                icon: rsx! { icons::Undo2 { class: "icon-svg".to_string() } },
                label: "Restore",
                disabled: busy(),
                onclick: move |_| {
                    let id = restore_id.clone();
                    busy.set(true);
                    error.set(None);
                    spawn(async move {
                        match restore_batch(id).await {
                            Ok(()) => on_changed.call(()),
                            Err(e) => {
                                error.set(Some(e.to_string()));
                                busy.set(false);
                            }
                        }
                    });
                },
            }
            IconButton {
                icon: rsx! { icons::Trash2 { class: "icon-svg".to_string() } },
                label: "Delete forever",
                onclick: move |_| confirm.set(true),
            }
        }
        if confirm() {
            ConfirmDialog {
                title: "Delete forever",
                message: format!("Delete “{}” forever? It can't be restored after this.", item.name),
                confirm_label: "Delete forever",
                busy: busy(),
                on_close: move |_| confirm.set(false),
                on_confirm: move |_| {
                    let id = purge_id.clone();
                    busy.set(true);
                    spawn(async move {
                        match purge_batch(id).await {
                            Ok(()) => on_changed.call(()),
                            Err(e) => {
                                error.set(Some(e.to_string()));
                                busy.set(false);
                                confirm.set(false);
                            }
                        }
                    });
                },
            }
        }
    }
}
