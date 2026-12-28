use dioxus::prelude::*;

use super::add_field_form::AddFieldForm;
use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::modules::layout::use_drawer;
use crate::modules::tables::constants::ADD_COLUMN_LABEL;
use crate::models::FieldDto;
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::get_table;

/// "+" in the header: opens the "Add field" drawer (name, type and the type's options).
#[component]
pub fn AddColumn(table_id: String) -> Element {
    let state = use_table_state();
    let drawer = use_drawer();
    // Runs in this component's scope, which outlives the drawer's own components.
    let on_created = use_callback(move |f: FieldDto| {
        let self_link = f.link().is_some_and(|(t, _)| t == f.table_id);
        let table_id = f.table_id.clone();
        state.push_field(f);
        // A self-link also adds its mirror to this table.
        if self_link {
            state.spawn(async move {
                if let Ok(t) = get_table(table_id).await {
                    state.add_missing_fields(t.fields);
                }
            });
        }
    });
    let fields = state.data.read().as_ref().map(|d| d.table.fields.clone()).unwrap_or_default();
    let base_id = state.data.read().as_ref().map(|d| d.table.base_id.clone()).unwrap_or_default();

    rsx! {
        Button {
            variant: ButtonVariant::Ghost,
            size: ButtonSize::IconSm,
            title: "Add column",
            "aria-label": "Add column",
            onclick: move |_| {
                drawer.open("Add field", None, rsx! { AddFieldForm { table_id: table_id.clone(), base_id: base_id.clone(), fields: fields.clone(), on_created } });
            },
            "{ADD_COLUMN_LABEL}"
        }
    }
}
