use dioxus::prelude::*;

use super::cell::Cell;
use super::record_activity::RecordActivity;
use super::grid_cursor::{EditStart, Move};
use super::grid_keys::{kind_of, Kind};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::button_group::ButtonGroup;
use crate::components::icon_button::IconButton;
use crate::components::toast::use_toasts;
use crate::models::{CellValue, FieldDto};
use crate::modules::layout::{use_drawer, DrawerCtl, PageHeader};
use crate::modules::tables::helpers::field_type_glyph;
use crate::modules::tables::hooks::{use_table, Action, TableState};
use crate::modules::tables::queries::{delete_records, duplicate_records, get_record};
use crate::routes::Route;

/// Opens a record in the side drawer. `state` is the open table's state when the record is one of
/// its rows; None for a record of another table (reached from a link), which loads its own.
pub fn open_record(drawer: DrawerCtl, table_id: String, record_id: String, state: Option<TableState>) {
    // A new number each time, so opening a record that is already open starts the panel afresh.
    let opened = OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    drawer.open_bare(rsx! { RecordPanel { table_id, record_id, state, opened } });
}

static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Every field of one record as a form, hidden ones included, with previous / next, duplicate and delete.
#[component]
pub fn RecordPanel(table_id: String, record_id: String, state: Option<TableState>, opened: u64) -> Element {
    // The drawer sits outside the table page, so its cells get their table state from here.
    rsx! {
        for n in [opened] {
            match state {
                Some(state) => rsx! { LocalPanel { key: "{n}", table_id: table_id.clone(), record_id: record_id.clone(), state } },
                None => rsx! { ForeignPanel { key: "{n}", table_id: table_id.clone(), record_id: record_id.clone() } },
            }
        }
    }
}

#[component]
fn LocalPanel(table_id: String, record_id: String, state: TableState) -> Element {
    use_context_provider(|| state);
    rsx! { PanelBody { table_id, record_id, state, local: true } }
}

#[component]
fn ForeignPanel(table_id: String, record_id: String) -> Element {
    let state = use_table(table_id.clone(), None);
    rsx! { PanelBody { table_id, record_id, state, local: false } }
}

fn text_of(v: &CellValue) -> String {
    match v {
        CellValue::Text(s) => s.clone(),
        CellValue::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// `2026-12-29T17:19:00.000Z` as `2026-12-29 17:19` (UTC).
fn when(iso: &str) -> String {
    iso.replace('T', " ").chars().take(16).collect()
}

#[component]
fn PanelBody(table_id: String, record_id: String, state: TableState, local: bool) -> Element {
    let drawer = use_drawer();
    let toasts = use_toasts();
    let nav = navigator();
    let mut current = use_signal(|| record_id.clone());
    let mut confirm = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut activity = use_signal(|| false); // the Activity tab instead of the fields

    // The grid highlights the row being viewed (only for this table's own state).
    use_effect(move || {
        let id = current();
        if local {
            if let Ok(mut e) = state.expanded.try_write() {
                *e = Some(id);
            }
        }
    });
    // The page may be gone already (and its signals with it), hence `try_write`.
    use_drop(move || {
        if local {
            if let Ok(mut e) = state.expanded.try_write() {
                *e = None;
            }
        }
    });

    let detail_table = table_id.clone();
    let mut detail = use_resource(move || {
        let id = current();
        let t = detail_table.clone();
        async move { get_record(t, id).await }
    });
    // A record that no longer exists (deleted elsewhere) closes the panel.
    use_effect(move || {
        if matches!(&*detail.read(), Some(Err(_))) {
            drawer.close();
        }
    });

    let id = current();
    // Fields, order of the rows and this record's values: from the grid's data when it has the
    // record (so edits show at once), else from the server's copy.
    let snapshot = {
        let data = state.data.read();
        data.as_ref().map(|d| {
            let ids: Vec<String> = d.records.iter().map(|r| r.id.clone()).collect();
            let cells = d.records.iter().find(|r| r.id == id).map(|r| r.cells.clone());
            let (shown, hidden): (Vec<FieldDto>, Vec<FieldDto>) =
                d.table.fields.iter().cloned().partition(|f| f.is_primary || !d.view.is_hidden(&f.id));
            (ids, cells, shown, hidden, d.table.base_id.clone())
        })
    };
    let Some((ids, cells, shown, hidden, base_id)) = snapshot else {
        return rsx! { p { class: "grid-loading", "Loading…" } };
    };
    let detail_ok = detail.read().as_ref().and_then(|r| r.as_ref().ok()).cloned();
    let cells = cells.or_else(|| detail_ok.as_ref().map(|d| d.record.cells.clone()));
    let Some(cells) = cells else { return rsx! { p { class: "grid-loading", "Loading…" } } };

    let title = shown
        .iter()
        .find(|f| f.is_primary)
        .and_then(|f| cells.get(&f.id))
        .map(text_of)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled".into());
    let at = ids.iter().position(|i| *i == id);
    let (prev, next) = match at {
        Some(i) => (i.checked_sub(1).map(|j| ids[j].clone()), ids.get(i + 1).cloned()),
        None => (None, None),
    };
    let (prev_k, next_k) = (prev.clone(), next.clone());
    let (dup_table, dup_id, del_table, del_id) = (table_id.clone(), id.clone(), table_id.clone(), id.clone());
    let open_table = table_id.clone();

    let field_row = |f: FieldDto| {
        let value = cells.get(&f.id).cloned().unwrap_or(CellValue::Null);
        // Text-like fields open their editor at once; selects, links and toggles edit on click.
        let editable = kind_of(f.field_type) == Kind::Text;
        // Faded only when it can't be edited at all. (Opacity also makes a stacking layer, which
        // would put the next field above an open picker.)
        let readonly = f.field_type.is_computed() || f.field_type.system_column().is_some();
        rsx! {
            div { key: "{id}-{f.id}", class: "rp-field",
                label { class: "rp-label",
                    span { class: "tg-type", {field_type_glyph(f.field_type)} }
                    "{f.name}"
                }
                div { class: if readonly { "rp-editor rp-readonly" } else { "rp-editor" },
                    Cell {
                        table_id: table_id.clone(),
                        record_id: id.clone(),
                        field: f.clone(),
                        value,
                        editing: editable,
                        start: EditStart::Keep,
                        form: true,
                        on_done: |_: Move| {},
                    }
                }
            }
        }
    };

    // Title (the first column's value) on the left, then [previous, next] [duplicate, delete] and close.
    let actions = rsx! {
        ButtonGroup { label: "Move between records",
            IconButton {
                icon: rsx! { icons::ChevronUp { class: "icon-svg".to_string() } },
                label: "Previous record",
                disabled: prev.is_none(),
                onclick: move |_| {
                    if let Some(p) = prev.clone() {
                        current.set(p);
                    }
                },
            }
            IconButton {
                icon: rsx! { icons::ChevronDown { class: "icon-svg".to_string() } },
                label: "Next record",
                disabled: next.is_none(),
                onclick: move |_| {
                    if let Some(n) = next.clone() {
                        current.set(n);
                    }
                },
            }
        }
        ButtonGroup { label: "Record actions",
            IconButton {
                icon: rsx! { icons::CopyPlus { class: "icon-svg".to_string() } },
                label: "Duplicate record",
                disabled: busy(),
                onclick: move |_| {
                    let (t, i) = (dup_table.clone(), dup_id.clone());
                    busy.set(true);
                    spawn(async move {
                        match duplicate_records(t, vec![i]).await {
                            Ok(copies) => {
                                let ids = copies.iter().map(|r| r.id.clone()).collect();
                                state.record(Action::Records { ids, batch: String::new(), deleted: false });
                                state.reload();
                                if let Some(c) = copies.first() {
                                    current.set(c.id.clone());
                                }
                            }
                            Err(e) => state.report(e),
                        }
                        busy.set(false);
                    });
                },
            }
            IconButton {
                icon: rsx! { icons::Trash2 { class: "icon-svg".to_string() } },
                label: "Delete record",
                onclick: move |_| confirm.set(true),
            }
        }
        IconButton {
            icon: rsx! { icons::X { class: "icon-svg".to_string() } },
            label: "Close",
            onclick: move |_| drawer.close(),
        }
    };

    rsx! {
        PageHeader { title: title.clone(), actions }
        div {
            // On Activity the chat scrolls itself, so its box can stay pinned to the bottom.
            class: if activity() { "rp page-body drawer-body rp-chat" } else { "rp page-body drawer-body" },
            tabindex: "-1",
            onkeydown: move |e: Event<KeyboardData>| {
                let m = e.modifiers();
                match e.key() {
                    Key::Escape => drawer.close(),
                    Key::ArrowUp if m.meta() || m.ctrl() => {
                        if let Some(p) = prev_k.clone() {
                            current.set(p);
                        }
                    }
                    Key::ArrowDown if m.meta() || m.ctrl() => {
                        if let Some(n) = next_k.clone() {
                            current.set(n);
                        }
                    }
                    _ => {}
                }
            },
            if !local {
                button {
                    class: "rp-open-table",
                    r#type: "button",
                    onclick: move |_| {
                        nav.push(Route::TablePage { base_id: base_id.clone(), table_id: open_table.clone() });
                        drawer.close();
                    },
                    icons::ExternalLink { class: "icon-svg".to_string() }
                    "Open table"
                }
            }
            div { class: "rp-tabs", role: "tablist",
                button {
                    r#type: "button",
                    class: if !activity() { "rp-tab rp-tab-on" } else { "rp-tab" },
                    onclick: move |_| activity.set(false),
                    "Fields"
                }
                button {
                    r#type: "button",
                    class: if activity() { "rp-tab rp-tab-on" } else { "rp-tab" },
                    onclick: move |_| activity.set(true),
                    "Activity"
                    if let Some(n) = detail_ok.as_ref().map(|d| d.entry_count).filter(|n| *n > 0) {
                        span { class: "rp-tab-count", "{n}" }
                    }
                }
            }
            if activity() {
                RecordActivity {
                    key: "{id}",
                    table_id: table_id.clone(),
                    record_id: id.clone(),
                    on_change: move |_| detail.restart(),
                }
            }
            for f in shown.into_iter().filter(|_| !activity()) {
                {field_row(f)}
            }
            if !hidden.is_empty() && !activity() {
                details { class: "rp-hidden",
                    summary { "{hidden.len()} hidden field" if hidden.len() != 1 { "s" } }
                    for f in hidden {
                        {field_row(f)}
                    }
                }
            }
            if let Some(d) = detail_ok.filter(|_| !activity()) {
                p { class: "rp-times",
                    "Created {when(&d.created_time)}"
                    if let Some(m) = &d.last_modified_time {
                        " · last modified {when(m)}"
                    }
                }
            }
            if confirm() {
                ConfirmDialog {
                    title: "Delete record",
                    message: "Move this record to the trash? You can undo this right after, or restore it from the trash for 30 days.",
                    confirm_label: "Move to trash",
                    busy: busy(),
                    on_close: move |_| confirm.set(false),
                    on_confirm: move |_| {
                        let (t, i) = (del_table.clone(), del_id.clone());
                        busy.set(true);
                        spawn(async move {
                            match delete_records(t, vec![i.clone()]).await {
                                Ok(trashed) => {
                                    state.record(Action::Records { ids: vec![i.clone()], batch: trashed.batch_id.clone(), deleted: true });
                                    state.remove_records(&[i]);
                                    toasts.show(trashed.message, Some(trashed.batch_id));
                                    drawer.close();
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
}
