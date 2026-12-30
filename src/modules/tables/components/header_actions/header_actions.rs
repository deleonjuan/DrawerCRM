use dioxus::prelude::*;

use super::add_record_button::AddRecordButton;
use super::filter_menu::FilterMenu;
use super::group_menu::GroupMenu;
use super::hide_fields_menu::HideFieldsMenu;
use super::sort_menu::SortMenu;
use super::row_height_menu::RowHeightMenu;
use super::selection_bar::SelectionBar;
use super::table_search::TableSearch;
use super::undo_bar::UndoBar;
use crate::components::button_group::ButtonGroup;
use crate::modules::tables::hooks::use_table_state;

#[component]
pub fn TableHeaderActions() -> Element {
    let state = use_table_state();
    let Some(table_id) = state.data.read().as_ref().map(|d| d.table.id.clone()) else {
        return rsx! {};
    };

    rsx! {
        AddRecordButton { table_id: table_id.clone() }
        UndoBar {}
        ButtonGroup { label: "View options",
            HideFieldsMenu {}
            FilterMenu {}
            GroupMenu {}
            SortMenu {}
            RowHeightMenu {}
        }
        SelectionBar { table_id }
        TableSearch {}
    }
}
