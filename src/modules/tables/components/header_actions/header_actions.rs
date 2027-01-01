use dioxus::prelude::*;

use super::add_record_button::AddRecordButton;
use super::filter_menu::FilterMenu;
use super::group_menu::GroupMenu;
use super::hide_fields_menu::HideFieldsMenu;
use super::sort_menu::SortMenu;
use super::selection_bar::SelectionBar;
use super::table_search::TableSearch;
use super::undo_bar::UndoBar;
use super::super::view_menu::ViewMoreMenu;
use crate::components::button_group::ButtonGroup;
use crate::models::ViewType;
use crate::modules::tables::hooks::use_table_state;

#[component]
pub fn TableHeaderActions() -> Element {
    let state = use_table_state();
    let Some((table_id, view_type)) = state.data.read().as_ref().map(|d| (d.table.id.clone(), d.view.view_type)) else {
        return rsx! {};
    };
    // Boards and calendars have no rows to tick or group: only the view's own ⋯ menu.
    let board = view_type != ViewType::Grid;

    rsx! {
        AddRecordButton { table_id: table_id.clone() }
        UndoBar {}
        ButtonGroup { label: "View options",
            HideFieldsMenu {}
            FilterMenu {}
            // A board's columns are its grouping.
            if !board {
                GroupMenu {}
            }
            SortMenu {}
        }
        // Cards aren't ticked like rows: a board only keeps the view's own ⋯ menu.
        if board {
            ButtonGroup { label: "View", ViewMoreMenu {} }
        } else {
            SelectionBar { table_id }
        }
        TableSearch {}
    }
}
