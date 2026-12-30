use dioxus::prelude::*;

use super::cell::save_cell;
use super::record_panel::open_record;
use super::grid_cursor::Move;
use crate::components::button::{Button, ButtonVariant};
use crate::components::dialog::Dialog;
use crate::models::{CellValue, FieldDto, LinkRef};
use crate::modules::layout::use_drawer;
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::list_link_candidates;

/// Linked records as chips (each opens its table); the pencil opens the picker.
#[component]
pub fn LinkCell(
    table_id: String,
    record_id: String,
    field: FieldDto,
    value: CellValue,
    #[props(default)] editing: bool,
    on_done: EventHandler<Move>,
) -> Element {
    let drawer = use_drawer();
    let mut open = use_signal(|| false);
    let links = value.as_links().to_vec();
    let foreign = field.link().map(|(t, _)| t.to_string()).unwrap_or_default();

    rsx! {
        div { class: "grid-cell grid-chips",
            for l in links.iter().cloned() {
                // Opens the linked record in the side panel (which has "Open table").
                button {
                    key: "{l.id}",
                    class: "tg-chip tg-chip-gray tg-chip-btn",
                    r#type: "button",
                    onclick: {
                        let (foreign, id) = (foreign.clone(), l.id.clone());
                        move |e: Event<MouseData>| {
                            e.stop_propagation();
                            open_record(drawer, foreign.clone(), id.clone(), None);
                        }
                    },
                    if l.title.is_empty() { "Untitled" } else { "{l.title}" }
                }
            }
            button { class: "grid-link-edit", aria_label: "Edit links", onclick: move |_| open.set(true), "✎" }
        }
        if open() || editing {
            LinkPicker {
                table_id,
                record_id,
                field,
                current: links,
                on_close: move |_| {
                    open.set(false);
                    if editing {
                        on_done.call(Move::Stay);
                    }
                },
            }
        }
    }
}

/// Search the foreign table and tick the records to link (radio when the field takes one).
#[component]
fn LinkPicker(table_id: String, record_id: String, field: FieldDto, current: Vec<LinkRef>, on_close: EventHandler) -> Element {
    let state = use_table_state();
    let mut search = use_signal(String::new);
    let mut picked = use_signal(|| current.clone());
    let mut busy = use_signal(|| false);
    let single = field.link().is_some_and(|(_, r)| r.single());
    let field_id = field.id.clone();
    let candidates = use_resource(move || {
        let (f, q) = (field_id.clone(), search());
        async move { list_link_candidates(f, q, 0, 50).await }
    });

    let save = move |_| {
        let (t, r, f) = (table_id.clone(), record_id.clone(), field.id.clone());
        let value = CellValue::Links(picked());
        busy.set(true);
        state.spawn(async move {
            let ok = save_cell(state, t, r, f, value).await.is_some();
            if ok {
                on_close.call(());
            }
        });
    };

    rsx! {
        Dialog { title: "Link records", on_close,
            div { class: "af",
                input {
                    class: "tb-input",
                    placeholder: "Search records",
                    aria_label: "Search records",
                    value: "{search}",
                    oninput: move |e| search.set(e.value()),
                }
                div { class: "tg-pick-list",
                    match &*candidates.read() {
                        None => rsx! { p { class: "tg-choices-empty", "Loading…" } },
                        Some(Err(e)) => rsx! { p { class: "af-error", "{e}" } },
                        Some(Ok(list)) if list.is_empty() => rsx! { p { class: "tg-choices-empty", "No records" } },
                        Some(Ok(list)) => rsx! {
                            for c in list.iter().cloned() {
                                label { key: "{c.id}", class: "af-check",
                                    input {
                                        r#type: if single { "radio" } else { "checkbox" },
                                        name: "link-pick",
                                        checked: picked.read().iter().any(|p| p.id == c.id),
                                        onchange: {
                                            let c = c.clone();
                                            move |e: Event<FormData>| {
                                                let mut p = picked.write();
                                                // A radio only fires when it becomes selected; don't rely on `checked()` for it.
                                                if single {
                                                    *p = vec![c.clone()];
                                                    return;
                                                }
                                                p.retain(|x| x.id != c.id);
                                                if e.checked() {
                                                    p.push(c.clone());
                                                }
                                            }
                                        },
                                    }
                                    if c.title.is_empty() { "Untitled" } else { "{c.title}" }
                                }
                            }
                        },
                    }
                }
                div { class: "af-actions",
                    if single && !picked.read().is_empty() {
                        Button { variant: ButtonVariant::Ghost, onclick: move |_| picked.write().clear(), "Clear" }
                    }
                    Button { variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()), "Cancel" }
                    Button { disabled: busy(), onclick: save, "Save" }
                }
            }
        }
    }
}
