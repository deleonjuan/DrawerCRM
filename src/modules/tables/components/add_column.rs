use dioxus::prelude::*;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::models::FieldType;
use crate::modules::tables::constants::ADD_COLUMN_LABEL;
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::create_field;

/// Adds a text column. Other types get a picker here once they exist.
#[component]
pub fn AddColumn(table_id: String) -> Element {
    let state = use_table_state();

    rsx! {
        Button {
            variant: ButtonVariant::Ghost,
            size: ButtonSize::IconSm,
            title: "Add column",
            "aria-label": "Add column",
            onclick: move |_| {
                let table_id = table_id.clone();
                async move {
                    match create_field(table_id, None, FieldType::SingleLineText).await {
                        Ok(f) => state.push_field(f),
                        Err(e) => state.report(e),
                    }
                }
            },
            "{ADD_COLUMN_LABEL}"
        }
    }
}
