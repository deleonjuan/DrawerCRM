//! Keyboard navigation of the grid: which key moves where (pure, tested) and what each field type
//! does when its cell is edited.
use dioxus::prelude::Key;

use crate::models::FieldType;

/// Rows PageUp / PageDown jump.
pub const PAGE_ROWS: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Left,
    Right,
    Up,
    Down,
    /// Tab: right, wrapping to the first column of the next row.
    TabNext,
    /// Shift+Tab: left, wrapping to the last column of the previous row.
    TabPrev,
    FirstCol,
    LastCol,
    FirstRow,
    LastRow,
    PageUp,
    PageDown,
}

/// The new `(row, col)` after `nav`, kept inside a `rows × cols` grid (an empty grid stays at 0,0).
pub fn next_pos(nav: Nav, row: usize, col: usize, rows: usize, cols: usize) -> (usize, usize) {
    if rows == 0 || cols == 0 {
        return (0, 0);
    }
    let (last_r, last_c) = (rows - 1, cols - 1);
    let (row, col) = (row.min(last_r), col.min(last_c));
    match nav {
        Nav::Left => (row, col.saturating_sub(1)),
        Nav::Right => (row, (col + 1).min(last_c)),
        Nav::Up => (row.saturating_sub(1), col),
        Nav::Down => ((row + 1).min(last_r), col),
        Nav::TabNext if col < last_c => (row, col + 1),
        Nav::TabNext if row < last_r => (row + 1, 0),
        Nav::TabNext => (row, col),
        Nav::TabPrev if col > 0 => (row, col - 1),
        Nav::TabPrev if row > 0 => (row - 1, last_c),
        Nav::TabPrev => (row, col),
        Nav::FirstCol => (row, 0),
        Nav::LastCol => (row, last_c),
        Nav::FirstRow => (0, col),
        Nav::LastRow => (last_r, col),
        Nav::PageUp => (row.saturating_sub(PAGE_ROWS), col),
        Nav::PageDown => ((row + PAGE_ROWS).min(last_r), col),
    }
}

/// The movement a key asks for (`cmd`: Cmd on a Mac, Ctrl elsewhere).
pub fn nav_for(key: &Key, cmd: bool, shift: bool) -> Option<Nav> {
    Some(match key {
        Key::ArrowLeft if cmd => Nav::FirstCol,
        Key::ArrowRight if cmd => Nav::LastCol,
        Key::ArrowUp if cmd => Nav::FirstRow,
        Key::ArrowDown if cmd => Nav::LastRow,
        Key::ArrowLeft => Nav::Left,
        Key::ArrowRight => Nav::Right,
        Key::ArrowUp => Nav::Up,
        Key::ArrowDown => Nav::Down,
        Key::Tab if shift => Nav::TabPrev,
        Key::Tab => Nav::TabNext,
        Key::PageUp => Nav::PageUp,
        Key::PageDown => Nav::PageDown,
        _ => return None,
    })
}

/// How a cell is edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An input; typing starts it with that character.
    Text,
    /// Enter or Space flips it.
    Toggle,
    /// Number keys set it.
    Rating,
    /// Enter or Space opens its picker.
    Popup,
    /// Computed or automatic: nothing to edit.
    ReadOnly,
}

pub fn kind_of(t: FieldType) -> Kind {
    match t {
        FieldType::Checkbox => Kind::Toggle,
        FieldType::Rating => Kind::Rating,
        FieldType::SingleSelect | FieldType::MultipleSelect | FieldType::Link => Kind::Popup,
        t if !t.is_plain() => Kind::ReadOnly,
        _ => Kind::Text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_stop_at_the_edges() {
        assert_eq!(next_pos(Nav::Left, 2, 0, 5, 4), (2, 0));
        assert_eq!(next_pos(Nav::Up, 0, 1, 5, 4), (0, 1));
        assert_eq!(next_pos(Nav::Right, 1, 3, 5, 4), (1, 3));
        assert_eq!(next_pos(Nav::Down, 4, 1, 5, 4), (4, 1));
        assert_eq!(next_pos(Nav::Down, 1, 1, 5, 4), (2, 1));
    }

    #[test]
    fn tab_wraps_between_rows() {
        assert_eq!(next_pos(Nav::TabNext, 0, 3, 5, 4), (1, 0));
        assert_eq!(next_pos(Nav::TabNext, 4, 3, 5, 4), (4, 3)); // nothing after the last cell
        assert_eq!(next_pos(Nav::TabPrev, 2, 0, 5, 4), (1, 3));
        assert_eq!(next_pos(Nav::TabPrev, 0, 0, 5, 4), (0, 0));
        assert_eq!(next_pos(Nav::TabNext, 1, 1, 5, 4), (1, 2));
    }

    #[test]
    fn cmd_arrows_and_pages() {
        assert_eq!(next_pos(Nav::FirstCol, 2, 3, 5, 4), (2, 0));
        assert_eq!(next_pos(Nav::LastCol, 2, 0, 5, 4), (2, 3));
        assert_eq!(next_pos(Nav::FirstRow, 3, 1, 5, 4), (0, 1));
        assert_eq!(next_pos(Nav::LastRow, 0, 1, 5, 4), (4, 1));
        assert_eq!(next_pos(Nav::PageDown, 0, 0, 100, 2), (PAGE_ROWS, 0));
        assert_eq!(next_pos(Nav::PageUp, 3, 0, 100, 2), (0, 0));
        assert_eq!(next_pos(Nav::PageDown, 95, 0, 100, 2), (99, 0));
    }

    #[test]
    fn empty_grid_and_stale_positions() {
        assert_eq!(next_pos(Nav::Down, 0, 0, 0, 3), (0, 0));
        assert_eq!(next_pos(Nav::Right, 0, 0, 3, 0), (0, 0));
        // A position past the end (rows were deleted) is pulled back in first.
        assert_eq!(next_pos(Nav::Up, 9, 9, 3, 3), (1, 2));
    }

    #[test]
    fn keys() {
        assert_eq!(nav_for(&Key::ArrowDown, true, false), Some(Nav::LastRow));
        assert_eq!(nav_for(&Key::Tab, false, true), Some(Nav::TabPrev));
        assert_eq!(nav_for(&Key::Enter, false, false), None);
        assert_eq!(kind_of(FieldType::Checkbox), Kind::Toggle);
        assert_eq!(kind_of(FieldType::Rollup), Kind::ReadOnly);
        assert_eq!(kind_of(FieldType::Email), Kind::Text);
    }
}
