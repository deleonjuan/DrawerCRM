//! The Activity tab of the record panel: the record's notes as a chat. Notes read as bubbles, newest at
//! the bottom, and the box to write one stays pinned under them. Editing a note loads it back into that
//! box. Calls and meetings logged before show the same way; new entries are always notes.
use dioxus::prelude::*;

use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::ui::bubble::{Bubble, BubbleContent, BubbleVariant};
use crate::components::ui::message::{Message, MessageAlign, MessageContent, MessageFooter};
use crate::models::{EntryDto, EntryKind};
use crate::modules::tables::helpers::entry_text::{note_text, when_label};
use crate::modules::tables::helpers::linkify::linkify;
use crate::modules::tables::queries::{add_entry, delete_entry, edit_entry, list_entries};

/// The browser's local date and time, `YYYY-MM-DDTHH:MM`.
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
    let mut now = use_signal(String::new);
    use_future(move || async move { now.set(local_now().await) });
    let mut text = use_signal(String::new);
    // The note being edited in the box, if any.
    let mut editing = use_signal(|| None::<EntryDto>);
    let mut confirm = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let changed = use_callback(move |_: ()| {
        version += 1;
        spawn(async move { now.set(local_now().await) });
        on_change.call(());
    });
    let mut stop_editing = move || {
        editing.set(None);
        text.set(String::new());
        error.set(None);
    };
    let (t, r) = (table_id.clone(), record_id.clone());
    let send = use_callback(move |_: ()| {
        let body = text();
        if busy() || body.trim().is_empty() {
            return;
        }
        let (t, r) = (t.clone(), r.clone());
        let target = editing();
        busy.set(true);
        spawn(async move {
            let res = match target {
                // Any old separate title is in the text now.
                Some(e) => edit_entry(e.id, None, body, e.occurred_time).await.map(|_| ()),
                // The server stamps it with the local time.
                None => add_entry(t, r, EntryKind::Note, None, body, None).await.map(|_| ()),
            };
            match res {
                Ok(()) => {
                    stop_editing();
                    changed(());
                }
                Err(e) => error.set(Some(e.to_string())),
            }
            busy.set(false);
        });
    });

    // Open at the newest note, and follow each one added. (Not column-reverse: WebKit keeps a stale
    // :hover inside a scrolled reversed box, which left the edit/delete tools showing.)
    use_effect(move || {
        if list.read().is_some() {
            document::eval("requestAnimationFrame(() => document.querySelectorAll('.act-thread').forEach(t => t.scrollTop = t.scrollHeight))");
        }
    });

    let n = now();
    let items = list.read().clone();
    let thread = match items {
        None => rsx! { p { class: "grid-loading", "Loading…" } },
        Some(Err(e)) => rsx! { p { class: "form-error", "{e}" } },
        Some(Ok(items)) if items.is_empty() => rsx! { p { class: "act-empty", "No notes yet. Write the first one below." } },
        // The list comes newest first; a chat reads oldest to newest, top to bottom.
        Some(Ok(items)) => rsx! {
            for e in items.into_iter().rev() {
                Message { key: "{e.id}", align: MessageAlign::End, class: "act-note",
                    MessageContent { class: "gap-0.5",
                        Bubble { variant: BubbleVariant::Secondary,
                            BubbleContent { class: "act-bubble",
                                for (i , (piece , link)) in linkify(&note_text(&e)).into_iter().enumerate() {
                                    if link {
                                        a { key: "{i}", href: "{piece}", target: "_blank", "{piece}" }
                                    } else {
                                        span { key: "{i}", "{piece}" }
                                    }
                                }
                            }
                        }
                        MessageFooter { class: "act-foot",
                            // Edit and delete share the time's row and show while the note is hovered or focused.
                            span { class: "act-tools", role: "toolbar", aria_label: "Note actions",
                                button {
                                    class: "act-tool",
                                    r#type: "button",
                                    aria_label: "Edit note",
                                    title: "Edit",
                                    onclick: {
                                        let e = e.clone();
                                        move |_| {
                                            text.set(note_text(&e));
                                            editing.set(Some(e.clone()));
                                            error.set(None);
                                        }
                                    },
                                    icons::Pencil { class: "icon-svg".to_string() }
                                }
                                button {
                                    class: "act-tool act-tool-danger",
                                    r#type: "button",
                                    aria_label: "Delete note",
                                    title: "Delete",
                                    onclick: {
                                        let id = e.id.clone();
                                        move |_| confirm.set(Some(id.clone()))
                                    },
                                    icons::Trash2 { class: "icon-svg".to_string() }
                                }
                            }
                            span { title: "{e.occurred_time.replace('T', \" \")}",
                                "{when_label(&e.occurred_time, &n)}"
                                if e.edited { " · edited" }
                            }
                        }
                    }
                }
            }
        },
    };

    rsx! {
        div { class: "act",
            div { class: "act-thread", {thread} }
            div { class: "act-composer",
                if editing().is_some() {
                    div { class: "act-editing",
                        icons::Pencil { class: "icon-svg".to_string() }
                        span { "Editing note" }
                        button { class: "act-editing-cancel", r#type: "button", aria_label: "Cancel editing", title: "Cancel (Esc)",
                            onclick: move |_| stop_editing(),
                            icons::X { class: "icon-svg".to_string() }
                        }
                    }
                }
                div { class: "act-box",
                    textarea {
                        class: "act-text",
                        rows: "1",
                        placeholder: "Write a note…",
                        aria_label: "Note",
                        value: "{text}",
                        oninput: move |e| text.set(e.value()),
                        onkeydown: move |e: Event<KeyboardData>| {
                            if e.key() == Key::Enter && !e.modifiers().shift() {
                                e.prevent_default();
                                send(());
                            } else if e.key() == Key::Escape && editing().is_some() {
                                e.stop_propagation();
                                stop_editing();
                            }
                        },
                    }
                    button {
                        class: "act-send",
                        r#type: "button",
                        aria_label: if editing().is_some() { "Save note" } else { "Add note" },
                        title: if editing().is_some() { "Save (↵)" } else { "Add (↵) · Shift↵ for a new line" },
                        disabled: busy() || text.read().trim().is_empty(),
                        onclick: move |_| send(()),
                        if editing().is_some() {
                            icons::Check { class: "icon-svg".to_string() }
                        } else {
                            icons::ArrowUp { class: "icon-svg".to_string() }
                        }
                    }
                }
                if let Some(e) = error() {
                    p { class: "form-error", "{e}" }
                }
            }
            if let Some(id) = confirm() {
                ConfirmDialog {
                    title: "Delete note",
                    message: "Delete this note for good? This can't be undone.",
                    confirm_label: "Delete",
                    on_close: move |_| confirm.set(None),
                    on_confirm: move |_| {
                        let id = id.clone();
                        if editing().is_some_and(|e| e.id == id) {
                            stop_editing();
                        }
                        spawn(async move {
                            if delete_entry(id).await.is_ok() {
                                changed(());
                            }
                        });
                    },
                }
            }
        }
    }
}
