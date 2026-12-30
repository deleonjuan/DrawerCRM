//! The table page's header controls: |title ---- [add record] [hide fields · filter · sort] [search]|
//! View settings (hidden fields, filter, sort) are saved on the table's view; search is not.
mod add_record_button;
mod filter_condition_row;
mod filter_draft;
mod filter_group_items;
mod filter_menu;
mod group_menu;
mod header_actions;
mod hide_fields_menu;
mod menu_search;
mod row_height_menu;
mod selection_bar;
mod sort_menu;
mod table_search;
mod undo_bar;

pub use header_actions::TableHeaderActions;
