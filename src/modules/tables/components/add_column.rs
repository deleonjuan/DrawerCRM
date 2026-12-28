use dioxus::prelude::*;

use super::add_field_form::AddFieldForm;
use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::modules::layout::use_drawer;
use crate::modules::tables::constants::ADD_COLUMN_LABEL;
use crate::modules::tables::hooks::use_table_state;

/// "+" in the header: opens the "Add field" drawer (name, type and the type's options).
#[component]
pub fn AddColumn(table_id: String) -> Element {
    let state = use_table_state();
    let drawer = use_drawer();
    // Runs in this component's scope, which outlives the drawer's own components.
    let on_created = use_callback(move |f| state.push_field(f));

    rsx! {
        Button {
            variant: ButtonVariant::Ghost,
            size: ButtonSize::IconSm,
            title: "Add column",
            "aria-label": "Add column",
            onclick: move |_| {
                drawer.open("Add field", None, rsx! { AddFieldForm { table_id: table_id.clone(), on_created } });
            },
            "{ADD_COLUMN_LABEL}"
        }
    }
}
