use dioxus::prelude::*;

use super::components::{Grid, TableHeaderActions};
use super::hooks::use_table;
use crate::components::ui::alert::{Alert, AlertDescription, AlertVariant};
use crate::modules::layout::{use_drawer, Page};
use crate::modules::sidebar::use_node_tree;

/// `/table/:table_id`. Keyed by the id, so switching tables starts fresh (state, search, menus).
#[component]
pub fn TablePage(base_id: String, table_id: String) -> Element {
    let _ = base_id; // the layout above already loaded this base
    rsx! {
        for id in [table_id] {
            TableView { key: "{id}", table_id: id }
        }
    }
}

#[component]
fn TableView(table_id: String) -> Element {
    let state = use_table(table_id.clone());
    // What the drawer shows (a record, the field form) belongs to this page's state: drop it with the page.
    let drawer = use_drawer();
    use_drop(move || drawer.close_now());
    let tree = use_node_tree();
    // From the sidebar tree, so a rename there updates the header too.
    let title = tree
        .table_name(&table_id)
        .or_else(|| state.data.read().as_ref().map(|d| d.table.name.clone()))
        .unwrap_or_default();

    rsx! {
        Page { title, actions: rsx! { TableHeaderActions {} },
            // Not a PageContainer: the grid runs edge to edge and scrolls inside the page (like Teable).
            div { class: "table-page",
                if let Some(err) = (state.error)() {
                    div { class: "table-page-alert", title: "Click to dismiss", onclick: move |_| state.clear_error(),
                        Alert { variant: AlertVariant::Destructive,
                            AlertDescription { "{err}" }
                        }
                    }
                }
                Grid {}
            }
        }
    }
}
