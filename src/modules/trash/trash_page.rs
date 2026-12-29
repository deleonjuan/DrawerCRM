use dioxus::prelude::*;

use super::queries::{empty_trash, list_trash};
use super::trash_row::TrashRow;
use crate::app::Styles;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::models::{TrashKind, TrashScope};
use crate::utils::window::{drag_window, mark_trash_changed};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    All,
    Tables,
    Fields,
    Records,
    Other,
}

impl Tab {
    const ALL: [Tab; 5] = [Tab::All, Tab::Tables, Tab::Fields, Tab::Records, Tab::Other];

    fn label(self) -> &'static str {
        match self {
            Tab::All => "All",
            Tab::Tables => "Tables",
            Tab::Fields => "Fields",
            Tab::Records => "Records",
            Tab::Other => "Folders",
        }
    }

    fn has(self, k: TrashKind) -> bool {
        match self {
            Tab::All => true,
            Tab::Tables => k == TrashKind::Table,
            Tab::Fields => k == TrashKind::Field,
            Tab::Records => k == TrashKind::Record,
            Tab::Other => k == TrashKind::Folder,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct TrashWindowProps {
    pub scope: TrashScope,
}

/// Root of the trash window (it has its own virtual DOM, so it brings its own styles).
pub fn trash_window(props: TrashWindowProps) -> Element {
    rsx! {
        Styles {}
        TrashView { scope: props.scope }
    }
}

#[component]
fn TrashView(scope: TrashScope) -> Element {
    let list_scope = scope.clone();
    let mut items = use_resource(move || list_trash(list_scope.clone()));
    let mut tab = use_signal(|| Tab::All);
    let mut confirm_empty = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let all = match &*items.read() {
        Some(Ok(v)) => v.clone(),
        _ => Vec::new(),
    };
    // Only inside a base is there a mix of things worth filtering.
    let in_base = matches!(scope, TrashScope::Base(_));
    let shown: Vec<_> = all.iter().filter(|i| !in_base || tab().has(i.kind)).cloned().collect();
    let what = match scope {
        TrashScope::Spaces => "workspaces",
        TrashScope::Space(_) => "bases",
        TrashScope::Base(_) => "tables, fields, records and folders",
    };
    let changed = use_callback(move |_: ()| {
        mark_trash_changed();
        items.restart();
    });

    let empty_scope = scope.clone();
    rsx! {
        div { class: "trash-window", onmousedown: |_| drag_window(),
            header { class: "trash-head",
                h1 { "Trash" }
                button {
                    class: "pill-btn",
                    r#type: "button",
                    disabled: all.is_empty(),
                    onmousedown: |e| e.stop_propagation(),
                    onclick: move |_| confirm_empty.set(true),
                    icons::X { class: "icon-svg".to_string() }
                    "Empty"
                }
            }
            div { class: "trash-body", onmousedown: |e| e.stop_propagation(),
                p { class: "trash-note", "Deleted {what} stay here for 30 days, then are removed for good." }
                if in_base {
                    div { class: "trash-tabs", role: "tablist",
                        for t in Tab::ALL {
                            button {
                                key: "{t.label()}",
                                class: if tab() == t { "trash-tab active" } else { "trash-tab" },
                                role: "tab",
                                onclick: move |_| tab.set(t),
                                "{t.label()}"
                            }
                        }
                    }
                }
                if let Some(e) = error() {
                    p { class: "form-error", role: "alert", "{e}" }
                }
                if let Some(Err(e)) = &*items.read() {
                    p { class: "form-error", role: "alert", "Couldn't load the trash: {e}" }
                }
                if shown.is_empty() {
                    div { class: "empty-state",
                        span { class: "empty-state-icon", icons::Trash2 { class: "icon-svg".to_string() } }
                        h2 { "Nothing here" }
                        p { class: "empty-state-text", "Things you delete show up here, ready to restore." }
                    }
                }
                for item in shown {
                    TrashRow { key: "{item.id}", item, on_changed: changed }
                }
            }
            if confirm_empty() {
                ConfirmDialog {
                    title: "Empty trash",
                    message: format!("Delete {} item(s) forever? This can't be undone.", all.len()),
                    confirm_label: "Empty trash",
                    on_close: move |_| confirm_empty.set(false),
                    on_confirm: {
                        let scope = empty_scope.clone();
                        move |_| {
                            let scope = scope.clone();
                            spawn(async move {
                                confirm_empty.set(false);
                                match empty_trash(scope).await {
                                    Ok(()) => changed.call(()),
                                    Err(e) => error.set(Some(e.to_string())),
                                }
                            });
                        }
                    },
                }
            }
        }
    }
}
