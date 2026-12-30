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
    /// Where the active cell is, as (row, column) in what is shown now.
    pub at: Signal<Option<(usize, usize)>>,
    /// The other corner of a selected range (the active cell is one corner); None = one cell.
    pub anchor: Signal<Option<(usize, usize)>>,
}

pub fn provide_grid_cursor() -> GridCursor {
    let active = use_signal(|| None);
    let editing = use_signal(|| None);
    let focus = use_signal(|| None);
    let has_focus = use_signal(|| false);
    let at = use_signal(|| None);
    let anchor = use_signal(|| None);
    use_context_provider(|| GridCursor { active, editing, focus, has_focus, at, anchor })
}

pub fn use_grid_cursor() -> GridCursor {
    use_context::<GridCursor>()
}

/// A rectangle of cells: the record ids of its rows and field ids of its columns, from `(row0, col0)`.
#[derive(Clone, Debug)]
pub struct Range {
    pub rows: Vec<String>,
    pub cols: Vec<String>,
    pub row0: usize,
    pub col0: usize,
}

impl Range {
    pub fn cells(&self) -> usize {
        self.rows.len() * self.cols.len()
    }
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
    /// Makes one cell the only active one (no range).
    pub fn activate(mut self, pos: CellPos, ix: (usize, usize)) {
        self.active.set(Some(pos));
        self.at.set(Some(ix));
        self.anchor.set(None);
    }

    /// Makes the range run from the anchor (the active cell until now) to this cell.
    pub fn extend_to(mut self, pos: CellPos, ix: (usize, usize)) {
        if self.anchor.peek().is_none() {
            let from = *self.at.peek();
            self.anchor.set(from.or(Some(ix)));
        }
        self.active.set(Some(pos));
        self.at.set(Some(ix));
    }

    pub fn clear(mut self) {
        self.active.set(None);
        self.at.set(None);
        self.anchor.set(None);
        self.editing.set(None);
    }

    pub fn is_editing(&self) -> bool {
        self.editing.peek().is_some()
    }

    /// Moves the active cell (the first cell when there is none yet) and scrolls it into view.
    /// `extend` (Shift+arrows) grows the range instead of moving it.
    pub fn go(mut self, state: TableState, nav: Nav, extend: bool) {
        let l = layout(state, self.active.peek().as_ref());
        if l.rows.is_empty() || l.cols.is_empty() {
            return;
        }
        let (r, c) = l.at.map_or((0, 0), |(r, c)| next_pos(nav, r, c, l.rows.len(), l.cols.len()));
        let pos = CellPos { record_id: l.rows[r].clone(), field_id: l.cols[c].clone() };
        scroll_into_view(&pos);
        if extend {
            self.extend_to(pos, (r, c));
        } else {
            self.activate(pos, (r, c));
        }
    }

    /// Every loaded cell (Cmd+A).
    pub fn select_all(mut self, state: TableState) {
        let l = layout(state, None);
        if l.rows.is_empty() || l.cols.is_empty() {
            return;
        }
        let last = (l.rows.len() - 1, l.cols.len() - 1);
        self.anchor.set(Some((0, 0)));
        self.at.set(Some(last));
        self.active.set(Some(CellPos { record_id: l.rows[last.0].clone(), field_id: l.cols[last.1].clone() }));
    }

    /// The selected cells as ids: the shown rows and columns of the rectangle (one cell if no range).
    pub fn range(self, state: TableState) -> Option<Range> {
        let active = self.active.peek().clone();
        let l = layout(state, active.as_ref());
        let (r, c) = l.at?;
        let (ar, ac) = self.anchor.peek().unwrap_or((r, c));
        let (r0, r1, c0, c1) = (r.min(ar), r.max(ar).min(l.rows.len() - 1), c.min(ac), c.max(ac).min(l.cols.len() - 1));
        Some(Range { rows: l.rows[r0..=r1].to_vec(), cols: l.cols[c0..=c1].to_vec(), row0: r0, col0: c0 })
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
            Move::Down => self.go(state, Nav::Down, false),
            Move::Right => self.go(state, Nav::TabNext, false),
            Move::Left => self.go(state, Nav::TabPrev, false),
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
