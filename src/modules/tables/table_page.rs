use dioxus::prelude::*;

use super::components::{provide_views, CalendarView, Grid, KanbanBoard, TableHeaderActions, ViewSwitcher};
use crate::models::ViewType;
use super::hooks::use_table;
use super::queries::{get_last_view, visit_view};
use crate::components::ui::alert::{Alert, AlertDescription, AlertVariant};
use crate::modules::layout::{use_drawer, Page};
use crate::modules::sidebar::use_node_tree;
use crate::routes::Route;

/// `/table/:table_id`: opens the table on the view it was last on.
#[component]
pub fn TablePage(base_id: String, table_id: String) -> Element {
    rsx! {
        for id in [table_id] {
            OpenLastView { key: "{id}", base_id: base_id.clone(), table_id: id }
        }
    }
}

#[component]
fn OpenLastView(base_id: String, table_id: String) -> Element {
    let nav = navigator();
    let t = table_id.clone();
    let view = use_resource(move || get_last_view(t.clone()));
    use_effect(move || {
        if let Some(Ok(v)) = &*view.read() {
            nav.replace(Route::TableViewPage { base_id: base_id.clone(), table_id: table_id.clone(), view_id: v.id.clone() });
        }
    });
    let failed = view.read().as_ref().and_then(|r| r.as_ref().err().map(|e| e.to_string()));
    match failed {
        Some(e) => rsx! { p { class: "grid-loading", "Couldn't open the table: {e}" } },
        None => rsx! { p { class: "grid-loading", "Loading…" } },
    }
}

/// `/table/:table_id/:view_id`. Keyed by table and view, so switching either starts fresh (state,
/// search, selection, cursor, menus).
#[component]
pub fn TableViewPage(base_id: String, table_id: String, view_id: String) -> Element {
    rsx! {
        for key in [(table_id.clone(), view_id.clone())] {
            TableView { key: "{key.0}/{key.1}", base_id: base_id.clone(), table_id: key.0, view_id: key.1 }
        }
    }
}

#[component]
fn TableView(base_id: String, table_id: String, view_id: String) -> Element {
    let state = use_table(table_id.clone(), Some(view_id.clone()));
    provide_views(base_id, table_id.clone(), view_id.clone());
    // What the drawer shows (a record, the field form) belongs to this page's state: drop it with the page.
    let drawer = use_drawer();
    use_drop(move || drawer.close_now());
    // The next time the table is opened it starts on this view.
    let visited = view_id.clone();
    use_hook(move || {
        spawn(async move {
            let _ = visit_view(visited).await;
        })
    });
    let view_type = state.data.read().as_ref().map(|d| d.view.view_type).unwrap_or_default();
    let tree = use_node_tree();
    // From the sidebar tree, so a rename there updates the header too.
    let title = tree
        .table_name(&table_id)
        .or_else(|| state.data.read().as_ref().map(|d| d.table.name.clone()))
        .unwrap_or_default();

    rsx! {
        Page { title_slot: rsx! { ViewSwitcher { table_name: title } }, actions: rsx! { TableHeaderActions {} },
            // Not a PageContainer: the grid runs edge to edge and scrolls inside the page (like Teable).
            div { class: "table-page",
                if let Some(err) = (state.error)() {
                    div { class: "table-page-alert", title: "Click to dismiss", onclick: move |_| state.clear_error(),
                        Alert { variant: AlertVariant::Destructive,
                            AlertDescription { "{err}" }
                        }
                    }
                }
                match view_type {
                    ViewType::Kanban => rsx! { KanbanBoard {} },
                    ViewType::Calendar => rsx! { CalendarView {} },
                    ViewType::Grid => rsx! { Grid {} },
                }
            }
        }
    }
}
