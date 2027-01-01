use dioxus::prelude::*;

use super::confirm_dialog::ConfirmDialog;
use super::popover::Popover;
use super::toast::use_toasts;
use crate::models::DeleteKind;
use crate::modules::tables::queries::{delete_item, describe_delete};

/// Confirms and deletes a space, base, table, folder or field; the text says what goes with it.
#[component]
pub fn DeleteDialog(kind: DeleteKind, id: String, name: String, on_close: EventHandler, on_deleted: EventHandler) -> Element {
    let sid = id.clone();
    let summary = use_resource(move || describe_delete(kind, sid.clone()));
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let toasts = use_toasts();

    let detail = match &*summary.read() {
        Some(Ok(s)) => s.describe(),
        Some(Err(e)) => e.to_string(),
        None => String::new(),
    };
    rsx! {
        ConfirmDialog {
            title: format!("Delete {}", kind.label()),
            message: format!("Move the {} “{name}” to the trash? {detail} You can restore it from the trash for 30 days.", kind.label()),
            confirm_label: "Move to trash",
            busy: busy(),
            error: error(),
            on_close,
            on_confirm: move |_| {
                let id = id.clone();
                busy.set(true);
                error.set(None);
                spawn(async move {
                    match delete_item(kind, id).await {
                        Ok(t) => {
                            toasts.show(t.message, Some(t.batch_id));
                            on_deleted.call(());
                        }
                        Err(e) => {
                            error.set(Some(e.to_string()));
                            busy.set(false);
                        }
                    }
                });
            },
        }
    }
}

/// A "⋯" button with Duplicate (when `on_duplicate` is given) and Delete. Meant for rows and cards:
/// clicks on it don't reach the row.
#[component]
pub fn ItemMenu(
    kind: DeleteKind,
    id: String,
    name: String,
    on_deleted: EventHandler,
    on_duplicate: Option<EventHandler>,
    on_rename: Option<EventHandler>,
    on_import: Option<EventHandler>,
    on_export: Option<EventHandler>,
    #[props(default)] class: String,
) -> Element {
    let mut open = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    rsx! {
        span { class: "item-menu {class}", onclick: |e| e.stop_propagation(),
            Popover {
                open: open(),
                on_close: move |_| open.set(false),
                class: "tb-menu item-menu-panel",
                trigger: rsx! {
                    button {
                        class: "item-menu-btn",
                        r#type: "button",
                        aria_label: "More actions",
                        onclick: move |_| open.toggle(),
                        icons::Ellipsis { class: "icon-svg".to_string() }
                    }
                },
                ul { class: "tb-list",
                    if let Some(rename) = on_rename {
                        li {
                            button {
                                class: "tb-option",
                                onclick: move |_| {
                                    open.set(false);
                                    rename.call(());
                                },
                                span { class: "tb-btn-icon", icons::Pencil { class: "icon-svg".to_string() } }
                                "Rename"
                            }
                        }
                    }
                    if let Some(dup) = on_duplicate {
                        li {
                            button {
                                class: "tb-option",
                                onclick: move |_| {
                                    open.set(false);
                                    dup.call(());
                                },
                                span { class: "tb-btn-icon", icons::Copy { class: "icon-svg".to_string() } }
                                "Duplicate"
                            }
                        }
                    }
                    if let Some(import) = on_import {
                        li {
                            button {
                                class: "tb-option",
                                onclick: move |_| {
                                    open.set(false);
                                    import.call(());
                                },
                                span { class: "tb-btn-icon", icons::Upload { class: "icon-svg".to_string() } }
                                "Import CSV…"
                            }
                        }
                    }
                    if let Some(export) = on_export {
                        li {
                            button {
                                class: "tb-option",
                                onclick: move |_| {
                                    open.set(false);
                                    export.call(());
                                },
                                span { class: "tb-btn-icon", icons::Download { class: "icon-svg".to_string() } }
                                "Export CSV"
                            }
                        }
                    }
                    li {
                        button {
                            class: "tb-option danger",
                            onclick: move |_| {
                                open.set(false);
                                confirm.set(true);
                            },
                            span { class: "tb-btn-icon", icons::Trash2 { class: "icon-svg".to_string() } }
                            "Delete"
                        }
                    }
                }
            }
            if confirm() {
                DeleteDialog {
                    kind,
                    id: id.clone(),
                    name: name.clone(),
                    on_close: move |_| confirm.set(false),
                    on_deleted: move |_| {
                        confirm.set(false);
                        on_deleted.call(());
                    },
                }
            }
        }
    }
}
