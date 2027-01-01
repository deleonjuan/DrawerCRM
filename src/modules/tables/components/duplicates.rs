//! Find duplicates (plan 24): pick the fields to compare, see the groups of records that share
//! them, and merge a group choosing, field by field, which record's value to keep.
use dioxus::prelude::*;

use crate::components::button::{Button, ButtonVariant};
use crate::components::dialog::Dialog;
use crate::components::toast::use_toasts;
use crate::models::{display, DuplicateGroup, FieldDto, FieldType, RecordDto};
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::{find_duplicates, merge_records};

/// Fields worth comparing and merging: the ones you type into (not links, formulas or auto fields).
fn comparable(f: &FieldDto) -> bool {
    f.field_type != FieldType::Link && !f.field_type.is_computed() && f.field_type.system_column().is_none()
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn shown(f: &FieldDto, r: &RecordDto) -> Option<String> {
    r.cells.get(&f.id).and_then(|v| display(f, v)).filter(|s| !s.trim().is_empty())
}

fn title(fields: &[FieldDto], r: &RecordDto) -> String {
    fields.iter().find(|f| f.is_primary).and_then(|p| shown(p, r)).unwrap_or_else(|| format!("Record {}", r.auto_number))
}

/// Per field where the records differ: which record's value is kept (the keeper's, or the first
/// one that has a value).
fn default_choices(fields: &[FieldDto], records: &[RecordDto], keep: usize) -> Vec<(String, usize)> {
    fields
        .iter()
        .filter(|f| {
            let vals: Vec<Option<String>> = records.iter().map(|r| shown(f, r)).collect();
            vals.iter().any(Option::is_some) && vals.iter().any(|v| v != &vals[0])
        })
        .map(|f| {
            let from = if shown(f, &records[keep]).is_some() { keep } else { records.iter().position(|r| shown(f, r).is_some()).unwrap_or(keep) };
            (f.id.clone(), from)
        })
        .collect()
}

#[component]
pub fn DuplicatesDialog(on_close: EventHandler) -> Element {
    let state = use_table_state();
    let toasts = use_toasts();
    let all_fields: Vec<FieldDto> = state.data.read().as_ref().map(|d| d.table.fields.clone()).unwrap_or_default();
    let fields: Vec<FieldDto> = all_fields.iter().filter(|f| comparable(f)).cloned().collect();
    // Email and phone fields to start with, else the primary field.
    let start = fields.clone();
    let mut chosen = use_signal(move || {
        let contact: Vec<String> =
            start.iter().filter(|f| matches!(f.field_type, FieldType::Email | FieldType::Phone)).map(|f| f.id.clone()).collect();
        if contact.is_empty() { start.iter().filter(|f| f.is_primary).map(|f| f.id.clone()).collect() } else { contact }
    });
    let mut any = use_signal(|| true);
    let mut groups = use_signal(|| None::<Vec<DuplicateGroup>>);
    // The group being merged, the keeper's position in it and the chosen source per differing field.
    let mut merging = use_signal(|| None::<usize>);
    let mut keep = use_signal(|| 0usize);
    let mut choices = use_signal(Vec::<(String, usize)>::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let table_id = move || state.data.peek().as_ref().map(|d| d.table.id.clone());

    let search = move |_| {
        let Some(t) = table_id() else { return };
        busy.set(true);
        error.set(None);
        spawn(async move {
            match find_duplicates(t, chosen(), any()).await {
                Ok(g) => groups.set(Some(g)),
                Err(e) => error.set(Some(e.to_string())),
            }
            busy.set(false);
        });
    };

    let merge_fields = fields.clone();
    // A Callback so the merge handler and each row's button can share it (it holds the fields).
    let open_group = use_callback(move |i: usize| {
        let recs = groups.peek().as_ref().and_then(|g| g.get(i)).map(|g| g.records.clone()).unwrap_or_default();
        keep.set(0);
        choices.set(default_choices(&merge_fields, &recs, 0));
        error.set(None);
        merging.set(Some(i));
    });
    let mut dismiss = move |i: usize| {
        if let Some(g) = groups.write().as_mut() {
            g.remove(i);
        }
    };

    let run_merge = move |_| {
        let (Some(t), Some(i)) = (table_id(), merging()) else { return };
        let Some(recs) = groups.peek().as_ref().and_then(|g| g.get(i)).map(|g| g.records.clone()) else { return };
        let k = keep();
        let keep_id = recs[k].id.clone();
        let others: Vec<String> = recs.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, r)| r.id.clone()).collect();
        let picks: Vec<(String, String)> = choices().into_iter().map(|(f, j)| (f, recs[j].id.clone())).collect();
        busy.set(true);
        error.set(None);
        spawn(async move {
            match merge_records(t, keep_id, others, picks).await {
                Ok(done) => {
                    toasts.show(done.message, Some(done.batch_id));
                    state.reload_all();
                    dismiss(i);
                    // On to the next group, if there is one.
                    let left = groups.peek().as_ref().map(|g| g.len()).unwrap_or(0);
                    if left > 0 { open_group.call(i.min(left - 1)) } else { merging.set(None) }
                }
                Err(e) => error.set(Some(e.to_string())),
            }
            busy.set(false);
        });
    };

    let close = if busy() { None } else { Some(on_close) };
    let list = groups();

    // Step 3: merge one group.
    if let (Some(i), Some(list)) = (merging(), list.as_ref()) {
        let Some(group) = list.get(i).cloned() else { return rsx! {} };
        let recs = group.records.clone();
        let rows: Vec<(FieldDto, usize)> =
            choices().into_iter().filter_map(|(id, j)| fields.iter().find(|f| f.id == id).map(|f| (f.clone(), j))).collect();
        let same = fields.iter().filter(|f| recs.iter().any(|r| shown(f, r).is_some())).count().saturating_sub(rows.len());
        let key_fields = fields.clone();
        return rsx! {
            Dialog { title: "Merge {recs.len()} records", on_close: close,
                div { class: "dialog-form",
                    p { class: "dialog-text", "Pick the record to keep and, where they differ, which value it keeps." }
                    div { class: "dup-merge", role: "table", aria_label: "Values to keep",
                        div { class: "dup-row dup-head", role: "row", style: "--cols: {recs.len()}",
                            span { role: "columnheader", "Keep" }
                            for (j , r) in recs.iter().enumerate() {
                                label { key: "{r.id}", class: "dup-cell", role: "columnheader",
                                    input {
                                        r#type: "radio",
                                        name: "dup-keep",
                                        checked: keep() == j,
                                        disabled: busy(),
                                        onchange: {
                                            let (recs, fields) = (recs.clone(), key_fields.clone());
                                            move |_| {
                                                keep.set(j);
                                                choices.set(default_choices(&fields, &recs, j));
                                            }
                                        },
                                    }
                                    strong { "{title(&key_fields, r)}" }
                                }
                            }
                        }
                        for (f , from) in rows {
                            div { key: "{f.id}", class: "dup-row", role: "row", style: "--cols: {recs.len()}",
                                span { class: "dup-field", role: "rowheader", "{f.name}" }
                                for (j , r) in recs.iter().enumerate() {
                                    label { key: "{r.id}", class: "dup-cell", role: "cell",
                                        input {
                                            r#type: "radio",
                                            name: "dup-{f.id}",
                                            checked: from == j,
                                            disabled: busy(),
                                            onchange: {
                                                let id = f.id.clone();
                                                move |_| {
                                                    if let Some(c) = choices.write().iter_mut().find(|(fid, _)| *fid == id) {
                                                        c.1 = j;
                                                    }
                                                }
                                            },
                                        }
                                        match shown(&f, r) {
                                            Some(v) => rsx! { span { "{v}" } },
                                            None => rsx! { span { class: "dup-empty", "empty" } },
                                        }
                                    }
                                }
                            }
                        }
                    }
                    p { class: "dialog-text dup-note",
                        if same > 0 { "{same} other field{plural(same)} hold the same value in every record. " }
                        "Links of all the records are combined and their notes move to the kept one. The others go to the trash; restoring them brings them back without those links and notes."
                    }
                    if let Some(e) = error() {
                        p { class: "form-error", role: "alert", "{e}" }
                    }
                    div { class: "dialog-actions",
                        Button { variant: ButtonVariant::Ghost, disabled: busy(), onclick: move |_| merging.set(None), "Back" }
                        Button { disabled: busy(), onclick: run_merge, if busy() { "Merging…" } else { "Merge" } }
                    }
                }
            }
        };
    }

    rsx! {
        Dialog { title: "Find duplicates", on_close: close,
            div { class: "dialog-form",
                match list {
                    // Step 1: what to compare.
                    None => rsx! {
                        p { class: "dialog-text", "Records match when these fields hold the same value (ignoring case, spaces and accents; phones by their digits)." }
                        fieldset { class: "dup-fields",
                            legend { "Compare" }
                            for f in fields.iter() {
                                label { key: "{f.id}", class: "dup-check",
                                    input {
                                        r#type: "checkbox",
                                        checked: chosen.read().contains(&f.id),
                                        onchange: {
                                            let id = f.id.clone();
                                            move |e: Event<FormData>| {
                                                let mut c = chosen.write();
                                                c.retain(|x| *x != id);
                                                if e.checked() {
                                                    c.push(id.clone());
                                                }
                                            }
                                        },
                                    }
                                    "{f.name}"
                                }
                            }
                        }
                        fieldset { class: "dup-fields",
                            legend { "Match when" }
                            label { class: "dup-check",
                                input { r#type: "radio", name: "dup-mode", checked: any(), onchange: move |_| any.set(true) }
                                "Any of them is the same"
                            }
                            label { class: "dup-check",
                                input { r#type: "radio", name: "dup-mode", checked: !any(), onchange: move |_| any.set(false) }
                                "All of them are the same"
                            }
                        }
                    },
                    // Step 2: the groups.
                    Some(list) if list.is_empty() => rsx! {
                        p { class: "dialog-text", "No duplicates found." }
                    },
                    Some(list) => rsx! {
                        p { class: "dialog-text", "{list.len()} group{plural(list.len())} of possible duplicates." }
                        ul { class: "dup-list",
                            for (i , g) in list.iter().enumerate() {
                                li { key: "{g.records[0].id}", class: "dup-group",
                                    div { class: "dup-group-text",
                                        strong { "{g.key}" }
                                        span { class: "dup-group-names",
                                            "{g.records.len()} records · "
                                            {g.records.iter().map(|r| title(&all_fields, r)).collect::<Vec<_>>().join(", ")}
                                        }
                                    }
                                    Button { variant: ButtonVariant::Ghost, onclick: move |_| dismiss(i), "Not duplicates" }
                                    Button { onclick: move |_| open_group.call(i), "Merge…" }
                                }
                            }
                        }
                    },
                }
                if let Some(e) = error() {
                    p { class: "form-error", role: "alert", "{e}" }
                }
                div { class: "dialog-actions",
                    if groups.read().is_some() {
                        Button { variant: ButtonVariant::Ghost, onclick: move |_| groups.set(None), "Change fields" }
                        Button { onclick: move |_| on_close.call(()), "Done" }
                    } else {
                        Button { variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()), "Cancel" }
                        Button { disabled: busy() || chosen.read().is_empty(), onclick: search,
                            if busy() { "Searching…" } else { "Find duplicates" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CellValue;
    use std::collections::HashMap;

    #[test]
    fn defaults_keep_the_keepers_values_and_fill_empties() {
        let f = |id: &str| FieldDto { id: id.into(), table_id: String::new(), name: id.into(), field_type: FieldType::SingleLineText, options: None, is_primary: false, order: 0.0, has_error: false };
        let rec = |vals: &[(&str, &str)]| RecordDto {
            id: String::new(),
            auto_number: 1,
            cells: vals.iter().map(|(k, v)| (k.to_string(), CellValue::Text(v.to_string()))).collect::<HashMap<_, _>>(),
        };
        let fields = vec![f("a"), f("b"), f("c")];
        let recs = vec![rec(&[("a", "x"), ("c", "same")]), rec(&[("a", "y"), ("b", "z"), ("c", "same")])];
        assert_eq!(default_choices(&fields, &recs, 0), vec![("a".to_string(), 0), ("b".to_string(), 1)]);
        assert_eq!(default_choices(&fields, &recs, 1), vec![("a".to_string(), 1), ("b".to_string(), 1)]);
    }
}
