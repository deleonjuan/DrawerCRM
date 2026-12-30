use dioxus::prelude::*;

use crate::components::icon_button::IconButton;
use crate::modules::tables::hooks::{use_table_state, Action};
use crate::modules::tables::queries::create_record;

#[component]
pub fn AddRecordButton(table_id: String) -> Element {
    let state = use_table_state();
    rsx! {
        IconButton {
            icon: rsx! { icons::Plus { class: "icon-svg".to_string() } },
            label: "Add record",
            onclick: move |_| {
                let table_id = table_id.clone();
                async move {
                    match create_record(table_id).await {
                        Ok(r) => {
                            state.record(Action::Records { ids: vec![r.id.clone()], batch: String::new(), deleted: false });
                            state.push_record(r);
                        }
                        Err(e) => state.report(e),
                    }
                }
            },
        }
    }
}
