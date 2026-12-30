use std::rc::Rc;

use dioxus::prelude::*;

use super::grid_keys::{next_pos, Nav};
use crate::modules::tables::hooks::TableState;

/// A cell, by ids so the cursor survives a reload or re-sort (it clears if the record is gone).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellPos {
    pub record_id: String,
    pub field_id: String,
}

/// How an editor starts: with the cell's text, or with a typed character replacing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditStart {
    Keep,
    Replace(String),
}

/// Where the cursor goes when an edit ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Stay on the cell and give the grid the keyboard back.
    Stay,
    Down,
    Right,
    Left,
    /// The editor lost focus to something else: don't take the keyboard back.
    Blur,
}

/// The grid's cursor (client only, nothing saved). Separate from `TableState` so moving it doesn't
/// re-render the toolbar; each cell watches only whether it is the active one.
#[derive(Clone, Copy)]
pub struct GridCursor {
    pub active: Signal<Option<CellPos>>,
    pub editing: Signal<Option<EditStart>>,
    /// The scroll container (the key handler lives there).
    pub focus: Signal<Option<Rc<MountedData>>>,
    /// True while that container itself has the focus (not an editor or a header input inside it).
    pub has_focus: Signal<bool>,
}

pub fn provide_grid_cursor() -> GridCursor {
    let active = use_signal(|| None);
    let editing = use_signal(|| None);
    let focus = use_signal(|| None);
    let has_focus = use_signal(|| false);
    use_context_provider(|| GridCursor { active, editing, focus, has_focus })
}

pub fn use_grid_cursor() -> GridCursor {
    use_context::<GridCursor>()
}

/// Ids of the shown rows and columns, and the active cell's place in them.
struct Layout {
    rows: Vec<String>,
    cols: Vec<String>,
    at: Option<(usize, usize)>,
}

fn layout(state: TableState, active: Option<&CellPos>) -> Layout {
    let data = state.data.peek();
    let Some(d) = data.as_ref() else { return Layout { rows: vec![], cols: vec![], at: None } };
    let rows: Vec<String> = d.records.iter().map(|r| r.id.clone()).collect();
    let cols: Vec<String> = d.visible_fields().iter().map(|f| f.id.clone()).collect();
    let at = active.and_then(|p| Some((rows.iter().position(|r| *r == p.record_id)?, cols.iter().position(|c| *c == p.field_id)?)));
    Layout { rows, cols, at }
}

impl GridCursor {
    pub fn activate(mut self, pos: CellPos) {
        self.active.set(Some(pos));
    }

    pub fn clear(mut self) {
        self.active.set(None);
        self.editing.set(None);
    }

    pub fn is_editing(&self) -> bool {
        self.editing.peek().is_some()
    }

    /// Moves the active cell (the first cell when there is none yet) and scrolls it into view.
    pub fn go(mut self, state: TableState, nav: Nav) {
        let l = layout(state, self.active.peek().as_ref());
        if l.rows.is_empty() || l.cols.is_empty() {
            return;
        }
        let (r, c) = l.at.map_or((0, 0), |(r, c)| next_pos(nav, r, c, l.rows.len(), l.cols.len()));
        let pos = CellPos { record_id: l.rows[r].clone(), field_id: l.cols[c].clone() };
        scroll_into_view(&pos);
        self.active.set(Some(pos));
    }

    /// The active cell, if it is still in the grid.
    pub fn current(self, state: TableState) -> Option<CellPos> {
        let active = self.active.peek().clone();
        let l = layout(state, active.as_ref());
        l.at.and(active)
    }

    /// An editor finished (saved or cancelled): close it, move as asked and take the keyboard back.
    pub fn finish_edit(mut self, state: TableState, mv: Move) {
        self.editing.set(None);
        match mv {
            Move::Down => self.go(state, Nav::Down),
            Move::Right => self.go(state, Nav::TabNext),
            Move::Left => self.go(state, Nav::TabPrev),
            Move::Stay | Move::Blur => {}
        }
        if mv != Move::Blur {
            self.refocus();
        }
    }

    pub fn refocus(self) {
        if let Some(el) = self.focus.peek().clone() {
            spawn(async move {
                let _ = el.set_focus(true).await;
            });
        }
    }
}

/// Keeps the cell visible under the sticky header and frozen columns (see `scroll-padding` in table.css).
fn scroll_into_view(pos: &CellPos) {
    let id = format!("c-{}-{}", pos.record_id, pos.field_id);
    let _ = document::eval(&format!(
        "document.getElementById('{id}')?.scrollIntoView({{block:'nearest',inline:'nearest'}})"
    ));
}
