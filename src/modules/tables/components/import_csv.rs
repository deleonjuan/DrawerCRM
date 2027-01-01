//! Import a CSV into the open table: pick a file, match its columns to fields (by name to start
//! with), then the rows go in through paste, so values are read per field type, new select choices
//! are added and unreadable cells are reported. One undo removes the whole import.
use std::collections::HashSet;

use dioxus::prelude::*;

use crate::components::button::{Button, ButtonVariant};
use crate::components::dialog::Dialog;
use crate::components::toast::use_toasts;
use crate::models::FieldDto;
use crate::modules::tables::helpers::tsv::parse_file;
use crate::modules::tables::hooks::{use_table_state, Action};
use crate::modules::tables::queries::paste_cells;

/// What one paste call takes (the server's limit).
const MAX_CELLS: usize = 10_000;
const MAX_ROWS: usize = 100_000;

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// "Company name" matches a field called "company  Name".
fn same_name(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().split_whitespace().collect::<String>();
    norm(a) == norm(b)
}

/// A table to open the import dialog on, set from outside the table page (the sidebar).
pub static PENDING_IMPORT: GlobalSignal<Option<String>> = Signal::global(|| None);

#[component]
pub fn ImportCsvDialog(on_close: EventHandler) -> Element {
    let state = use_table_state();
    let toasts = use_toasts();
    // Only fields that hold what you type; formulas, lookups and auto fields can't be imported into.
    let fields: Vec<FieldDto> =
        state.data.read().as_ref().map(|d| d.table.fields.iter().filter(|f| !f.field_type.is_computed()).cloned().collect()).unwrap_or_default();
    // The file's rows, the first being its column names.
    let mut rows = use_signal(Vec::<Vec<String>>::new);
    // Per column: the field it goes to, or None to skip it.
    let mut mapping = use_signal(Vec::<Option<String>>::new);
    let mut file_name = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut done = use_signal(|| 0usize);
    let mut error = use_signal(|| None::<String>);

    let match_fields = fields.clone();
    let pick = move |e: Event<FormData>| {
        let fields = match_fields.clone();
        async move {
            let Some(file) = e.files().into_iter().next() else { return };
            error.set(None);
            rows.set(Vec::new());
            let Ok(text) = file.read_string().await else {
                return error.set(Some("Couldn't read that file as text. Save it as CSV (UTF-8) and try again.".into()));
            };
            let parsed = parse_file(&text);
            match parsed.len() {
                0 => return error.set(Some("The file is empty.".into())),
                1 => return error.set(Some("The file only has column names, no rows.".into())),
                n if n - 1 > MAX_ROWS => return error.set(Some(format!("That's {} rows; at most {MAX_ROWS} at a time.", n - 1))),
                _ => {}
            }
            let mut taken = HashSet::new();
            let auto = parsed[0]
                .iter()
                .map(|h| fields.iter().find(|f| same_name(&f.name, h) && taken.insert(f.id.clone())).map(|f| f.id.clone()))
                .collect();
            file_name.set(file.name());
            mapping.set(auto);
            rows.set(parsed);
        }
    };

    let run = move |_| {
        let Some(table_id) = state.data.peek().as_ref().map(|d| d.table.id.clone()) else { return };
        let cols: Vec<(usize, String)> = mapping.peek().iter().enumerate().filter_map(|(i, f)| f.clone().map(|f| (i, f))).collect();
        let field_ids: Vec<String> = cols.iter().map(|(_, f)| f.clone()).collect();
        let data: Vec<Vec<String>> =
            rows.peek()[1..].iter().map(|r| cols.iter().map(|(i, _)| r.get(*i).cloned().unwrap_or_default()).collect()).collect();
        let per_chunk = (MAX_CELLS / field_ids.len().max(1)).max(1);
        busy.set(true);
        error.set(None);
        spawn(async move {
            let (mut ids, mut skipped, mut first_skip, mut failed) = (Vec::new(), 0, None, None);
            // Each chunk is its own transaction: if one fails, what came before stays (and can be undone).
            for chunk in data.chunks(per_chunk) {
                match paste_cells(table_id.clone(), field_ids.clone(), vec![], chunk.to_vec(), chunk.len() as u32).await {
                    Ok(res) => {
                        ids.extend(res.new_records.into_iter().map(|r| r.id));
                        skipped += res.skipped.len();
                        first_skip = first_skip.or(res.skipped.into_iter().next());
                        done.set(ids.len());
                    }
                    Err(e) => {
                        failed = Some(e.to_string());
                        break;
                    }
                }
            }
            let n = ids.len();
            if n > 0 {
                state.record(Action::Records { ids, batch: String::new(), deleted: false });
                state.reload_all();
            }
            let mut msg = format!("Imported {n} row{}", plural(n));
            if let Some(why) = first_skip {
                msg.push_str(&format!(" · {skipped} cell{} skipped ({why})", plural(skipped)));
            }
            match failed {
                Some(e) => {
                    error.set(Some(format!("{msg}, then it stopped: {e}")));
                    busy.set(false);
                }
                None => {
                    toasts.show(msg, None);
                    on_close.call(());
                }
            }
        });
    };

    let all = rows.read();
    let header = all.first().cloned().unwrap_or_default();
    let count = all.len().saturating_sub(1);
    let mapped = mapping.read().iter().flatten().count();
    // Up to three values from the column, to tell columns apart.
    let sample = |i: usize| {
        let s: Vec<&str> = all.iter().skip(1).filter_map(|r| r.get(i).map(String::as_str)).filter(|v| !v.trim().is_empty()).take(3).collect();
        if s.is_empty() { "empty".to_string() } else { s.join(", ") }
    };

    rsx! {
        Dialog { title: "Import CSV", on_close: if busy() { None } else { Some(on_close) },
            div { class: "dialog-form",
                if header.is_empty() {
                    p { class: "dialog-text",
                        "Adds the file's rows to this table. Its first row should hold the column names; they're matched to fields by name, and you can change that before importing."
                    }
                    input { class: "csv-file", r#type: "file", accept: ".csv,.tsv,.txt,text/csv", aria_label: "CSV file", onchange: pick }
                } else {
                    p { class: "dialog-text",
                        strong { "{file_name}" }
                        " · {count} row{plural(count)}, {header.len()} column{plural(header.len())}"
                    }
                    div { class: "csv-map", role: "table", aria_label: "Columns to fields",
                        div { class: "csv-map-row csv-map-head", role: "row",
                            span { role: "columnheader", "Column in the file" }
                            span { role: "columnheader", "Goes to field" }
                        }
                        for (i , h) in header.iter().enumerate() {
                            div { key: "{i}", class: "csv-map-row", role: "row",
                                span { class: "csv-col", role: "cell",
                                    span { class: "csv-col-name", if h.trim().is_empty() { "Column {i + 1}" } else { "{h}" } }
                                    span { class: "csv-col-sample", "{sample(i)}" }
                                }
                                select {
                                    class: "tb-select",
                                    role: "cell",
                                    aria_label: "Field for {h}",
                                    disabled: busy(),
                                    onchange: move |e| mapping.write()[i] = Some(e.value()).filter(|v| !v.is_empty()),
                                    option { value: "", selected: mapping.read()[i].is_none(), "Skip" }
                                    for f in fields.iter() {
                                        option {
                                            key: "{f.id}",
                                            value: "{f.id}",
                                            selected: mapping.read()[i].as_deref() == Some(f.id.as_str()),
                                            // A field takes one column.
                                            disabled: mapping.read().iter().enumerate().any(|(j, m)| j != i && m.as_deref() == Some(f.id.as_str())),
                                            "{f.name}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(e) = error() {
                    p { class: "form-error", role: "alert", "{e}" }
                }
                div { class: "dialog-actions",
                    if !header.is_empty() && !busy() {
                        Button {
                            variant: ButtonVariant::Ghost,
                            onclick: move |_| {
                                rows.set(Vec::new());
                                error.set(None);
                            },
                            "Choose another file"
                        }
                    }
                    Button { variant: ButtonVariant::Ghost, disabled: busy(), onclick: move |_| on_close.call(()), "Cancel" }
                    Button {
                        disabled: busy() || mapped == 0,
                        onclick: run,
                        if busy() {
                            "Importing… {done}/{count}"
                        } else {
                            "Import {count} row{plural(count)}"
                        }
                    }
                }
            }
        }
    }
}
