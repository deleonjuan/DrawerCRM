//! Undo and redo of what happens in the grid: cell edits, pastes, clears, and records added or
//! deleted. Per table page (the stacks go with it). Field and view changes are not here.
use dioxus::prelude::*;

use super::TableState;
use crate::models::{CellChange, CellEdit};
use crate::modules::tables::queries::{delete_records, update_cells};
use crate::modules::trash::queries::restore_batch;

const MAX_STEPS: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Cells that changed (an edit, a paste, a clear).
    Cells(Vec<CellChange>),
    /// Records that are in the trash (`deleted`, restorable with `batch`) or back out of it. Undo
    /// and redo both flip it.
    Records { ids: Vec<String>, batch: String, deleted: bool },
    /// A paste that also made records: cells and records move together.
    Both { changes: Vec<CellChange>, ids: Vec<String>, batch: String, deleted: bool },
}

impl TableState {
    /// A new thing the user did: it can be undone, and what was undone before it can't be redone.
    pub fn record(mut self, action: Action) {
        let mut undo = self.undo.write();
        undo.push(action);
        if undo.len() > MAX_STEPS {
            undo.remove(0);
        }
        drop(undo);
        self.redo.write().clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.read().is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.read().is_empty()
    }

    pub fn undo_last(self) {
        self.spawn(async move { self.step(true).await });
    }

    pub fn redo_last(self) {
        self.spawn(async move { self.step(false).await });
    }

    /// Takes the newest action off one stack, applies it, and puts what it became on the other.
    async fn step(mut self, undoing: bool) {
        let popped = if undoing { self.undo.write().pop() } else { self.redo.write().pop() };
        let Some(action) = popped else { return };
        let Some(table_id) = self.table_id() else { return };
        let next = match self.apply(&table_id, action.clone(), undoing).await {
            Ok(a) => a,
            Err(e) => {
                // Put it back so a retry is possible.
                if undoing { self.undo.write().push(action) } else { self.redo.write().push(action) }
                return self.report(e);
            }
        };
        let mut other = if undoing { self.redo } else { self.undo };
        other.write().push(next);
    }

    async fn apply(self, table_id: &str, action: Action, undoing: bool) -> Result<Action, ServerFnError> {
        match action {
            Action::Cells(changes) => {
                self.write_cells(table_id, &changes, undoing).await?;
                Ok(Action::Cells(changes))
            }
            Action::Records { ids, batch, deleted } => {
                let (batch, deleted) = self.flip_records(table_id, &ids, &batch, deleted).await?;
                Ok(Action::Records { ids, batch, deleted })
            }
            Action::Both { changes, ids, batch, deleted } => {
                // Undoing: values first, then the records go; redoing: the records come first.
                if undoing {
                    self.write_cells(table_id, &changes, true).await?;
                }
                let (batch, deleted) = self.flip_records(table_id, &ids, &batch, deleted).await?;
                if !undoing {
                    self.write_cells(table_id, &changes, false).await?;
                }
                Ok(Action::Both { changes, ids, batch, deleted })
            }
        }
    }

    async fn write_cells(mut self, table_id: &str, changes: &[CellChange], undoing: bool) -> Result<(), ServerFnError> {
        let edits = changes
            .iter()
            .map(|c| CellEdit {
                record_id: c.record_id.clone(),
                field_id: c.field_id.clone(),
                value: if undoing { c.before.clone() } else { c.after.clone() },
            })
            .collect();
        for c in update_cells(table_id.to_string(), edits).await? {
            self.set_cell(&c.record_id, &c.field_id, c.after);
        }
        let _ = &mut self;
        Ok(())
    }

    /// Restores records that are in the trash, or trashes ones that aren't. Returns the new state.
    async fn flip_records(self, table_id: &str, ids: &[String], batch: &str, deleted: bool) -> Result<(String, bool), ServerFnError> {
        if deleted {
            restore_batch(batch.to_string()).await?;
            self.reload();
            Ok((String::new(), false))
        } else {
            let t = delete_records(table_id.to_string(), ids.to_vec()).await?;
            self.remove_records(ids);
            Ok((t.batch_id, true))
        }
    }
}
