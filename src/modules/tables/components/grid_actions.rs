//! Copy, clear and paste on a range of cells, and the undo records they leave.
use dioxus::prelude::*;

use super::grid_cursor::GridCursor;
use super::grid_keys::{kind_of, Kind};
use crate::components::toast::Toasts;
use crate::models::{display, CellChange, CellEdit, CellValue, FieldDto};
use crate::modules::tables::helpers::tsv::{parse_tsv, to_tsv};
use crate::modules::tables::hooks::{Action, TableState};
use crate::modules::tables::queries::{paste_cells, update_cells};

/// The cells of a range as the grid holds them: `(field, value)` per record id and field id.
fn value_at(state: TableState, record_id: &str, field_id: &str) -> Option<(FieldDto, CellValue)> {
    let data = state.data.peek();
    let d = data.as_ref()?;
    let field = d.table.fields.iter().find(|f| f.id == field_id)?.clone();
    let value = d.records.iter().find(|r| r.id == record_id)?.cells.get(field_id).cloned().unwrap_or(CellValue::Null);
    Some((field, value))
}

/// Puts the selected cells on the clipboard as tab-separated text; `cut` also clears them.
pub fn copy_range(state: TableState, cursor: GridCursor, toasts: Toasts, cut: bool) {
    let Some(range) = cursor.range(state) else { return };
    let rows: Vec<Vec<String>> = range
        .rows
        .iter()
        .map(|r| {
            range
                .cols
                .iter()
                .map(|c| value_at(state, r, c).and_then(|(f, v)| display(&f, &v)).unwrap_or_default())
                .collect()
        })
        .collect();
    let text = to_tsv(&rows);
    // The clipboard API where the webview allows it, else the old copy command.
    let ev = document::eval(
        r#"const t = await dioxus.recv();
           try { await navigator.clipboard.writeText(t); }
           catch (_) { const a = document.createElement('textarea'); a.value = t; document.body.appendChild(a); a.select(); document.execCommand('copy'); a.remove(); }"#,
    );
    let _ = ev.send(text);
    let n = range.cells();
    toasts.show(format!("{} {n} cell{}", if cut { "Cut" } else { "Copied" }, if n == 1 { "" } else { "s" }), None);
    if cut {
        clear_range(state, cursor);
    }
}

/// Empties the selected cells (the ones that can be edited), as one undoable step.
pub fn clear_range(state: TableState, cursor: GridCursor) {
    let Some(range) = cursor.range(state) else { return };
    let Some(table_id) = state.data.peek().as_ref().map(|d| d.table.id.clone()) else { return };
    let mut edits = Vec::new();
    for r in &range.rows {
        for c in &range.cols {
            let Some((f, v)) = value_at(state, r, c) else { continue };
            let kind = kind_of(f.field_type);
            if kind == Kind::ReadOnly || v == CellValue::Null {
                continue;
            }
            let value = if kind == Kind::Toggle { CellValue::Bool(false) } else { CellValue::Null };
            edits.push(CellEdit { record_id: r.clone(), field_id: c.clone(), value });
        }
    }
    if edits.is_empty() {
        return;
    }
    state.spawn(async move {
        match update_cells(table_id, edits).await {
            Ok(changes) => apply_changes(state, changes, None),
            Err(e) => state.report(e),
        }
    });
}

/// Shows changed cells in the grid and makes them one undo step (with `new` records if a paste made some).
fn apply_changes(state: TableState, changes: Vec<CellChange>, new_ids: Option<Vec<String>>) {
    for c in &changes {
        state.set_cell(&c.record_id, &c.field_id, c.after.clone());
    }
    match new_ids {
        Some(ids) if !ids.is_empty() => state.record(Action::Both { changes, ids, batch: String::new(), deleted: false }),
        _ if !changes.is_empty() => state.record(Action::Cells(changes)),
        _ => {}
    }
}

/// What a paste will do, worked out from the clipboard and the selection (so it can be confirmed).
pub struct PastePlan {
    pub rows: Vec<Vec<String>>,
    pub field_ids: Vec<String>,
    pub record_ids: Vec<String>,
    /// Records the paste adds because it has more rows than the table.
    pub new_rows: u32,
    /// Columns of the pasted block that fall past the last field.
    pub dropped_cols: usize,
}

/// One value onto a selected range fills it; a block goes right and down from the range's top-left
/// cell, past the last column dropped and past the last row into new records.
pub fn plan_paste(state: TableState, cursor: GridCursor, text: &str) -> Option<PastePlan> {
    let mut rows = parse_tsv(text);
    if rows.is_empty() {
        return None;
    }
    let range = cursor.range(state)?;
    if rows.len() == 1 && rows[0].len() == 1 && range.cells() > 1 {
        let v = rows[0][0].clone();
        return Some(PastePlan {
            rows: vec![vec![v; range.cols.len()]; range.rows.len()],
            field_ids: range.cols,
            record_ids: range.rows,
            new_rows: 0,
            dropped_cols: 0,
        });
    }
    let (all_rows, all_cols): (Vec<String>, Vec<String>) = {
        let data = state.data.peek();
        let d = data.as_ref()?;
        (d.records.iter().map(|r| r.id.clone()).collect(), d.visible_fields().iter().map(|f| f.id.clone()).collect())
    };
    let (h, w) = (rows.len(), rows.iter().map(Vec::len).max().unwrap_or(0));
    let col_end = (range.col0 + w).min(all_cols.len());
    let row_end = (range.row0 + h).min(all_rows.len());
    let field_ids = all_cols[range.col0..col_end].to_vec();
    for r in &mut rows {
        r.truncate(field_ids.len());
    }
    Some(PastePlan {
        rows,
        field_ids,
        record_ids: all_rows[range.row0..row_end].to_vec(),
        new_rows: (range.row0 + h).saturating_sub(all_rows.len()) as u32,
        dropped_cols: (range.col0 + w).saturating_sub(all_cols.len()),
    })
}

pub async fn run_paste(state: TableState, plan: PastePlan, toasts: Toasts) {
    let Some(table_id) = state.data.peek().as_ref().map(|d| d.table.id.clone()) else { return };
    let dropped = plan.dropped_cols;
    match paste_cells(table_id, plan.field_ids, plan.record_ids, plan.rows, plan.new_rows).await {
        Ok(res) => {
            let (n, skipped) = (res.changes.len(), res.skipped.len());
            let new_ids: Vec<String> = res.new_records.iter().map(|r| r.id.clone()).collect();
            for r in res.new_records {
                state.push_record(r);
            }
            apply_changes(state, res.changes, Some(new_ids));
            if res.new_choices > 0 {
                state.reload_all(); // the selects have new choices
            }
            let mut msg = format!("Pasted {n} cell{}", if n == 1 { "" } else { "s" });
            if skipped > 0 {
                msg.push_str(&format!(" · {skipped} skipped ({})", res.skipped[0]));
            }
            if dropped > 0 {
                msg.push_str(&format!(" · {dropped} column{} didn't fit", if dropped == 1 { "" } else { "s" }));
            }
            toasts.show(msg, None);
        }
        Err(e) => state.report(e),
    }
}
