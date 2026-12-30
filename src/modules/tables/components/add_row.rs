use dioxus::prelude::*;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::ui::table::{TableCell, TableRow};
use crate::modules::tables::constants::ADD_ROW_LABEL;
use crate::modules::tables::helpers::{frozen_class, frozen_style};
use crate::modules::tables::hooks::{use_table_state, Action};
use crate::modules::tables::queries::create_record;

/// Last row of the grid: "+" in the row-number column, like Teable. Clicking anywhere on it adds a row.
#[component]
pub fn AddRow(table_id: String, columns: usize, lefts: Vec<u32>) -> Element {
    let state = use_table_state();
    let add = use_callback(move |_: ()| {
        let table_id = table_id.clone();
        state.spawn(async move {
            match create_record(table_id).await {
                Ok(r) => {
                    state.record(Action::Records { ids: vec![r.id.clone()], batch: String::new(), deleted: false });
                    state.push_record(r);
                }
                Err(e) => state.report(e),
            }
        });
    });

    rsx! {
        TableRow { class: "tg-row tg-add-row",
            TableCell { class: "tg-index tg-frozen",
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::IconSm,
                    title: "Add row",
                    "aria-label": "Add row",
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        add.call(());
                    },
                    "{ADD_ROW_LABEL}"
                }
            }
            for i in 0..columns {
                TableCell { key: "{i}", class: "tg-cell{frozen_class(i, &lefts)}", style: frozen_style(i, &lefts),
                    div { class: "tg-add-row-fill", onclick: move |_| add.call(()) }
                }
            }
            TableCell { class: "tg-add-col" }
        }
    }
}
