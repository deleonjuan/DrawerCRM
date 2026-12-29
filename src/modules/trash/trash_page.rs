use dioxus::prelude::*;

use super::queries::{empty_trash, list_trash};
use super::trash_row::TrashRow;
use crate::components::button::{Button, ButtonVariant};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::toast::use_toasts;
use crate::models::TrashKind;
use crate::modules::layout::Page;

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
            Tab::Other => "Folders, bases, spaces",
        }
    }

    fn has(self, k: TrashKind) -> bool {
        match self {
            Tab::All => true,
            Tab::Tables => k == TrashKind::Table,
            Tab::Fields => k == TrashKind::Field,
            Tab::Records => k == TrashKind::Record,
            Tab::Other => matches!(k, TrashKind::Folder | TrashKind::Base | TrashKind::Space),
        }
    }
}

/// `/trash` (from the Bases screen).
#[component]
pub fn Trash() -> Element {
    rsx! {
        main { id: "content", class: "space-screen",
            TrashView {}
        }
    }
}

/// `/base/:base_id/trash`: same list, inside the base's layout (the sidebar stays).
#[component]
pub fn BaseTrash(base_id: String) -> Element {
    let _ = base_id;
    rsx! { TrashView {} }
}

#[component]
fn TrashView() -> Element {
    let toasts = use_toasts();
    let nav = navigator();
    let mut items = use_resource(move || {
        let _ = toasts.version();
        list_trash()
    });
    let mut tab = use_signal(|| Tab::All);
    let mut confirm_empty = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let all = match &*items.read() {
        Some(Ok(v)) => v.clone(),
        _ => Vec::new(),
    };
    let shown: Vec<_> = all.iter().filter(|i| tab().has(i.kind)).cloned().collect();
    let changed = use_callback(move |_: ()| {
        items.restart();
        toasts.refresh(); // the sidebar and open tables load again
    });

    rsx! {
        Page {
            title: "Trash",
            actions: rsx! {
                Button { variant: ButtonVariant::Ghost, onclick: move |_| { nav.go_back(); }, "Back" }
                Button {
                    variant: ButtonVariant::Destructive,
                    disabled: all.is_empty(),
                    onclick: move |_| confirm_empty.set(true),
                    "Empty trash"
                }
            },
            div { class: "page-pad",
                p { class: "trash-note", "Deleted items stay here for 30 days, then are removed for good." }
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
                    on_confirm: move |_| {
                        spawn(async move {
                            match empty_trash().await {
                                Ok(()) => {
                                    confirm_empty.set(false);
                                    changed.call(());
                                }
                                Err(e) => {
                                    error.set(Some(e.to_string()));
                                    confirm_empty.set(false);
                                }
                            }
                        });
                    },
                }
            }
        }
    }
}
