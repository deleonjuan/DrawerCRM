//! The Activity tab of the record panel: notes, calls and meetings, newest first.
use dioxus::prelude::*;

use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::icon_button::IconButton;
use crate::models::{EntryDto, EntryKind};
use crate::modules::tables::helpers::linkify::linkify;
use crate::modules::tables::queries::{add_entry, delete_entry, edit_entry, list_entries};

fn kind_icon(k: EntryKind) -> Element {
    let c = "icon-svg".to_string();
    match k {
        EntryKind::Call => rsx! { icons::Phone { class: c } },
        EntryKind::Meeting => rsx! { icons::Users { class: c } },
        EntryKind::Comment => rsx! { icons::MessageSquare { class: c } },
        EntryKind::Note => rsx! { icons::StickyNote { class: c } },
    }
}

/// The browser's local date and time, as a `datetime-local` value.
async fn local_now() -> String {
    let js = "dioxus.send(new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 16))";
    document::eval(js).recv::<String>().await.unwrap_or_default()
}

#[component]
pub fn RecordActivity(table_id: String, record_id: String, on_change: EventHandler<()>) -> Element {
    let mut version = use_signal(|| 0);
    let (t, r) = (table_id.clone(), record_id.clone());
    let list = use_resource(move || {
        let _ = version();
        let (t, r) = (t.clone(), r.clone());
        async move { list_entries(t, r).await }
    });
    let mut kind = use_signal(|| EntryKind::Note);
    let mut title = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut when = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    use_future(move || async move { when.set(local_now().await) });

    let changed = use_callback(move |_: ()| {
        version += 1;
        on_change.call(());
    });
    let (t, r) = (table_id.clone(), record_id.clone());
    let add = use_callback(move |_: ()| {
        if busy() || body.read().trim().is_empty() {
            return;
        }
        let (t, r) = (t.clone(), r.clone());
        let (k, ti, b, w) = (kind(), title(), body(), when());
        busy.set(true);
        spawn(async move {
            let ti = Some(ti).filter(|s| !s.trim().is_empty());
            match add_entry(t, r, k, ti, b, Some(w).filter(|s| !s.is_empty())).await {
                Ok(_) => {
                    title.set(String::new());
                    body.set(String::new());
                    error.set(None);
                    when.set(local_now().await);
                    changed(());
                }
                Err(e) => error.set(Some(e.to_string())),
            }
            busy.set(false);
        });
    });

    rsx! {
        div { class: "act",
            div { class: "act-composer",
                div { class: "act-kinds",
                    for k in EntryKind::ACTIVITY {
                        button {
                            key: "{k.as_str()}",
                            r#type: "button",
                            class: if kind() == k { "act-kind act-kind-on" } else { "act-kind" },
                            onclick: move |_| kind.set(k),
                            {kind_icon(k)}
                            "{k.label()}"
                        }
                    }
                }
                if kind() != EntryKind::Note {
                    input {
                        class: "act-input",
                        placeholder: "Title (optional)",
                        value: "{title}",
                        oninput: move |e| title.set(e.value()),
                    }
                }
                textarea {
                    class: "act-input act-text",
                    rows: "3",
                    placeholder: "Write a {kind().label().to_lowercase()}…  (⌘↵ to add)",
                    value: "{body}",
                    oninput: move |e| body.set(e.value()),
                    onkeydown: move |e: Event<KeyboardData>| {
                        if e.key() == Key::Enter && (e.modifiers().meta() || e.modifiers().ctrl()) {
                            add(());
                        }
                    },
                }
                div { class: "act-row",
                    input {
                        class: "act-input act-when",
                        r#type: "datetime-local",
                        value: "{when}",
                        oninput: move |e| when.set(e.value()),
                    }
                    button {
                        class: "pill-btn pill-btn-primary",
                        r#type: "button",
                        disabled: busy() || body.read().trim().is_empty(),
                        onclick: move |_| add(()),
                        "Add"
                    }
                }
                if let Some(e) = error() {
                    p { class: "form-error", "{e}" }
                }
            }
            match &*list.read() {
                None => rsx! { p { class: "grid-loading", "Loading…" } },
                Some(Err(e)) => rsx! { p { class: "form-error", "{e}" } },
                Some(Ok(items)) if items.is_empty() => rsx! { p { class: "act-empty", "Nothing logged yet." } },
                Some(Ok(items)) => rsx! {
                    ul { class: "act-list",
                        for e in items.clone() {
                            li { key: "{e.id}", Entry { entry: e, on_change: move |_| changed(()) } }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn Entry(entry: EntryDto, on_change: EventHandler<()>) -> Element {
    let mut editing = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    let mut title = use_signal(|| entry.title.clone().unwrap_or_default());
    let mut body = use_signal(|| entry.body.clone());
    let mut when = use_signal(|| entry.occurred_time.clone());
    let mut error = use_signal(|| None::<String>);
    let id = entry.id.clone();
    let del_id = entry.id.clone();
    let shown = entry.occurred_time.replace('T', " ");

    rsx! {
        div { class: "act-entry",
            span { class: "act-icon", {kind_icon(entry.kind)} }
            div { class: "act-main",
                div { class: "act-head",
                    span { class: "act-title",
                        if let Some(t) = &entry.title { "{t}" } else { "{entry.kind.label()}" }
                    }
                    span { class: "act-time", "{shown}" if entry.edited { " · edited" } }
                    span { class: "act-tools",
                        IconButton {
                            icon: rsx! { icons::Pencil { class: "icon-svg".to_string() } },
                            label: "Edit",
                            onclick: move |_| editing.set(true),
                        }
                        IconButton {
                            icon: rsx! { icons::Trash2 { class: "icon-svg".to_string() } },
                            label: "Delete",
                            onclick: move |_| confirm.set(true),
                        }
                    }
                }
                if editing() {
                    input { class: "act-input", placeholder: "Title (optional)", value: "{title}", oninput: move |e| title.set(e.value()) }
                    textarea { class: "act-input act-text", rows: "3", value: "{body}", oninput: move |e| body.set(e.value()) }
                    div { class: "act-row",
                        input { class: "act-input act-when", r#type: "datetime-local", value: "{when}", oninput: move |e| when.set(e.value()) }
                        button {
                            class: "pill-btn",
                            r#type: "button",
                            onclick: move |_| {
                                editing.set(false);
                                error.set(None);
                            },
                            "Cancel"
                        }
                        button {
                            class: "pill-btn pill-btn-primary",
                            r#type: "button",
                            onclick: move |_| {
                                let id = id.clone();
                                let ti = Some(title()).filter(|s| !s.trim().is_empty());
                                let (b, w) = (body(), when());
                                spawn(async move {
                                    match edit_entry(id, ti, b, w).await {
                                        Ok(_) => {
                                            editing.set(false);
                                            on_change.call(());
                                        }
                                        Err(e) => error.set(Some(e.to_string())),
                                    }
                                });
                            },
                            "Save"
                        }
                    }
                    if let Some(e) = error() {
                        p { class: "form-error", "{e}" }
                    }
                } else {
                    p { class: "act-body",
                        for (i , (piece , link)) in linkify(&entry.body).into_iter().enumerate() {
                            if link {
                                a { key: "{i}", href: "{piece}", target: "_blank", "{piece}" }
                            } else {
                                span { key: "{i}", "{piece}" }
                            }
                        }
                    }
                }
            }
            if confirm() {
                ConfirmDialog {
                    title: "Delete entry",
                    message: "Delete this entry for good? This can't be undone.",
                    confirm_label: "Delete",
                    on_close: move |_| confirm.set(false),
                    on_confirm: move |_| {
                        let id = del_id.clone();
                        spawn(async move {
                            if delete_entry(id).await.is_ok() {
                                on_change.call(());
                            }
                        });
                    },
                }
            }
        }
    }
}
